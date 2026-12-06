// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! POST /mcp: authenticating and answering JSON-RPC requests (initialize, tools/list, tools/call).

use super::*;

/// Handle MCP request and generate JSON-RPC response
/// Returns None for notifications (requests without id), Some(Value) for requests
async fn handle_mcp_request(
    request: Value,
    state: web::Data<DashboardState>,
    variant: &str,
) -> Option<Value> {
    let method = request.get("method").and_then(|m| m.as_str()).unwrap_or("");

    let params = request.get("params").cloned().unwrap_or(json!({}));
    let request_id = request.get("id").cloned();

    // Check if this is a notification (no id field)
    // Notifications should not receive responses per JSON-RPC 2.0 spec
    let is_notification = request_id.is_none();

    // Handle notifications - return None (no response) per JSON-RPC 2.0 spec
    if is_notification {
        match method {
            "notifications/initialized" => {
                debug!("Received notifications/initialized - no response per spec");
                return None;
            }
            _ => {
                debug!(
                    "Received unknown notification: {} - no response per spec",
                    method
                );
                return None;
            }
        }
    }

    // Handle requests - return Some(response)
    let response = match method {
        "initialize" => {
            // Generate session ID for this client
            let session_id = Uuid::new_v4().to_string();

            json!({
                "jsonrpc": "2.0",
                "id": request_id,
                "result": {
                    "protocolVersion": "2025-03-26",
                    "capabilities": {
                        "tools": {}
                    },
                    "serverInfo": {
                        "name": "rustymail-mcp",
                        "version": "1.0.0"
                    },
                    "_meta": {
                        "sessionId": session_id
                    }
                }
            })
        }
        "tools/list" => {
            let tools = if variant == "high-level" {
                crate::dashboard::api::high_level_tools::get_mcp_high_level_tools_jsonrpc_format()
            } else {
                crate::dashboard::api::handlers::get_mcp_tools_jsonrpc_format()
            };

            json!({
                "jsonrpc": "2.0",
                "id": request_id,
                "result": {
                    "tools": tools
                }
            })
        }
        "tools/call" => {
            let tool_name = params.get("name").and_then(|n| n.as_str()).unwrap_or("");
            let tool_params = params.get("arguments").cloned().unwrap_or(json!({}));
            if tool_name == "get_workflow_status" {
                let job_id = tool_params.get("jobId").and_then(|id| id.as_str());
                let response = if let Some(job_id) = job_id {
                    if let Some(job) = state.jobs.get(job_id) {
                        json!({
                            "jsonrpc": "2.0",
                            "id": request_id,
                            "result": {
                                "content": [{
                                    "type": "text",
                                    "text": serde_json::to_string(job.value()).unwrap_or_default()
                                }]
                            }
                        })
                    } else {
                        json!({
                            "jsonrpc": "2.0",
                            "id": request_id,
                            "error": {
                                "code": -32603,
                                "message": format!("Job not found: {}", job_id)
                            }
                        })
                    }
                } else {
                    json!({
                        "jsonrpc": "2.0",
                        "id": request_id,
                        "error": {
                            "code": -32602,
                            "message": "Missing required parameter: jobId"
                        }
                    })
                };
                return Some(response);
            }

            // process_email_instructions is handled by execute_high_level_tool
            // which manages its own background job. Just delegate to it directly.
            if tool_name == "process_email_instructions" {
                let result = crate::dashboard::api::high_level_tools::execute_high_level_tool(
                    state.as_ref(),
                    "process_email_instructions",
                    tool_params.clone(),
                )
                .await;

                let response = json!({
                    "jsonrpc": "2.0",
                    "id": request_id,
                    "result": {
                        "content": [{
                            "type": "text",
                            "text": serde_json::to_string(&result).unwrap_or_else(|_| "{}".to_string())
                        }]
                    }
                });
                return Some(response);
            }

            // Call the appropriate tool execution logic based on variant
            let result = if variant == "high-level" {
                crate::dashboard::api::high_level_tools::execute_high_level_tool(
                    state.as_ref(),
                    tool_name,
                    tool_params,
                )
                .await
            } else {
                crate::dashboard::api::handlers::execute_mcp_tool_inner(
                    state.as_ref(),
                    tool_name,
                    tool_params,
                )
                .await
            };

            // Format result for MCP protocol
            match result.get("success").and_then(|v| v.as_bool()) {
                Some(true) => {
                    // Success - format data as MCP content
                    let data = result.get("data").cloned().unwrap_or(json!(null));
                    let data_str =
                        serde_json::to_string(&data).unwrap_or_else(|_| "null".to_string());

                    json!({
                        "jsonrpc": "2.0",
                        "id": request_id,
                        "result": {
                            "content": [{
                                "type": "text",
                                "text": data_str
                            }]
                        }
                    })
                }
                Some(false) | None => {
                    // Tool-level error: return as MCP content with isError flag
                    // so the LLM sees the message instead of a protocol error
                    let error_msg = result
                        .get("error")
                        .or_else(|| result.get("message"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("Tool execution failed");

                    json!({
                        "jsonrpc": "2.0",
                        "id": request_id,
                        "result": {
                            "content": [{
                                "type": "text",
                                "text": error_msg.to_string()
                            }],
                            "isError": true
                        }
                    })
                }
            }
        }
        _ => {
            json!({
                "jsonrpc": "2.0",
                "id": request_id,
                "error": {
                    "code": -32601,
                    "message": format!("Method not found: {}", method)
                }
            })
        }
    };

    Some(response)
}

/// POST handler for MCP endpoint
/// Handles JSON-RPC requests and returns responses
pub async fn mcp_post_handler(
    req: HttpRequest,
    query: web::Query<McpQuery>,
    body: web::Json<Value>,
    state: web::Data<DashboardState>,
) -> Result<HttpResponse, ActixError> {
    let variant = &query.variant;
    info!("MCP POST request received (variant: {})", variant);

    // Validate Origin header for security
    if !validate_origin(&req) {
        return Ok(HttpResponse::Forbidden().json(json!({
            "jsonrpc": "2.0",
            "error": {
                "code": -32600,
                "message": "Invalid origin"
            }
        })));
    }

    // Validate API key for authentication
    if let Err(error_response) = validate_api_key(&req) {
        return Ok(HttpResponse::Unauthorized()
            .insert_header(("WWW-Authenticate", "Bearer realm=\"MCP API\""))
            .json(error_response));
    }

    // Check Accept header
    let accept_header = req
        .headers()
        .get(ACCEPT)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("application/json");

    debug!("Accept header: {}", accept_header);

    // Extract session ID if present
    let session_id = req
        .headers()
        .get("Mcp-Session-Id")
        .and_then(|h| h.to_str().ok())
        .map(|s| s.to_string());

    if let Some(ref sid) = session_id {
        debug!("Request with session ID: {}", sid);

        // Update session activity
        let mut sessions = SSE_SESSIONS.write().await;
        if let Some(session) = sessions.get_mut(sid) {
            session.update_activity();
        }
    }

    // Process JSON-RPC single or batch request (JSON-RPC 2.0 Section 6)
    let request = body.into_inner();
    let response = if let Value::Array(items) = request {
        if items.is_empty() {
            json!({
                "jsonrpc": "2.0",
                "id": null,
                "error": {
                    "code": -32600,
                    "message": "Invalid Request: empty batch"
                }
            })
        } else {
            let mut responses = Vec::with_capacity(items.len());
            for item in items {
                if let Some(resp) = handle_mcp_request(item, state.clone(), variant).await {
                    responses.push(resp);
                }
            }
            if responses.is_empty() {
                return Ok(HttpResponse::NoContent().finish());
            }
            Value::Array(responses)
        }
    } else {
        match handle_mcp_request(request, state, variant).await {
            Some(r) => r,
            None => return Ok(HttpResponse::NoContent().finish()),
        }
    };

    // Check if this is an initialize response with session ID
    let mut response_builder = HttpResponse::Ok();

    if let Some(meta) = response.get("result").and_then(|r| r.get("_meta")) {
        if let Some(session_id) = meta.get("sessionId").and_then(|s| s.as_str()) {
            response_builder.insert_header(("Mcp-Session-Id", session_id));
        }
    }

    // Return response based on Accept header
    if accept_header.contains("text/event-stream") {
        // Client wants SSE format
        let response_json = serde_json::to_string(&response)
            .unwrap_or_else(|e| format!(r#"{{"error":"serialization failed: {}"}}"#, e));
        let sse_data = format!("data: {}\n\n", response_json);
        Ok(response_builder
            .content_type("text/event-stream")
            .insert_header(("Cache-Control", "no-cache"))
            .body(sse_data))
    } else {
        // Client wants JSON format
        Ok(response_builder
            .content_type("application/json")
            .json(response))
    }
}
