// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The Outbox cleanup runs every minute for every account. It must not log
//! in when it has nothing it could delete, and it must not retry a failed
//! login every minute: repeated failed logins can keep a mail host's
//! brute-force lock on the account.

use super::mcp_http::{cleanup_test_db, create_test_dashboard_state, setup_test_env};
use super::outbox_worker::{make_queue_item, register_imap_and_smtp_account};
use rustymail::dashboard::services::outbox_worker::OutboxWorker;
use serial_test::serial;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// A "mail server" that counts connection attempts and closes each one, so
/// every login fails.
async fn counting_server() -> (u16, Arc<AtomicUsize>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let attempts = Arc::new(AtomicUsize::new(0));
    let counter = attempts.clone();
    tokio::spawn(async move {
        while let Ok((socket, _)) = listener.accept().await {
            counter.fetch_add(1, Ordering::SeqCst);
            drop(socket);
        }
    });
    (port, attempts)
}

#[tokio::test]
#[serial]
async fn cleanup_does_not_log_in_when_nothing_could_be_deleted() {
    setup_test_env();
    let name = "outbox_cleanup_no_login";
    let state = create_test_dashboard_state(name).await;
    let (port, attempts) = counting_server().await;
    register_imap_and_smtp_account(&state, "idle@example.test", port, port).await;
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
        .expect("cleanup runs");

    assert_eq!(
        attempts.load(Ordering::SeqCst),
        0,
        "no sent or failed items, so there is nothing to delete and no reason to log in"
    );
    cleanup_test_db(name);
}

#[tokio::test]
#[serial]
async fn a_failed_cleanup_login_is_not_retried_on_the_next_pass() {
    setup_test_env();
    let name = "outbox_cleanup_backoff";
    let state = create_test_dashboard_state(name).await;
    let account = "failing@example.test";
    let (port, attempts) = counting_server().await;
    register_imap_and_smtp_account(&state, account, port, port).await;
    let sent = state
        .outbox_queue_service
        .enqueue(make_queue_item(account, "Sent Subject", 3))
        .await
        .unwrap();
    state
        .outbox_queue_service
        .mark_complete(sent)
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
        .expect("first pass runs");
    let after_first = attempts.load(Ordering::SeqCst);
    assert!(after_first >= 1, "the first pass tries to log in");

    worker
        .cleanup_orphaned_outbox_emails()
        .await
        .expect("second pass runs");
    assert_eq!(
        attempts.load(Ordering::SeqCst),
        after_first,
        "right after a failed login, the next pass backs off instead of trying again"
    );
    cleanup_test_db(name);
}
