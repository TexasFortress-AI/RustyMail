// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! AccountStore tests.

use super::*;
use tempfile::TempDir;

#[tokio::test]
async fn test_account_store_crud() {
    let temp_dir = TempDir::new().unwrap();
    let config_path = temp_dir.path().join("accounts.json");
    let store = AccountStore::new(&config_path);

    // Initialize
    store.initialize().await.unwrap();
    assert!(config_path.exists());

    // Add account
    let account = StoredAccount {
        display_name: "Test Account".to_string(),
        email_address: "test@example.com".to_string(),
        provider_type: Some("gmail".to_string()),
        imap: ImapConfig {
            host: "imap.gmail.com".to_string(),
            port: 993,
            username: "test@example.com".to_string(),
            password: "password".to_string(),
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

    store.add_account(account.clone()).await.unwrap();

    // Get account by email
    let retrieved = store.get_account("test@example.com").await.unwrap();
    assert_eq!(retrieved.email_address, "test@example.com");

    // List accounts
    let accounts = store.list_accounts().await.unwrap();
    assert_eq!(accounts.len(), 1);

    // Set default using email address
    store.set_default_account("test@example.com").await.unwrap();
    let default = store.get_default_account().await.unwrap();
    assert!(default.is_some());

    // Delete account by email
    store.delete_account("test@example.com").await.unwrap();
    let accounts = store.list_accounts().await.unwrap();
    assert_eq!(accounts.len(), 0);
}

#[tokio::test]
async fn test_oauth_account_roundtrip() {
    let temp_dir = TempDir::new().unwrap();
    let config_path = temp_dir.path().join("accounts.json");
    let store = AccountStore::new(&config_path);
    store.initialize().await.unwrap();

    let account = StoredAccount {
        display_name: "OAuth Test".to_string(),
        email_address: "user@outlook.com".to_string(),
        provider_type: Some("outlook".to_string()),
        imap: ImapConfig {
            host: "outlook.office365.com".to_string(),
            port: 993,
            username: "user@outlook.com".to_string(),
            password: String::new(), // OAuth accounts don't use passwords
            use_tls: true,
            use_starttls: false,
        },
        smtp: None,
        oauth_provider: Some("microsoft".to_string()),
        oauth_access_token: Some("test-access-token".to_string()),
        oauth_refresh_token: Some("test-refresh-token".to_string()),
        oauth_token_expiry: Some(1700000000),
        is_active: true,
        created_at: Utc::now(),
        updated_at: Utc::now(),
    };

    store.add_account(account).await.unwrap();

    let retrieved = store.get_account("user@outlook.com").await.unwrap();
    assert!(retrieved.is_oauth());
    assert_eq!(retrieved.oauth_provider.as_deref(), Some("microsoft"));
    assert_eq!(
        retrieved.oauth_access_token.as_deref(),
        Some("test-access-token")
    );
    assert_eq!(
        retrieved.oauth_refresh_token.as_deref(),
        Some("test-refresh-token")
    );
    assert_eq!(retrieved.oauth_token_expiry, Some(1700000000));
    // Password should be empty for OAuth accounts
    assert!(retrieved.imap.password.is_empty());
}

#[test]
fn test_is_oauth() {
    let mut account = StoredAccount {
        display_name: "Test".to_string(),
        email_address: "test@test.com".to_string(),
        provider_type: None,
        imap: ImapConfig {
            host: "imap.test.com".to_string(),
            port: 993,
            username: "test".to_string(),
            password: "pass".to_string(),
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

    assert!(!account.is_oauth());

    account.oauth_provider = Some("microsoft".to_string());
    assert!(account.is_oauth());
}

#[tokio::test]
async fn test_require_default_account_reports_a_fresh_install() {
    let temp_dir = TempDir::new().unwrap();
    let store = AccountStore::new(temp_dir.path().join("accounts.json"));
    store.initialize().await.unwrap();

    // A fresh install has no accounts: an error to report, not a panic.
    let missing = store.require_default_account().await;
    assert!(matches!(missing, Err(AccountStoreError::NotFound(_))));

    let account = StoredAccount {
        display_name: "First".to_string(),
        email_address: "first@example.com".to_string(),
        provider_type: None,
        imap: ImapConfig {
            host: "imap.example.com".to_string(),
            port: 993,
            username: "first@example.com".to_string(),
            password: "password".to_string(),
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
    store.add_account(account).await.unwrap();
    store
        .set_default_account("first@example.com")
        .await
        .unwrap();

    // The same store, without a restart, now has a default account.
    let found = store.require_default_account().await.unwrap();
    assert_eq!(found.email_address, "first@example.com");
}
