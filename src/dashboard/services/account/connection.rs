// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Checking an account's connections and keeping their status.

use super::*;

impl AccountService {
    /// Validate account credentials by attempting to connect and record status
    pub async fn validate_connection(&self, account: &Account) -> Result<(), AccountError> {
        debug!(
            "Validating connection for account: {}",
            account.display_name
        );

        // Route OAuth accounts through XOAUTH2
        let connect_result = if account.is_oauth() {
            match &account.oauth_access_token {
                Some(token) => {
                    debug!("Validating OAuth connection for {}", account.email_address);
                    crate::imap::client::ImapClient::<crate::imap::session::AsyncImapSessionWrapper>::connect_with_xoauth2_and_security(
                        &account.imap_host,
                        account.imap_port as u16,
                        &account.imap_user,
                        token,
                        account.imap_use_tls,
                        account.imap_use_starttls,
                    ).await
                }
                None => {
                    return Err(AccountError::OperationFailed(
                        "OAuth account has no access token. Click 'Connect Microsoft 365' to authorize.".to_string()
                    ));
                }
            }
        } else {
            crate::imap::client::ImapClient::<crate::imap::session::AsyncImapSessionWrapper>::connect_with_security(
                &account.imap_host,
                account.imap_port as u16,
                &account.imap_user,
                &account.imap_pass,
                account.imap_use_tls,
                account.imap_use_starttls,
            ).await
        };

        // Record connection status
        let mut status = self
            .connection_status_store
            .get_status_or_default(&account.email_address)
            .await;

        match connect_result {
            Ok(client) => {
                // Pre-create essential folders (Outbox, Sent, Drafts)
                // This ensures folders exist before first use, avoiding timeout issues during email send
                if let Err(e) = self.ensure_essential_folders_exist(&client).await {
                    warn!(
                        "Failed to create essential folders during validation: {}",
                        e
                    );
                    // Don't fail validation if folder creation fails - just log warning
                }

                // Successfully connected, logout gracefully
                if let Err(e) = client.logout().await {
                    debug!("Logout error during validation (non-critical): {}", e);
                }

                // Record success
                status.set_imap_success(format!("Connected to {} successfully", account.imap_host));
                if let Err(e) = self.connection_status_store.update_status(status).await {
                    warn!("Failed to record connection status: {}", e);
                }

                info!(
                    "Connection validation successful for: {}",
                    account.display_name
                );
                Ok(())
            }
            Err(e) => {
                // Record failure
                status.set_imap_failed(&e);
                if let Err(err) = self.connection_status_store.update_status(status).await {
                    warn!("Failed to record connection status: {}", err);
                }

                error!(
                    "Connection validation failed for {}: {}",
                    account.display_name, e
                );
                Err(AccountError::OperationFailed(format!(
                    "Connection failed: {}",
                    e
                )))
            }
        }
    }

    /// Ensure the folders sending needs exist: RustyMail's Outbox, and the
    /// server's own Sent and Drafts (created only if the server has none).
    /// This prevents timeout issues during first email send operations
    async fn ensure_essential_folders_exist(
        &self,
        client: &crate::imap::client::ImapClient<crate::imap::session::AsyncImapSessionWrapper>,
    ) -> Result<(), AccountError> {
        let targets = [
            FolderTarget::Outbox,
            FolderTarget::Special(SpecialUse::Sent),
            FolderTarget::Special(SpecialUse::Drafts),
        ];
        for target in targets {
            if let Err(e) = client.target_folder(target).await {
                warn!("Failed to find or create the {:?} folder: {}", target, e);
            }
        }

        Ok(())
    }

    /// Get connection status for an account
    pub async fn get_connection_status(
        &self,
        account_id: &str,
    ) -> Result<AccountConnectionStatus, AccountError> {
        Ok(self
            .connection_status_store
            .get_status_or_default(account_id)
            .await)
    }

    /// Update IMAP connection status for an account
    pub async fn update_imap_status(
        &self,
        account_id: &str,
        success: bool,
        message: impl Into<String>,
    ) -> Result<(), AccountError> {
        let mut status = self
            .connection_status_store
            .get_status_or_default(account_id)
            .await;

        if success {
            status.set_imap_success(message);
        } else {
            status.set_imap_failed(message.into());
        }

        self.connection_status_store.update_status(status).await?;
        Ok(())
    }

    /// Update SMTP connection status for an account
    pub async fn update_smtp_status(
        &self,
        account_id: &str,
        success: bool,
        message: impl Into<String>,
    ) -> Result<(), AccountError> {
        let mut status = self
            .connection_status_store
            .get_status_or_default(account_id)
            .await;

        if success {
            status.set_smtp_success(message);
        } else {
            status.set_smtp_failed(message.into());
        }

        self.connection_status_store.update_status(status).await?;
        Ok(())
    }
}
