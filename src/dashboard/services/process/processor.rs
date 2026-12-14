// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Carries out what the owner decided for a mail (or a batch of them): moves it,
//! logs the decision, remembers the folder, notes the follow-up. And undoes it.

use super::folder_choice::trash_folder;
use super::{Decision, FollowUpInput, FollowUpKind, Outcome};
use crate::dashboard::services::cache::follow_ups::FollowUpSource;
use crate::dashboard::services::cache::mail_decisions::NewDecision;
use crate::dashboard::services::cache::{CacheError, CacheService, CachedEmail};
use crate::dashboard::services::email::{EmailService, EmailServiceError};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ProcessError {
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    NotFound(String),
    #[error(transparent)]
    Cache(#[from] CacheError),
    #[error(transparent)]
    Mail(#[from] EmailServiceError),
}

/// What the owner accepted for one mail, or for several mails at once.
#[derive(Debug, Clone, Deserialize)]
pub struct DecideRequest {
    pub account_id: String,
    /// The folder the mails are in.
    pub folder: String,
    pub uids: Vec<u32>,
    pub outcome: Outcome,
    /// Where to file them. Left out, the mails stay where they are.
    #[serde(default)]
    pub to_folder: Option<String>,
    /// Make `to_folder` first: it does not exist yet.
    #[serde(default)]
    pub create_folder: bool,
    /// Remember `to_folder` for the sender's next mail.
    #[serde(default)]
    pub remember: bool,
    /// What to keep track of afterwards.
    #[serde(default)]
    pub follow_up: Option<FollowUpInput>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Decided {
    pub decision_ids: Vec<i64>,
    /// Set when several mails were decided together: undoes them together.
    pub batch_id: Option<String>,
    pub to_folder: Option<String>,
    pub follow_up_id: Option<i64>,
}

pub struct MailProcessor<'a> {
    cache: &'a CacheService,
    email: &'a EmailService,
}

impl<'a> MailProcessor<'a> {
    pub fn new(cache: &'a CacheService, email: &'a EmailService) -> Self {
        Self { cache, email }
    }

    pub async fn decide(&self, request: &DecideRequest) -> Result<Decided, ProcessError> {
        if request
            .follow_up
            .as_ref()
            .is_some_and(|f| f.title.trim().is_empty())
        {
            return Err(ProcessError::Invalid(
                "Say what to keep track of.".to_string(),
            ));
        }
        // Read before moving: the cache forgets a mail once it has left its folder.
        let mails = self.mails(request).await?;
        let to_folder = self.destination(request).await?;
        if let Some(folder) = &to_folder {
            self.move_mails(request, folder).await?;
        }
        let batch_id = (mails.len() > 1).then(|| uuid::Uuid::new_v4().to_string());
        let mut decision_ids = Vec::with_capacity(mails.len());
        for mail in &mails {
            let decision = NewDecision {
                account_id: &request.account_id,
                message_id: mail.message_id.as_deref(),
                subject: mail.subject.as_deref().unwrap_or_default(),
                from_address: mail.from_address.as_deref(),
                from_name: mail.from_name.as_deref(),
                outcome: request.outcome.as_str(),
                from_folder: &request.folder,
                from_uid: mail.uid,
                to_folder: to_folder.as_deref(),
                batch_id: batch_id.as_deref(),
            };
            decision_ids.push(self.cache.record_decision(&decision).await?);
        }
        self.remember(request, &mails[0], to_folder.as_deref())
            .await?;
        let follow_up_id = self
            .note_follow_up(request, &mails[0], to_folder.as_deref(), decision_ids[0])
            .await?;
        Ok(Decided {
            decision_ids,
            batch_id,
            to_folder,
            follow_up_id,
        })
    }

    /// Puts the mail back where it was and takes the decision's follow-up off its list.
    pub async fn undo(&self, decision: &Decision) -> Result<(), ProcessError> {
        if decision.undone_at.is_some() {
            return Err(ProcessError::Invalid(
                "This was already undone.".to_string(),
            ));
        }
        if let Some(to_folder) = &decision.to_folder {
            let message_id = decision.message_id.as_deref().ok_or_else(|| {
                ProcessError::Invalid(
                    "This mail has no Message-ID, so it cannot be found again to move back."
                        .to_string(),
                )
            })?;
            self.email
                .move_by_message_id_for_account(
                    message_id,
                    to_folder,
                    &decision.from_folder,
                    &decision.account_id,
                )
                .await?;
        }
        self.cache.mark_decision_undone(decision.id).await?;
        Ok(())
    }

    async fn mails(&self, request: &DecideRequest) -> Result<Vec<CachedEmail>, ProcessError> {
        if request.uids.is_empty() {
            return Err(ProcessError::Invalid("No mail was named.".to_string()));
        }
        let mut mails = Vec::with_capacity(request.uids.len());
        for &uid in &request.uids {
            let mail = self
                .cache
                .get_email_by_uid_for_account(&request.folder, uid, &request.account_id)
                .await?
                .ok_or_else(|| {
                    ProcessError::NotFound(format!(
                        "Mail {uid} is no longer in {}.",
                        request.folder
                    ))
                })?;
            mails.push(mail);
        }
        Ok(mails)
    }

    /// The folder the mails go to, made first if asked. None: they stay.
    async fn destination(&self, request: &DecideRequest) -> Result<Option<String>, ProcessError> {
        if request.outcome == Outcome::Trash {
            let tree = self
                .email
                .folder_tree_for_account(&request.account_id)
                .await?;
            let trash = trash_folder(&tree).ok_or_else(|| {
                ProcessError::Invalid("This account has no trash folder.".to_string())
            })?;
            if trash == request.folder {
                return Err(ProcessError::Invalid(
                    "The mail is already in Trash.".to_string(),
                ));
            }
            return Ok(Some(trash));
        }
        let folders = self.cache.folder_names(&request.account_id).await?;
        let wanted = request.to_folder.as_deref().map(str::trim).unwrap_or("");
        if wanted.is_empty() {
            return match request.outcome {
                Outcome::File => Err(ProcessError::Invalid(
                    "Choose a folder to file this in.".to_string(),
                )),
                _ => Ok(None),
            };
        }
        if wanted == request.folder {
            return Err(ProcessError::Invalid(format!(
                "The mail is already in {wanted}."
            )));
        }
        if !folders.iter().any(|folder| folder == wanted) {
            if !request.create_folder {
                return Err(ProcessError::NotFound(format!(
                    "There is no folder {wanted}."
                )));
            }
            self.email
                .create_folder_for_account(wanted, &request.account_id)
                .await?;
            self.cache
                .get_or_create_folder_for_account(wanted, &request.account_id)
                .await?;
        }
        Ok(Some(wanted.to_string()))
    }

    async fn move_mails(&self, request: &DecideRequest, to: &str) -> Result<(), ProcessError> {
        if let [uid] = request.uids[..] {
            self.email
                .atomic_move_message_for_account(uid, &request.folder, to, &request.account_id)
                .await?;
        } else {
            self.email
                .atomic_batch_move_for_account(
                    &request.uids,
                    &request.folder,
                    to,
                    &request.account_id,
                )
                .await?;
        }
        Ok(())
    }

    async fn remember(
        &self,
        request: &DecideRequest,
        mail: &CachedEmail,
        to_folder: Option<&str>,
    ) -> Result<(), ProcessError> {
        if let (true, Some(folder), Some(sender)) =
            (request.remember, to_folder, mail.from_address.as_deref())
        {
            self.cache
                .remember_folder(&request.account_id, sender, folder)
                .await?;
        }
        Ok(())
    }

    async fn note_follow_up(
        &self,
        request: &DecideRequest,
        mail: &CachedEmail,
        to_folder: Option<&str>,
        decision_id: i64,
    ) -> Result<Option<i64>, ProcessError> {
        let Some(input) = &request.follow_up else {
            return Ok(None);
        };
        let source = FollowUpSource {
            account_id: &request.account_id,
            message_id: mail.message_id.as_deref(),
            folder: Some(to_folder.unwrap_or(&request.folder)),
            decision_id: Some(decision_id),
        };
        let kind = follow_up_kind(request.outcome);
        Ok(Some(self.cache.add_follow_up(kind, input, &source).await?))
    }
}

/// A mail handed to someone, or answered, leaves the owner waiting on them; any
/// other leaves the owner something to do.
pub fn follow_up_kind(outcome: Outcome) -> FollowUpKind {
    match outcome {
        Outcome::Delegate | Outcome::Forward | Outcome::Respond => FollowUpKind::Waiting,
        Outcome::File | Outcome::Defer | Outcome::Trash => FollowUpKind::Task,
    }
}
