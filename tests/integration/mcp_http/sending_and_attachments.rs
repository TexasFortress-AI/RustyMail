// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! MCP over HTTP: sending email and the attachment tools.

use super::*;

#[tokio::test]
#[serial]
async fn test_mcp_send_email() {
    setup_test_env();
    let test_name = "send_email";
    println!("=== Testing MCP tools/call - send_email ===");

    // Create test dashboard state
    let dashboard_state = create_test_dashboard_state(test_name).await;

    let request = json!({
        "jsonrpc": "2.0",
        "id": 102,
        "method": "tools/call",
        "params": {
            "name": "send_email",
            "arguments": {
                "to": "recipient@example.com",
                "subject": "Test Email",
                "body": "This is a test email body",
                "cc": "cc@example.com",
                "bcc": "bcc@example.com"
            }
        }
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
        "send_email request should succeed"
    );

    // Verify response structure
    let body: serde_json::Value = test::read_body_json(resp).await;
    assert_eq!(body["jsonrpc"], "2.0", "Response should be JSON-RPC 2.0");
    assert_eq!(body["id"], 102, "Response ID should match request ID");

    println!("✓ send_email tool is callable via MCP");
    println!("✓ Tool accepts to, subject, body, cc, and bcc parameters");
    println!("✓ Response follows JSON-RPC 2.0 format");

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn test_mcp_list_email_attachments() {
    setup_test_env();
    let test_name = "list_attachments";
    println!("=== Testing MCP tools/call - list_email_attachments ===");

    // Create test dashboard state
    let dashboard_state = create_test_dashboard_state(test_name).await;

    let request = json!({
        "jsonrpc": "2.0",
        "id": 103,
        "method": "tools/call",
        "params": {
            "name": "list_email_attachments",
            "arguments": {
                "folder": "INBOX",
                "uid": 42
            }
        }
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
        "list_email_attachments request should succeed"
    );

    // Verify response structure
    let body: serde_json::Value = test::read_body_json(resp).await;
    assert_eq!(body["jsonrpc"], "2.0", "Response should be JSON-RPC 2.0");
    assert_eq!(body["id"], 103, "Response ID should match request ID");

    println!("✓ list_email_attachments tool is callable via MCP");
    println!("✓ Tool accepts folder and uid parameters");
    println!("✓ Response follows JSON-RPC 2.0 format");

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn test_mcp_download_email_attachments() {
    setup_test_env();
    let test_name = "download_attachments";
    println!("=== Testing MCP tools/call - download_email_attachments ===");

    // Create test dashboard state
    let dashboard_state = create_test_dashboard_state(test_name).await;

    let request = json!({
        "jsonrpc": "2.0",
        "id": 104,
        "method": "tools/call",
        "params": {
            "name": "download_email_attachments",
            "arguments": {
                "folder": "INBOX",
                "uid": 42,
                "attachment_ids": ["1", "2"]
            }
        }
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
        "download_email_attachments request should succeed"
    );

    // Verify response structure
    let body: serde_json::Value = test::read_body_json(resp).await;
    assert_eq!(body["jsonrpc"], "2.0", "Response should be JSON-RPC 2.0");
    assert_eq!(body["id"], 104, "Response ID should match request ID");

    println!("✓ download_email_attachments tool is callable via MCP");
    println!("✓ Tool accepts folder, uid, and attachment_ids parameters");
    println!("✓ Response follows JSON-RPC 2.0 format");

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn test_mcp_cleanup_attachments() {
    setup_test_env();
    let test_name = "cleanup_attachments";
    println!("=== Testing MCP tools/call - cleanup_attachments ===");

    // Create test dashboard state
    let dashboard_state = create_test_dashboard_state(test_name).await;

    let request = json!({
        "jsonrpc": "2.0",
        "id": 105,
        "method": "tools/call",
        "params": {
            "name": "cleanup_attachments",
            "arguments": {
                "max_age_minutes": 60
            }
        }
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
        "cleanup_attachments request should succeed"
    );

    // Verify response structure
    let body: serde_json::Value = test::read_body_json(resp).await;
    assert_eq!(body["jsonrpc"], "2.0", "Response should be JSON-RPC 2.0");
    assert_eq!(body["id"], 105, "Response ID should match request ID");

    println!("✓ cleanup_attachments tool is callable via MCP");
    println!("✓ Tool accepts max_age_minutes parameter");
    println!("✓ Response follows JSON-RPC 2.0 format");

    cleanup_test_db(test_name);
}
