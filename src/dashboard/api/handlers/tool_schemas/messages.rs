// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Message tools: fetch, move, delete and restore, expunge, read state.

/// Tool descriptions in MCP (JSON-RPC) format.
pub(super) fn jsonrpc() -> Vec<serde_json::Value> {
    vec![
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
    ]
}

/// Tool descriptions in the dashboard's format (read state comes later in that list).
pub(super) fn dashboard() -> Vec<serde_json::Value> {
    vec![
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
    ]
}

/// Read and unread, in the dashboard's format.
pub(super) fn dashboard_read_state() -> Vec<serde_json::Value> {
    vec![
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
    ]
}
