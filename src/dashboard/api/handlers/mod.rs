// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

use crate::dashboard::api::errors::ApiError;
use crate::dashboard::api::models::{ChatbotQuery, ServerConfig};
use crate::dashboard::api::sse::EventType;
use crate::dashboard::services::ai::provider_manager::ProviderConfig;
use crate::dashboard::services::child_reaper::reap_in_background;
use crate::dashboard::services::DashboardState;
use actix_web::web::Data;
use actix_web::{web, HttpResponse, Responder};
use actix_web_lab::sse::{self, Sse};
use log::{debug, error, info, warn};
use serde::{Deserialize, Serialize};
use serde_json;
use std::collections::HashSet;
use std::convert::Infallible;
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use uuid;

mod ai_models;
mod chat_stream;
mod connections;
mod emails;
mod folders;
mod jobs;
mod mail_answer;
mod mail_search;
mod mail_storage;
mod process;
mod sampler;
mod subscriptions;
mod sync;
mod todo_mirror;

pub use ai_models::*;
pub use chat_stream::*;
pub use connections::*;
pub use emails::*;
pub use folders::*;
pub use jobs::*;
pub use mail_answer::*;
pub use mail_search::*;
pub use mail_storage::*;
pub use process::*;
pub use sampler::*;
pub use subscriptions::*;
pub use sync::*;
pub use todo_mirror::*;

mod tool_schemas;
mod tools;
pub use tools::execute_mcp_tool_inner;

// Query parameters for client list endpoint
#[derive(Debug, Deserialize)]
pub struct ClientQueryParams {
    pub page: Option<usize>,
    pub limit: Option<usize>,
    pub filter: Option<String>,
}
// Shared by the folder, email and sync handlers (its fields are private to this module).
/// Get cached emails from the database
#[derive(serde::Deserialize)]
pub struct EmailQueryParams {
    folder: Option<String>,
    limit: Option<usize>,
    offset: Option<usize>,
    account_id: Option<String>,
}

// Handler for getting dashboard statistics
pub async fn get_dashboard_stats(
    state: web::Data<DashboardState>,
) -> Result<impl Responder, ApiError> {
    debug!("Handling GET /api/dashboard/stats");

    let stats = state.metrics_service.get_current_stats().await;

    Ok(HttpResponse::Ok().json(stats))
}

// Handler for getting client list
pub async fn get_connected_clients(
    query: web::Query<ClientQueryParams>,
    state: web::Data<DashboardState>,
) -> Result<impl Responder, ApiError> {
    debug!(
        "Handling GET /api/dashboard/clients with query: {:?}",
        query
    );

    let page = query.page.unwrap_or(1);
    let limit = query.limit.unwrap_or(10);
    let filter = query.filter.as_deref();

    if page == 0 {
        return Err(ApiError::BadRequest("Page must be at least 1".to_string()));
    }

    if limit == 0 {
        return Err(ApiError::BadRequest("Limit must be at least 1".to_string()));
    }

    let clients = state.client_manager.get_clients(page, limit, filter).await;

    Ok(HttpResponse::Ok().json(clients))
}

// Handler for getting server configuration
pub async fn get_configuration(
    state: web::Data<DashboardState>,
) -> Result<impl Responder, ApiError> {
    debug!("Handling GET /api/dashboard/config");

    let config: ServerConfig = state.config_service.get_configuration().await;

    Ok(HttpResponse::Ok().json(config))
}

// Handler for chatbot queries
pub async fn query_chatbot(
    state: web::Data<DashboardState>,
    req: web::Json<ChatbotQuery>,
) -> Result<impl Responder, ApiError> {
    // The query text can quote email, so only its length is logged.
    info!(
        "Handling POST /api/dashboard/chatbot/query ({} chars)",
        req.query.len()
    );
    info!("  - conversation_id: {:?}", req.conversation_id);
    info!("  - provider_override: {:?}", req.provider_override);
    info!("  - model_override: {:?}", req.model_override);
    info!("  - current_folder: {:?}", req.current_folder);
    info!("  - account_id: {:?}", req.account_id);

    let response = state
        .ai_service
        .process_query(req.0)
        .await
        .map_err(|e| ApiError::InternalError(format!("AI service error: {}", e)))?;

    Ok(HttpResponse::Ok().json(response))
}

// Handler for listing available MCP tools
/// Get MCP tools in JSON-RPC format for MCP protocol
/// Returns tools with inputSchema following JSON Schema spec
pub fn get_mcp_tools_jsonrpc_format() -> Vec<serde_json::Value> {
    tool_schemas::jsonrpc_tools()
}

// Query parameters for MCP tools endpoint
#[derive(Debug, Deserialize)]
pub struct McpToolsQuery {
    #[serde(default = "default_variant")]
    pub variant: String,
}

fn default_variant() -> String {
    "low-level".to_string()
}

pub async fn list_mcp_tools(
    _state: web::Data<DashboardState>,
    query: web::Query<McpToolsQuery>,
) -> Result<impl Responder, ApiError> {
    debug!("Listing MCP tools with variant: {}", query.variant);

    // Check which variant to return
    let tools = if query.variant == "high-level" {
        // Return high-level tools
        use crate::dashboard::api::high_level_tools;
        let high_level_tools = high_level_tools::get_mcp_high_level_tools_jsonrpc_format();

        // Convert from JSON-RPC format to dashboard format
        high_level_tools
            .iter()
            .map(|tool| {
                let name = tool["name"].as_str().unwrap_or("unknown");
                let description = tool["description"].as_str().unwrap_or("");
                let input_schema = &tool["inputSchema"];

                // Extract parameters from inputSchema
                let mut parameters = serde_json::json!({});
                if let Some(props) = input_schema.get("properties") {
                    if let Some(props_obj) = props.as_object() {
                        for (key, value) in props_obj {
                            let desc = value
                                .get("description")
                                .and_then(|d| d.as_str())
                                .unwrap_or("");
                            parameters[key] = serde_json::Value::String(desc.to_string());
                        }
                    }
                }

                serde_json::json!({
                    "name": name,
                    "description": description,
                    "parameters": parameters
                })
            })
            .collect()
    } else {
        // Return low-level tools (existing implementation)
        tool_schemas::dashboard_tools()
    }; // End of if-else for variant

    Ok(HttpResponse::Ok().json(serde_json::json!({
        "tools": tools
    })))
}

/// Helper function to get account_id from request parameters
/// REQUIRES account_id to be provided as an email address
/// Returns the email address directly (no UUID lookup)
async fn get_account_id_to_use(
    params: &serde_json::Value,
    _state: &web::Data<DashboardState>,
) -> Result<String, ApiError> {
    // account_id is REQUIRED and must be an email address
    if let Some(account_id) = params.get("account_id").and_then(|v| v.as_str()) {
        return Ok(account_id.to_string());
    }

    // If account_id not provided, return error
    Err(ApiError::BadRequest(
        "account_id parameter is required and must be an email address (e.g., user@example.com)"
            .to_string(),
    ))
}

/// Validate that an account exists by checking if it can be retrieved
/// Returns the account_id (email address) if the account is found
async fn validate_account_exists(
    account_id: &str,
    state: &DashboardState,
) -> Result<String, ApiError> {
    // Verify the account exists by looking it up
    let account_service = state.account_service.lock().await;
    let _account = account_service
        .get_account(account_id)
        .await
        .map_err(|e| ApiError::NotFound(format!("Account not found: {}", e)))?;
    drop(account_service); // Release lock

    // Return the account_id
    Ok(account_id.to_string())
}

// Query parameter for MCP tool variant
#[derive(Debug, Deserialize)]
pub struct McpExecuteQuery {
    #[serde(default)]
    pub variant: String,
}

// HTTP Handler for executing MCP tools - wraps execute_mcp_tool_inner
pub async fn execute_mcp_tool(
    state: web::Data<DashboardState>,
    query: web::Query<McpExecuteQuery>,
    req: web::Json<serde_json::Value>,
) -> Result<impl Responder, ApiError> {
    let tool_name = req
        .get("tool")
        .and_then(|v| v.as_str())
        .ok_or_else(|| ApiError::BadRequest("Missing tool name".to_string()))?;

    let params = req
        .get("parameters")
        .cloned()
        .unwrap_or(serde_json::Value::Object(serde_json::Map::new()));

    // Check if this is a high-level tool request
    let result = if query.variant == "high-level" {
        // Route to high-level tools handler
        use crate::dashboard::api::high_level_tools;
        high_level_tools::execute_high_level_tool(state.get_ref(), tool_name, params).await
    } else {
        // Call the standard MCP tool handler
        execute_mcp_tool_inner(state.get_ref(), tool_name, params).await
    };

    Ok(HttpResponse::Ok().json(result))
}
