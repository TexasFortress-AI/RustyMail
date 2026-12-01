// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The flag filter of the cached-email listing takes flag names from an MCP
//! tool call, so they are data: a name holding SQL must match nothing, never
//! widen the query to other folders.

use super::cache_after_move::cached;
use super::write_tools_account_routing::{harness, ACCOUNT_B};
use rustymail::dashboard::services::cache::{CacheConfig, CacheService};
use serial_test::serial;

#[tokio::test]
#[serial]
async fn a_flag_name_holding_sql_matches_nothing() {
    let h = harness(vec![(1, "<m1@example.test>")]).await;
    let mut cache = CacheService::new(CacheConfig {
        database_url: format!(
            "sqlite:{}",
            h._config_dir.path().join("accounts.db").display()
        ),
        ..CacheConfig::default()
    });
    cache.initialize().await.unwrap();
    cache
        .cache_email("INBOX", &cached(1), ACCOUNT_B)
        .await
        .unwrap();
    cache
        .cache_email("Private", &cached(2), ACCOUNT_B)
        .await
        .unwrap();

    let injected = vec![r#"x"%' OR 1=1 OR flags LIKE '%"#.to_string()];
    let include = cache
        .get_cached_emails_by_flags("INBOX", ACCOUNT_B, &injected, &[], 50, 0)
        .await
        .unwrap();
    assert!(include.is_empty(), "no message has that flag: {include:?}");

    let exclude = cache
        .get_cached_emails_by_flags("INBOX", ACCOUNT_B, &[], &injected, 50, 0)
        .await
        .unwrap();
    let uids: Vec<u32> = exclude.iter().map(|email| email.uid).collect();
    assert_eq!(uids, vec![1], "only the INBOX message, never Private's");
}

#[tokio::test]
#[serial]
async fn real_flags_still_filter() {
    let h = harness(vec![(1, "<m1@example.test>")]).await;
    let mut cache = CacheService::new(CacheConfig {
        database_url: format!(
            "sqlite:{}",
            h._config_dir.path().join("accounts.db").display()
        ),
        ..CacheConfig::default()
    });
    cache.initialize().await.unwrap();
    let mut read = cached(1);
    read.flags = vec!["Seen".to_string()];
    cache.cache_email("INBOX", &read, ACCOUNT_B).await.unwrap();
    cache
        .cache_email("INBOX", &cached(2), ACCOUNT_B)
        .await
        .unwrap();

    let seen = ["Seen".to_string()];
    let uids = |emails: Vec<rustymail::dashboard::services::cache::CachedEmail>| {
        emails.iter().map(|email| email.uid).collect::<Vec<u32>>()
    };
    let only_read = cache
        .get_cached_emails_by_flags("INBOX", ACCOUNT_B, &seen, &[], 50, 0)
        .await
        .unwrap();
    assert_eq!(uids(only_read), vec![1]);
    let only_unread = cache
        .get_cached_emails_by_flags("INBOX", ACCOUNT_B, &[], &seen, 50, 0)
        .await
        .unwrap();
    assert_eq!(uids(only_unread), vec![2]);
}
