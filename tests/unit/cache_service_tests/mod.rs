// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

use chrono::Utc;
use rustymail::dashboard::services::cache::{CacheConfig, CacheService, SyncStatus};
use rustymail::imap::types::{Address, Email, Envelope};
use serial_test::serial;
use std::fs;
use std::path::Path;

mod app_connections;
mod emails;
mod follow_up_details;
mod folders_and_sync;
mod mail_search;
mod process;
mod process_decisions;
mod todo_mirror;
mod todo_mirror_dropped;
mod search_and_accounts;
mod search_index;
mod stored_mail;

// Helper function to create a test database configuration
fn create_test_config(test_name: &str) -> CacheConfig {
    let db_path = format!("sqlite:test_data/{}_test.db", test_name);
    CacheConfig {
        database_url: db_path,
        max_memory_items: 100,
        max_folder_items: 50,
        max_cache_size_mb: 100,
        max_email_age_days: 30,
        sync_interval_seconds: 300,
    }
}

// Helper function to clean up test database
fn cleanup_test_db(test_name: &str) {
    let db_path = format!("test_data/{}_test.db", test_name);
    let _ = fs::remove_file(&db_path);
    let _ = fs::remove_file(format!("{}-shm", db_path));
    let _ = fs::remove_file(format!("{}-wal", db_path));
}

// Helper function to create a test account in the database
async fn create_test_account(service: &CacheService, account_id: &str) -> Result<(), String> {
    let pool = service
        .db_pool
        .as_ref()
        .ok_or("Database not initialized".to_string())?;

    sqlx::query(
        r#"INSERT INTO accounts (
            email_address, display_name, imap_host, imap_port, imap_user, imap_pass
        ) VALUES (?, ?, 'test.imap.com', 993, ?, 'testpass')"#,
    )
    .bind(account_id)
    .bind(format!("Test Account {}", account_id))
    .bind(account_id)
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create test account: {}", e))?;

    Ok(())
}

// Helper function to initialize service and create test account
async fn setup_service_with_account(test_name: &str, account_id: &str) -> CacheService {
    let config = create_test_config(test_name);
    let mut service = CacheService::new(config);
    service.initialize().await.unwrap();
    create_test_account(&service, account_id).await.unwrap();
    service
}

// Helper function to create a test email
fn create_test_email(uid: u32, subject: &str, from: &str) -> Email {
    Email {
        uid,
        flags: vec!["\\Seen".to_string()],
        envelope: Some(Envelope {
            date: Some("Mon, 1 Jan 2024 12:00:00 +0000".to_string()),
            subject: Some(subject.to_string()),
            from: vec![Address {
                name: Some("Test User".to_string()),
                mailbox: Some(from.split('@').next().unwrap().to_string()),
                host: Some(from.split('@').nth(1).unwrap().to_string()),
            }],
            reply_to: vec![],
            to: vec![Address {
                name: Some("Recipient".to_string()),
                mailbox: Some("recipient".to_string()),
                host: Some("example.com".to_string()),
            }],
            cc: vec![],
            bcc: vec![],
            in_reply_to: None,
            message_id: Some(format!("<msg-{}>@test.com", uid)),
        }),
        internal_date: Some(Utc::now()),
        body: Some(format!("Test email body {}", uid).into_bytes()),
        mime_parts: vec![],
        text_body: Some(format!("Test email body {}", uid)),
        html_body: None,
        attachments: vec![],
    }
}

#[tokio::test]
#[serial]
async fn test_cache_service_initialization() {
    let test_name = "init";
    cleanup_test_db(test_name);

    let config = create_test_config(test_name);
    let mut service = CacheService::new(config);

    // Initialize the cache service
    let result = service.initialize().await;
    assert!(
        result.is_ok(),
        "Cache service initialization should succeed"
    );

    // Verify database file was created
    let db_path = format!("test_data/{}_test.db", test_name);
    assert!(Path::new(&db_path).exists(), "Database file should exist");

    cleanup_test_db(test_name);
}
