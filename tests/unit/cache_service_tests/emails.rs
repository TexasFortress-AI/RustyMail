// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! CacheService tests: caching, paging, previews and updating emails.

use super::*;

#[tokio::test]
#[serial]
async fn test_cache_email_basic() {
    let test_name = "cache_email";
    cleanup_test_db(test_name);

    let account_id = "test@account.com";
    let service = setup_service_with_account(test_name, account_id).await;

    let test_email = create_test_email(1, "Test Subject", "test@example.com");

    // Cache the email
    let result = service.cache_email("INBOX", &test_email, account_id).await;
    assert!(result.is_ok(), "Caching email should succeed");

    // Retrieve the cached email
    let cached = service
        .get_cached_email("INBOX", 1, account_id)
        .await
        .unwrap();
    assert!(cached.is_some(), "Cached email should be retrievable");

    let cached_email = cached.unwrap();
    assert_eq!(cached_email.uid, 1);
    assert_eq!(cached_email.subject.as_deref(), Some("Test Subject"));
    assert_eq!(
        cached_email.from_address.as_deref(),
        Some("test@example.com")
    );

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn test_get_cached_emails_with_pagination() {
    let test_name = "pagination";
    cleanup_test_db(test_name);

    let account_id = "test@account.com";
    let service = setup_service_with_account(test_name, account_id).await;

    // Cache multiple emails
    for i in 1..=10 {
        let email = create_test_email(i, &format!("Subject {}", i), "test@example.com");
        service
            .cache_email("INBOX", &email, account_id)
            .await
            .unwrap();
    }

    // Test pagination - first page
    let page1 = service
        .get_cached_emails_for_account("INBOX", account_id, 5, 0, false)
        .await
        .unwrap();
    assert_eq!(page1.len(), 5, "First page should have 5 emails");

    // Test pagination - second page
    let page2 = service
        .get_cached_emails_for_account("INBOX", account_id, 5, 5, false)
        .await
        .unwrap();
    assert_eq!(page2.len(), 5, "Second page should have 5 emails");

    // Verify UIDs are different between pages
    let page1_uids: Vec<u32> = page1.iter().map(|e| e.uid).collect();
    let page2_uids: Vec<u32> = page2.iter().map(|e| e.uid).collect();
    assert!(
        page1_uids.iter().all(|uid| !page2_uids.contains(uid)),
        "Pages should contain different emails"
    );

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn test_preview_mode_truncates_body() {
    let test_name = "preview";
    cleanup_test_db(test_name);

    let account_id = "test@account.com";
    let service = setup_service_with_account(test_name, account_id).await;

    // Create email with long body
    let mut email = create_test_email(1, "Test", "test@example.com");
    email.text_body = Some("a".repeat(500)); // 500 characters

    service
        .cache_email("INBOX", &email, account_id)
        .await
        .unwrap();

    // Get in preview mode
    let emails_preview = service
        .get_cached_emails_for_account("INBOX", account_id, 1, 0, true)
        .await
        .unwrap();
    assert_eq!(emails_preview.len(), 1);

    let preview_body = emails_preview[0].body_text.as_ref().unwrap();
    assert!(
        preview_body.len() <= 203,
        "Preview body should be truncated to ~200 chars + ..."
    );
    assert!(
        preview_body.ends_with("..."),
        "Preview body should end with ..."
    );

    // Get in full mode
    let emails_full = service
        .get_cached_emails_for_account("INBOX", account_id, 1, 0, false)
        .await
        .unwrap();
    let full_body = emails_full[0].body_text.as_ref().unwrap();
    assert_eq!(full_body.len(), 500, "Full body should not be truncated");

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn test_get_email_by_uid() {
    let test_name = "get_by_uid";
    cleanup_test_db(test_name);

    let account_id = "test@account.com";
    let service = setup_service_with_account(test_name, account_id).await;

    // Cache emails
    for i in 1..=5 {
        let email = create_test_email(i, &format!("Subject {}", i), "test@example.com");
        service
            .cache_email("INBOX", &email, account_id)
            .await
            .unwrap();
    }

    // Get specific email by UID
    let email = service
        .get_email_by_uid_for_account("INBOX", 3, account_id)
        .await
        .unwrap();
    assert!(email.is_some(), "Email with UID 3 should exist");

    let email = email.unwrap();
    assert_eq!(email.uid, 3);
    assert_eq!(email.subject.as_deref(), Some("Subject 3"));

    // Try to get non-existent UID
    let email = service
        .get_email_by_uid_for_account("INBOX", 999, account_id)
        .await
        .unwrap();
    assert!(email.is_none(), "Email with UID 999 should not exist");

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn recaching_a_body_without_flags_keeps_the_stored_flags() {
    // Bodies are fetched without FLAGS, so a re-fetched message carries an
    // empty list; it must not wipe the flags the flag refresh stored.
    let test_name = "email_keeps_flags";
    cleanup_test_db(test_name);
    let account_id = "test@account.com";
    let service = setup_service_with_account(test_name, account_id).await;

    let mut read = create_test_email(1, "Subject", "test@example.com");
    read.flags = vec!["Seen".to_string()];
    service
        .cache_email("INBOX", &read, account_id)
        .await
        .unwrap();
    let mut refetched = create_test_email(1, "Subject", "test@example.com");
    refetched.flags = Vec::new(); // as a body fetch returns it
    service
        .cache_email("INBOX", &refetched, account_id)
        .await
        .unwrap();

    let cached = service
        .get_email_by_uid_for_account("INBOX", 1, account_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(cached.flags, vec!["Seen".to_string()]);
    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn test_email_update_on_conflict() {
    let test_name = "email_update";
    cleanup_test_db(test_name);

    let account_id = "test@account.com";
    let service = setup_service_with_account(test_name, account_id).await;

    // Cache initial email
    let email1 = create_test_email(1, "Original Subject", "test@example.com");
    service
        .cache_email("INBOX", &email1, account_id)
        .await
        .unwrap();

    // Cache updated email with same UID
    let mut email2 = create_test_email(1, "Updated Subject", "test@example.com");
    email2.flags = vec!["\\Seen".to_string(), "\\Flagged".to_string()];
    service
        .cache_email("INBOX", &email2, account_id)
        .await
        .unwrap();

    // Retrieve and verify it was updated, not duplicated
    let cached = service
        .get_email_by_uid_for_account("INBOX", 1, account_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        cached.subject.as_deref(),
        Some("Updated Subject"),
        "Subject should be updated"
    );
    assert_eq!(cached.flags.len(), 2, "Flags should be updated");

    // Verify only one email exists
    let count = service
        .count_emails_in_folder_for_account("INBOX", account_id)
        .await
        .unwrap();
    assert_eq!(count, 1, "Should have only 1 email (not duplicated)");

    cleanup_test_db(test_name);
}
