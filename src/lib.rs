#![recursion_limit = "256"]
// clippy 1.99 (`double_must_use`) flags the `#[must_use]` that `#[async_trait]`
// emits on every async trait method returning a boxed future. That code is
// macro-generated, not ours, so allow it crate-wide to keep `-D warnings` green.
#![allow(clippy::double_must_use)]
// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Library core for RustyMail.

// --- Modules ---
pub mod api;
pub mod backoff;
pub mod batch_synopsis;
pub mod cache_flags;
pub mod config;
pub mod connection_pool;
pub mod dashboard;
pub mod error;
pub mod evidence_export;
pub mod filter_emails;
pub mod forensic;
pub mod imap;
pub mod mcp;
pub mod mcp_attachment_tools;
pub mod mcp_cache_tools;
pub mod mcp_port;
pub mod metadata_export;
pub mod session_manager;
pub mod sqlite_pool;
pub mod transport;
pub mod triage;
pub mod utils;

// Test modules
#[cfg(test)]
mod test_mail_parser_leak;

// Re-export key types for convenience
pub mod prelude {
    // Config
    pub use crate::config::Settings;

    // IMAP
    pub use crate::imap::{
        client::ImapClient,
        error::ImapError,
        session::{AsyncImapOps, AsyncImapSessionWrapper, ImapClientFactory, TlsImapSession},
        types::{
            Address, AppendEmailPayload, ContentDisposition, ContentType, Email, Envelope,
            FlagOperation, Flags, Folder, MailboxInfo, MimePart, ModifyFlagsPayload,
            SearchCriteria,
        },
        CloneableImapSessionFactory, ImapSessionFactory,
    };

    // MCP / JSON-RPC
    pub use crate::mcp::{
        error_codes::ErrorCode,
        handler::McpHandler,
        types::{JsonRpcError, JsonRpcRequest, JsonRpcResponse, McpPortState},
    };

    // MCP Tools
    pub use crate::mcp_port::{DefaultMcpTool, McpTool};

    // Common Libs
    pub use log::{debug, error, info, trace, warn};
    pub use std::sync::Arc;
    pub use thiserror::Error;
    pub use tokio::sync::Mutex as TokioMutex;
    pub use uuid::Uuid;

    // Session management
    pub use crate::session_manager::{
        SessionError, SessionManager, SessionManagerTrait, SessionResult,
    };

    #[cfg(test)]
    pub use crate::session_manager::mock::MockSessionManager;
    #[cfg(test)]
    pub use crate::session_manager::mock::MockSessionManagerTrait;
}

// Test modules and helpers
#[cfg(test)]
pub mod client_test;
#[cfg(test)]
pub mod test_helpers;
#[cfg(test)]
mod transport_test;

// Main binary entry point
pub mod cli;

// Type alias for session factory - COMMENTED OUT
// pub use crate::imap::ImapSessionFactory;
pub use crate::mcp_port::McpToolRegistry;

// REMOVE FROM HERE DOWN
// pub mod api;
// pub mod config;
// pub mod imap;
// pub mod mcp;
// pub mod mcp_port;
//
// // Re-exports for easier access
// // pub use config::Settings; // Duplicate removed
// // pub use imap::client::ImapClient; // Duplicate removed
// // pub use imap::error::ImapError; // Duplicate removed
// // pub use imap::session::AsyncImapOps; // Duplicate removed
// // pub use imap::session::ImapClientFactory; // Duplicate removed
// // pub use imap::session::{TlsImapSession, AsyncImapSessionWrapper}; // Duplicate removed
// // pub use mcp::handler::{McpHandler, JsonRpcHandler, MockMcpHandler}; // Duplicate removed
// // pub use mcp::types::{McpCommand, McpEvent, McpMessage, McpResult}; // Duplicate removed
// // use crate::imap::session::DEFAULT_MAILBOX_DELIMITER; // Duplicate removed
//
// // Potential entry points or utilities can be defined here
// // For example, a function to initialize the whole system
// // pub async fn initialize_system(settings: Settings) -> Result<(), Box<dyn std::error::Error>> {
// //     // ... initialization logic ...
// //     Ok(())
// // }
