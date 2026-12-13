// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The mail behind an entry of the Waiting-for or the Tasks list.

use super::*;
use crate::dashboard::services::process::FollowUp;
use serde::Serialize;

/// Where the mail an entry came from is now, in this computer's copy of the
/// mailbox, and enough of it to name it.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct EntryMail {
    pub folder: String,
    pub uid: u32,
    pub subject: Option<String>,
    pub from_name: Option<String>,
    pub from_address: Option<String>,
    pub date: Option<DateTime<Utc>>,
}

impl CacheService {
    /// The mail `entry` came from, found by its Message-ID wherever it is filed
    /// now. When it is in more than one folder, the folder the entry noted comes
    /// first. None when the entry names no mail or the mail is not in the copy.
    pub async fn mail_of_follow_up(
        &self,
        entry: &FollowUp,
    ) -> Result<Option<EntryMail>, CacheError> {
        let Some(message_id) = &entry.message_id else {
            return Ok(None);
        };
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let row = sqlx::query(
            "SELECT f.name AS folder, e.uid, e.subject, e.from_name, e.from_address, e.date
             FROM emails e JOIN folders f ON e.folder_id = f.id
             WHERE e.message_id = ? AND f.account_id = ?
             ORDER BY f.name = ? DESC, e.uid DESC LIMIT 1",
        )
        .bind(message_id)
        .bind(&entry.account_id)
        .bind(entry.folder.as_deref().unwrap_or_default())
        .fetch_optional(pool)
        .await?;
        Ok(row.map(|row| EntryMail {
            folder: row.get("folder"),
            uid: row.get::<i64, _>("uid") as u32,
            subject: row.get("subject"),
            from_name: row.get("from_name"),
            from_address: row.get("from_address"),
            date: row.get("date"),
        }))
    }
}
