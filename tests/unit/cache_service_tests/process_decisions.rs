// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The decision log, the Waiting-for and Tasks lists, and carrying a decision out.

use super::mail_search::{mail, OWNER};
use super::process::{cache, CLIENT_FOLDER, KAREN};
use super::*;
use rustymail::dashboard::services::cache::follow_ups::FollowUpSource;
use rustymail::dashboard::services::cache::mail_decisions::NewDecision;
use rustymail::dashboard::services::email::EmailService;
use rustymail::dashboard::services::process::processor::{
    DecideRequest, MailProcessor, ProcessError,
};
use rustymail::dashboard::services::process::{FollowUpInput, FollowUpKind, Outcome};
use rustymail::imap::error::ImapError;
use rustymail::prelude::CloneableImapSessionFactory;

/// An email service whose mail server cannot be reached: enough for every
/// decision that moves nothing.
pub(super) fn offline_email_service() -> EmailService {
    EmailService::new(CloneableImapSessionFactory::new(Box::new(|| {
        Box::pin(async { Err(ImapError::Connection("no server in this test".into())) })
    })))
}

fn decision<'a>(
    uid: u32,
    to_folder: Option<&'a str>,
    batch_id: Option<&'a str>,
) -> NewDecision<'a> {
    NewDecision {
        account_id: OWNER,
        message_id: Some("<m1@mail.example>"),
        subject: "Tile choice",
        from_address: Some(KAREN),
        from_name: Some("Karen Hollis"),
        outcome: "file",
        from_folder: "INBOX",
        from_uid: uid,
        to_folder,
        batch_id,
    }
}

#[tokio::test]
#[serial]
async fn decisions_are_logged_and_undoing_one_takes_its_follow_up_with_it() {
    let test_name = "process_decisions";
    cleanup_test_db(test_name);
    let service = setup_service_with_account(test_name, OWNER).await;

    let single = service
        .record_decision(&decision(1, Some(CLIENT_FOLDER), None))
        .await
        .unwrap();
    let first = service
        .record_decision(&decision(2, Some("Archive"), Some("batch-1")))
        .await
        .unwrap();
    let second = service
        .record_decision(&decision(3, Some("Archive"), Some("batch-1")))
        .await
        .unwrap();

    let logged = service.decision(single).await.unwrap().unwrap();
    assert_eq!(
        (
            logged.from_folder.as_str(),
            logged.from_uid,
            logged.to_folder.as_deref(),
            logged.outcome.as_str()
        ),
        ("INBOX", 1, Some(CLIENT_FOLDER), "file")
    );
    assert_eq!(logged.message_id.as_deref(), Some("<m1@mail.example>"));
    assert!(logged.undone_at.is_none());
    assert!(service.decision(987_654).await.unwrap().is_none());

    let recent: Vec<i64> = service
        .recent_decisions(OWNER, 2)
        .await
        .unwrap()
        .iter()
        .map(|d| d.id)
        .collect();
    assert_eq!(
        recent,
        vec![second, first],
        "newest first, as many as asked for"
    );

    let source = FollowUpSource {
        account_id: OWNER,
        decision_id: Some(first),
        ..Default::default()
    };
    let input = FollowUpInput {
        title: "Price the change order".to_string(),
        ..Default::default()
    };
    service
        .add_follow_up(FollowUpKind::Task, &input, &source)
        .await
        .unwrap();

    service.mark_decision_undone(first).await.unwrap();
    assert!(service
        .decision(first)
        .await
        .unwrap()
        .unwrap()
        .undone_at
        .is_some());
    assert!(service
        .follow_ups(FollowUpKind::Task)
        .await
        .unwrap()
        .is_empty());
    let left: Vec<i64> = service
        .batch_decisions("batch-1")
        .await
        .unwrap()
        .iter()
        .map(|d| d.id)
        .collect();
    assert_eq!(
        left,
        vec![second],
        "an undone mail is no longer part of its batch"
    );

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn each_list_shows_what_is_open_by_due_date_and_then_what_is_done() {
    let test_name = "process_follow_ups";
    cleanup_test_db(test_name);
    let service = setup_service_with_account(test_name, OWNER).await;
    let source = FollowUpSource {
        account_id: OWNER,
        message_id: Some("<m1@mail.example>"),
        folder: Some(CLIENT_FOLDER),
        decision_id: None,
    };
    let entry = |title: &str, due_on: Option<&str>| FollowUpInput {
        title: format!("  {title} "),
        person_name: Some("Luis Ortega".to_string()),
        person_address: Some("luis@ridgeline.example".to_string()),
        due_on: due_on.map(str::to_string),
        ..Default::default()
    };

    let undated = service
        .add_follow_up(
            FollowUpKind::Waiting,
            &entry("Door reorder date", None),
            &source,
        )
        .await
        .unwrap();
    let later = service
        .add_follow_up(
            FollowUpKind::Waiting,
            &entry("Install crew", Some("2026-12-20")),
            &source,
        )
        .await
        .unwrap();
    let sooner = service
        .add_follow_up(
            FollowUpKind::Waiting,
            &entry("Damage photos", Some("2026-12-11")),
            &source,
        )
        .await
        .unwrap();
    service
        .add_follow_up(
            FollowUpKind::Task,
            &entry("Approve timesheets", None),
            &source,
        )
        .await
        .unwrap();

    let ids = |list: Vec<rustymail::dashboard::services::process::FollowUp>| {
        list.iter().map(|f| f.id).collect::<Vec<_>>()
    };
    let waiting = service.follow_ups(FollowUpKind::Waiting).await.unwrap();
    assert_eq!(waiting[0].title, "Damage photos", "titles are trimmed");
    assert_eq!(waiting[0].person_name.as_deref(), Some("Luis Ortega"));
    assert_eq!(waiting[0].folder.as_deref(), Some(CLIENT_FOLDER));
    assert_eq!(ids(waiting), vec![sooner, later, undated]);
    assert_eq!(
        service.follow_ups(FollowUpKind::Task).await.unwrap().len(),
        1
    );

    assert!(service.set_follow_up_done(sooner, true).await.unwrap());
    assert_eq!(
        ids(service.follow_ups(FollowUpKind::Waiting).await.unwrap()),
        vec![later, undated, sooner]
    );
    assert!(service
        .follow_up(sooner)
        .await
        .unwrap()
        .unwrap()
        .done_at
        .is_some());
    assert!(service.set_follow_up_done(sooner, false).await.unwrap());
    assert_eq!(
        ids(service.follow_ups(FollowUpKind::Waiting).await.unwrap()),
        vec![sooner, later, undated]
    );
    assert!(!service.set_follow_up_done(987_654, true).await.unwrap());

    service.note_mirrored(later, "todo-42").await.unwrap();
    let mirrored = service.follow_up(later).await.unwrap().unwrap();
    assert_eq!(mirrored.todo_task_id.as_deref(), Some("todo-42"));
    assert!(mirrored.todo_synced_at.is_some());
    assert_eq!(mirrored.todo_done, Some(false));

    cleanup_test_db(test_name);
}

pub(super) fn request(outcome: Outcome, uids: &[u32]) -> DecideRequest {
    DecideRequest {
        account_id: OWNER.to_string(),
        folder: "INBOX".to_string(),
        uids: uids.to_vec(),
        outcome,
        to_folder: None,
        create_folder: false,
        remember: false,
        follow_up: None,
    }
}

#[tokio::test]
#[serial]
async fn a_mail_kept_in_place_is_logged_with_its_follow_up_and_nothing_is_moved() {
    let test_name = "process_decide_in_place";
    cleanup_test_db(test_name);
    let service = setup_service_with_account(test_name, OWNER).await;
    let email = offline_email_service();
    let processor = MailProcessor::new(&service, &email);
    cache(
        &service,
        "INBOX",
        &mail(
            7,
            "Dock levelers",
            "owen@brazos.example",
            "Can you price that?",
            0,
        ),
    )
    .await;

    let deferred = DecideRequest {
        follow_up: Some(FollowUpInput {
            title: "Price two dock levelers".to_string(),
            due_on: Some("2026-12-16".to_string()),
            ..Default::default()
        }),
        ..request(Outcome::Defer, &[7])
    };
    let decided = processor.decide(&deferred).await.unwrap();

    assert_eq!(
        (
            decided.decision_ids.len(),
            &decided.batch_id,
            &decided.to_folder
        ),
        (1, &None, &None)
    );
    let logged = service
        .decision(decided.decision_ids[0])
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (
            logged.outcome.as_str(),
            logged.subject.as_str(),
            logged.from_uid
        ),
        ("defer", "Dock levelers", 7)
    );
    assert_eq!(logged.from_address.as_deref(), Some("owen@brazos.example"));
    let tasks = service.follow_ups(FollowUpKind::Task).await.unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(Some(tasks[0].id), decided.follow_up_id);
    assert_eq!(
        (
            tasks[0].title.as_str(),
            tasks[0].due_on.as_deref(),
            tasks[0].folder.as_deref(),
            tasks[0].decision_id
        ),
        (
            "Price two dock levelers",
            Some("2026-12-16"),
            Some("INBOX"),
            Some(logged.id)
        )
    );
    assert!(service
        .get_email_by_uid_for_account("INBOX", 7, OWNER)
        .await
        .unwrap()
        .is_some());

    let waiting =
        |queue: rustymail::dashboard::services::process::ProcessQueue| queue.one_at_a_time.len();
    let queue =
        rustymail::dashboard::services::process::queue::build_queue(&service, OWNER, "INBOX")
            .await
            .unwrap();
    assert_eq!(
        waiting(queue),
        0,
        "a mail decided and left in place is not asked about again"
    );

    processor.undo(&logged).await.unwrap();
    let queue =
        rustymail::dashboard::services::process::queue::build_queue(&service, OWNER, "INBOX")
            .await
            .unwrap();
    assert_eq!(waiting(queue), 1, "undone, it is back in the queue");
    assert!(service
        .follow_ups(FollowUpKind::Task)
        .await
        .unwrap()
        .is_empty());
    let undone = service.decision(logged.id).await.unwrap().unwrap();
    assert!(
        matches!(processor.undo(&undone).await, Err(ProcessError::Invalid(_))),
        "not undone twice"
    );

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn a_decision_that_cannot_be_carried_out_is_refused_before_anything_changes() {
    let test_name = "process_decide_refused";
    cleanup_test_db(test_name);
    let service = setup_service_with_account(test_name, OWNER).await;
    let email = offline_email_service();
    let processor = MailProcessor::new(&service, &email);
    cache(&service, "INBOX", &mail(7, "Tile", KAREN, "Which tile?", 0)).await;
    cache(
        &service,
        CLIENT_FOLDER,
        &mail(1, "Contract", KAREN, "Signed.", 80),
    )
    .await;
    let to = |folder: &str, outcome| DecideRequest {
        to_folder: Some(folder.to_string()),
        ..request(outcome, &[7])
    };

    let refused = [
        ("no mail named", request(Outcome::File, &[])),
        ("mail not in the folder", request(Outcome::Defer, &[99])),
        ("filing without a folder", request(Outcome::File, &[7])),
        ("filing where it already is", to("INBOX", Outcome::File)),
        (
            "a folder that does not exist",
            to("Jobs/Nowhere", Outcome::File),
        ),
        (
            "a follow-up without a title",
            DecideRequest {
                follow_up: Some(FollowUpInput {
                    title: "  ".to_string(),
                    ..Default::default()
                }),
                ..request(Outcome::Defer, &[7])
            },
        ),
    ];
    for (case, request) in refused {
        let result = processor.decide(&request).await;
        assert!(
            matches!(
                result,
                Err(ProcessError::Invalid(_)) | Err(ProcessError::NotFound(_))
            ),
            "{case}: {result:?}"
        );
    }
    // Trash requires the server's LIST, so an offline account cannot resolve it.
    assert!(matches!(
        processor.decide(&request(Outcome::Trash, &[7])).await,
        Err(ProcessError::Mail(_))
    ));
    let unreachable = processor.decide(&to(CLIENT_FOLDER, Outcome::File)).await;
    assert!(
        matches!(unreachable, Err(ProcessError::Mail(_))),
        "a failed move is an error: {unreachable:?}"
    );
    assert!(
        service
            .recent_decisions(OWNER, 10)
            .await
            .unwrap()
            .is_empty(),
        "nothing was logged"
    );
    assert!(service
        .follow_ups(FollowUpKind::Task)
        .await
        .unwrap()
        .is_empty());

    cleanup_test_db(test_name);
}
