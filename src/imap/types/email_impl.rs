// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Email: reading headers, bodies and attachments from a parsed message.

use super::*;

impl Email {
    /// Decode MIME RFC 2047 encoded text (e.g., "=?UTF-8?q?Subject_line?=")
    pub(super) fn decode_mime_encoded_text(bytes: &[u8]) -> String {
        let raw = String::from_utf8_lossy(bytes);

        // Check if this looks like MIME encoded text
        if raw.contains("=?") && raw.contains("?=") {
            // Parse as a simple header to decode MIME encoded words
            if let Some(message) = mail_parser::MessageParser::default()
                .parse(format!("Subject: {}\r\n\r\n", raw).as_bytes())
            {
                if let Some(subject) = message.subject() {
                    return subject.to_string();
                }
            }
        }

        // Fallback to raw string if not MIME encoded or decoding fails
        raw.to_string()
    }

    pub fn from_fetch(fetch: &Fetch) -> Result<Self, ImapError> {
        // Handle flags - fetch.flags() returns an iterator; deduplicate
        let mut seen_flags = HashSet::new();
        let flags: Vec<String> = fetch
            .flags()
            .map(|f| format!("{:?}", f))
            .filter(|f| seen_flags.insert(f.clone()))
            .collect();
        let body = fetch.body().map(|b| b.to_vec());
        let parsed_message = body
            .as_ref()
            .and_then(|body_bytes| mail_parser::MessageParser::default().parse(body_bytes));
        let envelope = fetch
            .envelope()
            .map(|env| Envelope {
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
                    .map(Self::convert_address)
                    .collect(),
                // Note: sender field exists in async-imap but not in our Envelope struct
                reply_to: env
                    .reply_to
                    .as_ref()
                    .unwrap_or(&vec![])
                    .iter()
                    .map(Self::convert_address)
                    .collect(),
                to: env
                    .to
                    .as_ref()
                    .unwrap_or(&vec![])
                    .iter()
                    .map(Self::convert_address)
                    .collect(),
                cc: env
                    .cc
                    .as_ref()
                    .unwrap_or(&vec![])
                    .iter()
                    .map(Self::convert_address)
                    .collect(),
                bcc: env
                    .bcc
                    .as_ref()
                    .unwrap_or(&vec![])
                    .iter()
                    .map(Self::convert_address)
                    .collect(),
                in_reply_to: env
                    .in_reply_to
                    .as_ref()
                    .map(|s| Email::decode_mime_encoded_text(s)),
                message_id: env
                    .message_id
                    .as_ref()
                    .map(|s| Email::decode_mime_encoded_text(s)),
            })
            .or_else(|| parsed_message.as_ref().map(Self::envelope_from_message));

        // async-imap already parses INTERNALDATE; its Display form is not RFC 2822.
        let internal_date = fetch.internal_date().map(|dt| dt.with_timezone(&Utc));

        // Parse MIME content if body is available
        let (mime_parts, text_body, html_body, attachments) = if let Some(body_bytes) = &body {
            Self::parse_mime_content(body_bytes)?
        } else {
            (Vec::new(), None, None, Vec::new())
        };

        Ok(Self {
            uid: fetch.uid.unwrap_or(0),
            flags,
            internal_date,
            envelope,
            body,
            mime_parts,
            text_body,
            html_body,
            attachments,
        })
    }

    pub(super) fn convert_address(
        addr: &async_imap::imap_proto::Address,
    ) -> crate::imap::types::Address {
        crate::imap::types::Address {
            name: addr
                .name
                .as_ref()
                .map(|s| Email::decode_mime_encoded_text(s)),
            // Note: async-imap Address has route field but our Address doesn't
            mailbox: addr
                .mailbox
                .as_ref()
                .map(|s| Email::decode_mime_encoded_text(s)),
            host: addr
                .host
                .as_ref()
                .map(|s| Email::decode_mime_encoded_text(s)),
        }
    }

    fn envelope_from_message(message: &mail_parser::Message<'_>) -> Envelope {
        Envelope {
            date: message.date().map(|date| date.to_rfc3339()),
            subject: message.subject().map(|subject| subject.to_string()),
            from: Self::convert_header_addresses(message.from()),
            to: Self::convert_header_addresses(message.to()),
            cc: Self::convert_header_addresses(message.cc()),
            bcc: Vec::new(),
            reply_to: Self::convert_header_addresses(message.reply_to()),
            in_reply_to: message
                .in_reply_to()
                .as_text()
                .map(|value| value.to_string()),
            message_id: message.message_id().map(|value| value.to_string()),
        }
    }

    fn convert_header_addresses(
        value: Option<&mail_parser::Address<'_>>,
    ) -> Vec<crate::imap::types::Address> {
        value
            .map(|addresses| {
                addresses
                    .iter()
                    .map(Self::convert_mail_parser_address)
                    .collect()
            })
            .unwrap_or_default()
    }

    fn convert_mail_parser_address(addr: &mail_parser::Addr<'_>) -> crate::imap::types::Address {
        let (mailbox, host) = addr
            .address
            .as_deref()
            .and_then(|address| address.rsplit_once('@'))
            .map(|(mailbox, host)| (Some(mailbox.to_string()), Some(host.to_string())))
            .unwrap_or_else(|| {
                (
                    addr.address.as_ref().map(|address| address.to_string()),
                    None,
                )
            });

        crate::imap::types::Address {
            name: addr.name.as_ref().map(|name| name.to_string()),
            mailbox,
            host,
        }
    }

    /// Parses MIME content from raw email body
    pub(super) fn parse_mime_content(
        body_bytes: &[u8],
    ) -> Result<(Vec<MimePart>, Option<String>, Option<String>, Vec<MimePart>), ImapError> {
        use mail_parser::MessageParser;

        // Parse the email message
        let message = MessageParser::default()
            .parse(body_bytes)
            .ok_or_else(|| ImapError::Parse("Failed to parse email message".to_string()))?;

        let mut mime_parts = Vec::new();

        let mut attachments = Vec::new();

        // Extract text and HTML bodies directly from the message
        let text_body = message.body_text(0).map(|s| s.to_string());
        let html_body = message.body_html(0).map(|s| s.to_string());

        // DEBUG: Log part count and attachment count
        debug!(
            "Email MIME parsing: {} total parts, {} attachments",
            message.parts.len(),
            message.attachment_count()
        );

        // Process ALL parts, not just attachments
        for (i, part) in message.parts.iter().enumerate() {
            use mail_parser::MimeHeaders;

            debug!(
                "  Part {}: content_type={:?}, attachment_name={:?}",
                i,
                part.content_type().map(|ct| format!(
                    "{}/{}",
                    ct.c_type,
                    ct.c_subtype.as_ref().unwrap_or(&"unknown".into())
                )),
                part.attachment_name()
            );

            // Check if this part should be treated as an attachment
            // Parts with filenames are attachments
            let is_attachment = part.attachment_name().is_some();

            if is_attachment && i > 0 {
                // Skip part 0 which is usually the message itself
                debug!("    -> Treating as attachment");
                let mime_part = Self::create_attachment_mime_part(part);
                attachments.push(mime_part.clone());
                mime_parts.push(mime_part);
            }
        }

        debug!("Parsed {} attachments from email", attachments.len());

        Ok((mime_parts, text_body, html_body, attachments))
    }

    /// Create a MIME part from an attachment
    #[allow(dead_code)]
    fn create_attachment_mime_part(attachment: &mail_parser::MessagePart) -> MimePart {
        use mail_parser::MimeHeaders;

        // Get content type information
        let content_type = if let Some(ct) = attachment.content_type() {
            ContentType {
                main_type: ct.c_type.to_string(),
                sub_type: ct
                    .c_subtype
                    .as_ref()
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| "octet-stream".to_string()),
                parameters: HashMap::new(), // TODO: Extract parameters from mail_parser::ContentType
            }
        } else {
            ContentType {
                main_type: "application".to_string(),
                sub_type: "octet-stream".to_string(),
                parameters: HashMap::new(),
            }
        };

        // Get content disposition
        let content_disposition = attachment.attachment_name().map(|name| ContentDisposition {
            disposition_type: "attachment".to_string(),
            parameters: {
                let mut params = HashMap::new();
                params.insert("filename".to_string(), name.to_string());
                params
            },
        });

        // Get the body content
        let body = attachment.contents().to_vec();

        // Extract headers (simplified)
        let mut headers = HashMap::new();
        if let Some(name) = attachment.attachment_name() {
            headers.insert(
                "Content-Disposition".to_string(),
                format!("attachment; filename=\"{}\"", name),
            );
        }

        // Try to decode text content if it's a text type
        let text_content = if content_type.is_text() {
            String::from_utf8(body.clone()).ok()
        } else {
            None
        };

        MimePart {
            content_type,
            content_transfer_encoding: None, // Could be extracted from headers
            content_disposition,
            content_id: None,          // Could be extracted from headers
            content_description: None, // Could be extracted from headers
            headers,
            body,
            text_content,
            parts: Vec::new(), // Attachments don't have nested parts in this context
        }
    }

    /// Parse content type from header string (simplified version)
    #[allow(dead_code)]
    fn parse_content_type_from_header(header: &str) -> ContentType {
        let mut parts = header.split(';');
        let mime_type = parts.next().unwrap_or("application/octet-stream").trim();
        let mut type_parts = mime_type.split('/');
        let main_type = type_parts.next().unwrap_or("application").to_string();
        let sub_type = type_parts.next().unwrap_or("octet-stream").to_string();

        let mut parameters = HashMap::new();
        for param in parts {
            if let Some((key, value)) = param.split_once('=') {
                let key = key.trim().to_string();
                let value = value.trim().trim_matches('"').to_string();
                parameters.insert(key, value);
            }
        }

        ContentType {
            main_type,
            sub_type,
            parameters,
        }
    }
}
