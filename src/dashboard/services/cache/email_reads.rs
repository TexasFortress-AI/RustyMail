// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Reading cached emails: by UID, by page and by flag.

use super::*;

impl CacheService {
    /// Get all cached UIDs for a folder (used for flag resync).
    pub async fn get_cached_uids(
        &self,
        folder_name: &str,
        account_id: &str,
    ) -> Result<Vec<u32>, CacheError> {
        let folder = match self
            .get_folder_from_cache_for_account(folder_name, account_id)
            .await
        {
            Some(f) => f,
            None => return Ok(Vec::new()),
        };
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let rows = sqlx::query_scalar::<_, i64>("SELECT uid FROM emails WHERE folder_id = ?")
            .bind(folder.id)
            .fetch_all(pool)
            .await?;
        Ok(rows.into_iter().map(|uid| uid as u32).collect())
    }

    pub async fn get_cached_email(
        &self,
        folder_name: &str,
        uid: u32,
        account_id: &str,
    ) -> Result<Option<CachedEmail>, CacheError> {
        // Check memory cache first
        let cache_key = format!("{}:{}:{}", account_id, folder_name, uid);
        {
            let mut memory_cache = self.memory_cache.write().await;
            if let Some(email) = memory_cache.get(&cache_key) {
                debug!(
                    "Email {} found in memory cache for account {}",
                    uid, account_id
                );
                return Ok(Some(email.clone()));
            }
        }

        // Not in memory, check database
        let folder = match self
            .get_folder_from_cache_for_account(folder_name, account_id)
            .await
        {
            Some(f) => f,
            None => return Ok(None),
        };

        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;

        let row = sqlx::query(
            r#"
            SELECT id, folder_id, uid, message_id, subject, from_address, from_name,
                   to_addresses, cc_addresses, date, internal_date, size,
                   flags, body_text, body_html, cached_at, has_attachments,
                   in_reply_to, references_header, attachment_parts
            FROM emails
            WHERE folder_id = ? AND uid = ?
            "#,
        )
        .bind(folder.id)
        .bind(uid as i64)
        .fetch_optional(pool)
        .await?;

        if let Some(row) = row {
            let to_json: String = row.get("to_addresses");
            let cc_json: String = row.get("cc_addresses");
            let flags_json: String = row.get("flags");

            let cached_email = CachedEmail {
                id: row.get("id"),
                folder_id: row.get("folder_id"),
                uid: row.get::<i64, _>("uid") as u32,
                message_id: row.get("message_id"),
                subject: row.get("subject"),
                from_address: row.get("from_address"),
                from_name: row.get("from_name"),
                to_addresses: serde_json::from_str(&to_json).unwrap_or_default(),
                cc_addresses: serde_json::from_str(&cc_json).unwrap_or_default(),
                date: row.get("date"),
                internal_date: row.get("internal_date"),
                size: row.get("size"),
                flags: serde_json::from_str(&flags_json).unwrap_or_default(),
                body_text: row.get("body_text"),
                body_html: row.get("body_html"),
                cached_at: row.get("cached_at"),
                has_attachments: row.get::<i32, _>("has_attachments") != 0,
                in_reply_to: row.get("in_reply_to"),
                references_header: row.get("references_header"),
                attachment_parts: row.get("attachment_parts"),
            };

            // Add to memory cache for future access
            let mut memory_cache = self.memory_cache.write().await;
            memory_cache.put(cache_key, cached_email.clone());

            debug!("Email {} loaded from database cache", uid);
            Ok(Some(cached_email))
        } else {
            Ok(None)
        }
    }

    /// Get cached emails with pagination support for a specific account
    pub async fn get_cached_emails_for_account(
        &self,
        folder_name: &str,
        account_id: &str,
        limit: usize,
        offset: usize,
        preview_mode: bool,
    ) -> Result<Vec<CachedEmail>, CacheError> {
        // Get folder from cache or database (don't create if it doesn't exist)
        let folder = match self
            .get_or_create_folder_for_account(folder_name, account_id)
            .await
        {
            Ok(f) => f,
            Err(_) => return Ok(Vec::new()), // Folder doesn't exist, return empty list
        };

        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;

        // When in preview mode, truncate body text/html to 200 characters to save tokens
        let query = if preview_mode {
            r#"
            SELECT id, folder_id, uid, message_id, subject, from_address, from_name,
                   to_addresses, cc_addresses, date, internal_date, size,
                   flags,
                   CASE WHEN body_text IS NOT NULL THEN SUBSTR(body_text, 1, 200) || '...' ELSE NULL END as body_text,
                   CASE WHEN body_html IS NOT NULL THEN SUBSTR(body_html, 1, 200) || '...' ELSE NULL END as body_html,
                   cached_at, has_attachments, in_reply_to, references_header, attachment_parts
            FROM emails
            WHERE folder_id = ?
            ORDER BY COALESCE(date, internal_date) DESC
            LIMIT ? OFFSET ?
            "#
        } else {
            r#"
            SELECT id, folder_id, uid, message_id, subject, from_address, from_name,
                   to_addresses, cc_addresses, date, internal_date, size,
                   flags, body_text, body_html, cached_at, has_attachments,
                   in_reply_to, references_header, attachment_parts
            FROM emails
            WHERE folder_id = ?
            ORDER BY COALESCE(date, internal_date) DESC
            LIMIT ? OFFSET ?
            "#
        };

        let rows = sqlx::query(query)
            .bind(folder.id)
            .bind(limit as i64)
            .bind(offset as i64)
            .fetch_all(pool)
            .await?;

        let mut cached_emails = Vec::new();
        for row in rows {
            let id: i64 = row.get("id");
            let folder_id: i64 = row.get("folder_id");
            let uid: i64 = row.get("uid");
            let message_id: Option<String> = row.get("message_id");
            let subject: Option<String> = row.get("subject");
            let from_address: Option<String> = row.get("from_address");
            let from_name: Option<String> = row.get("from_name");
            let to_addresses: String = row.get("to_addresses");
            let cc_addresses: String = row.get("cc_addresses");
            let date: Option<DateTime<Utc>> = row.get("date");
            let internal_date: Option<DateTime<Utc>> = row.get("internal_date");
            let size: Option<i64> = row.get("size");
            let flags: String = row.get("flags");
            let body_text: Option<String> = row.get("body_text");
            let body_html: Option<String> = row.get("body_html");
            let cached_at: DateTime<Utc> = row.get("cached_at");
            let has_attachments_i32: i32 = row.get("has_attachments");

            let to_addrs: Vec<String> = serde_json::from_str(&to_addresses).unwrap_or_default();
            let cc_addrs: Vec<String> = serde_json::from_str(&cc_addresses).unwrap_or_default();
            let flag_list: Vec<String> = serde_json::from_str(&flags).unwrap_or_default();

            cached_emails.push(CachedEmail {
                id,
                folder_id,
                uid: uid as u32,
                message_id,
                subject,
                from_address,
                from_name,
                to_addresses: to_addrs,
                cc_addresses: cc_addrs,
                date,
                internal_date,
                size,
                flags: flag_list,
                body_text,
                body_html,
                cached_at,
                has_attachments: has_attachments_i32 != 0,
                in_reply_to: row.get("in_reply_to"),
                references_header: row.get("references_header"),
                attachment_parts: row.get("attachment_parts"),
            });
        }

        Ok(cached_emails)
    }

    /// Get cached emails filtered by flags for a specific account.
    /// `flags_include`: email must contain ALL of these flags (e.g., ["Seen"])
    /// `flags_exclude`: email must NOT contain ANY of these flags (e.g., ["Seen"] for unread)
    pub async fn get_cached_emails_by_flags(
        &self,
        folder_name: &str,
        account_id: &str,
        flags_include: &[String],
        flags_exclude: &[String],
        limit: usize,
        offset: usize,
    ) -> Result<Vec<CachedEmail>, CacheError> {
        let folder = match self
            .get_or_create_folder_for_account(folder_name, account_id)
            .await
        {
            Ok(f) => f,
            Err(_) => return Ok(Vec::new()),
        };

        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;

        // Build dynamic query with flag filters
        // Flags are stored as JSON arrays like: ["Seen","Flagged"]
        // SQL: flags LIKE '%"Seen"%' matches the quoted flag within the JSON.
        // Flag names come from tool calls, so they are bound, never spliced in.
        let mut conditions = vec!["folder_id = ?".to_string()];
        conditions.extend(flags_include.iter().map(|_| "flags LIKE ?".to_string()));
        conditions.extend(flags_exclude.iter().map(|_| "flags NOT LIKE ?".to_string()));

        let where_clause = conditions.join(" AND ");
        let query_str = format!(
            r#"SELECT id, folder_id, uid, message_id, subject, from_address, from_name,
                   to_addresses, cc_addresses, date, internal_date, size,
                   flags, body_text, body_html, cached_at, has_attachments,
                   in_reply_to, references_header, attachment_parts
            FROM emails
            WHERE {}
            ORDER BY COALESCE(date, internal_date) DESC
            LIMIT ? OFFSET ?"#,
            where_clause
        );

        // Audited: only fixed `flags [NOT] LIKE ?` conditions are spliced in; flag names are bound.
        let mut query = sqlx::query(sqlx::AssertSqlSafe(query_str.as_str())).bind(folder.id);
        for flag in flags_include.iter().chain(flags_exclude) {
            query = query.bind(format!("%\"{}\"%", flag));
        }
        // Bind limit and offset
        let rows = query
            .bind(limit as i64)
            .bind(offset as i64)
            .fetch_all(pool)
            .await?;

        let mut cached_emails = Vec::new();
        for row in rows {
            let to_str: String = row.get("to_addresses");
            let cc_str: String = row.get("cc_addresses");
            let flags_str: String = row.get("flags");

            cached_emails.push(CachedEmail {
                id: row.get("id"),
                folder_id: row.get("folder_id"),
                uid: row.get::<i64, _>("uid") as u32,
                message_id: row.get("message_id"),
                subject: row.get("subject"),
                from_address: row.get("from_address"),
                from_name: row.get("from_name"),
                to_addresses: serde_json::from_str(&to_str).unwrap_or_default(),
                cc_addresses: serde_json::from_str(&cc_str).unwrap_or_default(),
                date: row.get("date"),
                internal_date: row.get("internal_date"),
                size: row.get("size"),
                flags: serde_json::from_str(&flags_str).unwrap_or_default(),
                body_text: row.get("body_text"),
                body_html: row.get("body_html"),
                cached_at: row.get("cached_at"),
                has_attachments: row.get::<i32, _>("has_attachments") != 0,
                in_reply_to: row.get("in_reply_to"),
                references_header: row.get("references_header"),
                attachment_parts: row.get("attachment_parts"),
            });
        }

        Ok(cached_emails)
    }

    /// Get a specific email by UID
    /// Get an email by UID for a specific account
    pub async fn get_email_by_uid_for_account(
        &self,
        folder_name: &str,
        uid: u32,
        account_id: &str,
    ) -> Result<Option<CachedEmail>, CacheError> {
        let folder = match self
            .get_folder_from_cache_for_account(folder_name, account_id)
            .await
        {
            Some(f) => f,
            None => return Ok(None),
        };

        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;

        let row = sqlx::query(
            r#"
            SELECT id, folder_id, uid, message_id, subject, from_address, from_name,
                   to_addresses, cc_addresses, date, internal_date, size,
                   flags, body_text, body_html, cached_at, has_attachments,
                   in_reply_to, references_header, attachment_parts
            FROM emails
            WHERE folder_id = ? AND uid = ?
            "#,
        )
        .bind(folder.id)
        .bind(uid as i64)
        .fetch_optional(pool)
        .await?;

        if let Some(row) = row {
            let to_json: String = row.get("to_addresses");
            let cc_json: String = row.get("cc_addresses");
            let flags_json: String = row.get("flags");

            Ok(Some(CachedEmail {
                id: row.get("id"),
                folder_id: row.get("folder_id"),
                uid: row.get::<i64, _>("uid") as u32,
                message_id: row.get("message_id"),
                subject: row.get("subject"),
                from_address: row.get("from_address"),
                from_name: row.get("from_name"),
                to_addresses: serde_json::from_str(&to_json).unwrap_or_default(),
                cc_addresses: serde_json::from_str(&cc_json).unwrap_or_default(),
                date: row.get("date"),
                internal_date: row.get("internal_date"),
                size: row.get("size"),
                flags: serde_json::from_str(&flags_json).unwrap_or_default(),
                body_text: row.get("body_text"),
                body_html: row.get("body_html"),
                cached_at: row.get("cached_at"),
                has_attachments: row.get::<i32, _>("has_attachments") != 0,
                in_reply_to: row.get("in_reply_to"),
                references_header: row.get("references_header"),
                attachment_parts: row.get("attachment_parts"),
            }))
        } else {
            Ok(None)
        }
    }
}
