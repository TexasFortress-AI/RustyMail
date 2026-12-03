// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! MCP tool: Folder tools.

use super::super::*;
use crate::dashboard::services::email::EmailService;
use std::sync::Arc;

pub(crate) async fn list_folders(
    state_data: web::Data<DashboardState>,
    email_service: Arc<EmailService>,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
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

    match email_service.list_folders_for_account(&account_id).await {
        Ok(folders) => {
            serde_json::json!({
                "success": true,
                "data": folders,
                "tool": tool_name
            })
        }
        Err(e) => {
            serde_json::json!({
                "success": false,
                "error": format!("Failed to list folders: {}", e),
                "tool": tool_name
            })
        }
    }
}

pub(crate) async fn list_folders_hierarchical(
    state_data: web::Data<DashboardState>,
    email_service: Arc<EmailService>,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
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

    // For now, just use regular list_folders since hierarchical is not implemented
    match email_service.list_folders_for_account(&account_id).await {
        Ok(folders) => {
            serde_json::json!({
                "success": true,
                "data": folders,
                "tool": tool_name,
                "note": "Using flat list - hierarchical not yet implemented"
            })
        }
        Err(e) => {
            serde_json::json!({
                "success": false,
                "error": format!("Failed to list folders: {}", e),
                "tool": tool_name
            })
        }
    }
}

pub(crate) async fn create_folder(
    state_data: web::Data<DashboardState>,
    email_service: Arc<EmailService>,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
    let folder_name = match params.get("folder_name").and_then(|v| v.as_str()) {
        Some(f) => f,
        None => {
            return serde_json::json!({
                "success": false,
                "error": "Missing 'folder_name' parameter",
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

    match email_service
        .create_folder_for_account(folder_name, &account_id)
        .await
    {
        Ok(_) => {
            serde_json::json!({
                "success": true,
                "data": {
                    "folder_name": folder_name,
                    "account_id": account_id
                },
                "tool": tool_name
            })
        }
        Err(e) => {
            serde_json::json!({
                "success": false,
                "error": format!("Failed to create folder: {}", e),
                "tool": tool_name
            })
        }
    }
}

pub(crate) async fn delete_folder(
    state_data: web::Data<DashboardState>,
    email_service: Arc<EmailService>,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
    let folder_name = match params.get("folder_name").and_then(|v| v.as_str()) {
        Some(f) => f,
        None => {
            return serde_json::json!({
                "success": false,
                "error": "Missing 'folder_name' parameter",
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

    match email_service
        .delete_folder_for_account(folder_name, &account_id)
        .await
    {
        Ok(_) => {
            serde_json::json!({
                "success": true,
                "data": {
                    "folder_name": folder_name,
                    "account_id": account_id
                },
                "tool": tool_name
            })
        }
        Err(e) => {
            serde_json::json!({
                "success": false,
                "error": format!("Failed to delete folder: {}", e),
                "tool": tool_name
            })
        }
    }
}

pub(crate) async fn rename_folder(
    state_data: web::Data<DashboardState>,
    email_service: Arc<EmailService>,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
    let old_name = match params.get("old_name").and_then(|v| v.as_str()) {
        Some(f) => f,
        None => {
            return serde_json::json!({
                "success": false,
                "error": "Missing 'old_name' parameter",
                "tool": tool_name
            })
        }
    };
    let new_name = match params.get("new_name").and_then(|v| v.as_str()) {
        Some(f) => f,
        None => {
            return serde_json::json!({
                "success": false,
                "error": "Missing 'new_name' parameter",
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

    match email_service
        .rename_folder_for_account(old_name, new_name, &account_id)
        .await
    {
        Ok(_) => {
            serde_json::json!({
                "success": true,
                "data": {
                    "old_name": old_name,
                    "new_name": new_name,
                    "account_id": account_id
                },
                "tool": tool_name
            })
        }
        Err(e) => {
            serde_json::json!({
                "success": false,
                "error": format!("Failed to rename folder: {}", e),
                "tool": tool_name
            })
        }
    }
}
