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

        // Extract data from envelope
        let (message_id, subject, from, from_name, to, cc, date) =
            if let Some(envelope) = &email.envelope {
                let from_addr = envelope.from.first();
                let from_str = from_addr
                    .map(|a| {
                        format!(
                            "{}@{}",
                            a.mailbox.as_deref().unwrap_or(""),
                            a.host.as_deref().unwrap_or("")
                        )
                    })
                    .unwrap_or_default();
                let from_name_str = from_addr.and_then(|a| a.name.clone());

                let to_vec: Vec<String> = envelope
                    .to
                    .iter()
                    .map(|a| {
                        format!(
                            "{}@{}",
                            a.mailbox.as_deref().unwrap_or(""),
                            a.host.as_deref().unwrap_or("")
                        )
                    })
                    .collect();
                let cc_vec: Vec<String> = envelope
                    .cc
                    .iter()
                    .map(|a| {
                        format!(
                            "{}@{}",
                            a.mailbox.as_deref().unwrap_or(""),
                            a.host.as_deref().unwrap_or("")
                        )
                    })
                    .collect();

                // Decode MIME-encoded subject if present
                let decoded_subject = envelope
                    .subject
                    .as_ref()
                    .map(|s| crate::utils::decode_mime_header(s));

                // Parse envelope date string to DateTime<Utc>
                let parsed_date = envelope.date.as_ref().and_then(|date_str| {
                    // Try common email date formats
                    chrono::DateTime::parse_from_rfc2822(date_str)
                        .map(|dt| dt.with_timezone(&Utc))
                        .ok()
                        .or_else(|| {
                            // Fallback: try RFC3339
                            chrono::DateTime::parse_from_rfc3339(date_str)
                                .map(|dt| dt.with_timezone(&Utc))
                                .ok()
                        })
                });

                (
                    envelope.message_id.clone(),
                    decoded_subject,
                    Some(from_str),
                    from_name_str,
                    to_vec,
                    cc_vec,
                    parsed_date,
                )
            } else {
                (None, None, None, None, Vec::new(), Vec::new(), None)
            };

        // Parse full raw message once for robust header extraction.
        // mail_parser handles all RFC 2047 MIME decoding edge cases (multi-part
        // encoded words, mixed charsets, Exchange-specific encoding) better than
        // our synthetic-message approach in decode_mime_encoded_text.
        let parsed_message = email
            .body
            .as_ref()
            .and_then(|body| mail_parser::MessageParser::default().parse(body));

        // Override subject with body-parsed version when available: this catches
        // MIME-encoded proper nouns that the envelope-based decoder may miss.
        let subject = parsed_message
            .as_ref()
            .and_then(|msg| msg.subject().map(|s| s.to_string()))
            .or(subject);

        // Extract thread headers
        let in_reply_to = email.envelope.as_ref().and_then(|e| e.in_reply_to.clone());
        let references_header = parsed_message
            .as_ref()
            .and_then(|msg| msg.header_raw("References").map(|v| v.to_string()));

        // Serialize arrays to JSON
        let to_addresses = serde_json::to_string(&to).unwrap_or_else(|_| "[]".to_string());
        let cc_addresses = serde_json::to_string(&cc).unwrap_or_else(|_| "[]".to_string());
        let deduped_flags: Vec<&str> = email
            .flags
            .iter()
            .map(|s| s.as_str())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let flags = serde_json::to_string(&deduped_flags).unwrap_or_else(|_| "[]".to_string());
        let headers = "{}".to_string(); // Headers not directly available

        // Determine if email has attachments from MIME structure
        let has_attachments = !email.attachments.is_empty();

        // Serialize attachment metadata to JSON for the attachment_parts column.
        // This enables list_email_attachments and get_email_by_uid to return
        // attachment info without requiring a separate download step.
        let attachment_parts: Option<String> = if has_attachments {
            let parts: Vec<serde_json::Value> = email
                .attachments
                .iter()
                .map(|part| {
                    let filename = part
                        .content_disposition
                        .as_ref()
                        .and_then(|d| d.filename().cloned())
                        .unwrap_or_else(|| format!("unnamed.{}", part.content_type.sub_type));
                    serde_json::json!({
                        "filename": filename,
                        "content_type": part.content_type.mime_type(),
                        "size": part.body.len(),
                    })
                })
                .collect();
            serde_json::to_string(&parts).ok()
        } else {
            None
        };

        // Insert or update email in database
        let email_id = sqlx::query_scalar::<_, i64>(
            r#"
            INSERT INTO emails (
                folder_id, uid, message_id, subject, from_address, from_name,
                to_addresses, cc_addresses, date, internal_date, size, flags,
                headers, body_text, body_html, has_attachments,
                in_reply_to, references_header, attachment_parts
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(folder_id, uid) DO UPDATE SET
                message_id = excluded.message_id,
                subject = excluded.subject,
                from_address = excluded.from_address,
                from_name = excluded.from_name,
                to_addresses = excluded.to_addresses,
                cc_addresses = excluded.cc_addresses,
                date = excluded.date,
                internal_date = excluded.internal_date,
                size = excluded.size,
                -- Bodies are fetched without FLAGS: an empty list must not wipe
                -- the flags the flag refresh stored (cache_flags).
                flags = CASE WHEN excluded.flags = '[]' THEN emails.flags ELSE excluded.flags END,
                headers = excluded.headers,
                body_text = excluded.body_text,
                body_html = excluded.body_html,
                has_attachments = excluded.has_attachments,
                in_reply_to = excluded.in_reply_to,
                references_header = excluded.references_header,
                attachment_parts = excluded.attachment_parts,
                updated_at = CURRENT_TIMESTAMP
            RETURNING id
            "#,
        )
        .bind(folder.id)
        .bind(email.uid as i64)
        .bind(&message_id)
        .bind(&subject)
        .bind(&from)
        .bind(&from_name)
        .bind(to_addresses)
        .bind(cc_addresses)
        .bind(date)
        .bind(email.internal_date)
        .bind(email.body.as_ref().map(|b| b.len() as i64))
        .bind(flags)
        .bind(headers)
        .bind(&email.text_body)
        .bind(&email.html_body)
        .bind(has_attachments)
        .bind(&in_reply_to)
        .bind(&references_header)
        .bind(&attachment_parts)
        // fetch_all, not fetch_one: fetch_one returns at the first RETURNING
        // row, before SQLite has committed the upsert.
        .fetch_all(pool)
        .await?
        .into_iter()
        .next()
        .ok_or_else(|| CacheError::OperationFailed("email upsert returned no id".into()))?;

        // Store attachment metadata if the email has attachments and a message_id
        if !email.attachments.is_empty() {
            if let Some(ref msg_id) = message_id {
                if let Err(e) = crate::dashboard::services::attachment_storage::store_attachment_metadata_from_mime(
                    pool,
                    account_id,
                    msg_id,
                    &email.attachments,
                )
                .await
                {
                    warn!(
                        "Failed to store attachment metadata for email {}: {}",
                        email.uid, e
                    );
                }
            }
        }

        // Create cached email for memory cache
        let cached_email = CachedEmail {
            id: email_id,
            folder_id: folder.id,
            uid: email.uid,
            message_id: message_id.clone(),
            subject: subject.clone(),
            from_address: from.clone(),
            from_name: from_name.clone(),
            to_addresses: to,
            cc_addresses: cc,
            date,
            internal_date: email.internal_date,
            size: email.body.as_ref().map(|b| b.len() as i64),
            flags: email.flags.clone(),
            body_text: email.text_body.clone(),
            body_html: email.html_body.clone(),
            cached_at: Utc::now(),
            has_attachments: !email.attachments.is_empty(),
            in_reply_to: in_reply_to.clone(),
            references_header: references_header.clone(),
            attachment_parts: attachment_parts.clone(),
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
