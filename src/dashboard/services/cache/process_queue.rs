// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What the Process queue reads from the cache: a folder's mail, and where each
//! sender's earlier mail is filed.

use super::*;
use std::collections::HashMap;

/// A mail of the folder being processed, as the queue needs it.
#[derive(Debug, Clone)]
pub struct InboxMail {
    pub id: i64,
    pub uid: u32,
    pub message_id: Option<String>,
    pub subject: String,
    pub from_name: Option<String>,
    pub from_address: Option<String>,
    pub date: Option<DateTime<Utc>>,
    pub has_attachments: bool,
    pub body_text: Option<String>,
    pub body_html: Option<String>,
    /// The bucket `rustymail-triage` proposed for it, if it has and has not applied it.
    pub triage_bucket: Option<String>,
}

impl CacheService {
    /// The newest `limit` mails of `folder` still to be decided, newest first. A mail
    /// that was decided and left in place is not asked about again.
    pub async fn mail_to_process(
        &self,
        account_id: &str,
        folder: &str,
        limit: i64,
    ) -> Result<Vec<InboxMail>, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let rows = sqlx::query(
            "SELECT e.id, e.uid, e.message_id, e.subject, e.from_name, e.from_address, e.date,
                    e.has_attachments, e.body_text, e.body_html,
                    (SELECT p.bucket FROM triage_proposals p
                      WHERE p.account_id = f.account_id AND p.folder = f.name
                        AND p.uid = e.uid AND p.applied_at IS NULL
                      ORDER BY p.id DESC LIMIT 1) AS triage_bucket
             FROM emails e JOIN folders f ON f.id = e.folder_id
             WHERE f.account_id = ? AND f.name = ?
               AND NOT EXISTS
                   (SELECT 1 FROM mail_decisions d
                     WHERE d.account_id = f.account_id AND d.from_folder = f.name
                       AND d.from_uid = e.uid AND d.message_id IS e.message_id
                       AND d.to_folder IS NULL AND d.undone_at IS NULL)
             ORDER BY COALESCE(e.date, e.internal_date) DESC, e.uid DESC
             LIMIT ?",
        )
        .bind(account_id)
        .bind(folder)
        .bind(limit)
        .fetch_all(pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| InboxMail {
                id: row.get("id"),
                uid: row.get::<i64, _>("uid") as u32,
                message_id: row.get("message_id"),
                subject: row.get::<Option<String>, _>("subject").unwrap_or_default(),
                from_name: row.get("from_name"),
                from_address: row.get("from_address"),
                date: row.get("date"),
                has_attachments: row.get::<i32, _>("has_attachments") != 0,
                body_text: row.get("body_text"),
                body_html: row.get("body_html"),
                triage_bucket: row.get("triage_bucket"),
            })
            .collect())
    }

    /// For every sender with mail in `folder`: the other folders of the account
    /// their mail is in and how many mails each holds, fullest first. Keyed by the
    /// sender's address in lower case.
    pub async fn sender_folders(
        &self,
        account_id: &str,
        folder: &str,
    ) -> Result<HashMap<String, Vec<(String, i64)>>, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let rows = sqlx::query(
            "SELECT lower(e.from_address) AS sender, f.name AS folder, COUNT(*) AS mails
             FROM emails e JOIN folders f ON f.id = e.folder_id
             WHERE f.account_id = ?1 AND f.name <> ?2
               AND lower(e.from_address) IN
                   (SELECT DISTINCT lower(i.from_address)
                      FROM emails i JOIN folders g ON g.id = i.folder_id
                     WHERE g.account_id = ?1 AND g.name = ?2 AND i.from_address IS NOT NULL)
             GROUP BY sender, f.name
             ORDER BY mails DESC, f.name",
        )
        .bind(account_id)
        .bind(folder)
        .fetch_all(pool)
        .await?;
        let mut by_sender: HashMap<String, Vec<(String, i64)>> = HashMap::new();
        for row in rows {
            by_sender
                .entry(row.get("sender"))
                .or_default()
                .push((row.get("folder"), row.get("mails")));
        }
        Ok(by_sender)
    }

    /// The names of the account's folders.
    pub async fn folder_names(&self, account_id: &str) -> Result<Vec<String>, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        Ok(
            sqlx::query_scalar("SELECT name FROM folders WHERE account_id = ? ORDER BY name")
                .bind(account_id)
                .fetch_all(pool)
                .await?,
        )
    }
}
