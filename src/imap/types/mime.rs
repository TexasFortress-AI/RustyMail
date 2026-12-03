// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! MIME parts, content types and dispositions, and building an Email from a FETCH reply.

use super::*;

/// Represents a MIME part within an email message.
///
/// This struct represents a single part of a MIME multipart message,
/// including its headers, content type, and body content.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MimePart {
    /// Content-Type header information
    pub content_type: ContentType,
    /// Content-Transfer-Encoding (e.g., "7bit", "8bit", "binary", "quoted-printable", "base64")
    pub content_transfer_encoding: Option<String>,
    /// Content-Disposition (e.g., "inline", "attachment")
    pub content_disposition: Option<ContentDisposition>,
    /// Content-ID for referencing this part
    pub content_id: Option<String>,
    /// Content-Description
    pub content_description: Option<String>,
    /// Raw headers for this part
    pub headers: HashMap<String, String>,
    /// Decoded body content as bytes
    pub body: Vec<u8>,
    /// Text content if this part is text-based
    pub text_content: Option<String>,
    /// Child parts for multipart content
    pub parts: Vec<MimePart>,
}

/// Represents a Content-Type header.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentType {
    /// Main type (e.g., "text", "image", "application")
    pub main_type: String,
    /// Sub type (e.g., "plain", "html", "jpeg", "pdf")
    pub sub_type: String,
    /// Parameters (e.g., charset=utf-8, boundary=xyz)
    pub parameters: HashMap<String, String>,
}

impl ContentType {
    /// Returns the full content type as a string (e.g., "text/plain")
    pub fn mime_type(&self) -> String {
        format!("{}/{}", self.main_type, self.sub_type)
    }

    /// Checks if this is a text content type
    pub fn is_text(&self) -> bool {
        self.main_type == "text"
    }

    /// Checks if this is a multipart content type
    pub fn is_multipart(&self) -> bool {
        self.main_type == "multipart"
    }

    /// Gets the charset parameter, defaulting to "utf-8" for text types
    pub fn charset(&self) -> String {
        self.parameters.get("charset").cloned().unwrap_or_else(|| {
            if self.is_text() {
                "utf-8".to_string()
            } else {
                "us-ascii".to_string()
            }
        })
    }

    /// Gets the boundary parameter for multipart types
    pub fn boundary(&self) -> Option<&String> {
        self.parameters.get("boundary")
    }
}

/// Represents a Content-Disposition header.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentDisposition {
    /// Disposition type ("inline", "attachment", etc.)
    pub disposition_type: String,
    /// Parameters (e.g., filename="document.pdf")
    pub parameters: HashMap<String, String>,
}

impl ContentDisposition {
    /// Checks if this is an attachment
    pub fn is_attachment(&self) -> bool {
        self.disposition_type == "attachment"
    }

    /// Gets the filename parameter
    pub fn filename(&self) -> Option<&String> {
        self.parameters.get("filename")
    }
}

impl From<Fetch> for Email {
    fn from(fetch: Fetch) -> Self {
        let uid = fetch.uid.unwrap_or(0);
        // Handle flags - fetch.flags() returns an iterator; deduplicate
        let mut seen_flags = HashSet::new();
        let flags: Vec<String> = fetch
            .flags()
            .map(|f| format!("{:?}", f))
            .filter(|f| seen_flags.insert(f.clone()))
            .collect();

        let envelope = fetch.envelope().map(|env| Envelope {
            date: env
                .date
                .as_ref()
                .map(|d| Email::decode_mime_encoded_text(d)),
            subject: env
                .subject
                .as_ref()
                .map(|s| Email::decode_mime_encoded_text(s)),
            from: env
                .from
                .as_ref()
                .unwrap_or(&vec![])
                .iter()
                .map(Email::convert_address)
                .collect(),
            // Note: sender field exists in async-imap but not in our Envelope struct
            reply_to: env
                .reply_to
                .as_ref()
                .unwrap_or(&vec![])
                .iter()
                .map(Email::convert_address)
                .collect(),
            to: env
                .to
                .as_ref()
                .unwrap_or(&vec![])
                .iter()
                .map(Email::convert_address)
                .collect(),
            cc: env
                .cc
                .as_ref()
                .unwrap_or(&vec![])
                .iter()
                .map(Email::convert_address)
                .collect(),
            bcc: env
                .bcc
                .as_ref()
                .unwrap_or(&vec![])
                .iter()
                .map(Email::convert_address)
                .collect(),
            in_reply_to: env
                .in_reply_to
                .as_ref()
                .map(|s| Email::decode_mime_encoded_text(s)),
            message_id: env
                .message_id
                .as_ref()
                .map(|s| Email::decode_mime_encoded_text(s)),
        });

        let internal_date = fetch.internal_date().map(|d| d.with_timezone(&Utc));

        let body = fetch.body().map(|b| b.to_vec());

        // Parse MIME content if body is available
        let (mime_parts, text_body, html_body, attachments) = if let Some(body_bytes) = &body {
            Email::parse_mime_content(body_bytes).unwrap_or_else(|_| {
                // If MIME parsing fails, return empty structures
                (Vec::new(), None, None, Vec::new())
            })
        } else {
            (Vec::new(), None, None, Vec::new())
        };

        Self {
            uid,
            flags,
            internal_date,
            envelope,
            body,
            mime_parts,
            text_body,
            html_body,
            attachments,
        }
    }
}
