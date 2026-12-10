// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The log of what the owner decided for each mail. It is what an undo reads.

use super::*;
use crate::dashboard::services::process::Decision;

/// A SELECT of every decision column, completed by `$tail`.
macro_rules! select_decisions {
    ($tail:literal) => {
        concat!(
            "SELECT id, account_id, message_id, subject, from_address, from_name, outcome, \
             from_folder, from_uid, to_folder, batch_id, decided_at, undone_at \
             FROM mail_decisions ",
            $tail
        )
    };
}

/// A decision about to be logged.
#[derive(Debug, Clone)]
pub struct NewDecision<'a> {
    pub account_id: &'a str,
    pub message_id: Option<&'a str>,
    pub subject: &'a str,
    pub from_address: Option<&'a str>,
    pub from_name: Option<&'a str>,
    pub outcome: &'a str,
    pub from_folder: &'a str,
    pub from_uid: u32,
    pub to_folder: Option<&'a str>,
    pub batch_id: Option<&'a str>,
}

fn decision_from(row: sqlx::sqlite::SqliteRow) -> Decision {
    Decision {
        id: row.get("id"),
        account_id: row.get("account_id"),
        message_id: row.get("message_id"),
        subject: row.get("subject"),
        from_address: row.get("from_address"),
        from_name: row.get("from_name"),
        outcome: row.get("outcome"),
        from_folder: row.get("from_folder"),
        from_uid: row.get::<i64, _>("from_uid") as u32,
        to_folder: row.get("to_folder"),
        batch_id: row.get("batch_id"),
        decided_at: row.get("decided_at"),
        undone_at: row.get("undone_at"),
    }
}

impl CacheService {
    /// Logs a decision and answers its id.
    pub async fn record_decision(&self, decision: &NewDecision<'_>) -> Result<i64, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let result = sqlx::query(
            "INSERT INTO mail_decisions (account_id, message_id, subject, from_address, from_name,
                outcome, from_folder, from_uid, to_folder, batch_id, decided_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(decision.account_id)
        .bind(decision.message_id)
        .bind(decision.subject)
        .bind(decision.from_address)
        .bind(decision.from_name)
        .bind(decision.outcome)
        .bind(decision.from_folder)
        .bind(decision.from_uid as i64)
        .bind(decision.to_folder)
        .bind(decision.batch_id)
        .bind(Utc::now())
        .execute(pool)
        .await?;
        Ok(result.last_insert_rowid())
    }

    pub async fn decision(&self, id: i64) -> Result<Option<Decision>, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let row = sqlx::query(select_decisions!("WHERE id = ?"))
            .bind(id)
            .fetch_optional(pool)
            .await?;
        Ok(row.map(decision_from))
    }

    /// The decisions of one approved batch that have not been undone.
    pub async fn batch_decisions(&self, batch_id: &str) -> Result<Vec<Decision>, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let rows = sqlx::query(select_decisions!(
            "WHERE batch_id = ? AND undone_at IS NULL ORDER BY id"
        ))
        .bind(batch_id)
        .fetch_all(pool)
        .await?;
        Ok(rows.into_iter().map(decision_from).collect())
    }

    /// The account's newest decisions, newest first, undone ones included.
    pub async fn recent_decisions(
        &self,
        account_id: &str,
        limit: i64,
    ) -> Result<Vec<Decision>, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let rows = sqlx::query(select_decisions!(
            "WHERE account_id = ? ORDER BY id DESC LIMIT ?"
        ))
        .bind(account_id)
        .bind(limit)
        .fetch_all(pool)
        .await?;
        Ok(rows.into_iter().map(decision_from).collect())
    }

    /// Marks a decision undone and takes what it left on the lists with it.
    pub async fn mark_decision_undone(&self, id: i64) -> Result<(), CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let mut tx = pool.begin().await?;
        sqlx::query("UPDATE mail_decisions SET undone_at = ? WHERE id = ? AND undone_at IS NULL")
            .bind(Utc::now())
            .bind(id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM follow_ups WHERE decision_id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }
}
