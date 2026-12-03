// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Calling MCP tools for the chatbot: listing, formatting, parsing tool calls, model replies.

use super::*;

impl AiService {
    /// Call an MCP tool through the HTTP API
    pub(super) async fn call_mcp_tool(
        &self,
        tool_name: &str,
        args: Value,
    ) -> Result<Value, String> {
        // The variant that has the tool: high-level-only tools (the agent,
        // drafting, jobs) are not in the default, low-level dispatcher.
        let url = format!(
            "{}/dashboard/mcp/execute?variant={}",
            self.mcp_base_url,
            crate::dashboard::api::tool_dispatch::variant_of(tool_name)
        );

        let body = json!({
            "tool": tool_name,
            "parameters": args
        });

        match self
            .http_client
            .post(&url)
            .header("Content-Type", "application/json")
            .header("X-API-Key", &self.api_key)
            .json(&body)
            .send()
            .await
        {
            Ok(response) => {
                if response.status().is_success() {
                    response
                        .json::<Value>()
                        .await
                        .map_err(|e| format!("Failed to parse MCP response: {}", e))
                } else {
                    Err(format!(
                        "MCP tool failed with status: {}",
                        response.status()
                    ))
                }
            }
            Err(e) => Err(format!("Failed to call MCP tool: {}", e)),
        }
    }

    /// Fetch available MCP tools from the API and cache them
    pub(super) async fn fetch_mcp_tools(
        &self,
        enabled_tools_filter: Option<Vec<String>>,
    ) -> Result<Vec<Value>, String> {
        let fetch_and_cache_tools = async {
            let low_level_url = format!(
                "{}/dashboard/mcp/tools?variant=low-level",
                self.mcp_base_url
            );
            let high_level_url = format!(
                "{}/dashboard/mcp/tools?variant=high-level",
                self.mcp_base_url
            );

            let low_level_future = self
                .http_client
                .get(&low_level_url)
                .header("X-API-Key", &self.api_key)
                .send();
            let high_level_future = self
                .http_client
                .get(&high_level_url)
                .header("X-API-Key", &self.api_key)
                .send();

            let (low_level_res, high_level_res) = tokio::join!(low_level_future, high_level_future);

            use std::collections::HashSet;

            let mut all_tools = Vec::new();
            let mut seen_tool_names = HashSet::new();

            if let Ok(response) = low_level_res {
                if response.status().is_success() {
                    if let Ok(result_val) = response.json::<Value>().await {
                        if let Some(tools) = result_val.get("tools").and_then(|t| t.as_array()) {
                            for tool in tools {
                                if let Some(name) = tool.get("name").and_then(|n| n.as_str()) {
                                    if seen_tool_names.insert(name.to_string()) {
                                        all_tools.push(tool.clone());
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if let Ok(response) = high_level_res {
                if response.status().is_success() {
                    if let Ok(result_val) = response.json::<Value>().await {
                        if let Some(tools) = result_val.get("tools").and_then(|t| t.as_array()) {
                            for tool in tools {
                                if let Some(name) = tool.get("name").and_then(|n| n.as_str()) {
                                    if seen_tool_names.insert(name.to_string()) {
                                        all_tools.push(tool.clone());
                                    }
                                }
                            }
                        }
                    }
                }
            }

            let mut cached_tools = self.mcp_tools.write().await;
            *cached_tools = all_tools.clone();
            info!("Fetched and cached {} total MCP tools", all_tools.len());
            Ok::<Vec<Value>, String>(all_tools)
        };

        let all_tools = {
            let tools = self.mcp_tools.read().await;
            if tools.is_empty() {
                drop(tools); // Release read lock before trying to write
                fetch_and_cache_tools.await?
            } else {
                tools.clone()
            }
        };

        if let Some(filter) = enabled_tools_filter {
            let filtered_tools = all_tools
                .into_iter()
                .filter(|tool| {
                    if let Some(name) = tool.get("name").and_then(|n| n.as_str()) {
                        filter.contains(&name.to_string())
                    } else {
                        false
                    }
                })
                .collect::<Vec<Value>>();
            Ok(filtered_tools)
        } else {
            // If no filter is provided, return all tools (default behavior)
            Ok(all_tools)
        }
    }

    /// Format MCP tools for inclusion in system prompt (provider-agnostic)
    pub(super) fn format_tools_for_prompt(tools: &[Value]) -> String {
        tool_prompt::describe_tools(tools)
    }

    /// The model's next reply to `history`, with the provider/model override if any.
    pub(super) async fn model_reply(
        &self,
        history: &[AiChatMessage],
        provider_override: &Option<String>,
        model_override: &Option<String>,
    ) -> Result<String, crate::api::errors::ApiError> {
        if provider_override.is_some() || model_override.is_some() {
            self.provider_manager
                .generate_response_with_override(
                    history,
                    provider_override.clone(),
                    model_override.clone(),
                )
                .await
        } else {
            self.provider_manager.generate_response(history).await
        }
    }

    /// Parse AI response for tool calls
    pub(super) fn parse_tool_calls(response: &str) -> Vec<(String, Value)> {
        let mut tool_calls = Vec::new();

        for line in response.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("TOOL_CALL:") {
                // Extract tool name and parameters
                let rest = trimmed.strip_prefix("TOOL_CALL:").unwrap().trim();

                // Find the tool name (everything before the first {)
                if let Some(brace_pos) = rest.find('{') {
                    let tool_name = rest[..brace_pos].trim().to_string();
                    let json_str = &rest[brace_pos..];

                    // Parse the JSON parameters
                    if let Ok(params) = serde_json::from_str::<Value>(json_str) {
                        tool_calls.push((tool_name, params));
                    } else {
                        warn!("Failed to parse tool call parameters: {}", json_str);
                    }
                } else {
                    // No parameters, just tool name
                    tool_calls.push((rest.to_string(), json!({})));
                }
            }
        }

        tool_calls
    }
}
