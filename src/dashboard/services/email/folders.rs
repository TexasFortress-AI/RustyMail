// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! EmailService: listing, creating, deleting and renaming folders.

use super::*;
use crate::imap::session::AsyncImapOps;
use crate::imap::types::Folder;

impl EmailService {
    /// LIST with special-use attributes, which the cache of folder names lacks.
    pub async fn folder_tree_for_account(
        &self,
        account_id: &str,
    ) -> Result<Vec<Folder>, EmailServiceError> {
        let account = self.get_account(account_id).await?;
        let client = self
            .create_session_with_status(&account, account_id, "folder listing")
            .await?;
        let tree = client.session().list_folders_hierarchical().await;
        Self::logout_session(&client).await;
        Ok(tree?)
    }

    /// List all folders for a specific account
    pub async fn list_folders_for_account(
        &self,
        account_id: &str,
    ) -> Result<Vec<String>, EmailServiceError> {
        debug!("Listing email folders for account: {}", account_id);

        // Get account credentials
        let account = self.get_account(account_id).await?;

        // Create session with account-specific credentials and record connection status
        let session = self
            .create_session_with_status(&account, account_id, "folder listing")
            .await?;

        // List folders
        let folders = session.list_folders().await?;

        // Log out so the server closes the IMAP session cleanly
        if let Err(e) = session.logout().await {
            warn!("Failed to logout IMAP session: {}", e);
        }

        info!(
            "Listed {} folders for account {}",
            folders.len(),
            account_id
        );
        Ok(folders)
    }

    /// List all folders in the email account (uses default account)
    pub async fn list_folders(&self) -> Result<Vec<String>, EmailServiceError> {
        debug!("Listing email folders (default account)");

        // Get a session from the factory (uses .env credentials for backwards compatibility)
        let session = self.imap_factory.create_session().await.map_err(|e| {
            EmailServiceError::ConnectionError(format!("Failed to create session: {}", e))
        })?;

        // List folders
        let folders = session.list_folders().await?;

        // Log out so the server closes the IMAP session cleanly
        if let Err(e) = session.logout().await {
            warn!("Failed to logout IMAP session: {}", e);
        }

        info!("Listed {} folders", folders.len());
        Ok(folders)
    }

    /// Create a new folder for a specific account
    pub async fn create_folder_for_account(
        &self,
        name: &str,
        account_id: &str,
    ) -> Result<(), EmailServiceError> {
        debug!("Creating folder '{}' for account {}", name, account_id);

        // Get account credentials
        let account = self.get_account(account_id).await?;

        // Create session with account-specific credentials and record connection status
        let session = self
            .create_session_with_status(&account, account_id, "create folder")
            .await?;

        // Create the folder
        session.create_folder(name).await?;

        // Log out so the server closes the IMAP session cleanly
        if let Err(e) = session.logout().await {
            warn!("Failed to logout IMAP session: {}", e);
        }

        info!(
            "Successfully created folder '{}' for account {}",
            name, account_id
        );
        Ok(())
    }

    /// Delete a folder for a specific account
    pub async fn delete_folder_for_account(
        &self,
        name: &str,
        account_id: &str,
    ) -> Result<(), EmailServiceError> {
        debug!("Deleting folder '{}' for account {}", name, account_id);

        // Get account credentials
        let account = self.get_account(account_id).await?;

        // Create session with account-specific credentials and record connection status
        let session = self
            .create_session_with_status(&account, account_id, "delete folder")
            .await?;

        // Delete the folder
        session.delete_folder(name).await?;

        // Log out so the server closes the IMAP session cleanly
        if let Err(e) = session.logout().await {
            warn!("Failed to logout IMAP session: {}", e);
        }

        info!(
            "Successfully deleted folder '{}' for account {}",
            name, account_id
        );
        Ok(())
    }

    /// Rename a folder for a specific account
    pub async fn rename_folder_for_account(
        &self,
        old_name: &str,
        new_name: &str,
        account_id: &str,
    ) -> Result<(), EmailServiceError> {
        debug!(
            "Renaming folder '{}' to '{}' for account {}",
            old_name, new_name, account_id
        );

        // Get account credentials
        let account = self.get_account(account_id).await?;

        // Create session with account-specific credentials and record connection status
        let session = self
            .create_session_with_status(&account, account_id, "rename folder")
            .await?;

        // Rename the folder
        session.rename_folder(old_name, new_name).await?;

        // Log out so the server closes the IMAP session cleanly
        if let Err(e) = session.logout().await {
            warn!("Failed to logout IMAP session: {}", e);
        }

        info!(
            "Successfully renamed folder '{}' to '{}' for account {}",
            old_name, new_name, account_id
        );
        Ok(())
    }
}
