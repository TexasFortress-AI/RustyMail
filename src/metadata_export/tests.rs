// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Unit tests of the metadata export.

use super::*;

fn sample_row() -> EmailMetadataRow {
    EmailMetadataRow {
        uid: 42,
        subject: Some("Test Subject".to_string()),
        from_address: Some("alice@example.com".to_string()),
        to_addresses: Some("bob@example.com".to_string()),
        cc_addresses: None,
        date: None,
        has_attachments: true,
        attachment_names: Some("doc.pdf||img.png".to_string()),
        flags: Some("[\"Seen\"]".to_string()),
        size_bytes: Some(12345),
        message_id: Some("<msg001@example.com>".to_string()),
        in_reply_to: None,
    }
}

#[test]
fn test_render_json_all_fields() {
    let rows = vec![sample_row()];
    let json = render_metadata_json(&rows, &None).unwrap();
    let parsed: Vec<serde_json::Value> = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0]["uid"], 42);
    assert_eq!(parsed[0]["subject"], "Test Subject");
    assert_eq!(parsed[0]["has_attachments"], true);
}

#[test]
fn test_render_json_filtered_fields() {
    let rows = vec![sample_row()];
    let filter = Some(vec!["uid", "subject"]);
    let json = render_metadata_json(&rows, &filter).unwrap();
    let parsed: Vec<serde_json::Value> = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed[0].as_object().unwrap().len(), 2);
    assert!(parsed[0].get("uid").is_some());
    assert!(parsed[0].get("subject").is_some());
    assert!(parsed[0].get("from_address").is_none());
}

#[test]
fn test_render_csv_all_fields() {
    let rows = vec![sample_row()];
    let csv = render_metadata_csv(&rows, &None);
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines.len(), 2); // header + 1 data row
    assert!(lines[0].starts_with("uid,"));
    assert!(lines[1].starts_with("42,"));
}

#[test]
fn test_render_csv_filtered_fields() {
    let rows = vec![sample_row()];
    let filter = Some(vec!["uid", "subject"]);
    let csv = render_metadata_csv(&rows, &filter);
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines[0], "uid,subject");
    assert!(lines[1].starts_with("42,"));
}

#[test]
fn test_render_csv_escapes_commas() {
    let mut row = sample_row();
    row.subject = Some("Hello, World".to_string());
    let csv = render_metadata_csv(&[row], &None);
    assert!(csv.contains("\"Hello, World\""));
}

#[test]
fn test_extract_filenames_from_parts_valid() {
    let json = Some(r#"[{"filename":"doc.pdf","content_type":"application/pdf","size":100},{"filename":"img.png","content_type":"image/png","size":200}]"#.to_string());
    assert_eq!(
        extract_filenames_from_parts(&json),
        Some("doc.pdf||img.png".to_string())
    );
}

#[test]
fn test_extract_filenames_from_parts_none() {
    assert_eq!(extract_filenames_from_parts(&None), None);
}

#[test]
fn test_extract_filenames_from_parts_empty_array() {
    let json = Some("[]".to_string());
    assert_eq!(extract_filenames_from_parts(&json), None);
}

#[test]
fn test_extract_filenames_from_parts_invalid_json() {
    let json = Some("not json".to_string());
    assert_eq!(extract_filenames_from_parts(&json), None);
}
