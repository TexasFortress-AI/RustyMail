// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Real integration tests for `AtomicImapOperations` against the in-process TLS fake IMAP server.

use super::fake_imap_server::{spawn_fake_imap, MoveBehavior, SharedMailbox};
use rustymail::imap::atomic::AtomicImapOperations;
use rustymail::imap::client::ImapClient;
use rustymail::imap::error::ImapError;
use rustymail::imap::session::AsyncImapSessionWrapper;
use serial_test::serial;

async fn connect_atomic(
    messages: Vec<(u32, &str)>,
    move_behavior: MoveBehavior,
    fail_expunge: bool,
) -> (AtomicImapOperations, SharedMailbox) {
    std::env::set_var("RUSTYMAIL_ALLOW_INVALID_MAIL_CERTS", "true");
    let (port, mailbox) = spawn_fake_imap(messages).await;
    {
        let mut state = mailbox.lock().unwrap();
        state.move_behavior = move_behavior;
        state.fail_expunge = fail_expunge;
    }
    let client =
        ImapClient::<AsyncImapSessionWrapper>::connect("127.0.0.1", port, "user", "password")
            .await
            .expect("connect to fake IMAP");
    let session = client.session_arc();
    (AtomicImapOperations::new((*session).clone()), mailbox)
}

#[tokio::test]
#[serial]
async fn atomic_move_transfers_message_from_source_to_destination() {
    let (ops, mailbox) = connect_atomic(
        vec![(10, "<move-me@example.test>"), (11, "<stay@example.test>")],
        MoveBehavior::Normal,
        false,
    )
    .await;

    ops.atomic_move(10, "INBOX", "Archive")
        .await
        .expect("atomic_move should succeed");

    let state = mailbox.lock().unwrap();
    let inbox_ids: Vec<&str> = state.folders["INBOX"]
        .iter()
        .map(|m| m.message_id.as_str())
        .collect();
    let archive_ids: Vec<&str> = state.folders["Archive"]
        .iter()
        .map(|m| m.message_id.as_str())
        .collect();
    assert_eq!(inbox_ids, vec!["<stay@example.test>"]);
    assert_eq!(archive_ids, vec!["<move-me@example.test>"]);
}

#[tokio::test]
#[serial]
async fn atomic_move_missing_uid_returns_missing_data_error() {
    let (ops, mailbox) = connect_atomic(
        vec![(10, "<present@example.test>")],
        MoveBehavior::RefuseCopyAndMove,
        false,
    )
    .await;

    let err = ops
        .atomic_move(999, "INBOX", "Archive")
        .await
        .expect_err("missing UID must fail when fallback checks existence");

    assert!(
        matches!(err, ImapError::MissingData(ref msg) if msg.contains("999")),
        "expected MissingData mentioning UID 999, got {:?}",
        err
    );
    let state = mailbox.lock().unwrap();
    assert_eq!(state.folders["INBOX"].len(), 1);
    assert!(state.folders["Archive"].is_empty());
}

#[tokio::test]
#[serial]
async fn atomic_move_rolls_back_deleted_flag_when_expunge_fails() {
    let (ops, mailbox) = connect_atomic(
        vec![(10, "<rollback-me@example.test>")],
        MoveBehavior::NoMoveCommand,
        true,
    )
    .await;

    let result = ops.atomic_move(10, "INBOX", "Archive").await;
    let commands = mailbox.lock().unwrap().commands.clone();
    assert!(
        result.is_err(),
        "atomic_move must return Err when expunge fails; commands={:?}",
        commands
    );

    let state = mailbox.lock().unwrap();
    assert!(
        !state.deleted.contains(&("INBOX".to_string(), 10)),
        "rollback must remove \\Deleted flag from source UID 10"
    );
    assert!(
        state
            .commands
            .iter()
            .any(|cmd| cmd.to_uppercase().contains("-FLAGS")
                && cmd.to_uppercase().contains("\\DELETED")),
        "rollback must issue UID STORE -FLAGS (\\Deleted); commands={:?}",
        state.commands
    );
}
