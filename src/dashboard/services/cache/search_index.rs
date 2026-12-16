// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Keeping the search index in step with the cached mail. Triggers queue every
//! new or changed email (migration 021); these methods index what is queued.

use super::*;
use crate::dashboard::services::mail_search::index_text::{indexed_text, EmailSource};

/// Emails indexed in one transaction.
const INDEX_BATCH_SIZE: i64 = 200;

impl CacheService {
    /// Emails waiting to be indexed.
    pub async fn pending_search_index_count(&self) -> Result<i64, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        Ok(
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM email_search_queue")
                .fetch_one(pool)
                .await?,
        )
    }

    /// Indexes up to one batch of queued emails and answers how many it took off the queue.
    pub async fn index_pending_emails(&self) -> Result<usize, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let mut tx = pool.begin().await?;

        // Taking the ids off the queue is this transaction's first statement, so it
        // holds the write lock from here: an email changed later is queued again.
        let queued: Vec<i64> = sqlx::query_scalar(
            "DELETE FROM email_search_queue WHERE email_id IN
               (SELECT email_id FROM email_search_queue ORDER BY email_id LIMIT ?)
             RETURNING email_id",
        )
        .bind(INDEX_BATCH_SIZE)
        .fetch_all(&mut *tx)
        .await?;

        for email_id in &queued {
            let row = sqlx::query(
                "SELECT subject, from_name, from_address, to_addresses, cc_addresses,
                        body_text, body_html, attachment_parts
                 FROM emails WHERE id = ?",
            )
            .bind(email_id)
            .fetch_optional(&mut *tx)
            .await?;
            sqlx::query("DELETE FROM email_search WHERE rowid = ?")
                .bind(email_id)
                .execute(&mut *tx)
                .await?;
            let Some(row) = row else { continue };
            let text = indexed_text(&EmailSource {
                subject: row.get("subject"),
                from_name: row.get("from_name"),
                from_address: row.get("from_address"),
                to_addresses: row.get("to_addresses"),
                cc_addresses: row.get("cc_addresses"),
                body_text: row.get("body_text"),
                body_html: row.get("body_html"),
                attachment_parts: row.get("attachment_parts"),
            });
            sqlx::query(
                "INSERT INTO email_search (rowid, subject, sender, recipients, body, attachments)
                 VALUES (?, ?, ?, ?, ?, ?)",
            )
            .bind(email_id)
            .bind(text.subject)
            .bind(text.sender)
            .bind(text.recipients)
            .bind(text.body)
            .bind(text.attachments)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        Ok(queued.len())
    }

    /// Indexes everything that is queued, batch by batch, and answers how many emails that was.
    pub async fn index_all_pending_emails(&self) -> Result<usize, CacheError> {
        let mut indexed = 0;
        loop {
            let batch = self.index_pending_emails().await?;
            if batch == 0 {
                return Ok(indexed);
            }
            indexed += batch;
        }
    }
}
