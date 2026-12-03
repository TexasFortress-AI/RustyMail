// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Canned replies used when no AI model is configured (and in tests).

use super::*;

impl AiService {
    // Generate a mock response using MCP tools
    #[allow(dead_code)]
    fn generate_mock_response(&self, query: &str, account_id: Option<&str>) -> String {
        let query_lower = query.to_lowercase();

        // Use async block to get real data via MCP
        let rt = tokio::runtime::Handle::current();

        if query_lower.contains("hello") || query_lower.contains("hi") {
            "Hello! I'm the RustyMail assistant. How can I help you with your emails today?"
                .to_string()
        } else if query_lower.contains("unread")
            || query_lower.contains("total")
            || query_lower.contains("how many")
        {
            // Get real email count from cache via MCP
            match rt.block_on(async {
                let mut params = json!({"folder": "INBOX"});
                if let Some(acc_id) = account_id {
                    params["account_id"] = json!(acc_id);
                }
                self.call_mcp_tool("count_emails_in_folder", params).await
            }) {
                Ok(result) => {
                    if let Some(count) = result
                        .get("data")
                        .and_then(|d| d.get("count"))
                        .and_then(|c| c.as_i64())
                    {
                        format!("You have {} total emails in your inbox. All emails have been synced and cached locally.", count)
                    } else {
                        "I'm having trouble getting the email count. Please try again.".to_string()
                    }
                }
                Err(_) => "I'm having trouble accessing your emails right now. Please try again."
                    .to_string(),
            }
        } else if query_lower.contains("inbox")
            || query_lower.contains("email")
            || query_lower.contains("message")
        {
            match rt.block_on(async {
                // Get folder stats via MCP
                let mut stats_params = json!({"folder": "INBOX"});
                if let Some(acc_id) = account_id {
                    stats_params["account_id"] = json!(acc_id);
                }
                let stats_result = self.call_mcp_tool("get_folder_stats", stats_params).await?;
                let stats_data = stats_result.get("data").unwrap_or(&stats_result);
                let total = stats_data
                    .get("total_emails")
                    .and_then(|t| t.as_i64())
                    .unwrap_or(0);
                let unread = stats_data
                    .get("unread_count")
                    .and_then(|u| u.as_i64())
                    .unwrap_or(0);

                // Get recent emails via MCP
                let mut list_params = json!({
                    "folder": "INBOX",
                    "limit": 8,
                    "offset": 0
                });
                if let Some(acc_id) = account_id {
                    list_params["account_id"] = json!(acc_id);
                }
                let emails_result = self
                    .call_mcp_tool("list_cached_emails", list_params)
                    .await?;

                let shown = emails_result
                    .get("data")
                    .and_then(|e| e.as_array())
                    .map(|a| a.len())
                    .unwrap_or(0);

                Ok::<(i64, i64, usize), String>((total, unread, shown))
            }) {
                Ok((total, unread, shown)) => {
                    format!("Your inbox contains {} total emails ({} unread). I can show you the most recent {} emails. All emails have been synced to your local cache.", total, unread, shown)
                }
                Err(_) => "I'm having trouble accessing your emails right now. Please try again."
                    .to_string(),
            }
        } else if query_lower.contains("sent") {
            "Your Sent folder functionality is coming soon.".to_string()
        } else {
            "I can help you with your emails. You can ask me about your inbox, unread messages, or search for specific emails.".to_string()
        }
    }

    // Generate mock email data for testing
    #[allow(dead_code)]
    fn generate_mock_email_data(&self) -> EmailData {
        EmailData {
            messages: None,
            count: None,
            folders: None,
        } // Simplified for example
    }
}
