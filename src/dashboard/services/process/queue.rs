// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Builds the Process queue: reads a folder's mail from the cache and gives each
//! mail its lane, its likely outcome and the folders it could be filed in.

use super::batches::into_batches;
use super::folder_choice::{folder_choices, folder_named_in, is_filing_folder};
use super::reading::{read_mail, MailFacts};
use super::{Lane, ProcessQueue, QueueItem, PROCESS_QUEUE_LIMIT};
use crate::dashboard::services::cache::process_queue::InboxMail;
use crate::dashboard::services::cache::{CacheError, CacheService};
use crate::dashboard::services::mail_search::index_text::body_for_index;
use std::collections::HashMap;

/// How much of a mail's text its queue row shows.
const PREVIEW_CHARS: usize = 400;

/// What the suggestions for one folder's mail are drawn from.
struct FilingKnowledge {
    folders: Vec<String>,
    remembered: HashMap<String, String>,
    sender_folders: HashMap<String, Vec<(String, i64)>>,
}

impl FilingKnowledge {
    fn item(&self, mail: InboxMail) -> QueueItem {
        let body = body_for_index(mail.body_text.as_deref(), mail.body_html.as_deref());
        let address = mail.from_address.clone().unwrap_or_default();
        let sender = address.to_lowercase();
        let reading = read_mail(&MailFacts {
            from_address: &address,
            subject: &mail.subject,
            body: &body,
            triage_bucket: mail.triage_bucket.as_deref(),
        });
        let usual: Vec<(String, i64)> = self
            .sender_folders
            .get(&sender)
            .map(|folders| {
                folders
                    .iter()
                    .filter(|(folder, _)| is_filing_folder(folder))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let named = folder_named_in(&mail.subject, &self.folders);
        let label = mail.from_name.clone().unwrap_or_else(|| address.clone());
        QueueItem {
            id: mail.id,
            uid: mail.uid,
            message_id: mail.message_id,
            subject: mail.subject,
            from_name: mail.from_name,
            from_address: mail.from_address,
            date: mail.date,
            has_attachments: mail.has_attachments,
            preview: body.chars().take(PREVIEW_CHARS).collect(),
            lane: reading.lane,
            outcome: reading.outcome,
            reason: reading.reason,
            folders: folder_choices(
                self.remembered.get(&sender).map(String::as_str),
                &usual,
                named.as_deref(),
                &label,
            ),
            odd_one: false,
        }
    }
}

/// The mail of `folder` sorted into the one-at-a-time lane and the batches.
pub async fn build_queue(
    cache: &CacheService,
    account_id: &str,
    folder: &str,
) -> Result<ProcessQueue, CacheError> {
    let knowledge = FilingKnowledge {
        folders: cache.folder_names(account_id).await?,
        remembered: cache.remembered_folders(account_id).await?,
        sender_folders: cache.sender_folders(account_id, folder).await?,
    };
    let mails = cache
        .mail_to_process(account_id, folder, PROCESS_QUEUE_LIMIT)
        .await?;
    let (one_at_a_time, batched): (Vec<QueueItem>, Vec<QueueItem>) = mails
        .into_iter()
        .map(|mail| knowledge.item(mail))
        .partition(|item| item.lane == Lane::OneAtATime);
    Ok(ProcessQueue {
        one_at_a_time,
        batches: into_batches(batched),
    })
}
