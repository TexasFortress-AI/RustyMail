// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The mirror's pass over the two lists, against a board kept in memory.

use super::mail_search::OWNER;
use super::*;
use async_trait::async_trait;
use rustymail::dashboard::services::cache::follow_ups::FollowUpSource;
use rustymail::dashboard::services::process::{FollowUpInput, FollowUpKind};
use rustymail::dashboard::services::todo_mirror::{
    BoardError, Card, MirrorReport, NewCard, TaskBoard, TodoMirror,
};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub(super) struct BoardInMemory {
    pub(super) cards: Mutex<Vec<Card>>,
    made: Mutex<Vec<NewCard>>,
    notes: Mutex<Vec<String>>,
    pub(super) reads: AtomicUsize,
    /// How often a card was completed or reopened.
    pub(super) completions: AtomicUsize,
    is_down: AtomicBool,
}

impl BoardInMemory {
    fn up(&self) -> Result<(), BoardError> {
        if self.is_down.load(Ordering::SeqCst) {
            return Err(BoardError::Unreachable("no connection".to_string()));
        }
        Ok(())
    }

    fn change(&self, id: &str, change: impl FnOnce(&mut Card)) -> Result<Card, BoardError> {
        let mut cards = self.cards.lock().unwrap();
        let card = cards
            .iter_mut()
            .find(|card| card.id == id)
            .ok_or_else(|| BoardError::Refused("No such task".to_string()))?;
        change(card);
        Ok(card.clone())
    }
}

#[async_trait]
impl TaskBoard for BoardInMemory {
    async fn create(&self, new: &NewCard) -> Result<Card, BoardError> {
        self.up()?;
        let mut cards = self.cards.lock().unwrap();
        let card = Card {
            id: format!("card-{}", cards.len() + 1),
            title: new.title.clone(),
            due: new.due.clone(),
            done: false,
            dropped: false,
        };
        cards.push(card.clone());
        self.made.lock().unwrap().push(new.clone());
        Ok(card)
    }

    async fn card(&self, id: &str) -> Result<Card, BoardError> {
        self.up()?;
        self.reads.fetch_add(1, Ordering::SeqCst);
        self.change(id, |_| {})
    }

    async fn set_done(&self, id: &str, done: bool, note: Option<&str>) -> Result<Card, BoardError> {
        self.up()?;
        self.notes.lock().unwrap().extend(note.map(str::to_string));
        self.completions.fetch_add(1, Ordering::SeqCst);
        self.change(id, |card| card.done = done)
    }
}

pub(super) fn input(title: &str, person: Option<&str>, due_on: Option<&str>) -> FollowUpInput {
    FollowUpInput {
        title: title.to_string(),
        person_name: person.map(str::to_string),
        person_address: None,
        due_on: due_on.map(str::to_string),
        ..Default::default()
    }
}

pub(super) fn report(created: usize, changed: usize) -> MirrorReport {
    MirrorReport {
        created,
        changed,
        failed: Vec::new(),
    }
}

#[tokio::test]
#[serial]
async fn the_lists_and_the_board_are_kept_in_step_both_ways() {
    let test_name = "todo_mirror_in_step";
    cleanup_test_db(test_name);
    let service = Arc::new(setup_service_with_account(test_name, OWNER).await);
    let board = Arc::new(BoardInMemory::default());
    let mirror = TodoMirror::new(service.clone(), board.clone())
        .with_entry_links(Some("localmail://entry/".to_string()));
    let source = FollowUpSource {
        account_id: OWNER,
        folder: Some("Jobs/Hollis"),
        ..Default::default()
    };

    let waiting = service
        .add_follow_up(
            FollowUpKind::Waiting,
            &input("Door reorder date", Some("Luis Ortega"), Some("2026-12-16")),
            &source,
        )
        .await
        .unwrap();
    let task = service
        .add_follow_up(
            FollowUpKind::Task,
            &input("Price the levelers", None, Some("2026-12-20")),
            &source,
        )
        .await
        .unwrap();
    let finished = service
        .add_follow_up(FollowUpKind::Task, &input("Old news", None, None), &source)
        .await
        .unwrap();
    service.set_follow_up_done(finished, true).await.unwrap();

    // Every open entry gets a card; one already done here never had one and gets none.
    assert_eq!(mirror.sync().await.unwrap(), report(2, 0));
    let made = board.made.lock().unwrap().clone();
    assert_eq!(
        (
            made[0].waiting_on.as_deref(),
            made[0].follow_up.as_deref(),
            made[0].due.as_deref()
        ),
        (Some("Luis Ortega"), Some("2026-12-16"), None)
    );
    assert_eq!(
        (made[1].waiting_on.as_deref(), made[1].due.as_deref()),
        (None, Some("2026-12-20"))
    );
    assert_eq!(
        (made[1].notes.as_str(), made[1].source_link.clone()),
        (
            "From a mail in Local Mail, filed in Jobs/Hollis.",
            Some(format!("localmail://entry/{task}"))
        )
    );
    let mirrored = service.follow_up(task).await.unwrap().unwrap();
    assert_eq!(
        (mirrored.todo_task_id.as_deref(), mirrored.todo_done),
        (Some("card-2"), Some(false))
    );
    assert!(mirrored.todo_synced_at.is_some());
    assert!(service
        .follow_up(finished)
        .await
        .unwrap()
        .unwrap()
        .todo_task_id
        .is_none());

    // Nothing changed on either side: nothing is made or changed.
    assert_eq!(mirror.sync().await.unwrap(), report(0, 0));
    assert_eq!(board.cards.lock().unwrap().len(), 2);

    // Ticked here: the card is completed there, and is not asked about again.
    service.set_follow_up_done(task, true).await.unwrap();
    assert_eq!(mirror.sync().await.unwrap(), report(0, 1));
    assert!(board.cards.lock().unwrap()[1].done);
    let reads = board.reads.load(Ordering::SeqCst);
    mirror.sync().await.unwrap();
    assert_eq!(
        board.reads.load(Ordering::SeqCst),
        reads + 1,
        "only the open entry is read again"
    );

    // Put back here: the card is reopened there.
    service.set_follow_up_done(task, false).await.unwrap();
    assert_eq!(mirror.sync().await.unwrap(), report(0, 1));
    assert!(!board.cards.lock().unwrap()[1].done);

    // Completed, renamed and re-dated there: the entries here follow. A waiting
    // entry keeps its own date, which is its follow-up day.
    {
        let mut cards = board.cards.lock().unwrap();
        cards[0].done = true;
        cards[0].title = "Door reorder date (Ridgeline)".to_string();
        cards[1].title = "Price two dock levelers".to_string();
        cards[1].due = None;
    }
    assert_eq!(mirror.sync().await.unwrap(), report(0, 2));
    let waiting_now = service.follow_up(waiting).await.unwrap().unwrap();
    assert!(waiting_now.done_at.is_some());
    assert_eq!(
        (
            waiting_now.title.as_str(),
            waiting_now.due_on.as_deref(),
            waiting_now.todo_done
        ),
        (
            "Door reorder date (Ridgeline)",
            Some("2026-12-16"),
            Some(true)
        )
    );
    let task_now = service.follow_up(task).await.unwrap().unwrap();
    assert_eq!(
        (task_now.title.as_str(), task_now.due_on.as_deref()),
        ("Price two dock levelers", None)
    );
    assert!(task_now.done_at.is_none());

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn what_fails_is_reported_and_tried_again_and_an_undone_entrys_card_is_completed() {
    let test_name = "todo_mirror_failures";
    cleanup_test_db(test_name);
    let service = Arc::new(setup_service_with_account(test_name, OWNER).await);
    let board = Arc::new(BoardInMemory::default());
    let mirror = TodoMirror::new(service.clone(), board.clone());
    let decision = service
        .record_decision(
            &rustymail::dashboard::services::cache::mail_decisions::NewDecision {
                account_id: OWNER,
                message_id: None,
                subject: "Dock levelers",
                from_address: None,
                from_name: None,
                outcome: "defer",
                from_folder: "INBOX",
                from_uid: 7,
                to_folder: None,
                batch_id: None,
            },
        )
        .await
        .unwrap();
    let source = FollowUpSource {
        account_id: OWNER,
        decision_id: Some(decision),
        ..Default::default()
    };
    let first = service
        .add_follow_up(
            FollowUpKind::Task,
            &input("Price the levelers", None, None),
            &source,
        )
        .await
        .unwrap();
    service
        .add_follow_up(
            FollowUpKind::Task,
            &input("Approve timesheets", None, None),
            &source,
        )
        .await
        .unwrap();

    // Out of reach: the pass stops at the first entry and nothing is marked mirrored.
    board.is_down.store(true, Ordering::SeqCst);
    let failed = mirror.sync().await.unwrap();
    assert_eq!((failed.created, failed.failed.len()), (0, 1));
    assert_eq!(
        failed.failed[0],
        "Price the levelers: Todo Tooling could not be reached: no connection"
    );
    assert!(service
        .follow_up(first)
        .await
        .unwrap()
        .unwrap()
        .todo_task_id
        .is_none());

    // Back in reach: the same entries get their cards, once.
    board.is_down.store(false, Ordering::SeqCst);
    assert_eq!(mirror.sync().await.unwrap(), report(2, 0));
    assert_eq!(mirror.sync().await.unwrap(), report(0, 0));
    assert_eq!(board.cards.lock().unwrap().len(), 2);

    // A card deleted there is reported, and the other entry is still looked at.
    board.cards.lock().unwrap().remove(0);
    let gone = mirror.sync().await.unwrap();
    assert_eq!(
        gone.failed,
        vec!["Price the levelers: Todo Tooling refused: No such task".to_string()]
    );

    // An undo takes the entries off the lists; their cards are completed with a note.
    let cards = service.cards_of_decision(decision).await.unwrap();
    assert_eq!(cards, vec!["card-1".to_string(), "card-2".to_string()]);
    service.mark_decision_undone(decision).await.unwrap();
    mirror.retire("card-2").await.unwrap();
    assert!(board.cards.lock().unwrap()[0].done);
    assert_eq!(
        *board.notes.lock().unwrap(),
        vec!["Undone in Local Mail.".to_string()]
    );
    assert_eq!(
        mirror.sync().await.unwrap(),
        report(0, 0),
        "nothing is left to mirror"
    );

    cleanup_test_db(test_name);
}
