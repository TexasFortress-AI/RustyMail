// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! NlpProcessor: asking the model to extract intent and entities, parsing its reply, and mapping it to an MCP operation.

use super::*;

impl NlpProcessor {
    // Extract intent and entities using AI
    pub(super) async fn extract_with_ai(
        &self,
        query: &str,
        context: Option<&ConversationContext>,
    ) -> Result<NlpResult, RestApiError> {
        let prompt_template = self
            .prompt_templates
            .get("intent_extraction")
            .ok_or_else(|| RestApiError::InternalError {
                message: "Intent extraction template not found".to_string(),
            })?;

        let prompt = prompt_template.replace("{query}", query);

        // Build message history with context if available
        let mut messages = vec![];
        if let Some(ctx) = context {
            // Add recent context messages
            for msg in ctx.get_messages().iter().rev().take(3).rev() {
                messages.push(msg.clone());
            }
        }

        // Add system message
        messages.push(AiChatMessage {
            role: "system".to_string(),
            content:
                "You are an email assistant that extracts intents and entities from user queries."
                    .to_string(),
        });

        // Add user query
        messages.push(AiChatMessage {
            role: "user".to_string(),
            content: prompt,
        });

        // Get AI response
        let response = self.provider_manager.generate_response(&messages).await?;

        // Parse JSON response
        self.parse_extraction_response(&response, query)
    }

    // Parse AI extraction response
    fn parse_extraction_response(
        &self,
        response: &str,
        original_query: &str,
    ) -> Result<NlpResult, RestApiError> {
        // Try to extract JSON from response
        let json_start = response.find('{');
        let json_end = response.rfind('}');

        if let (Some(start), Some(end)) = (json_start, json_end) {
            let json_str = &response[start..=end];

            match serde_json::from_str::<serde_json::Value>(json_str) {
                Ok(json) => {
                    let intent = self.parse_intent_from_json(&json);
                    let entities = self.parse_entities_from_json(&json);

                    Ok(NlpResult {
                        intent,
                        entities,
                        confidence: 0.8, // Default confidence
                        original_query: original_query.to_string(),
                        mcp_operation: None,
                    })
                }
                Err(e) => {
                    warn!("Failed to parse AI response as JSON: {}", e);
                    // Fallback to pattern detection
                    Ok(NlpResult {
                        intent: self.detect_intent_by_pattern(original_query),
                        entities: ExtractedEntities::default(),
                        confidence: 0.5,
                        original_query: original_query.to_string(),
                        mcp_operation: None,
                    })
                }
            }
        } else {
            // No JSON found, use fallback
            Ok(NlpResult {
                intent: self.detect_intent_by_pattern(original_query),
                entities: ExtractedEntities::default(),
                confidence: 0.5,
                original_query: original_query.to_string(),
                mcp_operation: None,
            })
        }
    }

    // Parse intent from JSON
    fn parse_intent_from_json(&self, json: &serde_json::Value) -> EmailIntent {
        if let Some(intent_str) = json.get("intent").and_then(|v| v.as_str()) {
            match intent_str {
                "list_folders" => EmailIntent::ListFolders,
                "show_unread" => EmailIntent::ShowUnreadEmails,
                "help" => EmailIntent::Help,
                // Add more mappings
                _ => EmailIntent::Unknown,
            }
        } else {
            EmailIntent::Unknown
        }
    }

    // Parse entities from JSON
    pub(super) fn parse_entities_from_json(&self, json: &serde_json::Value) -> ExtractedEntities {
        let default_entities = serde_json::json!({});
        let entities = json.get("entities").unwrap_or(&default_entities);

        ExtractedEntities {
            folders: self.extract_string_array(entities, "folders"),
            senders: self.extract_string_array(entities, "senders"),
            subjects: self.extract_string_array(entities, "subjects"),
            dates: self.extract_string_array(entities, "dates"),
            flags: self.extract_string_array(entities, "flags"),
            counts: self.extract_number_array(entities, "counts"),
            search_terms: self.extract_string_array(entities, "search_terms"),
        }
    }

    // Helper to extract string arrays from JSON
    fn extract_string_array(&self, json: &serde_json::Value, key: &str) -> Vec<String> {
        json.get(key)
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default()
    }

    // Helper to extract number arrays from JSON
    fn extract_number_array(&self, json: &serde_json::Value, key: &str) -> Vec<usize> {
        json.get(key)
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_u64().map(|n| n as usize))
                    .collect()
            })
            .unwrap_or_default()
    }

    // Map intent and entities to MCP operation
    pub(super) fn map_to_mcp_operation(
        &self,
        intent: &EmailIntent,
        entities: &ExtractedEntities,
    ) -> Result<McpOperation, RestApiError> {
        let (method, params) = match intent {
            EmailIntent::ListFolders => ("list_folders".to_string(), serde_json::json!({})),
            EmailIntent::ShowUnreadEmails => {
                let folder = entities
                    .folders
                    .first()
                    .unwrap_or(&"INBOX".to_string())
                    .clone();
                (
                    "search_emails".to_string(),
                    serde_json::json!({
                        "folder": folder,
                        "query": "UNSEEN"
                    }),
                )
            }
            EmailIntent::ShowEmailsFromSender(sender) => {
                let folder = entities
                    .folders
                    .first()
                    .unwrap_or(&"INBOX".to_string())
                    .clone();
                (
                    "search_emails".to_string(),
                    serde_json::json!({
                        "folder": folder,
                        "query": format!("FROM \"{}\"", sender)
                    }),
                )
            }
            EmailIntent::CreateFolder(name) => (
                "create_folder".to_string(),
                serde_json::json!({
                    "name": name
                }),
            ),
            EmailIntent::Help => ("help".to_string(), serde_json::json!({})),
            _ => {
                // Default/unknown mapping
                (
                    "unknown".to_string(),
                    serde_json::json!({
                        "query": entities.search_terms.join(" ")
                    }),
                )
            }
        };

        Ok(McpOperation { method, params })
    }
}
