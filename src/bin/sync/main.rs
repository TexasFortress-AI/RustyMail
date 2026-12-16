// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Standalone email sync binary.
//!
//! This binary runs email sync in a separate process that exits after each sync cycle.
//! When the process exits, the OS reclaims ALL memory, solving the memory growth issue
//! where allocators hold freed memory for reuse.
//!
//! Usage:
//!   rustymail-sync                              # Sync all accounts and folders
//!   rustymail-sync --account <email>            # Sync all folders for one account
//!   rustymail-sync --account <email> --folder <name>  # Sync one folder for one account
//!
//! Exit codes:
//!   0 - Success
//!   1 - Error
//!   2 - Another sync is already running (not an error, just informational)
//!
//! The main server spawns this binary periodically. SQLite is the communication channel.

use chrono::Utc;
use clap::Parser;
use log::{debug, error, info, warn};
use rustymail::backoff::BackoffPolicy;
use rustymail::cache_flags::FlagCache;
use rustymail::dashboard::services::cache::{
    uids_missing_attachment_details, CacheError, EmailRecord,
};
use rustymail::dashboard::services::cache_prune::{prune_missing_folders, prune_missing_messages};
use rustymail::dashboard::services::sync_backoff::SyncBackoffStore;
use rustymail::imap::account_connect::{load_active_accounts, ImapAccount};
use rustymail::imap::error::ImapError;
use rustymail::imap::folder_paths::{listed_paths, selectable_paths};
use rustymail::imap::session::AsyncImapOps;
use sqlx::SqlitePool;
use std::collections::HashSet;
use std::fs::File;
use std::io::Write as IoWrite;

mod accounts;
mod email_cache;
mod folders;
mod sync_state;

use accounts::*;
use email_cache::*;
use folders::*;
use sync_state::*;

// Use jemalloc for consistency with main server
#[cfg(all(
    not(target_env = "msvc"),
    not(feature = "system-alloc"),
    not(feature = "mimalloc-alloc")
))]
#[global_allocator]
static GLOBAL: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

#[derive(Parser)]
#[command(name = "rustymail-sync", about = "Standalone email sync process")]
struct Cli {
    #[arg(
        long,
        env = "CACHE_DATABASE_URL",
        default_value = "sqlite:data/email_cache.db"
    )]
    database_url: String,

    /// Sync only this specific account (email address)
    #[arg(long)]
    account: Option<String>,

    /// Sync only this specific folder (requires --account)
    #[arg(long)]
    folder: Option<String>,

    /// Force re-sync all emails (ignore last synced UID, re-download everything)
    #[arg(long)]
    force: bool,
}

/// Account row from database
/// Check if a process with the given PID is still running.
///
/// Uses `kill(pid, 0)` which sends no signal but checks if the process exists.
/// Returns true if process exists and we have permission to signal it.
#[cfg(unix)]
fn process_exists(pid: u32) -> bool {
    // SAFETY: libc::kill with signal 0 is a safe operation that only checks
    // process existence - it does not actually send any signal. The pid is
    // a simple integer conversion with no memory safety concerns.
    unsafe { libc::kill(pid as libc::pid_t, 0) == 0 }
}

#[cfg(not(unix))]
fn process_exists(_pid: u32) -> bool {
    // On non-Unix, assume process doesn't exist (lock will be acquired)
    false
}

/// Result of trying to acquire a lock
enum LockResult {
    Acquired(File),
    AlreadyRunning(u32), // Contains PID of running process
    Error(String),
}

/// Acquire a lock file with crash recovery.
/// Returns the lock file handle on success.
fn acquire_lock() -> LockResult {
    let lock_path = "data/.sync.lock";

    // Check for existing lock
    if let Ok(contents) = std::fs::read_to_string(lock_path) {
        if let Ok(pid) = contents.trim().parse::<u32>() {
            // Check if process is still running
            if process_exists(pid) {
                return LockResult::AlreadyRunning(pid);
            }
            // Stale lock - process crashed, remove it
            info!("Removing stale lock from crashed process {}", pid);
            if let Err(e) = std::fs::remove_file(lock_path) {
                return LockResult::Error(format!("Failed to remove stale lock: {}", e));
            }
        }
    }

    // Create new lock with our PID
    let file = match File::create(lock_path) {
        Ok(f) => f,
        Err(e) => return LockResult::Error(format!("Failed to create lock file: {}", e)),
    };
    let mut file = file;
    if let Err(e) = write!(file, "{}", std::process::id()) {
        return LockResult::Error(format!("Failed to write PID to lock file: {}", e));
    }

    LockResult::Acquired(file)
}

/// Remove the lock file on exit
fn release_lock() {
    let _ = std::fs::remove_file("data/.sync.lock");
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Load .env file
    dotenvy::dotenv().ok();

    // Initialize logger
    env_logger::init_from_env(env_logger::Env::new().default_filter_or("info"));

    let cli = Cli::parse();

    // Validate args: --folder requires --account
    if cli.folder.is_some() && cli.account.is_none() {
        error!("--folder requires --account to be specified");
        std::process::exit(1);
    }

    let mode_desc = match (&cli.account, &cli.folder) {
        (Some(acc), Some(folder)) => format!("account {} folder {}", acc, folder),
        (Some(acc), None) => format!("account {}", acc),
        (None, _) => "all accounts".to_string(),
    };
    info!(
        "Starting email sync process (pid: {}) for {}",
        std::process::id(),
        mode_desc
    );

    // Acquire lock with crash recovery
    let _lock = match acquire_lock() {
        LockResult::Acquired(f) => f,
        LockResult::AlreadyRunning(pid) => {
            info!("Another sync is already running (pid: {})", pid);
            // Exit with code 2 to indicate "already running" (not an error)
            std::process::exit(2);
        }
        LockResult::Error(e) => {
            error!("Failed to acquire lock: {}", e);
            std::process::exit(1);
        }
    };

    // Ensure lock file is removed on exit
    // Using a simple struct with Drop instead of scopeguard dependency
    struct LockGuard;
    impl Drop for LockGuard {
        fn drop(&mut self) {
            release_lock();
        }
    }
    let _cleanup = LockGuard;

    // Connect to database
    let pool = rustymail::sqlite_pool::connect(&cli.database_url, 10).await?;
    info!("Connected to database: {}", cli.database_url);

    let _activity = match rustymail::sqlite_pool::try_account_activity_lock(&pool) {
        Ok(guard) => guard,
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
            info!("Account maintenance in progress. Skipping this sync.");
            return Ok(());
        }
        Err(e) => return Err(e.into()),
    };
    let accounts = load_active_accounts(&pool, cli.account.as_deref()).await?;

    if accounts.is_empty() {
        if cli.account.is_some() {
            error!("Account not found or not active: {:?}", cli.account);
            std::process::exit(1);
        }
        info!("No active accounts found, exiting");
        return Ok(());
    }

    info!("Found {} account(s) to sync", accounts.len());

    // Sync each account (or single account if filtered)
    let backoff = SyncBackoffStore::new(pool.clone(), BackoffPolicy::from_env());
    let bypass_backoff = cli.force || cli.account.is_some();
    for account in accounts {
        if !bypass_backoff && !account_is_due(&backoff, &account.email_address).await {
            debug!(
                "Backing off {} after recent failures",
                account.email_address
            );
            continue;
        }
        let result = sync_account(&pool, &account, cli.folder.as_deref(), cli.force).await;
        record_sync_outcome(&backoff, &account.email_address, result).await;
    }

    info!("Sync complete, exiting");
    Ok(())
}
