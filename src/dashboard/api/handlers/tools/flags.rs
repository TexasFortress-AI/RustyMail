// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! MCP tool: Read, unread and deleted flags.

use super::super::*;
use crate::dashboard::services::email::EmailService;
use std::sync::Arc;

pub(crate) async fn mark_as_read(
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
        .mark_as_read_for_account(folder, &uids, &account_id)
        .await
    {
        Ok(_) => {
            serde_json::json!({
                "success": true,
                "data": {
                    "uids": uids,
                    "folder": folder,
                    "count": uids.len()
                },
                "tool": tool_name
            })
        }
        Err(e) => {
            serde_json::json!({
                "success": false,
                "error": format!("Failed to mark messages as read: {}", e),
                "tool": tool_name
            })
        }
    }
}

pub(crate) async fn mark_as_unread(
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
        .mark_as_unread_for_account(folder, &uids, &account_id)
        .await
    {
        Ok(_) => {
            serde_json::json!({
                "success": true,
                "data": {
                    "uids": uids,
                    "folder": folder,
                    "count": uids.len()
                },
                "tool": tool_name
            })
        }
        Err(e) => {
            serde_json::json!({
                "success": false,
                "error": format!("Failed to mark messages as unread: {}", e),
                "tool": tool_name
            })
        }
    }
}

pub(crate) async fn mark_as_deleted(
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
        .mark_as_deleted_for_account(folder, &uids, &account_id)
        .await
    {
        Ok(_) => {
            serde_json::json!({
                "success": true,
                "data": {
                    "uids": uids,
                    "folder": folder,
                    "count": uids.len()
                },
                "tool": tool_name
            })
        }
        Err(e) => {
            serde_json::json!({
                "success": false,
                "error": format!("Failed to mark messages as deleted: {}", e),
                "tool": tool_name
            })
        }
    }
}

pub(crate) async fn delete_messages(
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
        .delete_messages_for_account(folder, &uids, &account_id)
        .await
    {
        Ok(_) => {
            serde_json::json!({
                "success": true,
                "data": {
                    "uids": uids,
                    "folder": folder,
                    "count": uids.len()
                },
                "tool": tool_name
            })
        }
        Err(e) => {
            serde_json::json!({
                "success": false,
                "error": format!("Failed to delete messages: {}", e),
                "tool": tool_name
            })
        }
    }
}

pub(crate) async fn undelete_messages(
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
        .undelete_messages_for_account(folder, &uids, &account_id)
        .await
    {
        Ok(_) => {
            serde_json::json!({
                "success": true,
                "data": {
                    "uids": uids,
                    "folder": folder,
                    "count": uids.len()
                },
                "tool": tool_name
            })
        }
        Err(e) => {
            serde_json::json!({
                "success": false,
                "error": format!("Failed to undelete messages: {}", e),
                "tool": tool_name
            })
        }
    }
}
