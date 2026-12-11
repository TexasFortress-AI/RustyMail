// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! An email the server was sending when it stopped (a restart, a crash) is
//! left as "sending". When the worker starts again it must send it, not
//! leave it stuck forever, neither sent nor failed.

use super::fake_imap_server::spawn_fake_imap;
use super::fake_smtp_server::spawn_fake_smtp;
use super::mcp_http::{cleanup_test_db, create_test_dashboard_state, setup_test_env};
use super::outbox_worker::{make_queue_item, register_imap_and_smtp_account};
use rustymail::dashboard::services::outbox_queue::OutboxStatus;
use rustymail::dashboard::services::outbox_worker::OutboxWorker;
use serial_test::serial;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[tokio::test]
#[serial]
async fn an_email_interrupted_mid_send_is_sent_when_the_worker_starts() {
    setup_test_env();
    let name = "outbox_requeue";
    let account = "outbox-requeue@example.test";
    let state = create_test_dashboard_state(name).await;
    let (imap_port, mailbox) = spawn_fake_imap(vec![]).await;
    {
        let mut mb = mailbox.lock().unwrap();
        mb.folders.insert("Outbox".to_string(), Vec::new());
        mb.folders.insert("Sent".to_string(), Vec::new());
    }
    let (smtp_port, smtp) = spawn_fake_smtp(false).await;
    register_imap_and_smtp_account(&state, account, imap_port, smtp_port).await;

    // The previous run claimed the email, then stopped before sending it.
    let queue = &state.outbox_queue_service;
    let id = queue
        .enqueue(make_queue_item(account, "Interrupted", 3))
        .await
        .unwrap();
    queue.mark_sending(id).await.unwrap();
    // An email sent long ago must not go out again.
    let done = queue
        .enqueue(make_queue_item(account, "Already sent", 4))
        .await
        .unwrap();
    queue.mark_complete(done).await.unwrap();

    std::env::set_var("OUTBOX_WORKER_INTERVAL_SECONDS", "1");
    let worker = Arc::new(OutboxWorker::new(
        queue.clone(),
        state.smtp_service.clone(),
        state.imap_session_factory.clone(),
        state.account_service.clone(),
        state.cache_service.clone(),
    ));
    std::env::remove_var("OUTBOX_WORKER_INTERVAL_SECONDS");
    let running = tokio::spawn(worker.start());

    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        // Wait until nothing is queued or being sent, then count what went out.
        let items = queue.get_by_account(account).await.unwrap();
        let statuses: Vec<_> = items.iter().map(|i| i.status.clone()).collect();
        if statuses.iter().all(|s| *s == OutboxStatus::Sent) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "still {:?} after the worker restarted",
            statuses
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    running.abort();
    let messages = smtp.lock().unwrap().messages.clone();
    assert_eq!(messages.len(), 1, "only the interrupted email is sent");
    assert!(messages[0].contains("Subject: Interrupted"));
    cleanup_test_db(name);
}
