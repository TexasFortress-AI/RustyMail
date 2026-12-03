// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Per-folder sync progress and overall cache statistics.

use super::*;

impl CacheService {
    pub async fn update_sync_state(
        &self,
        folder_name: &str,
        last_uid: u32,
        status: SyncStatus,
        account_id: &str,
    ) -> Result<(), CacheError> {
        let folder = self
            .get_or_create_folder_for_account(folder_name, account_id)
            .await?;
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;

        let status_str = match status {
            SyncStatus::Idle => "idle",
            SyncStatus::Syncing => "syncing",
            SyncStatus::Error => "error",
        };

        sqlx::query(
            r#"
            INSERT INTO sync_state (folder_id, last_uid_synced, sync_status, last_incremental_sync)
            VALUES (?, ?, ?, CURRENT_TIMESTAMP)
            ON CONFLICT(folder_id) DO UPDATE SET
                last_uid_synced = excluded.last_uid_synced,
                sync_status = excluded.sync_status,
                last_incremental_sync = CURRENT_TIMESTAMP,
                updated_at = CURRENT_TIMESTAMP
            "#,
        )
        .bind(folder.id)
        .bind(last_uid as i64)
        .bind(status_str)
        .execute(pool)
        .await?;

        Ok(())
    }

    pub async fn get_sync_state(
        &self,
        folder_name: &str,
        account_id: &str,
    ) -> Result<Option<SyncState>, CacheError> {
        let folder = match self
            .get_folder_from_cache_for_account(folder_name, account_id)
            .await
        {
            Some(f) => f,
            None => return Ok(None),
        };

        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;

        let state = sqlx::query_as::<_, (i64, Option<i64>, Option<DateTime<Utc>>, Option<DateTime<Utc>>, String, Option<String>, Option<i32>, Option<i32>)>(
            "SELECT folder_id, last_uid_synced, last_full_sync, last_incremental_sync, sync_status, error_message, emails_synced, emails_total
             FROM sync_state WHERE folder_id = ?"
        )
        .bind(folder.id)
        .fetch_optional(pool)
        .await?;

        if let Some((
            folder_id,
            last_uid,
            last_full,
            last_inc,
            status_str,
            error_msg,
            synced,
            total,
        )) = state
        {
            let sync_status = match status_str.as_str() {
                "syncing" | "Syncing" => SyncStatus::Syncing,
                "error" => SyncStatus::Error,
                _ => SyncStatus::Idle,
            };

            Ok(Some(SyncState {
                folder_id,
                last_uid_synced: last_uid.map(|u| u as u32),
                last_full_sync: last_full,
                last_incremental_sync: last_inc,
                sync_status,
                error_message: error_msg,
                emails_synced: synced.unwrap_or(0),
                emails_total: total.unwrap_or(0),
            }))
        } else {
            Ok(None)
        }
    }

    pub async fn get_cache_stats(&self) -> Result<HashMap<String, serde_json::Value>, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;

        let total_emails = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM emails")
            .fetch_one(pool)
            .await?;

        let total_folders = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM folders")
            .fetch_one(pool)
            .await?;

        let cache_size = sqlx::query_scalar::<_, i64>(
            "SELECT SUM(LENGTH(body_text) + LENGTH(body_html) + LENGTH(headers)) FROM emails",
        )
        .fetch_optional(pool)
        .await?
        .unwrap_or(0);

        let memory_cache = self.memory_cache.read().await;
        let memory_cache_size = memory_cache.len();

        let mut stats = HashMap::new();
        stats.insert("total_emails".to_string(), serde_json::json!(total_emails));
        stats.insert(
            "total_folders".to_string(),
            serde_json::json!(total_folders),
        );
        stats.insert(
            "cache_size_bytes".to_string(),
            serde_json::json!(cache_size),
        );
        stats.insert(
            "cache_size_mb".to_string(),
            serde_json::json!(cache_size / (1024 * 1024)),
        );
        stats.insert(
            "memory_cache_items".to_string(),
            serde_json::json!(memory_cache_size),
        );
        stats.insert(
            "max_memory_items".to_string(),
            serde_json::json!(self.config.max_memory_items),
        );

        Ok(stats)
    }
}
