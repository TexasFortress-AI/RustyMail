// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! MCP tool: Cached email listings and lookups by UID or position.

use super::super::*;

pub(crate) async fn list_cached_emails(
    state: &DashboardState,
    state_data: web::Data<DashboardState>,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
    let folder = params
        .get("folder")
        .and_then(|v| v.as_str())
        .unwrap_or("INBOX");
    let limit = params
        .get("limit")
        .and_then(|v| v.as_u64())
        .map(|v| v as usize)
        .unwrap_or(20);
    let offset = params
        .get("offset")
        .and_then(|v| v.as_u64())
        .map(|v| v as usize)
        .unwrap_or(0);
    let preview_mode = params
        .get("preview_mode")
        .and_then(|v| v.as_bool())
        .unwrap_or(true); // Default to preview mode for token efficiency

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
                .get_cached_emails_for_account(folder, &account_email, limit, offset, preview_mode)
                .await
            {
                Ok(emails) => {
                    serde_json::json!({
                        "success": true,
                        "data": emails,
                        "folder": folder,
                        "count": emails.len(),
                        "tool": tool_name
                    })
                }
                Err(e) => {
                    serde_json::json!({
                        "success": false,
                        "error": format!("Failed to get cached emails: {}", e),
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

pub(crate) async fn get_email_by_uid(
    state: &DashboardState,
    state_data: web::Data<DashboardState>,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
    let folder = params
        .get("folder")
        .and_then(|v| v.as_str())
        .unwrap_or("INBOX");
    let uid = params.get("uid").and_then(|v| v.as_u64()).map(|v| v as u32);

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
            if let Some(uid) = uid {
                match state
                    .cache_service
                    .get_email_by_uid_for_account(folder, uid, &account_email)
                    .await
                {
                    Ok(Some(email)) => {
                        // Serialize email and parse attachment_parts from
                        // JSON string into a proper nested array
                        let mut data =
                            serde_json::to_value(&email).unwrap_or_else(|_| serde_json::json!({}));
                        if let Some(parts_str) =
                            data.get("attachment_parts").and_then(|v| v.as_str())
                        {
                            if let Ok(parts) = serde_json::from_str::<serde_json::Value>(parts_str)
                            {
                                data["attachment_parts"] = parts;
                            }
                        }
                        // Fallback: if attachment_parts is still null but has_attachments
                        // is true, query attachment_metadata table directly.
                        let parts_is_null = data
                            .get("attachment_parts")
                            .map(|v| v.is_null())
                            .unwrap_or(true);
                        if parts_is_null && email.has_attachments {
                            if let (Some(pool), Some(ref msg_id)) =
                                (state.cache_service.db_pool.as_ref(), &email.message_id)
                            {
                                if let Ok(metas) = crate::dashboard::services::attachment_storage::get_attachments_metadata(pool, &account_email, msg_id).await {
                                    if !metas.is_empty() {
                                        let parts: Vec<serde_json::Value> = metas.iter().map(|m| {
                                            serde_json::json!({
                                                "filename": m.filename,
                                                "content_type": m.content_type,
                                                "size": m.size_bytes
                                            })
                                        }).collect();
                                        data["attachment_parts"] = serde_json::json!(parts);
                                    }
                                }
                            }
                        }
                        serde_json::json!({
                            "success": true,
                            "data": data,
                            "tool": tool_name
                        })
                    }
                    Ok(None) => {
                        serde_json::json!({
                            "success": false,
                            "error": format!("Email with UID {} not found in {}", uid, folder),
                            "tool": tool_name
                        })
                    }
                    Err(e) => {
                        serde_json::json!({
                            "success": false,
                            "error": format!("Failed to get email by UID: {}", e),
                            "tool": tool_name
                        })
                    }
                }
            } else {
                serde_json::json!({
                    "success": false,
                    "error": "UID parameter is required",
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

pub(crate) async fn get_email_by_index(
    state: &DashboardState,
    state_data: web::Data<DashboardState>,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
    let folder = params
        .get("folder")
        .and_then(|v| v.as_str())
        .unwrap_or("INBOX");
    let index = params
        .get("index")
        .and_then(|v| v.as_u64())
        .map(|v| v as usize);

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
            if let Some(index) = index {
                // Get emails sorted by date DESC, then select by index
                // Dashboard UI needs full content for display
                match state
                    .cache_service
                    .get_cached_emails_for_account(folder, &account_email, index + 1, index, false)
                    .await
                {
                    Ok(emails) if !emails.is_empty() => {
                        serde_json::json!({
                            "success": true,
                            "data": emails[0],
                            "tool": tool_name
                        })
                    }
                    Ok(_) => {
                        serde_json::json!({
                            "success": false,
                            "error": format!("No email at index {} in {}", index, folder),
                            "tool": tool_name
                        })
                    }
                    Err(e) => {
                        serde_json::json!({
                            "success": false,
                            "error": format!("Failed to get email by index: {}", e),
                            "tool": tool_name
                        })
                    }
                }
            } else {
                serde_json::json!({
                    "success": false,
                    "error": "index parameter is required",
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
