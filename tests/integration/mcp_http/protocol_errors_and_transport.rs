// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! MCP over HTTP: JSON-RPC errors, origin and Accept checks, sessions, SSE, concurrency and batches.

use super::*;

#[tokio::test]
#[serial]
async fn test_mcp_error_handling_invalid_method() {
    setup_test_env();
    let test_name = "invalid_method";
    println!("=== Testing MCP Error Handling - Invalid Method ===");

    // Create test dashboard state
    let dashboard_state = create_test_dashboard_state(test_name).await;

    let request = json!({
        "jsonrpc": "2.0",
        "id": 6,
        "method": "nonexistent/method",
        "params": {}
    });

    // Set up test app
    let app = test::init_service(
        App::new()
            .app_data(dashboard_state.clone())
            .configure(rustymail::api::mcp_http::configure_mcp_routes),
    )
    .await;

    // Send request
    let api_key = get_test_api_key();
    let req = test::TestRequest::post()
        .uri("/mcp")
        .insert_header(("X-Api-Key", api_key.as_str()))
        .set_json(&request)
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(
        resp.status().is_success(),
        "Response should be 200 OK (errors in JSON-RPC body)"
    );

    // Verify error response structure
    let body: serde_json::Value = test::read_body_json(resp).await;
    assert_eq!(body["jsonrpc"], "2.0", "Response should be JSON-RPC 2.0");
    assert_eq!(body["id"], 6, "Response ID should match request ID");
    assert!(
        body["error"].is_object(),
        "Response should contain error object"
    );
    assert!(
        body["result"].is_null(),
        "Response should not have result field"
    );

    // Verify error details
    let error = &body["error"];
    assert_eq!(
        error["code"], -32601,
        "Error code should be -32601 (Method not found)"
    );
    assert!(error["message"].is_string(), "Error should have message");
    let message = error["message"].as_str().unwrap();
    assert!(
        message.contains("Method not found"),
        "Error message should mention 'Method not found'"
    );
    assert!(
        message.contains("nonexistent/method"),
        "Error message should include method name"
    );

    println!("✓ Invalid method returns JSON-RPC error");
    println!("✓ Error code -32601 (Method not found)");
    println!("✓ Error message includes method name: {}", message);

    cleanup_test_db(test_name);
}

use actix_web::http::{header, StatusCode};

async fn post_mcp(
    app: &impl actix_web::dev::Service<
        actix_http::Request,
        Response = actix_web::dev::ServiceResponse<actix_web::body::BoxBody>,
        Error = actix_web::Error,
    >,
    payload: serde_json::Value,
) -> (StatusCode, serde_json::Value) {
    let api_key = get_test_api_key();
    let req = test::TestRequest::post()
        .uri("/mcp")
        .insert_header(("X-Api-Key", api_key.as_str()))
        .set_json(&payload)
        .to_request();
    let resp = test::call_service(app, req).await;
    let status = resp.status();
    let body: serde_json::Value = test::read_body_json(resp).await;
    (status, body)
}

#[tokio::test]
#[serial]
async fn test_mcp_error_handling_invalid_tool_name() {
    setup_test_env();
    let test_name = "invalid_tool_name";
    let dashboard_state = create_test_dashboard_state(test_name).await;
    let app = test::init_service(
        App::new()
            .app_data(dashboard_state.clone())
            .configure(rustymail::api::mcp_http::configure_mcp_routes),
    )
    .await;

    let (status, body) = post_mcp(
        &app,
        json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "tools/call",
            "params": {
                "name": "nonexistent_tool",
                "arguments": {}
            }
        }),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["id"], 7);
    assert_eq!(body["result"]["isError"], true, "body={body}");
    let msg = body["result"]["content"][0]["text"]
        .as_str()
        .expect("error content text");
    assert!(
        msg.contains("nonexistent_tool"),
        "error message should name the unknown tool, got: {msg}"
    );
    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn test_mcp_error_handling_missing_required_params() {
    setup_test_env();
    let test_name = "missing_required_params";
    let dashboard_state = create_test_dashboard_state(test_name).await;
    let app = test::init_service(
        App::new()
            .app_data(dashboard_state.clone())
            .configure(rustymail::api::mcp_http::configure_mcp_routes),
    )
    .await;

    let (status, body) = post_mcp(
        &app,
        json!({
            "jsonrpc": "2.0",
            "id": 8,
            "method": "tools/call",
            "params": {
                "name": "fetch_emails_with_mime",
                "arguments": {}
            }
        }),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["id"], 8);
    assert_eq!(body["result"]["isError"], true, "body={body}");
    let msg = body["result"]["content"][0]["text"]
        .as_str()
        .expect("error content text");
    assert!(
        msg.contains("folder"),
        "expected missing 'folder' parameter error, got: {msg}"
    );
    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn test_mcp_origin_validation() {
    setup_test_env();
    let test_name = "mcp_origin_validation";
    let dashboard_state = create_test_dashboard_state(test_name).await;
    let app = test::init_service(
        App::new()
            .app_data(dashboard_state.clone())
            .configure(rustymail::api::mcp_http::configure_mcp_routes),
    )
    .await;
    let api_key = get_test_api_key();
    let payload = json!({"jsonrpc": "2.0", "id": 9, "method": "initialize", "params": {}});

    for origin in ["http://localhost:9439", "http://127.0.0.1:9439"] {
        let req = test::TestRequest::post()
            .uri("/mcp")
            .insert_header(("X-Api-Key", api_key.as_str()))
            .insert_header((header::ORIGIN, origin))
            .set_json(&payload)
            .to_request();
        let resp = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::OK, "origin {origin} allowed");
    }

    let evil_req = test::TestRequest::post()
        .uri("/mcp")
        .insert_header(("X-Api-Key", api_key.as_str()))
        .insert_header((header::ORIGIN, "http://evil.example.com"))
        .set_json(&payload)
        .to_request();
    let evil_resp = test::call_service(&app, evil_req).await;
    assert_eq!(evil_resp.status(), StatusCode::FORBIDDEN);
    let evil_body: serde_json::Value = test::read_body_json(evil_resp).await;
    assert_eq!(evil_body["error"]["code"], -32600);

    let no_origin_req = test::TestRequest::post()
        .uri("/mcp")
        .insert_header(("X-Api-Key", api_key.as_str()))
        .set_json(&payload)
        .to_request();
    let no_origin_resp = test::call_service(&app, no_origin_req).await;
    assert_eq!(no_origin_resp.status(), StatusCode::OK);
    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn test_mcp_accept_header_handling() {
    setup_test_env();
    let test_name = "mcp_accept_header";
    let dashboard_state = create_test_dashboard_state(test_name).await;
    let app = test::init_service(
        App::new()
            .app_data(dashboard_state.clone())
            .configure(rustymail::api::mcp_http::configure_mcp_routes),
    )
    .await;
    let api_key = get_test_api_key();
    let payload = json!({"jsonrpc": "2.0", "id": 10, "method": "initialize", "params": {}});

    // JSON response
    let json_req = test::TestRequest::post()
        .uri("/mcp")
        .insert_header(("X-Api-Key", api_key.as_str()))
        .insert_header((header::ACCEPT, "application/json"))
        .set_json(&payload)
        .to_request();
    let json_resp = test::call_service(&app, json_req).await;
    assert_eq!(json_resp.status(), StatusCode::OK);
    let ct = json_resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(ct.contains("application/json"), "ct={ct}");

    // SSE response
    let sse_req = test::TestRequest::post()
        .uri("/mcp")
        .insert_header(("X-Api-Key", api_key.as_str()))
        .insert_header((header::ACCEPT, "text/event-stream"))
        .set_json(&payload)
        .to_request();
    let sse_resp = test::call_service(&app, sse_req).await;
    assert_eq!(sse_resp.status(), StatusCode::OK);
    let sse_ct = sse_resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(sse_ct.contains("text/event-stream"), "sse_ct={sse_ct}");
    let raw = String::from_utf8(test::read_body(sse_resp).await.to_vec()).unwrap();
    assert!(
        raw.starts_with("data: ") && raw.ends_with("\n\n"),
        "raw={raw}"
    );
    let parsed: serde_json::Value =
        serde_json::from_str(raw.trim_start_matches("data: ").trim()).expect("valid JSON in SSE");
    assert_eq!(parsed["id"], 10);

    // GET without text/event-stream returns 405 with Allow: POST
    let bad_get = test::TestRequest::get()
        .uri("/mcp")
        .insert_header(("X-Api-Key", api_key.as_str()))
        .insert_header((header::ACCEPT, "application/json"))
        .to_request();
    let bad_get_resp = test::call_service(&app, bad_get).await;
    assert_eq!(bad_get_resp.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(
        bad_get_resp
            .headers()
            .get(header::ALLOW)
            .and_then(|v| v.to_str().ok()),
        Some("POST")
    );
    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn test_mcp_jsonrpc_batch_requests() {
    setup_test_env();
    let test_name = "mcp_jsonrpc_batch";
    let dashboard_state = create_test_dashboard_state(test_name).await;
    let app = test::init_service(
        App::new()
            .app_data(dashboard_state.clone())
            .configure(rustymail::api::mcp_http::configure_mcp_routes),
    )
    .await;

    let (status, body) = post_mcp(
        &app,
        json!([
            {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}},
            {"jsonrpc": "2.0", "method": "notifications/initialized"},
            {"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}}
        ]),
    )
    .await;

    assert_eq!(status, StatusCode::OK, "body={body}");
    let items = body.as_array().expect("batch response must be JSON array");
    assert_eq!(items.len(), 2, "notification omitted from batch: {items:?}");
    assert_eq!(items[0]["id"], 1);
    assert_eq!(items[0]["result"]["serverInfo"]["name"], "rustymail-mcp");
    assert_eq!(items[1]["id"], 2);
    assert!(items[1]["result"]["tools"].is_array());
    cleanup_test_db(test_name);
}
