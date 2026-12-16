// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! EmailService: fetching a message with its attachments saved to disk.

use super::*;

impl EmailService {
    /// Fetch a single email with full body and save its attachments
    /// This is called when the user views an email (lazy loading)
    pub async fn fetch_email_with_attachments(
        &self,
        folder: &str,
        uid: u32,
        account_id: &str,
    ) -> Result<(Email, Vec<AttachmentInfo>), EmailServiceError> {
        debug!(
            "Fetching email {} from folder '{}' with attachments for account {}",
            uid, folder, account_id
        );

        // Get account
        let account = self.get_account(account_id).await?;
        let account_email = &account.email_address;

        // Get database pool from cache service
        let db_pool = self
            .cache_service
            .as_ref()
            .and_then(|cache| cache.db_pool.as_ref())
            .ok_or(EmailServiceError::CacheServiceNotAvailable)?;

        // First, try to get the email from cache to get its message_id
        let cached_email = if let Some(cache) = &self.cache_service {
            cache
                .get_cached_email(folder, uid, account_email)
                .await
                .ok()
                .flatten()
        } else {
            None
        };

        // Get message_id from cached email if available
        let message_id = if let Some(ref cached) = cached_email {
            cached.message_id.clone()
        } else {
            None
        };

        // Check if attachments already exist in database
        if let Some(ref msg_id) = message_id {
            let existing_attachments =
                attachment_storage::get_attachments_metadata(db_pool, account_email, msg_id)
                    .await?;

            // Rows alone are not enough: sync records attachments as metadata only.
            if crate::dashboard::services::attachment_presence::all_downloaded(
                &existing_attachments,
            ) {
                debug!(
                    "Attachments already cached for email {}, returning {} attachments",
                    uid,
                    existing_attachments.len()
                );
                // Return the cached email (reconstruct it)
                let email = if let Some(cached) = cached_email {
                    self.cached_email_to_email(cached)
                } else {
                    // Shouldn't happen, but fetch if needed
                    let emails = self
                        .fetch_emails_for_account(folder, &[uid], account_id)
                        .await?;
                    emails.into_iter().next().ok_or_else(|| {
                        EmailServiceError::ConnectionError(format!("Email {} not found", uid))
                    })?
                };
                return Ok((email, existing_attachments));
            }
        }

        // Attachments not in database, fetch full email from IMAP
        debug!(
            "Attachments not cached, fetching full email from IMAP for uid {}",
            uid
        );
        let session = self
            .create_session_with_status(&account, account_id, "fetch with attachments")
            .await?;

        session.select_folder(folder).await?;
        let emails = session.fetch_emails(&[uid]).await?;
        let mut email = emails.into_iter().next().ok_or_else(|| {
            EmailServiceError::ConnectionError(format!("Email {} not found", uid))
        })?;

        // Ensure the email has a message_id (or generate one)
        let message_id = attachment_storage::ensure_message_id(&email, account_email);

        // Save attachments to filesystem and database
        let mut attachment_infos = Vec::new();
        for (index, attachment) in email.attachments.iter().enumerate() {
            match attachment_storage::save_attachment_at(
                db_pool,
                account_email,
                &message_id,
                attachment,
                index,
            )
            .await
            {
                Ok(info) => {
                    debug!("Saved attachment: {}", info.filename);
                    attachment_infos.push(info);
                }
                Err(e) => {
                    warn!("Failed to save attachment: {}", e);
                    // Continue processing other attachments even if one fails
                }
            }
        }

        // Update the email's envelope to ensure message_id is set
        if let Some(ref mut envelope) = email.envelope {
            if envelope.message_id.is_none() {
                envelope.message_id = Some(message_id.clone());
            }
        }

        // Log out so the server closes the IMAP session cleanly
        if let Err(e) = session.logout().await {
            warn!("Failed to logout IMAP session: {}", e);
        }

        info!(
            "Fetched email {} with {} attachments for account {}",
            uid,
            attachment_infos.len(),
            account_id
        );
        Ok((email, attachment_infos))
    }
}
