// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A process writing the shared cache waits for another process's lock for
//! SQLITE_BUSY_TIMEOUT_SECONDS instead of failing with "database is locked".

use rustymail::sqlite_pool::connect;
use serial_test::serial;
use std::time::Duration;

async fn write_while_locked(wait_seconds: &str) -> Result<(), sqlx::Error> {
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
    // Another process holds the write lock for 2 seconds (as a sync does).
    let mut lock = holder.begin().await.unwrap();
    sqlx::query("INSERT INTO t VALUES (1)")
        .execute(&mut *lock)
        .await
        .unwrap();
    let release = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(2)).await;
        lock.commit().await.unwrap();
    });
    let writer = connect(&url, 1).await.unwrap();
    let result = sqlx::query("INSERT INTO t VALUES (2)")
        .execute(&writer)
        .await
        .map(|_| ());
    release.await.unwrap();
    std::env::remove_var("SQLITE_BUSY_TIMEOUT_SECONDS");
    result
}

#[tokio::test]
#[serial]
async fn a_writer_waits_for_another_process_lock() {
    write_while_locked("10")
        .await
        .expect("waits for the lock, then writes");
}

#[tokio::test]
#[serial]
async fn a_short_wait_fails_as_the_old_default_did() {
    let error = write_while_locked("1")
        .await
        .expect_err("gives up before the lock is released");
    assert!(error.to_string().contains("database is locked"), "{error}");
}
