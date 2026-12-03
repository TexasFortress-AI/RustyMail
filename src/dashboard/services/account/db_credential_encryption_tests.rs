// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Credentials stored in the database are encrypted, and accounts never serialise secrets.

use super::super::account_store::{ImapConfig, SmtpConfig};
use super::*;
use sqlx::sqlite::SqlitePoolOptions;

fn test_encryption() -> CredentialEncryption {
    CredentialEncryption::from_key_hex(&"5a".repeat(32)).unwrap()
}

async fn memory_db() -> SqlitePool {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    pool
}

fn stored_account() -> StoredAccount {
    StoredAccount {
        display_name: "Test".into(),
        email_address: "t@example.com".into(),
        provider_type: None,
        imap: ImapConfig {
            host: "imap.example.com".into(),
            port: 993,
            username: "t@example.com".into(),
            password: "imap-secret".into(),
            use_tls: true,
            use_starttls: false,
        },
        smtp: Some(SmtpConfig {
            host: "smtp.example.com".into(),
            port: 465,
            username: "t@example.com".into(),
            password: "smtp-secret".into(),
            use_tls: true,
            use_starttls: false,
        }),
        oauth_provider: None,
        oauth_access_token: Some("access".into()),
        oauth_refresh_token: None,
        oauth_token_expiry: None,
        is_active: true,
        created_at: Utc::now(),
        updated_at: Utc::now(),
    }
}

#[test]
fn credentials_for_db_are_encrypted_and_idempotent() {
    let enc = test_encryption();
    let creds = encrypt_credentials_for_db(&stored_account(), &enc).unwrap();
    assert!(CredentialEncryption::is_encrypted(&creds.imap_pass));
    assert!(CredentialEncryption::is_encrypted(
        creds.smtp_pass.as_deref().unwrap()
    ));
    assert!(CredentialEncryption::is_encrypted(
        creds.oauth_access_token.as_deref().unwrap()
    ));
    assert_eq!(creds.oauth_refresh_token, None);
    assert_eq!(enc.decrypt(&creds.imap_pass).unwrap(), "imap-secret");

    // Feeding already-encrypted values back in must not double-encrypt
    let mut again = stored_account();
    again.imap.password = creds.imap_pass.clone();
    let creds2 = encrypt_credentials_for_db(&again, &enc).unwrap();
    assert_eq!(creds2.imap_pass, creds.imap_pass);
}

#[tokio::test]
async fn reencrypt_plaintext_rows_is_idempotent() {
    let db = memory_db().await;
    let enc = test_encryption();

    sqlx::query(
        "INSERT INTO accounts (display_name, email_address, imap_host, imap_port, imap_user, imap_pass, imap_use_tls, smtp_host, smtp_port, smtp_user, smtp_pass, is_active, is_default) \
         VALUES ('Legacy', 'legacy@example.com', 'h', 993, 'u', 'plain-imap', 1, 'h', 465, 'u', 'plain-smtp', 1, 0)",
    )
    .execute(&db)
    .await
    .unwrap();

    assert_eq!(
        reencrypt_plaintext_db_credentials(&db, &enc).await.unwrap(),
        1
    );

    let row = sqlx::query("SELECT imap_pass, smtp_pass, oauth_access_token FROM accounts WHERE email_address = 'legacy@example.com'")
        .fetch_one(&db)
        .await
        .unwrap();
    let imap: String = row.get("imap_pass");
    let smtp: Option<String> = row.get("smtp_pass");
    let tok: Option<String> = row.get("oauth_access_token");
    assert!(CredentialEncryption::is_encrypted(&imap));
    assert!(CredentialEncryption::is_encrypted(smtp.as_deref().unwrap()));
    assert_eq!(tok, None);
    assert_eq!(enc.decrypt(&imap).unwrap(), "plain-imap");
    assert_eq!(enc.decrypt(smtp.as_deref().unwrap()).unwrap(), "plain-smtp");

    // Second run: nothing to do, values unchanged
    assert_eq!(
        reencrypt_plaintext_db_credentials(&db, &enc).await.unwrap(),
        0
    );
    let imap_after: String = sqlx::query_scalar(
        "SELECT imap_pass FROM accounts WHERE email_address = 'legacy@example.com'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(imap_after, imap);
}

#[tokio::test]
#[serial_test::serial]
async fn reencrypt_is_noop_without_key() {
    let db = memory_db().await;
    sqlx::query(
        "INSERT INTO accounts (display_name, email_address, imap_host, imap_port, imap_user, imap_pass, imap_use_tls, is_active, is_default) \
         VALUES ('Legacy', 'legacy@example.com', 'h', 993, 'u', 'plain-imap', 1, 1, 0)",
    )
    .execute(&db)
    .await
    .unwrap();

    let saved = std::env::var("ENCRYPTION_MASTER_KEY").ok();
    std::env::remove_var("ENCRYPTION_MASTER_KEY");
    let disabled = CredentialEncryption::new();
    if let Some(k) = saved {
        std::env::set_var("ENCRYPTION_MASTER_KEY", k);
    }
    assert!(!disabled.is_enabled());
    assert_eq!(
        reencrypt_plaintext_db_credentials(&db, &disabled)
            .await
            .unwrap(),
        0
    );
}

#[test]
fn account_serialization_never_contains_secrets() {
    let account = Account {
        email_address: "t@example.com".into(),
        id: "t@example.com".into(),
        display_name: "T".into(),
        provider_type: None,
        imap_host: "h".into(),
        imap_port: 993,
        imap_user: "u".into(),
        imap_pass: "imap-secret".into(),
        imap_use_tls: true,
        imap_use_starttls: false,
        smtp_host: None,
        smtp_port: None,
        smtp_user: None,
        smtp_pass: Some("smtp-secret".into()),
        smtp_use_tls: None,
        smtp_use_starttls: None,
        oauth_provider: Some("microsoft".into()),
        oauth_access_token: Some("access-secret".into()),
        oauth_refresh_token: Some("refresh-secret".into()),
        oauth_token_expiry: None,
        is_active: true,
        is_default: false,
        connection_status: None,
    };
    let json = serde_json::to_string(&account).unwrap();
    for secret in [
        "imap-secret",
        "smtp-secret",
        "access-secret",
        "refresh-secret",
    ] {
        assert!(
            !json.contains(secret),
            "serialized account leaked a secret field"
        );
    }
}
