// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Gathering email context for a query, directly or through MCP tools.

use super::*;

impl AiService {
    /// Fetch email context using MCP tools
    #[allow(dead_code)]
    async fn fetch_email_context_mcp(
        &self,
        query: &str,
        account_id: Option<&str>,
    ) -> Option<String> {
        let query_lower = query.to_lowercase();

        // Check if query is about folders
        if query_lower.contains("folder") || query_lower.contains("mailbox") {
            let mut params = json!({});
            if let Some(acc_id) = account_id {
                params["account_id"] = json!(acc_id);
            }
            match self.call_mcp_tool("list_folders", params).await {
                Ok(result) => {
                    if let Some(folders) = result.get("data").and_then(|d| d.as_array()) {
                        let folder_names: Vec<String> = folders
                            .iter()
                            .filter_map(|f| f.as_str())
                            .map(|s| s.to_string())
                            .collect::<Vec<String>>();

                        let context = format!(
                            "Your email account has {} folders:\n{}",
                            folder_names.len(),
                            folder_names.join("\n")
                        );
                        return Some(context);
                    }
                }
                Err(e) => {
                    error!("Failed to list folders via MCP: {}", e);
                }
            }
        }

        // Get total email count first
        let mut count_params = json!({"folder": "INBOX"});
        if let Some(acc_id) = account_id {
            count_params["account_id"] = json!(acc_id);
        }
        let total_count = match self
            .call_mcp_tool("count_emails_in_folder", count_params)
            .await
        {
            Ok(result) => result
                .get("data")
                .and_then(|d| d.get("count"))
                .and_then(|c| c.as_i64())
                .unwrap_or(0),
            Err(e) => {
                error!("Failed to get email count via MCP: {}", e);
                return None;
            }
        };

        // Get recent emails
        let mut list_params = json!({
            "folder": "INBOX",
            "limit": 10,
            "offset": 0
        });
        if let Some(acc_id) = account_id {
            list_params["account_id"] = json!(acc_id);
        }
        let emails_result = match self.call_mcp_tool("list_cached_emails", list_params).await {
            Ok(result) => result,
            Err(e) => {
                error!("Failed to list emails via MCP: {}", e);
                return None;
            }
        };

        // Build context from MCP response
        if let Some(emails) = emails_result.get("data").and_then(|e| e.as_array()) {
            let mut context = format!("You have {} total emails in your inbox.\n", total_count);

            if !emails.is_empty() {
                context.push_str(&format!(
                    "Here are the {} most recent emails:\n",
                    emails.len()
                ));

                for (i, email) in emails.iter().enumerate() {
                    let subject = email
                        .get("subject")
                        .and_then(|s| s.as_str())
                        .unwrap_or("(No subject)");
                    let from = email
                        .get("from_address")
                        .and_then(|f| f.as_str())
                        .unwrap_or("Unknown");
                    let date = email
                        .get("date")
                        .and_then(|d| d.as_str())
                        .or_else(|| email.get("internal_date").and_then(|d| d.as_str()))
                        .unwrap_or("Unknown date");
                    let flags = email
                        .get("flags")
                        .and_then(|f| f.as_array())
                        .map(|arr| arr.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>())
                        .unwrap_or_default();
                    let unread = !flags.iter().any(|f| f.contains("Seen"));

                    context.push_str(&format!(
                        "{}. Subject: {}, From: {}, Date: {}{}\n",
                        i + 1,
                        subject,
                        from,
                        date,
                        if unread { " [UNREAD]" } else { "" }
                    ));
                }
            }

            Some(context)
        } else {
            None
        }
    }

    /// Extract folder name from query and map to IMAP folder name
    #[allow(dead_code)]
    pub(super) fn extract_folder_from_query(query: &str) -> String {
        let query_lower = query.to_lowercase();

        // Common folder name mappings
        let folder_mappings = [
            ("sent", "INBOX.Sent"),
            ("draft", "INBOX.Drafts"),
            ("drafts", "INBOX.Drafts"),
            ("trash", "INBOX.Trash"),
            ("deleted", "INBOX.Trash"),
            ("junk", "INBOX.Junk"),
            ("spam", "INBOX.spam"),
            ("archive", "INBOX.Archive"),
            ("accounting", "INBOX.Accounting"),
        ];

        // Check for folder mentions in the query
        for (name, imap_name) in folder_mappings.iter() {
            if query_lower.contains(name) {
                return imap_name.to_string();
            }
        }

        // Default to INBOX if no folder mentioned
        "INBOX".to_string()
    }

    /// Fetch email context based on the query (legacy - uses direct email service)
    #[allow(dead_code)]
    async fn fetch_email_context(
        &self,
        query: &str,
        email_service: &Arc<crate::dashboard::services::email::EmailService>,
    ) -> Option<String> {
        let query_lower = query.to_lowercase();

        // Determine what email data to fetch based on the query
        if query_lower.contains("unread")
            || query_lower.contains("new mail")
            || query_lower.contains("new email")
        {
            // Fetch unread emails
            match email_service.get_unread_emails().await {
                Ok(emails) if !emails.is_empty() => {
                    let mut context = format!("Found {} unread emails:\n", emails.len());
                    for (i, email) in emails.iter().take(10).enumerate() {
                        let subject = email
                            .envelope
                            .as_ref()
                            .and_then(|e| e.subject.as_deref())
                            .unwrap_or("No subject");
                        let from = email
                            .envelope
                            .as_ref()
                            .and_then(|e| e.from.first())
                            .map(|addr| {
                                format!(
                                    "{}@{}",
                                    addr.mailbox.as_deref().unwrap_or("unknown"),
                                    addr.host.as_deref().unwrap_or("unknown")
                                )
                            })
                            .unwrap_or_else(|| "Unknown".to_string());
                        let date = email
                            .internal_date
                            .map(|d| d.format("%Y-%m-%d %H:%M").to_string())
                            .unwrap_or_else(|| "Unknown".to_string());

                        context.push_str(&format!(
                            "{}. Subject: {}, From: {}, Date: {}\n",
                            i + 1,
                            subject,
                            from,
                            date
                        ));
                    }
                    Some(context)
                }
                Ok(_) => Some("No unread emails found.".to_string()),
                Err(e) => {
                    error!("Failed to fetch unread emails: {}", e);
                    None
                }
            }
        } else if query_lower.contains("inbox")
            || query_lower.contains("recent")
            || query_lower.contains("latest")
            || query_lower.contains("top")
            || query_lower.contains("emails")
            || query_lower.contains("messages")
        {
            // Fetch recent emails from inbox
            let limit = if query_lower.contains("top 10") || query_lower.contains("10 email") {
                10
            } else if query_lower.contains("top 5") || query_lower.contains("5 email") {
                5
            } else if query_lower.contains("top 20") || query_lower.contains("20 email") {
                20
            } else {
                10
            };

            match email_service.get_recent_inbox_emails(limit).await {
                Ok(emails) if !emails.is_empty() => {
                    let mut context = format!("Most recent {} emails in inbox:\n", emails.len());
                    for (i, email) in emails.iter().enumerate() {
                        let unread = !email.flags.iter().any(|f| f == "\\Seen" || f == "Seen");
                        let subject = email
                            .envelope
                            .as_ref()
                            .and_then(|e| e.subject.as_deref())
                            .unwrap_or("No subject");
                        let from = email
                            .envelope
                            .as_ref()
                            .and_then(|e| e.from.first())
                            .map(|addr| {
                                format!(
                                    "{}@{}",
                                    addr.mailbox.as_deref().unwrap_or("unknown"),
                                    addr.host.as_deref().unwrap_or("unknown")
                                )
                            })
                            .unwrap_or_else(|| "Unknown".to_string());
                        let date = email
                            .internal_date
                            .map(|d| d.format("%Y-%m-%d %H:%M").to_string())
                            .unwrap_or_else(|| "Unknown".to_string());

                        context.push_str(&format!(
                            "{}. Subject: {}, From: {}, Date: {}{}\n",
                            i + 1,
                            subject,
                            from,
                            date,
                            if unread { " [UNREAD]" } else { "" }
                        ));
                    }
                    Some(context)
                }
                Ok(_) => Some("No emails found in inbox.".to_string()),
                Err(e) => {
                    error!("Failed to fetch inbox emails: {}", e);
                    None
                }
            }
        } else if query_lower.contains("folder") || query_lower.contains("mailbox") {
            // List folders
            match email_service.list_folders().await {
                Ok(folders) if !folders.is_empty() => {
                    let mut context = format!("Email folders ({}):\n", folders.len());
                    for folder in folders {
                        context.push_str(&format!("- {}\n", folder));
                    }
                    Some(context)
                }
                Ok(_) => Some("No folders found.".to_string()),
                Err(e) => {
                    error!("Failed to list folders: {}", e);
                    None
                }
            }
        } else {
            None
        }
    }
}
