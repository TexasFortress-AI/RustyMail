// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! AccountStore: adding, reading, updating and deleting accounts, and the default account.

use super::*;

/// What `require_default_account` reports when no default account exists.
pub const NO_DEFAULT_ACCOUNT: &str = "no default account is configured; add an account first";

impl AccountStore {
    /// Add a new account
    pub async fn add_account(&self, account: StoredAccount) -> Result<(), AccountStoreError> {
        let mut config = self.load_config().await?;

        if config.pending_removal.as_ref() == Some(&account.email_address) {
            return Err(AccountStoreError::OperationFailed(
                "Finish removing this account first.".into(),
            ));
        }

        // Check for duplicate email (primary identifier)
        if config
            .accounts
            .iter()
            .any(|a| a.email_address == account.email_address)
        {
            return Err(AccountStoreError::DuplicateAccount(
                account.email_address.clone(),
            ));
        }

        config.accounts.push(account);
        self.save_config(&config).await?;

        Ok(())
    }

    /// Get account by email address
    pub async fn get_account(
        &self,
        email_address: &str,
    ) -> Result<StoredAccount, AccountStoreError> {
        let config = self.load_config().await?;

        config
            .accounts
            .into_iter()
            .find(|a| a.email_address == email_address)
            .ok_or_else(|| AccountStoreError::NotFound(email_address.to_string()))
    }

    /// List all accounts
    pub async fn list_accounts(&self) -> Result<Vec<StoredAccount>, AccountStoreError> {
        let config = self.load_config().await?;
        Ok(config.accounts)
    }

    /// Update an existing account (matched by email_address)
    pub async fn update_account(&self, account: StoredAccount) -> Result<(), AccountStoreError> {
        let mut config = self.load_config().await?;

        let pos = config
            .accounts
            .iter()
            .position(|a| a.email_address == account.email_address)
            .ok_or_else(|| AccountStoreError::NotFound(account.email_address.clone()))?;

        config.accounts[pos] = account;
        self.save_config(&config).await?;

        Ok(())
    }

    /// Delete an account by email address
    pub async fn delete_account(&self, email_address: &str) -> Result<(), AccountStoreError> {
        let mut config = self.load_config().await?;

        Self::remove_from_config(&mut config, email_address)?;
        self.save_config(&config).await
    }

    pub(crate) async fn begin_removal(&self, email: &str) -> Result<(), AccountStoreError> {
        let mut config = self.load_config().await?;
        if let Some(pending) = &config.pending_removal {
            if pending == email && !config.accounts.iter().any(|a| a.email_address == email) {
                return Ok(());
            }
            return Err(AccountStoreError::OperationFailed(
                "Another removal needs attention.".into(),
            ));
        }
        Self::remove_from_config(&mut config, email)?;
        config.pending_removal = Some(email.to_owned());
        self.save_config(&config).await
    }

    pub(crate) async fn finish_removal(&self, email: &str) -> Result<(), AccountStoreError> {
        let mut config = self.load_config().await?;
        if config.pending_removal.as_deref() != Some(email) {
            return Err(AccountStoreError::OperationFailed(
                "Removal state changed.".into(),
            ));
        }
        config.pending_removal = None;
        self.save_config(&config).await
    }

    fn remove_from_config(
        config: &mut AccountsConfig,
        email_address: &str,
    ) -> Result<(), AccountStoreError> {
        let initial_len = config.accounts.len();
        config.accounts.retain(|a| a.email_address != email_address);

        if config.accounts.len() == initial_len {
            return Err(AccountStoreError::NotFound(email_address.to_string()));
        }

        // If we deleted the default account, clear the default
        if config.default_account_id.as_deref() == Some(email_address) {
            config.default_account_id = None;
        }

        Ok(())
    }

    /// Get the default account
    pub async fn get_default_account(&self) -> Result<Option<StoredAccount>, AccountStoreError> {
        let config = self.load_config().await?;

        if let Some(default_email) = &config.default_account_id {
            Ok(config
                .accounts
                .into_iter()
                .find(|a| &a.email_address == default_email))
        } else {
            Ok(None)
        }
    }

    /// The default account, or `NotFound` when none is configured yet (a
    /// fresh install before the first account is added).
    pub async fn require_default_account(&self) -> Result<StoredAccount, AccountStoreError> {
        self.get_default_account()
            .await?
            .ok_or_else(|| AccountStoreError::NotFound(NO_DEFAULT_ACCOUNT.to_string()))
    }

    /// Set the default account by email address
    pub async fn set_default_account(&self, email_address: &str) -> Result<(), AccountStoreError> {
        let mut config = self.load_config().await?;

        // Verify account exists
        if !config
            .accounts
            .iter()
            .any(|a| a.email_address == email_address)
        {
            return Err(AccountStoreError::NotFound(email_address.to_string()));
        }

        config.default_account_id = Some(email_address.to_string());
        self.save_config(&config).await?;

        Ok(())
    }
}
