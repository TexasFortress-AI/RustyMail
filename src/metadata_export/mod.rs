// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Metadata-only export: writes email metadata (no body content) to a file
//! on disk, returning just the file path. Designed for large folder inventories
//! where inline results would overwhelm the AI agent's context window.

mod exporter;

#[cfg(test)]
mod tests;

pub use exporter::MetadataExporter;

use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::evidence_export::csv_escape;

/// One row of email metadata (no body content).
#[derive(Debug, Serialize)]
pub struct EmailMetadataRow {
    pub uid: i64,
    pub subject: Option<String>,
    pub from_address: Option<String>,
    pub to_addresses: Option<String>,
    pub cc_addresses: Option<String>,
    pub date: Option<DateTime<Utc>>,
    pub has_attachments: bool,
    pub attachment_names: Option<String>,
    pub flags: Option<String>,
    pub size_bytes: Option<i64>,
    pub message_id: Option<String>,
    pub in_reply_to: Option<String>,
}

/// Result returned after a successful metadata export.
#[derive(Debug)]
pub struct MetadataExportResult {
    pub file_path: String,
    pub email_count: usize,
    pub format: String,
}

/// Extract filenames from the attachment_parts JSON column into a '||'-separated string.
/// Returns None when there are no attachments or the JSON is absent/invalid.
fn extract_filenames_from_parts(parts_json: &Option<String>) -> Option<String> {
    let json_str = parts_json.as_deref()?;
    let arr: Vec<serde_json::Value> = serde_json::from_str(json_str).ok()?;
    if arr.is_empty() {
        return None;
    }
    let names: Vec<&str> = arr
        .iter()
        .filter_map(|v| v.get("filename").and_then(|f| f.as_str()))
        .collect();
    if names.is_empty() {
        None
    } else {
        Some(names.join("||"))
    }
}

/// Render metadata rows as JSON. If fields filter is set, output only those keys.
fn render_metadata_json(
    rows: &[EmailMetadataRow],
    field_filter: &Option<Vec<&str>>,
) -> Result<String, Box<dyn std::error::Error>> {
    if let Some(ref fields) = field_filter {
        let filtered: Vec<serde_json::Value> = rows
            .iter()
            .map(|row| {
                let full = serde_json::to_value(row).unwrap_or(serde_json::Value::Null);
                if let serde_json::Value::Object(map) = full {
                    let filtered_map: serde_json::Map<String, serde_json::Value> = map
                        .into_iter()
                        .filter(|(k, _)| fields.contains(&k.as_str()))
                        .collect();
                    serde_json::Value::Object(filtered_map)
                } else {
                    full
                }
            })
            .collect();
        Ok(serde_json::to_string_pretty(&filtered)?)
    } else {
        Ok(serde_json::to_string_pretty(&rows)?)
    }
}

/// Render metadata rows as CSV. If fields filter is set, output only those columns.
fn render_metadata_csv(rows: &[EmailMetadataRow], field_filter: &Option<Vec<&str>>) -> String {
    let all_fields = [
        "uid",
        "subject",
        "from_address",
        "to_addresses",
        "cc_addresses",
        "date",
        "has_attachments",
        "attachment_names",
        "flags",
        "size_bytes",
        "message_id",
        "in_reply_to",
    ];

    let active_fields: Vec<&str> = if let Some(ref filter) = field_filter {
        all_fields
            .iter()
            .copied()
            .filter(|f| filter.contains(f))
            .collect()
    } else {
        all_fields.to_vec()
    };

    let mut lines: Vec<String> = Vec::with_capacity(rows.len() + 1);
    lines.push(active_fields.join(","));

    for row in rows {
        let values: Vec<String> = active_fields
            .iter()
            .map(|&field| match field {
                "uid" => row.uid.to_string(),
                "subject" => csv_escape(row.subject.as_deref().unwrap_or("")),
                "from_address" => csv_escape(row.from_address.as_deref().unwrap_or("")),
                "to_addresses" => csv_escape(row.to_addresses.as_deref().unwrap_or("")),
                "cc_addresses" => csv_escape(row.cc_addresses.as_deref().unwrap_or("")),
                "date" => row.date.map(|d| d.to_rfc3339()).unwrap_or_default(),
                "has_attachments" => row.has_attachments.to_string(),
                "attachment_names" => csv_escape(row.attachment_names.as_deref().unwrap_or("")),
                "flags" => csv_escape(row.flags.as_deref().unwrap_or("")),
                "size_bytes" => row.size_bytes.map(|s| s.to_string()).unwrap_or_default(),
                "message_id" => csv_escape(row.message_id.as_deref().unwrap_or("")),
                "in_reply_to" => csv_escape(row.in_reply_to.as_deref().unwrap_or("")),
                _ => String::new(),
            })
            .collect();
        lines.push(values.join(","));
    }

    lines.join("\n")
}
