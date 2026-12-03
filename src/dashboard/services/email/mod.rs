// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

use crate::connection_pool::ConnectionPool;
use crate::dashboard::services::account::{Account, AccountError, AccountService};
use crate::dashboard::services::attachment_storage::{self, AttachmentError, AttachmentInfo};
use crate::dashboard::services::cache::{CacheService, CachedEmail};
use crate::imap::error::ImapError;
use crate::imap::types::Email;
use crate::imap::types::FlagOperation;
use crate::imap::verified_move::MoveVerifier;
use crate::prelude::CloneableImapSessionFactory;
use log::{debug, info, warn};
use std::sync::Arc;
use thiserror::Error;
use tokio::sync::Mutex as TokioMutex;

mod attachments;
mod fetching;
mod flags;
mod folders;
mod moves;

#[derive(Error, Debug)]
pub enum EmailServiceError {
    #[error("IMAP error: {0}")]
    ImapError(#[from] ImapError),
    #[error("Connection pool error: {0}")]
    ConnectionError(String),
    #[error("No IMAP connection available")]
    NoConnection,
    #[error("Account error: {0}")]
    AccountError(#[from] AccountError),
    #[error("Account not found: {0}")]
    AccountNotFound(String),
    #[error("Attachment error: {0}")]
    AttachmentError(#[from] AttachmentError),
    #[error("Cache service not available")]
    CacheServiceNotAvailable,
}

/// IMAP client bound to one account's credentials
type AccountImapClient =
    crate::imap::client::ImapClient<crate::imap::session::AsyncImapSessionWrapper>;

#[allow(dead_code)]
pub struct EmailService {
    imap_factory: CloneableImapSessionFactory,
    connection_pool: Arc<ConnectionPool>,
    cache_service: Option<Arc<CacheService>>,
    account_service: Option<Arc<TokioMutex<AccountService>>>,
}

impl EmailService {
    pub fn new(
        imap_factory: CloneableImapSessionFactory,
        connection_pool: Arc<ConnectionPool>,
    ) -> Self {
        Self {
            imap_factory,
            connection_pool,
            cache_service: None,
            account_service: None,
        }
    }

    pub fn with_cache(mut self, cache_service: Arc<CacheService>) -> Self {
        self.cache_service = Some(cache_service);
        self
    }

    pub fn with_account_service(
        mut self,
        account_service: Arc<TokioMutex<AccountService>>,
    ) -> Self {
        self.account_service = Some(account_service);
        self
    }

    /// Get account by ID from AccountService
    async fn get_account(&self, account_id: &str) -> Result<Account, EmailServiceError> {
        let account_service = self.account_service.as_ref().ok_or_else(|| {
            EmailServiceError::AccountNotFound("Account service not available".to_string())
        })?;

        let account_service = account_service.lock().await;
        let account = account_service.get_account(account_id).await?;
        Ok(account)
    }

    /// Create an IMAP session for an account and record connection status (success or failure)
    async fn create_session_with_status(
        &self,
        account: &Account,
        account_id: &str,
        operation: &str,
    ) -> Result<
        crate::imap::client::ImapClient<crate::imap::session::AsyncImapSessionWrapper>,
        EmailServiceError,
    > {
        match self.imap_factory.create_session_for_account(account).await {
            Ok(s) => {
                if let Some(account_service) = &self.account_service {
                    let account_service = account_service.lock().await;
                    if let Err(e) = account_service
                        .update_imap_status(
                            account_id,
                            true,
                            format!(
                                "Successfully connected to {} for {}",
                                account.imap_host, operation
                            ),
                        )
                        .await
                    {
                        warn!("Failed to update IMAP connection status: {}", e);
                    }
                }
                Ok(s)
            }
            Err(e) => {
                if let Some(account_service) = &self.account_service {
                    let account_service = account_service.lock().await;
                    if let Err(status_err) = account_service
                        .update_imap_status(account_id, false, e.to_string())
                        .await
                    {
                        warn!("Failed to update IMAP connection status: {}", status_err);
                    }
                }
                Err(EmailServiceError::ConnectionError(format!(
                    "Failed to create session for account {}: {}",
                    account_id, e
                )))
            }
        }
    }

    /// Open a session for the account with `folder` selected
    async fn open_folder_for_account(
        &self,
        folder: &str,
        account_id: &str,
        operation: &str,
    ) -> Result<AccountImapClient, EmailServiceError> {
        let account = self.get_account(account_id).await?;
        let client = self
            .create_session_with_status(&account, account_id, operation)
            .await?;
        if let Err(e) = client.select_folder(folder).await {
            Self::logout_session(&client).await;
            return Err(e.into());
        }
        Ok(client)
    }

    /// Drop cached rows of messages that just left `folder` on the server, so
    /// the cache does not show them there until the next full sync.
    async fn forget_cached(&self, account_email: &str, folder: &str, uids: &[u32]) {
        let Some(cache) = &self.cache_service else {
            return;
        };
        if let Err(e) = cache
            .delete_emails_by_uids(folder, uids, account_email)
            .await
        {
            warn!(
                "Failed to drop cached messages {:?} in {}: {}",
                uids, folder, e
            );
        }
    }

    /// Log out so the server closes the IMAP session cleanly
    async fn logout_session(client: &AccountImapClient) {
        if let Err(e) = client.logout().await {
            warn!("Failed to logout IMAP session: {}", e);
        }
    }
}
