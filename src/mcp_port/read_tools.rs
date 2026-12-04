// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! MCP port tools that read: folders, search, fetching messages, and accounts.

use super::*;

// Example Tool: List Folders
// Commenting out McpResult, McpError
pub async fn list_folders_tool(
    session: Arc<dyn AsyncImapOps>,
    _state: Arc<TokioMutex<McpPortState>>,
    params: Option<Value>,
) -> Result<Value, JsonRpcError> {
    // Use Value/JsonRpcError
    let folders = session.list_folders().await.map_err(|e| {
        // Create error with structured details including operation context
        let mut error =
            crate::error::ErrorMapper::to_jsonrpc_error(&e, Some("list_folders".to_string()));
        // Add params to the error data if available
        if let Some(p) = params.as_ref() {
            if let Some(data) = error.data.as_mut() {
                if let Some(obj) = data.as_object_mut() {
                    obj.insert("params".to_string(), p.clone());
                }
            }
        }
        error
    })?;
    serde_json::to_value(folders).map_err(|e| JsonRpcError::internal_error(e.to_string()))
}

/// Tool for listing folders with hierarchical structure
pub async fn list_folders_hierarchical_tool(
    session: Arc<dyn AsyncImapOps>,
    _state: Arc<TokioMutex<McpPortState>>,
    params: Option<Value>,
) -> Result<Value, JsonRpcError> {
    let folders = session.list_folders_hierarchical().await.map_err(|e| {
        // Create error with structured details including operation context
        let mut error = crate::error::ErrorMapper::to_jsonrpc_error(
            &e,
            Some("list_folders_hierarchical".to_string()),
        );
        // Add params to the error data if available
        if let Some(p) = params.as_ref() {
            if let Some(data) = error.data.as_mut() {
                if let Some(obj) = data.as_object_mut() {
                    obj.insert("params".to_string(), p.clone());
                }
            }
        }
        error
    })?;
    serde_json::to_value(folders).map_err(|e| JsonRpcError::internal_error(e.to_string()))
}

/// Tool for structured email search
pub async fn search_emails_tool(
    session: Arc<dyn AsyncImapOps>,
    _state: Arc<TokioMutex<McpPortState>>,
    params: Option<Value>,
) -> Result<Value, JsonRpcError> {
    let search_criteria = if let Some(p) = params {
        // Try to deserialize search criteria from params
        serde_json::from_value::<crate::imap::types::SearchCriteria>(p.clone())
            .map_err(|e| JsonRpcError::invalid_params(format!("Invalid search criteria: {}", e)))?
    } else {
        // Default to All if no criteria provided
        crate::imap::types::SearchCriteria::All
    };

    let message_ids = session
        .search_emails_structured(&search_criteria)
        .await
        .map_err(|e| {
            // Create error with structured details including operation context
            let mut error =
                crate::error::ErrorMapper::to_jsonrpc_error(&e, Some("search_emails".to_string()));
            // Add search criteria to the error data
            if let Some(data) = error.data.as_mut() {
                if let Some(obj) = data.as_object_mut() {
                    obj.insert(
                        "search_criteria".to_string(),
                        serde_json::to_value(&search_criteria).unwrap_or_default(),
                    );
                }
            }
            error
        })?;

    serde_json::to_value(message_ids).map_err(|e| JsonRpcError::internal_error(e.to_string()))
}

/// Tool for fetching emails with MIME part handling
pub async fn fetch_emails_with_mime_tool(
    session: Arc<dyn AsyncImapOps>,
    _state: Arc<TokioMutex<McpPortState>>,
    params: Option<Value>,
) -> Result<Value, JsonRpcError> {
    // Extract UIDs from params
    let uids = if let Some(p) = params {
        if let Some(uids_array) = p.get("uids") {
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
        }
    } else {
        return Err(JsonRpcError::invalid_params(
            "Parameters with uids are required",
        ));
    };

    // Fetch emails with MIME parsing
    let emails = session.fetch_emails(&uids).await.map_err(|e| {
        let mut error =
            crate::error::ErrorMapper::to_jsonrpc_error(&e, Some("fetch_emails".to_string()));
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

    serde_json::to_value(emails).map_err(|e| JsonRpcError::internal_error(e.to_string()))
}

/// Tool for listing all email accounts
/// Note: This tool requires the account service to be available in the MCP state.
/// The account service is typically injected when the MCP handler is initialized
/// with the dashboard state.
pub async fn list_accounts_tool(
    _session: Arc<dyn AsyncImapOps>,
    _state: Arc<TokioMutex<McpPortState>>,
    _params: Option<Value>,
) -> Result<Value, JsonRpcError> {
    // The actual account list will be fetched by the dashboard handler
    // which has access to the DashboardState
    Ok(json!({
        "success": true,
        "message": "Account listing requires dashboard integration",
        "note": "Use the dashboard API endpoint /api/dashboard/accounts for full account list"
    }))
}
