// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! SmtpService: the IMAP side of sending: appending copies to Sent/Outbox and removing them.

use super::*;

impl SmtpService {
    /// Append email to folder (expects folder to exist, creates as fallback)
    ///
    /// NOTE: Folders should be pre-created during account validation (see account.rs:ensure_essential_folders_exist)
    /// This function only creates folders as a fallback for edge cases or legacy accounts.
    pub(super) async fn ensure_folder_exists_and_append(
        &self,
        account_email: &str,
        email_bytes: &[u8],
        target: FolderTarget<'_>,
    ) -> Result<(), SmtpError> {
        // Hard timeout for the entire operation (session creation + append)
        // This prevents indefinite hangs with slow IMAP servers
        let operation_timeout = Duration::from_secs(40); // 5 seconds more than IMAP APPEND timeout

        log::info!(
            "Starting IMAP APPEND to {:?} with {}s timeout",
            target,
            operation_timeout.as_secs()
        );

        // Wrap the entire operation in a timeout
        let result = timeout(operation_timeout, async {
            // Get account to create IMAP session
            let account_service = self.account_service.lock().await;
            let account = account_service
                .get_account(account_email)
                .await
                .map_err(|_| SmtpError::AccountNotFound(account_email.to_string()))?;
            drop(account_service);

            // Create IMAP session for this account
            log::info!("Creating IMAP session for APPEND operation...");
            let session = self.imap_session_factory
                .create_session_for_account(&account)
                .await
                .map_err(|e| SmtpError::ConfigError(format!("Failed to create IMAP session: {}", e)))?;
            let resolved = session
                .target_folder(target)
                .await
                .map_err(|e| SmtpError::ConfigError(format!("Failed to find folder {:?}: {}", target, e)))?;
            let folder_name = resolved.as_str();

            // Try to append to the folder (folder should already exist from account validation)
            log::info!("Attempting IMAP APPEND to folder '{}'", folder_name);
            let flags: Vec<String> = vec![];
            let result = match session.append(folder_name, email_bytes, &flags).await {
                Ok(_) => {
                    log::info!("Successfully saved email to folder: {}", folder_name);
                    Ok(())
                }
                Err(append_err) => {
                    let err_str = append_err.to_string().to_lowercase();

                    // Check if error is due to folder not existing (common IMAP error patterns)
                    let folder_not_found = err_str.contains("no such") ||
                                          err_str.contains("not found") ||
                                          err_str.contains("nonexistent") ||
                                          err_str.contains("does not exist");

                    if folder_not_found {
                        log::warn!("Folder '{}' does not exist (should have been pre-created). Attempting to create...", folder_name);

                        // Try to create the folder as fallback
                        match session.create_folder(folder_name).await {
                            Ok(_) => {
                                log::info!("Successfully created missing folder: {}", folder_name);

                                // Now try to append again
                                match session.append(folder_name, email_bytes, &flags).await {
                                    Ok(_) => {
                                        log::info!("Successfully saved email to newly created folder: {}", folder_name);
                                        Ok(())
                                    }
                                    Err(e) => {
                                        Err(SmtpError::ConfigError(format!(
                                            "IMAP APPEND failed after creating folder '{}': {}. Server may be rejecting the operation.",
                                            folder_name, e
                                        )))
                                    }
                                }
                            }
                            Err(create_err) => {
                                Err(SmtpError::ConfigError(format!(
                                    "Folder '{}' missing and could not be created: {}. Check account folder permissions.",
                                    folder_name, create_err
                                )))
                            }
                        }
                    } else {
                        // APPEND failed for a reason other than folder not existing (timeout, permissions, etc)
                        Err(SmtpError::ConfigError(format!(
                            "IMAP APPEND to existing folder '{}' failed: {}. This may be due to slow server processing or permissions.",
                            folder_name, append_err
                        )))
                    }
                }
            };

            // Log out so the server closes the IMAP session cleanly
            if let Err(e) = session.logout().await {
                log::warn!("Failed to logout IMAP session: {}", e);
            }

            result
        }).await;

        // Handle timeout result
        match result {
            Ok(Ok(())) => {
                log::info!("IMAP APPEND operation completed successfully");
                Ok(())
            }
            Ok(Err(e)) => {
                log::error!("IMAP APPEND operation failed: {}", e);
                Err(e)
            }
            Err(_elapsed) => {
                log::error!("IMAP APPEND operation timed out after {}s. Abandoning session to prevent indefinite hang.", operation_timeout.as_secs());
                Err(SmtpError::ConfigError(format!(
                    "IMAP APPEND to folder {:?} timed out after {}s. Server may be performing security scanning. The operation has been cancelled.",
                    target, operation_timeout.as_secs()
                )))
            }
        }
    }

    /// Delete an email from the IMAP Outbox folder after successful send
    pub(super) async fn delete_from_outbox(
        &self,
        account_email: &str,
        message_id: &Option<String>,
    ) -> Result<(), SmtpError> {
        // If there's no message ID, we can't search for the message
        let msg_id = match message_id {
            Some(id) => id,
            None => {
                log::warn!("No Message-ID available to delete from Outbox");
                return Ok(()); // Not an error - just skip cleanup
            }
        };

        // Get account to create IMAP session
        let account_service = self.account_service.lock().await;
        let account = account_service
            .get_account(account_email)
            .await
            .map_err(|_| SmtpError::AccountNotFound(account_email.to_string()))?;
        drop(account_service);

        // Create IMAP session for this account
        let session = self
            .imap_session_factory
            .create_session_for_account(&account)
            .await
            .map_err(|e| SmtpError::ConfigError(format!("Failed to create IMAP session: {}", e)))?;

        // Best-effort: the message may already be gone, or the folder missing
        match Self::delete_by_message_id(&session, msg_id).await {
            Ok((folder, 0)) => log::warn!("No Outbox copy of {} found in {}", msg_id, folder),
            Ok((folder, deleted)) => {
                log::info!(
                    "Deleted {} message(s) from Outbox folder {}",
                    deleted,
                    folder
                )
            }
            Err(e) => log::warn!("Could not delete {} from the Outbox: {}", msg_id, e),
        }

        // Log out so the server closes the IMAP session cleanly
        if let Err(e) = session.logout().await {
            log::warn!("Failed to logout IMAP session: {}", e);
        }

        // Don't return error - cleanup is best-effort
        Ok(())
    }

    /// Delete the Outbox copy of `message_id`; returns the folder and how many
    /// messages matched.
    async fn delete_by_message_id(
        session: &ImapClient<AsyncImapSessionWrapper>,
        message_id: &str,
    ) -> Result<(String, usize), ImapError> {
        let folder = session.target_folder(FolderTarget::Outbox).await?;
        session.select_folder(&folder).await?;
        // Not SEARCH HEADER: some servers answer it with no hits (see message_id_lookup).
        let uids =
            crate::imap::message_id_lookup::uids_with_message_id(session, message_id).await?;
        if !uids.is_empty() {
            session.delete_messages(&uids).await?;
        }
        Ok((folder, uids.len()))
    }

    /// Append a sent message to the IMAP Sent folder
    #[allow(dead_code)]
    async fn append_to_sent_folder(
        &self,
        account_email: &str,
        email_bytes: &[u8],
    ) -> Result<(), SmtpError> {
        // Get account to create IMAP session
        let account_service = self.account_service.lock().await;
        let account = account_service
            .get_account(account_email)
            .await
            .map_err(|_| SmtpError::AccountNotFound(account_email.to_string()))?;
        drop(account_service);

        // Create IMAP session for this account
        let session = self
            .imap_session_factory
            .create_session_for_account(&account)
            .await
            .map_err(|e| SmtpError::ConfigError(format!("Failed to create IMAP session: {}", e)))?;

        // Common Sent folder names to try
        let sent_folders = vec!["INBOX.Sent", "Sent", "Sent Items", "[Gmail]/Sent Mail"];

        let mut last_error = None;

        // Try each possible Sent folder name
        for folder in &sent_folders {
            // No flags for sent messages
            let flags: Vec<String> = vec![];
            match session.append(folder, email_bytes, &flags).await {
                Ok(_) => {
                    log::info!("Successfully saved sent email to folder: {}", folder);
                    // Log out so the server closes the IMAP session cleanly
                    if let Err(e) = session.logout().await {
                        log::warn!("Failed to logout IMAP session: {}", e);
                    }
                    return Ok(());
                }
                Err(e) => {
                    log::debug!("Failed to append to folder '{}': {}", folder, e);
                    last_error = Some(e);
                }
            }
        }

        // Log out so the server closes the IMAP session cleanly
        if let Err(e) = session.logout().await {
            log::warn!("Failed to logout IMAP session: {}", e);
        }

        // If all folders failed, return the last error
        if let Some(err) = last_error {
            Err(SmtpError::ConfigError(format!(
                "Could not save to Sent folder. Tried: {}. Last error: {}",
                sent_folders.join(", "),
                err
            )))
        } else {
            Err(SmtpError::ConfigError("No Sent folders to try".to_string()))
        }
    }
}
