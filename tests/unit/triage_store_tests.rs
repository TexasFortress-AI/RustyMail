// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Bucket parsing and TriageStore watermark/proposal persistence.

use rustymail::triage::store::{MessageRef, TriageStore, Watermark};
use rustymail::triage::{Bucket, Proposal, ProposalSource};
use sqlx::sqlite::SqlitePoolOptions;

async fn store() -> TriageStore {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    TriageStore::new(pool)
}

fn message(account_id: &str, uid: u32) -> MessageRef<'_> {
    MessageRef {
        account_id,
        folder: "INBOX",
        uidvalidity: 7,
        uid,
        message_id: Some("<m@example.test>"),
        from_address: "news@example.test",
        subject: "Weekly digest",
        counterparty: None,
    }
}

#[test]
fn bucket_parse_accepts_model_spellings() {
    assert_eq!(Bucket::parse("Needs Reply"), Some(Bucket::NeedsReply));
    assert_eq!(Bucket::parse("needs_reply"), Some(Bucket::NeedsReply));
    assert_eq!(Bucket::parse("NOISE"), Some(Bucket::Noise));
    assert_eq!(Bucket::parse("Newsletter"), None);
    for bucket in Bucket::ALL {
        assert_eq!(Bucket::parse(bucket.as_str()), Some(bucket));
    }
}

#[tokio::test]
async fn watermark_round_trips_and_updates() {
    let store = store().await;
    assert_eq!(
        store.watermark("a@example.test", "INBOX").await.unwrap(),
        None
    );
    let first = Watermark {
        uidvalidity: 7,
        last_uid: 100,
    };
    store
        .set_watermark("a@example.test", "INBOX", first)
        .await
        .unwrap();
    assert_eq!(
        store.watermark("a@example.test", "INBOX").await.unwrap(),
        Some(first)
    );
    let second = Watermark {
        uidvalidity: 8,
        last_uid: 5,
    };
    store
        .set_watermark("a@example.test", "INBOX", second)
        .await
        .unwrap();
    assert_eq!(
        store.watermark("a@example.test", "INBOX").await.unwrap(),
        Some(second)
    );
    assert_eq!(
        store.watermark("b@example.test", "INBOX").await.unwrap(),
        None
    );
}

#[tokio::test]
async fn proposal_is_recorded_once_and_listed_per_account() {
    let store = store().await;
    let rule = Proposal::from_rule(Bucket::Noise, "List-Unsubscribe header");
    assert!(store
        .insert_proposal(&message("a@example.test", 1), &rule)
        .await
        .unwrap());
    assert!(!store
        .insert_proposal(&message("a@example.test", 1), &rule)
        .await
        .unwrap());

    let model = Proposal {
        bucket: Bucket::NeedsReply,
        confidence: Some(0.8),
        source: ProposalSource::Model,
        model_id: Some("local-model".to_string()),
        reason: "direct question".to_string(),
        not_before: None,
        list_name: None,
        document: None,
    };
    assert!(store
        .insert_proposal(&message("b@example.test", 2), &model)
        .await
        .unwrap());

    let all = store.pending_proposals(None, 10).await.unwrap();
    assert_eq!(all.len(), 2);
    let only_b = store
        .pending_proposals(Some("b@example.test"), 10)
        .await
        .unwrap();
    assert_eq!(only_b.len(), 1);
    assert_eq!(only_b[0].bucket, "Needs Reply");
    assert_eq!(only_b[0].confidence, Some(0.8));
    assert_eq!(only_b[0].source, "model");
    assert_eq!(only_b[0].model_id.as_deref(), Some("local-model"));
}

#[tokio::test]
async fn apply_bookkeeping_and_complete_counts() {
    let store = store().await;
    let due = chrono::DateTime::parse_from_rfc3339("2026-11-14T10:00:00Z")
        .unwrap()
        .with_timezone(&chrono::Utc);
    let mut code = Proposal::from_rule(Bucket::Trash, "one-time code");
    code.not_before = Some(due);
    for uid in 1..=3 {
        let p = if uid == 1 {
            code.clone()
        } else {
            Proposal::from_rule(Bucket::Noise, "List-Unsubscribe header")
        };
        store
            .insert_proposal(&message("a@example.test", uid), &p)
            .await
            .unwrap();
    }

    let to_apply = store
        .proposals_to_apply("a@example.test", "INBOX")
        .await
        .unwrap();
    assert_eq!(
        to_apply.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [1, 2, 3]
    );
    assert_eq!(to_apply[0].not_before, Some(due));
    assert_eq!(to_apply[0].uidvalidity, 7);

    store
        .mark_applied(to_apply[1].id, "INBOX.Noise")
        .await
        .unwrap();
    store
        .mark_failed(to_apply[2].id, "still in INBOX")
        .await
        .unwrap();
    let left = store
        .proposals_to_apply("a@example.test", "INBOX")
        .await
        .unwrap();
    assert_eq!(left.len(), 2);
    assert_eq!(left[1].apply_error.as_deref(), Some("still in INBOX"));

    // Counts come from SQL, so a one-row report limit does not shrink them.
    assert_eq!(store.pending_proposals(None, 1).await.unwrap().len(), 1);
    let counts = store.bucket_counts(Some("a@example.test")).await.unwrap();
    let noise = counts.iter().find(|c| c.bucket == "Noise").unwrap();
    assert_eq!((noise.pending, noise.applied), (1, 1));
    let trash = counts.iter().find(|c| c.bucket == "Trash").unwrap();
    assert_eq!((trash.pending, trash.applied), (1, 0));
}

#[tokio::test]
async fn the_list_name_is_stored_with_the_proposal() {
    let store = store().await;
    let mut post = Proposal::from_rule(Bucket::Lists, "mailing list post");
    post.list_name = Some("zeromq-dev".to_string());
    store
        .insert_proposal(&message("a@example.test", 1), &post)
        .await
        .unwrap();
    let stored = store.pending_proposals(None, 10).await.unwrap();
    assert_eq!(stored[0].bucket, "Lists");
    assert_eq!(stored[0].list_name.as_deref(), Some("zeromq-dev"));
}

#[tokio::test]
async fn approving_a_shared_document_trusts_its_sharer_not_the_platform() {
    use rustymail::triage::people::KnownPeople;
    let store = store().await;
    let owner = "me@owner.test";
    let share = MessageRef {
        from_address: "drive-shares-dm-noreply@google.com",
        subject: "Document shared with you",
        counterparty: Some("xenia@transformgroup.test"),
        ..message(owner, 1)
    };
    let proposal = Proposal {
        bucket: Bucket::Alerts,
        confidence: Some(0.9),
        source: ProposalSource::Model,
        model_id: Some("m".into()),
        reason: "a colleague's document".into(),
        not_before: None,
        list_name: None,
        document: None,
    };
    assert!(store.insert_proposal(&share, &proposal).await.unwrap());
    let before = KnownPeople::load(store.pool(), &[owner.to_string()])
        .await
        .unwrap();
    assert!(
        !before.deals_with("xenia@transformgroup.test"),
        "not approved yet"
    );
    let id: i64 = sqlx::query_scalar("SELECT id FROM triage_proposals WHERE uid = 1")
        .fetch_one(store.pool())
        .await
        .unwrap();
    store.mark_applied(id, "Alerts").await.unwrap();
    let after = KnownPeople::load(store.pool(), &[owner.to_string()])
        .await
        .unwrap();
    assert!(
        after.deals_with("xenia@transformgroup.test"),
        "the sharer is trusted"
    );
    assert!(
        after.deals_with("colleague@transformgroup.test"),
        "and her organisation"
    );
    assert_eq!(
        after.approved_count("drive-shares-dm-noreply@google.com"),
        0,
        "not Google"
    );
}

#[tokio::test]
async fn approved_senders_follows_owner_correction_not_original_bucket() {
    use rustymail::triage::people::KnownPeople;
    let store = store().await;
    let owner = "me@owner.test";

    // Case 1: Held as Keep ("new sender: verify"), then approved by the owner
    // via correction = 'Accounting' and applied.
    let held_vendor = MessageRef {
        from_address: "noreply@robinhood.com",
        subject: "Your monthly statement is available",
        counterparty: Some("noreply@robinhood.com"),
        ..message(owner, 10)
    };
    let held = Proposal {
        bucket: Bucket::Keep,
        confidence: Some(0.9),
        source: ProposalSource::Model,
        model_id: Some("m".into()),
        reason: "new sender: verify; model said Accounting".into(),
        not_before: None,
        list_name: None,
        document: None,
    };
    assert!(store.insert_proposal(&held_vendor, &held).await.unwrap());
    let vendor_id: i64 = sqlx::query_scalar("SELECT id FROM triage_proposals WHERE uid = 10")
        .fetch_one(store.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE triage_proposals SET correction = 'Accounting' WHERE id = ?")
        .bind(vendor_id)
        .execute(store.pool())
        .await
        .unwrap();
    store.mark_applied(vendor_id, "Accounting").await.unwrap();

    // Case 2: Proposed as Alerts, but corrected by the owner to Spam and applied.
    let phish_msg = MessageRef {
        from_address: "alerts@phish-corp.test",
        subject: "Urgent payment failed",
        counterparty: Some("alerts@phish-corp.test"),
        ..message(owner, 11)
    };
    let phish = Proposal {
        bucket: Bucket::Alerts,
        confidence: Some(0.9),
        source: ProposalSource::Model,
        model_id: Some("m".into()),
        reason: "payment failed".into(),
        not_before: None,
        list_name: None,
        document: None,
    };
    assert!(store.insert_proposal(&phish_msg, &phish).await.unwrap());
    let phish_id: i64 = sqlx::query_scalar("SELECT id FROM triage_proposals WHERE uid = 11")
        .fetch_one(store.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE triage_proposals SET correction = 'Spam' WHERE id = ?")
        .bind(phish_id)
        .execute(store.pool())
        .await
        .unwrap();
    store.mark_applied(phish_id, "Spam").await.unwrap();

    let known = KnownPeople::load(store.pool(), &[owner.to_string()])
        .await
        .unwrap();
    assert!(
        known.deals_with("noreply@robinhood.com"),
        "owner-approved vendor via correction must be trusted"
    );
    assert_eq!(known.approved_count("noreply@robinhood.com"), 1);
    assert!(
        !known.deals_with("alerts@phish-corp.test"),
        "sender corrected from Alerts to Spam must NOT be trusted"
    );
    assert_eq!(known.approved_count("alerts@phish-corp.test"), 0);
}

#[tokio::test]
async fn keeping_a_shared_document_trusts_its_sharer_not_the_platform() {
    use rustymail::triage::people::KnownPeople;
    let store = store().await;
    let owner = "me@owner.test";
    let share = MessageRef {
        from_address: "drive-shares-dm-noreply@google.com",
        subject: "Doc shared with you",
        counterparty: Some("xenia@transformgroup.test"),
        ..message(owner, 20)
    };
    let proposal = Proposal {
        bucket: Bucket::Spam,
        confidence: Some(0.9),
        source: ProposalSource::Model,
        model_id: Some("m".into()),
        reason: "drive share".into(),
        not_before: None,
        list_name: None,
        document: None,
    };
    assert!(store.insert_proposal(&share, &proposal).await.unwrap());
    let id: i64 = sqlx::query_scalar("SELECT id FROM triage_proposals WHERE uid = 20")
        .fetch_one(store.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE triage_proposals SET correction = 'Keep' WHERE id = ?")
        .bind(id)
        .execute(store.pool())
        .await
        .unwrap();

    let known = KnownPeople::load(store.pool(), &[owner.to_string()])
        .await
        .unwrap();
    assert!(
        known.kept("xenia@transformgroup.test"),
        "the sharer is kept"
    );
    assert!(
        !known.kept("drive-shares-dm-noreply@google.com"),
        "not the Google Drive platform address"
    );
}
