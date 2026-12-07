// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Integration tests for `TriageRunner::run_account`, `review_junk`,
//! `dry_run`, and `since_days` watermark preservation against fake IMAP.

use super::fake_imap_server::{spawn_fake_imap, FakeMessage};
use super::triage::{raw, record_correspondent, runner, store, ACCOUNT};
use rustymail::imap::account_connect::ImapAccount;
use rustymail::triage::folders::FolderMap;
use rustymail::triage::runner::RunOptions;
use serial_test::serial;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

fn fake_account(port: u16) -> ImapAccount {
    std::env::set_var("RUSTYMAIL_ALLOW_INVALID_MAIL_CERTS", "true");
    ImapAccount {
        email_address: ACCOUNT.to_string(),
        imap_host: "127.0.0.1".to_string(),
        imap_port: port as i64,
        imap_user: ACCOUNT.to_string(),
        imap_pass: "pw".to_string(),
        imap_use_tls: true,
        imap_use_starttls: false,
        oauth_provider: None,
        oauth_access_token: None,
    }
}

#[tokio::test]
#[serial]
async fn run_account_dry_run_classifies_without_saving_proposals_or_watermark() {
    let (port, mailbox) =
        spawn_fake_imap(vec![(10, "<news@r.test>"), (11, "<friend@r.test>")]).await;
    {
        let mut mb = mailbox.lock().unwrap();
        mb.raw_bodies.insert(
            "<news@r.test>".to_string(),
            raw(
                "news@shop.test",
                "Weekly Deals",
                "List-Unsubscribe: <mailto:u@shop.test>\r\n",
                "<news@r.test>",
                "Sale",
            ),
        );
        mb.raw_bodies.insert(
            "<friend@r.test>".to_string(),
            raw("friend@example.test", "Lunch?", "", "<friend@r.test>", "Hi"),
        );
    }

    let store = store().await;
    record_correspondent(&store, "friend@example.test").await;
    let triage = runner(store, Arc::new(AtomicBool::new(false)));
    let account = fake_account(port);

    // Dry-run classifies both messages and logs out, but persists nothing
    let dry = triage
        .run_account(
            &account,
            RunOptions {
                dry_run: true,
                ..Default::default()
            },
        )
        .await
        .expect("dry-run run_account");
    assert_eq!(dry.examined, 2);
    assert_eq!((dry.by_rule, dry.by_model), (1, 1));
    assert_eq!(dry.watermark, None, "dry_run must not advance watermark");
    assert!(
        triage
            .store
            .proposals_to_apply(ACCOUNT, "INBOX")
            .await
            .unwrap()
            .is_empty(),
        "dry_run must not write proposals"
    );
    assert!(
        mailbox
            .lock()
            .unwrap()
            .commands
            .iter()
            .any(|c| c.eq_ignore_ascii_case("LOGOUT")),
        "run_account must log out cleanly"
    );

    // Real run now records both proposals and advances watermark to 11
    let real = triage
        .run_account(&account, RunOptions::default())
        .await
        .expect("real run_account");
    assert_eq!(real.examined, 2);
    assert_eq!(real.watermark, Some(11));
    let saved = triage
        .store
        .proposals_to_apply(ACCOUNT, "INBOX")
        .await
        .unwrap();
    assert_eq!(saved.len(), 2);

    // since_days backfill never moves the stored watermark backwards
    let backfill = triage
        .run_account(
            &account,
            RunOptions {
                since_days: Some(30),
                ..Default::default()
            },
        )
        .await
        .expect("since_days run_account");
    assert_eq!(backfill.watermark, Some(11));
}

#[tokio::test]
#[serial]
async fn review_junk_handles_disabled_missing_folder_and_existing_spam_folder() {
    let (port, mailbox) = spawn_fake_imap(vec![]).await;
    let account = fake_account(port);

    // 1. junk_review == None returns Ok(None) without connecting
    let mut triage = runner(store().await, Arc::new(AtomicBool::new(false)));
    let disabled = triage
        .review_junk(&account, RunOptions::default())
        .await
        .expect("disabled review_junk");
    assert!(disabled.is_none());
    assert_eq!(mailbox.lock().unwrap().connections, 0);

    // 2. Enabled, but server has no Spam/Junk folder -> Ok(None)
    triage.junk_review = Some(FolderMap::default());
    let missing = triage
        .review_junk(&account, RunOptions::default())
        .await
        .expect("missing spam folder review_junk");
    assert!(missing.is_none());
    assert_eq!(mailbox.lock().unwrap().connections, 1);

    // 3. Server has Spam folder with a legitimate friend email -> Ok(Some(summary)) + rescue proposal
    record_correspondent(&triage.store, "friend@example.test").await;
    {
        let mut mb = mailbox.lock().unwrap();
        mb.folders.insert(
            "Spam".to_string(),
            vec![FakeMessage {
                uid: 42,
                message_id: "<rescued@r.test>".to_string(),
            }],
        );
        mb.raw_bodies.insert(
            "<rescued@r.test>".to_string(),
            raw(
                "friend@example.test",
                "Are we still on?",
                "",
                "<rescued@r.test>",
                "Checking in",
            ),
        );
    }

    let summary = triage
        .review_junk(&account, RunOptions::default())
        .await
        .expect("active spam folder review_junk")
        .expect("should return summary when Spam folder exists");
    assert_eq!(summary.examined, 1);
    assert_eq!(summary.watermark, Some(42));
    let proposals = triage
        .store
        .proposals_to_apply(ACCOUNT, "Spam")
        .await
        .unwrap();
    assert_eq!(proposals.len(), 1);
    assert_eq!(proposals[0].uid, 42);
    assert_eq!(proposals[0].bucket.as_str(), "Needs Reply");
}
