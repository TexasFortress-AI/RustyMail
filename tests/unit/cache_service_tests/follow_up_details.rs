// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What the owner types about a task (its description and qualities) from the
//! decision to the card.

use super::mail_search::{mail, OWNER};
use super::process::{cache, CLIENT_FOLDER};
use super::process_decisions::{offline_email_service, request};
use super::*;
use rustymail::dashboard::services::cache::follow_ups::FollowUpSource;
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

#[tokio::test]
#[serial]
async fn a_date_that_is_not_one_is_refused_and_blanks_are_not_kept() {
    let test_name = "follow_up_details_date_and_name";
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
    let handed_on = |person: &str, due_on: &str| DecideRequest {
        follow_up: Some(FollowUpInput {
            title: "Leveler prices from Luis".to_string(),
            person_name: Some(person.to_string()),
            due_on: Some(due_on.to_string()),
            ..Default::default()
        }),
        ..request(Outcome::Delegate, &[7])
    };

    // Todo Tooling refuses a card whose date is not one: it is refused here first.
    let refused = processor
        .decide(&handed_on("Luis Ortega", "next friday"))
        .await;
    assert!(
        matches!(&refused, Err(ProcessError::Invalid(why)) if why == "The due day is not a date."),
        "{refused:?}"
    );
    assert!(service
        .follow_ups(FollowUpKind::Waiting)
        .await
        .unwrap()
        .is_empty());
    assert!(service
        .recent_decisions(OWNER, 10)
        .await
        .unwrap()
        .is_empty());

    // A name and a date are kept without the blanks around them.
    let decided = processor
        .decide(&handed_on("  Luis Ortega ", " 2026-12-16 "))
        .await
        .unwrap();
    let kept = service
        .follow_up(decided.follow_up_id.unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (kept.person_name.as_deref(), kept.due_on.as_deref()),
        (Some("Luis Ortega"), Some("2026-12-16"))
    );

    // Nothing but blanks is nothing: no name and no date, wherever the entry is added.
    let blank = FollowUpInput {
        title: "Leveler prices".to_string(),
        person_name: Some("   ".to_string()),
        due_on: Some(" ".to_string()),
        ..Default::default()
    };
    assert_eq!(blank.clone().tidied().problem(), None);
    let added = service
        .add_follow_up(
            FollowUpKind::Waiting,
            &blank,
            &FollowUpSource {
                account_id: OWNER,
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let kept = service.follow_up(added).await.unwrap().unwrap();
    assert_eq!((kept.person_name, kept.due_on), (None, None));
    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn the_mail_behind_an_entry_is_found_wherever_it_is_filed_now() {
    let test_name = "follow_up_details_mail";
    cleanup_test_db(test_name);
    let service = setup_service_with_account(test_name, OWNER).await;
    let levelers = mail(
        7,
        "Dock levelers",
        "owen@brazos.example",
        "Can you price that?",
        0,
    );
    let message_id = levelers
        .envelope
        .as_ref()
        .unwrap()
        .message_id
        .clone()
        .unwrap();
    let titled = FollowUpInput {
        title: "Price two dock levelers".to_string(),
        ..Default::default()
    };
    let add = |message_id: Option<&'static str>, folder: Option<&'static str>| {
        let (service, titled) = (&service, &titled);
        async move {
            let source = FollowUpSource {
                account_id: OWNER,
                message_id,
                folder,
                ..Default::default()
            };
            let id = service
                .add_follow_up(FollowUpKind::Task, titled, &source)
                .await
                .unwrap();
            service.follow_up(id).await.unwrap().unwrap()
        }
    };
    let message_id: &'static str = Box::leak(message_id.into_boxed_str());
    let filed = add(Some(message_id), Some(CLIENT_FOLDER)).await;

    // Not in the copy yet: the entry stands, with no mail to show.
    assert_eq!(service.mail_of_follow_up(&filed).await.unwrap(), None);

    // Still in the inbox: found there, by its Message-ID.
    cache(&service, "INBOX", &levelers).await;
    let found = service.mail_of_follow_up(&filed).await.unwrap().unwrap();
    assert_eq!((found.folder.as_str(), found.uid), ("INBOX", 7));
    assert_eq!(
        (found.subject.as_deref(), found.from_address.as_deref()),
        (Some("Dock levelers"), Some("owen@brazos.example"))
    );
    assert!(found.date.is_some());

    // In the folder it was filed in as well, under another number: that copy leads.
    let mut moved = levelers.clone();
    moved.uid = 31;
    cache(&service, CLIENT_FOLDER, &moved).await;
    let found = service.mail_of_follow_up(&filed).await.unwrap().unwrap();
    assert_eq!((found.folder.as_str(), found.uid), (CLIENT_FOLDER, 31));

    // An entry that names no mail, or another account's mail, has none.
    assert_eq!(
        service
            .mail_of_follow_up(&add(None, None).await)
            .await
            .unwrap(),
        None
    );
    let mut elsewhere = filed.clone();
    elsewhere.account_id = "bids@crestline.example".to_string();
    assert_eq!(service.mail_of_follow_up(&elsewhere).await.unwrap(), None);
    cleanup_test_db(test_name);
}
