// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What the mirror needs from Todo Tooling, and how its answers are read.

use async_trait::async_trait;
use serde_json::{json, Value};

/// The status Todo Tooling gives a card that is done.
const STATUS_COMPLETED: &str = "completed";
/// The status Todo Tooling gives a card its owner gave up on.
const STATUS_DROPPED: &str = "dropped";

/// A card to be made in Todo Tooling.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NewCard {
    pub title: String,
    pub notes: String,
    /// A hard deadline, YYYY-MM-DD.
    pub due: Option<String>,
    /// The person the card waits on.
    pub waiting_on: Option<String>,
    /// The day to follow up with that person, YYYY-MM-DD.
    pub follow_up: Option<String>,
    /// The day the owner means to work on it, YYYY-MM-DD.
    pub planned: Option<String>,
    pub flagged: bool,
    pub energy: Option<String>,
    pub estimate_minutes: Option<u32>,
    pub tags: Vec<String>,
    /// What doing it gains the owner, in their own words.
    pub gain: Option<String>,
    /// A link that opens the card's entry in the app, e.g. `rustymail://entry/12`.
    /// Todo Tooling draws it as a button, and refuses a link of any other kind.
    pub source_link: Option<String>,
}

/// What the mirror reads of a card.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub id: String,
    pub title: String,
    pub due: Option<String>,
    pub done: bool,
    /// Given up on there: closed without being done, and not to be completed.
    pub dropped: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum BoardError {
    #[error("Todo Tooling could not be reached: {0}")]
    Unreachable(String),
    #[error("Todo Tooling refused: {0}")]
    Refused(String),
    #[error("Todo Tooling's answer could not be read: {0}")]
    Unreadable(String),
}

/// Todo Tooling as the mirror uses it.
#[async_trait]
pub trait TaskBoard: Send + Sync {
    async fn create(&self, card: &NewCard) -> Result<Card, BoardError>;
    async fn card(&self, id: &str) -> Result<Card, BoardError>;
    /// Completes the card, or with `done` false reopens it.
    async fn set_done(&self, id: &str, done: bool, note: Option<&str>) -> Result<Card, BoardError>;
}

/// The arguments of Todo Tooling's `capture` tool for a new card. Only what is set
/// is sent: a card with nothing but a title lands in the Inbox there.
pub fn capture_arguments(card: &NewCard) -> Value {
    let mut arguments = json!({ "title": card.title, "notes": card.notes });
    let optional = [
        ("due", &card.due),
        ("waiting_on", &card.waiting_on),
        ("follow_up", &card.follow_up),
        ("planned", &card.planned),
        ("energy", &card.energy),
        ("gain", &card.gain),
        ("source_link", &card.source_link),
    ];
    for (key, value) in optional {
        if let Some(value) = value {
            arguments[key] = json!(value);
        }
    }
    if card.flagged {
        arguments["flagged"] = json!(true);
    }
    if let Some(minutes) = card.estimate_minutes {
        arguments["estimate_minutes"] = json!(minutes);
    }
    if !card.tags.is_empty() {
        arguments["tags"] = json!(card.tags);
    }
    arguments
}

/// Reads a card out of what `capture`, `get_task` and `complete_task` answer.
pub fn card_from(answer: &Value) -> Result<Card, BoardError> {
    let text = |key: &str| answer.get(key).and_then(Value::as_str).map(str::to_string);
    let id = text("id").ok_or_else(|| BoardError::Unreadable("it names no card".to_string()))?;
    let status = text("status");
    Ok(Card {
        id,
        title: text("title").unwrap_or_default(),
        due: text("due"),
        done: text("completed_at").is_some() || status.as_deref() == Some(STATUS_COMPLETED),
        dropped: status.as_deref() == Some(STATUS_DROPPED),
    })
}
