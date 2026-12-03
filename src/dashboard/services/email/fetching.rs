// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! EmailService: searching and fetching messages, from the cache or the server.

use super::*;

impl EmailService {
    /// Search for emails in a specific folder for a specific account
    pub async fn search_emails_for_account(
        &self,
        folder: &str,
        criteria: &str,
        account_id: &str,
    ) -> Result<Vec<u32>, EmailServiceError> {
        debug!(
            "Searching emails in folder '{}' with criteria: {} for account {}",
            folder, criteria, account_id
        );

        // Get account credentials
        let account = self.get_account(account_id).await?;

        // Create session with account-specific credentials and record connection status
        let session = self
            .create_session_with_status(&account, account_id, "search")
            .await?;

        // Select the folder first
        session.select_folder(folder).await?;

        // Search for emails
        let uids = session.search_emails(criteria).await?;

        // Log out so the server closes the IMAP session cleanly
        if let Err(e) = session.logout().await {
            warn!("Failed to logout IMAP session: {}", e);
        }

        info!(
            "Found {} emails matching criteria for account {}",
            uids.len(),
            account_id
        );
        Ok(uids)
    }

    /// Search for emails in a specific folder (uses default account)
    pub async fn search_emails(
        &self,
        folder: &str,
        criteria: &str,
    ) -> Result<Vec<u32>, EmailServiceError> {
        debug!(
            "Searching emails in folder '{}' with criteria: {}",
            folder, criteria
        );

        let session = self.imap_factory.create_session().await.map_err(|e| {
            EmailServiceError::ConnectionError(format!("Failed to create session: {}", e))
        })?;

        // Select the folder first
        session.select_folder(folder).await?;

        // Search for emails
        let uids = session.search_emails(criteria).await?;

        // Log out so the server closes the IMAP session cleanly
        if let Err(e) = session.logout().await {
            warn!("Failed to logout IMAP session: {}", e);
        }

        info!("Found {} emails matching criteria", uids.len());
        Ok(uids)
    }

    /// Fetch emails by their UIDs for a specific account
    pub async fn fetch_emails_for_account(
        &self,
        folder: &str,
        uids: &[u32],
        account_id: &str,
    ) -> Result<Vec<Email>, EmailServiceError> {
        debug!(
            "Fetching {} emails from folder '{}' for account {}",
            uids.len(),
            folder,
            account_id
        );

        if uids.is_empty() {
            return Ok(Vec::new());
        }

        // Get account credentials
        let account = self.get_account(account_id).await?;

        let mut emails = Vec::new();
        let mut uids_to_fetch = Vec::new();

        // Use the email address directly for caching
        let account_email = &account.email_address;

        // Check cache first if available
        if let Some(cache) = &self.cache_service {
            for &uid in uids {
                match cache.get_cached_email(folder, uid, account_email).await {
                    Ok(Some(cached_email)) => {
                        debug!("Email {} found in cache", uid);
                        emails.push(self.cached_email_to_email(cached_email));
                    }
                    Ok(None) => {
                        debug!("Email {} not in cache, will fetch from IMAP", uid);
                        uids_to_fetch.push(uid);
                    }
                    Err(e) => {
                        warn!("Cache error for email {}: {}", uid, e);
                        uids_to_fetch.push(uid);
                    }
                }
            }
        } else {
            uids_to_fetch = uids.to_vec();
        }

        // Fetch emails from IMAP
        if !uids_to_fetch.is_empty() {
            // Create session with connection status recording
            let session = self
                .create_session_with_status(&account, account_id, "fetch")
                .await?;

            // Select the folder first
            session.select_folder(folder).await?;

            // Fetch the emails
            let fetched_emails = session.fetch_emails(&uids_to_fetch).await?;

            // Cache emails with account_id support
            if let Some(cache) = &self.cache_service {
                for email in &fetched_emails {
                    if let Err(e) = cache.cache_email(folder, email, account_email).await {
                        warn!("Failed to cache email {}: {}", email.uid, e);
                    }
                }
            }

            emails.extend(fetched_emails);

            // Log out so the server closes the IMAP session cleanly
            if let Err(e) = session.logout().await {
                warn!("Failed to logout IMAP session: {}", e);
            }
        }

        info!(
            "Fetched {} emails for account {} ({} from cache, {} from IMAP)",
            emails.len(),
            account_id,
            uids.len() - uids_to_fetch.len(),
            uids_to_fetch.len()
        );
        Ok(emails)
    }

    /// Fetch emails by their UIDs (uses default account)
    /// DEPRECATED: Use fetch_emails_for_account instead for proper multi-account support
    #[allow(dead_code)]
    pub async fn fetch_emails(
        &self,
        folder: &str,
        uids: &[u32],
    ) -> Result<Vec<Email>, EmailServiceError> {
        debug!("Fetching {} emails from folder '{}'", uids.len(), folder);

        if uids.is_empty() {
            return Ok(Vec::new());
        }

        // NOTE: This method doesn't support caching properly because it lacks account_id context
        // Fetching directly from IMAP without cache
        let session = self.imap_factory.create_session().await.map_err(|e| {
            EmailServiceError::ConnectionError(format!("Failed to create session: {}", e))
        })?;

        // Select the folder first
        session.select_folder(folder).await?;

        // Fetch the emails
        let emails = session.fetch_emails(uids).await?;

        // Log out so the server closes the IMAP session cleanly
        if let Err(e) = session.logout().await {
            warn!("Failed to logout IMAP session: {}", e);
        }

        info!(
            "Fetched {} emails from IMAP (no cache support)",
            emails.len()
        );
        Ok(emails)
    }

    /// Get recent emails from inbox
    pub async fn get_recent_inbox_emails(
        &self,
        limit: usize,
    ) -> Result<Vec<Email>, EmailServiceError> {
        debug!("Getting recent {} emails from INBOX", limit);

        let session = self.imap_factory.create_session().await.map_err(|e| {
            EmailServiceError::ConnectionError(format!("Failed to create session: {}", e))
        })?;

        // Select INBOX
        session.select_folder("INBOX").await?;

        // Search for all emails (or use a more specific criteria)
        let all_uids = session.search_emails("ALL").await?;

        if all_uids.is_empty() {
            info!("No emails found in INBOX");
            return Ok(Vec::new());
        }

        // Get the most recent UIDs (last N from the list)
        let recent_uids: Vec<u32> = all_uids.iter().rev().take(limit).copied().collect();

        // Fetch the emails
        let emails = session.fetch_emails(&recent_uids).await?;

        // Log out so the server closes the IMAP session cleanly
        if let Err(e) = session.logout().await {
            warn!("Failed to logout IMAP session: {}", e);
        }

        info!("Fetched {} recent emails from INBOX", emails.len());
        Ok(emails)
    }

    /// Get unread emails from inbox
    pub async fn get_unread_emails(&self) -> Result<Vec<Email>, EmailServiceError> {
        debug!("Getting unread emails from INBOX");

        let session = self.imap_factory.create_session().await.map_err(|e| {
            EmailServiceError::ConnectionError(format!("Failed to create session: {}", e))
        })?;

        // Select INBOX
        session.select_folder("INBOX").await?;

        // Search for unread emails
        let unread_uids = session.search_emails("UNSEEN").await?;

        if unread_uids.is_empty() {
            info!("No unread emails found");
            return Ok(Vec::new());
        }

        // Fetch the emails
        let emails = session.fetch_emails(&unread_uids).await?;

        // Log out so the server closes the IMAP session cleanly
        if let Err(e) = session.logout().await {
            warn!("Failed to logout IMAP session: {}", e);
        }

        info!("Fetched {} unread emails", emails.len());
        Ok(emails)
    }

    /// Convert CachedEmail to Email
    pub(super) fn cached_email_to_email(&self, cached: CachedEmail) -> Email {
        use crate::imap::types::{Address, Envelope};

        // Reconstruct envelope from cached data
        let envelope = Some(Envelope {
            date: None, // Date string not stored separately
            subject: cached.subject.clone(),
            from: if let Some(from_str) = &cached.from_address {
                // Parse email address
                let parts: Vec<&str> = from_str.split('@').collect();
                vec![Address {
                    name: cached.from_name.clone(),
                    mailbox: parts.first().map(|s| s.to_string()),
                    host: parts.get(1).map(|s| s.to_string()),
                }]
            } else {
                Vec::new()
            },
            to: cached
                .to_addresses
                .iter()
                .map(|addr| {
                    let parts: Vec<&str> = addr.split('@').collect();
                    Address {
                        name: None,
                        mailbox: parts.first().map(|s| s.to_string()),
                        host: parts.get(1).map(|s| s.to_string()),
                    }
                })
                .collect(),
            cc: cached
                .cc_addresses
                .iter()
                .map(|addr| {
                    let parts: Vec<&str> = addr.split('@').collect();
                    Address {
                        name: None,
                        mailbox: parts.first().map(|s| s.to_string()),
                        host: parts.get(1).map(|s| s.to_string()),
                    }
                })
                .collect(),
            bcc: Vec::new(),
            reply_to: Vec::new(),
            in_reply_to: None,
            message_id: cached.message_id.clone(),
        });

        Email {
            uid: cached.uid,
            flags: cached.flags,
            internal_date: cached.internal_date,
            envelope,
            body: None, // Body loaded on demand
            mime_parts: Vec::new(),
            text_body: cached.body_text,
            html_body: cached.body_html,
            attachments: Vec::new(), // Attachments loaded separately
        }
    }
}
