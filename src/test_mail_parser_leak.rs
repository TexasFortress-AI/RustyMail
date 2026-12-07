// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Deterministic Drop/parse tests for mail_parser and Email memory behaviour.
//!
//! Historical RSS-based "leak" checks were removed because process RSS is not a
//! reliable heap-leak detector under jemalloc or the system allocator: freed
//! pages commonly remain mapped to the process. The tests below verify parsing
//! and dropping large buffers deterministically.

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use mail_parser::MessageParser;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::imap::types::Email;

    fn large_multipart_email(attachment_size: usize) -> String {
        let attachment_data = vec![b'A'; attachment_size];
        let base64_attachment = BASE64.encode(&attachment_data);
        format!(
            "From: test@example.com\r\n\
             To: recipient@example.com\r\n\
             Subject: Test Email with Attachment\r\n\
             MIME-Version: 1.0\r\n\
             Content-Type: multipart/mixed; boundary=\"boundary123\"\r\n\
             \r\n\
             --boundary123\r\n\
             Content-Type: text/plain; charset=utf-8\r\n\
             \r\n\
             This is the email body.\r\n\
             \r\n\
             --boundary123\r\n\
             Content-Type: application/octet-stream; name=\"test.bin\"\r\n\
             Content-Transfer-Encoding: base64\r\n\
             Content-Disposition: attachment; filename=\"test.bin\"\r\n\
             \r\n\
             {base64_attachment}\r\n\
             --boundary123--\r\n"
        )
    }

    /// Deterministic: mail_parser can parse a multipart message with a large
    /// attachment and the resulting Message can be dropped without panicking.
    #[test]
    fn test_mail_parser_parses_and_drops_large_attachment() {
        let raw = large_multipart_email(2 * 1024 * 1024); // 2 MB
        let message = MessageParser::default()
            .parse(raw.as_bytes())
            .expect("parse multipart email");
        // Touch decoded content so parsing work actually happens, then drop.
        assert!(message.body_text(0).map(|c| !c.is_empty()).unwrap_or(true));
        let _ = message.attachment(0).map(|a| a.len());
        drop(message);
        drop(raw);
    }

    /// Deterministic: our Email struct frees owned buffers on Drop (no panic /
    /// use-after-drop). This replaces the RSS-based assertion that was flaky in CI.
    #[test]
    fn test_email_struct_drops_large_bodies() {
        let mut emails: Vec<Email> = Vec::new();
        for i in 0..5u32 {
            let body = vec![b'X'; 2 * 1024 * 1024]; // 2 MB each
            emails.push(Email {
                uid: i,
                flags: vec!["\\Seen".to_string()],
                internal_date: None,
                envelope: None,
                body: Some(body.clone()),
                mime_parts: vec![],
                text_body: Some(String::from_utf8_lossy(&body[..64]).to_string()),
                html_body: None,
                attachments: vec![],
            });
        }
        assert_eq!(emails.len(), 5);
        drop(emails);
    }
}
