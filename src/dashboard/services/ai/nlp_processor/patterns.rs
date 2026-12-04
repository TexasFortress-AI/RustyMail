// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! NlpProcessor: the prompt templates and the regex patterns that detect intents.

use super::*;

impl NlpProcessor {
    // Initialize prompt templates for different operations
    pub(super) fn init_prompt_templates() -> HashMap<String, String> {
        let mut templates = HashMap::new();

        // Intent extraction template
        templates.insert("intent_extraction".to_string(), r#"
You are an email assistant. Analyze the user's query and extract the intent and entities.

User Query: {query}

Extract the following:
1. Intent (one of: list_folders, create_folder, rename_folder, delete_folder, list_emails, search_emails, show_unread, show_from_sender, move_emails, delete_emails, mark_read, mark_unread, get_count, show_recent, help, unknown)
2. Entities:
   - Folders mentioned
   - Email senders
   - Subject keywords
   - Date references
   - Email flags (read/unread/flagged/etc)
   - Numbers/counts
   - Search terms

Respond in JSON format:
{
  "intent": "intent_name",
  "entities": {
    "folders": [],
    "senders": [],
    "subjects": [],
    "dates": [],
    "flags": [],
    "counts": [],
    "search_terms": []
  }
}
"#.to_string());

        // MCP mapping template
        templates.insert(
            "mcp_mapping".to_string(),
            r#"
Convert the following email operation intent into an MCP (Model Context Protocol) method call.

Intent: {intent}
Entities: {entities}

Available MCP methods:
- list_folders()
- create_folder(name: String)
- rename_folder(old_name: String, new_name: String)
- delete_folder(name: String)
- list_emails(folder: String, limit: Option<usize>)
- search_emails(query: String, folder: Option<String>)
- move_email(from_folder: String, to_folder: String, uid: u32)
- delete_email(folder: String, uid: u32)
- mark_as_read(folder: String, uid: u32)
- mark_as_unread(folder: String, uid: u32)

Respond with the MCP method and parameters in JSON:
{
  "method": "method_name",
  "params": {}
}
"#
            .to_string(),
        );

        templates
    }

    // Initialize regex patterns for quick intent detection
    pub(super) fn init_intent_patterns() -> Vec<(regex::Regex, EmailIntent)> {
        vec![
            // Folder operations
            (
                regex::Regex::new(r"(?i)(list|show|display).*(folder|mailbox)").unwrap(),
                EmailIntent::ListFolders,
            ),
            (
                regex::Regex::new(r"(?i)create.*(folder|mailbox).*named?\s+(.+)").unwrap(),
                EmailIntent::Unknown,
            ), // Will be refined with entity extraction
            (
                regex::Regex::new(r"(?i)rename.*(folder|mailbox)").unwrap(),
                EmailIntent::Unknown,
            ),
            (
                regex::Regex::new(r"(?i)delete.*(folder|mailbox)").unwrap(),
                EmailIntent::Unknown,
            ),
            // Email operations
            (
                regex::Regex::new(r"(?i)(show|list|display).*(unread|new)\s*(email|message)")
                    .unwrap(),
                EmailIntent::ShowUnreadEmails,
            ),
            (
                regex::Regex::new(r"(?i)(email|message).*(from|sender)").unwrap(),
                EmailIntent::Unknown,
            ),
            (
                regex::Regex::new(r"(?i)(search|find).*(email|message)").unwrap(),
                EmailIntent::Unknown,
            ),
            (
                regex::Regex::new(r"(?i)move.*(email|message)").unwrap(),
                EmailIntent::Unknown,
            ),
            (
                regex::Regex::new(r"(?i)delete.*(email|message)").unwrap(),
                EmailIntent::Unknown,
            ),
            (
                regex::Regex::new(r"(?i)mark.*as\s*(read|unread)").unwrap(),
                EmailIntent::Unknown,
            ),
            // General
            (
                regex::Regex::new(r"(?i)how\s+many").unwrap(),
                EmailIntent::Unknown,
            ),
            (
                regex::Regex::new(r"(?i)(help|what can you do)").unwrap(),
                EmailIntent::Help,
            ),
        ]
    }
}
