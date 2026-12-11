// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The outbox as it runs in the server: the worker loop itself sends queued
//! mail, an email being sent is claimed so it is not sent twice, and the
//! Sent folder's cache is cleared so the dashboard shows the sent email.

use super::fake_imap_server::{spawn_fake_imap, SharedMailbox};
use super::fake_smtp_server::spawn_fake_smtp;
use super::mcp_http::{cleanup_test_db, create_test_dashboard_state, setup_test_env};
use super::outbox_worker::{make_queue_item, register_imap_and_smtp_account};
use actix_web::web::Data;
use rustymail::dashboard::services::outbox_queue::OutboxStatus;
use rustymail::dashboard::services::outbox_worker::OutboxWorker;
use rustymail::dashboard::services::DashboardState;
use rustymail::imap::types::Email;
use serial_test::serial;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A test state with one account on fake IMAP and SMTP servers.
async fn outbox_state(name: &str, account: &str) -> (Data<DashboardState>, SharedMailbox) {
    setup_test_env();
    let state = create_test_dashboard_state(name).await;
    let (imap_port, mailbox) = spawn_fake_imap(vec![]).await;
    {
        let mut mb = mailbox.lock().unwrap();
        mb.folders.insert("Outbox".to_string(), Vec::new());
        mb.folders.insert("Sent".to_string(), Vec::new());
    }
    let (smtp_port, _) = spawn_fake_smtp(false).await;
    register_imap_and_smtp_account(&state, account, imap_port, smtp_port).await;
    (state, mailbox)
}

fn worker(state: &Data<DashboardState>) -> OutboxWorker {
    OutboxWorker::new(
        state.outbox_queue_service.clone(),
        state.smtp_service.clone(),
        state.imap_session_factory.clone(),
        state.account_service.clone(),
        state.cache_service.clone(),
    )
}

async fn statuses(state: &Data<DashboardState>, account: &str) -> Vec<OutboxStatus> {
    let items = state.outbox_queue_service.get_by_account(account).await;
    items.unwrap().into_iter().map(|i| i.status).collect()
}

#[tokio::test]
#[serial]
async fn an_email_being_sent_is_claimed_and_not_handed_out_again() {
    let name = "outbox_claim";
    let account = "outbox-claim@example.test";
    let (state, _mailbox) = outbox_state(name, account).await;
    let queue = &state.outbox_queue_service;
    let id = queue
        .enqueue(make_queue_item(account, "Claimed", 3))
        .await
        .unwrap();

    let next = queue.get_next_pending().await.unwrap().expect("queued");
    assert_eq!(next.id, Some(id));
    queue.mark_sending(id).await.unwrap();

    assert_eq!(statuses(&state, account).await, [OutboxStatus::Sending]);
    assert!(
        queue.get_next_pending().await.unwrap().is_none(),
        "an email being sent must not be picked up a second time"
    );
    cleanup_test_db(name);
}

#[tokio::test]
#[serial]
async fn sending_clears_the_cached_sent_folder() {
    let name = "outbox_sent_cache";
    let account = "outbox-cache@example.test";
    let (state, _mailbox) = outbox_state(name, account).await;
    let stale = Email {
        uid: 99,
        flags: vec![],
        envelope: None,
        internal_date: None,
        body: None,
        mime_parts: vec![],
        text_body: None,
        html_body: None,
        attachments: vec![],
    };
    let cache = &state.cache_service;
    cache.cache_email("Sent", &stale, account).await.unwrap();
    assert_eq!(
        cache
            .count_emails_in_folder_for_account("Sent", account)
            .await
            .unwrap(),
        1
    );
    state
        .outbox_queue_service
        .enqueue(make_queue_item(account, "Fresh", 3))
        .await
        .unwrap();

    worker(&state).process_next().await.unwrap();

    assert_eq!(statuses(&state, account).await, [OutboxStatus::Sent]);
    assert_eq!(
        cache
            .count_emails_in_folder_for_account("Sent", account)
            .await
            .unwrap(),
        0,
        "the Sent cache is cleared so the dashboard re-reads it"
    );
    cleanup_test_db(name);
}

#[tokio::test]
#[serial]
async fn the_running_worker_sends_queued_mail_and_cleans_up_only_now_and_then() {
    let name = "outbox_running";
    let account = "outbox-running@example.test";
    let (state, mailbox) = outbox_state(name, account).await;
    for (subject, retries) in [("First", 3), ("Second", 4)] {
        state
            .outbox_queue_service
            .enqueue(make_queue_item(account, subject, retries))
            .await
            .unwrap();
    }
    std::env::set_var("OUTBOX_WORKER_INTERVAL_SECONDS", "1");
    let running = tokio::spawn(Arc::new(worker(&state)).start());
    std::env::remove_var("OUTBOX_WORKER_INTERVAL_SECONDS");

    let deadline = Instant::now() + Duration::from_secs(15);
    while statuses(&state, account).await != [OutboxStatus::Sent, OutboxStatus::Sent] {
        assert!(!running.is_finished(), "the worker loop stopped");
        assert!(
            Instant::now() < deadline,
            "the worker never sent both emails"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    running.abort();

    // Cleanup runs every 12th poll; within the first few it must not have
    // searched the Outbox for orphans.
    let commands = mailbox.lock().unwrap().commands.join("\n").to_uppercase();
    assert!(!commands.contains("SEARCH ALL"), "{commands}");
    cleanup_test_db(name);
}
