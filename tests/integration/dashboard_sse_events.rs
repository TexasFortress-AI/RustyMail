// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Real integration tests for Dashboard connected clients, SSE events stream, and subscription endpoints.

use super::mcp_http::{cleanup_test_db, create_test_dashboard_state, setup_test_env};
use actix_web::{
    body::MessageBody,
    http::{header, StatusCode},
    test, web, App,
};
use futures::StreamExt;
use rustymail::dashboard::api::models::ClientType;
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
        let sse_data = web::Data::new(state.sse_manager.clone());
        let app = test::init_service(
            App::new()
                .app_data(state.clone())
                .app_data(sse_data)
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
async fn get_connected_clients_supports_pagination_filtering_and_validation() {
    let name = "dash_connected_clients";
    let (state, app) = dashboard_app!(name);

    state
        .client_manager
        .register_client(
            ClientType::Sse,
            Some("127.0.0.1".to_string()),
            Some("Chrome/120".to_string()),
        )
        .await;
    state
        .client_manager
        .register_client(
            ClientType::Sse,
            Some("127.0.0.2".to_string()),
            Some("Firefox/130".to_string()),
        )
        .await;
    state
        .client_manager
        .register_client(
            ClientType::Api,
            Some("127.0.0.3".to_string()),
            Some("RustyBot/1.0".to_string()),
        )
        .await;

    let (status, page1) = call_json!(
        &app,
        test::TestRequest::get().uri("/api/dashboard/clients?page=1&limit=2")
    );
    assert_eq!(status, StatusCode::OK, "body={page1}");
    assert_eq!(page1["clients"].as_array().unwrap().len(), 2);
    assert_eq!(page1["pagination"]["total"], 3);
    assert_eq!(page1["pagination"]["total_pages"], 2);

    let (filter_status, filtered) = call_json!(
        &app,
        test::TestRequest::get().uri("/api/dashboard/clients?filter=Firefox")
    );
    assert_eq!(filter_status, StatusCode::OK, "body={filtered}");
    let filtered_clients = filtered["clients"].as_array().unwrap();
    assert_eq!(filtered_clients.len(), 1);
    assert_eq!(filtered_clients[0]["user_agent"], "Firefox/130");

    for bad_uri in [
        "/api/dashboard/clients?page=0",
        "/api/dashboard/clients?limit=0",
    ] {
        let resp = test::call_service(
            &app,
            test::TestRequest::get()
                .uri(bad_uri)
                .insert_header(("X-API-Key", api_key()))
                .to_request(),
        )
        .await;
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST, "uri={bad_uri}");
    }
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn sse_events_endpoint_sends_welcome_and_registers_client() {
    let name = "dash_sse_events";
    let (state, app) = dashboard_app!(name);

    let resp = test::call_service(
        &app,
        test::TestRequest::get()
            .uri("/api/dashboard/events")
            .insert_header(("X-API-Key", api_key()))
            .insert_header((header::USER_AGENT, "TestDashboard/1.0"))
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
    assert_eq!(state.sse_manager.get_active_client_count().await, 1);

    let mut body = resp.into_body();
    let mut accumulated = String::new();
    let read_result = tokio::time::timeout(std::time::Duration::from_secs(2), async {
        for _ in 0..4 {
            if let Some(Ok(chunk)) = std::pin::pin!(futures::stream::poll_fn(|cx| {
                std::pin::Pin::new(&mut body).poll_next(cx)
            }))
            .next()
            .await
            {
                accumulated.push_str(&String::from_utf8_lossy(&chunk));
                if accumulated.contains("Connected to RustyMail SSE") {
                    break;
                }
            }
        }
    })
    .await;
    assert!(
        read_result.is_ok()
            && accumulated.contains("event: welcome")
            && accumulated.contains("Connected to RustyMail SSE")
            && accumulated.contains(r#""reconnect":false"#),
        "expected welcome SSE frame, got: {accumulated:?}"
    );
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn get_available_event_types_lists_all_event_types_and_descriptions() {
    let name = "dash_event_types";
    let (_state, app) = dashboard_app!(name);

    let (status, body) = call_json!(
        &app,
        test::TestRequest::get().uri("/api/dashboard/events/types")
    );
    assert_eq!(status, StatusCode::OK, "body={body}");
    let types: Vec<&str> = body["available_event_types"]
        .as_array()
        .expect("available_event_types array")
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    for expected in [
        "welcome",
        "stats_update",
        "client_connected",
        "client_disconnected",
        "system_alert",
        "configuration_updated",
        "dashboard_event",
    ] {
        assert!(types.contains(&expected), "missing {expected} in {types:?}");
        assert!(
            body["description"][expected]
                .as_str()
                .map(|s| !s.is_empty())
                .unwrap_or(false),
            "missing description for {expected}"
        );
    }
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn client_subscription_endpoints_get_replace_subscribe_unsubscribe_and_validate() {
    let name = "dash_client_subs";
    let (state, app) = dashboard_app!(name);
    let client_id = "sub-client-1";
    let (tx, _rx) = mpsc::channel(8);
    state
        .sse_manager
        .register_client(client_id.to_string(), tx)
        .await;

    // 1. GET initial subscriptions
    let (get_status, initial) = call_json!(
        &app,
        test::TestRequest::get().uri("/api/dashboard/clients/sub-client-1/subscriptions")
    );
    assert_eq!(get_status, StatusCode::OK, "body={initial}");
    assert_eq!(initial["client_id"], client_id);
    assert!(!initial["subscriptions"].as_array().unwrap().is_empty());

    // 2. PUT replaces all subscriptions
    let (put_status, replaced) = call_json!(
        &app,
        test::TestRequest::put()
            .uri("/api/dashboard/clients/sub-client-1/subscriptions")
            .set_json(json!({ "event_types": ["stats_update"] }))
    );
    assert_eq!(put_status, StatusCode::OK, "body={replaced}");
    assert_eq!(replaced["subscriptions"], json!(["stats_update"]));

    // 3. POST subscribe adds one event type
    let (sub_status, _) = call_json!(
        &app,
        test::TestRequest::post()
            .uri("/api/dashboard/clients/sub-client-1/subscribe")
            .set_json(json!({ "event_type": "system_alert" }))
    );
    assert_eq!(sub_status, StatusCode::OK);

    let (_, after_sub) = call_json!(
        &app,
        test::TestRequest::get().uri("/api/dashboard/clients/sub-client-1/subscriptions")
    );
    let subs: Vec<&str> = after_sub["subscriptions"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    assert!(
        subs.contains(&"stats_update") && subs.contains(&"system_alert"),
        "{subs:?}"
    );

    // 4. POST unsubscribe removes one event type
    let (unsub_status, _) = call_json!(
        &app,
        test::TestRequest::post()
            .uri("/api/dashboard/clients/sub-client-1/unsubscribe")
            .set_json(json!({ "event_type": "stats_update" }))
    );
    assert_eq!(unsub_status, StatusCode::OK);

    let (_, after_unsub) = call_json!(
        &app,
        test::TestRequest::get().uri("/api/dashboard/clients/sub-client-1/subscriptions")
    );
    assert_eq!(after_unsub["subscriptions"], json!(["system_alert"]));

    // 5. Invalid event type returns 400
    let bad_event = test::call_service(
        &app,
        test::TestRequest::post()
            .uri("/api/dashboard/clients/sub-client-1/subscribe")
            .insert_header(("X-API-Key", api_key()))
            .set_json(json!({ "event_type": "not_a_real_event" }))
            .to_request(),
    )
    .await;
    assert_eq!(bad_event.status(), StatusCode::BAD_REQUEST);

    // 6. Unknown client returns 404
    let missing_client = test::call_service(
        &app,
        test::TestRequest::get()
            .uri("/api/dashboard/clients/no-such-client/subscriptions")
            .insert_header(("X-API-Key", api_key()))
            .to_request(),
    )
    .await;
    assert_eq!(missing_client.status(), StatusCode::NOT_FOUND);
    cleanup_test_db(name);
}
