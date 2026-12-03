// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! OpenAPI documentation using a declarative approach
//!
//! This module provides OpenAPI/Swagger documentation for the REST API
//! without requiring extensive modifications to existing code.

use actix_web::{web, HttpResponse};
use serde_json::{json, Value};

mod paths_folders;
mod paths_search_keys;
mod schemas_api_keys;
mod schemas_mail;

/// One JSON object holding the entries of all `parts`, in order.
fn merged(parts: Vec<Value>) -> Value {
    let mut all = serde_json::Map::new();
    for part in parts {
        if let Value::Object(entries) = part {
            all.extend(entries);
        }
    }
    Value::Object(all)
}

/// Generate the OpenAPI specification in JSON format
pub fn generate_openapi_spec() -> serde_json::Value {
    // Build server URL from environment variables
    let host = std::env::var("REST_HOST").unwrap_or_else(|_| "localhost".to_string());
    let port = std::env::var("REST_PORT").unwrap_or_else(|_| "9437".to_string());
    let local_server_url = format!("http://{}:{}", host, port);

    json!({
        "openapi": "3.0.3",
        "info": {
            "title": "RustyMail API",
            "description": "Modern IMAP client REST API with comprehensive email management capabilities",
            "version": "1.0.0",
            "contact": {
                "name": "RustyMail Team",
                "email": "support@rustymail.example.com"
            },
            "license": {
                "name": "MIT",
                "url": "https://opensource.org/licenses/MIT"
            }
        },
        "servers": [
            {
                "url": local_server_url,
                "description": "Local development server"
            },
            {
                "url": "https://api.rustymail.example.com",
                "description": "Production server"
            }
        ],
        "security": [
            {
                "ApiKeyAuth": []
            }
        ],
        "tags": [
            {
                "name": "folders",
                "description": "Folder management operations"
            },
            {
                "name": "emails",
                "description": "Email operations"
            },
            {
                "name": "search",
                "description": "Email search functionality"
            },
            {
                "name": "api-keys",
                "description": "API key management"
            }
        ],
        "paths": merged(vec![paths_folders::folder_paths(), paths_search_keys::search_and_key_paths()]),
        "components": {
            "securitySchemes": {
                "ApiKeyAuth": {
                    "type": "apiKey",
                    "in": "header",
                    "name": "X-API-Key"
                }
            },
            "schemas": merged(vec![schemas_mail::mail_schemas(), schemas_api_keys::api_key_schemas()])
        }
    })
}

/// Handler to serve the OpenAPI JSON specification
pub async fn serve_openapi_spec() -> Result<HttpResponse, actix_web::Error> {
    Ok(HttpResponse::Ok()
        .content_type("application/json")
        .json(generate_openapi_spec()))
}

/// Configure OpenAPI documentation endpoints
pub fn configure_openapi(cfg: &mut web::ServiceConfig) {
    cfg.route("/api-docs/openapi.json", web::get().to(serve_openapi_spec));

    // Serve Swagger UI HTML
    cfg.route("/swagger-ui", web::get().to(serve_swagger_ui));
}

/// Serve Swagger UI HTML page
async fn serve_swagger_ui() -> Result<HttpResponse, actix_web::Error> {
    let html = r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <title>RustyMail API Documentation</title>
    <link rel="stylesheet" type="text/css" href="https://cdn.jsdelivr.net/npm/swagger-ui-dist@5/swagger-ui.css" />
    <style>
        html { box-sizing: border-box; overflow: -moz-scrollbars-vertical; overflow-y: scroll; }
        *, *:before, *:after { box-sizing: inherit; }
        body { margin:0; background: #fafafa; }
    </style>
</head>
<body>
    <div id="swagger-ui"></div>
    <script src="https://cdn.jsdelivr.net/npm/swagger-ui-dist@5/swagger-ui-bundle.js"></script>
    <script src="https://cdn.jsdelivr.net/npm/swagger-ui-dist@5/swagger-ui-standalone-preset.js"></script>
    <script>
        window.onload = function() {
            window.ui = SwaggerUIBundle({
                url: "/api-docs/openapi.json",
                dom_id: '#swagger-ui',
                deepLinking: true,
                presets: [
                    SwaggerUIBundle.presets.apis,
                    SwaggerUIStandalonePreset
                ],
                plugins: [
                    SwaggerUIBundle.plugins.DownloadUrl
                ],
                layout: "StandaloneLayout"
            });
        };
    </script>
</body>
</html>"#;

    Ok(HttpResponse::Ok()
        .content_type("text/html; charset=utf-8")
        .body(html))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_openapi_spec_structure() {
        let spec = generate_openapi_spec();

        // Verify it's an object
        assert!(spec.is_object());

        // Verify required fields
        assert_eq!(spec["openapi"], "3.0.3");
        assert_eq!(spec["info"]["title"], "RustyMail API");
        assert_eq!(spec["info"]["version"], "1.0.0");

        // Verify paths exist
        assert!(spec["paths"].is_object());
        assert!(spec["paths"]["/api/v1/folders"].is_object());

        // Verify components
        assert!(spec["components"].is_object());
        assert!(spec["components"]["schemas"].is_object());
        assert!(spec["components"]["securitySchemes"].is_object());
    }

    #[test]
    fn test_error_schema() {
        let spec = generate_openapi_spec();
        let error_schema = &spec["components"]["schemas"]["ErrorResponse"];

        assert!(error_schema.is_object());
        assert_eq!(error_schema["type"], "object");
        assert!(error_schema["required"].is_array());
        assert!(error_schema["properties"]["code"].is_object());
    }
}
