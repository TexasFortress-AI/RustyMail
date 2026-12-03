// src/dashboard/api/high_level_tools/mod.rs
// High-level MCP tools for AI-first email management
// Exposes only 10-12 tools to reduce context pollution

use crate::dashboard::services::jobs::{JobRecord, JobStatus};
use crate::dashboard::DashboardState;
use log::{debug, error, warn};
use serde_json::{json, Value};
use uuid::Uuid;

mod agent;
mod descriptions_actions;
mod descriptions_discovery;
mod drafting;
mod jobs;
mod model_config;

pub use agent::*;
// The dispatcher below calls these handlers by name.
use drafting::*;
use jobs::*;
use model_config::*;

/// Get high-level MCP tools in JSON-RPC format
/// Returns only the essential tools for AI agents (browsing, drafting, configuration)
pub fn get_mcp_high_level_tools_jsonrpc_format() -> Vec<Value> {
    [
        descriptions_actions::action_tools(),
        descriptions_discovery::discovery_tools(),
        descriptions_discovery::enhanced_discovery_tools(),
        descriptions_actions::configuration_tools(),
        descriptions_actions::job_tools(),
    ]
    .concat()
}

pub async fn execute_high_level_tool(
    state: &DashboardState,
    tool_name: &str,
    arguments: Value,
) -> Value {
    if tool_name == "process_email_instructions" {
        debug!(
            "Executing high-level tool: {} with args: {:?}",
            tool_name, arguments
        );
        return handle_process_email_instructions(state, arguments).await;
    }
    execute_high_level_tool_without_agent(state, tool_name, arguments).await
}

/// Every high-level tool except the agent itself. The agent runs its tools
/// through this (via `tool_dispatch`), so it can never start another agent,
/// and its future does not contain itself.
pub async fn execute_high_level_tool_without_agent(
    state: &DashboardState,
    tool_name: &str,
    arguments: Value,
) -> Value {
    debug!(
        "Executing high-level tool: {} with args: {:?}",
        tool_name, arguments
    );

    match tool_name {
        // Configuration tools (implemented)
        "get_model_configurations" => handle_get_model_configurations(state).await,
        "set_tool_calling_model" => handle_set_tool_calling_model(state, arguments).await,
        "set_drafting_model" => handle_set_drafting_model(state, arguments).await,
        // Job management tools
        "list_jobs" => handle_list_jobs(state, arguments).await,
        "get_job_status" => handle_get_job_status(state, arguments).await,
        "cancel_job" => handle_cancel_job(state, arguments).await,
        // Browsing tools (delegate to existing low-level handlers)
        "list_accounts"
        | "list_folders_hierarchical"
        | "list_cached_emails"
        | "get_email_by_uid"
        | "search_cached_emails"
        | "get_folder_stats"
        | "get_email_synopsis"
        | "get_email_thread"
        | "search_by_domain"
        | "list_emails_by_flag"
        | "get_address_report"
        | "sync_emails" => {
            crate::dashboard::api::handlers::execute_mcp_tool_inner(state, tool_name, arguments)
                .await
        }

        // Drafting tools (the agent itself is in execute_high_level_tool)
        "draft_reply" => handle_draft_reply(state, arguments).await,
        "draft_email" => handle_draft_email(state, arguments).await,

        _ => {
            error!("Unknown high-level tool: {}", tool_name);
            json!({
                "success": false,
                "error": format!("Unknown tool: {}", tool_name)
            })
        }
    }
}

// === Configuration Tool Handlers ===

// === Job Management Tool Handlers ===

// === Agentic Tool Handlers ===
