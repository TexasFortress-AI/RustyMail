// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Real integration tests for Dashboard configuration, stats, and error-handling endpoints.

use super::mcp_http::{cleanup_test_db, create_test_dashboard_state, setup_test_env};
use actix_web::{http::StatusCode, test, App};
use serde_json::{json, Value};
use serial_test::serial;
use tokio::sync::mpsc;

fn api_key() -> String {
    std::env::var("RUSTYMAIL_API_KEY").expect("setup_test_env sets RUSTYMAIL_API_KEY")
}

macro_rules! dashboard_app {
    ($test_name:expr) => {{
        setup_test_env();
        let state = create_test_dashboard_state($test_name).await;
        let app = test::init_service(
            App::new()
                .app_data(state.clone())
                .configure(rustymail::dashboard::api::init_routes),
        )
        .await;
        (state, app)
    }};
}

macro_rules! call_json {
    ($app:expr, $req:expr) => {{
        let resp = test::call_service(
            $app,
            $req.insert_header(("X-API-Key", api_key())).to_request(),
        )
        .await;
        let status = resp.status();
        let body: Value = test::read_body_json(resp).await;
        (status, body)
    }};
}

#[actix_web::test]
#[serial]
async fn get_config_returns_imap_rest_and_dashboard_without_password() {
    let name = "dash_cfg_get";
    let (_state, app) = dashboard_app!(name);

    let (status, body) = call_json!(&app, test::TestRequest::get().uri("/api/dashboard/config"));
    assert_eq!(status, StatusCode::OK, "body={body}");
    assert!(body["imap"]["host"].is_string(), "body={body}");
    assert!(body["imap"]["port"].is_number(), "body={body}");
    assert!(body["imap"]["user"].is_string(), "body={body}");
    assert!(
        body["imap"].get("pass").is_none(),
        "GET /config must not expose IMAP password"
    );
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn update_imap_config_persists_and_rejects_invalid_values() {
    let name = "dash_cfg_imap";
    let (_state, app) = dashboard_app!(name);

    let (status, body) = call_json!(
        &app,
        test::TestRequest::put()
            .uri("/api/dashboard/config/imap")
            .set_json(json!({
                "host": "imap.updated.test",
                "port": 1993,
                "user": "alice@updated.test",
                "pass": "s3cret"
            }))
    );
    assert_eq!(status, StatusCode::OK, "body={body}");
    assert_eq!(body["success"], true);

    let (get_status, cfg) = call_json!(&app, test::TestRequest::get().uri("/api/dashboard/config"));
    assert_eq!(get_status, StatusCode::OK);
    assert_eq!(cfg["imap"]["host"], "imap.updated.test");
    assert_eq!(cfg["imap"]["port"], 1993);
    assert_eq!(cfg["imap"]["user"], "alice@updated.test");

    let (bad_status, bad_body) = call_json!(
        &app,
        test::TestRequest::put()
            .uri("/api/dashboard/config/imap")
            .set_json(json!({
                "host": "",
                "port": 0,
                "user": "",
                "pass": ""
            }))
    );
    assert_eq!(bad_status, StatusCode::BAD_REQUEST, "body={bad_body}");
    assert_eq!(bad_body["success"], false);
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn update_rest_config_persists_and_rejects_port_zero() {
    let name = "dash_cfg_rest";
    let (_state, app) = dashboard_app!(name);

    let (status, body) = call_json!(
        &app,
        test::TestRequest::put()
            .uri("/api/dashboard/config/rest")
            .set_json(json!({
                "enabled": true,
                "host": "127.0.0.1",
                "port": 9441
            }))
    );
    assert_eq!(status, StatusCode::OK, "body={body}");
    assert_eq!(body["success"], true);

    let (_, cfg) = call_json!(&app, test::TestRequest::get().uri("/api/dashboard/config"));
    assert_eq!(cfg["rest"]["enabled"], true);
    assert_eq!(cfg["rest"]["host"], "127.0.0.1");
    assert_eq!(cfg["rest"]["port"], 9441);

    let (bad_status, bad_body) = call_json!(
        &app,
        test::TestRequest::put()
            .uri("/api/dashboard/config/rest")
            .set_json(json!({
                "enabled": true,
                "host": "",
                "port": 0
            }))
    );
    assert_eq!(bad_status, StatusCode::BAD_REQUEST, "body={bad_body}");
    assert_eq!(bad_body["success"], false);
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn update_dashboard_config_persists_and_rejects_invalid_values() {
    let name = "dash_cfg_dashboard";
    let (_state, app) = dashboard_app!(name);
    let existing_dir = tempfile::tempdir().expect("temp dashboard dir");
    let dir_str = existing_dir.path().to_string_lossy().to_string();

    let (status, body) = call_json!(
        &app,
        test::TestRequest::put()
            .uri("/api/dashboard/config/dashboard")
            .set_json(json!({
                "enabled": true,
                "port": 9442,
                "path": dir_str
            }))
    );
    assert_eq!(status, StatusCode::OK, "body={body}");
    assert_eq!(body["success"], true);

    let (_, cfg) = call_json!(&app, test::TestRequest::get().uri("/api/dashboard/config"));
    assert_eq!(cfg["dashboard"]["enabled"], true);
    assert_eq!(cfg["dashboard"]["port"], 9442);
    assert_eq!(cfg["dashboard"]["path"], dir_str);

    let (bad_status, bad_body) = call_json!(
        &app,
        test::TestRequest::put()
            .uri("/api/dashboard/config/dashboard")
            .set_json(json!({
                "enabled": true,
                "port": 0,
                "path": null
            }))
    );
    assert_eq!(bad_status, StatusCode::BAD_REQUEST, "body={bad_body}");
    assert_eq!(bad_body["success"], false);

    let (missing_path_status, missing_path_body) = call_json!(
        &app,
        test::TestRequest::put()
            .uri("/api/dashboard/config/dashboard")
            .set_json(json!({
                "enabled": true,
                "port": 9442,
                "path": "/nonexistent/rustymail-dashboard-path"
            }))
    );
    assert_eq!(
        missing_path_status,
        StatusCode::BAD_REQUEST,
        "body={missing_path_body}"
    );
    assert_eq!(missing_path_body["success"], false);
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn validate_config_reports_valid_after_complete_imap_setup() {
    let name = "dash_cfg_validate";
    let (_state, app) = dashboard_app!(name);

    // Ensure complete valid IMAP settings first
    let (put_status, _) = call_json!(
        &app,
        test::TestRequest::put()
            .uri("/api/dashboard/config/imap")
            .set_json(json!({
                "host": "imap.valid.test",
                "port": 993,
                "user": "valid@valid.test",
                "pass": "valid-secret"
            }))
    );
    assert_eq!(put_status, StatusCode::OK);

    let (status, body) = call_json!(
        &app,
        test::TestRequest::get().uri("/api/dashboard/config/validate")
    );
    assert_eq!(status, StatusCode::OK, "body={body}");
    assert_eq!(body["success"], true);
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn get_dashboard_stats_returns_live_sse_client_count_and_metrics() {
    let name = "dash_stats";
    let (state, app) = dashboard_app!(name);

    let (tx, _rx) = mpsc::channel(8);
    state
        .sse_manager
        .register_client("stats-client-1".to_string(), tx)
        .await;

    let (status, body) = call_json!(&app, test::TestRequest::get().uri("/api/dashboard/stats"));
    assert_eq!(status, StatusCode::OK, "body={body}");
    assert_eq!(body["active_dashboard_sse_clients"], 1, "body={body}");
    assert!(body["requests_per_minute"].is_number());
    assert!(body["average_response_time_ms"].is_number());
    assert!(body["system_health"]["status"].is_string());
    assert!(body["last_updated"].is_string());
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn dashboard_error_handling_unknown_account_bad_json_missing_fields_and_auth() {
    let name = "dash_errors";
    let (_state, app) = dashboard_app!(name);

    // 1. Unknown account ID -> 404
    let (status_404, _) = call_json!(
        &app,
        test::TestRequest::get().uri("/api/dashboard/accounts/nonexistent@example.test")
    );
    assert_eq!(status_404, StatusCode::NOT_FOUND);

    // 2. Malformed JSON -> 400
    let bad_json_resp = test::call_service(
        &app,
        test::TestRequest::post()
            .uri("/api/dashboard/accounts")
            .insert_header(("X-API-Key", api_key()))
            .insert_header(("Content-Type", "application/json"))
            .set_payload("{not valid json")
            .to_request(),
    )
    .await;
    assert_eq!(bad_json_resp.status(), StatusCode::BAD_REQUEST);

    // 3. Missing required fields -> 400
    let missing_fields_resp = test::call_service(
        &app,
        test::TestRequest::post()
            .uri("/api/dashboard/accounts")
            .insert_header(("X-API-Key", api_key()))
            .set_json(json!({ "password": "only-password" }))
            .to_request(),
    )
    .await;
    assert_eq!(missing_fields_resp.status(), StatusCode::BAD_REQUEST);

    // 4. Unauthorized (missing & wrong API key) -> 401
    for req in [
        test::TestRequest::get()
            .uri("/api/dashboard/stats")
            .to_request(),
        test::TestRequest::get()
            .uri("/api/dashboard/config")
            .insert_header(("X-API-Key", "wrong-key"))
            .to_request(),
    ] {
        let status = match test::try_call_service(&app, req).await {
            Ok(resp) => resp.status(),
            Err(err) => err.as_response_error().status_code(),
        };
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }

    cleanup_test_db(name);
}
