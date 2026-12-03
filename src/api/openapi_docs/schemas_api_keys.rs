// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! OpenAPI schemas: API keys, IMAP credentials and pagination.

use super::*;

/// API-key, credential and pagination schemas.
pub(super) fn api_key_schemas() -> Value {
    json!({
        "CreateApiKeyRequest": {
            "type": "object",
            "required": ["name", "email", "imap_credentials"],
            "properties": {
                "name": {
                    "type": "string"
                },
                "email": {
                    "type": "string",
                    "format": "email"
                },
                "imap_credentials": {
                    "$ref": "#/components/schemas/ImapCredentials"
                },
                "scopes": {
                    "type": "array",
                    "items": {
                        "type": "string",
                        "enum": ["ReadEmail", "WriteEmail", "ManageFolders", "Dashboard", "Admin"]
                    }
                }
            }
        },
        "ImapCredentials": {
            "type": "object",
            "required": ["username", "password", "server", "port"],
            "properties": {
                "username": {
                    "type": "string"
                },
                "password": {
                    "type": "string",
                    "format": "password"
                },
                "server": {
                    "type": "string"
                },
                "port": {
                    "type": "integer",
                    "default": 993
                }
            }
        },
        "ApiKeyInfo": {
            "type": "object",
            "properties": {
                "name": {
                    "type": "string"
                },
                "email": {
                    "type": "string"
                },
                "created_at": {
                    "type": "string",
                    "format": "date-time"
                },
                "last_used": {
                    "type": "string",
                    "format": "date-time"
                },
                "scopes": {
                    "type": "array",
                    "items": {
                        "type": "string"
                    }
                },
                "is_active": {
                    "type": "boolean"
                }
            }
        },
        "ApiKeyListResponse": {
            "type": "object",
            "properties": {
                "keys": {
                    "type": "array",
                    "items": {
                        "$ref": "#/components/schemas/ApiKeyInfo"
                    }
                },
                "total": {
                    "type": "integer"
                }
            }
        },
        "PaginationInfo": {
            "type": "object",
            "properties": {
                "total": {
                    "type": "integer"
                },
                "limit": {
                    "type": "integer"
                },
                "offset": {
                    "type": "integer"
                },
                "has_more": {
                    "type": "boolean"
                }
            }
        }
    })
}
