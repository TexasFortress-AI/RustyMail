// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! MCP port tool: sending email.

use super::*;

/// Tool for sending email via SMTP
/// Note: This tool requires SMTP service access which is available via dashboard integration.
/// When called through the dashboard API, this will use the SmtpService to send emails.
pub async fn send_email_tool(
    _session: Arc<dyn AsyncImapOps>,
    _state: Arc<TokioMutex<McpPortState>>,
    params: Option<Value>,
) -> Result<Value, JsonRpcError> {
    let params = params.ok_or_else(|| JsonRpcError::invalid_params("Parameters are required"))?;

    // Extract and validate parameters
    let to = params
        .get("to")
        .and_then(|v| v.as_array())
        .ok_or_else(|| {
            JsonRpcError::invalid_params("to parameter is required as array of strings")
        })?
        .iter()
        .filter_map(|v| v.as_str().map(String::from))
        .collect::<Vec<String>>();

    if to.is_empty() {
        return Err(JsonRpcError::invalid_params(
            "At least one recipient in 'to' field is required",
        ));
    }

    let subject = params
        .get("subject")
        .and_then(|v| v.as_str())
        .ok_or_else(|| JsonRpcError::invalid_params("subject parameter is required as string"))?;

    let body = params
        .get("body")
        .and_then(|v| v.as_str())
        .ok_or_else(|| JsonRpcError::invalid_params("body parameter is required as string"))?;

    // Optional parameters
    let cc = params.get("cc").and_then(|v| v.as_array()).map(|arr| {
        arr.iter()
            .filter_map(|v| v.as_str().map(String::from))
            .collect::<Vec<String>>()
    });

    let bcc = params.get("bcc").and_then(|v| v.as_array()).map(|arr| {
        arr.iter()
            .filter_map(|v| v.as_str().map(String::from))
            .collect::<Vec<String>>()
    });

    let body_html = params
        .get("body_html")
        .and_then(|v| v.as_str())
        .map(String::from);

    let account_id = params
        .get("account_id")
        .and_then(|v| v.as_str())
        .map(String::from);

    // This tool is a placeholder - actual SMTP sending is handled by the dashboard handler
    // which has access to SmtpService. See execute_mcp_tool_inner in dashboard/api/handlers/mod.rs
    Ok(json!({
        "success": false,
        "message": "SMTP sending requires dashboard integration",
        "note": "This tool should be called through the dashboard API /api/dashboard/mcp/execute",
        "params": {
            "to": to,
            "cc": cc,
            "bcc": bcc,
            "subject": subject,
            "body": body,
            "body_html": body_html,
            "account_id": account_id
        }
    }))
}
