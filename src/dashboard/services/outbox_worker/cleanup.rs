// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! OutboxWorker: removing Outbox copies of mail that was already sent.

use super::*;

impl OutboxWorker {
    /// Clean up orphaned emails from Outbox folders
    /// This handles emails that were saved to Outbox but never removed (due to crashes, etc.)
    pub async fn cleanup_orphaned_outbox_emails(
        &self,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        use chrono::{Duration as ChronoDuration, Utc};

        info!("Running orphaned outbox email cleanup...");

        // Get all accounts
        let account_service = self.account_service.lock().await;
        let accounts = account_service
            .list_accounts()
            .await
            .map_err(|e| format!("Failed to list accounts: {}", e))?;
        drop(account_service);

        for account in accounts {
            if crate::dashboard::services::smtp_auth::gmail_saves_sent_copy(&account) {
                continue;
            }
            let account_email = &account.email_address;

            // Get all completed/failed queue items for this account to check against
            let completed_subjects: Vec<String> = match self
                .queue_service
                .get_completed_subjects(account_email)
                .await
            {
                Ok(subjects) => subjects,
                Err(e) => {
                    warn!(
                        "Failed to get completed queue subjects for {}: {}",
                        account_email, e
                    );
                    continue;
                }
            };

            // Only mail RustyMail sent (or gave up on) can be an orphan, so
            // with none there is nothing to delete and no reason to log in.
            if completed_subjects.is_empty() {
                continue;
            }
            if !self.cleanup_login_is_due(account_email) {
                continue;
            }

            // Create IMAP session
            let session = match self.imap_factory.create_session_for_account(&account).await {
                Ok(s) => {
                    self.record_cleanup_login(account_email, true);
                    s
                }
                Err(e) => {
                    self.record_cleanup_login(account_email, false);
                    warn!(
                        "Failed to create IMAP session for {} during cleanup: {}",
                        account_email, e
                    );
                    continue;
                }
            };

            let outbox = match session.target_folder(OUTBOX).await {
                Ok(outbox) => outbox,
                Err(e) => {
                    warn!("Failed to find Outbox folder for {}: {}", account_email, e);
                    continue;
                }
            };
            if let Err(e) = session.select_folder(&outbox).await {
                warn!(
                    "Failed to select Outbox folder for {}: {}",
                    account_email, e
                );
                continue;
            }

            // Search for all emails in Outbox
            let all_uids = match session.search_emails("ALL").await {
                Ok(uids) => uids,
                Err(e) => {
                    warn!("Failed to search Outbox for {}: {}", account_email, e);
                    continue;
                }
            };

            if all_uids.is_empty() {
                continue; // No emails in Outbox
            }

            info!(
                "Found {} emails in Outbox for {}, checking for orphans...",
                all_uids.len(),
                account_email
            );

            // Fetch email headers to check dates and subjects
            let emails = match session.fetch_emails(&all_uids).await {
                Ok(emails) => emails,
                Err(e) => {
                    warn!("Failed to fetch Outbox emails for {}: {}", account_email, e);
                    continue;
                }
            };

            let cutoff_time = Utc::now() - ChronoDuration::minutes(10);
            let mut orphans_to_delete = Vec::new();

            for email in emails {
                // Check if email is old enough to be considered orphaned
                if let Some(internal_date) = email.internal_date {
                    if internal_date < cutoff_time {
                        // Get the subject from the envelope
                        if let Some(ref envelope) = email.envelope {
                            if let Some(ref subject) = envelope.subject {
                                // Check if this email has a completed queue entry
                                if completed_subjects.iter().any(|s| s == subject) {
                                    info!("Found orphaned email '{}' in Outbox (already completed), will remove", subject);
                                    orphans_to_delete.push(email.uid);
                                }
                            }
                        }
                    }
                }
            }

            if !orphans_to_delete.is_empty() {
                info!(
                    "Deleting {} orphaned emails from Outbox for {}",
                    orphans_to_delete.len(),
                    account_email
                );
                if let Err(e) = session.delete_messages(&orphans_to_delete).await {
                    warn!(
                        "Failed to delete orphaned emails from Outbox for {}: {}",
                        account_email, e
                    );
                } else {
                    info!(
                        "Successfully cleaned up {} orphaned emails from Outbox for {}",
                        orphans_to_delete.len(),
                        account_email
                    );

                    // Invalidate cache after cleanup
                    self.clear_cache(&outbox, account_email).await;
                }
            }

            // Log out so the server closes the IMAP session cleanly
            if let Err(e) = session.logout().await {
                warn!("Failed to logout IMAP session for {}: {}", account_email, e);
            }
        }

        Ok(())
    }

    /// False while this account is backing off after a failed cleanup login.
    fn cleanup_login_is_due(&self, account_email: &str) -> bool {
        let backoff = self
            .cleanup_login_backoff
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        backoff
            .get(account_email)
            .is_none_or(|b| b.is_due(Instant::now()))
    }

    /// Records a cleanup login; failures back off exponentially, a success resets.
    fn record_cleanup_login(&self, account_email: &str, succeeded: bool) {
        let mut backoff = self
            .cleanup_login_backoff
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let entry = backoff
            .entry(account_email.to_string())
            .or_insert_with(|| FailureBackoff::new(BackoffPolicy::from_env()));
        if succeeded {
            entry.record_success();
        } else {
            entry.record_failure(Instant::now());
        }
    }
}
