// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Real integration tests for Dashboard AI provider, model, and chatbot (query + SSE stream) endpoints.

use super::mcp_http::{cleanup_test_db, create_test_dashboard_state, setup_test_env};
use actix_web::{
    http::{header, StatusCode},
    test, web, App,
};
use rustymail::dashboard::services::{AiService, DashboardState};
use serde_json::{json, Value};
use serial_test::serial;
use std::sync::Arc;

fn api_key() -> String {
    std::env::var("RUSTYMAIL_API_KEY").expect("setup_test_env sets RUSTYMAIL_API_KEY")
}

struct EnvGuard {
    key: &'static str,
    prev: Option<String>,
}

impl EnvGuard {
    fn set(key: &'static str, val: &str) -> Self {
        let prev = std::env::var(key).ok();
        std::env::set_var(key, val);
        Self { key, prev }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        match &self.prev {
            Some(v) => std::env::set_var(self.key, v),
            None => std::env::remove_var(self.key),
        }
    }
}

async fn state_with_ai(test_name: &str, ai: AiService) -> web::Data<DashboardState> {
    let base = create_test_dashboard_state(test_name).await;
    let mut state = base.get_ref().clone();
    state.ai_service = Arc::new(ai);
    web::Data::new(state)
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
async fn get_and_set_ai_providers_switches_active_provider_and_rejects_unknown() {
    setup_test_env();
    let _ollama_model = EnvGuard::set("OLLAMA_MODEL", "qwen3-test:8b");
    let _ollama_url = EnvGuard::set("OLLAMA_BASE_URL", "http://127.0.0.1:1");
    let _ms_model = EnvGuard::set("MODEL_SERVE_MODEL", "");
    let name = "dash_ai_providers";
    let ai = AiService::new(Some("http://127.0.0.1:1".to_string()), None)
        .await
        .expect("init AiService with local ollama + mock");
    let state = state_with_ai(name, ai).await;

    let app = test::init_service(
        App::new()
            .app_data(state)
            .configure(rustymail::dashboard::api::init_routes),
    )
    .await;

    let (status, body) = call_json!(
        &app,
        test::TestRequest::get().uri("/api/dashboard/ai/providers")
    );
    assert_eq!(status, StatusCode::OK, "body={body}");
    let names: Vec<&str> = body["available_providers"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|p| p["name"].as_str())
        .collect();
    assert!(names.contains(&"ollama"), "names={names:?}");
    assert!(names.contains(&"mock"), "names={names:?}");

    // Switch active provider to mock
    let (set_status, set_body) = call_json!(
        &app,
        test::TestRequest::post()
            .uri("/api/dashboard/ai/providers/set")
            .set_json(json!({
                "provider_name": "mock",
                "model_name": "mock-v2"
            }))
    );
    assert_eq!(set_status, StatusCode::OK, "body={set_body}");
    assert_eq!(set_body["current_provider"], "mock");
    assert_eq!(set_body["current_model"], "mock-v2");

    let (_, after) = call_json!(
        &app,
        test::TestRequest::get().uri("/api/dashboard/ai/providers")
    );
    assert_eq!(after["current_provider"], "mock");

    // Unknown provider is rejected with 400
    let bad_resp = test::call_service(
        &app,
        test::TestRequest::post()
            .uri("/api/dashboard/ai/providers/set")
            .insert_header(("X-API-Key", api_key()))
            .set_json(json!({ "provider_name": "unknown-cloud-provider" }))
            .to_request(),
    )
    .await;
    assert_eq!(bad_resp.status(), StatusCode::BAD_REQUEST);
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn get_and_set_ai_models_updates_active_model_and_errors_without_provider() {
    setup_test_env();
    let _ollama_model = EnvGuard::set("OLLAMA_MODEL", "qwen3-initial:8b");
    let _ms_model = EnvGuard::set("MODEL_SERVE_MODEL", "");
    let name = "dash_ai_models";
    let ai = AiService::new(None, None).await.expect("init AiService");
    let state = state_with_ai(name, ai).await;

    let app = test::init_service(
        App::new()
            .app_data(state)
            .configure(rustymail::dashboard::api::init_routes),
    )
    .await;

    let (status, initial) = call_json!(
        &app,
        test::TestRequest::get().uri("/api/dashboard/ai/models")
    );
    assert_eq!(status, StatusCode::OK, "body={initial}");
    assert_eq!(initial["provider"], "mock");
    assert!(initial["available_models"].is_array());

    let (set_status, set_body) = call_json!(
        &app,
        test::TestRequest::post()
            .uri("/api/dashboard/ai/models/set")
            .set_json(json!({ "model_name": "mock-custom-model" }))
    );
    assert_eq!(set_status, StatusCode::OK, "body={set_body}");
    assert_eq!(set_body["model"], "mock-custom-model");
    assert_eq!(set_body["provider"], "mock");

    let (_, after) = call_json!(
        &app,
        test::TestRequest::get().uri("/api/dashboard/ai/models")
    );
    assert_eq!(after["current_model"], "mock-custom-model");

    // When no provider is active (AiService::new_mock), setting model returns 400
    let empty_name = "dash_ai_models_empty";
    let empty_state = create_test_dashboard_state(empty_name).await;
    let empty_app = test::init_service(
        App::new()
            .app_data(empty_state)
            .configure(rustymail::dashboard::api::init_routes),
    )
    .await;
    let err_resp = test::call_service(
        &empty_app,
        test::TestRequest::post()
            .uri("/api/dashboard/ai/models/set")
            .insert_header(("X-API-Key", api_key()))
            .set_json(json!({ "model_name": "anything" }))
            .to_request(),
    )
    .await;
    assert_eq!(err_resp.status(), StatusCode::BAD_REQUEST);

    cleanup_test_db(empty_name);
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn query_chatbot_generates_and_preserves_conversation_id() {
    setup_test_env();
    let name = "dash_chatbot_query";
    let state = create_test_dashboard_state(name).await;
    let app = test::init_service(
        App::new()
            .app_data(state)
            .configure(rustymail::dashboard::api::init_routes),
    )
    .await;

    // Null conversation_id generates a new ID
    let (status1, body1) = call_json!(
        &app,
        test::TestRequest::post()
            .uri("/api/dashboard/chatbot/query")
            .set_json(json!({
                "query": "Hello RustyMail",
                "conversation_id": null,
                "provider_override": null,
                "model_override": null,
                "current_folder": "INBOX",
                "account_id": "test@example.test"
            }))
    );
    assert_eq!(status1, StatusCode::OK, "body={body1}");
    let conv_id = body1["conversation_id"]
        .as_str()
        .expect("generated conversation_id")
        .to_string();
    assert!(!conv_id.is_empty());
    assert!(!body1["text"].as_str().unwrap_or("").trim().is_empty());

    // Continuing with the returned conversation_id preserves it
    let (status2, body2) = call_json!(
        &app,
        test::TestRequest::post()
            .uri("/api/dashboard/chatbot/query")
            .set_json(json!({
                "query": "Follow up question",
                "conversation_id": conv_id,
                "current_folder": "INBOX",
                "account_id": "test@example.test"
            }))
    );
    assert_eq!(status2, StatusCode::OK, "body={body2}");
    assert_eq!(body2["conversation_id"], conv_id);
    assert!(!body2["text"].as_str().unwrap_or("").trim().is_empty());
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn stream_chatbot_emits_start_content_and_complete_sse_events() {
    setup_test_env();
    let name = "dash_chatbot_stream";
    let state = create_test_dashboard_state(name).await;
    let app = test::init_service(
        App::new()
            .app_data(state)
            .configure(rustymail::dashboard::api::init_routes),
    )
    .await;

    let resp = test::call_service(
        &app,
        test::TestRequest::post()
            .uri("/api/dashboard/chatbot/stream")
            .insert_header(("X-API-Key", api_key()))
            .set_json(json!({
                "query": "Explain IMAP",
                "conversation_id": "stream-conv-1",
                "current_folder": "INBOX",
                "account_id": "test@example.test"
            }))
            .to_request(),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let ct = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(ct.contains("text/event-stream"), "ct={ct}");

    let raw = String::from_utf8(test::read_body(resp).await.to_vec()).unwrap();
    let payloads: Vec<Value> = raw
        .lines()
        .filter_map(|line| line.strip_prefix("data:"))
        .map(|data| serde_json::from_str::<Value>(data.trim()).expect("valid SSE JSON"))
        .collect();

    let types: Vec<&str> = payloads.iter().filter_map(|v| v["type"].as_str()).collect();
    assert_eq!(types, vec!["start", "content", "complete"], "raw={raw}");
    assert_eq!(payloads[0]["conversation_id"], "stream-conv-1");
    assert_eq!(payloads[1]["conversation_id"], "stream-conv-1");
    assert!(!payloads[1]["text"].as_str().unwrap_or("").trim().is_empty());
    cleanup_test_db(name);
}
