// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Searching the cached mail: what is asked for and what comes back.
//! The queries themselves are `CacheService` methods (cache/mail_search.rs).

pub mod answer;
pub mod conversations;
pub mod html_text;
pub mod index_text;
pub mod marked_text;
pub mod query;

use chrono::{DateTime, Utc};
use marked_text::TextPart;
use serde::Serialize;

/// Conversations returned when the caller names no limit.
pub const DEFAULT_CONVERSATION_LIMIT: usize = 50;
/// The most conversations one search returns, whatever the caller asks for.
pub const MAX_CONVERSATION_LIMIT: usize = 200;

/// One search: the typed text plus the filter chips.
#[derive(Debug, Clone, Default)]
pub struct MailSearchRequest {
    pub query: String,
    /// One account, or every account when `None`.
    pub account_id: Option<String>,
    /// A folder and everything under it.
    pub folder: Option<String>,
    /// An email address: mail from it, or to it.
    pub person: Option<String>,
    pub since: Option<DateTime<Utc>>,
    pub has_attachment: bool,
    pub limit: usize,
}

/// One email that matched.
#[derive(Debug, Clone, Serialize)]
pub struct MailHit {
    pub id: i64,
    pub uid: u32,
    pub account_id: String,
    pub folder: String,
    pub message_id: Option<String>,
    /// The subject with the matched words marked.
    pub subject: Vec<TextPart>,
    pub from_name: Option<String>,
    pub from_address: Option<String>,
    pub date: Option<DateTime<Utc>>,
    pub has_attachments: bool,
    pub attachment_names: Vec<String>,
    /// The part of the body around the match, with the matched words marked.
    pub snippet: Vec<TextPart>,
}

/// The matching mails of one conversation, represented by the best of them.
#[derive(Debug, Clone, Serialize)]
pub struct Conversation {
    pub key: String,
    pub matching_mails: usize,
    pub top: MailHit,
}

#[derive(Debug, Clone, Serialize)]
pub struct MailSearchResults {
    pub terms: Vec<String>,
    pub is_question: bool,
    /// Matching mails counted, across all conversations.
    pub total_mails: usize,
    /// More mail matched than was looked at; the best matches are still first.
    pub truncated: bool,
    pub conversations: Vec<Conversation>,
}

/// A folder and how much of a person's mail it holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PersonFolder {
    pub account_id: String,
    pub folder: String,
    pub mails: i64,
}

/// Everything to and from one address, summed up.
#[derive(Debug, Clone, Serialize)]
pub struct PersonSummary {
    pub address: String,
    pub name: Option<String>,
    pub mails_from: i64,
    pub mails_to: i64,
    pub first: Option<DateTime<Utc>>,
    pub latest: Option<DateTime<Utc>>,
    pub folders: Vec<PersonFolder>,
}
