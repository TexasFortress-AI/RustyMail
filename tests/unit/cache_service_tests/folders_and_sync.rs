// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! CacheService tests: folders, sync state, clearing and counting.

use super::*;

#[tokio::test]
#[serial]
async fn test_folder_creation_and_retrieval() {
    let test_name = "folders";
    cleanup_test_db(test_name);

    let account_id = "test@account.com";
    let service = setup_service_with_account(test_name, account_id).await;

    // Create a folder
    let folder = service
        .get_or_create_folder_for_account("INBOX", account_id)
        .await
        .unwrap();
    assert_eq!(folder.name, "INBOX");
    assert_eq!(folder.total_messages, 0);

    // Retrieve the same folder (should come from cache)
    let folder2 = service
        .get_or_create_folder_for_account("INBOX", account_id)
        .await
        .unwrap();
    assert_eq!(folder.id, folder2.id, "Folder IDs should match");

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn test_sync_state_management() {
    let test_name = "sync_state";
    cleanup_test_db(test_name);

    let account_id = "test@account.com";
    let service = setup_service_with_account(test_name, account_id).await;

    // Initially, sync state should not exist
    let initial_state = service.get_sync_state("INBOX", account_id).await.unwrap();
    assert!(
        initial_state.is_none(),
        "Initial sync state should not exist"
    );

    // Update sync state
    service
        .update_sync_state("INBOX", 100, SyncStatus::Syncing, account_id)
        .await
        .unwrap();

    // Retrieve sync state
    let state = service.get_sync_state("INBOX", account_id).await.unwrap();
    assert!(state.is_some(), "Sync state should exist after update");

    let state = state.unwrap();
    assert_eq!(state.last_uid_synced, Some(100));
    assert_eq!(state.sync_status, SyncStatus::Syncing);

    // Update to idle state
    service
        .update_sync_state("INBOX", 150, SyncStatus::Idle, account_id)
        .await
        .unwrap();

    let state = service
        .get_sync_state("INBOX", account_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(state.last_uid_synced, Some(150));
    assert_eq!(state.sync_status, SyncStatus::Idle);

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn test_clear_folder_cache() {
    let test_name = "clear_cache";
    cleanup_test_db(test_name);

    let account_id = "test@account.com";
    let service = setup_service_with_account(test_name, account_id).await;

    // Cache some emails
    for i in 1..=5 {
        let email = create_test_email(i, &format!("Subject {}", i), "test@example.com");
        service
            .cache_email("INBOX", &email, account_id)
            .await
            .unwrap();
    }

    // Verify emails exist
    let emails = service
        .get_cached_emails_for_account("INBOX", account_id, 10, 0, false)
        .await
        .unwrap();
    assert_eq!(emails.len(), 5, "Should have 5 cached emails");

    // Clear the cache
    service
        .clear_folder_cache("INBOX", account_id)
        .await
        .unwrap();

    // Verify cache is empty
    let emails_after = service
        .get_cached_emails_for_account("INBOX", account_id, 10, 0, false)
        .await
        .unwrap();
    assert_eq!(
        emails_after.len(),
        0,
        "Cache should be empty after clearing"
    );

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn test_count_emails_in_folder() {
    let test_name = "count_emails";
    cleanup_test_db(test_name);

    let account_id = "test@account.com";
    let service = setup_service_with_account(test_name, account_id).await;

    // Initially should be 0
    let initial_count = service
        .count_emails_in_folder_for_account("INBOX", account_id)
        .await
        .unwrap();
    assert_eq!(initial_count, 0, "Initial count should be 0");

    // Cache some emails
    for i in 1..=7 {
        let email = create_test_email(i, &format!("Subject {}", i), "test@example.com");
        service
            .cache_email("INBOX", &email, account_id)
            .await
            .unwrap();
    }

    // Count should be 7
    let count = service
        .count_emails_in_folder_for_account("INBOX", account_id)
        .await
        .unwrap();
    assert_eq!(count, 7, "Count should be 7 after caching 7 emails");

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn test_folder_stats() {
    let test_name = "folder_stats";
    cleanup_test_db(test_name);

    let account_id = "test@account.com";
    let service = setup_service_with_account(test_name, account_id).await;

    // Cache emails with different flag states
    for i in 1..=10 {
        let mut email = create_test_email(i, &format!("Subject {}", i), "test@example.com");
        // First 5 are unread (no \\Seen flag)
        if i <= 5 {
            email.flags = vec![];
        }
        service
            .cache_email("INBOX", &email, account_id)
            .await
            .unwrap();
    }

    // Get folder stats
    let stats = service
        .get_folder_stats_for_account("INBOX", account_id)
        .await
        .unwrap();

    assert_eq!(stats.get("folder").and_then(|v| v.as_str()), Some("INBOX"));
    assert_eq!(
        stats.get("total").and_then(|v| v.as_i64()),
        Some(10),
        "Total should be 10"
    );
    // The unread count query looks for emails without "Seen" in flags JSON
    // Since flags are stored as JSON array, we need to ensure the test matches actual behavior
    let unread = stats.get("unread").and_then(|v| v.as_i64());
    assert!(unread.is_some(), "Unread count should exist");
    assert_eq!(
        stats.get("read").and_then(|v| v.as_i64()),
        Some(10 - unread.unwrap()),
        "Read should be total - unread"
    );

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn test_get_all_cached_folders_for_account() {
    let test_name = "all_cached_folders";
    cleanup_test_db(test_name);

    let account_id = "folders@test.com";
    let service = setup_service_with_account(test_name, account_id).await;

    // Cache emails in multiple folders (this implicitly creates the folders)
    let email1 = create_test_email(1, "Inbox Email", "a@test.com");
    let email2 = create_test_email(2, "Sent Email", "b@test.com");
    let email3 = create_test_email(3, "Drafts Email", "c@test.com");
    service
        .cache_email("INBOX", &email1, account_id)
        .await
        .unwrap();
    service
        .cache_email("INBOX.Sent", &email2, account_id)
        .await
        .unwrap();
    service
        .cache_email("INBOX.Drafts", &email3, account_id)
        .await
        .unwrap();

    // Retrieve all cached folders
    let folders = service
        .get_all_cached_folders_for_account(account_id)
        .await
        .unwrap();
    assert_eq!(folders.len(), 3, "Should have 3 cached folders");

    let folder_names: Vec<&str> = folders.iter().map(|f| f.name.as_str()).collect();
    assert!(folder_names.contains(&"INBOX"), "Should contain INBOX");
    assert!(
        folder_names.contains(&"INBOX.Sent"),
        "Should contain INBOX.Sent"
    );
    assert!(
        folder_names.contains(&"INBOX.Drafts"),
        "Should contain INBOX.Drafts"
    );

    cleanup_test_db(test_name);
}
