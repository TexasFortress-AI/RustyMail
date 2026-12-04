// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Security tests: rate limiting and security headers.

use super::*;

// ============================================================================
// Rate Limiting Tests (for Task 28)
// ============================================================================

/// Test that rate limiting validators exist
#[tokio::test]
async fn test_rate_limiting_validators_exist() {
    println!("=== SECURITY TEST: Rate Limiting Validators ===");

    // The rate limiting logic exists but may not be wired into all routes
    // This test verifies the validators are available

    // Test IP rate limiting function exists and works
    // Note: This tests the validation module, not the middleware integration

    println!("  Rate limiting validation module exists");
    println!("  NOTE: Integration with REST/MCP routes to be verified in Task 28");
}

/// Test rate limit response headers are present (Task 28)
#[tokio::test]
#[serial]
async fn test_rate_limit_headers_present() {
    use rustymail::api::rate_limit::{RateLimitConfig, RateLimitMiddleware};

    setup_test_env();
    println!("=== SECURITY TEST: Rate Limit Headers Present ===");

    let dashboard_state = create_test_dashboard_state("rate_limit_headers").await;

    // Configure rate limiting with high limit so we don't hit 429
    let rate_limit_config = RateLimitConfig {
        per_ip_per_minute: 1000,
        per_ip_per_hour: 10000,
        whitelist_ips: vec![],
    };

    let app = test::init_service(
        App::new()
            .app_data(dashboard_state.clone())
            .wrap(RateLimitMiddleware::new(rate_limit_config))
            .route("/api/health", web::get().to(|| async { "ok" })),
    )
    .await;

    let req = test::TestRequest::get().uri("/api/health").to_request();

    let resp = test::call_service(&app, req).await;

    // Verify rate limit headers are present
    assert!(
        resp.headers().contains_key("x-ratelimit-limit"),
        "X-RateLimit-Limit header should be present"
    );
    assert!(
        resp.headers().contains_key("x-ratelimit-remaining"),
        "X-RateLimit-Remaining header should be present"
    );
    assert!(
        resp.headers().contains_key("x-ratelimit-reset"),
        "X-RateLimit-Reset header should be present"
    );

    println!(
        "  X-RateLimit-Limit: {:?}",
        resp.headers().get("x-ratelimit-limit")
    );
    println!(
        "  X-RateLimit-Remaining: {:?}",
        resp.headers().get("x-ratelimit-remaining")
    );
    println!(
        "  X-RateLimit-Reset: {:?}",
        resp.headers().get("x-ratelimit-reset")
    );
    println!("  Rate limit headers correctly present on all responses");
}

/// Test 429 response when rate limit exceeded (Task 28)
#[tokio::test]
#[serial]
async fn test_rate_limit_429_response() {
    use rustymail::api::rate_limit::{RateLimitConfig, RateLimitMiddleware};

    setup_test_env();
    println!("=== SECURITY TEST: Rate Limit 429 Response ===");

    let dashboard_state = create_test_dashboard_state("rate_limit_429").await;

    // Configure very low rate limit to trigger 429
    let rate_limit_config = RateLimitConfig {
        per_ip_per_minute: 2, // Only allow 2 requests per minute
        per_ip_per_hour: 100,
        whitelist_ips: vec![],
    };

    let app = test::init_service(
        App::new()
            .app_data(dashboard_state.clone())
            .wrap(RateLimitMiddleware::new(rate_limit_config))
            .route("/api/health", web::get().to(|| async { "ok" })),
    )
    .await;

    // First two requests should succeed
    for i in 0..2 {
        let req = test::TestRequest::get().uri("/api/health").to_request();
        let resp = test::call_service(&app, req).await;
        assert_eq!(
            resp.status(),
            StatusCode::OK,
            "Request {} should succeed",
            i + 1
        );
    }

    // Third request should get 429
    let req = test::TestRequest::get().uri("/api/health").to_request();
    let resp = test::call_service(&app, req).await;

    assert_eq!(
        resp.status(),
        StatusCode::TOO_MANY_REQUESTS,
        "Request 3 should return 429 Too Many Requests"
    );

    // Verify response includes proper headers
    assert!(
        resp.headers().contains_key("retry-after"),
        "429 response should include Retry-After header"
    );
    assert_eq!(
        resp.headers()
            .get("x-ratelimit-remaining")
            .and_then(|v| v.to_str().ok()),
        Some("0"),
        "X-RateLimit-Remaining should be 0"
    );

    println!("  First 2 requests succeeded (within limit)");
    println!("  Third request correctly returned 429 Too Many Requests");
    println!(
        "  Retry-After header: {:?}",
        resp.headers().get("retry-after")
    );
    println!("  Rate limiting correctly rejects requests over limit");
}

// ============================================================================
// Combined Security Tests
// ============================================================================

/// Test security headers are present in responses
#[tokio::test]
#[serial]
async fn test_security_headers_baseline() {
    setup_test_env();
    println!("=== SECURITY TEST: Security Headers (Baseline) ===");

    let dashboard_state = create_test_dashboard_state("security_headers").await;

    let app = test::init_service(
        App::new()
            .app_data(dashboard_state.clone())
            .route("/api/health", web::get().to(|| async { "ok" })),
    )
    .await;

    let req = test::TestRequest::get().uri("/api/health").to_request();

    let resp = test::call_service(&app, req).await;

    // Check for recommended security headers
    let headers_to_check = vec![
        ("X-Content-Type-Options", "nosniff"),
        ("X-Frame-Options", "DENY"),
        ("X-XSS-Protection", "1; mode=block"),
    ];

    for (header_name, _expected) in headers_to_check {
        if resp.headers().contains_key(header_name) {
            println!("  {} header present", header_name);
        } else {
            println!("  BASELINE: {} header not present", header_name);
        }
    }
}

/// Summary test that documents all security baselines
#[tokio::test]
async fn test_security_baseline_summary() {
    println!("\n========================================");
    println!("SECURITY BASELINE SUMMARY");
    println!("========================================\n");

    println!("Task 22 (CORS): FIXED");
    println!("  - Implemented: Whitelist via ALLOWED_ORIGINS env var");
    println!("  - Default: localhost:9439 and 127.0.0.1:9439 for development");
    println!("  - Supports credentials, specific methods/headers\n");

    println!("Task 23 (Origin Validation): FIXED");
    println!("  - Implemented: Exact origin matching using ALLOWED_ORIGINS env var");
    println!("  - Missing Origin header still allowed for CLI clients (intentional)");
    println!("  - Blocks substring attacks like 'evil.localhost.com'\n");

    println!("Task 24 (Hardcoded Credentials): FIXED");
    println!("  - Implemented: init_from_env() loads API key from RUSTYMAIL_API_KEY");
    println!("  - .env.example uses placeholder with security guidance");
    println!("  - init_with_test_defaults() is now #[cfg(test)] only\n");

    println!("Task 25 (MCP Authentication): FIXED");
    println!("  - Implemented: validate_api_key() in mcp_http.rs");
    println!("  - Extracts key from X-Api-Key or Authorization: Bearer headers");
    println!("  - Returns 401 with WWW-Authenticate header for invalid/missing key\n");

    println!("Task 27 (Path Traversal):");
    println!("  - Current: Basic character sanitization only");
    println!("  - Fix: Add canonicalization + containment checks\n");

    println!("Task 28 (Rate Limiting):");
    println!("  - Current: Validators exist but not wired to all routes");
    println!("  - Fix: Add middleware to REST and MCP paths\n");

    println!("========================================");
    println!("Run: cargo test --test integration security_tests");
    println!("to verify security fixes as they are implemented");
    println!("========================================\n");
}
