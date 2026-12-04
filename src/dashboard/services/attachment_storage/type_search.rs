// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Finding messages by attachment type.

use super::*;

/// Search for emails that have attachments matching given MIME types.
/// Supports wildcard patterns like "image/*" or exact types like "application/pdf".
/// Returns a list of (message_id, filename, content_type, size_bytes) tuples.
/// Search ALL synced emails for attachments matching MIME type patterns.
/// Uses the `attachment_parts` JSON column (populated during sync) instead
/// of `attachment_metadata` (only populated on download), so results cover
/// every email—not just ones whose attachments were explicitly downloaded.
pub async fn search_by_attachment_type(
    pool: &SqlitePool,
    account: &str,
    mime_patterns: &[String],
    limit: usize,
) -> Result<Vec<AttachmentTypeMatch>, AttachmentError> {
    if mime_patterns.is_empty() {
        return Ok(Vec::new());
    }

    // SQL LIKE patterns for coarse filtering on the JSON text column.
    // "image/*" → "%image/%" matches any image subtype inside the JSON.
    let like_clauses: Vec<String> = mime_patterns
        .iter()
        .map(|_| "e.attachment_parts LIKE ?".to_string())
        .collect();
    let where_clause = like_clauses.join(" OR ");

    let sql = format!(
        r#"SELECT e.uid, f.name AS folder, e.subject, e.attachment_parts
           FROM emails e
           JOIN folders f ON e.folder_id = f.id
           WHERE f.account_id = ? AND e.has_attachments = 1
             AND e.attachment_parts IS NOT NULL
             AND ({})
           ORDER BY e.date DESC
           LIMIT ?"#,
        where_clause
    );

    let like_values: Vec<String> = mime_patterns
        .iter()
        .map(|p| format!("%{}%", p.replace('*', "")))
        .collect();

    // Audited: only fixed `LIKE ?` conditions are spliced in; MIME patterns are bound.
    let mut query = sqlx::query_as::<_, (i64, String, Option<String>, String)>(
        sqlx::AssertSqlSafe(sql.as_str()),
    )
    .bind(account);
    for val in &like_values {
        query = query.bind(val);
    }
    query = query.bind(limit as i64);

    let rows = query.fetch_all(pool).await?;

    // Fine-filter: parse JSON and match content_type against glob patterns.
    let mut results = Vec::new();
    for (uid, folder, subject, parts_json) in rows {
        let parts: Vec<serde_json::Value> = match serde_json::from_str(&parts_json) {
            Ok(v) => v,
            Err(_) => continue,
        };
        for part in parts {
            let ct = part
                .get("content_type")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if mime_pattern_matches(ct, mime_patterns) {
                results.push(AttachmentTypeMatch {
                    uid,
                    folder: folder.clone(),
                    subject: subject.clone(),
                    filename: part
                        .get("filename")
                        .and_then(|v| v.as_str())
                        .unwrap_or("unnamed")
                        .to_string(),
                    content_type: ct.to_string(),
                    size: part.get("size").and_then(|v| v.as_i64()).unwrap_or(0),
                });
            }
        }
    }

    // Fallback: also search attachment_metadata for emails where attachment_parts
    // is still NULL (pre-backfill rows). This ensures results include all emails
    // regardless of whether they've been re-synced since migration 013.
    let remaining = limit.saturating_sub(results.len());
    if remaining > 0 {
        let am_like_clauses: Vec<String> = mime_patterns
            .iter()
            .map(|_| "am.content_type LIKE ?".to_string())
            .collect();
        let am_where = am_like_clauses.join(" OR ");
        let am_sql = format!(
            r#"SELECT DISTINCT e.uid, f.name AS folder, e.subject,
                      am.filename, am.content_type, am.size_bytes
               FROM attachment_metadata am
               JOIN emails e ON e.message_id = am.message_id
               JOIN folders f ON e.folder_id = f.id AND f.account_id = am.account_email
               WHERE am.account_email = ?
                 AND (e.attachment_parts IS NULL OR e.attachment_parts = '')
                 AND ({})
               ORDER BY e.date DESC
               LIMIT ?"#,
            am_where
        );
        let am_like_values: Vec<String> =
            mime_patterns.iter().map(|p| p.replace('*', "%")).collect();
        // Audited: only fixed `LIKE ?` conditions are spliced in; MIME patterns are bound.
        let mut am_query = sqlx::query_as::<
            _,
            (i64, String, Option<String>, String, Option<String>, i64),
        >(sqlx::AssertSqlSafe(am_sql.as_str()))
        .bind(account);
        for val in &am_like_values {
            am_query = am_query.bind(val);
        }
        am_query = am_query.bind(remaining as i64);
        if let Ok(am_rows) = am_query.fetch_all(pool).await {
            for (uid, folder, subject, filename, content_type, size) in am_rows {
                results.push(AttachmentTypeMatch {
                    uid,
                    folder,
                    subject,
                    filename,
                    content_type: content_type
                        .unwrap_or_else(|| "application/octet-stream".to_string()),
                    size,
                });
            }
        }
    }

    Ok(results)
}
