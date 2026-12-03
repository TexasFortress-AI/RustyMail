// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! OpenAPI schemas: errors, folders, emails and search.

use super::*;

/// Error, folder, email and search schemas.
pub(super) fn mail_schemas() -> Value {
    json!({
        "ErrorResponse": {
            "type": "object",
            "required": ["code", "message", "timestamp"],
            "properties": {
                "code": {
                    "type": "string",
                    "description": "Error code for programmatic handling"
                },
                "message": {
                    "type": "string",
                    "description": "Human-readable error message"
                },
                "details": {
                    "$ref": "#/components/schemas/ErrorDetails"
                },
                "request_id": {
                    "type": "string",
                    "description": "Request ID for tracing"
                },
                "timestamp": {
                    "type": "string",
                    "format": "date-time"
                }
            }
        },
        "ErrorDetails": {
            "type": "object",
            "properties": {
                "validation_errors": {
                    "type": "array",
                    "items": {
                        "$ref": "#/components/schemas/ValidationError"
                    }
                },
                "suggestions": {
                    "type": "array",
                    "items": {
                        "type": "string"
                    }
                },
                "help_links": {
                    "type": "array",
                    "items": {
                        "type": "string"
                    }
                }
            }
        },
        "ValidationError": {
            "type": "object",
            "properties": {
                "field": {
                    "type": "string"
                },
                "message": {
                    "type": "string"
                },
                "constraint": {
                    "type": "string"
                }
            }
        },
        "FolderListResponse": {
            "type": "object",
            "properties": {
                "folders": {
                    "type": "array",
                    "items": {
                        "$ref": "#/components/schemas/Folder"
                    }
                },
                "total": {
                    "type": "integer"
                }
            }
        },
        "Folder": {
            "type": "object",
            "properties": {
                "name": {
                    "type": "string"
                },
                "delimiter": {
                    "type": "string"
                },
                "attributes": {
                    "type": "array",
                    "items": {
                        "type": "string"
                    }
                }
            }
        },
        "FolderResponse": {
            "type": "object",
            "properties": {
                "name": {
                    "type": "string"
                },
                "delimiter": {
                    "type": "string"
                },
                "attributes": {
                    "type": "array",
                    "items": {
                        "type": "string"
                    }
                }
            }
        },
        "CreateFolderRequest": {
            "type": "object",
            "required": ["name"],
            "properties": {
                "name": {
                    "type": "string",
                    "minLength": 1,
                    "maxLength": 255
                },
                "parent": {
                    "type": "string"
                }
            }
        },
        "UpdateFolderRequest": {
            "type": "object",
            "properties": {
                "name": {
                    "type": "string",
                    "minLength": 1,
                    "maxLength": 255
                }
            }
        },
        "EmailListResponse": {
            "type": "object",
            "properties": {
                "emails": {
                    "type": "array",
                    "items": {
                        "$ref": "#/components/schemas/Email"
                    }
                },
                "total": {
                    "type": "integer"
                },
                "pagination": {
                    "$ref": "#/components/schemas/PaginationInfo"
                }
            }
        },
        "Email": {
            "type": "object",
            "properties": {
                "uid": {
                    "type": "integer",
                    "format": "int32"
                },
                "subject": {
                    "type": "string"
                },
                "from": {
                    "type": "string"
                },
                "to": {
                    "type": "array",
                    "items": {
                        "type": "string"
                    }
                },
                "date": {
                    "type": "string",
                    "format": "date-time"
                },
                "flags": {
                    "type": "array",
                    "items": {
                        "type": "string"
                    }
                },
                "size": {
                    "type": "integer"
                }
            }
        },
        "EmailResponse": {
            "type": "object",
            "properties": {
                "uid": {
                    "type": "integer"
                },
                "headers": {
                    "$ref": "#/components/schemas/EmailHeaders"
                },
                "body": {
                    "type": "string"
                },
                "attachments": {
                    "type": "array",
                    "items": {
                        "$ref": "#/components/schemas/EmailAttachment"
                    }
                },
                "flags": {
                    "type": "array",
                    "items": {
                        "type": "string"
                    }
                }
            }
        },
        "EmailHeaders": {
            "type": "object",
            "properties": {
                "subject": {
                    "type": "string"
                },
                "from": {
                    "type": "string"
                },
                "to": {
                    "type": "array",
                    "items": {
                        "type": "string"
                    }
                },
                "cc": {
                    "type": "array",
                    "items": {
                        "type": "string"
                    }
                },
                "date": {
                    "type": "string",
                    "format": "date-time"
                },
                "message_id": {
                    "type": "string"
                }
            }
        },
        "EmailAttachment": {
            "type": "object",
            "properties": {
                "filename": {
                    "type": "string"
                },
                "mime_type": {
                    "type": "string"
                },
                "size": {
                    "type": "integer"
                }
            }
        },
        "CreateEmailRequest": {
            "type": "object",
            "required": ["content"],
            "properties": {
                "content": {
                    "type": "string",
                    "description": "Base64 encoded email content"
                },
                "flags": {
                    "type": "array",
                    "items": {
                        "type": "string"
                    }
                }
            }
        },
        "UpdateEmailRequest": {
            "type": "object",
            "properties": {
                "operation": {
                    "type": "string",
                    "enum": ["add", "remove", "set"]
                },
                "flags": {
                    "type": "array",
                    "items": {
                        "type": "string"
                    }
                }
            }
        },
        "MoveEmailRequest": {
            "type": "object",
            "required": ["to_folder"],
            "properties": {
                "to_folder": {
                    "type": "string"
                }
            }
        },
        "SearchRequest": {
            "type": "object",
            "required": ["query"],
            "properties": {
                "query": {
                    "type": "string",
                    "description": "IMAP search query"
                },
                "folder": {
                    "type": "string"
                },
                "limit": {
                    "type": "integer",
                    "default": 50
                },
                "offset": {
                    "type": "integer",
                    "default": 0
                }
            }
        }
    })
}
