// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Real integration tests for `SyncService::sync_folder_with_limit` (folder_sync.rs)
//! and `JobPersistenceService` (jobs/reads.rs & jobs/writes.rs).

use super::fake_imap_server::{spawn_fake_imap, FakeMessage};
use super::mcp_http::{
    cleanup_test_db, create_test_dashboard_state, register_fake_imap_account, setup_test_env,
};
use rustymail::dashboard::services::cache::SyncStatus;
use rustymail::dashboard::services::jobs::{JobPersistenceService, PersistedJob};
use serde_json::json;
use serial_test::serial;
use sqlx::SqlitePool;

fn raw_message(msg_id: &str, subject: &str, body: &str) -> String {
    format!(
        "From: sender@example.test\r\n\
         To: rcpt@example.test\r\n\
         Subject: {subject}\r\n\
         Message-ID: {msg_id}\r\n\
         Content-Type: text/plain; charset=utf-8\r\n\
         \r\n\
         {body}\r\n"
    )
}

#[tokio::test]
#[serial]
async fn folder_sync_caches_messages_and_uses_incremental_uid_on_second_sync() {
    setup_test_env();
    let name = "folder_sync_incremental";
    let state = create_test_dashboard_state(name).await;
    let account = "sync-inc@example.test";

    let (port, mailbox) =
        spawn_fake_imap(vec![(10, "<m10@example.test>"), (20, "<m20@example.test>")]).await;
    {
        let mut mb = mailbox.lock().unwrap();
        mb.raw_bodies.insert(
            "<m10@example.test>".to_string(),
            raw_message("<m10@example.test>", "Msg 10", "Body ten"),
        );
        mb.raw_bodies.insert(
            "<m20@example.test>".to_string(),
            raw_message("<m20@example.test>", "Msg 20", "Body twenty"),
        );
    }
    register_fake_imap_account(&state, account, port).await;

    // Initial full sync
    state
        .sync_service
        .sync_folder_with_limit(account, "INBOX", None)
        .await
        .expect("initial folder sync");

    let count = state
        .cache_service
        .count_emails_in_folder_for_account("INBOX", account)
        .await
        .unwrap();
    assert_eq!(count, 2);
    let sync_state = state
        .cache_service
        .get_sync_state("INBOX", account)
        .await
        .unwrap()
        .expect("sync_state persisted");
    assert_eq!(sync_state.last_uid_synced, Some(20));
    assert_eq!(sync_state.sync_status, SyncStatus::Idle);

    // Add a third message and record commands from the second sync
    {
        let mut mb = mailbox.lock().unwrap();
        mb.commands.clear();
        mb.folders.get_mut("INBOX").unwrap().push(FakeMessage {
            uid: 30,
            message_id: "<m30@example.test>".to_string(),
        });
        mb.raw_bodies.insert(
            "<m30@example.test>".to_string(),
            raw_message("<m30@example.test>", "Msg 30", "Body thirty"),
        );
    }

    state
        .sync_service
        .sync_folder_with_limit(account, "INBOX", None)
        .await
        .expect("incremental folder sync");

    let commands = mailbox.lock().unwrap().commands.clone();
    assert!(
        commands
            .iter()
            .any(|c| c.to_uppercase().contains("UID SEARCH UID 21:*")),
        "second sync must search incrementally from UID 21:*; commands={commands:?}"
    );
    assert!(
        !commands
            .iter()
            .any(|c| c.to_uppercase().contains("UID SEARCH ALL")),
        "second sync must not re-run UID SEARCH ALL; commands={commands:?}"
    );

    let count_after = state
        .cache_service
        .count_emails_in_folder_for_account("INBOX", account)
        .await
        .unwrap();
    assert_eq!(count_after, 3);
    let sync_state_after = state
        .cache_service
        .get_sync_state("INBOX", account)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(sync_state_after.last_uid_synced, Some(30));
    cleanup_test_db(name);
}

#[tokio::test]
#[serial]
async fn folder_sync_respects_limit_and_error_preserves_watermark() {
    setup_test_env();
    let name = "folder_sync_limit_err";
    let state = create_test_dashboard_state(name).await;
    let account = "sync-lim@example.test";

    let (port, mailbox) = spawn_fake_imap(vec![
        (1, "<m1@example.test>"),
        (2, "<m2@example.test>"),
        (3, "<m3@example.test>"),
        (4, "<m4@example.test>"),
    ])
    .await;
    {
        let mut mb = mailbox.lock().unwrap();
        for uid in 1..=4 {
            let id = format!("<m{uid}@example.test>");
            mb.raw_bodies
                .insert(id.clone(), raw_message(&id, &format!("S{uid}"), "text"));
        }
    }
    register_fake_imap_account(&state, account, port).await;

    // Sync with limit = 2 -> takes the 2 newest UIDs (3 and 4)
    state
        .sync_service
        .sync_folder_with_limit(account, "INBOX", Some(2))
        .await
        .expect("limited folder sync");

    let cached_uids = state
        .cache_service
        .get_cached_uids("INBOX", account)
        .await
        .unwrap();
    assert_eq!(cached_uids.len(), 2, "cached_uids={cached_uids:?}");
    assert!(cached_uids.contains(&3) && cached_uids.contains(&4));

    // Remove INBOX on the fake server so SELECT fails -> sync returns Err, resets Idle,
    // and preserves last_uid_synced == 4 instead of wiping it to 0.
    mailbox.lock().unwrap().folders.remove("INBOX");
    let err = state
        .sync_service
        .sync_folder_with_limit(account, "INBOX", None)
        .await;
    assert!(err.is_err(), "sync against removed folder must return Err");

    let sync_state = state
        .cache_service
        .get_sync_state("INBOX", account)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(sync_state.sync_status, SyncStatus::Idle);
    assert_eq!(
        sync_state.last_uid_synced,
        Some(4),
        "sync error must preserve previous last_uid_synced watermark"
    );
    cleanup_test_db(name);
}

#[tokio::test]
#[serial]
async fn job_persistence_lifecycle_reads_writes_checkpoints_retries_and_recovery() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("jobs_test.db");
    std::fs::File::create(&db_path).unwrap();
    let pool = SqlitePool::connect(&format!("sqlite:{}", db_path.display()))
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();

    let svc = JobPersistenceService::new(pool);

    // Create a resumable job and a normal job for two accounts
    let job_a = PersistedJob::new_resumable(
        "job-a".to_string(),
        Some("triage inbox".to_string()),
        Some("alice@example.test".to_string()),
    );
    let job_b = PersistedJob::new(
        "job-b".to_string(),
        Some("archive old".to_string()),
        Some("bob@example.test".to_string()),
    );
    svc.create_job(&job_a).await.expect("create job_a");
    svc.create_job(&job_b).await.expect("create job_b");

    // Reads: get_job, get_job_status, get_running_jobs, get_resumable_jobs
    let fetched = svc.get_job("job-a").await.unwrap().expect("job-a exists");
    assert_eq!(fetched.status, "running");
    assert!(fetched.resumable);
    assert_eq!(
        svc.get_job_status("job-a").await.unwrap().as_deref(),
        Some("running")
    );
    assert_eq!(svc.get_running_jobs().await.unwrap().len(), 2);

    // Checkpoint + retry count
    svc.save_checkpoint("job-a", &json!({"processed": 5}))
        .await
        .expect("save checkpoint");
    let retries = svc.increment_retry("job-a").await.expect("increment retry");
    assert_eq!(retries, 1);
    let resumable = svc.get_resumable_jobs().await.unwrap();
    assert_eq!(resumable.len(), 1);
    assert_eq!(resumable[0].job_id, "job-a");
    assert!(resumable[0]
        .resume_checkpoint
        .as_deref()
        .unwrap_or("")
        .contains("\"processed\":5"));

    // Complete job-a, interrupt job-b
    svc.complete_job("job-a", &json!({"moved": 5}))
        .await
        .expect("complete job-a");
    let completed = svc.get_job("job-a").await.unwrap().unwrap();
    assert_eq!(completed.status, "completed");
    assert!(completed.completed_at.is_some());

    let interrupted = svc
        .mark_interrupted_jobs_failed()
        .await
        .expect("mark interrupted");
    assert_eq!(interrupted, 1);
    let failed_b = svc.get_job("job-b").await.unwrap().unwrap();
    assert_eq!(failed_b.status, "failed");

    // Filtered listing by account & status
    let alice_jobs = svc
        .get_all_jobs(Some("completed"), Some(10), Some("alice@example.test"))
        .await
        .unwrap();
    assert_eq!(alice_jobs.len(), 1);
    assert_eq!(alice_jobs[0].job_id, "job-a");

    // Delete job-b
    svc.delete_job("job-b").await.expect("delete job-b");
    assert!(svc.get_job("job-b").await.unwrap().is_none());
}
