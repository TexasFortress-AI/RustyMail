// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Security tests: the MCP endpoint's Origin checks.

use super::*;

// ============================================================================
// Origin Validation Tests (for Task 23)
// ============================================================================

/// Test that MCP accepts localhost origin (with valid API key)
#[tokio::test]
#[serial]
async fn test_mcp_origin_localhost_accepted() {
    setup_test_env();
    std::env::set_var("RUSTYMAIL_API_KEY", "test-key-for-origin-tests");
    println!("=== SECURITY TEST: MCP Origin - Localhost Accepted ===");

    let dashboard_state = create_test_dashboard_state("origin_localhost").await;

    let app = test::init_service(
        App::new()
            .app_data(dashboard_state.clone())
            .configure(rustymail::api::mcp_http::configure_mcp_routes),
    )
    .await;

    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {}
    });

    let req = test::TestRequest::post()
        .uri("/mcp")
        .insert_header((header::CONTENT_TYPE, "application/json"))
        .insert_header((header::ORIGIN, "http://localhost:9439"))
        .insert_header(("X-Api-Key", "test-key-for-origin-tests"))
        .set_json(&request)
        .to_request();

    let resp = test::call_service(&app, req).await;

    // localhost should be accepted
    assert!(
        resp.status().is_success(),
        "localhost origin should be accepted"
    );
    println!("  localhost origin accepted");
}

/// Test that MCP accepts 127.0.0.1 origin (with valid API key)
#[tokio::test]
#[serial]
async fn test_mcp_origin_127_0_0_1_accepted() {
    setup_test_env();
    std::env::set_var("RUSTYMAIL_API_KEY", "test-key-for-origin-tests");
    println!("=== SECURITY TEST: MCP Origin - 127.0.0.1 Accepted ===");

    let dashboard_state = create_test_dashboard_state("origin_127").await;

    let app = test::init_service(
        App::new()
            .app_data(dashboard_state.clone())
            .configure(rustymail::api::mcp_http::configure_mcp_routes),
    )
    .await;

    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {}
    });

    let req = test::TestRequest::post()
        .uri("/mcp")
        .insert_header((header::CONTENT_TYPE, "application/json"))
        .insert_header((header::ORIGIN, "http://127.0.0.1:9439"))
        .insert_header(("X-Api-Key", "test-key-for-origin-tests"))
        .set_json(&request)
        .to_request();

    let resp = test::call_service(&app, req).await;

    assert!(
        resp.status().is_success(),
        "127.0.0.1 origin should be accepted"
    );
    println!("  127.0.0.1 origin accepted");
}

/// Test that substring bypass attacks are blocked
///
/// SECURITY TEST: Verifies that Task 23 fix correctly blocks origins that
/// contain "localhost" as a substring but are not exact matches.
/// "evil.localhost.com" should be rejected because it's not in ALLOWED_ORIGINS.
#[tokio::test]
#[serial]
async fn test_mcp_origin_substring_bypass_blocked() {
    setup_test_env();
    println!("=== SECURITY TEST: MCP Origin Substring Bypass Blocked ===");

    let dashboard_state = create_test_dashboard_state("origin_substring").await;

    let app = test::init_service(
        App::new()
            .app_data(dashboard_state.clone())
            .configure(rustymail::api::mcp_http::configure_mcp_routes),
    )
    .await;

    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {}
    });

    // Test with evil.localhost.com - contains "localhost" substring but should be blocked
    let req = test::TestRequest::post()
        .uri("/mcp")
        .insert_header((header::CONTENT_TYPE, "application/json"))
        .insert_header((header::ORIGIN, "https://evil.localhost.com"))
        .set_json(&request)
        .to_request();

    let resp = test::call_service(&app, req).await;

    // After Task 23 fix: This should return 403 Forbidden
    assert_eq!(
        resp.status(),
        StatusCode::FORBIDDEN,
        "evil.localhost.com should be BLOCKED - substring matching vulnerability fixed"
    );
    println!("  Substring bypass attack correctly blocked");
}

/// Test that requests without Origin header are currently allowed
///
/// BASELINE TEST: This documents behavior that may need to change.
/// Non-browser clients (CLI tools) don't send Origin headers - allowed with valid API key.
#[tokio::test]
#[serial]
async fn test_mcp_origin_missing_header_allowed_with_api_key() {
    setup_test_env();
    std::env::set_var("RUSTYMAIL_API_KEY", "test-key-for-origin-tests");
    println!("=== SECURITY TEST: MCP Missing Origin Header (With API Key) ===");

    let dashboard_state = create_test_dashboard_state("origin_missing").await;

    let app = test::init_service(
        App::new()
            .app_data(dashboard_state.clone())
            .configure(rustymail::api::mcp_http::configure_mcp_routes),
    )
    .await;

    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {}
    });

    // Request without Origin header but WITH valid API key
    let req = test::TestRequest::post()
        .uri("/mcp")
        .insert_header((header::CONTENT_TYPE, "application/json"))
        .insert_header(("X-Api-Key", "test-key-for-origin-tests"))
        // No Origin header - CLI clients don't send it
        .set_json(&request)
        .to_request();

    let resp = test::call_service(&app, req).await;

    // Allowed for CLI clients with valid API key
    assert!(
        resp.status().is_success(),
        "Requests without Origin should be accepted for CLI clients with valid API key"
    );
    println!("  Missing Origin header allowed for authenticated CLI clients");
}

/// Test that external origins are rejected
#[tokio::test]
#[serial]
async fn test_mcp_origin_external_rejected() {
    setup_test_env();
    println!("=== SECURITY TEST: MCP External Origin Rejection ===");

    let dashboard_state = create_test_dashboard_state("origin_external").await;

    let app = test::init_service(
        App::new()
            .app_data(dashboard_state.clone())
            .configure(rustymail::api::mcp_http::configure_mcp_routes),
    )
    .await;

    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {}
    });

    // Test with clearly external origin
    let req = test::TestRequest::post()
        .uri("/mcp")
        .insert_header((header::CONTENT_TYPE, "application/json"))
        .insert_header((header::ORIGIN, "https://attacker.example.com"))
        .set_json(&request)
        .to_request();

    let resp = test::call_service(&app, req).await;

    // External origins should be rejected
    assert_eq!(
        resp.status(),
        StatusCode::FORBIDDEN,
        "External origins should be rejected with 403"
    );
    println!("  External origin correctly rejected");
}
