// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Folder tools: list, hierarchy, create, delete, rename.

/// Tool descriptions in MCP (JSON-RPC) format.
pub(super) fn jsonrpc() -> Vec<serde_json::Value> {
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
    ]
}

/// Tool descriptions in the dashboard's format.
pub(super) fn dashboard() -> Vec<serde_json::Value> {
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
    ]
}
