// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! MCP tool: Moving messages and expunging.

use super::super::*;
use crate::dashboard::services::email::EmailService;
use std::sync::Arc;

pub(crate) async fn atomic_move_message(
    state_data: web::Data<DashboardState>,
    email_service: Arc<EmailService>,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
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
    let from_folder = match params
        .get("source_folder")
        .or_else(|| params.get("from_folder"))
        .and_then(|v| v.as_str())
    {
        Some(f) => f,
        None => {
            return serde_json::json!({
                "success": false,
                "error": "Missing 'source_folder' parameter",
                "tool": tool_name
            })
        }
    };
    let to_folder = match params
        .get("target_folder")
        .or_else(|| params.get("to_folder"))
        .and_then(|v| v.as_str())
    {
        Some(t) => t,
        None => {
            return serde_json::json!({
                "success": false,
                "error": "Missing 'target_folder' parameter",
                "tool": tool_name
            })
        }
    };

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

    match email_service
        .atomic_move_message_for_account(uid, from_folder, to_folder, &account_id)
        .await
    {
        Ok(destination_verified) => {
            serde_json::json!({
                "success": true,
                "data": {
                    "uid": uid,
                    "from_folder": from_folder,
                    "to_folder": to_folder,
                    "destination_verified": destination_verified
                },
                "tool": tool_name
            })
        }
        Err(e) => {
            serde_json::json!({
                "success": false,
                "error": format!("Failed to move message: {}", e),
                "tool": tool_name
            })
        }
    }
}

pub(crate) async fn atomic_batch_move(
    state_data: web::Data<DashboardState>,
    email_service: Arc<EmailService>,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
    let uids = match params.get("uids").and_then(|v| v.as_array()) {
        Some(arr) => arr
            .iter()
            .filter_map(|v| v.as_u64())
            .map(|v| v as u32)
            .collect::<Vec<u32>>(),
        None => {
            return serde_json::json!({
                "success": false,
                "error": "Missing 'uids' parameter",
                "tool": tool_name
            })
        }
    };
    let from_folder = match params
        .get("source_folder")
        .or_else(|| params.get("from_folder"))
        .and_then(|v| v.as_str())
    {
        Some(f) => f,
        None => {
            return serde_json::json!({
                "success": false,
                "error": "Missing 'source_folder' parameter",
                "tool": tool_name
            })
        }
    };
    let to_folder = match params
        .get("target_folder")
        .or_else(|| params.get("to_folder"))
        .and_then(|v| v.as_str())
    {
        Some(t) => t,
        None => {
            return serde_json::json!({
                "success": false,
                "error": "Missing 'target_folder' parameter",
                "tool": tool_name
            })
        }
    };

    if uids.is_empty() {
        return serde_json::json!({
            "success": false,
            "error": "'uids' parameter cannot be empty",
            "tool": tool_name
        });
    }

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

    match email_service
        .atomic_batch_move_for_account(&uids, from_folder, to_folder, &account_id)
        .await
    {
        Ok(destination_unverified_uids) => {
            serde_json::json!({
                "success": true,
                "data": {
                    "uids": uids,
                    "from_folder": from_folder,
                    "to_folder": to_folder,
                    "count": uids.len(),
                    "destination_unverified_uids": destination_unverified_uids
                },
                "tool": tool_name
            })
        }
        Err(e) => {
            serde_json::json!({
                "success": false,
                "error": format!("Failed to batch move messages: {}", e),
                "tool": tool_name
            })
        }
    }
}

pub(crate) async fn expunge(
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

    match email_service.expunge_for_account(folder, &account_id).await {
        Ok(_) => {
            serde_json::json!({
                "success": true,
                "data": {
                    "folder": folder
                },
                "tool": tool_name
            })
        }
        Err(e) => {
            serde_json::json!({
                "success": false,
                "error": format!("Failed to expunge folder: {}", e),
                "tool": tool_name
            })
        }
    }
}
