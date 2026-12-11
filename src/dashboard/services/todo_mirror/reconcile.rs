// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! One pass over the two lists that brings them and Todo Tooling into step.

use super::board::{BoardError, NewCard, TaskBoard};
use super::connection;
use crate::dashboard::services::cache::{CacheError, CacheService};
use crate::dashboard::services::encryption::CredentialEncryption;
use crate::dashboard::services::process::{FollowUp, FollowUpKind};
use serde::Serialize;
use std::sync::Arc;
use tokio::sync::Mutex;

/// The note left on a card whose entry was taken back with an undo.
const UNDONE_NOTE: &str = "Undone in Local Mail.";
/// What a link to an entry starts with, e.g. `localmail://entry/`. The app that
/// wraps the server sets it; the entry's number is put after it.
const ENTRY_LINK_VAR: &str = "FOLLOW_UP_LINK_PREFIX";

/// Two passes at once could each make a card for the same entry.
static ONE_PASS_AT_A_TIME: Mutex<()> = Mutex::const_new(());

/// What a pass did.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct MirrorReport {
    /// Entries that got a card.
    pub created: usize,
    /// Entries or cards that were brought into step.
    pub changed: usize,
    /// What could not be done, an entry per line; it is tried again next pass.
    pub failed: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
enum StepError {
    #[error("{0}")]
    Board(#[from] BoardError),
    #[error("{0}")]
    Cache(#[from] CacheError),
}

enum Step {
    Created,
    Changed,
    Unchanged,
}

/// Whether an entry and its card are done, given what each says now and what both
/// said when last compared: the side that changed since then is followed.
pub fn merged_done(local: bool, remote: bool, last_agreed: bool) -> bool {
    if local != last_agreed {
        local
    } else {
        remote
    }
}

/// The card an entry gets. A waiting entry waits on its person, with its date as
/// the day to follow up; a task's date is its deadline. The notes are the owner's
/// description and where the mail was filed. With `link_prefix` the card also
/// carries a link that opens the entry in the app, which Todo Tooling draws as a
/// button. The link names only the entry: no mail goes along.
pub fn new_card(entry: &FollowUp, link_prefix: Option<&str>) -> NewCard {
    let is_waiting = entry.kind == FollowUpKind::Waiting.as_str();
    let source = match &entry.folder {
        Some(folder) => format!("From a mail in Local Mail, filed in {folder}."),
        None => "From a mail in Local Mail.".to_string(),
    };
    let notes = match &entry.notes {
        Some(description) => format!("{description}\n\n{source}"),
        None => source,
    };
    let dated = |wanted: bool| entry.due_on.clone().filter(|_| wanted);
    let qualities = entry.qualities.clone();
    NewCard {
        title: entry.title.clone(),
        notes,
        due: dated(!is_waiting),
        waiting_on: entry.person_name.clone().filter(|_| is_waiting),
        follow_up: dated(is_waiting),
        planned: qualities.planned_on,
        flagged: qualities.flagged,
        energy: qualities.energy,
        estimate_minutes: qualities.estimate_minutes,
        tags: qualities.tags,
        gain: qualities.gain,
        source_link: link_prefix.map(|prefix| format!("{prefix}{}", entry.id)),
    }
}

pub struct TodoMirror {
    cache: Arc<CacheService>,
    board: Arc<dyn TaskBoard>,
    /// What a link that opens an entry in the app starts with; none leaves cards
    /// without a link, as for a server no app is wrapped around.
    entry_link_prefix: Option<String>,
}

impl TodoMirror {
    pub fn new(cache: Arc<CacheService>, board: Arc<dyn TaskBoard>) -> Self {
        Self {
            cache,
            board,
            entry_link_prefix: None,
        }
    }

    /// The same mirror, whose new cards link back to their entry.
    pub fn with_entry_links(mut self, prefix: Option<String>) -> Self {
        self.entry_link_prefix = prefix.filter(|prefix| !prefix.trim().is_empty());
        self
    }

    /// The mirror to the Todo Tooling that is connected now; none when none is.
    pub async fn connected(cache: Arc<CacheService>) -> Option<Self> {
        let board = connection::board(&cache, &CredentialEncryption::new()).await?;
        Some(Self::new(cache, Arc::new(board)).with_entry_links(std::env::var(ENTRY_LINK_VAR).ok()))
    }

    /// Brings every entry that may be out of step into step. Stops at the first
    /// entry Todo Tooling cannot be reached for: the rest would only wait in turn.
    pub async fn sync(&self) -> Result<MirrorReport, CacheError> {
        let _pass = ONE_PASS_AT_A_TIME.lock().await;
        let mut report = MirrorReport::default();
        for entry in self.cache.follow_ups_to_mirror().await? {
            match self.bring_into_step(&entry).await {
                Ok(Step::Created) => report.created += 1,
                Ok(Step::Changed) => report.changed += 1,
                Ok(Step::Unchanged) => {}
                Err(error) => {
                    let is_unreachable =
                        matches!(error, StepError::Board(BoardError::Unreachable(_)));
                    report.failed.push(format!("{}: {}", entry.title, error));
                    if is_unreachable {
                        break;
                    }
                }
            }
        }
        Ok(report)
    }

    /// Completes the card of an entry that no longer exists here.
    pub async fn retire(&self, card_id: &str) -> Result<(), BoardError> {
        self.board
            .set_done(card_id, true, Some(UNDONE_NOTE))
            .await?;
        Ok(())
    }

    async fn bring_into_step(&self, entry: &FollowUp) -> Result<Step, StepError> {
        let Some(card_id) = &entry.todo_task_id else {
            let card = self
                .board
                .create(&new_card(entry, self.entry_link_prefix.as_deref()))
                .await?;
            self.cache.note_mirrored(entry.id, &card.id).await?;
            return Ok(Step::Created);
        };
        let card = self.board.card(card_id).await?;
        let local_done = entry.done_at.is_some();
        // A card dropped there is closed for good: its entry closes with it, and the
        // card is left as it is, since completing it would leave it both.
        let done =
            card.dropped || merged_done(local_done, card.done, entry.todo_done.unwrap_or(false));
        let is_card_behind = !card.dropped && card.done != done;
        if is_card_behind {
            self.board.set_done(card_id, done, None).await?;
        }
        // Titles and dates can only be changed in Todo Tooling, so its word stands.
        // A waiting entry's date is its follow-up day, which a card does not answer.
        let is_task = entry.kind == FollowUpKind::Task.as_str();
        let title = if card.title.is_empty() {
            &entry.title
        } else {
            &card.title
        };
        let due_on = if is_task { &card.due } else { &entry.due_on };
        let is_changed = is_card_behind
            || local_done != done
            || title != &entry.title
            || due_on != &entry.due_on;
        self.cache
            .apply_card(entry.id, title, due_on.as_deref(), done)
            .await?;
        Ok(if is_changed {
            Step::Changed
        } else {
            Step::Unchanged
        })
    }
}
