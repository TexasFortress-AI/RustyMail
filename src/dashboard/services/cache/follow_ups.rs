// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The Waiting-for and Tasks lists, and the folders remembered for senders.

use super::*;
use crate::dashboard::services::process::{CardQualities, FollowUp, FollowUpInput, FollowUpKind};

/// A SELECT of every follow-up column, completed by `$tail`.
macro_rules! select_follow_ups {
    ($tail:literal) => {
        concat!(
            "SELECT id, kind, title, person_name, person_address, due_on, notes, qualities, account_id, \
             message_id, folder, decision_id, todo_task_id, todo_synced_at, todo_done, created_at, done_at \
             FROM follow_ups ",
            $tail
        )
    };
}

/// The mail a follow-up came from.
#[derive(Debug, Clone, Default)]
pub struct FollowUpSource<'a> {
    pub account_id: &'a str,
    pub message_id: Option<&'a str>,
    pub folder: Option<&'a str>,
    pub decision_id: Option<i64>,
}

fn follow_up_from(row: sqlx::sqlite::SqliteRow) -> FollowUp {
    FollowUp {
        id: row.get("id"),
        kind: row.get("kind"),
        title: row.get("title"),
        person_name: row.get("person_name"),
        person_address: row.get("person_address"),
        due_on: row.get("due_on"),
        notes: row.get("notes"),
        qualities: CardQualities::from_stored(row.get::<Option<String>, _>("qualities").as_deref()),
        account_id: row.get("account_id"),
        message_id: row.get("message_id"),
        folder: row.get("folder"),
        decision_id: row.get("decision_id"),
        todo_task_id: row.get("todo_task_id"),
        todo_synced_at: row.get("todo_synced_at"),
        todo_done: row.get("todo_done"),
        created_at: row.get("created_at"),
        done_at: row.get("done_at"),
    }
}

impl CacheService {
    /// Puts an entry on the Waiting-for or the Tasks list and answers its id.
    pub async fn add_follow_up(
        &self,
        kind: FollowUpKind,
        input: &FollowUpInput,
        source: &FollowUpSource<'_>,
    ) -> Result<i64, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        // Kept without blanks, so a name or date of nothing but spaces is not kept
        // and later sent to Todo Tooling, which refuses a blank one.
        let input = input.clone().tidied();
        let result = sqlx::query(
            "INSERT INTO follow_ups (kind, title, person_name, person_address, due_on, notes,
                qualities, account_id, message_id, folder, decision_id, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(kind.as_str())
        .bind(&input.title)
        .bind(&input.person_name)
        .bind(&input.person_address)
        .bind(&input.due_on)
        .bind(&input.notes)
        .bind(input.qualities.stored())
        .bind(source.account_id)
        .bind(source.message_id)
        .bind(source.folder)
        .bind(source.decision_id)
        .bind(Utc::now())
        .execute(pool)
        .await?;
        Ok(result.last_insert_rowid())
    }

    /// One list: what is open first (soonest due first, undated last), then what
    /// is done, most recently done first.
    pub async fn follow_ups(&self, kind: FollowUpKind) -> Result<Vec<FollowUp>, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let rows = sqlx::query(select_follow_ups!(
            "WHERE kind = ? ORDER BY done_at IS NOT NULL, done_at DESC, due_on IS NULL, due_on, id"
        ))
        .bind(kind.as_str())
        .fetch_all(pool)
        .await?;
        Ok(rows.into_iter().map(follow_up_from).collect())
    }

    pub async fn follow_up(&self, id: i64) -> Result<Option<FollowUp>, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let row = sqlx::query(select_follow_ups!("WHERE id = ?"))
            .bind(id)
            .fetch_optional(pool)
            .await?;
        Ok(row.map(follow_up_from))
    }

    /// Ticks an entry off, or with `done` false puts it back on the list. Answers
    /// whether there is such an entry.
    pub async fn set_follow_up_done(&self, id: i64, done: bool) -> Result<bool, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let result = sqlx::query("UPDATE follow_ups SET done_at = ? WHERE id = ?")
            .bind(done.then(Utc::now))
            .bind(id)
            .execute(pool)
            .await?;
        Ok(result.rows_affected() > 0)
    }

    /// The entries that may be out of step with Todo Tooling: open ones without a
    /// card, and ones with a card that are open here or were open there when last
    /// compared.
    pub async fn follow_ups_to_mirror(&self) -> Result<Vec<FollowUp>, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let rows = sqlx::query(select_follow_ups!(
            "WHERE (todo_task_id IS NULL AND done_at IS NULL)
                OR (todo_task_id IS NOT NULL AND (done_at IS NULL OR COALESCE(todo_done, 0) = 0))
             ORDER BY id"
        ))
        .fetch_all(pool)
        .await?;
        Ok(rows.into_iter().map(follow_up_from).collect())
    }

    /// Notes the Todo Tooling card just made for an open entry.
    pub async fn note_mirrored(&self, id: i64, card_id: &str) -> Result<(), CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        sqlx::query(
            "UPDATE follow_ups SET todo_task_id = ?, todo_done = 0, todo_synced_at = ? WHERE id = ?",
        )
        .bind(card_id)
        .bind(Utc::now())
        .bind(id)
        .execute(pool)
        .await?;
        Ok(())
    }

    /// Takes over what an entry and its card were brought to: the title, the date,
    /// and whether both are done.
    pub async fn apply_card(
        &self,
        id: i64,
        title: &str,
        due_on: Option<&str>,
        done: bool,
    ) -> Result<(), CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let now = Utc::now();
        sqlx::query(
            "UPDATE follow_ups SET title = ?, due_on = ?,
                done_at = CASE WHEN ? THEN COALESCE(done_at, ?) ELSE NULL END,
                todo_done = ?, todo_synced_at = ?
             WHERE id = ?",
        )
        .bind(title)
        .bind(due_on)
        .bind(done)
        .bind(now)
        .bind(done)
        .bind(now)
        .bind(id)
        .execute(pool)
        .await?;
        Ok(())
    }

    /// The Todo Tooling cards of the entries a decision put on the lists.
    pub async fn cards_of_decision(&self, decision_id: i64) -> Result<Vec<String>, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let rows = sqlx::query(
            "SELECT todo_task_id FROM follow_ups WHERE decision_id = ? AND todo_task_id IS NOT NULL",
        )
        .bind(decision_id)
        .fetch_all(pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| row.get("todo_task_id"))
            .collect())
    }

    /// Remembers `folder` as where `sender`'s mail goes, replacing what was remembered.
    pub async fn remember_folder(
        &self,
        account_id: &str,
        sender: &str,
        folder: &str,
    ) -> Result<(), CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        sqlx::query(
            "INSERT INTO folder_habits (account_id, sender_address, folder, updated_at)
             VALUES (?, lower(?), ?, ?)
             ON CONFLICT(account_id, sender_address)
             DO UPDATE SET folder = excluded.folder, updated_at = excluded.updated_at",
        )
        .bind(account_id)
        .bind(sender)
        .bind(folder)
        .bind(Utc::now())
        .execute(pool)
        .await?;
        Ok(())
    }

    /// Forgets the folder remembered for `sender`. Answers whether one was.
    pub async fn forget_folder(&self, account_id: &str, sender: &str) -> Result<bool, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let result = sqlx::query(
            "DELETE FROM folder_habits WHERE account_id = ? AND sender_address = lower(?)",
        )
        .bind(account_id)
        .bind(sender)
        .execute(pool)
        .await?;
        Ok(result.rows_affected() > 0)
    }

    /// The folders remembered for the account's senders, by address in lower case.
    pub async fn remembered_folders(
        &self,
        account_id: &str,
    ) -> Result<std::collections::HashMap<String, String>, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let rows =
            sqlx::query("SELECT sender_address, folder FROM folder_habits WHERE account_id = ?")
                .bind(account_id)
                .fetch_all(pool)
                .await?;
        Ok(rows
            .into_iter()
            .map(|row| (row.get("sender_address"), row.get("folder")))
            .collect())
    }
}
