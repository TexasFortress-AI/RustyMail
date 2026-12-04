// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The cache's sync bookkeeping: last UID, progress, folder metadata and IDs.

use super::*;

/// Get the last synced UID for a folder
pub(super) async fn get_last_uid(
    pool: &SqlitePool,
    folder_name: &str,
    account_id: &str,
) -> Result<u32, sqlx::Error> {
    // First get folder_id
    let folder_id: Option<i64> =
        sqlx::query_scalar("SELECT id FROM folders WHERE name = ? AND account_id = ?")
            .bind(folder_name)
            .bind(account_id)
            .fetch_optional(pool)
            .await?;

    let folder_id = match folder_id {
        Some(id) => id,
        None => return Ok(0), // Folder doesn't exist yet, start from 0
    };

    let result: Option<i64> =
        sqlx::query_scalar("SELECT last_uid_synced FROM sync_state WHERE folder_id = ?")
            .bind(folder_id)
            .fetch_optional(pool)
            .await?;

    Ok(result.unwrap_or(0) as u32)
}

/// Update sync progress (called during batch processing)
pub(super) async fn update_sync_progress(
    pool: &SqlitePool,
    folder_name: &str,
    account_id: &str,
    emails_synced: i64,
    emails_total: i64,
) -> Result<(), sqlx::Error> {
    let folder_id = get_or_create_folder_id(pool, folder_name, account_id).await?;

    sqlx::query(
        r#"
        INSERT INTO sync_state (folder_id, sync_status, emails_synced, emails_total, updated_at)
        VALUES (?, 'Syncing', ?, ?, datetime('now'))
        ON CONFLICT(folder_id) DO UPDATE SET
            sync_status = 'Syncing',
            emails_synced = excluded.emails_synced,
            emails_total = excluded.emails_total,
            updated_at = datetime('now')
        "#,
    )
    .bind(folder_id)
    .bind(emails_synced)
    .bind(emails_total)
    .execute(pool)
    .await?;
    Ok(())
}

/// Update folder metadata from IMAP SELECT response (EXISTS, UIDVALIDITY, UIDNEXT, unseen)
pub(super) async fn update_folder_metadata(
    pool: &SqlitePool,
    folder_name: &str,
    account_id: &str,
    mailbox_info: &rustymail::imap::types::MailboxInfo,
) -> Result<(), sqlx::Error> {
    let folder_id = get_or_create_folder_id(pool, folder_name, account_id).await?;

    sqlx::query(
        r#"
        UPDATE folders SET
            total_messages = ?,
            unseen_messages = ?,
            uidvalidity = ?,
            uidnext = ?,
            last_sync = datetime('now')
        WHERE id = ?
        "#,
    )
    .bind(mailbox_info.exists as i64)
    .bind(mailbox_info.unseen.map(|u| u as i64))
    .bind(mailbox_info.uid_validity.map(|v| v as i64))
    .bind(mailbox_info.uid_next.map(|n| n as i64))
    .bind(folder_id)
    .execute(pool)
    .await?;

    debug!(
        "Updated folder metadata for {}: exists={}, uidvalidity={:?}, uidnext={:?}",
        folder_name, mailbox_info.exists, mailbox_info.uid_validity, mailbox_info.uid_next
    );
    Ok(())
}

/// Update sync state with new last UID (resets progress to 0)
pub(super) async fn update_sync_state(
    pool: &SqlitePool,
    folder_name: &str,
    last_uid: u32,
    account_id: &str,
) -> Result<(), sqlx::Error> {
    // Get folder_id first
    let folder_id = get_or_create_folder_id(pool, folder_name, account_id).await?;

    sqlx::query(
        r#"
        INSERT INTO sync_state (folder_id, last_uid_synced, sync_status, emails_synced, emails_total, last_incremental_sync, updated_at)
        VALUES (?, ?, 'Idle', 0, 0, datetime('now'), datetime('now'))
        ON CONFLICT(folder_id) DO UPDATE SET
            last_uid_synced = excluded.last_uid_synced,
            sync_status = 'Idle',
            emails_synced = 0,
            emails_total = 0,
            last_incremental_sync = datetime('now'),
            updated_at = datetime('now')
        "#
    )
    .bind(folder_id)
    .bind(last_uid as i64)
    .execute(pool)
    .await?;
    Ok(())
}

/// Get or create a folder_id for the given folder_name and account_id
pub(super) async fn get_or_create_folder_id(
    pool: &SqlitePool,
    folder_name: &str,
    account_id: &str,
) -> Result<i64, sqlx::Error> {
    // First try to get existing folder
    let existing: Option<i64> =
        sqlx::query_scalar("SELECT id FROM folders WHERE name = ? AND account_id = ?")
            .bind(folder_name)
            .bind(account_id)
            .fetch_optional(pool)
            .await?;

    if let Some(id) = existing {
        return Ok(id);
    }

    // Create the folder
    sqlx::query(
        "INSERT INTO folders (name, account_id, created_at) VALUES (?, ?, datetime('now'))",
    )
    .bind(folder_name)
    .bind(account_id)
    .execute(pool)
    .await?;

    // Get the new ID
    let id: i64 = sqlx::query_scalar("SELECT id FROM folders WHERE name = ? AND account_id = ?")
        .bind(folder_name)
        .bind(account_id)
        .fetch_one(pool)
        .await?;

    Ok(id)
}
