// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! MCP tool: Listing and cleaning up attachments.

use super::super::*;
use crate::dashboard::services::email::EmailService;
use std::sync::Arc;

pub(crate) async fn list_email_attachments(
    state: &DashboardState,
    state_data: web::Data<DashboardState>,
    email_service: Arc<EmailService>,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
    use crate::dashboard::services::attachment_storage;

    // Get account ID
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

    // Get database pool
    let db_pool = match state.cache_service.db_pool.as_ref() {
        Some(pool) => pool,
        None => {
            return serde_json::json!({
                "success": false,
                "error": "Database not available",
                "tool": tool_name
            })
        }
    };

    let folder_param = params.get("folder").and_then(|v| v.as_str());
    let uid_param = params.get("uid").and_then(|v| v.as_u64()).map(|u| u as u32);

    // Fast path: read attachment_parts from the emails cache table.
    // This avoids expensive IMAP re-fetch and works for all synced emails.
    // Enriches with storage_path/downloaded_at from attachment_metadata when available.
    if let (Some(folder), Some(uid)) = (folder_param, uid_param) {
        if let Ok(Some(cached)) = state
            .cache_service
            .get_email_by_uid_for_account(folder, uid, &account_id)
            .await
        {
            if let Some(ref parts_json) = cached.attachment_parts {
                if let Ok(mut parts) = serde_json::from_str::<serde_json::Value>(parts_json) {
                    // Enrich with attachment_metadata (storage_path, downloaded_at, etc.)
                    if let Some(ref msg_id) = cached.message_id {
                        if let Ok(metas) = attachment_storage::get_attachments_metadata(
                            db_pool,
                            &account_id,
                            msg_id,
                        )
                        .await
                        {
                            if let Some(arr) = parts.as_array_mut() {
                                for part in arr.iter_mut() {
                                    let fname =
                                        part.get("filename").and_then(|v| v.as_str()).unwrap_or("");
                                    if let Some(meta) = metas.iter().find(|m| m.filename == fname) {
                                        part["storage_path"] = serde_json::json!(meta.storage_path);
                                        part["downloaded_at"] =
                                            serde_json::json!(meta.downloaded_at);
                                        part["content_id"] = serde_json::json!(meta.content_id);
                                        part["size_bytes"] = serde_json::json!(meta.size_bytes);
                                    }
                                }
                            }
                        }
                    }
                    return serde_json::json!({
                        "success": true,
                        "data": {
                            "account_id": account_id,
                            "folder": folder,
                            "uid": uid,
                            "attachments": parts,
                            "count": parts.as_array().map(|a| a.len()).unwrap_or(0),
                        },
                        "tool": tool_name
                    });
                }
            }
        }
    }

    // Slow path: resolve message_id and query attachment_metadata table
    let (message_id, folder_opt, uid_opt) =
        if let Some(msg_id) = params.get("message_id").and_then(|v| v.as_str()) {
            (msg_id.to_string(), None, None)
        } else {
            let folder = match folder_param {
                Some(f) => f,
                None => {
                    return serde_json::json!({
                        "success": false,
                        "error": "folder parameter required when message_id not provided",
                        "tool": tool_name
                    })
                }
            };

            let uid = match uid_param {
                Some(u) => u,
                None => {
                    return serde_json::json!({
                        "success": false,
                        "error": "uid parameter required when message_id not provided",
                        "tool": tool_name
                    })
                }
            };

            let msg_id = match email_service
                .fetch_emails_for_account(folder, &[uid], &account_id)
                .await
            {
                Ok(mut emails) if !emails.is_empty() => {
                    let email = emails.remove(0);
                    attachment_storage::ensure_message_id(&email, &account_id)
                }
                Ok(_) => {
                    return serde_json::json!({
                        "success": false,
                        "error": format!("Email with UID {} not found", uid),
                        "tool": tool_name
                    })
                }
                Err(e) => {
                    return serde_json::json!({
                        "success": false,
                        "error": format!("Failed to fetch email: {}", e),
                        "tool": tool_name
                    })
                }
            };

            (msg_id, Some(folder.to_string()), Some(uid))
        };

    // Get attachments metadata from database
    let attachments =
        match attachment_storage::get_attachments_metadata(db_pool, &account_id, &message_id).await
        {
            Ok(atts) => atts,
            Err(e) => {
                return serde_json::json!({
                    "success": false,
                    "error": format!("Failed to get attachments: {}", e),
                    "tool": tool_name
                })
            }
        };

    // If no attachments found in database and we have folder+uid, fetch from IMAP
    if let (true, Some(folder), Some(uid)) = (attachments.is_empty(), folder_opt, uid_opt) {
        debug!(
            "No attachments in database for message_id {}. Fetching from IMAP...",
            message_id
        );

        match email_service
            .fetch_email_with_attachments(&folder, uid, &account_id)
            .await
        {
            Ok((_, attachment_infos)) => {
                serde_json::json!({
                    "success": true,
                    "data": {
                        "message_id": message_id,
                        "account_id": account_id,
                        "attachments": attachment_infos,
                        "count": attachment_infos.len(),
                        "fetched_from_imap": true,
                    },
                    "tool": tool_name
                })
            }
            Err(e) => {
                serde_json::json!({
                    "success": false,
                    "error": format!("Failed to fetch attachments from IMAP: {}", e),
                    "tool": tool_name
                })
            }
        }
    } else {
        serde_json::json!({
            "success": true,
            "data": {
                "message_id": message_id,
                "account_id": account_id,
                "attachments": attachments,
                "count": attachments.len(),
            },
            "tool": tool_name
        })
    }
}

pub(crate) async fn cleanup_attachments(
    state: &DashboardState,
    state_data: web::Data<DashboardState>,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
    use crate::dashboard::services::attachment_storage;

    // Get required parameters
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
        Some(id) => id,
        None => {
            return serde_json::json!({
                "success": false,
                "error": "message_id parameter is required",
                "tool": tool_name
            })
        }
    };

    // Get database pool
    let db_pool = match state.cache_service.db_pool.as_ref() {
        Some(pool) => pool,
        None => {
            return serde_json::json!({
                "success": false,
                "error": "Database not available",
                "tool": tool_name
            })
        }
    };

    // Delete attachments
    match attachment_storage::delete_attachments_for_email(db_pool, message_id, &account_id).await {
        Ok(_) => {
            serde_json::json!({
                "success": true,
                "message": format!("Attachments deleted for message {}", message_id),
                "message_id": message_id,
                "account_id": account_id,
                "tool": tool_name
            })
        }
        Err(e) => {
            serde_json::json!({
                "success": false,
                "error": format!("Failed to delete attachments: {}", e),
                "tool": tool_name
            })
        }
    }
}
