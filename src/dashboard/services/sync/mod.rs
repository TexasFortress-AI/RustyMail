// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

use crate::dashboard::services::account::AccountService;
use crate::dashboard::services::cache::{CacheService, SyncStatus};
use crate::imap::error::ImapError;
use crate::prelude::CloneableImapSessionFactory;
use log::{debug, error, info, warn};
use std::sync::Arc;
use std::time::Duration;
use thiserror::Error;
use tokio::sync::Mutex as TokioMutex;
use tokio::time;

mod flag_sync;
mod folder_sync;
mod session_sync;

#[derive(Error, Debug)]
pub enum SyncError {
    #[error("IMAP error: {0}")]
    ImapError(#[from] ImapError),
    #[error("Cache error: {0}")]
    CacheError(String),
    #[error("Sync cancelled")]
    Cancelled,
    #[error("Account error: {0}")]
    AccountError(String),
}

pub struct SyncService {
    imap_factory: CloneableImapSessionFactory,
    cache_service: Arc<CacheService>,
    account_service: Arc<TokioMutex<AccountService>>,
    sync_interval: Duration,
}

impl SyncService {
    pub fn new(
        imap_factory: CloneableImapSessionFactory,
        cache_service: Arc<CacheService>,
        account_service: Arc<TokioMutex<AccountService>>,
        sync_interval_seconds: u64,
    ) -> Self {
        Self {
            imap_factory,
            cache_service,
            account_service,
            sync_interval: Duration::from_secs(sync_interval_seconds),
        }
    }

    /// Start the background sync task
    pub fn start_background_sync(self: Arc<Self>) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut interval = time::interval(self.sync_interval);
            interval.tick().await; // Skip the first immediate tick

            loop {
                interval.tick().await;

                // Get all accounts for background sync
                let account_service = self.account_service.lock().await;
                match account_service.list_accounts().await {
                    Ok(accounts) => {
                        let account_emails: Vec<String> =
                            accounts.iter().map(|a| a.email_address.clone()).collect();
                        drop(account_service); // Release lock before sync

                        if account_emails.is_empty() {
                            debug!("No accounts configured, skipping background sync");
                            continue;
                        }

                        // Sync all accounts
                        for account_email in account_emails {
                            if let Err(e) = self.sync_all_folders(&account_email).await {
                                error!(
                                    "Background sync failed for account {}: {}",
                                    account_email, e
                                );
                            }
                        }
                    }
                    Err(e) => {
                        drop(account_service);
                        error!("Failed to list accounts for background sync: {}", e);
                    }
                }
            }
        })
    }

    /// Sync all folders for a specific account
    pub async fn sync_all_folders(&self, account_id: &str) -> Result<(), SyncError> {
        info!(
            "Starting email sync for all folders for account: {}",
            account_id
        );

        // Get account credentials
        let account_service = self.account_service.lock().await;
        let account = account_service
            .get_account(account_id)
            .await
            .map_err(|e| SyncError::AccountError(format!("Failed to get account: {}", e)))?;
        drop(account_service); // Release lock before creating session

        // Try to create session and record connection status
        let session = match self.imap_factory.create_session_for_account(&account).await {
            Ok(s) => {
                // Record successful IMAP connection
                let account_service = self.account_service.lock().await;
                if let Err(e) = account_service
                    .update_imap_status(
                        account_id,
                        true,
                        format!("Successfully connected to {}", account.imap_host),
                    )
                    .await
                {
                    warn!("Failed to update IMAP connection status: {}", e);
                }
                drop(account_service);
                s
            }
            Err(e) => {
                // Record failed IMAP connection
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

        let folders = session.list_folders().await?;

        // Reuse one session for all folders rather than logging in once per folder
        for folder in folders {
            if let Err(e) = self
                .sync_folder_with_session(account_id, &folder, &session)
                .await
            {
                warn!(
                    "Failed to sync folder {} for account {}: {}",
                    folder, account_id, e
                );
                // Continue with other folders even if one fails
            }
        }

        // Log out so the server closes the IMAP session cleanly
        if let Err(e) = session.logout().await {
            warn!("Failed to logout IMAP session: {}", e);
        }

        info!(
            "Email sync completed for all folders for account: {}",
            account_id
        );
        Ok(())
    }

    /// Sync a specific folder for a specific account
    pub async fn sync_folder(&self, account_id: &str, folder_name: &str) -> Result<(), SyncError> {
        self.sync_folder_with_limit(account_id, folder_name, None)
            .await
    }

    /// Sync a specific folder with a provided session (to prevent creating multiple sessions)
    async fn sync_folder_with_session(
        &self,
        account_id: &str,
        folder_name: &str,
        session: &crate::imap::client::ImapClient<crate::imap::session::AsyncImapSessionWrapper>,
    ) -> Result<(), SyncError> {
        self.sync_folder_with_session_and_limit(account_id, folder_name, session, None)
            .await
    }

    pub async fn full_sync_folder(
        &self,
        account_id: &str,
        folder_name: &str,
    ) -> Result<(), SyncError> {
        info!(
            "Performing full sync of folder: {} for account: {}",
            folder_name, account_id
        );

        // Clear the folder cache
        if let Err(e) = self
            .cache_service
            .clear_folder_cache(folder_name, account_id)
            .await
        {
            error!("Failed to clear folder cache: {}", e);
        }

        // Perform full sync without limit
        self.sync_folder_with_limit(account_id, folder_name, None)
            .await
    }

    /// Handle IMAP IDLE for real-time updates for a specific account
    pub async fn start_idle_monitoring(
        &self,
        account_id: &str,
        folder_name: &str,
    ) -> Result<(), SyncError> {
        debug!(
            "Starting IDLE monitoring for folder: {} for account: {}",
            folder_name, account_id
        );

        // Get account credentials
        let account_service = self.account_service.lock().await;
        let account = account_service
            .get_account(account_id)
            .await
            .map_err(|e| SyncError::AccountError(format!("Failed to get account: {}", e)))?;
        drop(account_service); // Release lock before creating session

        // Try to create session and record connection status
        let session = match self.imap_factory.create_session_for_account(&account).await {
            Ok(s) => {
                // Record successful IMAP connection
                let account_service = self.account_service.lock().await;
                if let Err(e) = account_service
                    .update_imap_status(
                        account_id,
                        true,
                        format!("Successfully connected to {} for IDLE", account.imap_host),
                    )
                    .await
                {
                    warn!("Failed to update IMAP connection status: {}", e);
                }
                drop(account_service);
                s
            }
            Err(e) => {
                // Record failed IMAP connection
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

        // Select the folder
        session.select_folder(folder_name).await?;

        // Note: IMAP IDLE implementation would go here
        // This requires keeping a persistent connection and handling IDLE responses
        // For now, we'll rely on periodic sync

        warn!("IDLE monitoring not yet implemented, using periodic sync");

        // IMPORTANT: Explicitly logout since we're not actually using IDLE
        if let Err(e) = session.logout().await {
            warn!("Failed to logout IMAP session: {}", e);
        }

        Ok(())
    }
}
