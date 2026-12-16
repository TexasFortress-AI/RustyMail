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
    success: bool,
) -> Result<(), sqlx::Error> {
    // Get folder_id first
    let folder_id = get_or_create_folder_id(pool, folder_name, account_id).await?;

    sqlx::query(
        r#"
        INSERT INTO sync_state (folder_id, last_uid_synced, sync_status, emails_synced, emails_total, last_incremental_sync, updated_at)
        VALUES (?1, ?2, ?3, 0, 0, CASE WHEN ?3='Idle' THEN CURRENT_TIMESTAMP END, CURRENT_TIMESTAMP)
        ON CONFLICT(folder_id) DO UPDATE SET
            last_uid_synced = excluded.last_uid_synced,
            sync_status = excluded.sync_status,
            emails_synced = 0,
            emails_total = 0,
            last_incremental_sync = COALESCE(excluded.last_incremental_sync, sync_state.last_incremental_sync),
            updated_at = datetime('now')
        "#
    )
    .bind(folder_id)
    .bind(last_uid as i64)
    .bind(if success { "Idle" } else { "Error" })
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

/// A quiet Inbox check is still a completed check. Never move the UID cursor here,
/// including when a forced refresh was requested or a download failed.
pub(super) async fn record_inbox_check(
    pool: &SqlitePool,
    account: &str,
    folder: &str,
    success: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"INSERT INTO sync_state (folder_id, last_uid_synced, sync_status, last_incremental_sync)
           SELECT id, 0, ?1, CASE WHEN ?1='Idle' THEN CURRENT_TIMESTAMP END
           FROM folders WHERE account_id = ?2 AND name = ?3
           ON CONFLICT(folder_id) DO UPDATE SET
             sync_status = excluded.sync_status,
             last_incremental_sync = COALESCE(excluded.last_incremental_sync, sync_state.last_incremental_sync),
             emails_synced = 0, emails_total = 0, updated_at = CURRENT_TIMESTAMP"#,
    )
    .bind(if success { "Idle" } else { "Error" })
    .bind(account)
    .bind(folder)
    .execute(pool)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn inbox_activity_quiet_checks_and_failures_preserve_cursor() {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&db).await.unwrap();
        sqlx::query(
            "INSERT INTO accounts(email_address, display_name, imap_host,imap_user,imap_pass)
            VALUES('a','a','example.test','a','')",
        )
        .execute(&db)
        .await
        .unwrap();
        get_or_create_folder_id(&db, "INBOX", "a").await.unwrap();
        record_inbox_check(&db, "a", "INBOX", true).await.unwrap();
        let read = || {
            sqlx::query_as::<_, (i64, String, Option<String>)>(
                "SELECT last_uid_synced,sync_status,last_incremental_sync FROM sync_state",
            )
            .fetch_one(&db)
        };
        let first = read().await.unwrap();
        assert!(first.2.is_some());
        sqlx::query("UPDATE sync_state SET last_uid_synced=42,last_incremental_sync='2020-01-01'")
            .execute(&db)
            .await
            .unwrap();
        record_inbox_check(&db, "a", "INBOX", false).await.unwrap();
        assert_eq!(
            read().await.unwrap(),
            (42, "Error".into(), Some("2020-01-01".into()))
        );
        record_inbox_check(&db, "a", "INBOX", true).await.unwrap();
        let (uid, status, checked) = read().await.unwrap();
        assert_eq!((uid, status), (42, "Idle".into()));
        assert!(checked.is_some());
        assert_ne!(checked.as_deref(), Some("2020-01-01"));
        update_sync_state(&db, "INBOX", 45, "a", false)
            .await
            .unwrap();
        assert_eq!(read().await.unwrap(), (45, "Error".into(), checked));
        update_sync_state(&db, "INBOX", 46, "a", true)
            .await
            .unwrap();
        assert_eq!(read().await.unwrap().1, "Idle");
    }
}
