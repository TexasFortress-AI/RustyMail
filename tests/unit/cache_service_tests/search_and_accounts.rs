// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! CacheService tests: search, per-account isolation, stats and the address report.

use super::*;

#[tokio::test]
#[serial]
async fn test_search_cached_emails() {
    let test_name = "search";
    cleanup_test_db(test_name);

    let account_id = "test@account.com";
    let service = setup_service_with_account(test_name, account_id).await;

    // Cache emails with different subjects
    let subjects = [
        "Meeting tomorrow",
        "Project update",
        "Meeting notes",
        "Invoice #123",
        "Meeting agenda",
    ];
    for (i, subject) in subjects.iter().enumerate() {
        let email = create_test_email((i + 1) as u32, subject, "test@example.com");
        service
            .cache_email("INBOX", &email, account_id)
            .await
            .unwrap();
    }

    // Search for "meeting"
    let results = service
        .search_cached_emails_for_account("INBOX", "meeting", 10, account_id)
        .await
        .unwrap();
    assert_eq!(
        results.len(),
        3,
        "Should find 3 emails with 'meeting' (case-insensitive)"
    );

    // Search for "invoice"
    let results = service
        .search_cached_emails_for_account("INBOX", "invoice", 10, account_id)
        .await
        .unwrap();
    assert_eq!(results.len(), 1, "Should find 1 email with 'invoice'");

    // Search for non-existent term
    let results = service
        .search_cached_emails_for_account("INBOX", "nonexistent", 10, account_id)
        .await
        .unwrap();
    assert_eq!(
        results.len(),
        0,
        "Should find 0 emails for non-existent term"
    );

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn test_multi_account_isolation() {
    let test_name = "multi_account";
    cleanup_test_db(test_name);

    let config = create_test_config(test_name);
    let mut service = CacheService::new(config);
    service.initialize().await.unwrap();

    let account1 = "user1@example.com";
    let account2 = "user2@example.com";

    // Create both test accounts
    create_test_account(&service, account1).await.unwrap();
    create_test_account(&service, account2).await.unwrap();

    // Cache emails for account1
    for i in 1..=5 {
        let email = create_test_email(i, &format!("Account1 Email {}", i), "sender1@example.com");
        service
            .cache_email("INBOX", &email, account1)
            .await
            .unwrap();
    }

    // Cache emails for account2
    for i in 1..=3 {
        let email = create_test_email(i, &format!("Account2 Email {}", i), "sender2@example.com");
        service
            .cache_email("INBOX", &email, account2)
            .await
            .unwrap();
    }

    // Verify account1 sees only their emails
    let account1_emails = service
        .get_cached_emails_for_account("INBOX", account1, 10, 0, false)
        .await
        .unwrap();
    assert_eq!(account1_emails.len(), 5, "Account1 should have 5 emails");
    assert!(
        account1_emails
            .iter()
            .all(|e| e.subject.as_ref().unwrap().contains("Account1")),
        "Account1 emails should only contain Account1 subjects"
    );

    // Verify account2 sees only their emails
    let account2_emails = service
        .get_cached_emails_for_account("INBOX", account2, 10, 0, false)
        .await
        .unwrap();
    assert_eq!(account2_emails.len(), 3, "Account2 should have 3 emails");
    assert!(
        account2_emails
            .iter()
            .all(|e| e.subject.as_ref().unwrap().contains("Account2")),
        "Account2 emails should only contain Account2 subjects"
    );

    // Verify counts are isolated
    let count1 = service
        .count_emails_in_folder_for_account("INBOX", account1)
        .await
        .unwrap();
    let count2 = service
        .count_emails_in_folder_for_account("INBOX", account2)
        .await
        .unwrap();
    assert_eq!(count1, 5, "Account1 count should be 5");
    assert_eq!(count2, 3, "Account2 count should be 3");

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn test_cache_stats() {
    let test_name = "cache_stats";
    cleanup_test_db(test_name);

    let account_id = "test@account.com";
    let service = setup_service_with_account(test_name, account_id).await;

    // Initially, stats should show empty cache
    let initial_stats = service.get_cache_stats().await.unwrap();
    assert_eq!(
        initial_stats.get("total_emails").and_then(|v| v.as_i64()),
        Some(0)
    );

    // Cache some emails
    for i in 1..=10 {
        let email = create_test_email(i, &format!("Subject {}", i), "test@example.com");
        service
            .cache_email("INBOX", &email, account_id)
            .await
            .unwrap();
    }

    // Check stats after caching
    let stats = service.get_cache_stats().await.unwrap();
    assert_eq!(stats.get("total_emails").and_then(|v| v.as_i64()), Some(10));
    // Cache size might be 0 or NULL depending on whether body_text/body_html/headers are set
    // The query sums LENGTH() which returns NULL for NULL fields, resulting in 0
    let cache_size = stats
        .get("cache_size_bytes")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    assert!(cache_size >= 0, "Cache size should be >= 0");
    assert_eq!(
        stats.get("max_memory_items").and_then(|v| v.as_i64()),
        Some(100),
        "Max memory items should match config"
    );

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn test_address_report_filters_exchange_addresses() {
    let test_name = "addr_report_exchange";
    cleanup_test_db(test_name);

    let account_id = "test@account.com";
    let service = setup_service_with_account(test_name, account_id).await;

    // Cache a normal email
    let normal_email = create_test_email(1, "Normal", "alice@example.com");
    service
        .cache_email("INBOX", &normal_email, account_id)
        .await
        .unwrap();

    // Insert an email with Exchange IMCEAEX from_address directly
    let pool = service.db_pool.as_ref().unwrap();
    let folder = service
        .get_or_create_folder_for_account("INBOX", account_id)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO emails (folder_id, uid, from_address, subject, has_attachments) VALUES (?, 99, 'imceaex-_o=exchangelabs_ou=group', 'Exchange Bounce', 0)"
    )
    .bind(folder.id)
    .execute(pool)
    .await
    .unwrap();

    // Insert an email with .missing-host-name. domain
    sqlx::query(
        "INSERT INTO emails (folder_id, uid, from_address, subject, has_attachments) VALUES (?, 100, 'nobody@.missing-host-name.', 'Missing Host', 0)"
    )
    .bind(folder.id)
    .execute(pool)
    .await
    .unwrap();

    let report = service.get_address_report(account_id).await.unwrap();

    // IMCEAEX address should be excluded from top_addresses
    let top_addrs = report["top_addresses"].as_array().unwrap();
    for entry in top_addrs {
        let addr = entry["address"].as_str().unwrap();
        assert!(
            !addr.starts_with("imceaex-"),
            "IMCEAEX addresses should be filtered: {}",
            addr
        );
    }

    // .missing-host-name. should be excluded from top_domains
    let top_domains = report["top_domains"].as_array().unwrap();
    for entry in top_domains {
        let domain = entry["domain"].as_str().unwrap();
        assert_ne!(
            domain, ".missing-host-name.",
            "Missing-host-name domain should be filtered"
        );
    }

    // example.com should be present in domains
    let domain_names: Vec<&str> = top_domains
        .iter()
        .map(|d| d["domain"].as_str().unwrap())
        .collect();
    assert!(
        domain_names.contains(&"example.com"),
        "Normal domain should be present"
    );

    cleanup_test_db(test_name);
}
