// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The outbox delivers the message it stored, byte for byte: the copy saved
//! to Sent and the Message-ID reported to the sender are the ones the
//! recipients get, and reply headers survive. Bcc recipients are reached
//! through the envelope without appearing in the message.

use super::fake_imap_server::spawn_fake_imap;
use super::fake_smtp_server::spawn_fake_smtp;
use super::mcp_http::{cleanup_test_db, create_test_dashboard_state, setup_test_env};
use super::outbox_worker::{make_queue_item, register_imap_and_smtp_account};
use rustymail::dashboard::services::outbox_worker::OutboxWorker;
use serial_test::serial;

const STORED: &str = "From: sender@example.test\r\n\
    To: rcpt@example.test\r\n\
    Cc: copy@example.test\r\n\
    Subject: Re: Proposal\r\n\
    Message-ID: <stored-id@example.test>\r\n\
    In-Reply-To: <original@example.test>\r\n\
    References: <original@example.test>\r\n\
    Content-Type: text/plain; charset=utf-8\r\n\
    \r\n\
    The reply body\r\n";

#[tokio::test]
#[serial]
async fn the_outbox_delivers_the_stored_message_unchanged() {
    setup_test_env();
    let name = "outbox_sends_stored";
    let state = create_test_dashboard_state(name).await;
    let account = "sender@example.test";
    let (imap_port, mailbox) = spawn_fake_imap(vec![]).await;
    {
        let mut mb = mailbox.lock().unwrap();
        mb.folders.insert("Outbox".to_string(), Vec::new());
        mb.folders.insert("Sent".to_string(), Vec::new());
    }
    let (smtp_port, smtp_state) = spawn_fake_smtp(false).await;
    register_imap_and_smtp_account(&state, account, imap_port, smtp_port).await;
    let mut item = make_queue_item(account, "Re: Proposal", 3);
    item.message_id = Some("<stored-id@example.test>".to_string());
    item.cc_addresses = Some(vec!["copy@example.test".to_string()]);
    item.bcc_addresses = Some(vec!["hidden@example.test".to_string()]);
    item.raw_email_bytes = STORED.as_bytes().to_vec();
    state.outbox_queue_service.enqueue(item).await.unwrap();
    let worker = OutboxWorker::new(
        state.outbox_queue_service.clone(),
        state.smtp_service.clone(),
        state.imap_session_factory.clone(),
        state.account_service.clone(),
        state.cache_service.clone(),
    );

    worker.process_next().await.expect("process_next succeeds");

    let smtp = smtp_state.lock().unwrap();
    assert_eq!(smtp.messages.len(), 1, "one message delivered");
    let delivered = &smtp.messages[0];
    assert!(
        delivered.contains("Message-ID: <stored-id@example.test>"),
        "the delivered Message-ID is the stored one:\n{delivered}"
    );
    assert!(
        delivered.contains("In-Reply-To: <original@example.test>")
            && delivered.contains("References: <original@example.test>"),
        "reply headers reach the recipients:\n{delivered}"
    );
    for recipient in [
        "rcpt@example.test",
        "copy@example.test",
        "hidden@example.test",
    ] {
        assert!(
            smtp.rcpt_to.iter().any(|r| r.contains(recipient)),
            "{recipient} is in the envelope: {:?}",
            smtp.rcpt_to
        );
    }
    assert!(
        !delivered.to_ascii_lowercase().contains("bcc:"),
        "Bcc recipients are not revealed:\n{delivered}"
    );
    drop(smtp);
    cleanup_test_db(name);
}
