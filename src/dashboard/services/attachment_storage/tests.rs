// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Attachment storage tests.

use super::*;

#[test]
fn test_sanitize_message_id() {
    assert_eq!(sanitize_message_id("<abc@example.com>"), "abc@example.com");
    assert_eq!(
        sanitize_message_id("<abc/def:123*456?.com>"),
        "abc_def_123_456_.com"
    );
    assert_eq!(
        sanitize_message_id("simple@example.com"),
        "simple@example.com"
    );
}

#[test]
fn test_ensure_message_id() {
    use crate::imap::types::{Email, Envelope};

    let mut email = Email {
        uid: 123,
        flags: vec![],
        internal_date: None,
        envelope: None,
        body: None,
        mime_parts: vec![],
        text_body: None,
        html_body: None,
        attachments: vec![],
    };

    // Test with no envelope - should generate ID
    let generated = ensure_message_id(&email, "test@example.com");
    assert!(generated.starts_with("rustymail-"));
    assert!(generated.contains("test_example.com"));

    // Test with message-id in envelope
    email.envelope = Some(Envelope {
        message_id: Some("<real-id@example.com>".to_string()),
        subject: None,
        from: vec![],
        to: vec![],
        cc: vec![],
        bcc: vec![],
        reply_to: vec![],
        date: None,
        in_reply_to: None,
    });

    let real = ensure_message_id(&email, "test@example.com");
    assert_eq!(real, "<real-id@example.com>");
}

#[test]
fn test_get_attachment_path() {
    let path = get_attachment_path("user@example.com", "<msg123@server.com>", "invoice.pdf")
        .expect("Should return valid path for normal inputs");

    assert!(path.to_string_lossy().contains("attachments"));
    assert!(path.to_string_lossy().contains("user@example.com"));
    assert!(path.to_string_lossy().contains("invoice.pdf"));
    assert!(!path.to_string_lossy().contains("<")); // Should be sanitized
    assert!(!path.to_string_lossy().contains(">")); // Should be sanitized
}

#[test]
fn test_get_attachment_path_rejects_traversal() {
    // Path traversal in filename should be rejected
    let result = get_attachment_path(
        "user@example.com",
        "<msg123@server.com>",
        "../../../etc/passwd",
    );
    assert!(result.is_err());

    // Null byte in filename should be rejected
    let result = get_attachment_path("user@example.com", "<msg123@server.com>", "file\0.pdf");
    assert!(result.is_err());
}

#[test]
fn test_sanitize_filename() {
    // Normal filename should pass
    assert!(sanitize_filename("document.pdf").is_ok());

    // Path traversal should be rejected
    assert!(sanitize_filename("../secret.txt").is_err());
    assert!(sanitize_filename("..\\secret.txt").is_err());

    // Null bytes should be rejected
    assert!(sanitize_filename("file\0.txt").is_err());

    // Empty filename should be rejected
    assert!(sanitize_filename("").is_err());
}

#[test]
fn test_mime_pattern_matches_exact() {
    let patterns = vec!["application/pdf".to_string()];
    assert!(mime_pattern_matches("application/pdf", &patterns));
    assert!(!mime_pattern_matches("image/png", &patterns));
}

#[test]
fn test_mime_pattern_matches_wildcard() {
    let patterns = vec!["image/*".to_string()];
    assert!(mime_pattern_matches("image/png", &patterns));
    assert!(mime_pattern_matches("image/jpeg", &patterns));
    assert!(!mime_pattern_matches("application/pdf", &patterns));
}

#[test]
fn test_mime_pattern_matches_case_insensitive() {
    let patterns = vec!["Application/PDF".to_string()];
    assert!(mime_pattern_matches("application/pdf", &patterns));
}

#[test]
fn test_mime_pattern_matches_multiple() {
    let patterns = vec!["image/*".to_string(), "application/pdf".to_string()];
    assert!(mime_pattern_matches("image/png", &patterns));
    assert!(mime_pattern_matches("application/pdf", &patterns));
    assert!(!mime_pattern_matches("text/plain", &patterns));
}
