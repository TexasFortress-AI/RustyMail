// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! OpenAPI paths: search and API keys.

use super::*;

/// The search and API-key routes.
pub(super) fn search_and_key_paths() -> Value {
    json!({
        "/api/v1/search": {
            "post": {
                "tags": ["search"],
                "summary": "Search emails",
                "description": "Search emails using IMAP search criteria",
                "operationId": "searchEmails",
                "security": [{"ApiKeyAuth": []}],
                "requestBody": {
                    "required": true,
                    "content": {
                        "application/json": {
                            "schema": {
                                "$ref": "#/components/schemas/SearchRequest"
                            }
                        }
                    }
                },
                "responses": {
                    "200": {
                        "description": "Search results",
                        "content": {
                            "application/json": {
                                "schema": {
                                    "$ref": "#/components/schemas/EmailListResponse"
                                }
                            }
                        }
                    }
                }
            }
        },
        "/api/v1/api-keys": {
            "get": {
                "tags": ["api-keys"],
                "summary": "List API keys",
                "operationId": "listApiKeys",
                "security": [{"ApiKeyAuth": ["admin"]}],
                "responses": {
                    "200": {
                        "description": "List of API keys",
                        "content": {
                            "application/json": {
                                "schema": {
                                    "$ref": "#/components/schemas/ApiKeyListResponse"
                                }
                            }
                        }
                    }
                }
            },
            "post": {
                "tags": ["api-keys"],
                "summary": "Create new API key",
                "operationId": "createApiKey",
                "security": [{"ApiKeyAuth": ["admin"]}],
                "requestBody": {
                    "required": true,
                    "content": {
                        "application/json": {
                            "schema": {
                                "$ref": "#/components/schemas/CreateApiKeyRequest"
                            }
                        }
                    }
                },
                "responses": {
                    "201": {
                        "description": "API key created",
                        "content": {
                            "application/json": {
                                "schema": {
                                    "type": "object",
                                    "properties": {
                                        "key": {
                                            "type": "string",
                                            "description": "The generated API key"
                                        },
                                        "message": {
                                            "type": "string"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        },
        "/api/v1/api-keys/info": {
            "get": {
                "tags": ["api-keys"],
                "summary": "Get current API key info",
                "operationId": "getApiKeyInfo",
                "security": [{"ApiKeyAuth": []}],
                "responses": {
                    "200": {
                        "description": "API key information",
                        "content": {
                            "application/json": {
                                "schema": {
                                    "$ref": "#/components/schemas/ApiKeyInfo"
                                }
                            }
                        }
                    }
                }
            }
        },
        "/api/v1/api-keys/{key}": {
            "delete": {
                "tags": ["api-keys"],
                "summary": "Revoke API key",
                "operationId": "revokeApiKey",
                "security": [{"ApiKeyAuth": ["admin"]}],
                "parameters": [
                    {
                        "name": "key",
                        "in": "path",
                        "required": true,
                        "schema": {
                            "type": "string"
                        }
                    }
                ],
                "responses": {
                    "204": {
                        "description": "API key revoked"
                    }
                }
            }
        }
    })
}
