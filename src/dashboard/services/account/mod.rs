// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

use super::account_store::{AccountStore, AccountStoreError, StoredAccount};
use super::connection_status::AccountConnectionStatus;
use super::connection_status_store::{ConnectionStatusStore, ConnectionStatusStoreError};
use super::encryption::{CredentialEncryption, EncryptionError};
use crate::imap::special_folders::{FolderTarget, SpecialUse};
use chrono::Utc;
use log::{debug, error, info, warn};
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqlitePool};
use thiserror::Error;

mod autoconfig;
mod connection;
mod db_sync;
mod records;
mod removal;

pub use db_sync::*;

#[derive(Error, Debug)]
pub enum AccountError {
    #[error("Mail is syncing. Wait for sync to finish and try again.")]
    SyncBusy,
    #[error("Finish sending queued mail or wait for running jobs before removing this account.")]
    WorkPending,
    #[error("Database error: {0}")]
    DatabaseError(#[from] sqlx::Error),
    #[error("Serialization error: {0}")]
    SerializationError(#[from] serde_json::Error),
    #[error("Account store error: {0}")]
    AccountStoreError(#[from] AccountStoreError),
    #[error("Connection status store error: {0}")]
    ConnectionStatusStoreError(#[from] ConnectionStatusStoreError),
    #[error("Account not found: {0}")]
    NotFound(String),
    #[error("Provider not supported: {0}")]
    ProviderNotSupported(String),
    #[error("Invalid email address: {0}")]
    InvalidEmail(String),
    #[error("Account operation failed: {0}")]
    OperationFailed(String),
    #[error("Credential encryption error: {0}")]
    EncryptionError(#[from] EncryptionError),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    // email_address is the primary identifier, serialized as both "id" and "email_address"
    pub email_address: String,
    // Alias for email_address, serialized as "id" for frontend compatibility
    #[serde(skip_deserializing, rename = "id")]
    pub id: String,
    // display_name is serialized as both "account_name" and "display_name"
    #[serde(rename = "account_name", alias = "display_name")]
    pub display_name: String,
    pub provider_type: Option<String>,
    pub imap_host: String,
    pub imap_port: i64,
    pub imap_user: String,
    #[serde(skip_serializing)] // Never serialize passwords
    pub imap_pass: String,
    pub imap_use_tls: bool,
    #[serde(default)]
    pub imap_use_starttls: bool,
    pub smtp_host: Option<String>,
    pub smtp_port: Option<i64>,
    pub smtp_user: Option<String>,
    #[serde(skip_serializing)]
    pub smtp_pass: Option<String>,
    pub smtp_use_tls: Option<bool>,
    pub smtp_use_starttls: Option<bool>,
    /// OAuth provider identifier (e.g., "microsoft"). If set, XOAUTH2 is used.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub oauth_provider: Option<String>,
    /// OAuth access token (never serialized to API responses).
    #[serde(skip_serializing, default)]
    pub oauth_access_token: Option<String>,
    /// OAuth refresh token (never serialized to API responses).
    #[serde(skip_serializing, default)]
    pub oauth_refresh_token: Option<String>,
    /// Unix timestamp when access token expires.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub oauth_token_expiry: Option<i64>,
    #[serde(default = "default_is_active")]
    pub is_active: bool,
    #[serde(default)]
    pub is_default: bool,
    // Connection status for IMAP and SMTP (optional, populated from separate store)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connection_status: Option<super::connection_status::AccountConnectionStatus>,
}

impl Account {
    /// Returns true if this account uses OAuth2 authentication.
    pub fn is_oauth(&self) -> bool {
        self.oauth_provider.is_some()
    }
}

// Default value function for is_active (defaults to true for new accounts)
fn default_is_active() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderTemplate {
    pub provider_type: String,
    pub display_name: String,
    pub domain_patterns: Vec<String>,
    pub imap_host: String,
    pub imap_port: i64,
    pub imap_use_tls: bool,
    pub imap_use_starttls: bool,
    pub smtp_host: String,
    pub smtp_port: i64,
    pub smtp_use_tls: bool,
    pub smtp_use_starttls: bool,
    pub supports_oauth: bool,
    pub oauth_provider: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoConfigResult {
    pub provider_found: bool,
    pub provider_type: Option<String>,
    pub display_name: Option<String>,
    pub imap_host: Option<String>,
    pub imap_port: Option<i64>,
    pub imap_use_tls: Option<bool>,
    pub imap_use_starttls: Option<bool>,
    pub smtp_host: Option<String>,
    pub smtp_port: Option<i64>,
    pub smtp_use_tls: Option<bool>,
    pub smtp_use_starttls: Option<bool>,
    pub supports_oauth: bool,
    pub oauth_provider: Option<String>,
}

pub struct AccountService {
    db_pool: Option<SqlitePool>,
    account_store: AccountStore,
    first_run: bool,
    connection_status_store: ConnectionStatusStore,
    /// Used to encrypt credentials before they are written to the SQLite cache.
    encryption: CredentialEncryption,
}

/// Credential columns of the `accounts` table, in the form they are stored in
/// the database (AES-256-GCM `ENC:v1:` when encryption is enabled).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DbCredentials {
    pub imap_pass: String,
    pub smtp_pass: Option<String>,
    pub oauth_access_token: Option<String>,
    pub oauth_refresh_token: Option<String>,
}

impl AccountService {
    pub fn new(config_path: &str) -> Self {
        // Derive connection status path from accounts config path
        let connection_status_path = if config_path.ends_with(".json") {
            config_path.replace(".json", "_connection_status.json")
        } else {
            format!("{}_connection_status.json", config_path)
        };

        Self {
            db_pool: None,
            first_run: false,
            account_store: AccountStore::new(config_path),
            connection_status_store: ConnectionStatusStore::new(&connection_status_path),
            encryption: CredentialEncryption::new(),
        }
    }

    /// Initialize the account service with database pool
    pub async fn initialize(&mut self, db_pool: SqlitePool) -> Result<(), AccountError> {
        self.db_pool = Some(db_pool);
        self.first_run = !self.account_store.exists()?;
        if self.first_run {
            self.migrate_accounts_from_db().await?;
            self.account_store.initialize().await?;
        }
        self.connection_status_store.initialize().await?;
        if let Some(email) = self.account_store.load_config().await?.pending_removal {
            self.delete_account(&email).await?;
        }

        // Sync accounts FROM file storage TO database
        if let Err(e) = self.sync_accounts_to_db().await {
            warn!("Failed to sync accounts to database: {}", e);
        }

        // Encrypt any plaintext credentials still present in the database
        // (rows from older versions or accounts no longer in accounts.json).
        if let Some(db) = self.db_pool.as_ref() {
            if let Err(e) = reencrypt_plaintext_db_credentials(db, &self.encryption).await {
                warn!("Failed to encrypt plaintext credentials in database: {}", e);
            }
        }

        info!("Account service initialized with file-based storage");
        Ok(())
    }

    /// Create account from environment variables if no accounts exist
    pub async fn ensure_default_account_from_env(
        &mut self,
        settings: &crate::config::Settings,
    ) -> Result<(), AccountError> {
        use crate::dashboard::services::account_store::{ImapConfig, StoredAccount};
        use chrono::Utc;

        // Environment bootstrap is also first-run only. An empty saved list is intentional.
        if !self.first_run {
            return Ok(());
        }
        self.first_run = false;
        // Check if we already have accounts
        let existing_accounts = self.account_store.list_accounts().await?;
        if !existing_accounts.is_empty() {
            debug!("Accounts already exist, skipping environment auto-configuration");
            return Ok(());
        }

        // Check if IMAP credentials are provided in environment
        if settings.imap_user.is_empty() || settings.imap_pass.is_empty() {
            debug!("No IMAP credentials in environment, skipping auto-configuration");
            return Ok(());
        }

        info!("No accounts found, creating default account from environment variables");

        // Extract email address from IMAP user (often it's the full email)
        let email_address = if settings.imap_user.contains('@') {
            settings.imap_user.clone()
        } else {
            format!("{}@{}", settings.imap_user, settings.imap_host)
        };

        // Create account from environment variables (email_address is the primary identifier)
        let account = StoredAccount {
            display_name: format!("Default ({})", email_address),
            email_address: email_address.clone(),
            provider_type: Some("custom".to_string()),
            imap: ImapConfig {
                host: settings.imap_host.clone(),
                port: settings.imap_port,
                username: settings.imap_user.clone(),
                password: settings.imap_pass.clone(),
                use_tls: true,
                use_starttls: false,
            },
            smtp: None,
            oauth_provider: None,
            oauth_access_token: None,
            oauth_refresh_token: None,
            oauth_token_expiry: None,
            is_active: true,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };

        match self.account_store.add_account(account.clone()).await {
            Ok(()) => {
                // Set as default account
                if let Err(e) = self
                    .account_store
                    .set_default_account(&account.email_address)
                    .await
                {
                    warn!("Failed to set default account: {}", e);
                }
                info!(
                    "Successfully created default account from environment: {}",
                    account.email_address
                );

                // Sync to database cache so the account is immediately available for email operations
                if let Err(e) = self.sync_accounts_to_db().await {
                    warn!("Failed to sync new account to database cache: {}", e);
                    // Don't fail the account creation, but warn about it
                }

                Ok(())
            }
            Err(e) => {
                error!("Failed to create default account from environment: {}", e);
                Err(AccountError::OperationFailed(e.to_string()))
            }
        }
    }

    /// Get database pool or return error (only used for provider templates now)
    fn db(&self) -> Result<&SqlitePool, AccountError> {
        self.db_pool
            .as_ref()
            .ok_or_else(|| AccountError::OperationFailed("Database not initialized".to_string()))
    }

    /// Convert StoredAccount to Account (for API responses)
    fn stored_to_account(stored: StoredAccount) -> Account {
        Account {
            email_address: stored.email_address.clone(),
            id: stored.email_address, // Set id to match email_address for frontend
            display_name: stored.display_name,
            provider_type: stored.provider_type,
            imap_host: stored.imap.host,
            imap_port: stored.imap.port as i64,
            imap_user: stored.imap.username,
            imap_pass: stored.imap.password,
            imap_use_tls: stored.imap.use_tls,
            imap_use_starttls: stored.imap.use_starttls,
            smtp_host: stored.smtp.as_ref().map(|s| s.host.clone()),
            smtp_port: stored.smtp.as_ref().map(|s| s.port as i64),
            smtp_user: stored.smtp.as_ref().map(|s| s.username.clone()),
            smtp_pass: stored.smtp.as_ref().map(|s| s.password.clone()),
            smtp_use_tls: stored.smtp.as_ref().map(|s| s.use_tls),
            smtp_use_starttls: stored.smtp.as_ref().map(|s| s.use_starttls),
            oauth_provider: stored.oauth_provider,
            oauth_access_token: stored.oauth_access_token,
            oauth_refresh_token: stored.oauth_refresh_token,
            oauth_token_expiry: stored.oauth_token_expiry,
            is_active: stored.is_active,
            is_default: false, // Will be set based on config default_account_id
            connection_status: None, // Will be populated from ConnectionStatusStore
        }
    }
}

#[cfg(test)]
mod db_credential_encryption_tests;
#[cfg(test)]
mod removal_tests;
