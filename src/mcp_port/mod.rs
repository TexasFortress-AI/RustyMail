// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

use crate::imap::types::FlagOperation;
use crate::mcp::types::{JsonRpcError, McpPortState};
use crate::mcp_attachment_tools::{
    cleanup_attachments_tool, download_email_attachments_tool, list_email_attachments_tool,
};
use crate::mcp_cache_tools::{
    count_emails_in_folder_tool, get_email_by_index_tool, get_email_by_uid_tool,
    get_folder_stats_tool, list_cached_emails_tool, search_cached_emails_tool,
};
use crate::prelude::AsyncImapOps;
use async_trait::async_trait;
use futures_util::future::BoxFuture;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::future::Future;
use std::sync::Arc;
use tokio::sync::Mutex as TokioMutex;

mod flag_tools;
mod move_tools;
mod read_tools;
mod send_tools;

pub use flag_tools::*;
pub use move_tools::*;
pub use read_tools::*;
pub use send_tools::*;

// Define the signature for an MCP tool function
// The function receives the IMAP session, MCP state, and optional parameters.
// It returns a BoxFuture which resolves to a Result<McpResult, McpError>.
// Commenting out McpResult, McpError as they are unresolved
type McpToolFn = Box<
    dyn Fn(
            Arc<dyn AsyncImapOps>,
            Arc<TokioMutex<McpPortState>>,
            Option<Value>,
        ) -> BoxFuture<'static, Result<Value, JsonRpcError>>
        // Use Value/JsonRpcError for now
        + Send
        + Sync,
>;

/// Trait that defines the interface for a tool that can be executed via MCP.
#[async_trait]
pub trait McpTool: Send + Sync {
    /// Executes the tool with the given session, state, and parameters.
    async fn execute(
        &self,
        session: Arc<dyn AsyncImapOps>,
        state: &mut McpPortState,
        params: Value,
    ) -> Result<Value, JsonRpcError>;

    /// Returns the name of the tool.
    fn name(&self) -> &str;
}

/// Default implementation of McpTool
pub struct DefaultMcpTool {
    name: String,
    func: McpToolFn,
}

// Commenting out McpResult, McpError as they are unresolved
impl DefaultMcpTool {
    /// Creates a new DefaultMcpTool.
    pub fn new<
        F: Fn(Arc<dyn AsyncImapOps>, Arc<TokioMutex<McpPortState>>, Option<Value>) -> Fut
            + Send
            + Sync
            + 'static,
        Fut: Future<Output = Result<Value, JsonRpcError>> + Send + 'static, // Use Value/JsonRpcError
    >(
        name: &str,
        f: F,
    ) -> Self {
        DefaultMcpTool {
            name: name.to_string(),
            func: Box::new(move |session, state, params| Box::pin(f(session, state, params))),
        }
    }

    /// Executes the tool.
    pub async fn execute_internal(
        &self,
        session: Arc<dyn AsyncImapOps>,
        state: Arc<TokioMutex<McpPortState>>,
        params: Option<Value>,
    ) -> Result<Value, JsonRpcError> {
        // Use Value/JsonRpcError
        (self.func)(session, state, params).await
    }
}

#[async_trait]
impl McpTool for DefaultMcpTool {
    async fn execute(
        &self,
        session: Arc<dyn AsyncImapOps>,
        state: &mut McpPortState,
        params: Value,
    ) -> Result<Value, JsonRpcError> {
        // Wrap the state in an Arc<TokioMutex<>> for the internal implementation
        let state_arc = Arc::new(TokioMutex::new(state.clone()));
        let result = self
            .execute_internal(session, state_arc.clone(), Some(params))
            .await;

        // Update the original state with any changes from the mutex
        if let Ok(mutex_state) = state_arc.try_lock() {
            *state = mutex_state.clone();
        }

        result
    }

    fn name(&self) -> &str {
        &self.name
    }
}

/// Registry for MCP tools.
#[derive(Default, Clone)]
pub struct McpToolRegistry {
    tools: Arc<HashMap<String, Arc<dyn McpTool>>>,
}

impl McpToolRegistry {
    pub fn new() -> Self {
        Self {
            tools: Arc::new(HashMap::new()),
        }
    }

    pub fn register<T: McpTool + 'static>(&mut self, name: &str, tool: T) {
        Arc::get_mut(&mut self.tools)
            .expect("Cannot modify shared registry")
            .insert(name.to_string(), Arc::new(tool));
    }

    pub fn get(&self, name: &str) -> Option<Arc<dyn McpTool>> {
        self.tools.get(name).cloned()
    }

    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.tools.keys()
    }

    pub fn into_arc(self) -> Arc<HashMap<String, Arc<dyn McpTool>>> {
        self.tools
    }
}

// --- Tool Implementations ---

// Function to create and populate the registry
pub fn create_mcp_tool_registry() -> McpToolRegistry {
    let mut registry = McpToolRegistry::new();

    // Register tools using the DefaultMcpTool::new constructor
    registry.register(
        "list_folders",
        DefaultMcpTool::new("list_folders", list_folders_tool),
    );
    registry.register(
        "list_folders_hierarchical",
        DefaultMcpTool::new("list_folders_hierarchical", list_folders_hierarchical_tool),
    );
    registry.register(
        "search_emails",
        DefaultMcpTool::new("search_emails", search_emails_tool),
    );
    registry.register(
        "fetch_emails_with_mime",
        DefaultMcpTool::new("fetch_emails_with_mime", fetch_emails_with_mime_tool),
    );
    registry.register(
        "atomic_move_message",
        DefaultMcpTool::new("atomic_move_message", atomic_move_message_tool),
    );
    registry.register(
        "atomic_batch_move",
        DefaultMcpTool::new("atomic_batch_move", atomic_batch_move_tool),
    );
    registry.register(
        "mark_as_deleted",
        DefaultMcpTool::new("mark_as_deleted", mark_as_deleted_tool),
    );
    registry.register(
        "delete_messages",
        DefaultMcpTool::new("delete_messages", delete_messages_tool),
    );
    registry.register(
        "undelete_messages",
        DefaultMcpTool::new("undelete_messages", undelete_messages_tool),
    );
    registry.register("expunge", DefaultMcpTool::new("expunge", expunge_tool));
    registry.register(
        "mark_as_read",
        DefaultMcpTool::new("mark_as_read", mark_as_read_tool),
    );
    registry.register(
        "mark_as_unread",
        DefaultMcpTool::new("mark_as_unread", mark_as_unread_tool),
    );

    // Cache tools - these work with the email_cache.db database
    registry.register(
        "list_cached_emails",
        DefaultMcpTool::new("list_cached_emails", list_cached_emails_tool),
    );
    registry.register(
        "get_email_by_uid",
        DefaultMcpTool::new("get_email_by_uid", get_email_by_uid_tool),
    );
    registry.register(
        "get_email_by_index",
        DefaultMcpTool::new("get_email_by_index", get_email_by_index_tool),
    );
    registry.register(
        "count_emails_in_folder",
        DefaultMcpTool::new("count_emails_in_folder", count_emails_in_folder_tool),
    );
    registry.register(
        "get_folder_stats",
        DefaultMcpTool::new("get_folder_stats", get_folder_stats_tool),
    );
    registry.register(
        "search_cached_emails",
        DefaultMcpTool::new("search_cached_emails", search_cached_emails_tool),
    );

    // Account management tools
    registry.register(
        "list_accounts",
        DefaultMcpTool::new("list_accounts", list_accounts_tool),
    );

    // SMTP email sending
    registry.register(
        "send_email",
        DefaultMcpTool::new("send_email", send_email_tool),
    );

    // Attachment tools
    registry.register(
        "list_email_attachments",
        DefaultMcpTool::new("list_email_attachments", list_email_attachments_tool),
    );
    registry.register(
        "download_email_attachments",
        DefaultMcpTool::new(
            "download_email_attachments",
            download_email_attachments_tool,
        ),
    );
    registry.register(
        "cleanup_attachments",
        DefaultMcpTool::new("cleanup_attachments", cleanup_attachments_tool),
    );

    registry
}

/// Defines a resource whose state can be read via MCP.
#[async_trait]
pub trait McpResource: Send + Sync {
    /// The unique name identifying this resource.
    fn name(&self) -> &str;

    /// A brief description of the resource.
    fn description(&self) -> &str;

    /// Reads the current state of the resource.
    async fn read(&self) -> Result<Value, JsonRpcError>;

    // Add more resource methods as needed
}
