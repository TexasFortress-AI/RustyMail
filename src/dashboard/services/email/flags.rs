// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! EmailService: read, unread and deleted flags; deleting, undeleting and expunging.

use super::*;

impl EmailService {
    /// Mark email(s) as read (adds \\Seen flag) for the given account
    pub async fn mark_as_read_for_account(
        &self,
        folder: &str,
        uids: &[u32],
        account_id: &str,
    ) -> Result<(), EmailServiceError> {
        debug!("Marking {} emails as read in {}", uids.len(), folder);

        let client = self
            .open_folder_for_account(folder, account_id, "mark as read")
            .await?;
        let result = client
            .store_flags(uids, FlagOperation::Add, &["\\Seen".to_string()])
            .await;
        Self::logout_session(&client).await;
        result?;

        // Note: Cache will be invalidated naturally on next access
        info!("Successfully marked {} emails as read", uids.len());
        Ok(())
    }

    /// Mark email(s) as unread (removes \\Seen flag) for the given account
    pub async fn mark_as_unread_for_account(
        &self,
        folder: &str,
        uids: &[u32],
        account_id: &str,
    ) -> Result<(), EmailServiceError> {
        debug!("Marking {} emails as unread in {}", uids.len(), folder);

        let client = self
            .open_folder_for_account(folder, account_id, "mark as unread")
            .await?;
        let result = client
            .store_flags(uids, FlagOperation::Remove, &["\\Seen".to_string()])
            .await;
        Self::logout_session(&client).await;
        result?;

        // Note: Cache will be invalidated naturally on next access
        info!("Successfully marked {} emails as unread", uids.len());
        Ok(())
    }

    /// Mark email(s) as deleted (sets \\Deleted flag) for the given account
    pub async fn mark_as_deleted_for_account(
        &self,
        folder: &str,
        uids: &[u32],
        account_id: &str,
    ) -> Result<(), EmailServiceError> {
        debug!("Marking {} emails as deleted in {}", uids.len(), folder);

        let client = self
            .open_folder_for_account(folder, account_id, "mark as deleted")
            .await?;
        let result = client.mark_as_deleted(uids).await;
        Self::logout_session(&client).await;
        result?;

        // Note: Cache will be invalidated naturally on next access
        info!("Successfully marked {} emails as deleted", uids.len());
        Ok(())
    }

    /// Permanently delete messages for a specific account with attachment cleanup
    /// This method ensures that when emails are deleted, their attachments are also removed
    pub async fn delete_messages_for_account(
        &self,
        folder: &str,
        uids: &[u32],
        account_id: &str,
    ) -> Result<(), EmailServiceError> {
        debug!(
            "Deleting {} messages in {} for account {} with attachment cleanup",
            uids.len(),
            folder,
            account_id
        );

        if uids.is_empty() {
            return Ok(());
        }

        // Get account
        let account = self.get_account(account_id).await?;
        let account_email = &account.email_address;

        // Get database pool for attachment cleanup
        let db_pool = self
            .cache_service
            .as_ref()
            .and_then(|cache| cache.db_pool.as_ref());

        // If we have database access, clean up attachments
        if let Some(db_pool) = db_pool {
            // Fetch emails to get their message_ids
            let emails = self
                .fetch_emails_for_account(folder, uids, account_id)
                .await?;

            // Delete attachments for each email
            for email in &emails {
                let message_id = attachment_storage::ensure_message_id(email, account_email);

                match attachment_storage::delete_attachments_for_email(
                    db_pool,
                    &message_id,
                    account_email,
                )
                .await
                {
                    Ok(_) => {
                        debug!(
                            "Deleted attachments for email UID {} (message_id: {})",
                            email.uid, message_id
                        );
                    }
                    Err(e) => {
                        // Log warning but continue - attachment deletion shouldn't prevent email deletion
                        warn!(
                            "Failed to delete attachments for email UID {}: {}",
                            email.uid, e
                        );
                    }
                }
            }
        } else {
            warn!("Database not available for attachment cleanup");
        }

        // Delete emails from IMAP with connection status recording
        let client = self
            .create_session_with_status(&account, account_id, "delete")
            .await?;

        // A targeted delete (UID EXPUNGE): a plain EXPUNGE would also remove
        // every other message in the folder already flagged \Deleted.
        client.select_folder(folder).await?;
        client.delete_messages(uids).await?;
        self.forget_cached(account_email, folder, uids).await;

        // Log out so the server closes the IMAP session cleanly
        if let Err(e) = client.logout().await {
            warn!("Failed to logout IMAP session: {}", e);
        }

        info!(
            "Successfully deleted {} messages with attachments for account {}",
            uids.len(),
            account_id
        );
        Ok(())
    }

    /// Remove the \\Deleted flag from email(s) for the given account
    pub async fn undelete_messages_for_account(
        &self,
        folder: &str,
        uids: &[u32],
        account_id: &str,
    ) -> Result<(), EmailServiceError> {
        debug!("Undeleting {} messages in {}", uids.len(), folder);

        let client = self
            .open_folder_for_account(folder, account_id, "undelete")
            .await?;
        let result = client.undelete_messages(uids).await;
        Self::logout_session(&client).await;
        result?;

        info!("Successfully undeleted {} messages", uids.len());
        Ok(())
    }

    /// Expunge deleted messages from a folder of the given account
    pub async fn expunge_for_account(
        &self,
        folder: &str,
        account_id: &str,
    ) -> Result<(), EmailServiceError> {
        debug!("Expunging deleted messages from {}", folder);

        let client = self
            .open_folder_for_account(folder, account_id, "expunge")
            .await?;
        let result = client.expunge().await;
        Self::logout_session(&client).await;
        result?;

        info!("Successfully expunged messages from {}", folder);
        Ok(())
    }
}
