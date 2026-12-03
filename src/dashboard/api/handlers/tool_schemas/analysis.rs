// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Sync, synopses, threads, and address and domain analysis.

/// Tool descriptions in MCP (JSON-RPC) format.
pub(super) fn jsonrpc() -> Vec<serde_json::Value> {
    vec![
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
    ]
}

/// Tool descriptions in the dashboard's format.
pub(super) fn dashboard() -> Vec<serde_json::Value> {
    vec![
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
    ]
}
