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
mod emails;
mod folders;
mod jobs;
mod sampler;
mod subscriptions;
mod sync;

pub use ai_models::*;
pub use chat_stream::*;
pub use emails::*;
pub use folders::*;
pub use jobs::*;
pub use sampler::*;
pub use subscriptions::*;
pub use sync::*;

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
    vec![
        serde_json::json!({
            "name": "list_folders",
            "description": "List all email folders in the account",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["account_id"]
            }
        }),
        serde_json::json!({
            "name": "list_folders_hierarchical",
            "description": "List folders with hierarchical structure",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["account_id"]
            }
        }),
        serde_json::json!({
            "name": "create_folder",
            "description": "Create a new email folder in the account",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "folder_name": {
                        "type": "string",
                        "description": "Name of the folder to create (e.g., INBOX.Archive)"
                    },
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["folder_name", "account_id"]
            }
        }),
        serde_json::json!({
            "name": "delete_folder",
            "description": "Delete an email folder from the account",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "folder_name": {
                        "type": "string",
                        "description": "Name of the folder to delete (e.g., INBOX.OldEmails)"
                    },
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["folder_name", "account_id"]
            }
        }),
        serde_json::json!({
            "name": "rename_folder",
            "description": "Rename an email folder in the account",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "old_name": {
                        "type": "string",
                        "description": "Current name of the folder (e.g., INBOX.Temp)"
                    },
                    "new_name": {
                        "type": "string",
                        "description": "New name for the folder (e.g., INBOX.Projects)"
                    },
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["old_name", "new_name", "account_id"]
            }
        }),
        serde_json::json!({
            "name": "fetch_emails_with_mime",
            "description": "Fetch email content with MIME data",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "folder": {
                        "type": "string",
                        "description": "Folder containing the email"
                    },
                    "uid": {
                        "type": "integer",
                        "description": "Email UID"
                    },
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["account_id"]
            }
        }),
        serde_json::json!({
            "name": "atomic_move_message",
            "description": "Move a single message to another folder",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "source_folder": {
                        "type": "string",
                        "description": "Source folder"
                    },
                    "target_folder": {
                        "type": "string",
                        "description": "Target folder"
                    },
                    "uid": {
                        "type": "integer",
                        "description": "Message UID to move"
                    },
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["source_folder", "target_folder", "uid", "account_id"]
            }
        }),
        serde_json::json!({
            "name": "atomic_batch_move",
            "description": "Move multiple messages to another folder",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "source_folder": {
                        "type": "string",
                        "description": "Source folder"
                    },
                    "target_folder": {
                        "type": "string",
                        "description": "Target folder"
                    },
                    "uids": {
                        "type": "array",
                        "items": { "type": "integer" },
                        "description": "Array of message UIDs, e.g. [101, 102]"
                    },
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["source_folder", "target_folder", "uids", "account_id"]
            }
        }),
        serde_json::json!({
            "name": "mark_as_deleted",
            "description": "Mark messages as deleted",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "folder": {
                        "type": "string",
                        "description": "Folder containing messages"
                    },
                    "uids": {
                        "type": "array",
                        "items": { "type": "integer" },
                        "description": "Array of message UIDs, e.g. [101, 102]"
                    },
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["folder", "uids", "account_id"]
            }
        }),
        serde_json::json!({
            "name": "delete_messages",
            "description": "Permanently delete messages",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "folder": {
                        "type": "string",
                        "description": "Folder containing messages"
                    },
                    "uids": {
                        "type": "array",
                        "items": { "type": "integer" },
                        "description": "Array of message UIDs, e.g. [101, 102]"
                    },
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["folder", "uids", "account_id"]
            }
        }),
        serde_json::json!({
            "name": "undelete_messages",
            "description": "Unmark messages as deleted",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "folder": {
                        "type": "string",
                        "description": "Folder containing messages"
                    },
                    "uids": {
                        "type": "array",
                        "items": { "type": "integer" },
                        "description": "Array of message UIDs, e.g. [101, 102]"
                    },
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["folder", "uids", "account_id"]
            }
        }),
        serde_json::json!({
            "name": "expunge",
            "description": "Expunge deleted messages from folder",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "folder": {
                        "type": "string",
                        "description": "Folder to expunge"
                    },
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["folder", "account_id"]
            }
        }),
        serde_json::json!({
            "name": "mark_as_read",
            "description": "Mark messages as read",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "folder": {
                        "type": "string",
                        "description": "Folder containing messages"
                    },
                    "uids": {
                        "type": "array",
                        "items": { "type": "integer" },
                        "description": "Array of message UIDs, e.g. [101, 102]"
                    },
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["folder", "uids", "account_id"]
            }
        }),
        serde_json::json!({
            "name": "mark_as_unread",
            "description": "Mark messages as unread",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "folder": {
                        "type": "string",
                        "description": "Folder containing messages"
                    },
                    "uids": {
                        "type": "array",
                        "items": { "type": "integer" },
                        "description": "Array of message UIDs, e.g. [101, 102]"
                    },
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["folder", "uids", "account_id"]
            }
        }),
        serde_json::json!({
            "name": "list_cached_emails",
            "description": "List cached emails from database",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "folder": {
                        "type": "string",
                        "description": "Folder name (default: INBOX)"
                    },
                    "limit": {
                        "type": "integer",
                        "description": "Maximum number of emails (default: 20)"
                    },
                    "offset": {
                        "type": "integer",
                        "description": "Pagination offset (default: 0)"
                    },
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["account_id"]
            }
        }),
        serde_json::json!({
            "name": "get_email_by_uid",
            "description": "Get full cached email by UID",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "folder": {
                        "type": "string",
                        "description": "Folder name (default: INBOX)"
                    },
                    "uid": {
                        "type": "integer",
                        "description": "Email UID"
                    },
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["uid", "account_id"]
            }
        }),
        serde_json::json!({
            "name": "get_email_by_index",
            "description": "Get cached email by position index",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "folder": {
                        "type": "string",
                        "description": "Folder name (default: INBOX)"
                    },
                    "index": {
                        "type": "integer",
                        "description": "Zero-based position index"
                    },
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["index", "account_id"]
            }
        }),
        serde_json::json!({
            "name": "count_emails_in_folder",
            "description": "Count total emails in cached folder",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "folder": {
                        "type": "string",
                        "description": "Folder name (default: INBOX)"
                    },
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["account_id"]
            }
        }),
        serde_json::json!({
            "name": "get_folder_stats",
            "description": "Get statistics about cached folder",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "folder": {
                        "type": "string",
                        "description": "Folder name (default: INBOX)"
                    },
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["account_id"]
            }
        }),
        serde_json::json!({
            "name": "search_cached_emails",
            "description": "Search within cached emails",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "folder": {
                        "type": "string",
                        "description": "Folder name (default: INBOX)"
                    },
                    "query": {
                        "type": "string",
                        "description": "Search query text"
                    },
                    "limit": {
                        "type": "integer",
                        "description": "Maximum number of results (default: 20)"
                    },
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["query", "account_id"]
            }
        }),
        serde_json::json!({
            "name": "list_accounts",
            "description": "List all configured email accounts",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "required": []
            }
        }),
        serde_json::json!({
            "name": "send_email",
            "description": "Send an email via SMTP",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "to": {
                        "type": "array",
                        "description": "REQUIRED. Array of recipient email addresses",
                        "items": {
                            "type": "string"
                        }
                    },
                    "subject": {
                        "type": "string",
                        "description": "REQUIRED. Email subject line"
                    },
                    "body": {
                        "type": "string",
                        "description": "REQUIRED. Plain text email body"
                    },
                    "cc": {
                        "type": "array",
                        "description": "Optional. Array of CC recipient email addresses",
                        "items": {
                            "type": "string"
                        }
                    },
                    "bcc": {
                        "type": "array",
                        "description": "Optional. Array of BCC recipient email addresses",
                        "items": {
                            "type": "string"
                        }
                    },
                    "body_html": {
                        "type": "string",
                        "description": "Optional. HTML email body (multipart with plain text fallback)"
                    },
                    "account_id": {
                        "type": "string",
                        "description": "Optional. Email address of the sending account (uses default if not specified)"
                    }
                },
                "required": ["to", "subject", "body"]
            }
        }),
        serde_json::json!({
            "name": "list_email_attachments",
            "description": "List all attachments for a specific email",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    },
                    "folder": {
                        "type": "string",
                        "description": "Folder containing the email (when using uid)"
                    },
                    "uid": {
                        "type": "integer",
                        "description": "Email UID (alternative to message_id)"
                    },
                    "message_id": {
                        "type": "string",
                        "description": "Message ID (alternative to folder+uid)"
                    }
                },
                "required": ["account_id"]
            }
        }),
        serde_json::json!({
            "name": "download_email_attachments",
            "description": "Download attachments from an email to local directory",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    },
                    "folder": {
                        "type": "string",
                        "description": "Folder containing the email (when using uid)"
                    },
                    "uid": {
                        "type": "integer",
                        "description": "Email UID (alternative to message_id)"
                    },
                    "message_id": {
                        "type": "string",
                        "description": "Message ID (alternative to folder+uid)"
                    },
                    "destination": {
                        "type": "string",
                        "description": "Destination directory path (optional)"
                    },
                    "create_zip": {
                        "type": "boolean",
                        "description": "Create ZIP archive instead of individual files (optional, boolean)"
                    }
                },
                "required": ["account_id"]
            }
        }),
        serde_json::json!({
            "name": "cleanup_attachments",
            "description": "Delete downloaded attachments for a specific email",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "message_id": {
                        "type": "string",
                        "description": "REQUIRED. The message ID of the email"
                    },
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["message_id", "account_id"]
            }
        }),
        serde_json::json!({
            "name": "get_attachment_content",
            "description": "Get a single attachment's content as base64 (downloads from IMAP if needed)",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account"
                    },
                    "message_id": {
                        "type": "string",
                        "description": "Message-ID of the email (provide this OR folder+uid)"
                    },
                    "folder": {
                        "type": "string",
                        "description": "Folder name (required if message_id not provided)"
                    },
                    "uid": {
                        "type": "integer",
                        "description": "Email UID (required if message_id not provided)"
                    },
                    "filename": {
                        "type": "string",
                        "description": "REQUIRED. Filename of the attachment to retrieve"
                    }
                },
                "required": ["account_id", "filename"]
            }
        }),
        serde_json::json!({
            "name": "sync_emails",
            "description": "Trigger email sync for a specific folder or all folders. Syncs emails from IMAP server into the local cache.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    },
                    "folder": {
                        "type": "string",
                        "description": "Optional. Specific folder to sync (e.g., 'INBOX', 'INBOX/resumes', 'Sent Items'). If omitted, syncs all folders."
                    }
                },
                "required": ["account_id"]
            }
        }),
        serde_json::json!({
            "name": "get_email_synopsis",
            "description": "Get a concise synopsis of an email (subject + first sentences)",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account"
                    },
                    "folder": {
                        "type": "string",
                        "description": "Optional. Folder name (default: INBOX)"
                    },
                    "uid": {
                        "type": "integer",
                        "description": "REQUIRED. Email UID"
                    },
                    "max_lines": {
                        "type": "integer",
                        "description": "Optional. Max sentences to extract (default: 3)"
                    }
                },
                "required": ["account_id", "uid"]
            }
        }),
        serde_json::json!({
            "name": "get_email_thread",
            "description": "Get all emails in a conversation thread by message_id (uses In-Reply-To and References headers)",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account"
                    },
                    "message_id": {
                        "type": "string",
                        "description": "REQUIRED. Message-ID of any email in the thread"
                    }
                },
                "required": ["account_id", "message_id"]
            }
        }),
        serde_json::json!({
            "name": "search_by_domain",
            "description": "Search cached emails by sender/recipient domain (e.g., 'gmail.com', 'company.org')",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account"
                    },
                    "domain": {
                        "type": "string",
                        "description": "REQUIRED. Domain to search for (e.g., 'gmail.com')"
                    },
                    "search_in": {
                        "type": "array",
                        "description": "Optional. Fields to search: 'from', 'to', 'cc' (default: ['from'])",
                        "items": { "type": "string" }
                    },
                    "limit": {
                        "type": "integer",
                        "description": "Optional. Max results (default: 50)"
                    }
                },
                "required": ["account_id", "domain"]
            }
        }),
        serde_json::json!({
            "name": "get_address_report",
            "description": "Get aggregated report of unique email addresses and domains for an account",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account"
                    }
                },
                "required": ["account_id"]
            }
        }),
        serde_json::json!({
            "name": "list_emails_by_flag",
            "description": "Filter cached emails by IMAP flags (Seen, Flagged, Answered, etc.)",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account"
                    },
                    "folder": {
                        "type": "string",
                        "description": "Optional. Folder name (default: INBOX)"
                    },
                    "flags_include": {
                        "type": "array",
                        "description": "Optional. Emails must have ALL these flags (e.g., ['Flagged'])",
                        "items": { "type": "string" }
                    },
                    "flags_exclude": {
                        "type": "array",
                        "description": "Optional. Emails must NOT have ANY of these flags (e.g., ['Seen'] for unread)",
                        "items": { "type": "string" }
                    },
                    "unread_only": {
                        "type": "boolean",
                        "description": "Optional. Shorthand for flags_exclude=['Seen']"
                    },
                    "limit": {
                        "type": "integer",
                        "description": "Optional. Max results (default: 50)"
                    },
                    "offset": {
                        "type": "integer",
                        "description": "Optional. Pagination offset (default: 0)"
                    }
                },
                "required": ["account_id"]
            }
        }),
        serde_json::json!({
            "name": "search_by_attachment_type",
            "description": "Search for attachments matching MIME type patterns (e.g., 'image/*', 'application/pdf')",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    },
                    "mime_types": {
                        "type": "array",
                        "description": "REQUIRED. Array of MIME type patterns (e.g., ['image/*', 'application/pdf'])",
                        "items": { "type": "string" }
                    },
                    "limit": {
                        "type": "integer",
                        "description": "Optional. Maximum results to return (default: 50)"
                    }
                },
                "required": ["account_id", "mime_types"]
            }
        }),
        serde_json::json!({
            "name": "export_evidence",
            "description": "Export emails and attachments into an organized evidence directory for attorney review. Creates JSON email files, copies attachments, generates CSV manifest and markdown summary.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    },
                    "folder": {
                        "type": "string",
                        "description": "Optional. Folder name to limit export (e.g., 'INBOX'). If omitted, exports all folders."
                    },
                    "search_query": {
                        "type": "string",
                        "description": "Optional. Search string to filter emails by subject, sender, body, or attachment name."
                    },
                    "output_path": {
                        "type": "string",
                        "description": "Optional. Override output directory (default: EVIDENCE_EXPORT_DIR env or data/evidence_exports)."
                    }
                },
                "required": ["account_id"]
            }
        }),
        serde_json::json!({
            "name": "export_folder_metadata",
            "description": "Export email metadata (no body content) from a folder to a file on disk. Returns only the file path, keeping the context window clean for large folders (1000+ emails). Exports uid, subject, from, to, cc, date, flags, size, attachments, message_id.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    },
                    "folder": {
                        "type": "string",
                        "description": "REQUIRED. Folder name (e.g., 'INBOX', 'Sent Items')"
                    },
                    "format": {
                        "type": "string",
                        "description": "Optional. Output format: 'json' (default) or 'csv'."
                    },
                    "fields": {
                        "type": "string",
                        "description": "Optional. Comma-separated field names to include (e.g., 'uid,subject,date'). All fields if omitted."
                    },
                    "limit": {
                        "type": "integer",
                        "description": "Optional. Maximum rows to export (default: 10000)."
                    }
                },
                "required": ["account_id", "folder"]
            }
        }),
        serde_json::json!({
            "name": "filter_emails_by_subject",
            "description": "Filter emails by subject line patterns. Returns metadata only (no body content) — ideal for fast triage of large folders. Matches are case-insensitive substrings. Use match_mode 'any' (default) to match emails containing ANY pattern, or 'all' to require ALL patterns.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    },
                    "folder": {
                        "type": "string",
                        "description": "REQUIRED. Folder name (e.g., 'INBOX', 'Sent Items')"
                    },
                    "subject_patterns": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "REQUIRED. Keywords or substrings to match against subject lines. Case-insensitive."
                    },
                    "match_mode": {
                        "type": "string",
                        "enum": ["any", "all"],
                        "description": "Optional. 'any' (default) matches emails with ANY pattern; 'all' requires ALL patterns."
                    },
                    "sender_filter": {
                        "type": "string",
                        "description": "Optional. Restrict results to a specific sender address or domain."
                    },
                    "recipient_filter": {
                        "type": "string",
                        "description": "Optional. Restrict results to emails sent to a specific address or domain."
                    },
                    "date_after": {
                        "type": "string",
                        "description": "Optional. ISO 8601 date. Only return emails on or after this date."
                    },
                    "date_before": {
                        "type": "string",
                        "description": "Optional. ISO 8601 date. Only return emails on or before this date."
                    },
                    "max_results": {
                        "type": "integer",
                        "description": "Optional. Cap on results returned (default: 500)."
                    }
                },
                "required": ["account_id", "folder", "subject_patterns"]
            }
        }),
        serde_json::json!({
            "name": "batch_get_synopsis",
            "description": "Get compact one-paragraph synopses for multiple emails in a single call. Accepts a list of UIDs (max 50) and returns metadata + synopsis for each. Dramatically reduces round-trips compared to calling get_email_synopsis per-UID.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    },
                    "folder": {
                        "type": "string",
                        "description": "REQUIRED. Folder name (e.g., 'INBOX', 'Sent Items')"
                    },
                    "uids": {
                        "type": "array",
                        "items": { "type": "integer" },
                        "description": "REQUIRED. List of email UIDs to retrieve synopses for. Maximum 50 per call."
                    },
                    "max_chars_per_synopsis": {
                        "type": "integer",
                        "description": "Optional. Hard cap on characters per synopsis (default: 300, max: 1500)."
                    }
                },
                "required": ["account_id", "folder", "uids"]
            }
        }),
    ]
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
        vec![
            serde_json::json!({
                "name": "list_folders",
                "description": "List all email folders in the account",
                "parameters": {
                    "account_id": "REQUIRED. Email address of the account (e.g., user@example.com)"
                }
            }),
            serde_json::json!({
                "name": "list_folders_hierarchical",
                "description": "List folders with hierarchical structure",
                "parameters": {
                    "account_id": "REQUIRED. Email address of the account (e.g., user@example.com)"
                }
            }),
            serde_json::json!({
                "name": "create_folder",
                "description": "Create a new email folder in the account",
                "parameters": {
                    "folder_name": "Name of the folder to create (e.g., INBOX.Archive)",
                    "account_id": "REQUIRED. Email address of the account (e.g., user@example.com)"
                }
            }),
            serde_json::json!({
                "name": "delete_folder",
                "description": "Delete an email folder from the account",
                "parameters": {
                    "folder_name": "Name of the folder to delete (e.g., INBOX.OldEmails)",
                    "account_id": "REQUIRED. Email address of the account (e.g., user@example.com)"
                }
            }),
            serde_json::json!({
                "name": "rename_folder",
                "description": "Rename an email folder in the account",
                "parameters": {
                    "old_name": "Current name of the folder (e.g., INBOX.Temp)",
                    "new_name": "New name for the folder (e.g., INBOX.Projects)",
                    "account_id": "REQUIRED. Email address of the account (e.g., user@example.com)"
                }
            }),
            serde_json::json!({
                "name": "fetch_emails_with_mime",
                "description": "Fetch email content with MIME data",
                "parameters": {
                    "folder": "Folder containing the email",
                    "uid": "Email UID",
                    "account_id": "REQUIRED. Email address of the account (e.g., user@example.com)"
                }
            }),
            serde_json::json!({
                "name": "atomic_move_message",
                "description": "Move a single message to another folder",
                "parameters": {
                    "source_folder": "Source folder",
                    "target_folder": "Target folder",
                    "uid": "Message UID to move",
                    "account_id": "REQUIRED. Email address of the account (e.g., user@example.com)"
                }
            }),
            serde_json::json!({
                "name": "atomic_batch_move",
                "description": "Move multiple messages to another folder",
                "parameters": {
                    "source_folder": "Source folder",
                    "target_folder": "Target folder",
                    "uids": "Array of message UIDs, e.g. [101, 102]",
                    "account_id": "REQUIRED. Email address of the account (e.g., user@example.com)"
                }
            }),
            serde_json::json!({
                "name": "mark_as_deleted",
                "description": "Mark messages as deleted",
                "parameters": {
                    "folder": "Folder containing messages",
                    "uids": "Array of message UIDs, e.g. [101, 102]",
                    "account_id": "REQUIRED. Email address of the account (e.g., user@example.com)"
                }
            }),
            serde_json::json!({
                "name": "delete_messages",
                "description": "Permanently delete messages",
                "parameters": {
                    "folder": "Folder containing messages",
                    "uids": "Array of message UIDs, e.g. [101, 102]",
                    "account_id": "REQUIRED. Email address of the account (e.g., user@example.com)"
                }
            }),
            serde_json::json!({
                "name": "undelete_messages",
                "description": "Unmark messages as deleted",
                "parameters": {
                    "folder": "Folder containing messages",
                    "uids": "Array of message UIDs, e.g. [101, 102]",
                    "account_id": "REQUIRED. Email address of the account (e.g., user@example.com)"
                }
            }),
            serde_json::json!({
                "name": "expunge",
                "description": "Expunge deleted messages from folder",
                "parameters": {
                    "folder": "Folder to expunge",
                    "account_id": "REQUIRED. Email address of the account (e.g., user@example.com)"
                }
            }),
            // Cache-based tools
            serde_json::json!({
                "name": "list_cached_emails",
                "description": "List cached emails from database",
                "parameters": {
                    "folder": "Folder name (default: INBOX)",
                    "limit": "Maximum number of emails (default: 20)",
                    "offset": "Pagination offset (default: 0)",
                    "account_id": "REQUIRED. Email address of the account (e.g., user@example.com)"
                }
            }),
            serde_json::json!({
                "name": "get_email_by_uid",
                "description": "Get full cached email by UID",
                "parameters": {
                    "folder": "Folder name (default: INBOX)",
                    "uid": "Email UID",
                    "account_id": "REQUIRED. Email address of the account (e.g., user@example.com)"
                }
            }),
            serde_json::json!({
                "name": "get_email_by_index",
                "description": "Get cached email by position index",
                "parameters": {
                    "folder": "Folder name (default: INBOX)",
                    "index": "Zero-based position index",
                    "account_id": "REQUIRED. Email address of the account (e.g., user@example.com)"
                }
            }),
            serde_json::json!({
                "name": "count_emails_in_folder",
                "description": "Count total emails in cached folder",
                "parameters": {
                    "folder": "Folder name (default: INBOX)",
                    "account_id": "REQUIRED. Email address of the account (e.g., user@example.com)"
                }
            }),
            serde_json::json!({
                "name": "get_folder_stats",
                "description": "Get statistics about cached folder",
                "parameters": {
                    "folder": "Folder name (default: INBOX)",
                    "account_id": "REQUIRED. Email address of the account (e.g., user@example.com)"
                }
            }),
            serde_json::json!({
                "name": "search_cached_emails",
                "description": "Search within cached emails",
                "parameters": {
                    "folder": "Folder name (default: INBOX)",
                    "query": "Search query text",
                    "limit": "Maximum number of results (default: 20)",
                    "account_id": "REQUIRED. Email address of the account (e.g., user@example.com)"
                }
            }),
            // Account management tools
            serde_json::json!({
                "name": "list_accounts",
                "description": "List all configured email accounts",
                "parameters": {}
            }),
            // SMTP email sending
            serde_json::json!({
                "name": "send_email",
                "description": "Send an email via SMTP",
                "parameters": {
                    "to": "REQUIRED. Array of recipient email addresses",
                    "subject": "REQUIRED. Email subject line",
                    "body": "REQUIRED. Plain text email body",
                    "cc": "Optional. Array of CC recipient email addresses",
                    "bcc": "Optional. Array of BCC recipient email addresses",
                    "body_html": "Optional. HTML email body (multipart with plain text fallback)",
                    "account_id": "Optional. Email address of the sending account (uses default if not specified)"
                }
            }),
            // Attachment management tools
            serde_json::json!({
                "name": "list_email_attachments",
                "description": "List all attachments for a specific email",
                "parameters": {
                    "account_id": "REQUIRED. Email address of the account (e.g., user@example.com)",
                    "folder": "Folder containing the email (when using uid)",
                    "uid": "Email UID (alternative to message_id)",
                    "message_id": "Message ID (alternative to folder+uid)"
                }
            }),
            serde_json::json!({
                "name": "download_email_attachments",
                "description": "Download attachments from an email to local directory",
                "parameters": {
                    "account_id": "REQUIRED. Email address of the account (e.g., user@example.com)",
                    "folder": "Folder containing the email (when using uid)",
                    "uid": "Email UID (alternative to message_id)",
                    "message_id": "Message ID (alternative to folder+uid)",
                    "destination": "Destination directory path (optional)",
                    "create_zip": "Create ZIP archive instead of individual files (optional, boolean)"
                }
            }),
            serde_json::json!({
                "name": "cleanup_attachments",
                "description": "Delete downloaded attachments for a specific email",
                "parameters": {
                    "message_id": "REQUIRED. The message ID of the email",
                    "account_id": "REQUIRED. Email address of the account (e.g., user@example.com)"
                }
            }),
            serde_json::json!({
                "name": "get_attachment_content",
                "description": "Get a single attachment's content as base64",
                "parameters": {
                    "account_id": "REQUIRED. Email address of the account",
                    "message_id": "Message-ID (provide this OR folder+uid)",
                    "folder": "Folder name (if message_id not provided)",
                    "uid": "Email UID (if message_id not provided)",
                    "filename": "REQUIRED. Filename of the attachment"
                }
            }),
            serde_json::json!({
                "name": "mark_as_read",
                "description": "Mark messages as read (adds \\Seen flag)",
                "parameters": {
                    "folder": "REQUIRED. Folder containing messages",
                    "uids": "REQUIRED. Array of message UIDs to mark as read",
                    "account_id": "REQUIRED. Email address of the account (e.g., user@example.com)"
                }
            }),
            serde_json::json!({
                "name": "mark_as_unread",
                "description": "Mark messages as unread (removes \\Seen flag)",
                "parameters": {
                    "folder": "REQUIRED. Folder containing messages",
                    "uids": "REQUIRED. Array of message UIDs to mark as unread",
                    "account_id": "REQUIRED. Email address of the account (e.g., user@example.com)"
                }
            }),
            serde_json::json!({
                "name": "sync_emails",
                "description": "Trigger email sync for a specific folder or all folders",
                "parameters": {
                    "account_id": "REQUIRED. Email address of the account (e.g., user@example.com)",
                    "folder": "Optional. Specific folder to sync (e.g., 'INBOX', 'INBOX/resumes'). If omitted, syncs all folders."
                }
            }),
            serde_json::json!({
                "name": "get_email_synopsis",
                "description": "Get a concise synopsis of an email (subject + first sentences)",
                "parameters": {
                    "account_id": "REQUIRED. Email address of the account",
                    "folder": "Optional. Folder name (default: INBOX)",
                    "uid": "REQUIRED. Email UID",
                    "max_lines": "Optional. Max sentences to extract (default: 3)"
                }
            }),
            serde_json::json!({
                "name": "get_email_thread",
                "description": "Get all emails in a conversation thread by message_id",
                "parameters": {
                    "account_id": "REQUIRED. Email address of the account",
                    "message_id": "REQUIRED. Message-ID of any email in the thread"
                }
            }),
            serde_json::json!({
                "name": "search_by_domain",
                "description": "Search cached emails by sender/recipient domain",
                "parameters": {
                    "account_id": "REQUIRED. Email address of the account",
                    "domain": "REQUIRED. Domain to search for (e.g., 'gmail.com')",
                    "search_in": "Optional. Array of fields: 'from', 'to', 'cc' (default: ['from'])",
                    "limit": "Optional. Max results (default: 50)"
                }
            }),
            serde_json::json!({
                "name": "get_address_report",
                "description": "Get aggregated report of unique email addresses and domains",
                "parameters": {
                    "account_id": "REQUIRED. Email address of the account"
                }
            }),
            serde_json::json!({
                "name": "list_emails_by_flag",
                "description": "Filter cached emails by IMAP flags (Seen, Flagged, Answered, etc.)",
                "parameters": {
                    "account_id": "REQUIRED. Email address of the account",
                    "folder": "Optional. Folder name (default: INBOX)",
                    "flags_include": "Optional. Array of flags emails must have (e.g., ['Flagged'])",
                    "flags_exclude": "Optional. Array of flags emails must not have (e.g., ['Seen'] for unread)",
                    "unread_only": "Optional. Boolean shorthand for flags_exclude=['Seen']",
                    "limit": "Optional. Max results (default: 50)",
                    "offset": "Optional. Pagination offset (default: 0)"
                }
            }),
            serde_json::json!({
                "name": "search_by_attachment_type",
                "description": "Search for attachments matching MIME type patterns (e.g., 'image/*', 'application/pdf')",
                "parameters": {
                    "account_id": "REQUIRED. Email address of the account (e.g., user@example.com)",
                    "mime_types": "REQUIRED. Array of MIME type patterns (e.g., ['image/*', 'application/pdf'])",
                    "limit": "Optional. Maximum results to return (default: 50)"
                }
            }),
            serde_json::json!({
                "name": "export_evidence",
                "description": "Export emails and attachments into an organized evidence directory for attorney review",
                "parameters": {
                    "account_id": "REQUIRED. Email address of the account (e.g., user@example.com)",
                    "folder": "Optional. Folder name to limit export. If omitted, exports all folders.",
                    "search_query": "Optional. Search string to filter emails.",
                    "output_path": "Optional. Override output directory (default: EVIDENCE_EXPORT_DIR env or data/evidence_exports)."
                }
            }),
            serde_json::json!({
                "name": "export_folder_metadata",
                "description": "Export email metadata (no body content) to a file on disk. Returns file path only — ideal for large folders.",
                "parameters": {
                    "account_id": "REQUIRED. Email address of the account",
                    "folder": "REQUIRED. Folder name (e.g., 'INBOX')",
                    "format": "Optional. 'json' (default) or 'csv'",
                    "fields": "Optional. Comma-separated field names to include (e.g., 'uid,subject,date')",
                    "limit": "Optional. Max rows to export (default: 10000)"
                }
            }),
            serde_json::json!({
                "name": "filter_emails_by_subject",
                "description": "Filter emails by subject line patterns. Returns metadata only (no body content).",
                "parameters": {
                    "account_id": "REQUIRED. Email address of the account",
                    "folder": "REQUIRED. Folder name (e.g., 'INBOX')",
                    "subject_patterns": "REQUIRED. Array of keywords to match against subjects (case-insensitive)",
                    "match_mode": "Optional. 'any' (default) or 'all'",
                    "sender_filter": "Optional. Restrict to sender address/domain",
                    "recipient_filter": "Optional. Restrict to recipient address/domain",
                    "date_after": "Optional. ISO 8601 date lower bound",
                    "date_before": "Optional. ISO 8601 date upper bound",
                    "max_results": "Optional. Max results (default: 500)"
                }
            }),
            serde_json::json!({
                "name": "batch_get_synopsis",
                "description": "Get compact synopses for multiple emails in a single call (max 50 UIDs).",
                "parameters": {
                    "account_id": "REQUIRED. Email address of the account",
                    "folder": "REQUIRED. Folder name (e.g., 'INBOX')",
                    "uids": "REQUIRED. Array of email UIDs (max 50 per call)",
                    "max_chars_per_synopsis": "Optional. Character cap per synopsis (default: 300, max: 1500)"
                }
            }),
        ]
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

/// Inner function that executes MCP tools and returns raw JSON result
/// Can be called from both HTTP handler and MCP protocol handler
pub async fn execute_mcp_tool_inner(
    state: &DashboardState,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
    debug!(
        "Executing MCP tool: {} with params: {:?}",
        tool_name, params
    );

    // Get the email service from the state
    let email_service = state.email_service.clone();

    // Create a temporary web::Data wrapper for helper functions that need it
    let state_data = web::Data::new(state.clone());

    // Execute the appropriate tool
    let result = match tool_name {
        "list_folders" => {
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
        "list_folders_hierarchical" => {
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
        "create_folder" => {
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
        "delete_folder" => {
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
        "rename_folder" => {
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
        "fetch_emails_with_mime" => {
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

            // fetch_emails expects an array of UIDs
            match email_service
                .fetch_emails_for_account(folder, &[uid], &account_id)
                .await
            {
                Ok(emails) => {
                    // Return just the first email if found
                    let email_data = emails.into_iter().next();
                    serde_json::json!({
                        "success": true,
                        "data": email_data,
                        "tool": tool_name
                    })
                }
                Err(e) => {
                    serde_json::json!({
                        "success": false,
                        "error": format!("Failed to fetch email: {}", e),
                        "tool": tool_name
                    })
                }
            }
        }
        // Cache-based tools
        "list_cached_emails" => {
            let folder = params
                .get("folder")
                .and_then(|v| v.as_str())
                .unwrap_or("INBOX");
            let limit = params
                .get("limit")
                .and_then(|v| v.as_u64())
                .map(|v| v as usize)
                .unwrap_or(20);
            let offset = params
                .get("offset")
                .and_then(|v| v.as_u64())
                .map(|v| v as usize)
                .unwrap_or(0);
            let preview_mode = params
                .get("preview_mode")
                .and_then(|v| v.as_bool())
                .unwrap_or(true); // Default to preview mode for token efficiency

            // Get account ID from request or use default
            match get_account_id_to_use(&params, &state_data).await {
                Ok(account_id) => {
                    let account_email = match validate_account_exists(&account_id, state).await {
                        Ok(id) => id,
                        Err(e) => {
                            return serde_json::json!({
                                "success": false,
                                "error": format!("Failed to lookup account: {}", e)
                            });
                        }
                    };
                    match state
                        .cache_service
                        .get_cached_emails_for_account(
                            folder,
                            &account_email,
                            limit,
                            offset,
                            preview_mode,
                        )
                        .await
                    {
                        Ok(emails) => {
                            serde_json::json!({
                                "success": true,
                                "data": emails,
                                "folder": folder,
                                "count": emails.len(),
                                "tool": tool_name
                            })
                        }
                        Err(e) => {
                            serde_json::json!({
                                "success": false,
                                "error": format!("Failed to get cached emails: {}", e),
                                "tool": tool_name
                            })
                        }
                    }
                }
                Err(e) => {
                    serde_json::json!({
                        "success": false,
                        "error": format!("Failed to determine account: {}", e),
                        "tool": tool_name
                    })
                }
            }
        }
        "get_email_by_uid" => {
            let folder = params
                .get("folder")
                .and_then(|v| v.as_str())
                .unwrap_or("INBOX");
            let uid = params.get("uid").and_then(|v| v.as_u64()).map(|v| v as u32);

            // Get account ID from request or use default
            match get_account_id_to_use(&params, &state_data).await {
                Ok(account_id) => {
                    let account_email = match validate_account_exists(&account_id, state).await {
                        Ok(id) => id,
                        Err(e) => {
                            return serde_json::json!({
                                "success": false,
                                "error": format!("Failed to lookup account: {}", e)
                            });
                        }
                    };
                    if let Some(uid) = uid {
                        match state
                            .cache_service
                            .get_email_by_uid_for_account(folder, uid, &account_email)
                            .await
                        {
                            Ok(Some(email)) => {
                                // Serialize email and parse attachment_parts from
                                // JSON string into a proper nested array
                                let mut data = serde_json::to_value(&email)
                                    .unwrap_or_else(|_| serde_json::json!({}));
                                if let Some(parts_str) =
                                    data.get("attachment_parts").and_then(|v| v.as_str())
                                {
                                    if let Ok(parts) =
                                        serde_json::from_str::<serde_json::Value>(parts_str)
                                    {
                                        data["attachment_parts"] = parts;
                                    }
                                }
                                // Fallback: if attachment_parts is still null but has_attachments
                                // is true, query attachment_metadata table directly.
                                let parts_is_null = data
                                    .get("attachment_parts")
                                    .map(|v| v.is_null())
                                    .unwrap_or(true);
                                if parts_is_null && email.has_attachments {
                                    if let (Some(pool), Some(ref msg_id)) =
                                        (state.cache_service.db_pool.as_ref(), &email.message_id)
                                    {
                                        if let Ok(metas) = crate::dashboard::services::attachment_storage::get_attachments_metadata(pool, &account_email, msg_id).await {
                                            if !metas.is_empty() {
                                                let parts: Vec<serde_json::Value> = metas.iter().map(|m| {
                                                    serde_json::json!({
                                                        "filename": m.filename,
                                                        "content_type": m.content_type,
                                                        "size": m.size_bytes
                                                    })
                                                }).collect();
                                                data["attachment_parts"] = serde_json::json!(parts);
                                            }
                                        }
                                    }
                                }
                                serde_json::json!({
                                    "success": true,
                                    "data": data,
                                    "tool": tool_name
                                })
                            }
                            Ok(None) => {
                                serde_json::json!({
                                    "success": false,
                                    "error": format!("Email with UID {} not found in {}", uid, folder),
                                    "tool": tool_name
                                })
                            }
                            Err(e) => {
                                serde_json::json!({
                                    "success": false,
                                    "error": format!("Failed to get email by UID: {}", e),
                                    "tool": tool_name
                                })
                            }
                        }
                    } else {
                        serde_json::json!({
                            "success": false,
                            "error": "UID parameter is required",
                            "tool": tool_name
                        })
                    }
                }
                Err(e) => {
                    serde_json::json!({
                        "success": false,
                        "error": format!("Failed to determine account: {}", e),
                        "tool": tool_name
                    })
                }
            }
        }
        "get_email_by_index" => {
            let folder = params
                .get("folder")
                .and_then(|v| v.as_str())
                .unwrap_or("INBOX");
            let index = params
                .get("index")
                .and_then(|v| v.as_u64())
                .map(|v| v as usize);

            // Get account ID from request or use default
            match get_account_id_to_use(&params, &state_data).await {
                Ok(account_id) => {
                    let account_email = match validate_account_exists(&account_id, state).await {
                        Ok(id) => id,
                        Err(e) => {
                            return serde_json::json!({
                                "success": false,
                                "error": format!("Failed to lookup account: {}", e)
                            });
                        }
                    };
                    if let Some(index) = index {
                        // Get emails sorted by date DESC, then select by index
                        // Dashboard UI needs full content for display
                        match state
                            .cache_service
                            .get_cached_emails_for_account(
                                folder,
                                &account_email,
                                index + 1,
                                index,
                                false,
                            )
                            .await
                        {
                            Ok(emails) if !emails.is_empty() => {
                                serde_json::json!({
                                    "success": true,
                                    "data": emails[0],
                                    "tool": tool_name
                                })
                            }
                            Ok(_) => {
                                serde_json::json!({
                                    "success": false,
                                    "error": format!("No email at index {} in {}", index, folder),
                                    "tool": tool_name
                                })
                            }
                            Err(e) => {
                                serde_json::json!({
                                    "success": false,
                                    "error": format!("Failed to get email by index: {}", e),
                                    "tool": tool_name
                                })
                            }
                        }
                    } else {
                        serde_json::json!({
                            "success": false,
                            "error": "index parameter is required",
                            "tool": tool_name
                        })
                    }
                }
                Err(e) => {
                    serde_json::json!({
                        "success": false,
                        "error": format!("Failed to determine account: {}", e),
                        "tool": tool_name
                    })
                }
            }
        }
        "count_emails_in_folder" => {
            let folder = params
                .get("folder")
                .and_then(|v| v.as_str())
                .unwrap_or("INBOX");

            // Get account ID from request or use default
            match get_account_id_to_use(&params, &state_data).await {
                Ok(account_id) => {
                    let account_email = match validate_account_exists(&account_id, state).await {
                        Ok(id) => id,
                        Err(e) => {
                            return serde_json::json!({
                                "success": false,
                                "error": format!("Failed to lookup account: {}", e)
                            });
                        }
                    };

                    match state
                        .cache_service
                        .count_emails_in_folder_for_account(folder, &account_email)
                        .await
                    {
                        Ok(count) => {
                            serde_json::json!({
                                "success": true,
                                "data": {
                                    "count": count,
                                    "folder": folder
                                },
                                "tool": tool_name
                            })
                        }
                        Err(e) => {
                            serde_json::json!({
                                "success": false,
                                "error": format!("Failed to count emails: {}", e),
                                "tool": tool_name
                            })
                        }
                    }
                }
                Err(e) => {
                    serde_json::json!({
                        "success": false,
                        "error": format!("Failed to determine account: {}", e),
                        "tool": tool_name
                    })
                }
            }
        }
        "get_folder_stats" => {
            let folder = params
                .get("folder")
                .and_then(|v| v.as_str())
                .unwrap_or("INBOX");

            // Get account ID from request or use default
            match get_account_id_to_use(&params, &state_data).await {
                Ok(account_id) => {
                    let account_email = match validate_account_exists(&account_id, state).await {
                        Ok(id) => id,
                        Err(e) => {
                            return serde_json::json!({
                                "success": false,
                                "error": format!("Failed to lookup account: {}", e)
                            });
                        }
                    };

                    match state
                        .cache_service
                        .get_folder_stats_for_account(folder, &account_email)
                        .await
                    {
                        Ok(stats) => {
                            serde_json::json!({
                                "success": true,
                                "data": stats,
                                "tool": tool_name
                            })
                        }
                        Err(e) => {
                            serde_json::json!({
                                "success": false,
                                "error": format!("Failed to get folder stats: {}", e),
                                "tool": tool_name
                            })
                        }
                    }
                }
                Err(e) => {
                    serde_json::json!({
                        "success": false,
                        "error": format!("Failed to determine account: {}", e),
                        "tool": tool_name
                    })
                }
            }
        }
        "search_cached_emails" => {
            let folder = params
                .get("folder")
                .and_then(|v| v.as_str())
                .unwrap_or("INBOX");
            let query = params.get("query").and_then(|v| v.as_str());
            let limit = params
                .get("limit")
                .and_then(|v| v.as_u64())
                .map(|v| v as usize)
                .unwrap_or(20);

            // Get account ID from request or use default
            match get_account_id_to_use(&params, &state_data).await {
                Ok(account_id) => {
                    let account_email = match validate_account_exists(&account_id, state).await {
                        Ok(id) => id,
                        Err(e) => {
                            return serde_json::json!({
                                "success": false,
                                "error": format!("Failed to lookup account: {}", e)
                            });
                        }
                    };

                    if let Some(query) = query {
                        match state
                            .cache_service
                            .search_cached_emails_for_account(folder, query, limit, &account_email)
                            .await
                        {
                            Ok(emails) => {
                                serde_json::json!({
                                    "success": true,
                                    "data": emails,
                                    "query": query,
                                    "folder": folder,
                                    "count": emails.len(),
                                    "tool": tool_name
                                })
                            }
                            Err(e) => {
                                serde_json::json!({
                                    "success": false,
                                    "error": format!("Failed to search emails: {}", e),
                                    "tool": tool_name
                                })
                            }
                        }
                    } else {
                        serde_json::json!({
                            "success": false,
                            "error": "query parameter is required",
                            "tool": tool_name
                        })
                    }
                }
                Err(e) => {
                    serde_json::json!({
                        "success": false,
                        "error": format!("Failed to determine account: {}", e),
                        "tool": tool_name
                    })
                }
            }
        }
        "atomic_move_message" => {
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
        "atomic_batch_move" => {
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
        "mark_as_read" => {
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
        "mark_as_unread" => {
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
        "mark_as_deleted" => {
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
        "delete_messages" => {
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
        "undelete_messages" => {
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
        "expunge" => {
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
        "list_accounts" => {
            // List all configured email accounts
            let account_service = state.account_service.lock().await;
            match account_service.list_accounts().await {
                Ok(accounts) => {
                    serde_json::json!({
                        "success": true,
                        "data": accounts,
                        "count": accounts.len(),
                        "tool": tool_name
                    })
                }
                Err(e) => {
                    serde_json::json!({
                        "success": false,
                        "error": format!("Failed to list accounts: {}", e),
                        "tool": tool_name
                    })
                }
            }
        }
        "send_email" => {
            use crate::dashboard::services::SendEmailRequest;

            // Helper function to parse email addresses (handles string or array)
            let parse_emails = |key: &str, required: bool| -> Result<Vec<String>, String> {
                match params.get(key) {
                    Some(val) => {
                        if val.is_string() {
                            let s = val.as_str().unwrap_or("");
                            if s.is_empty() {
                                if required {
                                    return Err(format!("{} cannot be empty", key));
                                }
                                Ok(vec![])
                            } else {
                                Ok(vec![s.to_string()])
                            }
                        } else if let Some(arr) = val.as_array() {
                            let emails = arr
                                .iter()
                                .filter_map(|v| v.as_str().map(String::from))
                                .filter(|s| !s.is_empty())
                                .collect::<Vec<String>>();
                            if required && emails.is_empty() {
                                return Err(format!("{} cannot be empty", key));
                            }
                            Ok(emails)
                        } else {
                            Err(format!("{} must be a string or array", key))
                        }
                    }
                    None => {
                        if required {
                            Err(format!("{} is required", key))
                        } else {
                            Ok(vec![])
                        }
                    }
                }
            };

            // Parse required fields
            let to = match parse_emails("to", true) {
                Ok(emails) => emails,
                Err(e) => {
                    return serde_json::json!({
                        "success": false,
                        "error": e,
                        "tool": tool_name
                    })
                }
            };

            let subject = params
                .get("subject")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .ok_or("subject is required")
                .map(String::from);

            let subject = match subject {
                Ok(s) => s,
                Err(e) => {
                    return serde_json::json!({
                        "success": false,
                        "error": e,
                        "tool": tool_name
                    })
                }
            };

            let body = params
                .get("body")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .ok_or("body is required")
                .map(String::from);

            let body = match body {
                Ok(b) => b,
                Err(e) => {
                    return serde_json::json!({
                        "success": false,
                        "error": e,
                        "tool": tool_name
                    })
                }
            };

            // Parse optional fields
            let cc = parse_emails("cc", false).ok().filter(|v| !v.is_empty());

            let bcc = parse_emails("bcc", false).ok().filter(|v| !v.is_empty());

            let body_html = params
                .get("body_html")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(String::from);

            // Build the send request
            let send_request = SendEmailRequest {
                to,
                cc,
                bcc,
                subject,
                body,
                body_html,
            };

            // Get account email - use account_id from params or default
            let account_email = if let Some(account_id_val) = params.get("account_id") {
                if let Some(account_id_str) = account_id_val.as_str() {
                    account_id_str.to_string()
                } else {
                    // Get default account if account_id is not a string
                    let account_service = state.account_service.lock().await;
                    match account_service.get_default_account().await {
                        Ok(Some(account)) => account.email_address,
                        Ok(None) => {
                            return serde_json::json!({
                                "success": false,
                                "error": "No default account configured",
                                "tool": tool_name
                            })
                        }
                        Err(e) => {
                            return serde_json::json!({
                                "success": false,
                                "error": format!("Failed to get default account: {}", e),
                                "tool": tool_name
                            })
                        }
                    }
                }
            } else {
                // No account_id provided - use default
                let account_service = state.account_service.lock().await;
                match account_service.get_default_account().await {
                    Ok(Some(account)) => account.email_address,
                    Ok(None) => {
                        return serde_json::json!({
                            "success": false,
                            "error": "No default account configured",
                            "tool": tool_name
                        })
                    }
                    Err(e) => {
                        return serde_json::json!({
                            "success": false,
                            "error": format!("Failed to get default account: {}", e),
                            "tool": tool_name
                        })
                    }
                }
            };

            // Send the email using SMTP service
            match state
                .smtp_service
                .send_email(&account_email, send_request)
                .await
            {
                Ok(response) => {
                    serde_json::json!({
                        "success": response.success,
                        "message": response.message,
                        "message_id": response.message_id,
                        "tool": tool_name
                    })
                }
                Err(e) => {
                    serde_json::json!({
                        "success": false,
                        "error": format!("Failed to send email: {}", e),
                        "tool": tool_name
                    })
                }
            }
        }
        "list_email_attachments" => {
            use crate::dashboard::services::attachment_storage;

            // Get account ID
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

            // Get database pool
            let db_pool = match state.cache_service.db_pool.as_ref() {
                Some(pool) => pool,
                None => {
                    return serde_json::json!({
                        "success": false,
                        "error": "Database not available",
                        "tool": tool_name
                    })
                }
            };

            let folder_param = params.get("folder").and_then(|v| v.as_str());
            let uid_param = params.get("uid").and_then(|v| v.as_u64()).map(|u| u as u32);

            // Fast path: read attachment_parts from the emails cache table.
            // This avoids expensive IMAP re-fetch and works for all synced emails.
            // Enriches with storage_path/downloaded_at from attachment_metadata when available.
            if let (Some(folder), Some(uid)) = (folder_param, uid_param) {
                if let Ok(Some(cached)) = state
                    .cache_service
                    .get_email_by_uid_for_account(folder, uid, &account_id)
                    .await
                {
                    if let Some(ref parts_json) = cached.attachment_parts {
                        if let Ok(mut parts) = serde_json::from_str::<serde_json::Value>(parts_json)
                        {
                            // Enrich with attachment_metadata (storage_path, downloaded_at, etc.)
                            if let Some(ref msg_id) = cached.message_id {
                                if let Ok(metas) = attachment_storage::get_attachments_metadata(
                                    db_pool,
                                    &account_id,
                                    msg_id,
                                )
                                .await
                                {
                                    if let Some(arr) = parts.as_array_mut() {
                                        for part in arr.iter_mut() {
                                            let fname = part
                                                .get("filename")
                                                .and_then(|v| v.as_str())
                                                .unwrap_or("");
                                            if let Some(meta) =
                                                metas.iter().find(|m| m.filename == fname)
                                            {
                                                part["storage_path"] =
                                                    serde_json::json!(meta.storage_path);
                                                part["downloaded_at"] =
                                                    serde_json::json!(meta.downloaded_at);
                                                part["content_id"] =
                                                    serde_json::json!(meta.content_id);
                                                part["size_bytes"] =
                                                    serde_json::json!(meta.size_bytes);
                                            }
                                        }
                                    }
                                }
                            }
                            return serde_json::json!({
                                "success": true,
                                "data": {
                                    "account_id": account_id,
                                    "folder": folder,
                                    "uid": uid,
                                    "attachments": parts,
                                    "count": parts.as_array().map(|a| a.len()).unwrap_or(0),
                                },
                                "tool": tool_name
                            });
                        }
                    }
                }
            }

            // Slow path: resolve message_id and query attachment_metadata table
            let (message_id, folder_opt, uid_opt) =
                if let Some(msg_id) = params.get("message_id").and_then(|v| v.as_str()) {
                    (msg_id.to_string(), None, None)
                } else {
                    let folder = match folder_param {
                        Some(f) => f,
                        None => {
                            return serde_json::json!({
                                "success": false,
                                "error": "folder parameter required when message_id not provided",
                                "tool": tool_name
                            })
                        }
                    };

                    let uid = match uid_param {
                        Some(u) => u,
                        None => {
                            return serde_json::json!({
                                "success": false,
                                "error": "uid parameter required when message_id not provided",
                                "tool": tool_name
                            })
                        }
                    };

                    let msg_id = match email_service
                        .fetch_emails_for_account(folder, &[uid], &account_id)
                        .await
                    {
                        Ok(mut emails) if !emails.is_empty() => {
                            let email = emails.remove(0);
                            attachment_storage::ensure_message_id(&email, &account_id)
                        }
                        Ok(_) => {
                            return serde_json::json!({
                                "success": false,
                                "error": format!("Email with UID {} not found", uid),
                                "tool": tool_name
                            })
                        }
                        Err(e) => {
                            return serde_json::json!({
                                "success": false,
                                "error": format!("Failed to fetch email: {}", e),
                                "tool": tool_name
                            })
                        }
                    };

                    (msg_id, Some(folder.to_string()), Some(uid))
                };

            // Get attachments metadata from database
            let attachments = match attachment_storage::get_attachments_metadata(
                db_pool,
                &account_id,
                &message_id,
            )
            .await
            {
                Ok(atts) => atts,
                Err(e) => {
                    return serde_json::json!({
                        "success": false,
                        "error": format!("Failed to get attachments: {}", e),
                        "tool": tool_name
                    })
                }
            };

            // If no attachments found in database and we have folder+uid, fetch from IMAP
            if let (true, Some(folder), Some(uid)) = (attachments.is_empty(), folder_opt, uid_opt) {
                debug!(
                    "No attachments in database for message_id {}. Fetching from IMAP...",
                    message_id
                );

                match email_service
                    .fetch_email_with_attachments(&folder, uid, &account_id)
                    .await
                {
                    Ok((_, attachment_infos)) => {
                        serde_json::json!({
                            "success": true,
                            "data": {
                                "message_id": message_id,
                                "account_id": account_id,
                                "attachments": attachment_infos,
                                "count": attachment_infos.len(),
                                "fetched_from_imap": true,
                            },
                            "tool": tool_name
                        })
                    }
                    Err(e) => {
                        serde_json::json!({
                            "success": false,
                            "error": format!("Failed to fetch attachments from IMAP: {}", e),
                            "tool": tool_name
                        })
                    }
                }
            } else {
                serde_json::json!({
                    "success": true,
                    "data": {
                        "message_id": message_id,
                        "account_id": account_id,
                        "attachments": attachments,
                        "count": attachments.len(),
                    },
                    "tool": tool_name
                })
            }
        }
        "download_email_attachments" => {
            use crate::dashboard::services::attachment_storage;

            // Get account ID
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

            // Get database pool
            let db_pool = match state.cache_service.db_pool.as_ref() {
                Some(pool) => pool,
                None => {
                    return serde_json::json!({
                        "success": false,
                        "error": "Database not available",
                        "tool": tool_name
                    })
                }
            };

            // Determine message_id - either directly provided or resolve from folder+uid
            // Also track folder and uid for potential IMAP fetch
            let (message_id, folder_opt, uid_opt) =
                if let Some(msg_id) = params.get("message_id").and_then(|v| v.as_str()) {
                    // message_id provided directly - no folder/uid available
                    (msg_id.to_string(), None, None)
                } else {
                    // Resolve from folder + uid
                    let folder = match params.get("folder").and_then(|v| v.as_str()) {
                        Some(f) => f,
                        None => {
                            return serde_json::json!({
                                "success": false,
                                "error": "folder parameter required when message_id not provided",
                                "tool": tool_name
                            })
                        }
                    };

                    let uid = match params.get("uid").and_then(|v| v.as_u64()) {
                        Some(u) => u as u32,
                        None => {
                            return serde_json::json!({
                                "success": false,
                                "error": "uid parameter required when message_id not provided",
                                "tool": tool_name
                            })
                        }
                    };

                    // Fetch email to get message_id
                    let msg_id = match email_service
                        .fetch_emails_for_account(folder, &[uid], &account_id)
                        .await
                    {
                        Ok(mut emails) if !emails.is_empty() => {
                            let email = emails.remove(0);
                            attachment_storage::ensure_message_id(&email, &account_id)
                        }
                        Ok(_) => {
                            return serde_json::json!({
                                "success": false,
                                "error": format!("Email with UID {} not found", uid),
                                "tool": tool_name
                            })
                        }
                        Err(e) => {
                            return serde_json::json!({
                                "success": false,
                                "error": format!("Failed to fetch email: {}", e),
                                "tool": tool_name
                            })
                        }
                    };

                    (msg_id, Some(folder.to_string()), Some(uid))
                };

            // Check if attachments exist in database, fetch from IMAP if not
            let attachments = match attachment_storage::get_attachments_metadata(
                db_pool,
                &account_id,
                &message_id,
            )
            .await
            {
                Ok(atts) => atts,
                Err(e) => {
                    return serde_json::json!({
                        "success": false,
                        "error": format!("Failed to get attachments: {}", e),
                        "tool": tool_name
                    })
                }
            };

            // Unless every attachment is already on disk (sync records them as
            // metadata only), fetch them from IMAP when we have folder+uid
            let on_disk =
                crate::dashboard::services::attachment_presence::all_downloaded(&attachments);
            if let (false, Some(folder), Some(uid)) = (on_disk, folder_opt.as_ref(), uid_opt) {
                debug!(
                    "No attachments in database for message_id {}. Fetching from IMAP...",
                    message_id
                );

                // Fetch email with attachments from IMAP (this will save them to DB)
                match email_service
                    .fetch_email_with_attachments(folder, uid, &account_id)
                    .await
                {
                    Ok((_, attachment_infos)) => {
                        // Attachments now saved to database
                        debug!(
                            "Successfully fetched and saved {} attachments from IMAP",
                            attachment_infos.len()
                        );

                        // Re-query to confirm attachments were persisted (ZIP path reloads from DB).
                        if let Err(e) = attachment_storage::get_attachments_metadata(
                            db_pool,
                            &account_id,
                            &message_id,
                        )
                        .await
                        {
                            return serde_json::json!({
                                "success": false,
                                "error": format!("Failed to get attachments after IMAP fetch: {}", e),
                                "tool": tool_name
                            });
                        }
                    }
                    Err(e) => {
                        return serde_json::json!({
                            "success": false,
                            "error": format!("Failed to fetch attachments from IMAP: {}", e),
                            "tool": tool_name
                        })
                    }
                }
            }

            // Check if user wants ZIP archive
            let create_zip = params
                .get("create_zip")
                .and_then(|v| v.as_bool())
                .unwrap_or(true); // Default to ZIP for convenience

            if create_zip {
                // Create ZIP archive
                let temp_dir = std::env::temp_dir();
                let sanitized_id = attachment_storage::sanitize_message_id(&message_id);
                let zip_path = temp_dir.join(format!("rustymail_attachments_{}.zip", sanitized_id));

                match attachment_storage::create_zip_archive(
                    db_pool,
                    &account_id,
                    &message_id,
                    &zip_path,
                )
                .await
                {
                    Ok(result_path) => {
                        serde_json::json!({
                            "success": true,
                            "data": {
                                "message": "ZIP archive created",
                                "zip_path": result_path.to_string_lossy(),
                                "message_id": message_id,
                                "account_id": account_id,
                            },
                            "tool": tool_name
                        })
                    }
                    Err(e) => {
                        serde_json::json!({
                            "success": false,
                            "error": format!("Failed to create ZIP: {}", e),
                            "tool": tool_name
                        })
                    }
                }
            } else {
                // Just list attachment paths without creating ZIP
                match attachment_storage::get_attachments_metadata(
                    db_pool,
                    &account_id,
                    &message_id,
                )
                .await
                {
                    Ok(attachments) => {
                        let paths: Vec<String> =
                            attachments.iter().map(|a| a.storage_path.clone()).collect();

                        serde_json::json!({
                            "success": true,
                            "data": {
                                "message": "Attachment paths retrieved",
                                "paths": paths,
                                "attachments": attachments,
                                "message_id": message_id,
                                "account_id": account_id,
                            },
                            "tool": tool_name
                        })
                    }
                    Err(e) => {
                        serde_json::json!({
                            "success": false,
                            "error": format!("Failed to get attachments: {}", e),
                            "tool": tool_name
                        })
                    }
                }
            }
        }
        "cleanup_attachments" => {
            use crate::dashboard::services::attachment_storage;

            // Get required parameters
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

            let message_id = match params.get("message_id").and_then(|v| v.as_str()) {
                Some(id) => id,
                None => {
                    return serde_json::json!({
                        "success": false,
                        "error": "message_id parameter is required",
                        "tool": tool_name
                    })
                }
            };

            // Get database pool
            let db_pool = match state.cache_service.db_pool.as_ref() {
                Some(pool) => pool,
                None => {
                    return serde_json::json!({
                        "success": false,
                        "error": "Database not available",
                        "tool": tool_name
                    })
                }
            };

            // Delete attachments
            match attachment_storage::delete_attachments_for_email(db_pool, message_id, &account_id)
                .await
            {
                Ok(_) => {
                    serde_json::json!({
                        "success": true,
                        "message": format!("Attachments deleted for message {}", message_id),
                        "message_id": message_id,
                        "account_id": account_id,
                        "tool": tool_name
                    })
                }
                Err(e) => {
                    serde_json::json!({
                        "success": false,
                        "error": format!("Failed to delete attachments: {}", e),
                        "tool": tool_name
                    })
                }
            }
        }
        "get_attachment_content" => {
            use crate::dashboard::api::attachment_content_reply::attachment_content_reply;
            use crate::dashboard::services::attachment_storage;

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

            let filename = match params.get("filename").and_then(|v| v.as_str()) {
                Some(f) => f.to_string(),
                None => {
                    return serde_json::json!({
                        "success": false,
                        "error": "filename parameter is required",
                        "tool": tool_name
                    })
                }
            };

            let db_pool = match state.cache_service.db_pool.as_ref() {
                Some(pool) => pool,
                None => {
                    return serde_json::json!({
                        "success": false,
                        "error": "Database not available",
                        "tool": tool_name
                    })
                }
            };

            // Resolve message_id from params or folder+uid
            let message_id = if let Some(mid) = params.get("message_id").and_then(|v| v.as_str()) {
                mid.to_string()
            } else {
                let folder = match params.get("folder").and_then(|v| v.as_str()) {
                    Some(f) => f,
                    None => {
                        return serde_json::json!({
                            "success": false,
                            "error": "folder parameter required when message_id not provided",
                            "tool": tool_name
                        })
                    }
                };
                let uid = match params.get("uid").and_then(|v| v.as_u64()) {
                    Some(u) => u as u32,
                    None => {
                        return serde_json::json!({
                            "success": false,
                            "error": "uid parameter required when message_id not provided",
                            "tool": tool_name
                        })
                    }
                };
                match state
                    .cache_service
                    .get_email_by_uid_for_account(folder, uid, &account_id)
                    .await
                {
                    Ok(Some(email)) => email.message_id.unwrap_or_default(),
                    Ok(None) => {
                        return serde_json::json!({
                            "success": false,
                            "error": format!("Email UID {} not found in {}", uid, folder),
                            "tool": tool_name
                        })
                    }
                    Err(e) => {
                        return serde_json::json!({
                            "success": false,
                            "error": format!("Failed to look up email: {}", e),
                            "tool": tool_name
                        })
                    }
                }
            };

            // Try reading from disk first; if metadata-only, fetch from IMAP
            match attachment_storage::read_attachment_content(
                db_pool,
                &account_id,
                &message_id,
                &filename,
            )
            .await
            {
                Ok((_name, content_type, content)) => attachment_content_reply(
                    tool_name,
                    &filename,
                    &content_type,
                    &content,
                    &message_id,
                ),
                Err(attachment_storage::AttachmentError::NotFound(msg))
                    if msg.contains("not yet downloaded") =>
                {
                    // Metadata exists but file not on disk - need IMAP fetch
                    let folder = params
                        .get("folder")
                        .and_then(|v| v.as_str())
                        .unwrap_or("INBOX");
                    let uid = params.get("uid").and_then(|v| v.as_u64()).map(|u| u as u32);

                    if let Some(uid) = uid {
                        match email_service
                            .fetch_email_with_attachments(folder, uid, &account_id)
                            .await
                        {
                            Ok(_) => {
                                // Retry reading after IMAP download
                                match attachment_storage::read_attachment_content(
                                    db_pool,
                                    &account_id,
                                    &message_id,
                                    &filename,
                                )
                                .await
                                {
                                    Ok((_name, content_type, content)) => attachment_content_reply(
                                        tool_name,
                                        &filename,
                                        &content_type,
                                        &content,
                                        &message_id,
                                    ),
                                    Err(e) => serde_json::json!({
                                        "success": false,
                                        "error": format!("Failed to read after IMAP fetch: {}", e),
                                        "tool": tool_name
                                    }),
                                }
                            }
                            Err(e) => serde_json::json!({
                                "success": false,
                                "error": format!("Failed to fetch from IMAP: {}", e),
                                "tool": tool_name
                            }),
                        }
                    } else {
                        serde_json::json!({
                            "success": false,
                            "error": "Attachment not yet downloaded. Provide folder+uid to trigger IMAP fetch.",
                            "tool": tool_name
                        })
                    }
                }
                Err(e) => serde_json::json!({
                    "success": false,
                    "error": format!("Failed to read attachment: {}", e),
                    "tool": tool_name
                }),
            }
        }
        // === Job Management Tools ===
        "list_jobs" => {
            use crate::dashboard::services::jobs::JobStatus;
            let status_filter = params.get("status_filter").and_then(|v| v.as_str());

            let jobs: Vec<_> = state
                .jobs
                .iter()
                .filter(|entry| {
                    match status_filter {
                        Some("running") => matches!(entry.value().status, JobStatus::Running),
                        Some("completed") => {
                            matches!(entry.value().status, JobStatus::Completed(_))
                        }
                        Some("failed") => matches!(entry.value().status, JobStatus::Failed(_)),
                        _ => true, // No filter, return all
                    }
                })
                .map(|entry| {
                    let job = entry.value();
                    serde_json::json!({
                        "job_id": job.job_id,
                        "instruction": job.instruction,
                        "status": &job.status,
                        "elapsed_seconds": job.started_at.elapsed().as_secs()
                    })
                })
                .collect();

            serde_json::json!({
                "success": true,
                "data": {
                    "jobs": jobs,
                    "total": jobs.len()
                },
                "tool": tool_name
            })
        }
        "get_job_status" => {
            let job_id = match params.get("job_id").and_then(|v| v.as_str()) {
                Some(id) => id,
                None => {
                    return serde_json::json!({
                        "success": false,
                        "error": "Missing required parameter: job_id",
                        "tool": tool_name
                    })
                }
            };

            match state.jobs.get(job_id) {
                Some(job) => serde_json::json!({
                    "success": true,
                    "data": {
                        "job_id": job.job_id,
                        "instruction": job.instruction,
                        "status": &job.status,
                        "elapsed_seconds": job.started_at.elapsed().as_secs()
                    },
                    "tool": tool_name
                }),
                None => serde_json::json!({
                    "success": false,
                    "error": format!("Job not found: {}", job_id),
                    "tool": tool_name
                }),
            }
        }
        "cancel_job" => {
            use crate::dashboard::services::jobs::JobStatus;
            let job_id = match params.get("job_id").and_then(|v| v.as_str()) {
                Some(id) => id,
                None => {
                    return serde_json::json!({
                        "success": false,
                        "error": "Missing required parameter: job_id",
                        "tool": tool_name
                    })
                }
            };

            // Get current status before removal
            let job_info = state.jobs.get(job_id).map(|job| {
                let was_running = matches!(job.status, JobStatus::Running);
                serde_json::json!({
                    "job_id": job.job_id,
                    "status": &job.status,
                    "was_running": was_running,
                    "elapsed_seconds": job.started_at.elapsed().as_secs()
                })
            });

            match job_info {
                Some(info) => {
                    // Remove the job from the map
                    state.jobs.remove(job_id);
                    serde_json::json!({
                        "success": true,
                        "message": "Job cancelled",
                        "data": info,
                        "tool": tool_name
                    })
                }
                None => serde_json::json!({
                    "success": false,
                    "error": format!("Job not found: {}", job_id),
                    "tool": tool_name
                }),
            }
        }
        "get_email_synopsis" => {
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

            let folder = params
                .get("folder")
                .and_then(|v| v.as_str())
                .unwrap_or("INBOX");
            let uid = match params.get("uid").and_then(|v| v.as_u64()).map(|u| u as u32) {
                Some(u) => u,
                None => {
                    return serde_json::json!({
                        "success": false,
                        "error": "uid parameter is required",
                        "tool": tool_name
                    })
                }
            };
            let max_lines = params
                .get("max_lines")
                .and_then(|v| v.as_u64())
                .unwrap_or(3) as usize;

            match state
                .cache_service
                .get_email_by_uid_for_account(folder, uid, &account_id)
                .await
            {
                Ok(Some(email)) => {
                    let subject = email.subject.as_deref().unwrap_or("(no subject)");
                    let synopsis = match &email.body_text {
                        Some(body) => {
                            let sentences: Vec<&str> = body
                                .split(['.', '!', '?'])
                                .map(|s| s.trim())
                                .filter(|s| !s.is_empty() && s.len() > 5)
                                .take(max_lines)
                                .collect();
                            if sentences.is_empty() {
                                body.lines()
                                    .map(|l| l.trim())
                                    .filter(|l| !l.is_empty())
                                    .take(max_lines)
                                    .collect::<Vec<_>>()
                                    .join("\n")
                            } else {
                                sentences.join(". ") + "."
                            }
                        }
                        None => "(no body text available)".to_string(),
                    };
                    serde_json::json!({
                        "success": true,
                        "data": {
                            "uid": uid,
                            "folder": folder,
                            "subject": subject,
                            "synopsis": synopsis,
                            "from": email.from_address,
                            "date": email.date,
                            "has_attachments": email.has_attachments,
                        },
                        "tool": tool_name
                    })
                }
                Ok(None) => serde_json::json!({
                    "success": false,
                    "error": format!("Email UID {} not found in {}", uid, folder),
                    "tool": tool_name
                }),
                Err(e) => serde_json::json!({
                    "success": false,
                    "error": format!("Failed to fetch email: {}", e),
                    "tool": tool_name
                }),
            }
        }
        "get_email_thread" => {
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

            let message_id = match params.get("message_id").and_then(|v| v.as_str()) {
                Some(mid) => mid.to_string(),
                None => {
                    return serde_json::json!({
                        "success": false,
                        "error": "message_id parameter is required",
                        "tool": tool_name
                    })
                }
            };

            match state
                .cache_service
                .get_thread_emails(&message_id, &account_id)
                .await
            {
                Ok(emails) => {
                    let thread: Vec<serde_json::Value> = emails
                        .iter()
                        .map(|e| {
                            serde_json::json!({
                                "uid": e.uid,
                                "message_id": e.message_id,
                                "subject": e.subject,
                                "from_address": e.from_address,
                                "from_name": e.from_name,
                                "date": e.date,
                                "in_reply_to": e.in_reply_to,
                                "has_attachments": e.has_attachments,
                                "flags": e.flags,
                            })
                        })
                        .collect();
                    serde_json::json!({
                        "success": true,
                        "data": {
                            "thread_count": thread.len(),
                            "thread": thread,
                        },
                        "tool": tool_name
                    })
                }
                Err(e) => serde_json::json!({
                    "success": false,
                    "error": format!("Failed to fetch thread: {}", e),
                    "tool": tool_name
                }),
            }
        }
        "search_by_domain" => {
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

            let domain = match params.get("domain").and_then(|v| v.as_str()) {
                Some(d) => d.to_string(),
                None => {
                    return serde_json::json!({
                        "success": false,
                        "error": "domain parameter is required",
                        "tool": tool_name
                    })
                }
            };

            let search_in: Vec<&str> = params
                .get("search_in")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|s| s.as_str()).collect())
                .unwrap_or_else(|| vec!["from"]);
            let limit = params.get("limit").and_then(|v| v.as_u64()).unwrap_or(50) as usize;

            match state
                .cache_service
                .search_by_domain(&domain, &search_in, &account_id, limit)
                .await
            {
                Ok(emails) => {
                    let results: Vec<serde_json::Value> = emails
                        .iter()
                        .map(|e| {
                            serde_json::json!({
                                "uid": e.uid,
                                "subject": e.subject,
                                "from_address": e.from_address,
                                "from_name": e.from_name,
                                "date": e.date,
                                "flags": e.flags,
                                "has_attachments": e.has_attachments,
                            })
                        })
                        .collect();
                    serde_json::json!({
                        "success": true,
                        "data": {
                            "domain": domain,
                            "count": results.len(),
                            "emails": results,
                        },
                        "tool": tool_name
                    })
                }
                Err(e) => serde_json::json!({
                    "success": false,
                    "error": format!("Domain search failed: {}", e),
                    "tool": tool_name
                }),
            }
        }
        "get_address_report" => {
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

            match state.cache_service.get_address_report(&account_id).await {
                Ok(report) => {
                    serde_json::json!({
                        "success": true,
                        "data": report,
                        "tool": tool_name
                    })
                }
                Err(e) => serde_json::json!({
                    "success": false,
                    "error": format!("Failed to generate report: {}", e),
                    "tool": tool_name
                }),
            }
        }
        "list_emails_by_flag" => {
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

            let folder = params
                .get("folder")
                .and_then(|v| v.as_str())
                .unwrap_or("INBOX");
            let limit = params.get("limit").and_then(|v| v.as_u64()).unwrap_or(50) as usize;
            let offset = params.get("offset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;

            let flags_include: Vec<String> = params
                .get("flags_include")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();
            let flags_exclude: Vec<String> = params
                .get("flags_exclude")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();

            // Shorthand: unread_only adds "Seen" to exclude list
            if params
                .get("unread_only")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
            {
                let mut exclude = flags_exclude;
                if !exclude.contains(&"Seen".to_string()) {
                    exclude.push("Seen".to_string());
                }
                match state
                    .cache_service
                    .get_cached_emails_by_flags(
                        folder,
                        &account_id,
                        &flags_include,
                        &exclude,
                        limit,
                        offset,
                    )
                    .await
                {
                    Ok(emails) => serde_json::json!({
                        "success": true,
                        "data": emails,
                        "count": emails.len(),
                        "folder": folder,
                        "tool": tool_name
                    }),
                    Err(e) => serde_json::json!({
                        "success": false,
                        "error": format!("Failed to filter emails: {}", e),
                        "tool": tool_name
                    }),
                }
            } else {
                match state
                    .cache_service
                    .get_cached_emails_by_flags(
                        folder,
                        &account_id,
                        &flags_include,
                        &flags_exclude,
                        limit,
                        offset,
                    )
                    .await
                {
                    Ok(emails) => serde_json::json!({
                        "success": true,
                        "data": emails,
                        "count": emails.len(),
                        "folder": folder,
                        "tool": tool_name
                    }),
                    Err(e) => serde_json::json!({
                        "success": false,
                        "error": format!("Failed to filter emails: {}", e),
                        "tool": tool_name
                    }),
                }
            }
        }
        "search_by_attachment_type" => {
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

            let mime_types: Vec<String> = params
                .get("mime_types")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();

            let limit = params.get("limit").and_then(|v| v.as_u64()).unwrap_or(50) as usize;

            let pool = state.cache_service.db_pool.as_ref();
            match pool {
                Some(pool) => {
                    match crate::dashboard::services::attachment_storage::search_by_attachment_type(
                        pool,
                        &account_id,
                        &mime_types,
                        limit,
                    )
                    .await
                    {
                        Ok(results) => serde_json::json!({
                            "success": true,
                            "data": results,
                            "count": results.len(),
                            "tool": tool_name
                        }),
                        Err(e) => serde_json::json!({
                            "success": false,
                            "error": format!("Search failed: {}", e),
                            "tool": tool_name
                        }),
                    }
                }
                None => serde_json::json!({
                    "success": false,
                    "error": "Database not available",
                    "tool": tool_name
                }),
            }
        }
        "sync_emails" => {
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

            let folder = params
                .get("folder")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let sync_service = state.sync_service.clone();

            match folder {
                Some(ref f) => {
                    info!(
                        "MCP sync_emails: syncing folder '{}' for account '{}'",
                        f, account_id
                    );
                    match sync_service.sync_folder(&account_id, f).await {
                        Ok(()) => serde_json::json!({
                            "success": true,
                            "data": {
                                "message": format!("Synced folder '{}' for account '{}'", f, account_id),
                            },
                            "tool": tool_name
                        }),
                        Err(e) => serde_json::json!({
                            "success": false,
                            "error": format!("Failed to sync folder '{}': {}", f, e),
                            "tool": tool_name
                        }),
                    }
                }
                None => {
                    info!(
                        "MCP sync_emails: syncing all folders for account '{}'",
                        account_id
                    );
                    match sync_service.sync_all_folders(&account_id).await {
                        Ok(()) => serde_json::json!({
                            "success": true,
                            "data": {
                                "message": format!("Synced all folders for account '{}'", account_id),
                            },
                            "tool": tool_name
                        }),
                        Err(e) => serde_json::json!({
                            "success": false,
                            "error": format!("Failed to sync all folders: {}", e),
                            "tool": tool_name
                        }),
                    }
                }
            }
        }
        "export_folder_metadata" => {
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

            let folder = match params.get("folder").and_then(|v| v.as_str()) {
                Some(f) => f.to_string(),
                None => {
                    return serde_json::json!({
                        "success": false,
                        "error": "folder parameter is required",
                        "tool": tool_name
                    })
                }
            };

            let format = params.get("format").and_then(|v| v.as_str());
            let fields = params.get("fields").and_then(|v| v.as_str());
            let limit = params
                .get("limit")
                .and_then(|v| v.as_u64())
                .map(|v| v as usize);

            match state.cache_service.db_pool.as_ref() {
                Some(pool) => {
                    let exporter = crate::metadata_export::MetadataExporter::new(pool.clone());
                    match exporter
                        .export(&account_id, &folder, format, fields, limit)
                        .await
                    {
                        Ok(result) => serde_json::json!({
                            "success": true,
                            "data": {
                                "file_path": result.file_path,
                                "email_count": result.email_count,
                                "format": result.format,
                            },
                            "tool": tool_name
                        }),
                        Err(e) => serde_json::json!({
                            "success": false,
                            "error": format!("Metadata export failed: {}", e),
                            "tool": tool_name
                        }),
                    }
                }
                None => serde_json::json!({
                    "success": false,
                    "error": "Database not available",
                    "tool": tool_name
                }),
            }
        }
        "filter_emails_by_subject" => {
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

            let folder = match params.get("folder").and_then(|v| v.as_str()) {
                Some(f) => f.to_string(),
                None => {
                    return serde_json::json!({
                        "success": false,
                        "error": "folder parameter is required",
                        "tool": tool_name
                    })
                }
            };

            let patterns: Vec<String> =
                match params.get("subject_patterns").and_then(|v| v.as_array()) {
                    Some(arr) => arr
                        .iter()
                        .filter_map(|v| v.as_str().map(|s| s.to_string()))
                        .collect(),
                    None => {
                        return serde_json::json!({
                            "success": false,
                            "error": "subject_patterns parameter is required (array of strings)",
                            "tool": tool_name
                        })
                    }
                };

            let match_mode = params.get("match_mode").and_then(|v| v.as_str());
            let sender_filter = params.get("sender_filter").and_then(|v| v.as_str());
            let recipient_filter = params.get("recipient_filter").and_then(|v| v.as_str());
            let date_after = params.get("date_after").and_then(|v| v.as_str());
            let date_before = params.get("date_before").and_then(|v| v.as_str());
            let max_results = params
                .get("max_results")
                .and_then(|v| v.as_u64())
                .map(|v| v as usize);

            match state.cache_service.db_pool.as_ref() {
                Some(pool) => {
                    let filter = crate::filter_emails::SubjectFilter::new(pool.clone());
                    match filter
                        .filter(
                            &account_id,
                            &folder,
                            &patterns,
                            match_mode,
                            sender_filter,
                            recipient_filter,
                            date_after,
                            date_before,
                            max_results,
                        )
                        .await
                    {
                        Ok(result) => serde_json::json!({
                            "success": true,
                            "data": {
                                "account": result.account,
                                "folder": result.folder,
                                "patterns_used": result.patterns_used,
                                "match_mode": result.match_mode,
                                "total_matched": result.total_matched,
                                "results": result.results,
                            },
                            "tool": tool_name
                        }),
                        Err(e) => serde_json::json!({
                            "success": false,
                            "error": format!("Subject filter failed: {}", e),
                            "tool": tool_name
                        }),
                    }
                }
                None => serde_json::json!({
                    "success": false,
                    "error": "Database not available",
                    "tool": tool_name
                }),
            }
        }
        "batch_get_synopsis" => {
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

            let folder = match params.get("folder").and_then(|v| v.as_str()) {
                Some(f) => f.to_string(),
                None => {
                    return serde_json::json!({
                        "success": false,
                        "error": "folder parameter is required",
                        "tool": tool_name
                    })
                }
            };

            let uids: Vec<i64> = match params.get("uids").and_then(|v| v.as_array()) {
                Some(arr) => arr.iter().filter_map(|v| v.as_i64()).collect(),
                None => {
                    return serde_json::json!({
                        "success": false,
                        "error": "uids parameter is required (array of integers)",
                        "tool": tool_name
                    })
                }
            };

            let max_chars = params
                .get("max_chars_per_synopsis")
                .and_then(|v| v.as_u64())
                .map(|v| v as usize);

            match state.cache_service.db_pool.as_ref() {
                Some(pool) => {
                    let processor =
                        crate::batch_synopsis::BatchSynopsisProcessor::new(pool.clone());
                    match processor
                        .process(&account_id, &folder, &uids, max_chars)
                        .await
                    {
                        Ok(result) => serde_json::json!({
                            "success": true,
                            "data": {
                                "account": result.account,
                                "folder": result.folder,
                                "requested": result.requested,
                                "returned": result.returned,
                                "synopses": result.synopses,
                                "errors": result.errors,
                            },
                            "tool": tool_name
                        }),
                        Err(e) => serde_json::json!({
                            "success": false,
                            "error": format!("Batch synopsis failed: {}", e),
                            "tool": tool_name
                        }),
                    }
                }
                None => serde_json::json!({
                    "success": false,
                    "error": "Database not available",
                    "tool": tool_name
                }),
            }
        }
        "export_evidence" => {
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

            let folder = params.get("folder").and_then(|v| v.as_str());
            let search_query = params.get("search_query").and_then(|v| v.as_str());
            let output_path = params.get("output_path").and_then(|v| v.as_str());

            match state.cache_service.db_pool.as_ref() {
                Some(pool) => {
                    let exporter = crate::evidence_export::EvidenceExporter::new(
                        state.cache_service.clone(),
                        pool.clone(),
                    );
                    match exporter
                        .export(&account_id, folder, search_query, output_path)
                        .await
                    {
                        Ok(result) => serde_json::json!({
                            "success": true,
                            "data": {
                                "export_path": result.export_path,
                                "email_count": result.email_count,
                                "attachment_count": result.attachment_count,
                            },
                            "tool": tool_name
                        }),
                        Err(e) => serde_json::json!({
                            "success": false,
                            "error": format!("Export failed: {}", e),
                            "tool": tool_name
                        }),
                    }
                }
                None => serde_json::json!({
                    "success": false,
                    "error": "Database not available",
                    "tool": tool_name
                }),
            }
        }
        _ => {
            // For other tools not yet implemented
            serde_json::json!({
                "success": false,
                "message": format!("Tool '{}' execution not yet implemented", tool_name),
                "tool": tool_name
            })
        }
    };

    result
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
