// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! OpenAPI paths: folders and the emails in them.

use super::*;

/// The folder and email routes.
pub(super) fn folder_paths() -> Value {
    json!({
        "/api/v1/folders": {
            "get": {
                "tags": ["folders"],
                "summary": "List all folders",
                "description": "Retrieve a list of all IMAP folders",
                "operationId": "listFolders",
                "security": [{"ApiKeyAuth": []}],
                "responses": {
                    "200": {
                        "description": "List of folders",
                        "content": {
                            "application/json": {
                                "schema": {
                                    "$ref": "#/components/schemas/FolderListResponse"
                                }
                            }
                        }
                    },
                    "401": {
                        "description": "Unauthorized",
                        "content": {
                            "application/json": {
                                "schema": {
                                    "$ref": "#/components/schemas/ErrorResponse"
                                }
                            }
                        }
                    }
                }
            },
            "post": {
                "tags": ["folders"],
                "summary": "Create a new folder",
                "operationId": "createFolder",
                "security": [{"ApiKeyAuth": []}],
                "requestBody": {
                    "required": true,
                    "content": {
                        "application/json": {
                            "schema": {
                                "$ref": "#/components/schemas/CreateFolderRequest"
                            }
                        }
                    }
                },
                "responses": {
                    "201": {
                        "description": "Folder created successfully"
                    },
                    "400": {
                        "description": "Bad request",
                        "content": {
                            "application/json": {
                                "schema": {
                                    "$ref": "#/components/schemas/ErrorResponse"
                                }
                            }
                        }
                    }
                }
            }
        },
        "/api/v1/folders/{folder_name}": {
            "get": {
                "tags": ["folders"],
                "summary": "Get folder details",
                "operationId": "getFolder",
                "security": [{"ApiKeyAuth": []}],
                "parameters": [
                    {
                        "name": "folder_name",
                        "in": "path",
                        "required": true,
                        "schema": {
                            "type": "string"
                        },
                        "description": "Name of the folder"
                    }
                ],
                "responses": {
                    "200": {
                        "description": "Folder details",
                        "content": {
                            "application/json": {
                                "schema": {
                                    "$ref": "#/components/schemas/FolderResponse"
                                }
                            }
                        }
                    },
                    "404": {
                        "description": "Folder not found",
                        "content": {
                            "application/json": {
                                "schema": {
                                    "$ref": "#/components/schemas/ErrorResponse"
                                }
                            }
                        }
                    }
                }
            },
            "put": {
                "tags": ["folders"],
                "summary": "Rename a folder",
                "operationId": "renameFolder",
                "security": [{"ApiKeyAuth": []}],
                "parameters": [
                    {
                        "name": "folder_name",
                        "in": "path",
                        "required": true,
                        "schema": {
                            "type": "string"
                        }
                    }
                ],
                "requestBody": {
                    "required": true,
                    "content": {
                        "application/json": {
                            "schema": {
                                "$ref": "#/components/schemas/UpdateFolderRequest"
                            }
                        }
                    }
                },
                "responses": {
                    "200": {
                        "description": "Folder renamed successfully"
                    }
                }
            },
            "delete": {
                "tags": ["folders"],
                "summary": "Delete a folder",
                "operationId": "deleteFolder",
                "security": [{"ApiKeyAuth": []}],
                "parameters": [
                    {
                        "name": "folder_name",
                        "in": "path",
                        "required": true,
                        "schema": {
                            "type": "string"
                        }
                    }
                ],
                "responses": {
                    "204": {
                        "description": "Folder deleted successfully"
                    }
                }
            }
        },
        "/api/v1/folders/{folder_name}/emails": {
            "get": {
                "tags": ["emails"],
                "summary": "List emails in folder",
                "operationId": "listEmails",
                "security": [{"ApiKeyAuth": []}],
                "parameters": [
                    {
                        "name": "folder_name",
                        "in": "path",
                        "required": true,
                        "schema": {
                            "type": "string"
                        }
                    },
                    {
                        "name": "limit",
                        "in": "query",
                        "schema": {
                            "type": "integer",
                            "default": 50,
                            "minimum": 1,
                            "maximum": 100
                        }
                    },
                    {
                        "name": "offset",
                        "in": "query",
                        "schema": {
                            "type": "integer",
                            "default": 0,
                            "minimum": 0
                        }
                    }
                ],
                "responses": {
                    "200": {
                        "description": "List of emails",
                        "content": {
                            "application/json": {
                                "schema": {
                                    "$ref": "#/components/schemas/EmailListResponse"
                                }
                            }
                        }
                    }
                }
            },
            "post": {
                "tags": ["emails"],
                "summary": "Create/upload new email",
                "operationId": "createEmail",
                "security": [{"ApiKeyAuth": []}],
                "parameters": [
                    {
                        "name": "folder_name",
                        "in": "path",
                        "required": true,
                        "schema": {
                            "type": "string"
                        }
                    }
                ],
                "requestBody": {
                    "required": true,
                    "content": {
                        "application/json": {
                            "schema": {
                                "$ref": "#/components/schemas/CreateEmailRequest"
                            }
                        }
                    }
                },
                "responses": {
                    "201": {
                        "description": "Email created successfully"
                    }
                }
            }
        },
        "/api/v1/folders/{folder_name}/emails/{uid}": {
            "get": {
                "tags": ["emails"],
                "summary": "Get email by UID",
                "operationId": "getEmail",
                "security": [{"ApiKeyAuth": []}],
                "parameters": [
                    {
                        "name": "folder_name",
                        "in": "path",
                        "required": true,
                        "schema": {
                            "type": "string"
                        }
                    },
                    {
                        "name": "uid",
                        "in": "path",
                        "required": true,
                        "schema": {
                            "type": "integer",
                            "format": "int32"
                        }
                    }
                ],
                "responses": {
                    "200": {
                        "description": "Email details",
                        "content": {
                            "application/json": {
                                "schema": {
                                    "$ref": "#/components/schemas/EmailResponse"
                                }
                            }
                        }
                    }
                }
            },
            "patch": {
                "tags": ["emails"],
                "summary": "Update email flags",
                "operationId": "updateEmailFlags",
                "security": [{"ApiKeyAuth": []}],
                "parameters": [
                    {
                        "name": "folder_name",
                        "in": "path",
                        "required": true,
                        "schema": {
                            "type": "string"
                        }
                    },
                    {
                        "name": "uid",
                        "in": "path",
                        "required": true,
                        "schema": {
                            "type": "integer"
                        }
                    }
                ],
                "requestBody": {
                    "required": true,
                    "content": {
                        "application/json": {
                            "schema": {
                                "$ref": "#/components/schemas/UpdateEmailRequest"
                            }
                        }
                    }
                },
                "responses": {
                    "200": {
                        "description": "Flags updated successfully"
                    }
                }
            },
            "delete": {
                "tags": ["emails"],
                "summary": "Delete email",
                "operationId": "deleteEmail",
                "security": [{"ApiKeyAuth": []}],
                "parameters": [
                    {
                        "name": "folder_name",
                        "in": "path",
                        "required": true,
                        "schema": {
                            "type": "string"
                        }
                    },
                    {
                        "name": "uid",
                        "in": "path",
                        "required": true,
                        "schema": {
                            "type": "integer"
                        }
                    }
                ],
                "responses": {
                    "204": {
                        "description": "Email deleted successfully"
                    }
                }
            }
        },
        "/api/v1/folders/{folder_name}/emails/{uid}/move": {
            "post": {
                "tags": ["emails"],
                "summary": "Move email to another folder",
                "operationId": "moveEmail",
                "security": [{"ApiKeyAuth": []}],
                "parameters": [
                    {
                        "name": "folder_name",
                        "in": "path",
                        "required": true,
                        "schema": {
                            "type": "string"
                        }
                    },
                    {
                        "name": "uid",
                        "in": "path",
                        "required": true,
                        "schema": {
                            "type": "integer"
                        }
                    }
                ],
                "requestBody": {
                    "required": true,
                    "content": {
                        "application/json": {
                            "schema": {
                                "$ref": "#/components/schemas/MoveEmailRequest"
                            }
                        }
                    }
                },
                "responses": {
                    "200": {
                        "description": "Email moved successfully"
                    }
                }
            }
        }
    })
}
