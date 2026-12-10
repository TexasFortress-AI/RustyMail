// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The mirror's pass when a card was dropped in Todo Tooling: closed there
//! without being done.

use super::mail_search::OWNER;
use super::todo_mirror::{input, report, BoardInMemory};
use super::*;
use rustymail::dashboard::services::cache::follow_ups::FollowUpSource;
use rustymail::dashboard::services::process::FollowUpKind;
use rustymail::dashboard::services::todo_mirror::TodoMirror;
use std::sync::atomic::Ordering;
use std::sync::Arc;

#[tokio::test]
#[serial]
async fn a_card_dropped_there_closes_its_entry_and_is_never_completed() {
    let test_name = "todo_mirror_dropped";
    cleanup_test_db(test_name);
    let service = Arc::new(setup_service_with_account(test_name, OWNER).await);
    let board = Arc::new(BoardInMemory::default());
    let mirror = TodoMirror::new(service.clone(), board.clone());
    let source = FollowUpSource {
        account_id: OWNER,
        ..Default::default()
    };
    let left_open = service
        .add_follow_up(
            FollowUpKind::Task,
            &input("Price the levelers", None, None),
            &source,
        )
        .await
        .unwrap();
    let ticked_here = service
        .add_follow_up(
            FollowUpKind::Task,
            &input("Approve timesheets", None, None),
            &source,
        )
        .await
        .unwrap();
    assert_eq!(mirror.sync().await.unwrap(), report(2, 0));

    // Both cards are dropped there; one entry is also ticked off here before the pass.
    for card in board.cards.lock().unwrap().iter_mut() {
        card.dropped = true;
    }
    service.set_follow_up_done(ticked_here, true).await.unwrap();

    // The open entry closes with its card. Neither card is completed.
    assert_eq!(mirror.sync().await.unwrap(), report(0, 1));
    for id in [left_open, ticked_here] {
        let entry = service.follow_up(id).await.unwrap().unwrap();
        assert!(entry.done_at.is_some(), "{} is closed", entry.title);
        assert_eq!(entry.todo_done, Some(true));
    }
    assert_eq!(board.completions.load(Ordering::SeqCst), 0);
    assert!(board.cards.lock().unwrap().iter().all(|card| !card.done));

    // Closed on both sides, the entries are not asked about again.
    let reads = board.reads.load(Ordering::SeqCst);
    assert_eq!(mirror.sync().await.unwrap(), report(0, 0));
    assert_eq!(board.reads.load(Ordering::SeqCst), reads);

    // Put back here while its card is still dropped there: it closes again, and
    // the card is not reopened.
    service.set_follow_up_done(left_open, false).await.unwrap();
    assert_eq!(mirror.sync().await.unwrap(), report(0, 1));
    let entry = service.follow_up(left_open).await.unwrap().unwrap();
    assert!(entry.done_at.is_some());
    assert_eq!(board.completions.load(Ordering::SeqCst), 0);

    cleanup_test_db(test_name);
}
