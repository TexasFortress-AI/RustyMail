// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Writing one fetched email into the cache.

use super::*;

/// Cache an email to the database
/// This matches the schema used by CacheService in cache.rs
pub(super) async fn cache_email(
    pool: &SqlitePool,
    folder_name: &str,
    email: &rustymail::imap::Email,
    account_id: &str,
) -> Result<(), sqlx::Error> {
    // Get or create folder_id first
    let folder_id = get_or_create_folder_id(pool, folder_name, account_id).await?;

    // Extract data from envelope (matches cache.rs logic)
    let (message_id, subject, from_str, from_name_str, to_vec, cc_vec, parsed_date) =
        if let Some(envelope) = &email.envelope {
            let from_addr = envelope.from.first();
            let from_address = from_addr
                .map(|a| {
                    format!(
                        "{}@{}",
                        a.mailbox.as_deref().unwrap_or(""),
                        a.host.as_deref().unwrap_or("")
                    )
                })
                .unwrap_or_default();
            let from_name = from_addr.and_then(|a| a.name.clone());

            let to_addresses: Vec<String> = envelope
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
            let cc_addresses: Vec<String> = envelope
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
                .map(|s| rustymail::utils::decode_mime_header(s));

            // Parse envelope date string to DateTime<Utc>
            let date = envelope.date.as_ref().and_then(|date_str| {
                chrono::DateTime::parse_from_rfc2822(date_str)
                    .map(|dt| dt.with_timezone(&Utc))
                    .ok()
                    .or_else(|| {
                        chrono::DateTime::parse_from_rfc3339(date_str)
                            .map(|dt| dt.with_timezone(&Utc))
                            .ok()
                    })
            });

            (
                envelope.message_id.clone(),
                decoded_subject,
                Some(from_address),
                from_name,
                to_addresses,
                cc_addresses,
                date,
            )
        } else {
            (None, None, None, None, Vec::new(), Vec::new(), None)
        };

    // Serialize arrays to JSON
    let to_addresses_json = serde_json::to_string(&to_vec).unwrap_or_else(|_| "[]".to_string());
    let cc_addresses_json = serde_json::to_string(&cc_vec).unwrap_or_else(|_| "[]".to_string());
    let flags_json = serde_json::to_string(&email.flags).unwrap_or_else(|_| "[]".to_string());

    let has_attachments = !email.attachments.is_empty();

    // Extract thread headers (matches cache.rs logic)
    let in_reply_to = email.envelope.as_ref().and_then(|e| e.in_reply_to.clone());
    let references_header = email.body.as_ref().and_then(|body| {
        mail_parser::MessageParser::default()
            .parse(body)
            .and_then(|msg| msg.header_raw("References").map(|v| v.to_string()))
    });

    // Insert or update email in database (matches cache.rs schema)
    sqlx::query(
        r#"
        INSERT INTO emails (
            folder_id, uid, message_id, subject, from_address, from_name,
            to_addresses, cc_addresses, date, internal_date, size, flags,
            headers, body_text, body_html, has_attachments,
            in_reply_to, references_header
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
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
            updated_at = CURRENT_TIMESTAMP
        "#,
    )
    .bind(folder_id)
    .bind(email.uid as i64)
    .bind(&message_id)
    .bind(&subject)
    .bind(&from_str)
    .bind(&from_name_str)
    .bind(&to_addresses_json)
    .bind(&cc_addresses_json)
    .bind(parsed_date)
    .bind(email.internal_date)
    .bind(email.body.as_ref().map(|b| b.len() as i64))
    .bind(&flags_json)
    .bind("{}") // headers placeholder
    .bind(&email.text_body)
    .bind(&email.html_body)
    .bind(has_attachments)
    .bind(&in_reply_to)
    .bind(&references_header)
    .execute(pool)
    .await?;

    Ok(())
}
