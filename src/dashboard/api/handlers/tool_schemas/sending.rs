// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Sending mail and attachments.

/// Tool descriptions in MCP (JSON-RPC) format.
pub(super) fn jsonrpc() -> Vec<serde_json::Value> {
    vec![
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
    ]
}

/// Tool descriptions in the dashboard's format.
pub(super) fn dashboard() -> Vec<serde_json::Value> {
    vec![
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
    ]
}
