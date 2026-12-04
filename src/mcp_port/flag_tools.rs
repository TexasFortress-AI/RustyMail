// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! MCP port tools: deleted and read flags; deleting, undeleting and expunging.

use super::*;

/// Tool for marking messages as deleted (sets \Deleted flag but doesn't expunge)
pub async fn mark_as_deleted_tool(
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

    // Mark messages as deleted
    session.mark_as_deleted(&uids).await.map_err(|e| {
        let mut error =
            crate::error::ErrorMapper::to_jsonrpc_error(&e, Some("mark_as_deleted".to_string()));
        if let Some(data) = error.data.as_mut() {
            if let Some(obj) = data.as_object_mut() {
                obj.insert(
                    "uids".to_string(),
                    serde_json::to_value(&uids).unwrap_or_default(),
                );
            }
        }
        error
    })?;

    Ok(json!({
        "success": true,
        "message": format!("Successfully marked {} messages as deleted", uids.len()),
        "marked_uids": uids,
        "note": "Messages are marked with \\Deleted flag but not yet expunged. Call expunge to permanently remove them."
    }))
}

/// Tool for deleting messages permanently (marks as deleted and expunges)
pub async fn delete_messages_tool(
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

    // Delete messages permanently
    session.delete_messages(&uids).await.map_err(|e| {
        let mut error =
            crate::error::ErrorMapper::to_jsonrpc_error(&e, Some("delete_messages".to_string()));
        if let Some(data) = error.data.as_mut() {
            if let Some(obj) = data.as_object_mut() {
                obj.insert(
                    "uids".to_string(),
                    serde_json::to_value(&uids).unwrap_or_default(),
                );
            }
        }
        error
    })?;

    Ok(json!({
        "success": true,
        "message": format!("Successfully deleted {} messages permanently", uids.len()),
        "deleted_uids": uids,
        "note": "Messages have been marked as deleted and expunged. This action cannot be undone."
    }))
}

/// Tool for undeleting messages (removes \Deleted flag)
pub async fn undelete_messages_tool(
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

    // Undelete messages
    session.undelete_messages(&uids).await.map_err(|e| {
        let mut error =
            crate::error::ErrorMapper::to_jsonrpc_error(&e, Some("undelete_messages".to_string()));
        if let Some(data) = error.data.as_mut() {
            if let Some(obj) = data.as_object_mut() {
                obj.insert(
                    "uids".to_string(),
                    serde_json::to_value(&uids).unwrap_or_default(),
                );
            }
        }
        error
    })?;

    Ok(json!({
        "success": true,
        "message": format!("Successfully undeleted {} messages", uids.len()),
        "undeleted_uids": uids,
        "note": "\\Deleted flag has been removed from these messages"
    }))
}

/// Tool for expunging deleted messages (permanently removes messages marked with \Deleted)
pub async fn expunge_tool(
    session: Arc<dyn AsyncImapOps>,
    _state: Arc<TokioMutex<McpPortState>>,
    _params: Option<Value>,
) -> Result<Value, JsonRpcError> {
    // Expunge all deleted messages in the current folder
    session.expunge().await.map_err(|e| {
        crate::error::ErrorMapper::to_jsonrpc_error(&e, Some("expunge".to_string()))
    })?;

    Ok(json!({
        "success": true,
        "message": "Successfully expunged all messages marked as deleted",
        "note": "All messages with \\Deleted flag have been permanently removed from the current folder"
    }))
}

/// Tool for marking messages as read (adds \Seen flag)
pub async fn mark_as_read_tool(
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

    // Mark messages as read by adding \Seen flag
    session
        .store_flags(&uids, FlagOperation::Add, &["\\Seen".to_string()])
        .await
        .map_err(|e| {
            let mut error =
                crate::error::ErrorMapper::to_jsonrpc_error(&e, Some("mark_as_read".to_string()));
            if let Some(data) = error.data.as_mut() {
                if let Some(obj) = data.as_object_mut() {
                    obj.insert(
                        "uids".to_string(),
                        serde_json::to_value(&uids).unwrap_or_default(),
                    );
                }
            }
            error
        })?;

    Ok(json!({
        "success": true,
        "message": format!("Successfully marked {} messages as read", uids.len()),
        "marked_uids": uids,
        "note": "\\Seen flag has been added to these messages"
    }))
}

/// Tool for marking messages as unread (removes \Seen flag)
pub async fn mark_as_unread_tool(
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

    // Mark messages as unread by removing \Seen flag
    session
        .store_flags(&uids, FlagOperation::Remove, &["\\Seen".to_string()])
        .await
        .map_err(|e| {
            let mut error =
                crate::error::ErrorMapper::to_jsonrpc_error(&e, Some("mark_as_unread".to_string()));
            if let Some(data) = error.data.as_mut() {
                if let Some(obj) = data.as_object_mut() {
                    obj.insert(
                        "uids".to_string(),
                        serde_json::to_value(&uids).unwrap_or_default(),
                    );
                }
            }
            error
        })?;

    Ok(json!({
        "success": true,
        "message": format!("Successfully marked {} messages as unread", uids.len()),
        "marked_uids": uids,
        "note": "\\Seen flag has been removed from these messages"
    }))
}
