// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

use crate::backoff::{BackoffPolicy, FailureBackoff};
use crate::dashboard::services::outbox_queue::DELIVERY_UNKNOWN;
use crate::dashboard::services::smtp::SmtpError;
use crate::dashboard::services::{AccountService, CacheService, OutboxQueueService, SmtpService};
use crate::imap::special_folders::{FolderTarget, SpecialUse};
use crate::prelude::CloneableImapSessionFactory;
use log::{error, info, warn};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::Mutex as TokioMutex;
use tokio::time::sleep;

mod cleanup;

const OUTBOX: FolderTarget<'static> = FolderTarget::Outbox;
const SENT: FolderTarget<'static> = FolderTarget::Special(SpecialUse::Sent);

/// Background worker that processes the outbox queue
pub struct OutboxWorker {
    queue_service: Arc<OutboxQueueService>,
    smtp_service: Arc<SmtpService>,
    imap_factory: CloneableImapSessionFactory,
    account_service: Arc<TokioMutex<AccountService>>,
    cache_service: Arc<CacheService>,
    poll_interval: Duration,
    /// Per account: when the cleanup may try to log in again after a failure.
    cleanup_login_backoff: Mutex<HashMap<String, FailureBackoff>>,
}

// SAFETY: All fields are Send: Arc<T> is Send if T is Send+Sync, CloneableImapSessionFactory is Send+Sync, Duration is Send
unsafe impl Send for OutboxWorker {}

// SAFETY: All fields are Sync: Arc<T> is Sync, CloneableImapSessionFactory is Sync, Duration is Sync
unsafe impl Sync for OutboxWorker {}

impl OutboxWorker {
    pub fn new(
        queue_service: Arc<OutboxQueueService>,
        smtp_service: Arc<SmtpService>,
        imap_factory: CloneableImapSessionFactory,
        account_service: Arc<TokioMutex<AccountService>>,
        cache_service: Arc<CacheService>,
    ) -> Self {
        let poll_interval = std::env::var("OUTBOX_WORKER_INTERVAL_SECONDS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(5);

        Self {
            queue_service,
            smtp_service,
            imap_factory,
            account_service,
            cache_service,
            poll_interval: Duration::from_secs(poll_interval),
            cleanup_login_backoff: Mutex::new(HashMap::new()),
        }
    }

    /// Start the background worker loop
    pub async fn start(self: Arc<Self>) {
        info!(
            "Starting outbox worker with {} second poll interval",
            self.poll_interval.as_secs()
        );

        match self.queue_service.fail_unconfirmed_sends().await {
            Ok(0) => {}
            Ok(n) => warn!(
                "Failed {} outbox email(s) interrupted before the server confirmed them",
                n
            ),
            Err(e) => error!("Failed to fail unconfirmed outbox emails: {}", e),
        }
        match self.queue_service.requeue_interrupted().await {
            Ok(0) => {}
            Ok(n) => warn!("Requeued {} outbox email(s) interrupted mid-send", n),
            Err(e) => error!("Failed to requeue interrupted outbox emails: {}", e),
        }

        let mut iteration_count = 0u64;
        let cleanup_interval = 12; // Run cleanup every 12 iterations (60 seconds with 5-second poll)

        loop {
            if let Err(e) = self.process_next().await {
                error!("Error processing outbox queue: {}", e);
            }

            // Periodically clean up orphaned emails in Outbox folders
            iteration_count += 1;
            if iteration_count.is_multiple_of(cleanup_interval) {
                if let Err(e) = self.cleanup_orphaned_outbox_emails().await {
                    error!("Error cleaning up orphaned outbox emails: {}", e);
                }
            }

            sleep(self.poll_interval).await;
        }
    }

    /// Process next item in the queue
    pub async fn process_next(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        // Get next pending item
        let item = match self.queue_service.get_next_pending().await? {
            Some(item) => item,
            None => return Ok(()), // No pending items
        };

        let id = item.id.ok_or("Queue item missing ID")?;

        info!(
            "Processing outbox queue item {} for account {}",
            id, item.account_email
        );

        // Mark as sending
        if let Err(e) = self.queue_service.mark_sending(id).await {
            error!("Failed to mark item {} as sending: {}", id, e);
            return Ok(());
        }

        // Step 1: Save to IMAP Outbox folder FIRST (so user can see it in their email client)
        let mut saved_to_outbox = item.outbox_saved;
        if !item.outbox_saved {
            match self.save_to_folder(&item, OUTBOX).await {
                Ok(outbox) => {
                    info!(
                        "Email saved to Outbox folder - user can now see it in their email client"
                    );
                    saved_to_outbox = true;
                    if let Err(e) = self.queue_service.mark_outbox_saved(id).await {
                        warn!("Failed to mark outbox saved for item {}: {}", id, e);
                    }
                    // Invalidate Outbox cache so UI shows the new email immediately
                    self.clear_cache(&outbox, &item.account_email).await;
                }
                Err(e) => {
                    // If we can't save to Outbox, just log and continue
                    // The email will still be sent via SMTP
                    warn!("Failed to save to Outbox folder for item {}: {}. Will attempt SMTP send anyway.", id, e);
                }
            }
        }

        // Step 2: Send via SMTP
        if !item.smtp_sent {
            match self.send_via_smtp(&item).await {
                Ok(_) => {
                    info!("Email sent successfully via SMTP");
                    if let Err(e) = self.queue_service.mark_smtp_sent(id).await {
                        error!("Failed to mark SMTP sent for item {}: {}", id, e);
                    }
                }
                Err(e) if e.delivery_unknown() => {
                    error!("SMTP delivery unconfirmed for item {}: {}", id, e);
                    let reason = format!("{} ({})", DELIVERY_UNKNOWN, e);
                    if let Err(e) = self.queue_service.mark_failed(id, reason).await {
                        error!("Failed to mark item {} as failed: {}", id, e);
                    }
                    return Ok(());
                }
                Err(e) => {
                    error!("SMTP send failed for item {}: {}", id, e);
                    self.handle_failure(id, format!("SMTP send failed: {}", e))
                        .await;
                    return Ok(());
                }
            }
        }

        // Step 3: Save to Sent folder and remove from Outbox (completing the "move" operation)
        if !item.sent_folder_saved {
            match self.save_to_folder(&item, SENT).await {
                Ok(sent_folder) => {
                    info!("Email saved to Sent folder");
                    if let Err(e) = self.queue_service.mark_sent_folder_saved(id).await {
                        warn!("Failed to mark sent folder saved for item {}: {}", id, e);
                    }

                    // Remove from Outbox now that it's in Sent folder
                    if saved_to_outbox {
                        match self.remove_from_outbox(&item).await {
                            Ok(outbox) => {
                                info!("Successfully moved email from Outbox to Sent folder");
                                self.clear_cache(&outbox, &item.account_email).await;
                            }
                            Err(e) => {
                                // Don't fail the whole operation - the email was sent and is in Sent folder
                                warn!("Failed to remove from Outbox folder for item {}: {}. Email is still in Sent folder.", id, e);
                            }
                        }
                    }

                    // Invalidate the Sent cache so UI reflects the move
                    self.clear_cache(&sent_folder, &item.account_email).await;
                }
                Err(e) => {
                    // Don't fail the whole operation, just log
                    warn!("Failed to save to Sent folder for item {}: {}. Email was sent successfully.", id, e);
                }
            }
        }

        // Mark as complete
        if let Err(e) = self.queue_service.mark_complete(id).await {
            error!("Failed to mark item {} as complete: {}", id, e);
        } else {
            info!("Successfully processed outbox queue item {}", id);
        }

        Ok(())
    }

    /// Send email via SMTP
    async fn send_via_smtp(
        &self,
        item: &crate::dashboard::services::OutboxQueueItem,
    ) -> Result<(), SmtpError> {
        // Deliver the stored message itself, so the Sent copy and the
        // reported Message-ID match what recipients receive.
        let recipients: Vec<String> = item
            .to_addresses
            .iter()
            .chain(item.cc_addresses.iter().flatten())
            .chain(item.bcc_addresses.iter().flatten())
            .cloned()
            .collect();
        self.smtp_service
            .send_stored_email(&item.account_email, &recipients, &item.raw_email_bytes)
            .await
    }

    /// Save email to the Outbox or the server's Sent folder; returns the folder used.
    async fn save_to_folder(
        &self,
        item: &crate::dashboard::services::OutboxQueueItem,
        target: FolderTarget<'_>,
    ) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
        let account_service = self.account_service.lock().await;
        let account = account_service
            .get_account(&item.account_email)
            .await
            .map_err(|e| format!("Failed to get account {}: {}", item.account_email, e))?;
        drop(account_service);

        let session = self
            .imap_factory
            .create_session_for_account(&account)
            .await?;

        let folder = session.target_folder(target).await?;
        session.select_folder(&folder).await?;

        session
            .append(&folder, &item.raw_email_bytes, &["\\Seen".to_string()])
            .await?;

        // Log out so the server closes the IMAP session cleanly
        if let Err(e) = session.logout().await {
            warn!("Failed to logout IMAP session: {}", e);
        }

        info!(
            "Saved email to {} folder for account {}",
            folder, item.account_email
        );
        Ok(folder)
    }

    /// Clear a folder's cache so the UI shows the change; failures are logged.
    async fn clear_cache(&self, folder: &str, account_email: &str) {
        if let Err(e) = self
            .cache_service
            .clear_folder_cache(folder, account_email)
            .await
        {
            warn!(
                "Failed to invalidate {} cache for {}: {}",
                folder, account_email, e
            );
        }
    }

    /// Remove email from Outbox folder after successful send; returns the folder.
    async fn remove_from_outbox(
        &self,
        item: &crate::dashboard::services::OutboxQueueItem,
    ) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
        // Get the account for this email
        let account_service = self.account_service.lock().await;
        let account = account_service
            .get_account(&item.account_email)
            .await
            .map_err(|e| format!("Failed to get account {}: {}", item.account_email, e))?;
        drop(account_service);

        // Create IMAP session for this specific account
        let session = self
            .imap_factory
            .create_session_for_account(&account)
            .await?;

        let outbox = session.target_folder(OUTBOX).await?;
        session.select_folder(&outbox).await?;

        // Search for the email by subject
        // Escape double quotes in subject for IMAP search
        let escaped_subject = item.subject.replace("\"", "\\\"");
        let search_criteria = format!("SUBJECT \"{}\"", escaped_subject);

        let uids = session.search_emails(&search_criteria).await?;

        if uids.is_empty() {
            warn!(
                "Email not found in Outbox for removal (subject: {})",
                item.subject
            );
            return Ok(outbox); // Not an error - email might have been manually moved
        }

        info!(
            "Found {} message(s) in Outbox matching subject '{}', deleting...",
            uids.len(),
            item.subject
        );

        // Delete the messages (mark as deleted + expunge)
        session.delete_messages(&uids).await?;

        // Log out so the server closes the IMAP session cleanly
        if let Err(e) = session.logout().await {
            warn!("Failed to logout IMAP session: {}", e);
        }

        info!(
            "Removed email from Outbox folder for account {}",
            item.account_email
        );
        Ok(outbox)
    }

    /// Handle failure with retry logic
    async fn handle_failure(&self, id: i64, error: String) {
        // Check if we should retry
        match self.queue_service.retry_if_eligible(id).await {
            Ok(true) => {
                info!("Queue item {} will be retried", id);
            }
            Ok(false) => {
                warn!("Queue item {} has exhausted retries, marking as failed", id);
                if let Err(e) = self.queue_service.mark_failed(id, error).await {
                    error!("Failed to mark item {} as failed: {}", id, e);
                }
            }
            Err(e) => {
                error!("Error checking retry eligibility for item {}: {}", id, e);
            }
        }
    }
}
