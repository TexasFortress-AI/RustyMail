// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Real integration tests for `EmailDrafter` backend HTTP clients
//! (`src/dashboard/services/ai/email_drafter/backends.rs`) against an
//! in-process stub HTTP server.

use actix_web::{web, App, HttpRequest, HttpResponse, HttpServer};
use rustymail::api::errors::ApiError;
use rustymail::dashboard::services::ai::email_drafter::{
    DraftEmailRequest, DraftReplyRequest, EmailDrafter,
};
use serde_json::{json, Value};
use serial_test::serial;
use sqlx::SqlitePool;
use std::sync::{Arc, Mutex};
use tempfile::TempDir;

#[derive(Clone, Default)]
pub(super) struct Captured {
    pub(super) requests: Arc<Mutex<Vec<(String, Option<String>, Value)>>>,
    pub(super) next_status: Arc<Mutex<u16>>,
    pub(super) next_body: Arc<Mutex<Value>>,
}

pub(super) async fn spawn_stub_llm() -> (String, Captured) {
    let captured = Captured {
        requests: Arc::new(Mutex::new(Vec::new())),
        next_status: Arc::new(Mutex::new(200)),
        next_body: Arc::new(Mutex::new(json!({}))),
    };
    let state = captured.clone();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();

    let server = HttpServer::new(move || {
        let state = state.clone();
        App::new()
            .app_data(web::Data::new(state))
            .default_service(web::to(
                |req: HttpRequest, body: web::Json<Value>, st: web::Data<Captured>| async move {
                    let auth = req
                        .headers()
                        .get("authorization")
                        .and_then(|v| v.to_str().ok())
                        .map(String::from);
                    st.requests.lock().unwrap().push((
                        req.path().to_string(),
                        auth,
                        body.into_inner(),
                    ));
                    let status = *st.next_status.lock().unwrap();
                    let resp_body = st.next_body.lock().unwrap().clone();
                    HttpResponse::build(actix_web::http::StatusCode::from_u16(status).unwrap())
                        .json(resp_body)
                },
            ))
    })
    .listen(listener)
    .unwrap()
    .run();
    tokio::spawn(server);

    (format!("http://127.0.0.1:{port}"), captured)
}

async fn make_pool() -> (TempDir, SqlitePool) {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("drafter.db");
    std::fs::File::create(&db_path).unwrap();
    let pool = SqlitePool::connect(&format!("sqlite:{}", db_path.display()))
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    (dir, pool)
}

async fn set_drafting_model(
    pool: &SqlitePool,
    provider: &str,
    model: &str,
    base_url: Option<&str>,
    api_key: Option<&str>,
) {
    sqlx::query(
        "INSERT OR REPLACE INTO ai_model_configurations (role, provider, model_name, base_url, api_key)
         VALUES ('drafting', ?, ?, ?, ?)",
    )
    .bind(provider)
    .bind(model)
    .bind(base_url)
    .bind(api_key)
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
#[serial]
async fn draft_reply_calls_ollama_with_sampler_config_and_maps_errors() {
    let (_dir, pool) = make_pool().await;
    let (base_url, stub) = spawn_stub_llm().await;
    set_drafting_model(&pool, "ollama", "qwen3-draft", Some(&base_url), None).await;
    sqlx::query(
        "INSERT INTO ai_sampler_configs (provider, model_name, temperature, top_p, min_p, repeat_penalty, num_ctx, think_mode)
         VALUES ('ollama', 'qwen3-draft', 0.35, 0.85, 0.05, 1.1, 8192, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();

    *stub.next_body.lock().unwrap() = json!({
        "message": { "role": "assistant", "content": "Sounds great, Tuesday works." }
    });

    let drafter = EmailDrafter::new();
    let reply = drafter
        .draft_reply(
            &pool,
            DraftReplyRequest {
                original_from: "sam@example.test".to_string(),
                original_subject: "Tuesday sync".to_string(),
                original_body: "Can we meet Tuesday?".to_string(),
                instruction: Some("Accept warmly".to_string()),
            },
        )
        .await
        .expect("ollama draft_reply");
    assert_eq!(reply, "Sounds great, Tuesday works.");

    {
        let reqs = stub.requests.lock().unwrap();
        assert_eq!(reqs.len(), 1);
        assert_eq!(reqs[0].0, "/api/chat");
        assert_eq!(reqs[0].2["model"], "qwen3-draft");
        assert_eq!(reqs[0].2["stream"], false);
        assert_eq!(reqs[0].2["options"]["num_ctx"], 8192);
        let temp = reqs[0].2["options"]["temperature"].as_f64().unwrap();
        assert!((temp - 0.35).abs() < 0.01, "expected 0.35, got {temp}");
        let prompt = reqs[0].2["messages"][0]["content"].as_str().unwrap();
        assert!(prompt.contains("sam@example.test") && prompt.contains("Accept warmly"));
    }

    // 500 error from Ollama -> ServiceUnavailable
    *stub.next_status.lock().unwrap() = 500;
    let err = drafter
        .draft_reply(
            &pool,
            DraftReplyRequest {
                original_from: "sam@example.test".to_string(),
                original_subject: "Test".to_string(),
                original_body: "Body".to_string(),
                instruction: None,
            },
        )
        .await
        .unwrap_err();
    assert!(
        matches!(err, ApiError::ServiceUnavailable { .. }),
        "got {err:?}"
    );

    // 200 with missing message.content -> InternalError
    *stub.next_status.lock().unwrap() = 200;
    *stub.next_body.lock().unwrap() = json!({ "unexpected": true });
    let err = drafter
        .draft_reply(
            &pool,
            DraftReplyRequest {
                original_from: "sam@example.test".to_string(),
                original_subject: "Test".to_string(),
                original_body: "Body".to_string(),
                instruction: None,
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(err, ApiError::InternalError { .. }), "got {err:?}");
}

#[tokio::test]
#[serial]
async fn draft_email_calls_openai_compatible_and_omits_temperature_for_model_serve() {
    let (_dir, pool) = make_pool().await;
    let (base_url, stub) = spawn_stub_llm().await;
    let drafter = EmailDrafter::new();

    // 1. llamacpp with sampler config sends temperature, top_p, min_p, max_tokens, repeat_penalty
    set_drafting_model(&pool, "llamacpp", "gemma-local", Some(&base_url), None).await;
    sqlx::query(
        "INSERT INTO ai_sampler_configs (provider, model_name, temperature, top_p, min_p, repeat_penalty, max_tokens)
         VALUES ('llamacpp', 'gemma-local', 0.4, 0.9, 0.06, 1.05, 512)",
    )
    .execute(&pool)
    .await
    .unwrap();
    *stub.next_body.lock().unwrap() = json!({
        "choices": [{ "message": { "content": "Draft via llama.cpp" } }]
    });

    let out = drafter
        .draft_email(
            &pool,
            DraftEmailRequest {
                to: "client@example.test".to_string(),
                subject: "Proposal".to_string(),
                context: "Send updated timeline".to_string(),
            },
        )
        .await
        .expect("llamacpp draft_email");
    assert_eq!(out, "Draft via llama.cpp");
    {
        let reqs = stub.requests.lock().unwrap();
        assert_eq!(reqs[0].0, "/v1/chat/completions");
        assert_eq!(reqs[0].2["max_tokens"], 512);
        assert!(reqs[0].2.get("temperature").is_some());
        assert!(reqs[0].2.get("min_p").is_some());
    }

    // 2. model_serve owns its sampler settings -> temperature must be omitted
    set_drafting_model(&pool, "model_serve", "hosted-local", Some(&base_url), None).await;
    *stub.next_body.lock().unwrap() = json!({
        "choices": [{ "message": { "content": "Draft via model-serve" } }]
    });
    let ms_out = drafter
        .draft_email(
            &pool,
            DraftEmailRequest {
                to: "client@example.test".to_string(),
                subject: "Follow-up".to_string(),
                context: "Short check-in".to_string(),
            },
        )
        .await
        .expect("model-serve draft_email");
    assert_eq!(ms_out, "Draft via model-serve");
    {
        let reqs = stub.requests.lock().unwrap();
        assert_eq!(reqs[1].0, "/v1/chat/completions");
        assert!(
            reqs[1].2.get("temperature").is_none(),
            "model-serve must omit temperature: {}",
            reqs[1].2
        );
    }

    // 3. Unsupported provider -> BadRequest
    set_drafting_model(&pool, "bogus-provider", "m", Some(&base_url), None).await;
    let err = drafter
        .draft_email(
            &pool,
            DraftEmailRequest {
                to: "x@example.test".to_string(),
                subject: "S".to_string(),
                context: "C".to_string(),
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(err, ApiError::BadRequest { .. }), "got {err:?}");
}

#[tokio::test]
#[serial]
async fn draft_email_refuses_cloud_providers_and_maps_lmstudio_errors() {
    let (_dir, pool) = make_pool().await;
    let (base_url, stub) = spawn_stub_llm().await;
    let drafter = EmailDrafter::new();

    // Cloud provider ("openai") is refused by local-only policy without making any HTTP request
    set_drafting_model(
        &pool,
        "openai",
        "gpt-test",
        Some(&base_url),
        Some("sk-stub-123"),
    )
    .await;
    let err = drafter
        .draft_email(
            &pool,
            DraftEmailRequest {
                to: "a@example.test".to_string(),
                subject: "Subj".to_string(),
                context: "Ctx".to_string(),
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(err, ApiError::BadRequest { .. }), "got {err:?}");
    assert!(
        stub.requests.lock().unwrap().is_empty(),
        "cloud provider must be blocked before making any HTTP call"
    );

    // lmstudio happy path, 500 error, and malformed JSON response
    set_drafting_model(&pool, "lmstudio", "local-lm", Some(&base_url), None).await;
    *stub.next_body.lock().unwrap() = json!({
        "choices": [{ "message": { "content": "LM Studio local draft" } }]
    });
    let out = drafter
        .draft_email(
            &pool,
            DraftEmailRequest {
                to: "a@example.test".to_string(),
                subject: "Subj".to_string(),
                context: "Ctx".to_string(),
            },
        )
        .await
        .expect("lmstudio draft_email");
    assert_eq!(out, "LM Studio local draft");
    assert_eq!(stub.requests.lock().unwrap()[0].0, "/v1/chat/completions");

    *stub.next_status.lock().unwrap() = 502;
    let err = drafter
        .draft_email(
            &pool,
            DraftEmailRequest {
                to: "a@example.test".to_string(),
                subject: "Subj".to_string(),
                context: "Ctx".to_string(),
            },
        )
        .await
        .unwrap_err();
    assert!(
        matches!(err, ApiError::ServiceUnavailable { .. }),
        "got {err:?}"
    );

    *stub.next_status.lock().unwrap() = 200;
    *stub.next_body.lock().unwrap() = json!({ "choices": [] });
    let err = drafter
        .draft_email(
            &pool,
            DraftEmailRequest {
                to: "a@example.test".to_string(),
                subject: "Subj".to_string(),
                context: "Ctx".to_string(),
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(err, ApiError::InternalError { .. }), "got {err:?}");
}
