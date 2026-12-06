// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Security tests: rate limiting and security headers.

use super::*;

// ============================================================================
// Rate Limiting Tests (for Task 28)
// ============================================================================

/// Test that rate limiting isolates distinct client IPs and honours whitelisted IPs
#[tokio::test]
#[serial]
async fn test_rate_limiting_validators_exist() {
    use rustymail::api::rate_limit::{RateLimitConfig, RateLimitMiddleware};

    setup_test_env();
    let rate_limit_config = RateLimitConfig {
        per_ip_per_minute: 1,
        per_ip_per_hour: 100,
        whitelist_ips: vec!["10.0.0.99".to_string()],
    };

    let app = test::init_service(
        App::new()
            .wrap(RateLimitMiddleware::new(rate_limit_config))
            .route("/api/health", web::get().to(|| async { "ok" })),
    )
    .await;

    // Client A exhausts its quota on request 1 and is blocked on request 2
    let resp_a1 = test::call_service(
        &app,
        test::TestRequest::get()
            .uri("/api/health")
            .insert_header(("X-Forwarded-For", "203.0.113.10"))
            .to_request(),
    )
    .await;
    assert_eq!(resp_a1.status(), StatusCode::OK);

    let resp_a2 = test::call_service(
        &app,
        test::TestRequest::get()
            .uri("/api/health")
            .insert_header(("X-Forwarded-For", "203.0.113.10"))
            .to_request(),
    )
    .await;
    assert_eq!(
        resp_a2.status(),
        StatusCode::TOO_MANY_REQUESTS,
        "second request from same IP must be rate-limited"
    );

    // Client B has an independent counter and still succeeds
    let resp_b1 = test::call_service(
        &app,
        test::TestRequest::get()
            .uri("/api/health")
            .insert_header(("X-Forwarded-For", "203.0.113.20"))
            .to_request(),
    )
    .await;
    assert_eq!(
        resp_b1.status(),
        StatusCode::OK,
        "distinct client IP must have an independent rate limit bucket"
    );

    // Whitelisted IP bypasses the per-minute limit
    for attempt in 0..3 {
        let resp_wl = test::call_service(
            &app,
            test::TestRequest::get()
                .uri("/api/health")
                .insert_header(("X-Forwarded-For", "10.0.0.99"))
                .to_request(),
        )
        .await;
        assert_eq!(
            resp_wl.status(),
            StatusCode::OK,
            "whitelisted IP attempt {} must bypass rate limit",
            attempt + 1
        );
    }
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

/// Test security-relevant response headers emitted by RustyMail routes
/// (WWW-Authenticate on 401 from /mcp and Cache-Control: no-cache on the dashboard site).
#[tokio::test]
#[serial]
async fn test_security_headers_baseline() {
    setup_test_env();
    let dashboard_state = create_test_dashboard_state("security_headers").await;
    let temp_dir = TempDir::new().unwrap();
    fs::write(temp_dir.path().join("index.html"), "<html>ok</html>").unwrap();

    let app = test::init_service(
        App::new()
            .app_data(dashboard_state.clone())
            .configure(rustymail::api::mcp_http::configure_mcp_routes)
            .configure(|cfg| {
                rustymail::dashboard::static_site::configure_dashboard_site(cfg, temp_dir.path())
            }),
    )
    .await;

    // Unauthenticated /mcp must return 401 with WWW-Authenticate challenge header
    let mcp_req = test::TestRequest::post()
        .uri("/mcp")
        .set_json(json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {}}))
        .to_request();
    let mcp_resp = test::call_service(&app, mcp_req).await;
    assert_eq!(mcp_resp.status(), StatusCode::UNAUTHORIZED);
    assert!(
        mcp_resp.headers().contains_key(header::WWW_AUTHENTICATE),
        "401 from /mcp must include WWW-Authenticate header"
    );

    // Built dashboard static site must emit Cache-Control: no-cache
    let site_req = test::TestRequest::get().uri("/").to_request();
    let site_resp = test::call_service(&app, site_req).await;
    assert_eq!(site_resp.status(), StatusCode::OK);
    let cache_control = site_resp
        .headers()
        .get(header::CACHE_CONTROL)
        .and_then(|v| v.to_str().ok());
    assert_eq!(
        cache_control,
        Some("no-cache"),
        "dashboard static site must send Cache-Control: no-cache"
    );
}
