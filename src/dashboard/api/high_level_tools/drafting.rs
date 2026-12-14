// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! High-level tools: drafting replies and new emails.

use super::*;
use crate::dashboard::services::smtp::reply_references;
use crate::dashboard::services::SendEmailRequest;

pub(super) async fn handle_draft_reply(state: &DashboardState, arguments: Value) -> Value {
    use crate::dashboard::services::ai::email_drafter::{DraftReplyRequest, EmailDrafter};

    let pool = match state.cache_service.db_pool.as_ref() {
        Some(p) => p,
        None => {
            return json!({
                "success": false,
                "error": "Database not initialized"
            })
        }
    };

    let email_uid = match arguments.get("email_uid").and_then(|v| v.as_u64()) {
        Some(u) => u as u32,
        None => {
            return json!({
                "success": false,
                "error": "Missing required parameter: email_uid"
            })
        }
    };

    let folder = match arguments.get("folder").and_then(|v| v.as_str()) {
        Some(f) => f,
        None => {
            return json!({
                "success": false,
                "error": "Missing required parameter: folder"
            })
        }
    };

    let account_id = match arguments.get("account_id").and_then(|v| v.as_str()) {
        Some(a) => a,
        None => {
            return json!({
                "success": false,
                "error": "Missing required parameter: account_id"
            })
        }
    };

    let instruction = arguments
        .get("instruction")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    // Fetch the original email
    let email_args = json!({
        "uid": email_uid,
        "folder": folder,
        "account_id": account_id
    });

    let email_result = crate::dashboard::api::handlers::execute_mcp_tool_inner(
        state,
        "get_email_by_uid",
        email_args,
    )
    .await;

    if !email_result
        .get("success")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        return json!({
            "success": false,
            "error": "Failed to fetch original email"
        });
    }

    let email_data = match email_result.get("data") {
        Some(d) => d,
        None => {
            return json!({
                "success": false,
                "error": "Email data not found in response"
            })
        }
    };

    // Extract email fields
    let original_from = email_data
        .get("from_address")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown");
    let original_subject = email_data
        .get("subject")
        .and_then(|v| v.as_str())
        .unwrap_or("(no subject)");
    // The drafting model reads the email as the owner sees it.
    let original_body = crate::ai_text::model_body(
        email_data.get("body_text").and_then(|v| v.as_str()),
        email_data.get("body_html").and_then(|v| v.as_str()),
    );

    let request = DraftReplyRequest {
        original_from: original_from.to_string(),
        original_subject: original_subject.to_string(),
        original_body,
        instruction,
    };

    let drafter = EmailDrafter::new();
    match drafter.draft_reply(pool, request.clone()).await {
        Ok(draft) => {
            // Save the draft to the Drafts folder
            let account_email = account_id.to_string();

            // Construct reply subject (add "Re: " if not already present)
            let reply_subject = if original_subject.starts_with("Re: ") {
                original_subject.to_string()
            } else {
                format!("Re: {}", original_subject)
            };

            // Thread the draft under the original message.
            let parent_id = email_data.get("message_id").and_then(|v| v.as_str());
            let parent_refs = email_data.get("references_header").and_then(|v| v.as_str());
            let draft_request = SendEmailRequest {
                to: vec![request.original_from.clone()],
                cc: None,
                bcc: None,
                subject: reply_subject,
                body: draft.clone(),
                body_html: None,
                in_reply_to: parent_id.map(str::to_string),
                references: parent_id.map(|id| reply_references(id, parent_refs)),
            };
            match state
                .smtp_service
                .save_draft(&account_email, &draft_request)
                .await
            {
                Ok(_) => {
                    json!({
                        "success": true,
                        "data": {
                            "draft": draft,
                            "saved_to": "Drafts folder"
                        }
                    })
                }
                Err(e) => {
                    error!("Draft generated but failed to save to Drafts folder: {}", e);
                    json!({
                        "success": true,
                        "data": {
                            "draft": draft,
                            "warning": format!("Draft generated but not saved to folder: {}", e)
                        }
                    })
                }
            }
        }
        Err(e) => {
            error!("Failed to draft reply: {}", e);
            json!({
                "success": false,
                "error": format!("Failed to draft reply: {}", e)
            })
        }
    }
}
pub(super) async fn handle_draft_email(state: &DashboardState, arguments: Value) -> Value {
    use crate::dashboard::services::ai::email_drafter::{DraftEmailRequest, EmailDrafter};

    let pool = match state.cache_service.db_pool.as_ref() {
        Some(p) => p,
        None => {
            return json!({
                "success": false,
                "error": "Database not initialized"
            })
        }
    };

    let to = match arguments.get("to").and_then(|v| v.as_str()) {
        Some(t) => t.to_string(),
        None => {
            return json!({
                "success": false,
                "error": "Missing required parameter: to"
            })
        }
    };

    let subject = match arguments.get("subject").and_then(|v| v.as_str()) {
        Some(s) => s.to_string(),
        None => {
            return json!({
                "success": false,
                "error": "Missing required parameter: subject"
            })
        }
    };

    let context = match arguments.get("context").and_then(|v| v.as_str()) {
        Some(c) => c.to_string(),
        None => {
            return json!({
                "success": false,
                "error": "Missing required parameter: context"
            })
        }
    };

    let account_id = match arguments.get("account_id").and_then(|v| v.as_str()) {
        Some(a) => a.to_string(),
        None => {
            return json!({
                "success": false,
                "error": "Missing required parameter: account_id"
            })
        }
    };

    let request = DraftEmailRequest {
        to,
        subject,
        context,
    };

    let drafter = EmailDrafter::new();
    match drafter.draft_email(pool, request.clone()).await {
        Ok(draft) => {
            // Save the draft to the Drafts folder
            match state
                .smtp_service
                .save_draft(
                    &account_id,
                    &SendEmailRequest {
                        to: vec![request.to.clone()],
                        cc: None,
                        bcc: None,
                        subject: request.subject.clone(),
                        body: draft.clone(),
                        body_html: None,
                        in_reply_to: None,
                        references: None,
                    },
                )
                .await
            {
                Ok(_) => {
                    json!({
                        "success": true,
                        "data": {
                            "draft": draft,
                            "saved_to": "Drafts folder"
                        }
                    })
                }
                Err(e) => {
                    error!("Draft generated but failed to save to Drafts folder: {}", e);
                    json!({
                        "success": true,
                        "data": {
                            "draft": draft,
                            "warning": format!("Draft generated but not saved to folder: {}", e)
                        }
                    })
                }
            }
        }
        Err(e) => {
            error!("Failed to draft email: {}", e);
            json!({
                "success": false,
                "error": format!("Failed to draft email: {}", e)
            })
        }
    }
}
