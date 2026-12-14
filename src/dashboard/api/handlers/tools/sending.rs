// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! MCP tool: Sending email.

use super::super::*;

pub(crate) async fn send_email(
    state: &DashboardState,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
    use crate::dashboard::services::SendEmailRequest;

    // Helper function to parse email addresses (handles string or array)
    let parse_emails = |key: &str, required: bool| -> Result<Vec<String>, String> {
        match params.get(key) {
            Some(val) => {
                if val.is_string() {
                    let s = val.as_str().unwrap_or("");
                    if s.is_empty() {
                        if required {
                            return Err(format!("{} cannot be empty", key));
                        }
                        Ok(vec![])
                    } else {
                        Ok(vec![s.to_string()])
                    }
                } else if let Some(arr) = val.as_array() {
                    let emails = arr
                        .iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<String>>();
                    if required && emails.is_empty() {
                        return Err(format!("{} cannot be empty", key));
                    }
                    Ok(emails)
                } else {
                    Err(format!("{} must be a string or array", key))
                }
            }
            None => {
                if required {
                    Err(format!("{} is required", key))
                } else {
                    Ok(vec![])
                }
            }
        }
    };

    // Parse required fields
    let to = match parse_emails("to", true) {
        Ok(emails) => emails,
        Err(e) => {
            return serde_json::json!({
                "success": false,
                "error": e,
                "tool": tool_name
            })
        }
    };

    let subject = params
        .get("subject")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or("subject is required")
        .map(String::from);

    let subject = match subject {
        Ok(s) => s,
        Err(e) => {
            return serde_json::json!({
                "success": false,
                "error": e,
                "tool": tool_name
            })
        }
    };

    let body = params
        .get("body")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or("body is required")
        .map(String::from);

    let body = match body {
        Ok(b) => b,
        Err(e) => {
            return serde_json::json!({
                "success": false,
                "error": e,
                "tool": tool_name
            })
        }
    };

    // Parse optional fields
    let cc = parse_emails("cc", false).ok().filter(|v| !v.is_empty());

    let bcc = parse_emails("bcc", false).ok().filter(|v| !v.is_empty());

    let body_html = params
        .get("body_html")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(String::from);

    // Build the send request
    let send_request = SendEmailRequest {
        to,
        cc,
        bcc,
        subject,
        body,
        body_html,
        in_reply_to: None,
        references: None,
    };

    // Get account email - use account_id from params or default
    let account_email = if let Some(account_id_val) = params.get("account_id") {
        if let Some(account_id_str) = account_id_val.as_str() {
            account_id_str.to_string()
        } else {
            // Get default account if account_id is not a string
            let account_service = state.account_service.lock().await;
            match account_service.get_default_account().await {
                Ok(Some(account)) => account.email_address,
                Ok(None) => {
                    return serde_json::json!({
                        "success": false,
                        "error": "No default account configured",
                        "tool": tool_name
                    })
                }
                Err(e) => {
                    return serde_json::json!({
                        "success": false,
                        "error": format!("Failed to get default account: {}", e),
                        "tool": tool_name
                    })
                }
            }
        }
    } else {
        // No account_id provided - use default
        let account_service = state.account_service.lock().await;
        match account_service.get_default_account().await {
            Ok(Some(account)) => account.email_address,
            Ok(None) => {
                return serde_json::json!({
                    "success": false,
                    "error": "No default account configured",
                    "tool": tool_name
                })
            }
            Err(e) => {
                return serde_json::json!({
                    "success": false,
                    "error": format!("Failed to get default account: {}", e),
                    "tool": tool_name
                })
            }
        }
    };

    // Send the email using SMTP service
    match state
        .smtp_service
        .send_email(&account_email, send_request)
        .await
    {
        Ok(response) => {
            serde_json::json!({
                "success": response.success,
                "message": response.message,
                "message_id": response.message_id,
                "tool": tool_name
            })
        }
        Err(e) => {
            serde_json::json!({
                "success": false,
                "error": format!("Failed to send email: {}", e),
                "tool": tool_name
            })
        }
    }
}
