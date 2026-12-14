// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The exporter: reads metadata rows from the cache and writes the file.

use chrono::{DateTime, Utc};
use log::info;
use sqlx::SqlitePool;

use super::{
    extract_filenames_from_parts, render_metadata_csv, render_metadata_json, EmailMetadataRow,
    MetadataExportResult,
};
use crate::evidence_export::sanitize_filename;

/// Maximum emails to export in a single call.
const DEFAULT_MAX_EMAILS: usize = 10000;

/// Exports email metadata (no bodies) to a file on disk.
pub struct MetadataExporter {
    db_pool: SqlitePool,
}

impl MetadataExporter {
    pub fn new(db_pool: SqlitePool) -> Self {
        Self { db_pool }
    }

    /// Export metadata for all emails in the given account+folder to a file.
    ///
    /// - `account_id`: email address (required)
    /// - `folder`: folder name (required)
    /// - `format`: "json" (default) or "csv"
    /// - `fields`: optional comma-separated field names to include
    /// - `limit`: optional max rows (default: DEFAULT_MAX_EMAILS)
    pub async fn export(
        &self,
        account_id: &str,
        folder: &str,
        format: Option<&str>,
        fields: Option<&str>,
        limit: Option<usize>,
    ) -> Result<MetadataExportResult, Box<dyn std::error::Error>> {
        let max_rows = limit.unwrap_or(DEFAULT_MAX_EMAILS);
        let out_format = format.unwrap_or("json");

        // 1. Resolve folder_id
        let folder_id = self.resolve_folder_id(account_id, folder).await?;

        // 2. Query metadata rows (no body columns)
        let rows = self.query_metadata(folder_id, max_rows).await?;

        // 3. Write to file
        let file_path = self.write_to_file(&rows, account_id, folder, out_format, fields)?;

        let count = rows.len();
        info!(
            "Metadata export: {} emails from {}/{} -> {}",
            count, account_id, folder, file_path
        );

        Ok(MetadataExportResult {
            file_path,
            email_count: count,
            format: out_format.to_string(),
        })
    }

    /// Look up the folder_id from the folders table.
    async fn resolve_folder_id(
        &self,
        account_id: &str,
        folder_name: &str,
    ) -> Result<i64, Box<dyn std::error::Error>> {
        let row: Option<(i64,)> =
            sqlx::query_as("SELECT id FROM folders WHERE account_id = ? AND name = ?")
                .bind(account_id)
                .bind(folder_name)
                .fetch_optional(&self.db_pool)
                .await?;

        match row {
            Some((id,)) => Ok(id),
            None => Err(format!(
                "Folder '{}' not found for account '{}'",
                folder_name, account_id
            )
            .into()),
        }
    }

    /// Query metadata-only columns, reading attachment names from attachment_parts
    /// with fallback to attachment_metadata for pre-backfill rows.
    async fn query_metadata(
        &self,
        folder_id: i64,
        max_rows: usize,
    ) -> Result<Vec<EmailMetadataRow>, Box<dyn std::error::Error>> {
        // COALESCE: prefer attachment_parts (populated during sync), fall back
        // to building JSON from attachment_metadata (for pre-migration-014 rows).
        let sql = r#"
            SELECT
                e.uid,
                e.subject,
                e.from_address,
                e.to_addresses,
                e.cc_addresses,
                e.date,
                e.has_attachments,
                COALESCE(e.attachment_parts, (
                    SELECT json_group_array(
                        json_object('filename', am.filename,
                                    'content_type', COALESCE(am.content_type, 'application/octet-stream'),
                                    'size', am.size_bytes))
                    FROM attachment_metadata am
                    WHERE am.message_id = e.message_id
                      AND am.account_email = (SELECT account_id FROM folders WHERE id = ?1)
                )) as attachment_parts,
                e.flags,
                e.size,
                e.message_id,
                NULL as in_reply_to
            FROM emails e
            WHERE e.folder_id = ?1
            ORDER BY e.date DESC
            LIMIT ?2
        "#;

        let rows = sqlx::query_as::<
            _,
            (
                i64,                   // uid
                Option<String>,        // subject
                Option<String>,        // from_address
                Option<String>,        // to_addresses
                Option<String>,        // cc_addresses
                Option<DateTime<Utc>>, // date
                bool,                  // has_attachments
                Option<String>,        // attachment_parts (JSON)
                Option<String>,        // flags
                Option<i64>,           // size
                Option<String>,        // message_id
                Option<String>,        // in_reply_to
            ),
        >(sql)
        .bind(folder_id)
        .bind(max_rows as i64)
        .fetch_all(&self.db_pool)
        .await?;

        let metadata: Vec<EmailMetadataRow> = rows
            .into_iter()
            .map(|r| EmailMetadataRow {
                uid: r.0,
                subject: r.1,
                from_address: r.2,
                to_addresses: r.3,
                cc_addresses: r.4,
                date: r.5,
                has_attachments: r.6,
                attachment_names: extract_filenames_from_parts(&r.7),
                flags: r.8,
                size_bytes: r.9,
                message_id: r.10,
                in_reply_to: r.11,
            })
            .collect();

        Ok(metadata)
    }

    /// Write metadata rows to a temp file in the requested format.
    fn write_to_file(
        &self,
        rows: &[EmailMetadataRow],
        account_id: &str,
        folder: &str,
        format: &str,
        fields: Option<&str>,
    ) -> Result<String, Box<dyn std::error::Error>> {
        let safe_account = sanitize_filename(account_id);
        let safe_folder = sanitize_filename(folder);
        let timestamp = Utc::now().format("%Y%m%d_%H%M%S");
        let extension = if format == "csv" { "csv" } else { "json" };
        let filename = format!(
            "metadata_{}_{}_{}.{}",
            safe_account, safe_folder, timestamp, extension
        );

        let out_dir = std::env::temp_dir();
        let file_path = out_dir.join(&filename);

        let field_filter: Option<Vec<&str>> =
            fields.map(|f| f.split(',').map(|s| s.trim()).collect());

        if format == "csv" {
            let content = self.render_csv(rows, &field_filter);
            std::fs::write(&file_path, content)?;
        } else {
            let content = self.render_json(rows, &field_filter)?;
            std::fs::write(&file_path, content)?;
        }

        Ok(file_path.display().to_string())
    }

    /// Render rows as JSON. Delegates to standalone function.
    fn render_json(
        &self,
        rows: &[EmailMetadataRow],
        field_filter: &Option<Vec<&str>>,
    ) -> Result<String, Box<dyn std::error::Error>> {
        render_metadata_json(rows, field_filter)
    }

    /// Render rows as CSV. Delegates to standalone function.
    fn render_csv(&self, rows: &[EmailMetadataRow], field_filter: &Option<Vec<&str>>) -> String {
        render_metadata_csv(rows, field_filter)
    }
}
