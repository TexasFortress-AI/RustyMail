// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Security tests: path traversal and attachment containment; API-key authentication; no hardcoded credentials.

use super::*;

// ============================================================================
// Path Traversal Tests (for Task 27)
// ============================================================================

/// Test path sanitization removes traversal sequences
#[tokio::test]
async fn test_path_traversal_sanitization() {
    use rustymail::dashboard::services::attachment_storage::sanitize_message_id;

    println!("=== SECURITY TEST: Path Traversal Sanitization ===");

    // Test that dangerous characters are sanitized
    let dangerous_inputs = vec![
        ("../../../etc/passwd", "should not contain path separators"),
        (
            "..\\..\\windows\\system32",
            "should not contain backslashes",
        ),
        (
            "<script>alert(1)</script>",
            "should sanitize angle brackets",
        ),
        ("file:///etc/passwd", "should sanitize colons"),
    ];

    for (input, description) in dangerous_inputs {
        let sanitized = sanitize_message_id(input);
        assert!(!sanitized.contains('/'), "{}: {}", description, sanitized);
        assert!(!sanitized.contains('\\'), "{}: {}", description, sanitized);
        assert!(!sanitized.contains(':'), "{}: {}", description, sanitized);
        assert!(!sanitized.contains('<'), "{}: {}", description, sanitized);
        assert!(!sanitized.contains('>'), "{}: {}", description, sanitized);
        println!("  Input '{}' sanitized to '{}'", input, sanitized);
    }

    println!("  Path traversal characters correctly sanitized");
}

/// Test that attachment paths stay within storage directory
///
/// SECURITY TEST: Verifies path traversal prevention (Task 27 fix)
/// - Valid paths return Ok with sanitized path
/// - Path traversal attempts return Err and are rejected
#[tokio::test]
async fn test_attachment_path_containment() {
    use rustymail::dashboard::services::attachment_storage::get_attachment_path;

    println!("=== SECURITY TEST: Attachment Path Containment ===");

    // Test normal path construction - should succeed
    let path_result =
        get_attachment_path("user@example.com", "<msg123@example.com>", "document.pdf");
    assert!(path_result.is_ok(), "Valid filename should return Ok");

    let path = path_result.unwrap();

    // Path should be within attachments directory
    assert!(
        path.to_string_lossy().contains("attachments"),
        "Path should contain 'attachments'"
    );

    // Path components should be sanitized
    let path_str = path.to_string_lossy();
    assert!(!path_str.contains(".."), "Path should not contain ..");

    println!("  Normal path: {:?}", path);

    // Test with malicious filename - should FAIL (return Err)
    let malicious_result = get_attachment_path(
        "user@example.com",
        "<msg123@example.com>",
        "../../../etc/passwd",
    );

    // Path traversal attempts should now be rejected with an error
    assert!(
        malicious_result.is_err(),
        "Path traversal attempt should return Err, not a sanitized path"
    );
    println!("  Malicious filename correctly rejected with error");

    // Test backslash traversal (Windows-style)
    let backslash_result = get_attachment_path(
        "user@example.com",
        "<msg123@example.com>",
        "..\\..\\windows\\system32\\config",
    );
    assert!(
        backslash_result.is_err(),
        "Backslash path traversal should be rejected"
    );
    println!("  Backslash traversal correctly rejected");

    println!("  Path containment security verified");
}

/// Test symlink escape prevention: a symlink inside attachments storage pointing
/// outside the storage root must be rejected with `AttachmentError::PathTraversal`.
#[tokio::test]
#[serial]
async fn test_attachment_symlink_escape() {
    use rustymail::dashboard::services::attachment_storage::{
        get_attachment_path, sanitize_message_id, AttachmentError,
    };

    struct EnvGuard(Option<String>);
    impl Drop for EnvGuard {
        fn drop(&mut self) {
            match &self.0 {
                Some(prev) => std::env::set_var("ATTACHMENTS_STORAGE_PATH", prev),
                None => std::env::remove_var("ATTACHMENTS_STORAGE_PATH"),
            }
        }
    }

    let _guard = EnvGuard(std::env::var("ATTACHMENTS_STORAGE_PATH").ok());
    let temp_dir = TempDir::new().unwrap();
    let storage_root = temp_dir.path().join("attachments");
    let outside_secret = temp_dir.path().join("outside_secret.txt");
    fs::write(&outside_secret, b"top-secret").unwrap();

    let account = "user@example.com";
    let msg_id = "<symlink-msg@example.com>";
    let msg_dir = storage_root
        .join(sanitize_message_id(account))
        .join(sanitize_message_id(msg_id));
    fs::create_dir_all(&msg_dir).unwrap();

    std::env::set_var("ATTACHMENTS_STORAGE_PATH", &storage_root);

    // Legitimate file inside storage root is allowed
    let safe_file = msg_dir.join("safe.txt");
    fs::write(&safe_file, b"ok").unwrap();
    let ok_path = get_attachment_path(account, msg_id, "safe.txt")
        .expect("file inside storage root must be allowed");
    assert_eq!(
        fs::canonicalize(&ok_path).unwrap(),
        fs::canonicalize(&safe_file).unwrap()
    );

    #[cfg(unix)]
    {
        let link_path = msg_dir.join("escape.txt");
        std::os::unix::fs::symlink(&outside_secret, &link_path).unwrap();
        let err = get_attachment_path(account, msg_id, "escape.txt")
            .expect_err("symlink pointing outside storage root must be rejected");
        assert!(
            matches!(err, AttachmentError::PathTraversal),
            "expected PathTraversal for symlink escape, got {:?}",
            err
        );
    }
}

// ============================================================================
// API Key Authentication Tests (for Tasks 24, 25)
// ============================================================================

/// Test that MCP endpoints require API key authentication
///
/// SECURITY TEST: Verifies Task 25 fix - MCP endpoints must reject requests without valid API key
#[tokio::test]
#[serial]
async fn test_mcp_requires_api_key() {
    setup_test_env();
    // Set a test API key in environment
    std::env::set_var("RUSTYMAIL_API_KEY", "test-secure-key-for-mcp-auth");
    println!("=== SECURITY TEST: MCP API Key Requirement ===");

    let dashboard_state = create_test_dashboard_state("mcp_auth").await;

    let app = test::init_service(
        App::new()
            .app_data(dashboard_state.clone())
            .configure(rustymail::api::mcp_http::configure_mcp_routes),
    )
    .await;

    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/list",
        "params": {}
    });

    // Request WITHOUT API key - should be rejected
    let req = test::TestRequest::post()
        .uri("/mcp")
        .insert_header((header::CONTENT_TYPE, "application/json"))
        .insert_header((header::ORIGIN, "http://localhost:9439"))
        .set_json(&request)
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert_eq!(
        resp.status(),
        StatusCode::UNAUTHORIZED,
        "MCP endpoint should return 401 when no API key provided"
    );
    println!("  Request without API key correctly rejected with 401");

    // Request WITH valid API key - should succeed
    let req_with_key = test::TestRequest::post()
        .uri("/mcp")
        .insert_header((header::CONTENT_TYPE, "application/json"))
        .insert_header((header::ORIGIN, "http://localhost:9439"))
        .insert_header(("X-Api-Key", "test-secure-key-for-mcp-auth"))
        .set_json(&request)
        .to_request();

    let resp_with_key = test::call_service(&app, req_with_key).await;
    assert!(
        resp_with_key.status().is_success(),
        "MCP endpoint should accept request with valid API key"
    );
    println!("  Request with valid API key accepted");

    // Request WITH invalid API key - should be rejected
    let req_invalid_key = test::TestRequest::post()
        .uri("/mcp")
        .insert_header((header::CONTENT_TYPE, "application/json"))
        .insert_header((header::ORIGIN, "http://localhost:9439"))
        .insert_header(("X-Api-Key", "wrong-api-key"))
        .set_json(&request)
        .to_request();

    let resp_invalid = test::call_service(&app, req_invalid_key).await;
    assert_eq!(
        resp_invalid.status(),
        StatusCode::UNAUTHORIZED,
        "MCP endpoint should return 401 for invalid API key"
    );
    println!("  Request with invalid API key correctly rejected with 401");
}

/// Test API key validation on dashboard API endpoints
#[tokio::test]
#[serial]
async fn test_rest_api_key_validation() {
    setup_test_env();
    let api_key = std::env::var("RUSTYMAIL_API_KEY").expect("setup_test_env sets API key");
    let dashboard_state = create_test_dashboard_state("rest_auth").await;

    let app = test::init_service(
        App::new()
            .app_data(dashboard_state.clone())
            .configure(rustymail::dashboard::api::init_routes),
    )
    .await;

    // Request without API key must be rejected with 401
    let req = test::TestRequest::get()
        .uri("/api/dashboard/accounts")
        .to_request();
    let status_missing = match test::try_call_service(&app, req).await {
        Ok(resp) => resp.status(),
        Err(err) => err.as_response_error().status_code(),
    };
    assert_eq!(
        status_missing,
        StatusCode::UNAUTHORIZED,
        "dashboard endpoint must return 401 when X-API-Key is missing"
    );

    // Request with wrong API key must be rejected with 401
    let req_wrong = test::TestRequest::get()
        .uri("/api/dashboard/accounts")
        .insert_header(("X-API-Key", "wrong-key"))
        .to_request();
    let status_wrong = match test::try_call_service(&app, req_wrong).await {
        Ok(resp) => resp.status(),
        Err(err) => err.as_response_error().status_code(),
    };
    assert_eq!(
        status_wrong,
        StatusCode::UNAUTHORIZED,
        "dashboard endpoint must return 401 when X-API-Key is invalid"
    );

    // Request with valid API key must succeed
    let req_ok = test::TestRequest::get()
        .uri("/api/dashboard/accounts")
        .insert_header(("X-API-Key", api_key.as_str()))
        .to_request();
    let resp_ok = test::call_service(&app, req_ok).await;
    assert_eq!(
        resp_ok.status(),
        StatusCode::OK,
        "dashboard endpoint must return 200 with valid X-API-Key"
    );
}

/// Test that hardcoded test credentials have been removed (Task 24 fix verification)
#[tokio::test]
async fn test_no_hardcoded_credentials() {
    println!("=== SECURITY TEST: No Hardcoded Credentials ===");

    // Check .env.example does NOT contain hardcoded test credentials
    let env_example = fs::read_to_string(".env.example").unwrap_or_default();

    // Verify no hardcoded test keys
    assert!(
        !env_example.contains("test-rustymail-key-2024"),
        ".env.example should NOT contain hardcoded test keys"
    );
    assert!(
        !env_example.contains("test-api-key"),
        ".env.example should NOT contain test-api-key patterns"
    );

    // Verify placeholder is present
    assert!(
        env_example.contains("your-secure-api-key-here"),
        ".env.example should contain placeholder for API key"
    );

    // Verify security guidance is present
    assert!(
        env_example.contains("openssl rand -hex 32"),
        ".env.example should contain secure key generation instructions"
    );

    println!("  Task 24 FIXED: No hardcoded credentials in .env.example");
    println!("  Placeholder and security guidance present");
}
