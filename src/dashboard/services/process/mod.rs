// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Working through the inbox. Every mail gets a suggestion (what to do with it and
//! where to file it); nothing is filed, sent or handed on until the owner accepts.

pub mod batches;
pub mod folder_choice;
pub mod processor;
pub mod qualities;
pub mod queue;
pub mod reading;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

pub use folder_choice::FolderChoice;
pub use qualities::CardQualities;
pub use reading::{Lane, Outcome};

/// How many of the folder's newest mails one queue holds.
pub const PROCESS_QUEUE_LIMIT: i64 = 200;

/// One mail waiting for a decision, with what is suggested for it.
#[derive(Debug, Clone, Serialize)]
pub struct QueueItem {
    pub id: i64,
    pub uid: u32,
    pub message_id: Option<String>,
    pub subject: String,
    pub from_name: Option<String>,
    pub from_address: Option<String>,
    pub date: Option<DateTime<Utc>>,
    pub has_attachments: bool,
    /// The start of the mail's text.
    pub preview: String,
    pub lane: Lane,
    pub outcome: Outcome,
    /// Why this lane and outcome, in a sentence.
    pub reason: String,
    /// Where to file it, best first. Empty when nothing points to a folder.
    pub folders: Vec<FolderChoice>,
    /// In a batch: this mail does not look like the others of its group.
    pub odd_one: bool,
}

/// Mails of one sender that can be decided with one approval.
#[derive(Debug, Clone, Serialize)]
pub struct Batch {
    /// The sender's address, lower case.
    pub key: String,
    pub label: String,
    pub outcome: Outcome,
    pub folders: Vec<FolderChoice>,
    pub items: Vec<QueueItem>,
}

/// A folder's mail sorted into the two lanes.
#[derive(Debug, Clone, Serialize, Default)]
pub struct ProcessQueue {
    pub one_at_a_time: Vec<QueueItem>,
    pub batches: Vec<Batch>,
}

/// A decision as it was logged.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Decision {
    pub id: i64,
    pub account_id: String,
    pub message_id: Option<String>,
    pub subject: String,
    pub from_address: Option<String>,
    pub from_name: Option<String>,
    pub outcome: String,
    pub from_folder: String,
    pub from_uid: u32,
    pub to_folder: Option<String>,
    pub batch_id: Option<String>,
    pub decided_at: DateTime<Utc>,
    pub undone_at: Option<DateTime<Utc>>,
}

/// Which list a follow-up is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FollowUpKind {
    /// A person owes the owner something.
    Waiting,
    /// The owner means to do something.
    Task,
}

impl FollowUpKind {
    pub fn as_str(self) -> &'static str {
        match self {
            FollowUpKind::Waiting => "waiting",
            FollowUpKind::Task => "task",
        }
    }
}

/// What the owner types when a decision leaves something to keep track of.
#[derive(Debug, Clone, Deserialize, Default, PartialEq)]
pub struct FollowUpInput {
    pub title: String,
    #[serde(default)]
    pub person_name: Option<String>,
    #[serde(default)]
    pub person_address: Option<String>,
    /// YYYY-MM-DD.
    #[serde(default)]
    pub due_on: Option<String>,
    /// More about it, in the owner's words.
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub qualities: CardQualities,
}

impl FollowUpInput {
    /// The same input without blanks: text is trimmed, and a name, address, date or
    /// description of nothing but blanks counts as not given.
    pub fn tidied(self) -> Self {
        Self {
            title: self.title.trim().to_string(),
            person_name: qualities::filled(self.person_name),
            person_address: qualities::filled(self.person_address),
            due_on: qualities::filled(self.due_on),
            notes: qualities::filled(self.notes),
            qualities: self.qualities.tidied(),
        }
    }

    /// Why this cannot be kept, for the owner to read; none when it can. Todo
    /// Tooling refuses a card whose date is not one, so it is refused here first.
    pub fn problem(&self) -> Option<String> {
        if self.title.trim().is_empty() {
            return Some("Say what to keep track of.".to_string());
        }
        if self
            .due_on
            .as_deref()
            .is_some_and(|day| !qualities::is_day(day))
        {
            return Some("The due day is not a date.".to_string());
        }
        self.qualities.problem()
    }
}

/// An entry of the Waiting-for or the Tasks list.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FollowUp {
    pub id: i64,
    pub kind: String,
    pub title: String,
    pub person_name: Option<String>,
    pub person_address: Option<String>,
    pub due_on: Option<String>,
    pub notes: Option<String>,
    pub qualities: CardQualities,
    pub account_id: String,
    pub message_id: Option<String>,
    pub folder: Option<String>,
    pub decision_id: Option<i64>,
    pub todo_task_id: Option<String>,
    pub todo_synced_at: Option<DateTime<Utc>>,
    /// Whether the entry and its card were both done when last compared.
    pub todo_done: Option<bool>,
    pub created_at: DateTime<Utc>,
    pub done_at: Option<DateTime<Utc>>,
}
