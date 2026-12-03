// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Descriptions of the high-level action, configuration and job tools.

use super::*;

/// Agentic/Action Tools (3).
pub(super) fn action_tools() -> Vec<Value> {
    vec![
        json!({
            "name": "process_email_instructions",
            "description": "Answer questions about email and prepare work, from natural language instructions. The AI agent can read, search and draft (drafts are saved, never sent). It cannot send, move, delete, flag or rename mail: it reports what it would do, for the owner to do.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "instruction": {
                        "type": "string",
                        "description": "Natural language instruction describing the email task to perform (e.g., 'Move all unread emails from John to Archive folder')"
                    },
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["instruction", "account_id"]
            }
        }),
        json!({
            "name": "draft_reply",
            "description": "Generate a draft reply to an existing email using AI",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "email_uid": {
                        "type": "integer",
                        "description": "UID of the email to reply to"
                    },
                    "folder": {
                        "type": "string",
                        "description": "Folder containing the email (e.g., INBOX)"
                    },
                    "instruction": {
                        "type": "string",
                        "description": "Optional instructions for the reply (e.g., 'polite decline', 'confirm meeting')"
                    },
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["email_uid", "folder", "account_id"]
            }
        }),
        json!({
            "name": "draft_email",
            "description": "Generate a draft email from scratch using AI",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "to": {
                        "type": "string",
                        "description": "Recipient email address"
                    },
                    "subject": {
                        "type": "string",
                        "description": "Email subject"
                    },
                    "context": {
                        "type": "string",
                        "description": "Context or instructions for the email content"
                    },
                    "account_id": {
                        "type": "string",
                        "description": "REQUIRED. Email address of the account (e.g., user@example.com)"
                    }
                },
                "required": ["to", "subject", "context", "account_id"]
            }
        }),
    ]
}

/// Configuration Tools (3).
pub(super) fn configuration_tools() -> Vec<Value> {
    vec![
        json!({
            "name": "get_model_configurations",
            "description": "Get current AI model configurations for tool-calling and drafting",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "required": []
            }
        }),
        json!({
            "name": "set_tool_calling_model",
            "description": "Configure the AI model used for processing email instructions and tool routing",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "provider": {
                        "type": "string",
                        "description": "Provider name (e.g., 'ollama', 'openai', 'anthropic')"
                    },
                    "model_name": {
                        "type": "string",
                        "description": "Model name (e.g., 'hf.co/unsloth/GLM-4.7-Flash-GGUF:q8_0', 'gpt-4')"
                    },
                    "base_url": {
                        "type": "string",
                        "description": "Optional base URL for the provider API (e.g., 'http://localhost:11434' for Ollama)"
                    },
                    "api_key": {
                        "type": "string",
                        "description": "Optional API key for commercial providers"
                    }
                },
                "required": ["provider", "model_name"]
            }
        }),
        json!({
            "name": "set_drafting_model",
            "description": "Configure the AI model used for drafting emails",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "provider": {
                        "type": "string",
                        "description": "Provider name (e.g., 'ollama', 'openai', 'anthropic')"
                    },
                    "model_name": {
                        "type": "string",
                        "description": "Model name (e.g., 'gemma3:27b-it-q8_0', 'gpt-4')"
                    },
                    "base_url": {
                        "type": "string",
                        "description": "Optional base URL for the provider API (e.g., 'http://localhost:11434' for Ollama)"
                    },
                    "api_key": {
                        "type": "string",
                        "description": "Optional API key for commercial providers"
                    }
                },
                "required": ["provider", "model_name"]
            }
        }),
    ]
}

/// Job Management Tools (3).
pub(super) fn job_tools() -> Vec<Value> {
    vec![
        json!({
            "name": "list_jobs",
            "description": "List all background jobs with their current status. Use this to discover job IDs for polling.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "status_filter": {
                        "type": "string",
                        "description": "Optional filter: 'running', 'completed', or 'failed'"
                    }
                },
                "required": []
            }
        }),
        json!({
            "name": "get_job_status",
            "description": "Get the status of a specific background job by ID",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "job_id": {
                        "type": "string",
                        "description": "The ID of the job to check"
                    }
                },
                "required": ["job_id"]
            }
        }),
        json!({
            "name": "cancel_job",
            "description": "Cancel a running background job and return its last status",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "job_id": {
                        "type": "string",
                        "description": "The ID of the job to cancel"
                    }
                },
                "required": ["job_id"]
            }
        }),
    ]
}
