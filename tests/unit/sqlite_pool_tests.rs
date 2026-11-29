// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A process writing the shared cache waits for another process's lock for
//! SQLITE_BUSY_TIMEOUT_SECONDS instead of failing with "database is locked".

use rustymail::sqlite_pool::connect;
use serial_test::serial;
use std::time::Duration;

/// Two pools on one database file, the first holding the write lock (as a
/// sync's transaction does), the second about to write.
async fn locked_database(
    wait_seconds: &str,
) -> (
    tempfile::TempDir,
    sqlx::Transaction<'static, sqlx::Sqlite>,
    sqlx::SqlitePool,
) {
    std::env::set_var("SQLITE_BUSY_TIMEOUT_SECONDS", wait_seconds);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cache.db");
    std::fs::File::create(&path).unwrap();
    let url = format!("sqlite:{}", path.display());
    let holder = connect(&url, 1).await.unwrap();
    sqlx::query("CREATE TABLE t (x INTEGER)")
        .execute(&holder)
        .await
        .unwrap();
    let writer = connect(&url, 1).await.unwrap();
    std::env::remove_var("SQLITE_BUSY_TIMEOUT_SECONDS");
    let mut lock = holder.begin().await.unwrap();
    sqlx::query("INSERT INTO t VALUES (1)")
        .execute(&mut *lock)
        .await
        .unwrap();
    (dir, lock, writer)
}

#[tokio::test]
#[serial]
async fn a_writer_waits_for_another_process_lock() {
    let (_dir, lock, writer) = locked_database("10").await;
    let write = tokio::spawn(async move {
        sqlx::query("INSERT INTO t VALUES (2)")
            .execute(&writer)
            .await
    });
    // The writer is waiting; the other process finishes a second later.
    tokio::time::sleep(Duration::from_secs(1)).await;
    lock.commit().await.unwrap();
    write
        .await
        .unwrap()
        .expect("waits for the lock, then writes");
}

#[tokio::test]
#[serial]
async fn a_short_wait_fails_as_the_old_default_did() {
    let (_dir, lock, writer) = locked_database("1").await;
    // The lock is held for longer than the writer waits.
    let error = sqlx::query("INSERT INTO t VALUES (2)")
        .execute(&writer)
        .await
        .expect_err("gives up while the lock is held");
    assert!(error.to_string().contains("database is locked"), "{error}");
    lock.rollback().await.unwrap();
}

#[tokio::test]
#[serial]
async fn the_cache_switches_to_wal_and_stays_there() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cache.db");
    std::fs::File::create(&path).unwrap();
    let url = format!("sqlite:{}", path.display());
    let pool = connect(&url, 1).await.unwrap();
    assert_eq!(
        rustymail::sqlite_pool::enable_wal(&pool).await.unwrap(),
        "wal"
    );
    pool.close().await;
    // Stored in the file: a fresh connection finds it in WAL mode.
    let again = connect(&url, 1).await.unwrap();
    let mode: String = sqlx::query_scalar("PRAGMA journal_mode")
        .fetch_one(&again)
        .await
        .unwrap();
    assert_eq!(mode, "wal");
    // Readers no longer block a writer in another process.
    let reader = connect(&url, 1).await.unwrap();
    sqlx::query("CREATE TABLE t (x INTEGER)")
        .execute(&again)
        .await
        .unwrap();
    let mut read = reader.begin().await.unwrap();
    let _: i64 = sqlx::query_scalar("SELECT count(*) FROM t")
        .fetch_one(&mut *read)
        .await
        .unwrap();
    std::env::set_var("SQLITE_BUSY_TIMEOUT_SECONDS", "1");
    let writer = connect(&url, 1).await.unwrap();
    std::env::remove_var("SQLITE_BUSY_TIMEOUT_SECONDS");
    sqlx::query("INSERT INTO t VALUES (1)")
        .execute(&writer)
        .await
        .expect("writes while another process is reading");
    read.rollback().await.unwrap();
}
