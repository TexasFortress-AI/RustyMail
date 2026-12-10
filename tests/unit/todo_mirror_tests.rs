// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The Todo Tooling mirror's rules, and its client against the stand-in endpoint.

use super::todo_tooling_stand_in::{answered_card, with_stand_in, SESSION, TOKEN};
use rustymail::dashboard::services::process::{CardQualities, FollowUp};
use rustymail::dashboard::services::todo_mirror::board::{capture_arguments, card_from};
use rustymail::dashboard::services::todo_mirror::http_board::{is_safe_address, TodoToolingBoard};
use rustymail::dashboard::services::todo_mirror::reconcile::{merged_done, new_card};
use rustymail::dashboard::services::todo_mirror::{BoardError, NewCard, TaskBoard};
use serde_json::json;

#[test]
fn a_card_is_read_from_what_todo_tooling_answers() {
    let open = card_from(&answered_card("c1", "Price the levelers", false)).unwrap();
    assert_eq!(
        (open.id.as_str(), open.title.as_str(), open.done),
        ("c1", "Price the levelers", false)
    );
    assert_eq!(open.due.as_deref(), Some("2026-12-20"));
    assert!(
        card_from(&answered_card("c1", "Price the levelers", true))
            .unwrap()
            .done
    );
    assert!(
        card_from(&json!({"id": "c2", "status": "completed"}))
            .unwrap()
            .done
    );
    // Dropped is closed without being done; an open or completed card is not dropped.
    let dropped =
        card_from(&json!({"id": "c3", "status": "dropped", "completed_at": null})).unwrap();
    assert_eq!((dropped.done, dropped.dropped), (false, true));
    assert!(!open.dropped);
    assert!(matches!(
        card_from(&json!({"title": "No id"})),
        Err(BoardError::Unreadable(_))
    ));
}

#[test]
fn only_what_a_new_card_has_is_sent() {
    let mut card = NewCard {
        title: "Door reorder date".to_string(),
        notes: "From a mail in Local Mail.".to_string(),
        due: None,
        waiting_on: Some("Luis Ortega".to_string()),
        follow_up: Some("2026-12-16".to_string()),
        ..Default::default()
    };
    assert_eq!(
        capture_arguments(&card),
        json!({"title": "Door reorder date", "notes": "From a mail in Local Mail.",
               "waiting_on": "Luis Ortega", "follow_up": "2026-12-16"})
    );
    card.waiting_on = None;
    card.follow_up = None;
    card.due = Some("2026-12-20".to_string());
    assert_eq!(
        capture_arguments(&card),
        json!({"title": "Door reorder date", "notes": "From a mail in Local Mail.", "due": "2026-12-20"})
    );
}

#[test]
fn the_side_that_changed_since_the_last_comparison_is_followed() {
    // (here, there, last agreed) -> both
    let cases = [
        ((false, false, false), false),
        ((true, false, false), true), // ticked here
        ((false, true, false), true), // completed there
        ((true, true, false), true),  // both
        ((false, true, true), false), // put back here
        ((true, false, true), false), // reopened there
        ((true, true, true), true),
        ((false, false, true), false), // both reopened
    ];
    for ((here, there, agreed), both) in cases {
        assert_eq!(
            merged_done(here, there, agreed),
            both,
            "{here} {there} {agreed}"
        );
    }
}

fn entry(kind: &str, person: Option<&str>, due_on: Option<&str>, folder: Option<&str>) -> FollowUp {
    FollowUp {
        id: 1,
        kind: kind.to_string(),
        title: "Damage photos".to_string(),
        person_name: person.map(str::to_string),
        person_address: None,
        due_on: due_on.map(str::to_string),
        notes: None,
        qualities: CardQualities::default(),
        account_id: "dana@crestline.example".to_string(),
        message_id: None,
        folder: folder.map(str::to_string),
        decision_id: None,
        todo_task_id: None,
        todo_synced_at: None,
        todo_done: None,
        created_at: chrono::Utc::now(),
        done_at: None,
    }
}

#[test]
fn a_waiting_entry_waits_on_its_person_and_a_tasks_date_is_its_deadline() {
    let waiting = new_card(
        &entry(
            "waiting",
            Some("Luis Ortega"),
            Some("2026-12-16"),
            Some("Jobs/Hollis"),
        ),
        None,
    );
    assert_eq!(
        waiting,
        NewCard {
            title: "Damage photos".to_string(),
            notes: "From a mail in Local Mail, filed in Jobs/Hollis.".to_string(),
            due: None,
            waiting_on: Some("Luis Ortega".to_string()),
            follow_up: Some("2026-12-16".to_string()),
            ..Default::default()
        }
    );
    let task = new_card(
        &entry("task", Some("Luis Ortega"), Some("2026-12-16"), None),
        None,
    );
    assert_eq!(
        (
            task.due.as_deref(),
            task.waiting_on,
            task.follow_up,
            task.notes.as_str()
        ),
        (Some("2026-12-16"), None, None, "From a mail in Local Mail.")
    );
    assert!(
        !task.notes.contains("crestline"),
        "the account is not sent along"
    );
}

fn new_task(title: &str) -> NewCard {
    NewCard {
        title: title.to_string(),
        notes: "From a mail in Local Mail.".to_string(),
        due: Some("2026-12-20".to_string()),
        ..Default::default()
    }
}

#[actix_web::test]
async fn the_client_starts_one_session_and_calls_the_three_tools() {
    let (url, seen, handle) = with_stand_in().await;
    let board = TodoToolingBoard::new(&url, TOKEN);

    let made = board.create(&new_task("Price the levelers")).await.unwrap();
    assert_eq!(
        (made.id.as_str(), made.title.as_str(), made.done),
        ("card-1", "Price the levelers", false)
    );
    let read = board.card("card-1").await.unwrap();
    assert_eq!(read.title, "Renamed there");
    assert!(
        board
            .set_done("card-1", true, Some("Undone in Local Mail."))
            .await
            .unwrap()
            .done
    );
    assert!(!board.set_done("card-1", false, None).await.unwrap().done);

    let seen = seen.lock().unwrap();
    let methods: Vec<&str> = seen
        .requests
        .iter()
        .map(|request| request.0.as_str())
        .collect();
    assert_eq!(
        methods,
        vec![
            "initialize",
            "notifications/initialized",
            "tools/call",
            "tools/call",
            "tools/call",
            "tools/call"
        ],
        "one session serves every call"
    );
    assert_eq!(
        seen.requests[0].2, None,
        "the first request has no session yet"
    );
    for request in &seen.requests[1..] {
        assert_eq!(
            (request.2.as_deref(), request.3.as_deref()),
            (Some(SESSION), Some("2025-06-18"))
        );
    }
    assert_eq!(
        seen.requests[2].1,
        json!({"name": "capture", "arguments": {"title": "Price the levelers", "notes": "From a mail in Local Mail.", "due": "2026-12-20"}})
    );
    assert_eq!(
        seen.requests[3].1,
        json!({"name": "get_task", "arguments": {"id": "card-1"}})
    );
    assert_eq!(
        seen.requests[4].1,
        json!({"name": "complete_task", "arguments": {"id": "card-1", "completed": true, "note": "Undone in Local Mail."}})
    );
    assert_eq!(
        seen.requests[5].1,
        json!({"name": "complete_task", "arguments": {"id": "card-1", "completed": false}})
    );
    drop(seen);
    handle.stop(true).await;
}

#[actix_web::test]
async fn what_todo_tooling_refuses_is_said_and_a_dropped_session_is_started_again() {
    let (url, seen, handle) = with_stand_in().await;

    let board = TodoToolingBoard::new(&url, TOKEN);
    let missing = board.card("missing").await;
    assert!(
        matches!(&missing, Err(BoardError::Refused(reason)) if reason == "No such task"),
        "{missing:?}"
    );

    seen.lock().unwrap().drop_session_once = true;
    assert_eq!(board.card("card-1").await.unwrap().id, "card-1");
    let starts = seen
        .lock()
        .unwrap()
        .requests
        .iter()
        .filter(|request| request.0 == "initialize")
        .count();
    assert_eq!(starts, 2, "the session was started again after the 404");

    let wrong_token = TodoToolingBoard::new(&url, "another-token")
        .card("card-1")
        .await;
    assert!(
        matches!(&wrong_token, Err(BoardError::Refused(reason)) if reason == "the token was not accepted"),
        "{wrong_token:?}"
    );
    handle.stop(true).await;

    let nobody_home = board.card("card-1").await;
    assert!(
        matches!(nobody_home, Err(BoardError::Unreachable(_))),
        "{nobody_home:?}"
    );
}

#[test]
fn a_token_is_only_sent_over_https_or_to_this_machine() {
    for safe in [
        "https://mcp.todotooling.com/mcp",
        "http://127.0.0.1:9553/mcp",
        "http://localhost:9553/mcp",
    ] {
        assert!(is_safe_address(safe), "{safe}");
    }
    for unsafe_address in [
        "http://mcp.todotooling.com/mcp",
        "http://localhost.example.com/mcp",
        "ftp://127.0.0.1/mcp",
        "mcp.todotooling.com",
        "",
    ] {
        assert!(!is_safe_address(unsafe_address), "{unsafe_address}");
    }
}

#[actix_web::test]
async fn the_check_reads_the_whole_tool_list_and_names_a_missing_tool() {
    let (url, seen, handle) = with_stand_in().await;
    let board = TodoToolingBoard::new(&url, TOKEN);
    board.check().await.unwrap();
    let asked: Vec<String> = seen
        .lock()
        .unwrap()
        .requests
        .iter()
        .map(|request| request.0.clone())
        .collect();
    assert_eq!(
        asked,
        vec![
            "initialize",
            "notifications/initialized",
            "tools/list",
            "tools/list"
        ],
        "no card is read or made"
    );

    seen.lock().unwrap().without_tool = Some("complete_task");
    let lacking = board.check().await;
    assert!(
        matches!(&lacking, Err(BoardError::Refused(reason)) if reason == "it has no tool named complete_task"),
        "{lacking:?}"
    );
    let wrong_token = TodoToolingBoard::new(&url, "another-token").check().await;
    assert!(
        matches!(wrong_token, Err(BoardError::Refused(_))),
        "{wrong_token:?}"
    );
    handle.stop(true).await;
}

fn qualities() -> CardQualities {
    CardQualities {
        planned_on: Some("2026-12-14".to_string()),
        flagged: true,
        energy: Some("high".to_string()),
        estimate_minutes: Some(45),
        tags: vec!["Phone".to_string(), "Hollis".to_string()],
        gain: Some("The kitchen stays on schedule".to_string()),
    }
}

#[test]
fn a_card_carries_the_description_the_qualities_and_a_link_to_its_entry() {
    let mut described = entry("task", None, Some("2026-12-16"), Some("Jobs/Hollis"));
    described.id = 12;
    described.notes = Some("Ask Luis for photos of both doors.".to_string());
    described.qualities = qualities();

    let card = new_card(&described, Some("localmail://entry/"));
    assert_eq!(
        card.notes,
        "Ask Luis for photos of both doors.\n\nFrom a mail in Local Mail, filed in Jobs/Hollis."
    );
    assert_eq!(card.source_link.as_deref(), Some("localmail://entry/12"));
    assert_eq!(
        capture_arguments(&card),
        json!({
            "title": "Damage photos", "notes": card.notes, "due": "2026-12-16",
            "planned": "2026-12-14", "flagged": true, "energy": "high", "estimate_minutes": 45,
            "tags": ["Phone", "Hollis"], "gain": "The kitchen stays on schedule",
            "source_link": "localmail://entry/12",
        })
    );
    // Without a link setting the card has no link, and nothing unset is sent.
    let plain = new_card(&entry("task", None, None, None), None);
    assert_eq!(
        capture_arguments(&plain),
        json!({"title": "Damage photos", "notes": "From a mail in Local Mail."})
    );
}

#[test]
fn qualities_are_tidied_checked_and_kept_as_json() {
    let typed = CardQualities {
        planned_on: Some(" ".to_string()),
        energy: Some(" low ".to_string()),
        tags: vec![" Phone ".to_string(), "".to_string()],
        gain: Some("  ".to_string()),
        ..Default::default()
    };
    let tidy = typed.tidied();
    assert_eq!(
        tidy,
        CardQualities {
            energy: Some("low".to_string()),
            tags: vec!["Phone".to_string()],
            ..Default::default()
        }
    );
    assert_eq!(
        tidy.stored().as_deref(),
        Some(r#"{"energy":"low","tags":["Phone"]}"#)
    );
    assert_eq!(CardQualities::from_stored(tidy.stored().as_deref()), tidy);
    assert_eq!(
        CardQualities::from_stored(qualities().stored().as_deref()),
        qualities()
    );

    assert!(CardQualities::default().is_empty());
    assert_eq!(CardQualities::default().stored(), None);
    assert_eq!(CardQualities::from_stored(None), CardQualities::default());
    assert_eq!(
        CardQualities::from_stored(Some("not json")),
        CardQualities::default()
    );

    assert_eq!(qualities().problem(), None);
    let wrong = |change: fn(&mut CardQualities)| {
        let mut changed = qualities();
        change(&mut changed);
        changed.problem()
    };
    assert_eq!(
        wrong(|q| q.energy = Some("huge".to_string())).as_deref(),
        Some("Energy is one of low, medium, high.")
    );
    assert_eq!(
        wrong(|q| q.planned_on = Some("next week".to_string())).as_deref(),
        Some("The planned day is not a date.")
    );
    assert_eq!(
        wrong(|q| q.estimate_minutes = Some(0)).as_deref(),
        Some("An estimate is at least a minute.")
    );
}
