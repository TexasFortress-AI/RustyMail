// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Syncing one folder: fetching new mail and handling a UIDVALIDITY change.

use super::*;

/// Sync a single folder for an account
pub(super) async fn sync_folder(
    pool: &SqlitePool,
    client: &rustymail::imap::client::ImapClient<rustymail::imap::session::AsyncImapSessionWrapper>,
    account_email: &str,
    folder_name: &str,
    force: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    debug!("Syncing folder: {} for {}", folder_name, account_email);

    // Select folder and capture mailbox metadata
    let mailbox_info = client.select_folder(folder_name).await?;

    // Check for UIDVALIDITY change before overwriting metadata
    if let Err(e) =
        check_uidvalidity_change(pool, folder_name, account_email, mailbox_info.uid_validity).await
    {
        warn!("Failed to check UIDVALIDITY for {}: {}", folder_name, e);
    }

    // Write IMAP mailbox metadata (EXISTS, UIDVALIDITY, UIDNEXT) to the folders table
    if let Err(e) = update_folder_metadata(pool, folder_name, account_email, &mailbox_info).await {
        warn!(
            "Failed to update folder metadata for {}: {}",
            folder_name, e
        );
    }

    // Get last synced UID (ignored when force=true)
    let last_uid_synced = if force {
        info!(
            "Force re-sync: ignoring last_uid_synced for folder {}",
            folder_name
        );
        0
    } else {
        get_last_uid(pool, folder_name, account_email).await?
    };

    // Every UID on the server: drops cached mail that was moved or deleted
    // elsewhere, and gives the new UIDs (all of them in force mode).
    let server_uids = client.search_emails("ALL").await?;
    match prune_missing_messages(
        pool,
        account_email,
        folder_name,
        &server_uids,
        mailbox_info.exists,
    )
    .await
    {
        Ok(0) => {}
        Ok(removed) => info!(
            "Removed {} message(s) no longer on the server from the cache of {}",
            removed, folder_name
        ),
        Err(e) => warn!("Failed to prune the cache of {}: {}", folder_name, e),
    }
    // Mail saved before attachment details were stored is fetched once more.
    let repair_uids = uids_to_repair(pool, folder_name, account_email).await;
    let mut uids: Vec<u32> = server_uids
        .into_iter()
        .filter(|&uid| uid > last_uid_synced || repair_uids.contains(&uid))
        .collect();
    uids.sort_unstable();

    if uids.is_empty() {
        if folder_name.eq_ignore_ascii_case("INBOX") {
            record_inbox_check(pool, account_email, folder_name, true).await?;
        }
        debug!("No new emails in folder {}", folder_name);
        return Ok(());
    }

    let total_emails = uids.len() as i64;
    info!(
        "Syncing {} emails in folder {} for {}",
        total_emails, folder_name, account_email
    );

    // Set initial sync progress
    if let Err(e) = update_sync_progress(pool, folder_name, account_email, 0, total_emails).await {
        warn!("Failed to write initial sync progress: {}", e);
    }

    // Process in batches of 100
    const BATCH_SIZE: usize = 100;
    let mut max_uid = last_uid_synced;
    let mut emails_synced: i64 = 0;
    let mut complete = true;

    for chunk in uids.chunks(BATCH_SIZE) {
        let emails = client.fetch_emails(chunk).await?;

        // The IMAP fallback can skip an individual message. Keep processing the
        // remaining mail, but don't report an incomplete check as a success.
        complete &= emails.len() == chunk.len();
        for email in &emails {
            if let Err(e) = cache_email(pool, folder_name, email, account_email).await {
                error!("Failed to cache email {}: {}", email.uid, e);
                complete = false;
            } else {
                if email.uid > max_uid {
                    max_uid = email.uid;
                }
            }
        }

        emails_synced += emails.len() as i64;

        // Update sync progress after each batch
        if let Err(e) = update_sync_progress(
            pool,
            folder_name,
            account_email,
            emails_synced,
            total_emails,
        )
        .await
        {
            warn!("Failed to update sync progress: {}", e);
        }

        // Explicitly drop to free memory
        drop(emails);
    }

    // Update sync state
    let success = complete || !folder_name.eq_ignore_ascii_case("INBOX");
    update_sync_state(pool, folder_name, max_uid, account_email, success).await?;

    info!("Synced {} emails in folder {}", uids.len(), folder_name);
    Ok(())
}

/// Detect UIDVALIDITY change (RFC 3501 §2.3.1.1) and flush stale cache.
/// When UIDVALIDITY changes, all previously-cached UIDs are invalid.
pub(super) async fn check_uidvalidity_change(
    pool: &SqlitePool,
    folder_name: &str,
    account_email: &str,
    new_uidvalidity: Option<u32>,
) -> Result<(), Box<dyn std::error::Error>> {
    let new_val = match new_uidvalidity {
        Some(v) => v as i64,
        None => return Ok(()), // Server didn't provide UIDVALIDITY, skip check
    };

    // Read old UIDVALIDITY from DB
    let old_val: Option<i64> =
        sqlx::query_scalar("SELECT uidvalidity FROM folders WHERE name = ? AND account_id = ?")
            .bind(folder_name)
            .bind(account_email)
            .fetch_optional(pool)
            .await?
            .flatten();

    // If old value exists and differs from new, flush the folder cache
    if let Some(old_val) = old_val {
        if old_val != new_val {
            warn!(
                "UIDVALIDITY changed for folder {} ({} -> {}), flushing cached emails",
                folder_name, old_val, new_val
            );

            let folder_id: Option<i64> =
                sqlx::query_scalar("SELECT id FROM folders WHERE name = ? AND account_id = ?")
                    .bind(folder_name)
                    .bind(account_email)
                    .fetch_optional(pool)
                    .await?;

            if let Some(fid) = folder_id {
                // Create forensic archive before flushing
                if let Err(e) = rustymail::forensic::create_forensic_archive(
                    pool,
                    fid,
                    folder_name,
                    account_email,
                    old_val,
                    new_val,
                )
                .await
                {
                    error!(
                        "Failed to create forensic archive for {}: {}",
                        folder_name, e
                    );
                    // Continue with flush even if archive fails
                }

                sqlx::query("DELETE FROM emails WHERE folder_id = ?")
                    .bind(fid)
                    .execute(pool)
                    .await?;

                sqlx::query("DELETE FROM sync_state WHERE folder_id = ?")
                    .bind(fid)
                    .execute(pool)
                    .await?;

                // Mod-sequences restart with the new mailbox: refresh all flags.
                sqlx::query("UPDATE folders SET highest_modseq = NULL WHERE id = ?")
                    .bind(fid)
                    .execute(pool)
                    .await?;

                info!(
                    "Flushed {} folder cache and sync state due to UIDVALIDITY change",
                    folder_name
                );
            }
        }
    }
    Ok(())
}
