// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tempfile::TempDir;

const FIRST: &str = "one@example.test";
const SECOND: &str = "two@example.test";

async fn open(dir: &TempDir) -> SqlitePool {
    let options = SqliteConnectOptions::new()
        .filename(dir.path().join("cache.db"))
        .create_if_missing(true)
        .foreign_keys(true);
    let db = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&db).await.unwrap();
    db
}

async fn start(dir: &TempDir, db: &SqlitePool) -> AccountService {
    let mut svc = AccountService::new(dir.path().join("accounts.json").to_str().unwrap());
    svc.initialize(db.clone()).await.unwrap();
    svc
}

fn account(email: &str) -> Account {
    serde_json::from_value(serde_json::json!({
        "email_address":email, "account_name":email, "imap_host":"mail.example.test",
        "imap_port":993,"imap_user":email,"imap_pass":"","imap_use_tls":true,
        "oauth_provider":"google","oauth_access_token":"fixture","oauth_refresh_token":"renewal",
        "oauth_token_expiry":2345678901_i64
    }))
    .unwrap()
}

async fn seed(svc: &AccountService, db: &SqlitePool, email: &str) {
    svc.create_account(account(email)).await.unwrap();
    svc.update_imap_status(email, true, "fixture")
        .await
        .unwrap();
    for sql in [
        "INSERT INTO folders(account_id,name) VALUES(?, 'Inbox')",
        "INSERT INTO emails(folder_id,uid,subject,body_text) SELECT id,1,'fixture','syntheticbody' FROM folders WHERE account_id=?",
        "INSERT INTO email_search(rowid,subject,body) SELECT e.id,e.subject,e.body_text FROM emails e JOIN folders f ON f.id=e.folder_id WHERE f.account_id=?",
        "INSERT INTO attachment_metadata(account_email,message_id,filename,storage_path,size_bytes) VALUES(?,'fixture','sample','fixture',1)",
        "INSERT INTO follow_ups(kind,title,account_id,created_at) VALUES('waiting','fixture',?,CURRENT_TIMESTAMP)",
        "INSERT INTO sync_backoff VALUES(?,1,123)",
    ] {
        sqlx::query(sql).bind(email).execute(db).await.unwrap();
    }
}

// Check FTS directly so a dangling search entry cannot hide behind a JOIN.
async fn check_counts(db: &SqlitePool, n: i64) {
    for query in [
        "SELECT COUNT(*) FROM accounts",
        "SELECT COUNT(*) FROM accounts WHERE oauth_refresh_token IS NOT NULL",
        "SELECT COUNT(*) FROM folders",
        "SELECT COUNT(*) FROM emails WHERE body_text='syntheticbody'",
        "SELECT COUNT(*) FROM email_search WHERE email_search MATCH 'syntheticbody'",
        "SELECT COUNT(*) FROM email_search_queue",
        "SELECT COUNT(*) FROM attachment_metadata",
        "SELECT COUNT(*) FROM follow_ups",
        "SELECT COUNT(*) FROM sync_backoff",
    ] {
        assert_eq!(
            sqlx::query_scalar::<_, i64>(query)
                .fetch_one(db)
                .await
                .unwrap(),
            n,
            "{query}"
        );
    }
}

#[tokio::test]
#[serial_test::serial]
async fn removal_is_scoped_and_the_last_account_stays_gone() {
    let dir = tempfile::tempdir().unwrap();
    let db = open(&dir).await;
    let svc = start(&dir, &db).await;
    seed(&svc, &db, FIRST).await;
    seed(&svc, &db, SECOND).await;
    svc.set_default_account(SECOND).await.unwrap();
    check_counts(&db, 2).await;
    svc.delete_account(FIRST).await.unwrap();
    check_counts(&db, 1).await;
    assert_eq!(
        svc.get_default_account()
            .await
            .unwrap()
            .unwrap()
            .email_address,
        SECOND
    );
    assert!(svc.connection_status_store.get_status(FIRST).await.is_err());
    assert!(svc.connection_status_store.get_status(SECOND).await.is_ok());
    svc.delete_account(SECOND).await.unwrap();
    check_counts(&db, 0).await;
    drop(svc);
    db.close().await;
    let db = open(&dir).await;
    let svc = start(&dir, &db).await;
    check_counts(&db, 0).await;
    assert!(svc.list_accounts().await.unwrap().is_empty());
    assert!(svc.get_default_account().await.unwrap().is_none());
    assert!(svc.connection_status_store.list_statuses().await.is_empty());
    assert!(!std::fs::read_to_string(dir.path().join("accounts.json"))
        .unwrap()
        .contains("@example.test"));
}

#[tokio::test]
#[serial_test::serial]
async fn first_import_preserves_oauth_and_intentional_empty_list_leaves_orphans_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let db = open(&dir).await;
    let svc = start(&dir, &db).await;
    seed(&svc, &db, FIRST).await;
    // A separate file that never existed can import a legacy cache.
    let legacy = tempfile::tempdir().unwrap();
    let imported = start(&legacy, &db).await;
    let saved = imported.get_account(FIRST).await.unwrap();
    assert_eq!(saved.oauth_provider.as_deref(), Some("google"));
    assert_eq!(saved.oauth_refresh_token.as_deref(), Some("renewal"));
    // Reproduce a file-only removal by an older app.
    svc.account_store.delete_account(FIRST).await.unwrap();
    let restarted = start(&dir, &db).await;
    assert!(restarted.list_accounts().await.unwrap().is_empty());
    check_counts(&db, 1).await;
}

#[tokio::test]
#[serial_test::serial]
async fn removal_replays_on_either_side_of_commit_and_blocks_premature_readd() {
    for committed in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let db = open(&dir).await;
        let svc = start(&dir, &db).await;
        seed(&svc, &db, FIRST).await;
        if committed {
            // Force status persistence to fail after SQLite commit.
            let obstacle = dir.path().join("accounts_connection_status.tmp");
            std::fs::create_dir(&obstacle).unwrap();
            assert!(svc.delete_account(FIRST).await.is_err());
            check_counts(&db, 0).await;
            std::fs::remove_dir(obstacle).unwrap();
        } else {
            // Simulate losing the SQL transaction after the account file changed.
            svc.account_store.begin_removal(FIRST).await.unwrap();
            check_counts(&db, 1).await;
        }
        assert!(svc.create_account(account(FIRST)).await.is_err());
        drop(svc);
        db.close().await;
        let db = open(&dir).await;
        let svc = start(&dir, &db).await;
        check_counts(&db, 0).await;
        assert!(svc.connection_status_store.list_statuses().await.is_empty());
        seed(&svc, &db, FIRST).await;
        let restarted = start(&dir, &db).await;
        assert!(restarted.get_account(FIRST).await.is_ok());
        check_counts(&db, 1).await;
    }
}

#[tokio::test]
#[serial_test::serial]
async fn busy_or_failed_removal_keeps_the_account_intact() {
    let dir = tempfile::tempdir().unwrap();
    let db = open(&dir).await;
    let svc = start(&dir, &db).await;
    seed(&svc, &db, FIRST).await;
    let guard = crate::sqlite_pool::try_account_activity_lock(&db).unwrap();
    assert!(matches!(
        svc.delete_account(FIRST).await,
        Err(AccountError::SyncBusy)
    ));
    drop(guard);
    sqlx::query("INSERT INTO outbox_queue(account_email,to_addresses,subject,body_text,raw_email_bytes) VALUES(?,'[]','fixture','synthetic',X'00')").bind(FIRST).execute(&db).await.unwrap();
    assert!(matches!(
        svc.delete_account(FIRST).await,
        Err(AccountError::WorkPending)
    ));
    sqlx::query("UPDATE outbox_queue SET status='sent'")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("CREATE TRIGGER fail_delete BEFORE DELETE ON accounts BEGIN SELECT RAISE(ABORT,'fixture'); END").execute(&db).await.unwrap();
    assert!(svc.delete_account(FIRST).await.is_err());
    assert!(svc.get_account(FIRST).await.is_ok());
    check_counts(&db, 1).await;
    sqlx::query("DROP TRIGGER fail_delete")
        .execute(&db)
        .await
        .unwrap();
    svc.delete_account(FIRST).await.unwrap();
    check_counts(&db, 0).await;
}
