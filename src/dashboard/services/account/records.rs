// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Account records: create, read, update, delete, the default account, OAuth tokens.

use super::*;

impl AccountService {
    /// Create a new account
    pub async fn create_account(&self, account: Account) -> Result<String, AccountError> {
        // Use email address as the account ID for consistency
        let stored_account = StoredAccount {
            display_name: account.display_name.clone(),
            email_address: account.email_address.clone(),
            provider_type: account.provider_type.clone(),
            imap: crate::dashboard::services::account_store::ImapConfig {
                host: account.imap_host.clone(),
                port: account.imap_port as u16,
                username: account.imap_user.clone(),
                password: account.imap_pass.clone(),
                use_tls: account.imap_use_tls,
                use_starttls: account.imap_use_starttls,
            },
            smtp: account.smtp_host.as_ref().map(|host| {
                crate::dashboard::services::account_store::SmtpConfig {
                    host: host.clone(),
                    port: account.smtp_port.unwrap_or(587) as u16,
                    username: account.smtp_user.clone().unwrap_or_default(),
                    password: account.smtp_pass.clone().unwrap_or_default(),
                    use_tls: account.smtp_use_tls.unwrap_or(true),
                    use_starttls: account.smtp_use_starttls.unwrap_or(true),
                }
            }),
            oauth_provider: account.oauth_provider.clone(),
            oauth_access_token: account.oauth_access_token.clone(),
            oauth_refresh_token: account.oauth_refresh_token.clone(),
            oauth_token_expiry: account.oauth_token_expiry,
            is_active: account.is_active,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };

        // Clone email_address before moving stored_account
        let account_email = stored_account.email_address.clone();

        self.account_store.add_account(stored_account).await?;
        info!(
            "Created account: {} ({})",
            account.display_name, account.email_address
        );

        // Sync to database cache so the account is immediately available for email operations
        if let Err(e) = self.sync_accounts_to_db().await {
            warn!("Failed to sync new account to database cache: {}", e);
            // Don't fail the account creation, but warn about it
        }

        Ok(account_email)
    }

    /// Get account by ID
    pub async fn get_account(&self, account_id: &str) -> Result<Account, AccountError> {
        let stored = self.account_store.get_account(account_id).await?;

        // Check if this is the default account
        let config = self.account_store.load_config().await?;
        let is_default = config.default_account_id.as_deref() == Some(account_id);

        let mut account = Self::stored_to_account(stored);
        account.is_default = is_default;

        // Populate connection status
        account.connection_status = Some(
            self.connection_status_store
                .get_status_or_default(account_id)
                .await,
        );

        Ok(account)
    }

    /// List all accounts
    pub async fn list_accounts(&self) -> Result<Vec<Account>, AccountError> {
        let stored_accounts = self.account_store.list_accounts().await?;
        let config = self.account_store.load_config().await?;

        let mut accounts = Vec::new();
        for stored in stored_accounts {
            let is_default = config.default_account_id.as_deref() == Some(&stored.email_address);
            let mut account = Self::stored_to_account(stored.clone());
            account.is_default = is_default;

            // Populate connection status
            account.connection_status = Some(
                self.connection_status_store
                    .get_status_or_default(&stored.email_address)
                    .await,
            );

            accounts.push(account);
        }

        Ok(accounts)
    }

    /// Get default account
    pub async fn get_default_account(&self) -> Result<Option<Account>, AccountError> {
        match self.account_store.get_default_account().await? {
            Some(stored) => {
                let mut account = Self::stored_to_account(stored);
                account.is_default = true;
                Ok(Some(account))
            }
            None => Ok(None),
        }
    }

    /// Update account (requires account_id as string)
    pub async fn update_account(
        &self,
        account_id: &str,
        account: Account,
    ) -> Result<(), AccountError> {
        // Get existing account to preserve created_at timestamp
        let existing = self.account_store.get_account(account_id).await?;

        let updated = StoredAccount {
            display_name: account.display_name.clone(),
            email_address: account.email_address.clone(),
            provider_type: account.provider_type.clone(),
            imap: crate::dashboard::services::account_store::ImapConfig {
                host: account.imap_host.clone(),
                port: account.imap_port as u16,
                username: account.imap_user.clone(),
                password: account.imap_pass.clone(),
                use_tls: account.imap_use_tls,
                use_starttls: account.imap_use_starttls,
            },
            smtp: account.smtp_host.as_ref().map(|host| {
                crate::dashboard::services::account_store::SmtpConfig {
                    host: host.clone(),
                    port: account.smtp_port.unwrap_or(587) as u16,
                    username: account.smtp_user.clone().unwrap_or_default(),
                    password: account.smtp_pass.clone().unwrap_or_default(),
                    use_tls: account.smtp_use_tls.unwrap_or(true),
                    use_starttls: account.smtp_use_starttls.unwrap_or(true),
                }
            }),
            // Preserve existing OAuth fields during non-OAuth updates
            oauth_provider: existing.oauth_provider,
            oauth_access_token: existing.oauth_access_token,
            oauth_refresh_token: existing.oauth_refresh_token,
            oauth_token_expiry: existing.oauth_token_expiry,
            is_active: account.is_active,
            created_at: existing.created_at,
            updated_at: Utc::now(),
        };

        self.account_store.update_account(updated).await?;
        info!(
            "Updated account: {} ({})",
            account.display_name, account.email_address
        );
        Ok(())
    }

    /// Update only the OAuth tokens for an account (used by OAuth callback).
    pub async fn update_oauth_tokens(
        &self,
        email: &str,
        access_token: &str,
        refresh_token: Option<&str>,
        expires_at: i64,
    ) -> Result<(), AccountError> {
        let mut stored = self.account_store.get_account(email).await?;
        stored.oauth_access_token = Some(access_token.to_string());
        if let Some(rt) = refresh_token {
            stored.oauth_refresh_token = Some(rt.to_string());
        }
        stored.oauth_token_expiry = Some(expires_at);
        stored.updated_at = Utc::now();
        self.account_store.update_account(stored).await?;

        // Sync to DB so sync binary picks up the new tokens
        if let Err(e) = self.sync_accounts_to_db().await {
            warn!("Failed to sync OAuth tokens to database: {}", e);
        }

        info!("Updated OAuth tokens for account: {}", email);
        Ok(())
    }

    /// Delete account
    pub async fn delete_account(&self, account_id: &str) -> Result<(), AccountError> {
        self.account_store.delete_account(account_id).await?;
        info!("Deleted account ID: {}", account_id);
        Ok(())
    }

    /// Set default account
    pub async fn set_default_account(&self, account_id: &str) -> Result<(), AccountError> {
        self.account_store.set_default_account(account_id).await?;
        info!("Set default account to ID: {}", account_id);
        Ok(())
    }
}
