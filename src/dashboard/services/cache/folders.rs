// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Folder records: loading, finding or creating them, and per-folder statistics.

use super::*;

impl CacheService {
    pub(super) async fn load_folders_to_cache(&self) -> Result<(), CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;

        let folders = sqlx::query_as::<_, (i64, String, Option<String>, Option<String>, Option<i64>, Option<i64>, i32, i32, Option<DateTime<Utc>>)>(
            "SELECT id, name, delimiter, attributes, uidvalidity, uidnext, total_messages, unseen_messages, last_sync FROM folders"
        )
        .fetch_all(pool)
        .await?;

        let mut folder_cache = self.folder_cache.write().await;
        for (
            id,
            name,
            delimiter,
            attributes_json,
            uidvalidity,
            uidnext,
            total_messages,
            unseen_messages,
            last_sync,
        ) in folders
        {
            let attributes: Vec<String> = attributes_json
                .and_then(|json| serde_json::from_str(&json).ok())
                .unwrap_or_default();

            let cached_folder = CachedFolder {
                id,
                name: name.clone(),
                delimiter,
                attributes,
                uidvalidity,
                uidnext,
                total_messages,
                unseen_messages,
                cached_count: 0,
                last_sync,
            };

            folder_cache.put(name, cached_folder);
        }

        Ok(())
    }

    /// Get or create a folder for a specific account
    pub async fn get_or_create_folder_for_account(
        &self,
        name: &str,
        account_id: &str,
    ) -> Result<CachedFolder, CacheError> {
        // Check memory cache first (keyed by account_id:folder_name for multi-account support)
        let cache_key = format!("{}:{}", account_id, name);
        {
            let folder_cache = self.folder_cache.read().await;
            if let Some(folder) = folder_cache.peek(&cache_key) {
                return Ok(folder.clone());
            }
        }

        // Not in cache, check database
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;

        let folder = sqlx::query_as::<_, (i64, String, Option<String>, Option<String>, Option<i64>, Option<i64>, i32, i32, Option<DateTime<Utc>>)>(
            "SELECT id, name, delimiter, attributes, uidvalidity, uidnext, total_messages, unseen_messages, last_sync FROM folders WHERE name = ? AND account_id = ?"
        )
        .bind(name)
        .bind(account_id)
        .fetch_optional(pool)
        .await?;

        if let Some((
            id,
            name_str,
            delimiter,
            attributes_json,
            uidvalidity,
            uidnext,
            total_messages,
            unseen_messages,
            last_sync,
        )) = folder
        {
            let attributes: Vec<String> = attributes_json
                .and_then(|json| serde_json::from_str(&json).ok())
                .unwrap_or_default();

            let cached_folder = CachedFolder {
                id,
                name: name_str.clone(),
                delimiter,
                attributes,
                uidvalidity,
                uidnext,
                total_messages,
                unseen_messages,
                cached_count: 0,
                last_sync,
            };

            // Add to memory cache
            let mut folder_cache = self.folder_cache.write().await;
            folder_cache.put(cache_key.clone(), cached_folder.clone());

            Ok(cached_folder)
        } else {
            // Create new folder in database
            let id = sqlx::query_scalar::<_, i64>(
                "INSERT INTO folders (account_id, name, delimiter, attributes) VALUES (?, ?, NULL, '[]') RETURNING id"
            )
            .bind(account_id)
            .bind(name)
            // fetch_all, not fetch_one: fetch_one returns at the first
            // RETURNING row, before SQLite has committed the insert.
            .fetch_all(pool)
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| CacheError::OperationFailed("folder insert returned no id".into()))?;

            let cached_folder = CachedFolder {
                id,
                name: name.to_string(),
                delimiter: None,
                attributes: Vec::new(),
                uidvalidity: None,
                uidnext: None,
                total_messages: 0,
                unseen_messages: 0,
                cached_count: 0,
                last_sync: None,
            };

            // Add to memory cache
            let mut folder_cache = self.folder_cache.write().await;
            folder_cache.put(cache_key, cached_folder.clone());

            Ok(cached_folder)
        }
    }

    /// Get folder from cache for a specific account
    /// First checks in-memory cache, then falls back to database lookup
    /// Automatically tries "INBOX." prefix if exact match fails (for GoDaddy/hierarchical folder names)
    pub(super) async fn get_folder_from_cache_for_account(
        &self,
        name: &str,
        account_id: &str,
    ) -> Option<CachedFolder> {
        let cache_key = format!("{}:{}", account_id, name);

        // Check in-memory cache first
        {
            let folder_cache = self.folder_cache.read().await;
            if let Some(folder) = folder_cache.peek(&cache_key) {
                return Some(folder.clone());
            }
        }

        // Not in memory cache, check database
        let pool = self.db_pool.as_ref()?;

        // Try exact match first
        let mut folder = sqlx::query_as::<_, (i64, String, Option<String>, Option<String>, Option<i64>, Option<i64>, i32, i32, Option<DateTime<Utc>>)>(
            "SELECT id, name, delimiter, attributes, uidvalidity, uidnext, total_messages, unseen_messages, last_sync FROM folders WHERE name = ? AND account_id = ?"
        )
        .bind(name)
        .bind(account_id)
        .fetch_optional(pool)
        .await
        .ok()?;

        // If not found and doesn't start with "INBOX.", try with "INBOX." prefix
        // This handles cases where user asks for "Sent" but folder is "INBOX.Sent"
        if folder.is_none() && !name.starts_with("INBOX.") {
            let prefixed_name = format!("INBOX.{}", name);
            debug!(
                "Folder '{}' not found, trying with prefix: '{}'",
                name, prefixed_name
            );

            folder = sqlx::query_as::<_, (i64, String, Option<String>, Option<String>, Option<i64>, Option<i64>, i32, i32, Option<DateTime<Utc>>)>(
                "SELECT id, name, delimiter, attributes, uidvalidity, uidnext, total_messages, unseen_messages, last_sync FROM folders WHERE name = ? AND account_id = ?"
            )
            .bind(&prefixed_name)
            .bind(account_id)
            .fetch_optional(pool)
            .await
            .ok()?;
        }

        let (
            id,
            name_str,
            delimiter,
            attributes_json,
            uidvalidity,
            uidnext,
            total_messages,
            unseen_messages,
            last_sync,
        ) = folder?;

        let attributes: Vec<String> = attributes_json
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default();

        let cached_folder = CachedFolder {
            id,
            name: name_str.clone(),
            delimiter,
            attributes,
            uidvalidity,
            uidnext,
            total_messages,
            unseen_messages,
            cached_count: 0,
            last_sync,
        };

        // Add to memory cache for future access
        let mut folder_cache = self.folder_cache.write().await;
        folder_cache.put(cache_key, cached_folder.clone());

        Some(cached_folder)
    }

    /// Get all cached folders for a specific account from the database
    /// Returns folder names with message counts and last sync time
    pub async fn get_all_cached_folders_for_account(
        &self,
        account_id: &str,
    ) -> Result<Vec<CachedFolder>, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;

        let rows = sqlx::query_as::<_, (i64, String, Option<String>, Option<String>, Option<i64>, Option<i64>, i32, i32, i32, Option<DateTime<Utc>>)>(
            "SELECT f.id, f.name, f.delimiter, f.attributes, f.uidvalidity, f.uidnext, f.total_messages, f.unseen_messages, (SELECT COUNT(*) FROM emails e WHERE e.folder_id = f.id) AS cached_count, f.last_sync FROM folders f WHERE f.account_id = ? ORDER BY f.name"
        )
        .bind(account_id)
        .fetch_all(pool)
        .await?;

        let folders: Vec<CachedFolder> = rows
            .into_iter()
            .map(
                |(
                    id,
                    name,
                    delimiter,
                    attributes_json,
                    uidvalidity,
                    uidnext,
                    total_messages,
                    unseen_messages,
                    cached_count,
                    last_sync,
                )| {
                    let attributes: Vec<String> = attributes_json
                        .and_then(|json| serde_json::from_str(&json).ok())
                        .unwrap_or_default();
                    CachedFolder {
                        id,
                        name,
                        delimiter,
                        attributes,
                        uidvalidity,
                        uidnext,
                        total_messages,
                        unseen_messages,
                        cached_count,
                        last_sync,
                    }
                },
            )
            .collect();

        Ok(folders)
    }

    /// Count emails in a folder for a specific account
    pub async fn count_emails_in_folder_for_account(
        &self,
        folder_name: &str,
        account_id: &str,
    ) -> Result<i64, CacheError> {
        let folder = match self
            .get_folder_from_cache_for_account(folder_name, account_id)
            .await
        {
            Some(f) => f,
            None => return Ok(0),
        };

        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;

        let count = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM emails WHERE folder_id = ?")
            .bind(folder.id)
            .fetch_one(pool)
            .await?;

        Ok(count)
    }

    /// Get folder statistics for a specific account
    pub async fn get_folder_stats_for_account(
        &self,
        folder_name: &str,
        account_id: &str,
    ) -> Result<serde_json::Map<String, serde_json::Value>, CacheError> {
        let folder = match self
            .get_folder_from_cache_for_account(folder_name, account_id)
            .await
        {
            Some(f) => f,
            None => {
                let mut stats = serde_json::Map::new();
                stats.insert("error".to_string(), serde_json::json!("Folder not found"));
                return Ok(stats);
            }
        };

        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;

        // Get total count
        let total = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM emails WHERE folder_id = ?")
            .bind(folder.id)
            .fetch_one(pool)
            .await?;

        // Get unread count (emails without \Seen flag)
        let unread = sqlx::query_scalar::<_, i64>(
            r#"SELECT COUNT(*) FROM emails
               WHERE folder_id = ?
               AND flags NOT LIKE '%"Seen"%'"#,
        )
        .bind(folder.id)
        .fetch_one(pool)
        .await?;

        // Get total size
        let total_size = sqlx::query_scalar::<_, Option<i64>>(
            "SELECT SUM(size) FROM emails WHERE folder_id = ?",
        )
        .bind(folder.id)
        .fetch_one(pool)
        .await?
        .unwrap_or(0);

        let mut stats = serde_json::Map::new();
        stats.insert("folder".to_string(), serde_json::json!(folder_name));
        stats.insert("total".to_string(), serde_json::json!(total));
        stats.insert("unread".to_string(), serde_json::json!(unread));
        stats.insert("read".to_string(), serde_json::json!(total - unread));
        stats.insert("size_bytes".to_string(), serde_json::json!(total_size));
        stats.insert(
            "size_mb".to_string(),
            serde_json::json!(total_size as f64 / (1024.0 * 1024.0)),
        );

        Ok(stats)
    }
}
