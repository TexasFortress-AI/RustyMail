// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Descriptions of the high-level discovery (read-only) tools.

use super::*;

/// Discovery/Browsing Tools (6 read-only).
pub(super) fn discovery_tools() -> Vec<Value> {
    vec![
        json!({
            "name": "list_accounts",
            "description": "List all configured email accounts",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "required": []
            }
        }),
        json!({
            "name": "list_folders_hierarchical",
            "description": "List folders with hierarchical structure for an account",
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
        json!({
            "name": "list_cached_emails",
            "description": "List emails in a folder with pagination",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "folder": {
                        "type": "string",
                        "description": "Folder name (e.g., INBOX)"
                    },
                    "limit": {
                        "type": "integer",
                        "description": "Maximum number of emails to return (default: 50)"
                    },
                    "offset": {
                        "type": "integer",
                        "description": "Number of emails to skip (default: 0)"
                    },
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["account_id"]
            }
        }),
        json!({
            "name": "get_email_by_uid",
            "description": "Get full email content by UID",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "uid": {
                        "type": "integer",
                        "description": "Email UID"
                    },
                    "folder": {
                        "type": "string",
                        "description": "Folder containing the email (e.g., INBOX)"
                    },
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["uid", "account_id"]
            }
        }),
        json!({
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
                        "description": "Maximum results (default: 20)"
                    },
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["query", "account_id"]
            }
        }),
        json!({
            "name": "get_folder_stats",
            "description": "Get statistics for a folder (total emails, unread count, etc.)",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "folder": {
                        "type": "string",
                        "description": "Folder name (e.g., INBOX)"
                    },
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["folder", "account_id"]
            }
        }),
    ]
}

/// Enhanced Discovery Tools (6 read-only, cache-side).
pub(super) fn enhanced_discovery_tools() -> Vec<Value> {
    vec![
        json!({
            "name": "get_email_synopsis",
            "description": "Get a concise synopsis of an email (subject + first sentences) without returning full body",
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
        json!({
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
        json!({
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
        json!({
            "name": "list_emails_by_flag",
            "description": "Filter cached emails by IMAP flags (Seen, Flagged, Answered, etc.). Use unread_only for quick unread filter.",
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
                        "description": "Optional. Emails must NOT have these flags (e.g., ['Seen'] for unread)",
                        "items": { "type": "string" }
                    },
                    "unread_only": {
                        "type": "boolean",
                        "description": "Optional. Shorthand for flags_exclude=['Seen']"
                    },
                    "limit": {
                        "type": "integer",
                        "description": "Optional. Max results (default: 50)"
                    }
                },
                "required": ["account_id"]
            }
        }),
        json!({
            "name": "get_address_report",
            "description": "Get aggregated report of unique email addresses and domains for an account (top senders, domain breakdown)",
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
        json!({
            "name": "sync_emails",
            "description": "Trigger email sync from IMAP server into the local cache. Can sync a specific folder or all folders.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account"
                    },
                    "folder": {
                        "type": "string",
                        "description": "Optional. Specific folder to sync. If omitted, syncs all folders."
                    }
                },
                "required": ["account_id"]
            }
        }),
    ]
}
