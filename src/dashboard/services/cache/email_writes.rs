// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Writing cached emails: storing a message, its flags, and removing messages.

use super::*;

impl CacheService {
    pub async fn cache_email(
        &self,
        folder_name: &str,
        email: &Email,
        account_id: &str,
    ) -> Result<(), CacheError> {
        let folder = self
            .get_or_create_folder_for_account(folder_name, account_id)
            .await?;
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;

        let record = EmailRecord::from_email(email);
        let email_id = record.save(pool, folder.id, email, account_id).await?;

        let cached_email = CachedEmail {
            id: email_id,
            folder_id: folder.id,
            uid: email.uid,
            message_id: record.message_id,
            subject: record.subject,
            from_address: record.from_address,
            from_name: record.from_name,
            to_addresses: record.to_addresses,
            cc_addresses: record.cc_addresses,
            date: record.date,
            internal_date: email.internal_date,
            size: email.body.as_ref().map(|b| b.len() as i64),
            flags: email.flags.clone(),
            body_text: email.text_body.clone(),
            body_html: email.html_body.clone(),
            cached_at: Utc::now(),
            has_attachments: !email.attachments.is_empty(),
            in_reply_to: record.in_reply_to,
            references_header: record.references_header,
            attachment_parts: record.attachment_parts,
        };

        // Add to memory cache with account_id to prevent cross-account data leakage
        let cache_key = format!("{}:{}:{}", account_id, folder_name, email.uid);
        let mut memory_cache = self.memory_cache.write().await;
        memory_cache.put(cache_key, cached_email);

        debug!(
            "Cached email {} in folder {} for account {}",
            email.uid, folder_name, account_id
        );
        Ok(())
    }

    /// Update only the flags for an existing cached email (lightweight flag resync).
    pub async fn update_email_flags(
        &self,
        folder_name: &str,
        uid: u32,
        flags: &[String],
        account_id: &str,
    ) -> Result<(), CacheError> {
        let folder = self
            .get_or_create_folder_for_account(folder_name, account_id)
            .await?;
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let deduped: Vec<&str> = flags
            .iter()
            .map(|s| s.as_str())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let flags_json = serde_json::to_string(&deduped).unwrap_or_else(|_| "[]".to_string());

        sqlx::query("UPDATE emails SET flags = ?, updated_at = CURRENT_TIMESTAMP WHERE folder_id = ? AND uid = ?")
            .bind(&flags_json)
            .bind(folder.id)
            .bind(uid as i64)
            .execute(pool)
            .await?;

        // Invalidate memory cache entry
        let cache_key = format!("{}:{}:{}", account_id, folder_name, uid);
        let mut memory_cache = self.memory_cache.write().await;
        memory_cache.pop(&cache_key);

        Ok(())
    }

    /// Delete specific emails from cache by UIDs
    pub async fn delete_emails_by_uids(
        &self,
        folder_name: &str,
        uids: &[u32],
        account_id: &str,
    ) -> Result<(), CacheError> {
        let folder = match self
            .get_folder_from_cache_for_account(folder_name, account_id)
            .await
        {
            Some(f) => f,
            None => return Ok(()),
        };

        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;

        // Delete emails from database
        for uid in uids {
            sqlx::query("DELETE FROM emails WHERE folder_id = ? AND uid = ?")
                .bind(folder.id)
                .bind(*uid as i64)
                .execute(pool)
                .await?;

            // Remove from memory cache
            let cache_key = format!("{}:{}:{}", account_id, folder_name, uid);
            let mut memory_cache = self.memory_cache.write().await;
            memory_cache.pop(&cache_key);
        }

        info!(
            "Deleted {} email(s) from cache for folder {}",
            uids.len(),
            folder_name
        );
        Ok(())
    }

    pub async fn clear_folder_cache(
        &self,
        folder_name: &str,
        account_id: &str,
    ) -> Result<(), CacheError> {
        let folder = match self
            .get_folder_from_cache_for_account(folder_name, account_id)
            .await
        {
            Some(f) => f,
            None => return Ok(()),
        };

        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;

        // Delete all emails in the folder
        sqlx::query("DELETE FROM emails WHERE folder_id = ?")
            .bind(folder.id)
            .execute(pool)
            .await?;

        // Clear memory cache entries for this folder
        let mut memory_cache = self.memory_cache.write().await;
        let keys_to_remove: Vec<String> = memory_cache
            .iter()
            .filter_map(|(k, _)| {
                if k.starts_with(&format!("{}:", folder_name)) {
                    Some(k.clone())
                } else {
                    None
                }
            })
            .collect();

        for key in keys_to_remove {
            memory_cache.pop(&key);
        }

        info!("Cleared cache for folder {}", folder_name);
        Ok(())
    }
}
