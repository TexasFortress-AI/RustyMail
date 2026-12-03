// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Finding and exporting mail: flags, attachment types, evidence, subjects, batch synopses.

/// Tool descriptions in MCP (JSON-RPC) format.
pub(super) fn jsonrpc() -> Vec<serde_json::Value> {
    vec![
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

/// Tool descriptions in the dashboard's format.
pub(super) fn dashboard() -> Vec<serde_json::Value> {
    vec![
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
}
