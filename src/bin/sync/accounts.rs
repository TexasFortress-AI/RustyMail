// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Syncing one account: backoff, recording outcomes, and refreshing flags.

use super::*;

/// A backoff read failure must not stop mail from syncing, so the account is treated as due.
pub(super) async fn account_is_due(backoff: &SyncBackoffStore, email_address: &str) -> bool {
    backoff
        .is_due(email_address, Utc::now().timestamp())
        .await
        .unwrap_or_else(|e| {
            warn!("Could not read sync backoff for {}: {}", email_address, e);
            true
        })
}

/// Log the result of syncing an account and update its backoff state.
pub(super) async fn record_sync_outcome(
    backoff: &SyncBackoffStore,
    email_address: &str,
    result: Result<(), Box<dyn std::error::Error>>,
) {
    let recorded = match result {
        Ok(()) => backoff.record_success(email_address).await,
        Err(e) => match backoff
            .record_failure(email_address, Utc::now().timestamp())
            .await
        {
            Ok(delay) => {
                error!(
                    "Failed to sync {} (next attempt in {}s): {}",
                    email_address, delay, e
                );
                Ok(())
            }
            Err(backoff_error) => {
                error!("Failed to sync {}: {}", email_address, e);
                Err(backoff_error)
            }
        },
    };
    if let Err(e) = recorded {
        warn!("Could not update sync backoff for {}: {}", email_address, e);
    }
}

/// Decrypt an account's IMAP password and OAuth access token read from the
/// database. Plaintext values (from older versions) pass through unchanged.
/// Sync folders for a single account
/// If folder_filter is Some, only sync that specific folder
pub(super) async fn sync_account(
    pool: &SqlitePool,
    account: &ImapAccount,
    folder_filter: Option<&str>,
    force: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let mode = match folder_filter {
        Some(f) => format!("folder {}", f),
        None => "all folders".to_string(),
    };
    info!("Syncing account: {} ({})", account.email_address, mode);

    let client = account.connect().await?;

    // Determine which folders to sync
    let folders_to_sync: Vec<String> = if let Some(folder) = folder_filter {
        // Single folder mode
        vec![folder.to_string()]
    } else {
        // All folders mode - list from IMAP, with each folder's attributes
        let tree = client.session().list_folders_hierarchical().await?;
        let folders = listed_paths(&tree);
        info!(
            "Found {} folders for {}",
            folders.len(),
            account.email_address
        );
        // Every listed folder is on the server, so none of them is pruned.
        match prune_missing_folders(pool, &account.email_address, &folders).await {
            Ok(removed) if !removed.is_empty() => info!(
                "Removed {} folder(s) no longer on the server from the cache for {}: {:?}",
                removed.len(),
                account.email_address,
                removed
            ),
            Ok(_) => {}
            Err(e) => warn!(
                "Could not prune deleted folders from the cache for {}: {}",
                account.email_address, e
            ),
        }
        // A \Noselect folder (Gmail's "[Gmail]") refuses SELECT: skip it.
        selectable_paths(&tree)
    };

    // Sync each folder
    for folder in &folders_to_sync {
        if let Err(e) = sync_folder(pool, &client, &account.email_address, folder, force).await {
            warn!(
                "Failed to sync folder {} for {}: {}",
                folder, account.email_address, e
            );
            if folder.eq_ignore_ascii_case("INBOX") {
                if let Err(err) =
                    record_inbox_check(pool, &account.email_address, folder, false).await
                {
                    warn!("Could not record the failed Inbox check: {}", err);
                }
            }
            // Continue with other folders (only relevant in all-folders mode)
        }
    }

    refresh_flags(
        pool,
        &client,
        &account.email_address,
        &folders_to_sync,
        force,
    )
    .await;

    // Log out so the server closes the IMAP session cleanly
    if let Err(e) = client.logout().await {
        warn!("Failed to logout IMAP session: {}", e);
    }

    info!("Finished syncing account: {}", account.email_address);
    Ok(())
}

/// Bring the cached flags (read, answered, flagged...) in step with the
/// server, after the messages themselves are synced. With CONDSTORE only what
/// changed since the last refresh is fetched (nothing when nothing changed);
/// `force` fetches everything. A folder the server refuses is skipped; any
/// other failure can leave the connection unusable (see
/// `imap::flag_changes`), so it ends this account's flag refresh.
pub(super) async fn refresh_flags(
    pool: &SqlitePool,
    client: &rustymail::imap::client::ImapClient<rustymail::imap::session::AsyncImapSessionWrapper>,
    account_email: &str,
    folders: &[String],
    force: bool,
) {
    let cache = FlagCache::new(pool);
    for folder in folders {
        let since = if force {
            None
        } else {
            cache
                .highest_modseq(account_email, folder)
                .await
                .unwrap_or(None)
        };
        let changes = match client.fetch_flag_changes(folder, since).await {
            Ok(changes) => changes,
            // The server refused this folder (e.g. a \Noselect parent such as
            // "[Gmail]"): the connection is fine, go on to the next one.
            Err(e @ (ImapError::Operation(_) | ImapError::BadResponse(_))) => {
                debug!("Flags of {} not refreshed: {}", folder, e);
                continue;
            }
            Err(e) => {
                warn!(
                    "Could not refresh flags of {} for {}: {}; skipping its remaining folders",
                    folder, account_email, e
                );
                return;
            }
        };
        match cache.save(account_email, folder, &changes).await {
            Ok(0) => {}
            Ok(changed) => info!("Updated the flags of {} message(s) in {}", changed, folder),
            Err(e) => warn!("Could not save the flags of {}: {}", folder, e),
        }
    }
}
