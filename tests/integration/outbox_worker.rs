// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Real integration tests for `OutboxWorker` (outbox_worker.rs) against
//! in-process TLS fake IMAP and fake SMTP servers.

use super::fake_imap_server::{spawn_fake_imap, FakeMessage};
use super::fake_smtp_server::spawn_fake_smtp;
use super::mcp_http::{cleanup_test_db, create_test_dashboard_state, setup_test_env};
use chrono::Utc;
use rustymail::dashboard::services::account::Account;
use rustymail::dashboard::services::outbox_queue::{OutboxQueueItem, OutboxStatus};
use rustymail::dashboard::services::outbox_worker::OutboxWorker;
use serial_test::serial;

pub(super) async fn register_imap_and_smtp_account(
    state: &actix_web::web::Data<rustymail::dashboard::services::DashboardState>,
    email: &str,
    imap_port: u16,
    smtp_port: u16,
) {
    register_test_account(state, email, imap_port, smtp_port, false).await;
}

async fn register_test_account(
    state: &actix_web::web::Data<rustymail::dashboard::services::DashboardState>,
    email: &str,
    imap_port: u16,
    smtp_port: u16,
    oauth: bool,
) {
    std::env::set_var("RUSTYMAIL_ALLOW_INVALID_MAIL_CERTS", "true");
    let account = Account {
        email_address: email.to_string(),
        id: email.to_string(),
        display_name: "Outbox Tester".to_string(),
        provider_type: None,
        imap_host: "127.0.0.1".to_string(),
        imap_port: imap_port as i64,
        imap_user: email.to_string(),
        imap_pass: "pw".to_string(),
        imap_use_tls: true,
        imap_use_starttls: false,
        smtp_host: Some("127.0.0.1".to_string()),
        smtp_port: Some(smtp_port as i64),
        smtp_user: Some(email.to_string()),
        smtp_pass: (!oauth).then(|| "pw".into()),
        smtp_use_tls: Some(true),
        smtp_use_starttls: Some(false),
        is_active: true,
        is_default: true,
        connection_status: None,
        oauth_provider: oauth.then(|| "google".into()),
        oauth_access_token: oauth.then(|| "fixture-token".into()),
        oauth_refresh_token: None,
        oauth_token_expiry: None,
    };
    state
        .account_service
        .lock()
        .await
        .create_account(account)
        .await
        .expect("register fake IMAP+SMTP account");
}

pub(super) fn make_queue_item(account: &str, subject: &str, max_retries: i32) -> OutboxQueueItem {
    let raw = format!(
        "From: {account}\r\n\
         To: rcpt@example.test\r\n\
         Subject: {subject}\r\n\
         Message-ID: <outbox-{max_retries}@example.test>\r\n\
         Content-Type: text/plain; charset=utf-8\r\n\
         \r\n\
         Hello from outbox worker\r\n"
    );
    OutboxQueueItem {
        id: None,
        account_email: account.to_string(),
        message_id: Some(format!("<outbox-{max_retries}@example.test>")),
        to_addresses: vec!["rcpt@example.test".to_string()],
        cc_addresses: None,
        bcc_addresses: None,
        subject: subject.to_string(),
        body_text: "Hello from outbox worker".to_string(),
        body_html: None,
        raw_email_bytes: raw.into_bytes(),
        status: OutboxStatus::Pending,
        smtp_sent: false,
        outbox_saved: false,
        sent_folder_saved: false,
        retry_count: 0,
        max_retries,
        last_error: None,
        created_at: Utc::now(),
        smtp_sent_at: None,
        last_retry_at: None,
        completed_at: None,
    }
}

#[tokio::test]
#[serial]
async fn process_next_saves_to_outbox_sends_smtp_moves_to_sent_and_clears_outbox() {
    setup_test_env();
    let name = "outbox_worker_happy";
    let state = create_test_dashboard_state(name).await;
    let account = "outbox-happy@example.test";

    let (imap_port, mailbox) = spawn_fake_imap(vec![]).await;
    {
        let mut mb = mailbox.lock().unwrap();
        mb.folders.insert("Outbox".to_string(), Vec::new());
        mb.folders.insert("Sent".to_string(), Vec::new());
    }
    let (smtp_port, smtp_state) = spawn_fake_smtp(false).await;
    register_test_account(&state, account, imap_port, smtp_port, false).await;

    let item_id = state
        .outbox_queue_service
        .enqueue(make_queue_item(account, "Quarterly Report", 3))
        .await
        .expect("enqueue item");

    let worker = OutboxWorker::new(
        state.outbox_queue_service.clone(),
        state.smtp_service.clone(),
        state.imap_session_factory.clone(),
        state.account_service.clone(),
        state.cache_service.clone(),
    );

    worker.process_next().await.expect("process_next succeeds");

    // 1. SMTP received the message with expected recipient & subject
    {
        let st = smtp_state.lock().unwrap();
        assert_eq!(
            st.messages.len(),
            1,
            "SMTP should receive exactly 1 message"
        );
        assert!(
            st.rcpt_to.iter().any(|r| r.contains("rcpt@example.test")),
            "rcpt_to: {:?}",
            st.rcpt_to
        );
        assert!(st.messages[0].contains("Subject: Quarterly Report"));
    }

    // 2. IMAP Outbox was appended then deleted; Sent now holds the message
    {
        let mb = mailbox.lock().unwrap();
        assert!(
            mb.appended.iter().any(|a| a.folder == "Outbox"),
            "must append to Outbox first: {:?}",
            mb.appended
        );
        assert!(
            mb.appended.iter().any(|a| a.folder == "Sent"),
            "must append to Sent after SMTP send: {:?}",
            mb.appended
        );
        assert!(
            mb.folders["Outbox"].is_empty(),
            "Outbox must be cleared after moving to Sent"
        );
        assert_eq!(mb.folders["Sent"].len(), 1, "Sent must contain 1 message");
    }

    // 3. Queue item in DB is marked sent with all 3 stage flags set
    let items = state
        .outbox_queue_service
        .get_by_account(account)
        .await
        .unwrap();
    let item = items.iter().find(|i| i.id == Some(item_id)).unwrap();
    assert_eq!(item.status, OutboxStatus::Sent);
    assert!(item.outbox_saved);
    assert!(item.smtp_sent);
    assert!(item.sent_folder_saved);
    assert!(item.completed_at.is_some());

    cleanup_test_db(name);
}

#[tokio::test]
#[serial]
async fn process_next_retries_then_marks_failed_when_smtp_rejects() {
    setup_test_env();
    let name = "outbox_worker_retry";
    let state = create_test_dashboard_state(name).await;
    let account = "outbox-retry@example.test";

    let (imap_port, mailbox) = spawn_fake_imap(vec![]).await;
    mailbox
        .lock()
        .unwrap()
        .folders
        .insert("Outbox".to_string(), Vec::new());
    let (smtp_port, _smtp_state) = spawn_fake_smtp(true).await;
    register_test_account(&state, account, imap_port, smtp_port, false).await;

    let item_id = state
        .outbox_queue_service
        .enqueue(make_queue_item(account, "Will Bounce", 1))
        .await
        .expect("enqueue item");

    let worker = OutboxWorker::new(
        state.outbox_queue_service.clone(),
        state.smtp_service.clone(),
        state.imap_session_factory.clone(),
        state.account_service.clone(),
        state.cache_service.clone(),
    );

    // First attempt fails SMTP -> eligible for 1 retry (status=pending, retry_count=1)
    worker.process_next().await.expect("first attempt");
    let after_first = state
        .outbox_queue_service
        .get_by_account(account)
        .await
        .unwrap()
        .into_iter()
        .find(|i| i.id == Some(item_id))
        .unwrap();
    assert_eq!(after_first.status, OutboxStatus::Pending);
    assert_eq!(
        after_first.retry_count, 1,
        "retry_if_eligible must increment retry_count"
    );
    assert!(after_first.outbox_saved);
    assert!(!after_first.smtp_sent);

    // Second attempt exhausts max_retries -> marked failed with error message
    worker.process_next().await.expect("second attempt");
    let after_second = state
        .outbox_queue_service
        .get_by_account(account)
        .await
        .unwrap()
        .into_iter()
        .find(|i| i.id == Some(item_id))
        .unwrap();
    assert_eq!(after_second.status, OutboxStatus::Failed);
    assert!(
        after_second
            .last_error
            .as_deref()
            .unwrap_or("")
            .contains("SMTP send failed"),
        "expected SMTP failure reason, got {:?}",
        after_second.last_error
    );
    // Should not double-append to Outbox on retry since outbox_saved was already true
    assert_eq!(
        mailbox
            .lock()
            .unwrap()
            .appended
            .iter()
            .filter(|a| a.folder == "Outbox")
            .count(),
        1
    );

    cleanup_test_db(name);
}

#[tokio::test]
#[serial]
async fn cleanup_orphaned_outbox_emails_deletes_old_completed_only() {
    setup_test_env();
    let name = "outbox_worker_orphans";
    let state = create_test_dashboard_state(name).await;
    let account = "outbox-orphan@example.test";

    let (imap_port, mailbox) = spawn_fake_imap(vec![]).await;
    let recent_imap_date = Utc::now().format("%d-%b-%Y %H:%M:%S +0000").to_string();
    {
        let mut mb = mailbox.lock().unwrap();
        mb.folders.insert(
            "Outbox".to_string(),
            vec![
                FakeMessage {
                    uid: 10,
                    message_id: "<old-orphan@example.test>".to_string(),
                },
                FakeMessage {
                    uid: 11,
                    message_id: "<recent-completed@example.test>".to_string(),
                },
                FakeMessage {
                    uid: 12,
                    message_id: "<old-pending@example.test>".to_string(),
                },
            ],
        );
        mb.raw_bodies.insert(
            "<old-orphan@example.test>".to_string(),
            "From: a@example.test\r\nSubject: Completed Subject\r\nMessage-ID: <old-orphan@example.test>\r\n\r\nold".to_string(),
        );
        mb.internal_dates.insert(
            "<old-orphan@example.test>".to_string(),
            "01-Jan-2025 00:00:00 +0000".to_string(),
        );
        mb.raw_bodies.insert(
            "<recent-completed@example.test>".to_string(),
            "From: a@example.test\r\nSubject: Completed Subject\r\nMessage-ID: <recent-completed@example.test>\r\n\r\nnew".to_string(),
        );
        mb.internal_dates.insert(
            "<recent-completed@example.test>".to_string(),
            recent_imap_date,
        );
        mb.raw_bodies.insert(
            "<old-pending@example.test>".to_string(),
            "From: a@example.test\r\nSubject: Still In Flight\r\nMessage-ID: <old-pending@example.test>\r\n\r\nkeep".to_string(),
        );
        mb.internal_dates.insert(
            "<old-pending@example.test>".to_string(),
            "01-Jan-2025 00:00:00 +0000".to_string(),
        );
    }
    let (smtp_port, _) = spawn_fake_smtp(false).await;
    register_test_account(&state, account, imap_port, smtp_port, false).await;

    // Record a completed queue item for "Completed Subject"
    let completed_id = state
        .outbox_queue_service
        .enqueue(make_queue_item(account, "Completed Subject", 3))
        .await
        .unwrap();
    state
        .outbox_queue_service
        .mark_complete(completed_id)
        .await
        .unwrap();

    let worker = OutboxWorker::new(
        state.outbox_queue_service.clone(),
        state.smtp_service.clone(),
        state.imap_session_factory.clone(),
        state.account_service.clone(),
        state.cache_service.clone(),
    );

    worker
        .cleanup_orphaned_outbox_emails()
        .await
        .expect("cleanup succeeds");

    let remaining_uids: Vec<u32> = mailbox.lock().unwrap().folders["Outbox"]
        .iter()
        .map(|m| m.uid)
        .collect();
    assert_eq!(
        remaining_uids,
        vec![11, 12],
        "only old completed orphan (UID 10) must be deleted"
    );

    cleanup_test_db(name);
}

#[tokio::test]
#[serial]
async fn queued_google_reply_authenticates_with_xoauth2_over_tls() {
    setup_test_env();
    let name = "google_queued_reply";
    let state = create_test_dashboard_state(name).await;
    let account = "reply@workspace.example";
    let (imap, _) = spawn_fake_imap(vec![]).await;
    let (smtp, received) = spawn_fake_smtp(false).await;
    register_test_account(&state, account, imap, smtp, true).await;
    let id = state
        .outbox_queue_service
        .enqueue(make_queue_item(account, "Test reply", 0))
        .await
        .unwrap();
    let worker = OutboxWorker::new(
        state.outbox_queue_service.clone(),
        state.smtp_service.clone(),
        state.imap_session_factory.clone(),
        state.account_service.clone(),
        state.cache_service.clone(),
    );
    worker.process_next().await.unwrap();
    assert_eq!(
        state
            .outbox_queue_service
            .submission_status(id, account)
            .await
            .unwrap(),
        Some(OutboxStatus::Sent)
    );
    let server = received.lock().unwrap();
    assert!(server.used_xoauth2);
    assert_eq!(server.messages.len(), 1);
    assert!(server.messages[0].contains("Test reply"));
    cleanup_test_db(name);
}
