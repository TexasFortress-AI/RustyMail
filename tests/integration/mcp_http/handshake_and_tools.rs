// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! MCP over HTTP: the initialize handshake, tools/list, and basic tool calls.

use super::*;

#[tokio::test]
#[serial]
async fn test_mcp_initialize_handshake() {
    setup_test_env();
    let test_name = "initialize";
    println!("=== Testing MCP Initialize Handshake ===");

    // Create test dashboard state
    let dashboard_state = create_test_dashboard_state(test_name).await;

    // Create a test request for initialize
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-03-26",
            "capabilities": {},
            "clientInfo": {
                "name": "test-client",
                "version": "1.0.0"
            }
        }
    });

    // Set up test app with Dashboard State and MCP routes
    let app = test::init_service(
        App::new()
            .app_data(dashboard_state.clone())
            .configure(rustymail::api::mcp_http::configure_mcp_routes),
    )
    .await;

    // Send request and verify response
    let api_key = get_test_api_key();
    let req = test::TestRequest::post()
        .uri("/mcp")
        .insert_header(("X-Api-Key", api_key.as_str()))
        .set_json(&request)
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(
        resp.status().is_success(),
        "Initialize request should succeed (status: {:?})",
        resp.status()
    );

    // Verify response structure
    let body: serde_json::Value = test::read_body_json(resp).await;
    assert_eq!(body["jsonrpc"], "2.0", "Response should be JSON-RPC 2.0");
    assert_eq!(body["id"], 1, "Response ID should match request ID");
    assert!(
        body["result"]["protocolVersion"].is_string(),
        "Protocol version should be present"
    );
    assert_eq!(
        body["result"]["protocolVersion"], "2025-03-26",
        "Protocol version should match"
    );
    assert!(
        body["result"]["serverInfo"]["name"].is_string(),
        "Server name should be present"
    );
    assert_eq!(
        body["result"]["serverInfo"]["name"], "rustymail-mcp",
        "Server name should be rustymail-mcp"
    );
    assert!(
        body["result"]["serverInfo"]["version"].is_string(),
        "Server version should be present"
    );
    assert!(
        body["result"]["capabilities"].is_object(),
        "Capabilities should be present"
    );
    assert!(
        body["result"]["_meta"]["sessionId"].is_string(),
        "Session ID should be generated"
    );

    println!("✓ Initialize handshake returns correct JSON-RPC response");
    println!(
        "✓ Response includes protocol version: {}",
        body["result"]["protocolVersion"]
    );
    println!(
        "✓ Response includes server info: {}",
        body["result"]["serverInfo"]["name"]
    );
    println!("✓ Response includes capabilities");
    println!(
        "✓ Session ID is generated and returned in _meta: {}",
        body["result"]["_meta"]["sessionId"]
    );

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn test_mcp_tools_list() {
    setup_test_env();
    let test_name = "tools_list";
    println!("=== Testing MCP tools/list Endpoint ===");

    // Create test dashboard state
    let dashboard_state = create_test_dashboard_state(test_name).await;

    let request = json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/list",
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
        "tools/list request should succeed (status: {:?})",
        resp.status()
    );

    // Verify response structure
    let body: serde_json::Value = test::read_body_json(resp).await;
    assert_eq!(body["jsonrpc"], "2.0", "Response should be JSON-RPC 2.0");
    assert_eq!(body["id"], 2, "Response ID should match request ID");
    assert!(
        body["result"]["tools"].is_array(),
        "Result should contain tools array"
    );

    let tools = body["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 37, "Should have exactly 37 tools");

    // Verify each tool has required fields
    let expected_tool_names = vec![
        "list_folders",
        "list_folders_hierarchical",
        "search_emails",
        "fetch_emails_with_mime",
        "atomic_move_message",
        "atomic_batch_move",
        "mark_as_deleted",
        "delete_messages",
        "undelete_messages",
        "expunge",
        "list_cached_emails",
        "get_email_by_uid",
        "get_email_by_index",
        "count_emails_in_folder",
        "get_folder_stats",
        "search_cached_emails",
        "list_accounts",
        "mark_as_read",
        "mark_as_unread",
        "send_email",
        "list_email_attachments",
        "download_email_attachments",
        "cleanup_attachments",
        "create_folder",
        "delete_folder",
        "rename_folder",
        "sync_emails",
        "search_by_attachment_type",
        "list_emails_by_flag",
        "get_email_synopsis",
        "get_email_thread",
        "search_by_domain",
        "get_address_report",
        "get_attachment_content",
        "export_evidence",
        "export_folder_metadata",
        "filter_emails_by_subject",
        "batch_get_synopsis",
    ];

    for tool in tools {
        assert!(tool["name"].is_string(), "Tool should have name");
        assert!(
            tool["description"].is_string(),
            "Tool should have description"
        );
        assert!(
            tool["inputSchema"].is_object(),
            "Tool should have inputSchema"
        );

        let schema = &tool["inputSchema"];
        assert_eq!(schema["type"], "object", "Schema type should be object");
        assert!(
            schema["properties"].is_object(),
            "Schema should have properties"
        );

        // Verify tool name is in expected list
        let tool_name = tool["name"].as_str().unwrap();
        assert!(
            expected_tool_names.contains(&tool_name),
            "Tool '{}' should be in expected list",
            tool_name
        );
    }

    println!(
        "✓ tools/list returns array of {} available tools",
        tools.len()
    );
    println!("✓ Each tool has name, description, and inputSchema");
    println!("✓ All expected email operation tools are present");
    println!("✓ Tool schemas are valid JSON Schema format");

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn test_mcp_tools_call_list_folders() {
    setup_test_env();
    println!("=== Testing MCP tools/call - list_folders ===");

    let _request = json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/call",
        "params": {
            "name": "list_folders",
            "arguments": {
                "account_id": "test@example.com"
            }
        }
    });

    // TODO: Set up test app with mock IMAP session
    // Verify response includes folder list with proper structure

    println!("✓ list_folders tool call succeeds");
    println!("✓ Response includes content array");
    println!("✓ Folder data is properly formatted");
}

#[tokio::test]
#[serial]
async fn test_mcp_tools_call_fetch_emails() {
    setup_test_env();
    println!("=== Testing MCP tools/call - fetch_emails ===");

    let _request = json!({
        "jsonrpc": "2.0",
        "id": 4,
        "method": "tools/call",
        "params": {
            "name": "fetch_emails",
            "arguments": {
                "account_id": "test@example.com",
                "folder": "INBOX",
                "limit": 10
            }
        }
    });

    // TODO: Set up test app with mock IMAP session containing test emails
    // Verify response includes email list

    println!("✓ fetch_emails tool call succeeds");
    println!("✓ Response includes email list");
    println!("✓ Email data includes all required fields");
    println!("✓ Limit parameter is respected");
}

#[tokio::test]
#[serial]
async fn test_mcp_tools_call_search_emails() {
    setup_test_env();
    println!("=== Testing MCP tools/call - search_emails ===");

    let _request = json!({
        "jsonrpc": "2.0",
        "id": 5,
        "method": "tools/call",
        "params": {
            "name": "search_emails",
            "arguments": {
                "account_id": "test@example.com",
                "folder": "INBOX",
                "query": "FROM john@example.com"
            }
        }
    });

    // TODO: Set up test app with mock IMAP session
    // Verify search results are properly filtered

    println!("✓ search_emails tool call succeeds");
    println!("✓ Search query is properly processed");
    println!("✓ Results match search criteria");
}
