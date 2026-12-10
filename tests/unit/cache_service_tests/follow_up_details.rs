// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What the owner types about a task (its description and qualities) from the
//! decision to the card.

use super::mail_search::{mail, OWNER};
use super::process::cache;
use super::process_decisions::{offline_email_service, request};
use super::*;
use rustymail::dashboard::services::process::processor::{
    DecideRequest, MailProcessor, ProcessError,
};
use rustymail::dashboard::services::process::{
    CardQualities, FollowUpInput, FollowUpKind, Outcome,
};

fn described(qualities: CardQualities) -> FollowUpInput {
    FollowUpInput {
        title: "Price two dock levelers".to_string(),
        due_on: Some("2026-12-16".to_string()),
        notes: Some("  Owen wants the 6 ft and the 8 ft priced apart.  ".to_string()),
        qualities,
        ..Default::default()
    }
}

#[tokio::test]
#[serial]
async fn a_tasks_description_and_qualities_are_kept_with_its_entry() {
    let test_name = "follow_up_details_kept";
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
    cache(
        &service,
        "INBOX",
        &mail(
            8,
            "Timesheets",
            "tess@crestline.example",
            "Six are waiting.",
            0,
        ),
    )
    .await;

    let typed = CardQualities {
        planned_on: Some("2026-12-14".to_string()),
        flagged: true,
        energy: Some("medium".to_string()),
        estimate_minutes: Some(30),
        tags: vec![" Estimating ".to_string(), " ".to_string()],
        gain: Some("Brazos orders this month".to_string()),
    };
    let decided = processor
        .decide(&DecideRequest {
            follow_up: Some(described(typed.clone())),
            ..request(Outcome::Defer, &[7])
        })
        .await
        .unwrap();
    let kept = service
        .follow_up(decided.follow_up_id.unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        kept.notes.as_deref(),
        Some("Owen wants the 6 ft and the 8 ft priced apart.")
    );
    assert_eq!(
        kept.qualities,
        CardQualities {
            tags: vec!["Estimating".to_string()],
            ..typed
        }
    );
    assert_eq!(
        service.follow_ups(FollowUpKind::Task).await.unwrap()[0],
        kept,
        "the list reads the same"
    );

    // An entry with only a title has no description and no qualities.
    let bare = FollowUpInput {
        title: "Approve timesheets".to_string(),
        notes: Some(" ".to_string()),
        ..Default::default()
    };
    let decided = processor
        .decide(&DecideRequest {
            follow_up: Some(bare),
            ..request(Outcome::Defer, &[8])
        })
        .await
        .unwrap();
    let kept = service
        .follow_up(decided.follow_up_id.unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!((kept.notes, kept.qualities.is_empty()), (None, true));
    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn qualities_that_cannot_be_kept_are_refused_before_anything_changes() {
    let test_name = "follow_up_details_refused";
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

    let wrong = CardQualities {
        energy: Some("huge".to_string()),
        ..Default::default()
    };
    let refused = processor
        .decide(&DecideRequest {
            follow_up: Some(described(wrong)),
            ..request(Outcome::Defer, &[7])
        })
        .await;
    assert!(
        matches!(&refused, Err(ProcessError::Invalid(why)) if why == "Energy is one of low, medium, high."),
        "{refused:?}"
    );
    assert!(service
        .follow_ups(FollowUpKind::Task)
        .await
        .unwrap()
        .is_empty());
    assert!(service
        .recent_decisions(OWNER, 10)
        .await
        .unwrap()
        .is_empty());
    cleanup_test_db(test_name);
}
