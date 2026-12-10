// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! How many emails the cache holds for a folder and an account, and which files it occupies.

use super::*;
use rustymail::dashboard::services::cache::StoredEmailCounts;
use std::path::PathBuf;

#[tokio::test]
#[serial]
async fn counts_the_folder_and_the_whole_account_and_no_other_account() {
    let test_name = "stored_mail_counts";
    cleanup_test_db(test_name);

    let account_id = "owner@account.com";
    let other_account = "other@account.com";
    let service = setup_service_with_account(test_name, account_id).await;
    create_test_account(&service, other_account).await.unwrap();

    for uid in 1..=3 {
        let email = create_test_email(uid, "In the inbox", "sender@example.com");
        service
            .cache_email("INBOX", &email, account_id)
            .await
            .unwrap();
    }
    for uid in 1..=2 {
        let email = create_test_email(uid, "Filed away", "sender@example.com");
        service
            .cache_email("Archive", &email, account_id)
            .await
            .unwrap();
    }
    let elsewhere = create_test_email(1, "Someone else's", "sender@example.com");
    service
        .cache_email("INBOX", &elsewhere, other_account)
        .await
        .unwrap();

    assert_eq!(
        service
            .count_stored_emails("INBOX", account_id)
            .await
            .unwrap(),
        StoredEmailCounts {
            folder_emails: 3,
            account_emails: 5
        }
    );
    assert_eq!(
        service
            .count_stored_emails("Archive", account_id)
            .await
            .unwrap(),
        StoredEmailCounts {
            folder_emails: 2,
            account_emails: 5
        }
    );
    assert_eq!(
        service
            .count_stored_emails("INBOX", other_account)
            .await
            .unwrap(),
        StoredEmailCounts {
            folder_emails: 1,
            account_emails: 1
        }
    );

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn a_folder_the_cache_has_never_seen_holds_nothing() {
    let test_name = "stored_mail_unknown_folder";
    cleanup_test_db(test_name);

    let account_id = "owner@account.com";
    let service = setup_service_with_account(test_name, account_id).await;
    let email = create_test_email(1, "In the inbox", "sender@example.com");
    service
        .cache_email("INBOX", &email, account_id)
        .await
        .unwrap();

    assert_eq!(
        service
            .count_stored_emails("No Such Folder", account_id)
            .await
            .unwrap(),
        StoredEmailCounts {
            folder_emails: 0,
            account_emails: 1
        }
    );

    cleanup_test_db(test_name);
}

#[test]
fn the_database_occupies_its_file_and_the_two_sqlite_keeps_beside_it() {
    let service = CacheService::new(create_test_config("stored_mail_files"));

    assert_eq!(
        service.database_files(),
        vec![
            PathBuf::from("test_data/stored_mail_files_test.db"),
            PathBuf::from("test_data/stored_mail_files_test.db-wal"),
            PathBuf::from("test_data/stored_mail_files_test.db-shm"),
        ]
    );
}

#[test]
fn options_after_the_database_name_are_not_part_of_its_files() {
    let mut config = create_test_config("stored_mail_options");
    config.database_url = "sqlite:test_data/stored_mail_options_test.db?mode=rwc".to_string();

    assert_eq!(
        CacheService::new(config).database_files(),
        vec![
            PathBuf::from("test_data/stored_mail_options_test.db"),
            PathBuf::from("test_data/stored_mail_options_test.db-wal"),
            PathBuf::from("test_data/stored_mail_options_test.db-shm"),
        ]
    );
}

#[test]
fn an_in_memory_database_occupies_no_files() {
    let mut config = create_test_config("stored_mail_memory");
    config.database_url = "sqlite::memory:".to_string();

    assert!(CacheService::new(config).database_files().is_empty());
}
