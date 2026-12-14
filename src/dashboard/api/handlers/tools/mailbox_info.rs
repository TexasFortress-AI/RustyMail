// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! MCP tool: Counts, folder stats, search, accounts, and fetching full messages.

use super::super::*;
use crate::dashboard::services::email::EmailService;
use std::sync::Arc;

pub(crate) async fn fetch_emails_with_mime(
    state_data: web::Data<DashboardState>,
    email_service: Arc<EmailService>,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
    let folder = match params.get("folder").and_then(|v| v.as_str()) {
        Some(f) => f,
        None => {
            return serde_json::json!({
                "success": false,
                "error": "Missing 'folder' parameter",
                "tool": tool_name
            })
        }
    };
    let uid = match params.get("uid").and_then(|v| v.as_u64()) {
        Some(u) => u as u32,
        None => {
            return serde_json::json!({
                "success": false,
                "error": "Missing 'uid' parameter",
                "tool": tool_name
            })
        }
    };

    // Get account ID from request or use default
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

    // fetch_emails expects an array of UIDs
    match email_service
        .fetch_emails_for_account(folder, &[uid], &account_id)
        .await
    {
        Ok(emails) => {
            // Return just the first email if found
            let email_data = emails.into_iter().next();
            serde_json::json!({
                "success": true,
                "data": email_data,
                "tool": tool_name
            })
        }
        Err(e) => {
            serde_json::json!({
                "success": false,
                "error": format!("Failed to fetch email: {}", e),
                "tool": tool_name
            })
        }
    }
}

pub(crate) async fn count_emails_in_folder(
    state: &DashboardState,
    state_data: web::Data<DashboardState>,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
    let folder = params
        .get("folder")
        .and_then(|v| v.as_str())
        .unwrap_or("INBOX");

    // Get account ID from request or use default
    match get_account_id_to_use(&params, &state_data).await {
        Ok(account_id) => {
            let account_email = match validate_account_exists(&account_id, state).await {
                Ok(id) => id,
                Err(e) => {
                    return serde_json::json!({
                        "success": false,
                        "error": format!("Failed to lookup account: {}", e)
                    });
                }
            };

            match state
                .cache_service
                .count_emails_in_folder_for_account(folder, &account_email)
                .await
            {
                Ok(count) => {
                    serde_json::json!({
                        "success": true,
                        "data": {
                            "count": count,
                            "folder": folder
                        },
                        "tool": tool_name
                    })
                }
                Err(e) => {
                    serde_json::json!({
                        "success": false,
                        "error": format!("Failed to count emails: {}", e),
                        "tool": tool_name
                    })
                }
            }
        }
        Err(e) => {
            serde_json::json!({
                "success": false,
                "error": format!("Failed to determine account: {}", e),
                "tool": tool_name
            })
        }
    }
}

pub(crate) async fn get_folder_stats(
    state: &DashboardState,
    state_data: web::Data<DashboardState>,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
    let folder = params
        .get("folder")
        .and_then(|v| v.as_str())
        .unwrap_or("INBOX");

    // Get account ID from request or use default
    match get_account_id_to_use(&params, &state_data).await {
        Ok(account_id) => {
            let account_email = match validate_account_exists(&account_id, state).await {
                Ok(id) => id,
                Err(e) => {
                    return serde_json::json!({
                        "success": false,
                        "error": format!("Failed to lookup account: {}", e)
                    });
                }
            };

            match state
                .cache_service
                .get_folder_stats_for_account(folder, &account_email)
                .await
            {
                Ok(stats) => {
                    serde_json::json!({
                        "success": true,
                        "data": stats,
                        "tool": tool_name
                    })
                }
                Err(e) => {
                    serde_json::json!({
                        "success": false,
                        "error": format!("Failed to get folder stats: {}", e),
                        "tool": tool_name
                    })
                }
            }
        }
        Err(e) => {
            serde_json::json!({
                "success": false,
                "error": format!("Failed to determine account: {}", e),
                "tool": tool_name
            })
        }
    }
}

pub(crate) async fn search_cached_emails(
    state: &DashboardState,
    state_data: web::Data<DashboardState>,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
    let folder = params
        .get("folder")
        .and_then(|v| v.as_str())
        .unwrap_or("INBOX");
    let query = params.get("query").and_then(|v| v.as_str());
    let limit = params
        .get("limit")
        .and_then(|v| v.as_u64())
        .map(|v| v as usize)
        .unwrap_or(20);

    // Get account ID from request or use default
    match get_account_id_to_use(&params, &state_data).await {
        Ok(account_id) => {
            let account_email = match validate_account_exists(&account_id, state).await {
                Ok(id) => id,
                Err(e) => {
                    return serde_json::json!({
                        "success": false,
                        "error": format!("Failed to lookup account: {}", e)
                    });
                }
            };

            if let Some(query) = query {
                match state
                    .cache_service
                    .search_indexed_emails_for_account(folder, query, limit, &account_email)
                    .await
                {
                    Ok(emails) => {
                        serde_json::json!({
                            "success": true,
                            "data": emails,
                            "query": query,
                            "folder": folder,
                            "count": emails.len(),
                            "tool": tool_name
                        })
                    }
                    Err(e) => {
                        serde_json::json!({
                            "success": false,
                            "error": format!("Failed to search emails: {}", e),
                            "tool": tool_name
                        })
                    }
                }
            } else {
                serde_json::json!({
                    "success": false,
                    "error": "query parameter is required",
                    "tool": tool_name
                })
            }
        }
        Err(e) => {
            serde_json::json!({
                "success": false,
                "error": format!("Failed to determine account: {}", e),
                "tool": tool_name
            })
        }
    }
}

pub(crate) async fn list_accounts(state: &DashboardState, tool_name: &str) -> serde_json::Value {
    // List all configured email accounts
    let account_service = state.account_service.lock().await;
    match account_service.list_accounts().await {
        Ok(accounts) => {
            serde_json::json!({
                "success": true,
                "data": accounts,
                "count": accounts.len(),
                "tool": tool_name
            })
        }
        Err(e) => {
            serde_json::json!({
                "success": false,
                "error": format!("Failed to list accounts: {}", e),
                "tool": tool_name
            })
        }
    }
}
