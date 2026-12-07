// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Real integration tests for `SyncService::sync_all_folders` / `session_sync.rs`
//! and `SyncService::full_sync_folder` against the in-process TLS fake IMAP server.

use super::fake_imap_server::{spawn_fake_imap, FakeMessage};
use super::mcp_http::{
    cleanup_test_db, create_test_dashboard_state, register_fake_imap_account, setup_test_env,
};
use rustymail::dashboard::services::cache::SyncStatus;
use rustymail::dashboard::services::sync::SyncError;
use serial_test::serial;

fn raw_email(msg_id: &str, subject: &str, body: &str) -> String {
    format!(
        "From: sender@example.test\r\n\
         To: owner@example.test\r\n\
         Subject: {subject}\r\n\
         Message-ID: {msg_id}\r\n\
         Content-Type: text/plain; charset=utf-8\r\n\
         \r\n\
         {body}\r\n"
    )
}

#[tokio::test]
#[serial]
async fn sync_all_folders_reuses_single_session_and_uses_incremental_uids() {
    setup_test_env();
    let name = "session_sync_multi_folder";
    let state = create_test_dashboard_state(name).await;
    let account = "sess-sync@example.test";

    let (port, mailbox) =
        spawn_fake_imap(vec![(10, "<i10@example.test>"), (20, "<i20@example.test>")]).await;
    {
        let mut mb = mailbox.lock().unwrap();
        mb.folders.insert(
            "Archive".to_string(),
            vec![FakeMessage {
                uid: 50,
                message_id: "<a50@example.test>".to_string(),
            }],
        );
        mb.folders.insert("Drafts".to_string(), Vec::new());
        mb.raw_bodies.insert(
            "<i10@example.test>".to_string(),
            raw_email("<i10@example.test>", "Inbox 10", "First inbox"),
        );
        mb.raw_bodies.insert(
            "<i20@example.test>".to_string(),
            raw_email("<i20@example.test>", "Inbox 20", "Second inbox"),
        );
        mb.raw_bodies.insert(
            "<a50@example.test>".to_string(),
            raw_email("<a50@example.test>", "Archive 50", "Archived body"),
        );
    }
    register_fake_imap_account(&state, account, port).await;

    // 1. Initial sync across all 3 folders uses exactly 1 IMAP connection and logs out
    state
        .sync_service
        .sync_all_folders(account)
        .await
        .expect("initial sync_all_folders");

    {
        let mb = mailbox.lock().unwrap();
        assert_eq!(
            mb.connections, 1,
            "sync_all_folders must reuse a single IMAP session across folders"
        );
        assert!(mb.commands.iter().any(|c| c.eq_ignore_ascii_case("LOGOUT")));
    }

    assert_eq!(
        state
            .cache_service
            .count_emails_in_folder_for_account("INBOX", account)
            .await
            .unwrap(),
        2
    );
    assert_eq!(
        state
            .cache_service
            .count_emails_in_folder_for_account("Archive", account)
            .await
            .unwrap(),
        1
    );
    let inbox_state = state
        .cache_service
        .get_sync_state("INBOX", account)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(inbox_state.last_uid_synced, Some(20));
    assert_eq!(inbox_state.sync_status, SyncStatus::Idle);

    let archive_state = state
        .cache_service
        .get_sync_state("Archive", account)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(archive_state.last_uid_synced, Some(50));
    assert_eq!(archive_state.sync_status, SyncStatus::Idle);

    // 2. Append UID 25 to INBOX; second sync uses incremental UID ranges
    {
        let mut mb = mailbox.lock().unwrap();
        mb.commands.clear();
        mb.folders.get_mut("INBOX").unwrap().push(FakeMessage {
            uid: 25,
            message_id: "<i25@example.test>".to_string(),
        });
        mb.raw_bodies.insert(
            "<i25@example.test>".to_string(),
            raw_email("<i25@example.test>", "Inbox 25", "Third inbox"),
        );
    }

    state
        .sync_service
        .sync_all_folders(account)
        .await
        .expect("second sync_all_folders");

    {
        let mb = mailbox.lock().unwrap();
        assert_eq!(mb.connections, 2);
        assert!(
            mb.commands
                .iter()
                .any(|c| c.to_ascii_uppercase().contains("UID SEARCH UID 21:*")),
            "expected incremental INBOX search UID 21:*, saw {:?}",
            mb.commands
        );
        assert!(
            mb.commands
                .iter()
                .any(|c| c.to_ascii_uppercase().contains("UID SEARCH UID 51:*")),
            "expected incremental Archive search UID 51:*, saw {:?}",
            mb.commands
        );
    }

    assert_eq!(
        state
            .cache_service
            .count_emails_in_folder_for_account("INBOX", account)
            .await
            .unwrap(),
        3
    );
    let inbox_after = state
        .cache_service
        .get_sync_state("INBOX", account)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(inbox_after.last_uid_synced, Some(25));

    cleanup_test_db(name);
}

#[tokio::test]
#[serial]
async fn full_sync_folder_clears_stale_cache_and_rejects_unknown_account() {
    setup_test_env();
    let name = "session_sync_full";
    let state = create_test_dashboard_state(name).await;
    let account = "full-sync@example.test";

    let (port, mailbox) = spawn_fake_imap(vec![(7, "<live7@example.test>")]).await;
    mailbox.lock().unwrap().raw_bodies.insert(
        "<live7@example.test>".to_string(),
        raw_email("<live7@example.test>", "Live 7", "Still on server"),
    );
    register_fake_imap_account(&state, account, port).await;

    // Seed a stale cached email (UID 999) not present on the IMAP server
    let stale = rustymail::imap::types::Email {
        uid: 999,
        flags: vec![],
        internal_date: None,
        envelope: None,
        body: None,
        mime_parts: vec![],
        text_body: Some("stale".to_string()),
        html_body: None,
        attachments: vec![],
    };
    state
        .cache_service
        .cache_email("INBOX", &stale, account)
        .await
        .unwrap();

    state
        .sync_service
        .full_sync_folder(account, "INBOX")
        .await
        .expect("full_sync_folder");

    assert!(
        state
            .cache_service
            .get_email_by_uid_for_account("INBOX", 999, account)
            .await
            .unwrap()
            .is_none(),
        "stale UID 999 must be cleared by full_sync_folder"
    );
    assert!(
        state
            .cache_service
            .get_email_by_uid_for_account("INBOX", 7, account)
            .await
            .unwrap()
            .is_some(),
        "live UID 7 must be cached after full_sync_folder"
    );

    let err = state
        .sync_service
        .sync_all_folders("missing@example.test")
        .await
        .unwrap_err();
    assert!(matches!(err, SyncError::AccountError(_)), "got {err:?}");

    cleanup_test_db(name);
}
