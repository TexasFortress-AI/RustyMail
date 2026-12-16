// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! An email must never go out twice. When the worker cannot know whether the
//! mail server took a message (the server stopped mid-send, or the connection
//! dropped before the server answered), it marks the email failed and says
//! why, instead of sending it again. What it does know is finished.

use super::fake_imap_server::spawn_fake_imap;
use super::fake_smtp_server::{spawn_fake_smtp, SharedSmtp};
use super::mcp_http::{cleanup_test_db, create_test_dashboard_state, setup_test_env};
use super::outbox_worker::{make_queue_item, register_imap_and_smtp_account};
use actix_web::web;
use rustymail::dashboard::services::outbox_queue::{OutboxQueueItem, OutboxStatus};
use rustymail::dashboard::services::outbox_worker::OutboxWorker;
use rustymail::dashboard::services::DashboardState;
use serial_test::serial;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A test account with an Outbox and a Sent folder, and its fake SMTP server.
async fn account_with_servers(
    name: &str,
    account: &str,
) -> (web::Data<DashboardState>, SharedSmtp) {
    setup_test_env();
    let state = create_test_dashboard_state(name).await;
    let (imap_port, mailbox) = spawn_fake_imap(vec![]).await;
    {
        let mut mb = mailbox.lock().unwrap();
        mb.folders.insert("Outbox".to_string(), Vec::new());
        mb.folders.insert("Sent".to_string(), Vec::new());
    }
    let (smtp_port, smtp) = spawn_fake_smtp(false).await;
    register_imap_and_smtp_account(&state, account, imap_port, smtp_port).await;
    (state, smtp)
}

fn worker_for(state: &DashboardState) -> OutboxWorker {
    OutboxWorker::new(
        state.outbox_queue_service.clone(),
        state.smtp_service.clone(),
        state.imap_session_factory.clone(),
        state.account_service.clone(),
        state.cache_service.clone(),
    )
}

async fn item(state: &DashboardState, account: &str, id: i64) -> OutboxQueueItem {
    let items = state
        .outbox_queue_service
        .get_by_account(account)
        .await
        .unwrap();
    items
        .into_iter()
        .find(|i| i.id == Some(id))
        .expect("queued item")
}

#[tokio::test]
#[serial]
async fn after_a_restart_an_email_that_may_have_gone_out_is_not_sent_again() {
    let name = "outbox_requeue";
    let account = "outbox-requeue@example.test";
    let (state, smtp) = account_with_servers(name, account).await;
    let queue = &state.outbox_queue_service;

    // The previous run was sending this when it stopped; whether the mail
    // server took it is unknown.
    let unknown = queue
        .enqueue(make_queue_item(account, "Unknown", 3))
        .await
        .unwrap();
    queue.mark_sending(unknown).await.unwrap();
    // This one the server had taken; only filing it in Sent was left.
    let delivered = queue
        .enqueue(make_queue_item(account, "Delivered", 3))
        .await
        .unwrap();
    queue.mark_sending(delivered).await.unwrap();
    queue.mark_smtp_sent(delivered).await.unwrap();

    std::env::set_var("OUTBOX_WORKER_INTERVAL_SECONDS", "1");
    let worker = Arc::new(worker_for(&state));
    std::env::remove_var("OUTBOX_WORKER_INTERVAL_SECONDS");
    let running = tokio::spawn(worker.start());

    let deadline = Instant::now() + Duration::from_secs(10);
    while item(&state, account, delivered).await.status != OutboxStatus::Sent {
        assert!(
            Instant::now() < deadline,
            "the delivered email was never finished"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    running.abort();

    let unknown = item(&state, account, unknown).await;
    assert_eq!(
        unknown.status,
        OutboxStatus::Failed,
        "an email that may have gone out stays failed"
    );
    let reason = unknown.last_error.unwrap_or_default();
    assert!(
        reason.contains("not sent again"),
        "the owner is told why: {reason}"
    );
    assert!(
        smtp.lock().unwrap().messages.is_empty(),
        "neither email is sent again after the restart"
    );
    cleanup_test_db(name);
}

#[tokio::test]
#[serial]
async fn a_connection_lost_before_the_server_answers_is_not_retried() {
    let name = "outbox_lost_answer";
    let account = "outbox-lost-answer@example.test";
    let (state, smtp) = account_with_servers(name, account).await;
    smtp.lock().unwrap().drop_after_data = true;
    let id = state
        .outbox_queue_service
        .enqueue(make_queue_item(account, "Lost answer", 3))
        .await
        .unwrap();

    let worker = worker_for(&state);
    worker.process_next().await.unwrap();
    worker.process_next().await.unwrap();

    let sent = item(&state, account, id).await;
    assert_eq!(
        sent.status,
        OutboxStatus::Failed,
        "the email is not put back in the queue"
    );
    let reason = sent.last_error.unwrap_or_default();
    assert!(
        reason.contains("not sent again"),
        "the owner is told why: {reason}"
    );
    assert_eq!(
        smtp.lock().unwrap().messages.len(),
        1,
        "the server received it once"
    );
    cleanup_test_db(name);
}
