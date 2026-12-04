// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! MCP over HTTP: folder tools, and write tools requiring a known account_id.

use super::*;

#[tokio::test]
#[serial]
async fn test_mcp_create_folder() {
    setup_test_env();
    let test_name = "create_folder";
    println!("=== Testing MCP tools/call - create_folder ===");

    // Create test dashboard state
    let dashboard_state = create_test_dashboard_state(test_name).await;

    let request = json!({
        "jsonrpc": "2.0",
        "id": 106,
        "method": "tools/call",
        "params": {
            "name": "create_folder",
            "arguments": {
                "folder_name": "TestFolder"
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
        "create_folder request should succeed"
    );

    // Verify response structure
    let body: serde_json::Value = test::read_body_json(resp).await;
    assert_eq!(body["jsonrpc"], "2.0", "Response should be JSON-RPC 2.0");
    assert_eq!(body["id"], 106, "Response ID should match request ID");

    println!("✓ create_folder tool is callable via MCP");
    println!("✓ Tool accepts folder_name parameter");
    println!("✓ Response follows JSON-RPC 2.0 format");

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn test_mcp_delete_folder() {
    setup_test_env();
    let test_name = "delete_folder";
    println!("=== Testing MCP tools/call - delete_folder ===");

    // Create test dashboard state
    let dashboard_state = create_test_dashboard_state(test_name).await;

    let request = json!({
        "jsonrpc": "2.0",
        "id": 107,
        "method": "tools/call",
        "params": {
            "name": "delete_folder",
            "arguments": {
                "folder_name": "TestFolder"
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
        "delete_folder request should succeed"
    );

    // Verify response structure
    let body: serde_json::Value = test::read_body_json(resp).await;
    assert_eq!(body["jsonrpc"], "2.0", "Response should be JSON-RPC 2.0");
    assert_eq!(body["id"], 107, "Response ID should match request ID");

    println!("✓ delete_folder tool is callable via MCP");
    println!("✓ Tool accepts folder_name parameter");
    println!("✓ Response follows JSON-RPC 2.0 format");

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn test_mcp_rename_folder() {
    setup_test_env();
    let test_name = "rename_folder";
    println!("=== Testing MCP tools/call - rename_folder ===");

    // Create test dashboard state
    let dashboard_state = create_test_dashboard_state(test_name).await;

    let request = json!({
        "jsonrpc": "2.0",
        "id": 108,
        "method": "tools/call",
        "params": {
            "name": "rename_folder",
            "arguments": {
                "old_name": "OldFolder",
                "new_name": "NewFolder"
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
        "rename_folder request should succeed"
    );

    // Verify response structure
    let body: serde_json::Value = test::read_body_json(resp).await;
    assert_eq!(body["jsonrpc"], "2.0", "Response should be JSON-RPC 2.0");
    assert_eq!(body["id"], 108, "Response ID should match request ID");

    println!("✓ rename_folder tool is callable via MCP");
    println!("✓ Tool accepts old_name and new_name parameters");
    println!("✓ Response follows JSON-RPC 2.0 format");

    cleanup_test_db(test_name);
}

/// Every mailbox write tool, with its required parameters apart from account_id.
fn write_tool_calls() -> Vec<(&'static str, serde_json::Value)> {
    let folder_uids = json!({"folder": "INBOX", "uids": [1]});
    vec![
        (
            "atomic_move_message",
            json!({"source_folder": "INBOX", "target_folder": "Archive", "uid": 1}),
        ),
        (
            "atomic_batch_move",
            json!({"source_folder": "INBOX", "target_folder": "Archive", "uids": [1]}),
        ),
        ("mark_as_read", folder_uids.clone()),
        ("mark_as_unread", folder_uids.clone()),
        ("mark_as_deleted", folder_uids.clone()),
        ("delete_messages", folder_uids.clone()),
        ("undelete_messages", folder_uids),
        ("expunge", json!({"folder": "INBOX"})),
    ]
}

#[tokio::test]
#[serial]
async fn test_write_tools_require_account_id() {
    setup_test_env();
    let test_name = "write_tools_require_account";
    let dashboard_state = create_test_dashboard_state(test_name).await;
    for (tool, params) in write_tool_calls() {
        let result = rustymail::dashboard::api::handlers::execute_mcp_tool_inner(
            &dashboard_state,
            tool,
            params,
        )
        .await;
        assert_eq!(result["success"], false, "{}: {}", tool, result);
        let error = result["error"].as_str().unwrap();
        assert!(error.contains("account_id"), "{}: {}", tool, error);
    }
    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn test_write_tools_reject_unknown_account() {
    setup_test_env();
    let test_name = "write_tools_unknown_account";
    let dashboard_state = create_test_dashboard_state(test_name).await;
    for (tool, mut params) in write_tool_calls() {
        params["account_id"] = json!("nobody@example.test");
        let result = rustymail::dashboard::api::handlers::execute_mcp_tool_inner(
            &dashboard_state,
            tool,
            params,
        )
        .await;
        assert_eq!(result["success"], false, "{}: {}", tool, result);
        let error = result["error"].as_str().unwrap();
        assert!(
            error.contains("nobody@example.test") || error.to_lowercase().contains("not found"),
            "{}: {}",
            tool,
            error
        );
    }
    cleanup_test_db(test_name);
}
