// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Opening the shared SQLite cache. The server, its sync process and the
//! triage CLI are separate processes writing one database, and in its
//! rollback-journal mode a write waits for the other processes' transactions.
//! sqlx gives up after 5 seconds by default, so whichever process lost failed
//! with "database is locked" (triage apply did, on 2026-11-28, as a sync
//! started). Every pool waits SQLITE_BUSY_TIMEOUT_SECONDS instead.

use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use std::str::FromStr;
use std::time::Duration;

const DEFAULT_BUSY_TIMEOUT_SECONDS: u64 = 60;

/// How long a connection waits for another process's lock.
pub fn busy_timeout() -> Duration {
    let seconds = std::env::var("SQLITE_BUSY_TIMEOUT_SECONDS")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(DEFAULT_BUSY_TIMEOUT_SECONDS);
    Duration::from_secs(seconds)
}

/// The options for `database_url` (a `sqlite:` URL), with the busy timeout.
pub fn connect_options(database_url: &str) -> Result<SqliteConnectOptions, sqlx::Error> {
    Ok(SqliteConnectOptions::from_str(database_url)?.busy_timeout(busy_timeout()))
}

/// A pool on the shared cache that waits for other processes' locks.
pub async fn connect(database_url: &str, max_connections: u32) -> Result<SqlitePool, sqlx::Error> {
    SqlitePoolOptions::new()
        .max_connections(max_connections)
        .connect_with(connect_options(database_url)?)
        .await
}

/// Put the database in WAL mode, so readers in one process never block a
/// writer in another. The mode is stored in the file, so this is a no-op
/// once done; switching needs every other connection closed, so the server
/// does it at startup, before it spawns the sync process. Returns the mode
/// SQLite reports ("wal", or "memory" for an in-memory database).
pub async fn enable_wal(pool: &SqlitePool) -> Result<String, sqlx::Error> {
    sqlx::query_scalar("PRAGMA journal_mode = WAL")
        .fetch_one(pool)
        .await
}

/// Keep the standalone downloader and account removal mutually exclusive.
/// The OS releases this lock even if either process crashes. Never unlink the
/// lock file, since another process might still have the same inode open.
pub fn try_account_activity_lock(pool: &SqlitePool) -> std::io::Result<Option<std::fs::File>> {
    let options = pool.connect_options();
    let path = options.get_filename();
    if path == std::path::Path::new(":memory:")
        || path.as_os_str().is_empty()
        || path
            .as_os_str()
            .as_encoded_bytes()
            .starts_with(b"file:sqlx-in-memory-")
    {
        return Ok(None);
    }
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path.with_added_extension("activity.lock"))?;
    lock.try_lock()?;
    Ok(Some(lock))
}
