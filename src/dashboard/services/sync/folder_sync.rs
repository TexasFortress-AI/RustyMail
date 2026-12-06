// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! SyncService: syncing one folder over a pooled IMAP connection.

use super::*;

impl SyncService {
    /// Sync a specific folder with optional limit for a specific account
    pub async fn sync_folder_with_limit(
        &self,
        account_id: &str,
        folder_name: &str,
        limit: Option<usize>,
    ) -> Result<(), SyncError> {
        debug!(
            "Syncing folder: {} for account: {} (limit: {:?})",
            folder_name, account_id, limit
        );

        // Get account credentials first (need account_email for sync state)
        let account_service = self.account_service.lock().await;
        let account = account_service
            .get_account(account_id)
            .await
            .map_err(|e| SyncError::AccountError(format!("Failed to get account: {}", e)))?;
        drop(account_service); // Release lock before creating session

        // Use the email address directly as the account ID
        let account_email = &account.email_address;

        // Preserve existing watermark while marking Syncing (or resetting to Idle on error)
        let existing_last_uid = self
            .cache_service
            .get_sync_state(folder_name, account_email)
            .await
            .ok()
            .flatten()
            .and_then(|s| s.last_uid_synced)
            .unwrap_or(0);

        // Update sync status
        if let Err(e) = self
            .cache_service
            .update_sync_state(
                folder_name,
                existing_last_uid,
                SyncStatus::Syncing,
                account_email,
            )
            .await
        {
            warn!("Failed to update sync state: {}", e);
        }

        // Run the actual sync, ensuring status is reset on error
        let result = self
            .do_sync_folder(account_id, &account, folder_name, account_email, limit)
            .await;

        if let Err(ref e) = result {
            warn!(
                "Sync error for folder '{}': {}, resetting status to Idle",
                folder_name, e
            );
            if let Err(reset_err) = self
                .cache_service
                .update_sync_state(
                    folder_name,
                    existing_last_uid,
                    SyncStatus::Idle,
                    account_email,
                )
                .await
            {
                warn!("Failed to reset sync state after error: {}", reset_err);
            }
        }

        result
    }

    /// Inner sync logic for sync_folder_with_limit. Extracted so that the
    /// caller can reset sync status to Idle on any error path.
    async fn do_sync_folder(
        &self,
        account_id: &str,
        account: &crate::dashboard::services::account::Account,
        folder_name: &str,
        account_email: &str,
        limit: Option<usize>,
    ) -> Result<(), SyncError> {
        // Try to create session and record connection status
        let session = match self.imap_factory.create_session_for_account(account).await {
            Ok(s) => {
                let account_service = self.account_service.lock().await;
                if let Err(e) = account_service
                    .update_imap_status(
                        account_id,
                        true,
                        format!("Successfully connected to {} for sync", account.imap_host),
                    )
                    .await
                {
                    warn!("Failed to update IMAP connection status: {}", e);
                }
                drop(account_service);
                s
            }
            Err(e) => {
                let account_service = self.account_service.lock().await;
                if let Err(status_err) = account_service
                    .update_imap_status(account_id, false, e.to_string())
                    .await
                {
                    warn!("Failed to update IMAP connection status: {}", status_err);
                }
                drop(account_service);
                return Err(SyncError::ImapError(e));
            }
        };

        session.select_folder(folder_name).await?;

        if let Err(e) = self
            .cache_service
            .get_or_create_folder_for_account(folder_name, account_email)
            .await
        {
            error!(
                "Failed to create folder {} for account {}: {}",
                folder_name, account_email, e
            );
            return Err(SyncError::CacheError(format!(
                "Failed to create folder: {}",
                e
            )));
        }

        let sync_state = self
            .cache_service
            .get_sync_state(folder_name, account_email)
            .await
            .map_err(|e| SyncError::CacheError(e.to_string()))?;
        let last_uid_synced = sync_state.and_then(|s| s.last_uid_synced).unwrap_or(0);

        let search_criteria = if last_uid_synced > 0 {
            format!("UID {}:*", last_uid_synced + 1)
        } else {
            "ALL".to_string()
        };

        let mut uids = session.search_emails(&search_criteria).await?;

        if uids.is_empty() {
            debug!("No new emails to sync in folder {}", folder_name);
            if let Err(e) = self
                .cache_service
                .update_sync_state(
                    folder_name,
                    last_uid_synced,
                    SyncStatus::Idle,
                    account_email,
                )
                .await
            {
                warn!("Failed to update sync state: {}", e);
            }
            return Ok(());
        }

        let uids_to_sync: Vec<u32> = if let Some(batch_size) = limit {
            if uids.len() > batch_size {
                uids.sort_unstable();
                uids.into_iter().rev().take(batch_size).collect()
            } else {
                uids
            }
        } else {
            uids
        };

        info!(
            "Syncing {} emails in folder {}",
            uids_to_sync.len(),
            folder_name
        );

        const FETCH_BATCH_SIZE: usize = 100;
        let mut last_uid = last_uid_synced;

        for chunk in uids_to_sync.chunks(FETCH_BATCH_SIZE) {
            debug!("Fetching batch of {} emails", chunk.len());
            let emails = session.fetch_emails(chunk).await?;

            let total_size: usize = emails
                .iter()
                .map(|e| {
                    e.body.as_ref().map_or(0, |b| b.len())
                        + e.text_body.as_ref().map_or(0, |s| s.len())
                        + e.html_body.as_ref().map_or(0, |s| s.len())
                        + e.mime_parts.iter().map(|p| p.body.len()).sum::<usize>()
                        + e.attachments.iter().map(|a| a.body.len()).sum::<usize>()
                })
                .sum();
            debug!(
                "Fetched {} emails with total memory footprint: {} MB",
                emails.len(),
                total_size as f64 / 1024.0 / 1024.0
            );

            let fetched_uids: Vec<u32> = emails.iter().map(|e| e.uid).collect();
            let missing_uids: Vec<u32> = chunk
                .iter()
                .filter(|uid| !fetched_uids.contains(uid))
                .copied()
                .collect();

            if !missing_uids.is_empty() {
                warn!(
                    "Retrying {} missing UIDs individually: {:?}",
                    missing_uids.len(),
                    missing_uids
                );
                for uid in missing_uids {
                    match session.fetch_emails(&[uid]).await {
                        Ok(retry_emails) => {
                            for email in retry_emails {
                                if let Err(e) = self
                                    .cache_service
                                    .cache_email(folder_name, &email, account_email)
                                    .await
                                {
                                    error!("Failed to cache retried email {}: {}", email.uid, e);
                                } else {
                                    debug!("Successfully fetched and cached previously missing UID: {}", uid);
                                    if email.uid > last_uid {
                                        last_uid = email.uid;
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            warn!("Failed to fetch UID {} even after retry: {}", uid, e);
                        }
                    }
                }
            }

            for email in &emails {
                if let Err(e) = self
                    .cache_service
                    .cache_email(folder_name, email, account_email)
                    .await
                {
                    error!("Failed to cache email {}: {}", email.uid, e);
                } else {
                    if email.uid > last_uid {
                        last_uid = email.uid;
                    }
                }
            }

            debug!(
                "Dropping email batch - should free {} MB",
                total_size as f64 / 1024.0 / 1024.0
            );
            drop(emails);
        }

        if let Err(e) = self
            .cache_service
            .update_sync_state(folder_name, last_uid, SyncStatus::Idle, account_email)
            .await
        {
            warn!("Failed to update sync state: {}", e);
        }

        if let Err(e) = session.logout().await {
            warn!("Failed to logout IMAP session: {}", e);
        }

        info!(
            "Successfully synced {} emails in folder {}",
            uids_to_sync.len(),
            folder_name
        );
        Ok(())
    }
}
