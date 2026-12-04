// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! MCP port tools: verified moves of one message or a batch.

use super::*;

/// Tool for atomic move operations (single message)
pub async fn atomic_move_message_tool(
    session: Arc<dyn AsyncImapOps>,
    _state: Arc<TokioMutex<McpPortState>>,
    params: Option<Value>,
) -> Result<Value, JsonRpcError> {
    let params = params.ok_or_else(|| JsonRpcError::invalid_params("Parameters are required"))?;

    // Extract parameters
    let uid = params
        .get("uid")
        .and_then(|v| v.as_u64())
        .map(|u| u as u32)
        .ok_or_else(|| JsonRpcError::invalid_params("uid parameter is required as number"))?;

    let from_folder = params
        .get("from_folder")
        .and_then(|v| v.as_str())
        .ok_or_else(|| {
            JsonRpcError::invalid_params("from_folder parameter is required as string")
        })?;

    let to_folder = params
        .get("to_folder")
        .and_then(|v| v.as_str())
        .ok_or_else(|| JsonRpcError::invalid_params("to_folder parameter is required as string"))?;

    // Perform atomic move operation
    session
        .move_email(uid, from_folder, to_folder)
        .await
        .map_err(|e| {
            let mut error = crate::error::ErrorMapper::to_jsonrpc_error(
                &e,
                Some("atomic_move_message".to_string()),
            );
            if let Some(data) = error.data.as_mut() {
                if let Some(obj) = data.as_object_mut() {
                    obj.insert(
                        "uid".to_string(),
                        serde_json::to_value(uid).unwrap_or_default(),
                    );
                    obj.insert(
                        "from_folder".to_string(),
                        serde_json::Value::String(from_folder.to_string()),
                    );
                    obj.insert(
                        "to_folder".to_string(),
                        serde_json::Value::String(to_folder.to_string()),
                    );
                }
            }
            error
        })?;

    Ok(json!({
        "success": true,
        "message": format!("Successfully moved message UID {} from {} to {}", uid, from_folder, to_folder),
        "uid": uid,
        "from_folder": from_folder,
        "to_folder": to_folder
    }))
}

/// Tool for atomic batch move operations (multiple messages)
pub async fn atomic_batch_move_tool(
    session: Arc<dyn AsyncImapOps>,
    _state: Arc<TokioMutex<McpPortState>>,
    params: Option<Value>,
) -> Result<Value, JsonRpcError> {
    let params = params.ok_or_else(|| JsonRpcError::invalid_params("Parameters are required"))?;

    // Extract UIDs
    let uids = if let Some(uids_array) = params.get("uids") {
        if let Some(uids_vec) = uids_array.as_array() {
            uids_vec
                .iter()
                .filter_map(|v| v.as_u64().map(|u| u as u32))
                .collect::<Vec<u32>>()
        } else {
            return Err(JsonRpcError::invalid_params(
                "uids must be an array of numbers",
            ));
        }
    } else {
        return Err(JsonRpcError::invalid_params("uids parameter is required"));
    };

    if uids.is_empty() {
        return Err(JsonRpcError::invalid_params(
            "At least one UID must be provided",
        ));
    }

    let from_folder = params
        .get("from_folder")
        .and_then(|v| v.as_str())
        .ok_or_else(|| {
            JsonRpcError::invalid_params("from_folder parameter is required as string")
        })?;

    let to_folder = params
        .get("to_folder")
        .and_then(|v| v.as_str())
        .ok_or_else(|| JsonRpcError::invalid_params("to_folder parameter is required as string"))?;

    // Use the efficient batch move method
    session
        .move_messages(&uids, from_folder, to_folder)
        .await
        .map_err(|e| {
            let mut error = crate::error::ErrorMapper::to_jsonrpc_error(
                &e,
                Some("atomic_batch_move".to_string()),
            );
            if let Some(data) = error.data.as_mut() {
                if let Some(obj) = data.as_object_mut() {
                    obj.insert(
                        "uids".to_string(),
                        serde_json::to_value(&uids).unwrap_or_default(),
                    );
                    obj.insert(
                        "from_folder".to_string(),
                        serde_json::Value::String(from_folder.to_string()),
                    );
                    obj.insert(
                        "to_folder".to_string(),
                        serde_json::Value::String(to_folder.to_string()),
                    );
                }
            }
            error
        })?;

    Ok(json!({
        "success": true,
        "message": format!("Successfully moved {} messages from {} to {}",
            uids.len(), from_folder, to_folder),
        "moved_uids": uids,
        "from_folder": from_folder,
        "to_folder": to_folder
    }))
}
