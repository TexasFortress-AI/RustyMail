// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! How much mail the cache holds: the emails stored for a folder and for its account,
//! and the files the cache database occupies on disk.

use super::*;
use std::path::PathBuf;

/// Emails the cache holds for one folder, and for the whole account it belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoredEmailCounts {
    pub folder_emails: i64,
    pub account_emails: i64,
}

/// SQLite keeps recent writes beside the database in these two files until a checkpoint.
const DATABASE_SIDE_FILE_SUFFIXES: [&str; 2] = ["-wal", "-shm"];

impl CacheService {
    /// Counts the stored emails of `folder_name` and of every folder of `account_id`.
    /// A folder the cache has never seen holds none.
    pub async fn count_stored_emails(
        &self,
        folder_name: &str,
        account_id: &str,
    ) -> Result<StoredEmailCounts, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;

        let folder_emails = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM emails e JOIN folders f ON f.id = e.folder_id
             WHERE f.account_id = ? AND f.name = ?",
        )
        .bind(account_id)
        .bind(folder_name)
        .fetch_one(pool)
        .await?;

        let account_emails = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM emails e JOIN folders f ON f.id = e.folder_id
             WHERE f.account_id = ?",
        )
        .bind(account_id)
        .fetch_one(pool)
        .await?;

        Ok(StoredEmailCounts {
            folder_emails,
            account_emails,
        })
    }

    /// The cache database and the files SQLite keeps beside it. Empty for an
    /// in-memory database. A listed file need not exist at this moment.
    pub fn database_files(&self) -> Vec<PathBuf> {
        let Some(db_path) = on_disk_database_path(&self.config.database_url) else {
            return Vec::new();
        };
        let mut files = vec![PathBuf::from(db_path)];
        files.extend(
            DATABASE_SIDE_FILE_SUFFIXES
                .iter()
                .map(|suffix| PathBuf::from(format!("{db_path}{suffix}"))),
        );
        files
    }
}
