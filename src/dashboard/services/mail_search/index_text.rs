// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The text of one email as the search index stores it.

use super::html_text::html_to_text;

/// The key of an attachment's name in the `attachment_parts` JSON.
const ATTACHMENT_FILENAME_KEY: &str = "filename";

/// The searchable columns of one email.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IndexedText {
    pub subject: String,
    pub sender: String,
    pub recipients: String,
    pub body: String,
    pub attachments: String,
}

/// The stored columns of an email that the index is built from.
#[derive(Debug, Clone, Default)]
pub struct EmailSource {
    pub subject: Option<String>,
    pub from_name: Option<String>,
    pub from_address: Option<String>,
    /// JSON array of addresses.
    pub to_addresses: Option<String>,
    /// JSON array of addresses.
    pub cc_addresses: Option<String>,
    pub body_text: Option<String>,
    pub body_html: Option<String>,
    /// JSON array of `{"filename", ...}` objects.
    pub attachment_parts: Option<String>,
}

pub fn indexed_text(source: &EmailSource) -> IndexedText {
    IndexedText {
        subject: source.subject.clone().unwrap_or_default(),
        sender: join_words(&[source.from_name.as_deref(), source.from_address.as_deref()]),
        recipients: join_words(&[
            Some(&addresses_text(source.to_addresses.as_deref())),
            Some(&addresses_text(source.cc_addresses.as_deref())),
        ]),
        body: body_for_index(source.body_text.as_deref(), source.body_html.as_deref()),
        attachments: attachment_names(source.attachment_parts.as_deref()).join(" "),
    }
}

/// The plain-text body, or the words of the HTML body when the mail has no plain text.
pub fn body_for_index(body_text: Option<&str>, body_html: Option<&str>) -> String {
    match body_text.map(str::trim).filter(|text| !text.is_empty()) {
        Some(text) => text.to_string(),
        None => body_html.map(html_to_text).unwrap_or_default(),
    }
}

/// The file names in an `attachment_parts` JSON value; none when it is missing or malformed.
pub fn attachment_names(attachment_parts: Option<&str>) -> Vec<String> {
    attachment_parts
        .and_then(|json| serde_json::from_str::<Vec<serde_json::Value>>(json).ok())
        .unwrap_or_default()
        .iter()
        .filter_map(|part| part.get(ATTACHMENT_FILENAME_KEY)?.as_str())
        .map(str::to_string)
        .collect()
}

fn addresses_text(addresses_json: Option<&str>) -> String {
    addresses_json
        .and_then(|json| serde_json::from_str::<Vec<String>>(json).ok())
        .unwrap_or_default()
        .join(" ")
}

fn join_words(words: &[Option<&str>]) -> String {
    words
        .iter()
        .flatten()
        .map(|word| word.trim())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
