// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The Process queue read from the cache, and the folders remembered for senders.

use super::mail_search::{mail, OWNER};
use super::*;
use rustymail::dashboard::services::process::queue::build_queue;
use rustymail::dashboard::services::process::{Lane, Outcome};

pub(super) const KAREN: &str = "karen@hollis.example";
pub(super) const CLIENT_FOLDER: &str = "Jobs/2417 Hollis Kitchen/Client";

pub(super) async fn cache(service: &CacheService, folder: &str, email: &Email) {
    service.cache_email(folder, email, OWNER).await.unwrap();
}

#[tokio::test]
#[serial]
async fn the_queue_sorts_a_folders_mail_into_lanes_and_suggests_folders() {
    let test_name = "process_queue";
    cleanup_test_db(test_name);
    let service = setup_service_with_account(test_name, OWNER).await;

    cache(
        &service,
        CLIENT_FOLDER,
        &mail(1, "Contract", KAREN, "Signed.", 80),
    )
    .await;
    cache(
        &service,
        CLIENT_FOLDER,
        &mail(2, "Schedule", KAREN, "Works for us.", 20),
    )
    .await;
    cache(
        &service,
        "Sent",
        &mail(1, "Re: Schedule", KAREN, "Noted.", 19),
    )
    .await;
    cache(
        &service,
        "Accounting/Receipts",
        &mail(
            1,
            "Your receipt for order 1",
            "receipts@buildmart.example",
            "Total $9",
            30,
        ),
    )
    .await;
    cache(
        &service,
        "Jobs/2422 Brazos Warehouse",
        &mail(1, "Kickoff", "pm@brazos.example", "Notes.", 50),
    )
    .await;

    cache(
        &service,
        "INBOX",
        &mail(
            1,
            "Tile - can we switch?",
            KAREN,
            "What would that do to our price?",
            0,
        ),
    )
    .await;
    cache(
        &service,
        "INBOX",
        &mail(
            2,
            "Brazos warehouse - dock levelers",
            "owen@brazos.example",
            "Can you price that?",
            1,
        ),
    )
    .await;
    cache(
        &service,
        "INBOX",
        &mail(
            3,
            "Your receipt for order 2",
            "receipts@buildmart.example",
            "Total $12",
            2,
        ),
    )
    .await;
    cache(
        &service,
        "INBOX",
        &mail(
            4,
            "Your receipt for order 3",
            "receipts@buildmart.example",
            "Total $15",
            3,
        ),
    )
    .await;
    cache(
        &service,
        "INBOX",
        &mail(
            5,
            "48 hours only",
            "promo@toolbarn.example",
            "Shop the sale.",
            4,
        ),
    )
    .await;

    let queue = build_queue(&service, OWNER, "INBOX").await.unwrap();

    let one: Vec<(u32, Outcome, Vec<&str>)> = queue
        .one_at_a_time
        .iter()
        .map(|item| {
            (
                item.uid,
                item.outcome,
                item.folders.iter().map(|f| f.folder.as_str()).collect(),
            )
        })
        .collect();
    assert_eq!(
        one,
        vec![
            (1, Outcome::Respond, vec![CLIENT_FOLDER]),
            (2, Outcome::Respond, vec!["Jobs/2422 Brazos Warehouse"]),
        ],
        "newest first; Karen's mail goes where her earlier mail is (Sent does not count), \
         and a first-time sender's where the subject points"
    );
    assert_eq!(
        queue.one_at_a_time[0].folders[0].reason,
        "2 earlier mails from Test User are filed here."
    );
    assert_eq!(
        queue.one_at_a_time[0].preview,
        "What would that do to our price?"
    );
    assert!(queue
        .one_at_a_time
        .iter()
        .all(|item| item.lane == Lane::OneAtATime));

    let batches: Vec<(&str, Outcome, usize, Vec<&str>)> = queue
        .batches
        .iter()
        .map(|b| {
            (
                b.key.as_str(),
                b.outcome,
                b.items.len(),
                b.folders.iter().map(|f| f.folder.as_str()).collect(),
            )
        })
        .collect();
    assert_eq!(
        batches,
        vec![
            (
                "receipts@buildmart.example",
                Outcome::File,
                2,
                vec!["Accounting/Receipts"]
            ),
            ("promo@toolbarn.example", Outcome::Trash, 1, vec![]),
        ]
    );

    service
        .remember_folder(OWNER, "Karen@Hollis.example", "Jobs/2417 Hollis Kitchen")
        .await
        .unwrap();
    let queue = build_queue(&service, OWNER, "INBOX").await.unwrap();
    let folders: Vec<&str> = queue.one_at_a_time[0]
        .folders
        .iter()
        .map(|f| f.folder.as_str())
        .collect();
    assert_eq!(
        folders,
        vec!["Jobs/2417 Hollis Kitchen", CLIENT_FOLDER],
        "the remembered folder leads"
    );

    assert!(service.forget_folder(OWNER, KAREN).await.unwrap());
    assert!(!service.forget_folder(OWNER, KAREN).await.unwrap());
    let queue = build_queue(&service, OWNER, "INBOX").await.unwrap();
    assert_eq!(queue.one_at_a_time[0].folders.len(), 1);

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn a_triage_proposal_not_yet_applied_moves_a_mail_between_lanes() {
    let test_name = "process_queue_triage";
    cleanup_test_db(test_name);
    let service = setup_service_with_account(test_name, OWNER).await;
    let pool = service.db_pool.as_ref().unwrap();
    cache(
        &service,
        "INBOX",
        &mail(1, "Statement", "someone@firm.example", "Attached.", 0),
    )
    .await;

    let lane = |queue: rustymail::dashboard::services::process::ProcessQueue| {
        (queue.one_at_a_time.len(), queue.batches.len())
    };
    assert_eq!(
        lane(build_queue(&service, OWNER, "INBOX").await.unwrap()),
        (1, 0)
    );

    sqlx::query(
        "INSERT INTO triage_proposals (account_id, folder, uidvalidity, uid, from_address, subject, bucket, source, reason)
         VALUES (?, 'INBOX', 1, 1, 'someone@firm.example', 'Statement', 'Noise', 'rule', 'bulk sender')",
    )
    .bind(OWNER)
    .execute(pool)
    .await
    .unwrap();
    assert_eq!(
        lane(build_queue(&service, OWNER, "INBOX").await.unwrap()),
        (0, 1)
    );

    sqlx::query("UPDATE triage_proposals SET applied_at = CURRENT_TIMESTAMP")
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(
        lane(build_queue(&service, OWNER, "INBOX").await.unwrap()),
        (1, 0)
    );

    cleanup_test_db(test_name);
}
