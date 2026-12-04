// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// src/dashboard/services/ai/nlp_processor/mod.rs
// Natural Language Processing Pipeline for converting user queries to MCP operations

use super::provider::AiChatMessage;
use super::provider_manager::{ConversationContext, ProviderManager};
use crate::api::errors::ApiError as RestApiError;
use log::{debug, info, warn};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use std::fmt;

mod parsing;
mod patterns;

// Intent types that map to MCP operations
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum EmailIntent {
    // Folder operations
    ListFolders,
    CreateFolder(String),
    RenameFolder {
        old_name: String,
        new_name: String,
    },
    DeleteFolder(String),

    // Email operations
    ListEmails {
        folder: Option<String>,
        limit: Option<usize>,
    },
    SearchEmails {
        query: String,
        folder: Option<String>,
    },
    ShowUnreadEmails,
    ShowEmailsFromSender(String),
    MoveEmailsToFolder {
        from_folder: String,
        to_folder: String,
        criteria: String,
    },
    DeleteEmails {
        folder: String,
        criteria: String,
    },
    MarkAsRead {
        folder: String,
        criteria: String,
    },
    MarkAsUnread {
        folder: String,
        criteria: String,
    },

    // General queries
    GetEmailCount {
        folder: Option<String>,
    },
    ShowRecentEmails {
        count: usize,
    },

    // Unknown/Help
    Unknown,
    Help,
}

impl fmt::Display for EmailIntent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EmailIntent::ListFolders => write!(f, "list folders"),
            EmailIntent::CreateFolder(name) => write!(f, "create folder '{}'", name),
            EmailIntent::RenameFolder { old_name, new_name } => {
                write!(f, "rename folder '{}' to '{}'", old_name, new_name)
            }
            EmailIntent::DeleteFolder(name) => write!(f, "delete folder '{}'", name),
            EmailIntent::ListEmails { folder, limit } => {
                let folder_str = folder.as_deref().unwrap_or("INBOX");
                if let Some(l) = limit {
                    write!(f, "list {} emails from {}", l, folder_str)
                } else {
                    write!(f, "list emails from {}", folder_str)
                }
            }
            EmailIntent::SearchEmails { query, folder } => {
                let folder_str = folder.as_deref().unwrap_or("all folders");
                write!(f, "search for '{}' in {}", query, folder_str)
            }
            EmailIntent::ShowUnreadEmails => write!(f, "show unread emails"),
            EmailIntent::ShowEmailsFromSender(sender) => write!(f, "show emails from {}", sender),
            EmailIntent::MoveEmailsToFolder {
                from_folder,
                to_folder,
                criteria,
            } => {
                write!(
                    f,
                    "move emails matching '{}' from {} to {}",
                    criteria, from_folder, to_folder
                )
            }
            EmailIntent::DeleteEmails { folder, criteria } => {
                write!(f, "delete emails matching '{}' in {}", criteria, folder)
            }
            EmailIntent::MarkAsRead { folder, criteria } => write!(
                f,
                "mark emails matching '{}' as read in {}",
                criteria, folder
            ),
            EmailIntent::MarkAsUnread { folder, criteria } => write!(
                f,
                "mark emails matching '{}' as unread in {}",
                criteria, folder
            ),
            EmailIntent::GetEmailCount { folder } => {
                let folder_str = folder.as_deref().unwrap_or("all folders");
                write!(f, "get email count in {}", folder_str)
            }
            EmailIntent::ShowRecentEmails { count } => write!(f, "show {} recent emails", count),
            EmailIntent::Unknown => write!(f, "unknown intent"),
            EmailIntent::Help => write!(f, "help"),
        }
    }
}

// Extracted entities from natural language
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ExtractedEntities {
    pub folders: Vec<String>,
    pub senders: Vec<String>,
    pub subjects: Vec<String>,
    pub dates: Vec<String>,
    pub flags: Vec<String>,
    pub counts: Vec<usize>,
    pub search_terms: Vec<String>,
}

// NLP processing result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NlpResult {
    pub intent: EmailIntent,
    pub entities: ExtractedEntities,
    pub confidence: f32,
    pub original_query: String,
    pub mcp_operation: Option<McpOperation>,
}

// MCP operation mapping
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpOperation {
    pub method: String,
    pub params: serde_json::Value,
}

// NLP Processor for converting natural language to MCP operations
pub struct NlpProcessor {
    provider_manager: ProviderManager,
    prompt_templates: HashMap<String, String>,
    intent_patterns: Vec<(regex::Regex, EmailIntent)>,
}

impl NlpProcessor {
    pub fn new(provider_manager: ProviderManager) -> Self {
        let prompt_templates = Self::init_prompt_templates();
        let intent_patterns = Self::init_intent_patterns();

        Self {
            provider_manager,
            prompt_templates,
            intent_patterns,
        }
    }

    // Process natural language query
    pub async fn process_query(
        &self,
        query: &str,
        context: Option<&ConversationContext>,
    ) -> Result<NlpResult, RestApiError> {
        info!("Processing NLP query ({} chars)", query.len());

        // First, try pattern matching for quick intent detection
        let preliminary_intent = self.detect_intent_by_pattern(query);
        debug!("Preliminary intent: {:?}", preliminary_intent);

        // Use AI provider for more sophisticated extraction
        let extraction_result = self.extract_with_ai(query, context).await?;

        // Map to MCP operation
        let mcp_operation =
            self.map_to_mcp_operation(&extraction_result.intent, &extraction_result.entities)?;

        Ok(NlpResult {
            intent: extraction_result.intent,
            entities: extraction_result.entities,
            confidence: extraction_result.confidence,
            original_query: query.to_string(),
            mcp_operation: Some(mcp_operation),
        })
    }

    // Quick pattern-based intent detection
    fn detect_intent_by_pattern(&self, query: &str) -> EmailIntent {
        for (pattern, intent) in &self.intent_patterns {
            if pattern.is_match(query) {
                return intent.clone();
            }
        }
        EmailIntent::Unknown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_intent_pattern_detection() {
        let processor = NlpProcessor::new(ProviderManager::new());

        assert_eq!(
            processor.detect_intent_by_pattern("show me my folders"),
            EmailIntent::ListFolders
        );

        assert_eq!(
            processor.detect_intent_by_pattern("list unread emails"),
            EmailIntent::ShowUnreadEmails
        );

        assert_eq!(
            processor.detect_intent_by_pattern("help"),
            EmailIntent::Help
        );
    }

    #[test]
    fn test_entity_extraction() {
        let processor = NlpProcessor::new(ProviderManager::new());

        let json = serde_json::json!({
            "entities": {
                "folders": ["INBOX", "Sent"],
                "senders": ["john@example.com"],
                "counts": [10]
            }
        });

        let entities = processor.parse_entities_from_json(&json);

        assert_eq!(entities.folders.len(), 2);
        assert_eq!(entities.senders.len(), 1);
        assert_eq!(entities.counts.len(), 1);
    }
}
