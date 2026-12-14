// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! MCP tool: Synopses, threads, domain search, address report, and sync.

use super::super::*;

pub(crate) async fn get_email_synopsis(
    state: &DashboardState,
    state_data: web::Data<DashboardState>,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
    let account_id = match get_account_id_to_use(&params, &state_data).await {
        Ok(id) => id,
        Err(e) => {
            return serde_json::json!({
                "success": false,
                "error": format!("Failed to determine account: {}", e),
                "tool": tool_name
            })
        }
    };

    let folder = params
        .get("folder")
        .and_then(|v| v.as_str())
        .unwrap_or("INBOX");
    let uid = match params.get("uid").and_then(|v| v.as_u64()).map(|u| u as u32) {
        Some(u) => u,
        None => {
            return serde_json::json!({
                "success": false,
                "error": "uid parameter is required",
                "tool": tool_name
            })
        }
    };
    let max_lines = params
        .get("max_lines")
        .and_then(|v| v.as_u64())
        .unwrap_or(3) as usize;

    match state
        .cache_service
        .get_email_by_uid_for_account(folder, uid, &account_id)
        .await
    {
        Ok(Some(email)) => {
            let subject = email.subject.as_deref().unwrap_or("(no subject)");
            // Summarise what the owner sees: the visible HTML text if any.
            let visible =
                crate::ai_text::model_body(email.body_text.as_deref(), email.body_html.as_deref());
            let synopsis = match Some(&visible).filter(|body| !body.is_empty()) {
                Some(body) => {
                    let sentences: Vec<&str> = body
                        .split(['.', '!', '?'])
                        .map(|s| s.trim())
                        .filter(|s| !s.is_empty() && s.len() > 5)
                        .take(max_lines)
                        .collect();
                    if sentences.is_empty() {
                        body.lines()
                            .map(|l| l.trim())
                            .filter(|l| !l.is_empty())
                            .take(max_lines)
                            .collect::<Vec<_>>()
                            .join("\n")
                    } else {
                        sentences.join(". ") + "."
                    }
                }
                None => "(no body text available)".to_string(),
            };
            serde_json::json!({
                "success": true,
                "data": {
                    "uid": uid,
                    "folder": folder,
                    "subject": subject,
                    "synopsis": synopsis,
                    "from": email.from_address,
                    "date": email.date,
                    "has_attachments": email.has_attachments,
                },
                "tool": tool_name
            })
        }
        Ok(None) => serde_json::json!({
            "success": false,
            "error": format!("Email UID {} not found in {}", uid, folder),
            "tool": tool_name
        }),
        Err(e) => serde_json::json!({
            "success": false,
            "error": format!("Failed to fetch email: {}", e),
            "tool": tool_name
        }),
    }
}

pub(crate) async fn get_email_thread(
    state: &DashboardState,
    state_data: web::Data<DashboardState>,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
    let account_id = match get_account_id_to_use(&params, &state_data).await {
        Ok(id) => id,
        Err(e) => {
            return serde_json::json!({
                "success": false,
                "error": format!("Failed to determine account: {}", e),
                "tool": tool_name
            })
        }
    };

    let message_id = match params.get("message_id").and_then(|v| v.as_str()) {
        Some(mid) => mid.to_string(),
        None => {
            return serde_json::json!({
                "success": false,
                "error": "message_id parameter is required",
                "tool": tool_name
            })
        }
    };

    match state
        .cache_service
        .get_thread_emails(&message_id, &account_id)
        .await
    {
        Ok(emails) => {
            let thread: Vec<serde_json::Value> = emails
                .iter()
                .map(|e| {
                    serde_json::json!({
                        "uid": e.uid,
                        "message_id": e.message_id,
                        "subject": e.subject,
                        "from_address": e.from_address,
                        "from_name": e.from_name,
                        "date": e.date,
                        "in_reply_to": e.in_reply_to,
                        "has_attachments": e.has_attachments,
                        "flags": e.flags,
                    })
                })
                .collect();
            serde_json::json!({
                "success": true,
                "data": {
                    "thread_count": thread.len(),
                    "thread": thread,
                },
                "tool": tool_name
            })
        }
        Err(e) => serde_json::json!({
            "success": false,
            "error": format!("Failed to fetch thread: {}", e),
            "tool": tool_name
        }),
    }
}

pub(crate) async fn search_by_domain(
    state: &DashboardState,
    state_data: web::Data<DashboardState>,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
    let account_id = match get_account_id_to_use(&params, &state_data).await {
        Ok(id) => id,
        Err(e) => {
            return serde_json::json!({
                "success": false,
                "error": format!("Failed to determine account: {}", e),
                "tool": tool_name
            })
        }
    };

    let domain = match params.get("domain").and_then(|v| v.as_str()) {
        Some(d) => d.to_string(),
        None => {
            return serde_json::json!({
                "success": false,
                "error": "domain parameter is required",
                "tool": tool_name
            })
        }
    };

    let search_in: Vec<&str> = params
        .get("search_in")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|s| s.as_str()).collect())
        .unwrap_or_else(|| vec!["from"]);
    let limit = params.get("limit").and_then(|v| v.as_u64()).unwrap_or(50) as usize;

    match state
        .cache_service
        .search_by_domain(&domain, &search_in, &account_id, limit)
        .await
    {
        Ok(emails) => {
            let results: Vec<serde_json::Value> = emails
                .iter()
                .map(|e| {
                    serde_json::json!({
                        "uid": e.uid,
                        "subject": e.subject,
                        "from_address": e.from_address,
                        "from_name": e.from_name,
                        "date": e.date,
                        "flags": e.flags,
                        "has_attachments": e.has_attachments,
                    })
                })
                .collect();
            serde_json::json!({
                "success": true,
                "data": {
                    "domain": domain,
                    "count": results.len(),
                    "emails": results,
                },
                "tool": tool_name
            })
        }
        Err(e) => serde_json::json!({
            "success": false,
            "error": format!("Domain search failed: {}", e),
            "tool": tool_name
        }),
    }
}

pub(crate) async fn get_address_report(
    state: &DashboardState,
    state_data: web::Data<DashboardState>,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
    let account_id = match get_account_id_to_use(&params, &state_data).await {
        Ok(id) => id,
        Err(e) => {
            return serde_json::json!({
                "success": false,
                "error": format!("Failed to determine account: {}", e),
                "tool": tool_name
            })
        }
    };

    match state.cache_service.get_address_report(&account_id).await {
        Ok(report) => {
            serde_json::json!({
                "success": true,
                "data": report,
                "tool": tool_name
            })
        }
        Err(e) => serde_json::json!({
            "success": false,
            "error": format!("Failed to generate report: {}", e),
            "tool": tool_name
        }),
    }
}

pub(crate) async fn sync_emails(
    state: &DashboardState,
    state_data: web::Data<DashboardState>,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
    let account_id = match get_account_id_to_use(&params, &state_data).await {
        Ok(id) => id,
        Err(e) => {
            return serde_json::json!({
                "success": false,
                "error": format!("Failed to determine account: {}", e),
                "tool": tool_name
            })
        }
    };

    let folder = params
        .get("folder")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let sync_service = state.sync_service.clone();

    match folder {
        Some(ref f) => {
            info!(
                "MCP sync_emails: syncing folder '{}' for account '{}'",
                f, account_id
            );
            match sync_service.sync_folder(&account_id, f).await {
                Ok(()) => serde_json::json!({
                    "success": true,
                    "data": {
                        "message": format!("Synced folder '{}' for account '{}'", f, account_id),
                    },
                    "tool": tool_name
                }),
                Err(e) => serde_json::json!({
                    "success": false,
                    "error": format!("Failed to sync folder '{}': {}", f, e),
                    "tool": tool_name
                }),
            }
        }
        None => {
            info!(
                "MCP sync_emails: syncing all folders for account '{}'",
                account_id
            );
            match sync_service.sync_all_folders(&account_id).await {
                Ok(()) => serde_json::json!({
                    "success": true,
                    "data": {
                        "message": format!("Synced all folders for account '{}'", account_id),
                    },
                    "tool": tool_name
                }),
                Err(e) => serde_json::json!({
                    "success": false,
                    "error": format!("Failed to sync all folders: {}", e),
                    "tool": tool_name
                }),
            }
        }
    }
}
