// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! One fetched message as the cache stores it.
//!
//! Everything that saves mail goes through `EmailRecord`: the dashboard's
//! `CacheService` and the `rustymail-sync` program. With one writer, a column
//! cannot be filled by one of them and left empty by the other.

use super::*;
use crate::dashboard::services::attachment_storage::store_attachment_metadata_from_mime;
use crate::imap::types::{Address, MimePart};
use std::collections::HashSet;

/// The `headers` column is not filled: the raw headers are not kept.
const HEADERS_NOT_STORED: &str = "{}";

const UPSERT_EMAIL_SQL: &str = r#"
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
"#;

const MISSING_ATTACHMENT_DETAILS_SQL: &str = r#"
    SELECT e.uid
    FROM emails e
    JOIN folders f ON e.folder_id = f.id
    WHERE f.account_id = ? AND f.name = ?
      AND e.has_attachments = 1 AND e.attachment_parts IS NULL
    ORDER BY e.uid ASC LIMIT ?
"#;

/// The fields of a fetched message that are worked out before it is stored.
#[derive(Debug, Clone)]
pub struct EmailRecord {
    pub message_id: Option<String>,
    pub subject: Option<String>,
    pub from_address: Option<String>,
    pub from_name: Option<String>,
    pub to_addresses: Vec<String>,
    pub cc_addresses: Vec<String>,
    pub date: Option<DateTime<Utc>>,
    pub in_reply_to: Option<String>,
    pub references_header: Option<String>,
    /// JSON array of attachment metadata: [{"filename","content_type","size"},...]
    pub attachment_parts: Option<String>,
}

impl EmailRecord {
    pub fn from_email(email: &Email) -> Self {
        let envelope = email.envelope.as_ref();
        // Parse the full raw message once: mail_parser handles the RFC 2047
        // edge cases (multi-part encoded words, mixed charsets, Exchange
        // encoding) that the envelope-based decoder may miss.
        let parsed_message = email
            .body
            .as_ref()
            .and_then(|body| mail_parser::MessageParser::default().parse(body));
        let envelope_subject = envelope
            .and_then(|e| e.subject.as_ref())
            .map(|s| crate::utils::decode_mime_header(s));

        Self {
            message_id: envelope.and_then(|e| e.message_id.clone()),
            subject: parsed_message
                .as_ref()
                .and_then(|msg| msg.subject().map(|s| s.to_string()))
                .or(envelope_subject),
            from_address: envelope.map(|e| e.from.first().map(mailbox_at_host).unwrap_or_default()),
            from_name: envelope
                .and_then(|e| e.from.first())
                .and_then(|a| a.name.clone()),
            to_addresses: envelope.map(|e| addresses(&e.to)).unwrap_or_default(),
            cc_addresses: envelope.map(|e| addresses(&e.cc)).unwrap_or_default(),
            date: envelope
                .and_then(|e| e.date.as_deref())
                .and_then(parse_envelope_date),
            in_reply_to: envelope.and_then(|e| e.in_reply_to.clone()),
            references_header: parsed_message
                .as_ref()
                .and_then(|msg| msg.header_raw("References").map(|v| v.to_string())),
            attachment_parts: attachment_parts_json(&email.attachments),
        }
    }

    /// Insert or update the message's row, and its attachment metadata.
    /// Returns the row's id.
    pub async fn save(
        &self,
        pool: &SqlitePool,
        folder_id: i64,
        email: &Email,
        account_id: &str,
    ) -> Result<i64, CacheError> {
        let email_id = self.upsert(pool, folder_id, email).await?;
        self.save_attachment_metadata(pool, email, account_id).await;
        Ok(email_id)
    }

    /// Attachment metadata is keyed by message_id, so a message without one has none.
    async fn save_attachment_metadata(&self, pool: &SqlitePool, email: &Email, account_id: &str) {
        let Some(message_id) = &self.message_id else {
            return;
        };
        if email.attachments.is_empty() {
            return;
        }
        let parts = &email.attachments;
        let stored = store_attachment_metadata_from_mime(pool, account_id, message_id, parts);
        if let Err(e) = stored.await {
            warn!(
                "Failed to store attachment metadata for email {}: {}",
                email.uid, e
            );
        }
    }

    async fn upsert(
        &self,
        pool: &SqlitePool,
        folder_id: i64,
        email: &Email,
    ) -> Result<i64, CacheError> {
        let to_addresses = json_list(&self.to_addresses);
        let cc_addresses = json_list(&self.cc_addresses);

        sqlx::query_scalar::<_, i64>(UPSERT_EMAIL_SQL)
            .bind(folder_id)
            .bind(email.uid as i64)
            .bind(&self.message_id)
            .bind(&self.subject)
            .bind(&self.from_address)
            .bind(&self.from_name)
            .bind(to_addresses)
            .bind(cc_addresses)
            .bind(self.date)
            .bind(email.internal_date)
            .bind(email.body.as_ref().map(|b| b.len() as i64))
            .bind(flags_json(&email.flags))
            .bind(HEADERS_NOT_STORED)
            .bind(&email.text_body)
            .bind(&email.html_body)
            .bind(!email.attachments.is_empty())
            .bind(&self.in_reply_to)
            .bind(&self.references_header)
            .bind(&self.attachment_parts)
            // fetch_all, not fetch_one: fetch_one returns at the first RETURNING
            // row, before SQLite has committed the upsert.
            .fetch_all(pool)
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| CacheError::OperationFailed("email upsert returned no id".into()))
    }
}

fn mailbox_at_host(address: &Address) -> String {
    format!(
        "{}@{}",
        address.mailbox.as_deref().unwrap_or(""),
        address.host.as_deref().unwrap_or("")
    )
}

fn addresses(list: &[Address]) -> Vec<String> {
    list.iter().map(mailbox_at_host).collect()
}

/// An envelope date is RFC 2822; some servers send RFC 3339.
fn parse_envelope_date(date: &str) -> Option<DateTime<Utc>> {
    chrono::DateTime::parse_from_rfc2822(date)
        .or_else(|_| chrono::DateTime::parse_from_rfc3339(date))
        .map(|dt| dt.with_timezone(&Utc))
        .ok()
}

fn json_list<T: Serialize>(items: &T) -> String {
    serde_json::to_string(items).unwrap_or_else(|_| "[]".to_string())
}

/// The flags as a sorted JSON list without duplicates.
fn flags_json(flags: &[String]) -> String {
    let deduped: std::collections::BTreeSet<&str> = flags.iter().map(String::as_str).collect();
    json_list(&deduped)
}

/// What the `attachment_parts` column holds: `None` for a message without
/// attachments, so listing and search by type work without a download step.
fn attachment_parts_json(attachments: &[MimePart]) -> Option<String> {
    if attachments.is_empty() {
        return None;
    }
    let parts: Vec<serde_json::Value> = attachments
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
}

/// The UIDs in one folder that were saved before attachment details were
/// stored: flagged as having attachments, with nothing in `attachment_parts`.
/// Saving such a message again fills the column, so it is returned only until then.
pub async fn uids_missing_attachment_details(
    pool: &SqlitePool,
    account_id: &str,
    folder_name: &str,
    limit: u32,
) -> Result<HashSet<u32>, sqlx::Error> {
    let uids: Vec<i64> = sqlx::query_scalar(MISSING_ATTACHMENT_DETAILS_SQL)
        .bind(account_id)
        .bind(folder_name)
        .bind(limit)
        .fetch_all(pool)
        .await?;
    Ok(uids.into_iter().map(|uid| uid as u32).collect())
}
