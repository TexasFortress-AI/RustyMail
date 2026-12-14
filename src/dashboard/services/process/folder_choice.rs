// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Where a mail could be filed, and why: the folder the owner asked to remember for
//! its sender, the folders the sender's earlier mail is in, and a folder the mail names.

use crate::imap::special_folders::{find_special_folder, SpecialFolder, SpecialUse};
use crate::imap::types::Folder;
use serde::Serialize;
use std::collections::HashSet;

/// How many folders are suggested for one mail.
pub const MAX_FOLDER_CHOICES: usize = 3;
/// How many of a sender's most used folders are considered.
pub const USUAL_FOLDERS: usize = 2;
/// A word shorter than this says too little to tie a mail to a folder.
const MIN_NAMING_WORD: usize = 4;
/// Folders mail is never filed in: where it arrives and what the mail program keeps.
const NOT_FOR_FILING: &[&str] = &[
    "inbox",
    "sent",
    "sent items",
    "sent mail",
    "sent messages",
    "drafts",
    "trash",
    "deleted items",
    "deleted messages",
    "bin",
    "junk",
    "junk email",
    "spam",
    "outbox",
];
const TRASH_NAMES: &[&str] = &["trash", "deleted items", "deleted messages", "bin"];
const FOLDER_DELIMITERS: [char; 2] = ['/', '.'];

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FolderChoice {
    pub folder: String,
    pub reason: String,
    /// The owner asked for this folder to be suggested for the sender.
    pub remembered: bool,
}

fn last_part(folder: &str) -> String {
    folder
        .rsplit(FOLDER_DELIMITERS)
        .next()
        .unwrap_or(folder)
        .trim()
        .to_lowercase()
}

/// Whether mail can be filed in `folder` (it is not the inbox or a folder the mail
/// program keeps for itself).
pub fn is_filing_folder(folder: &str) -> bool {
    !NOT_FOR_FILING.contains(&last_part(folder).as_str())
}

/// Prefer the server's Trash. Keep Process's extra name fallbacks (Bin and
/// nested folders) only if the shared resolver would create a new mailbox.
pub fn trash_folder(folders: &[Folder]) -> Option<String> {
    match find_special_folder(folders, SpecialUse::Trash) {
        SpecialFolder::Existing(path) => Some(path),
        SpecialFolder::Create(_) => TRASH_NAMES
            .iter()
            .find_map(|name| folder_by_leaf(folders, name)),
    }
}

fn folder_by_leaf(folders: &[Folder], name: &str) -> Option<String> {
    folders.iter().find_map(|folder| {
        if folder.selectable && folder.name.eq_ignore_ascii_case(name) {
            Some(folder.full_path.clone())
        } else {
            folder_by_leaf(&folder.children, name)
        }
    })
}

fn words(text: &str) -> HashSet<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().count() >= MIN_NAMING_WORD)
        .map(str::to_string)
        .collect()
}

/// The filing folder whose name shares the most words with `text` (a job's name or
/// number in the subject). Of equally good folders the outermost wins.
pub fn folder_named_in(text: &str, folders: &[String]) -> Option<String> {
    let said = words(text);
    folders
        .iter()
        .filter(|folder| is_filing_folder(folder))
        .map(|folder| (words(folder).intersection(&said).count(), folder))
        .filter(|(shared, _)| *shared > 0)
        .max_by(|(a_shared, a), (b_shared, b)| a_shared.cmp(b_shared).then(b.len().cmp(&a.len())))
        .map(|(_, folder)| folder.clone())
}

/// The suggestions for one mail, best first, each folder once.
pub fn folder_choices(
    remembered: Option<&str>,
    usual: &[(String, i64)],
    named: Option<&str>,
    sender: &str,
) -> Vec<FolderChoice> {
    let mut choices: Vec<FolderChoice> = Vec::new();
    let mut add = |folder: &str, reason: String| {
        if choices.len() < MAX_FOLDER_CHOICES && !choices.iter().any(|c| c.folder == folder) {
            choices.push(FolderChoice {
                folder: folder.to_string(),
                reason,
                remembered: choices.is_empty() && remembered == Some(folder),
            });
        }
    };
    if let Some(folder) = remembered {
        add(
            folder,
            format!("You asked to remember this folder for {sender}."),
        );
    }
    for (folder, mails) in usual.iter().take(USUAL_FOLDERS) {
        let filed = if *mails == 1 {
            format!("mail from {sender} is")
        } else {
            format!("mails from {sender} are")
        };
        add(folder, format!("{mails} earlier {filed} filed here."));
    }
    if let Some(folder) = named {
        add(folder, "The mail names this folder.".to_string());
    }
    choices
}
