// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Cached-mail tools: listings, lookups, counts, stats, search, accounts.

/// Tool descriptions in MCP (JSON-RPC) format.
pub(super) fn jsonrpc() -> Vec<serde_json::Value> {
    vec![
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
            "description": "Search the dashboard mail index for word prefixes across subject, sender, recipients, body and attachment names. Returns individual messages.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "folder": {
                        "type": "string",
                        "description": "Folder name (default: INBOX, empty string for all folders of this account)"
                    },
                    "query": {
                        "type": "string",
                        "description": "Search words (match all) or a question (match any key term)"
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
    ]
}

/// Tool descriptions in the dashboard's format.
pub(super) fn dashboard() -> Vec<serde_json::Value> {
    vec![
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
            "description": "Search the dashboard mail index for word prefixes across subject, sender, recipients, body and attachment names. Returns individual messages.",
            "parameters": {
                "folder": "Folder name (default: INBOX, empty string for all folders of this account)",
                "query": "Search words (match all) or a question (match any key term)",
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
    ]
}
