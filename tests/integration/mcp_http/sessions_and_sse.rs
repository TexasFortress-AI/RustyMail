// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! MCP over HTTP: session headers, SSE stream + reconnect, and concurrent requests.

use super::*;
use actix_web::body::MessageBody;
use actix_web::http::{header, StatusCode};
use futures::StreamExt;
use std::collections::HashSet;

#[tokio::test]
#[serial]
async fn test_mcp_session_management() {
    setup_test_env();
    let test_name = "mcp_session_mgmt";
    let dashboard_state = create_test_dashboard_state(test_name).await;
    let app = test::init_service(
        App::new()
            .app_data(dashboard_state.clone())
            .configure(rustymail::api::mcp_http::configure_mcp_routes),
    )
    .await;
    let api_key = get_test_api_key();

    let init_req = test::TestRequest::post()
        .uri("/mcp")
        .insert_header(("X-Api-Key", api_key.as_str()))
        .set_json(json!({"jsonrpc": "2.0", "id": 11, "method": "initialize", "params": {}}))
        .to_request();
    let init_resp = test::call_service(&app, init_req).await;
    assert_eq!(init_resp.status(), StatusCode::OK);
    let header_sid = init_resp
        .headers()
        .get("Mcp-Session-Id")
        .and_then(|v| v.to_str().ok())
        .expect("Mcp-Session-Id response header")
        .to_string();
    let init_body: serde_json::Value = test::read_body_json(init_resp).await;
    assert_eq!(init_body["result"]["_meta"]["sessionId"], header_sid);

    let list_req = test::TestRequest::post()
        .uri("/mcp")
        .insert_header(("X-Api-Key", api_key.as_str()))
        .insert_header(("Mcp-Session-Id", header_sid.as_str()))
        .set_json(json!({"jsonrpc": "2.0", "id": 12, "method": "tools/list", "params": {}}))
        .to_request();
    let list_resp = test::call_service(&app, list_req).await;
    assert_eq!(list_resp.status(), StatusCode::OK);
    let list_body: serde_json::Value = test::read_body_json(list_resp).await;
    assert!(list_body["result"]["tools"].is_array());

    let notif_req = test::TestRequest::post()
        .uri("/mcp")
        .insert_header(("X-Api-Key", api_key.as_str()))
        .insert_header(("Mcp-Session-Id", header_sid.as_str()))
        .set_json(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))
        .to_request();
    let notif_resp = test::call_service(&app, notif_req).await;
    assert_eq!(notif_resp.status(), StatusCode::NO_CONTENT);
    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn test_mcp_sse_stream_connection() {
    setup_test_env();
    let test_name = "mcp_sse_stream";
    let dashboard_state = create_test_dashboard_state(test_name).await;
    let app = test::init_service(
        App::new()
            .app_data(dashboard_state.clone())
            .configure(rustymail::api::mcp_http::configure_mcp_routes),
    )
    .await;
    let api_key = get_test_api_key();

    let req = test::TestRequest::get()
        .uri("/mcp")
        .insert_header(("X-Api-Key", api_key.as_str()))
        .insert_header((header::ACCEPT, "text/event-stream"))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(
        resp.headers()
            .get(header::CACHE_CONTROL)
            .and_then(|v| v.to_str().ok()),
        Some("no-cache")
    );
    let sid = resp
        .headers()
        .get("Mcp-Session-Id")
        .and_then(|v| v.to_str().ok())
        .expect("Mcp-Session-Id header")
        .to_string();

    let mut body = resp.into_body();
    let first_chunk = std::pin::pin!(futures::stream::poll_fn(|cx| {
        std::pin::Pin::new(&mut body).poll_next(cx)
    }))
    .next()
    .await
    .expect("initial SSE chunk")
    .expect("SSE bytes");
    let text = String::from_utf8(first_chunk.to_vec()).unwrap();
    assert_eq!(text, format!(": connected {sid}\n\n"));
    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn test_mcp_sse_reconnection() {
    setup_test_env();
    let test_name = "mcp_sse_reconnect";
    let dashboard_state = create_test_dashboard_state(test_name).await;
    let app = test::init_service(
        App::new()
            .app_data(dashboard_state.clone())
            .configure(rustymail::api::mcp_http::configure_mcp_routes),
    )
    .await;
    let api_key = get_test_api_key();

    let first_req = test::TestRequest::get()
        .uri("/mcp")
        .insert_header(("X-Api-Key", api_key.as_str()))
        .insert_header((header::ACCEPT, "text/event-stream"))
        .to_request();
    let first_resp = test::call_service(&app, first_req).await;
    assert_eq!(first_resp.status(), StatusCode::OK);
    let sid = first_resp
        .headers()
        .get("Mcp-Session-Id")
        .and_then(|v| v.to_str().ok())
        .expect("session ID")
        .to_string();
    drop(first_resp);

    let reconnect_req = test::TestRequest::get()
        .uri("/mcp")
        .insert_header(("X-Api-Key", api_key.as_str()))
        .insert_header((header::ACCEPT, "text/event-stream"))
        .insert_header(("Mcp-Session-Id", sid.as_str()))
        .insert_header(("Last-Event-ID", "0"))
        .to_request();
    let reconnect_resp = test::call_service(&app, reconnect_req).await;
    assert_eq!(reconnect_resp.status(), StatusCode::OK);
    assert_eq!(
        reconnect_resp
            .headers()
            .get("Mcp-Session-Id")
            .and_then(|v| v.to_str().ok()),
        Some(sid.as_str())
    );
    let mut body = reconnect_resp.into_body();
    let first_chunk = std::pin::pin!(futures::stream::poll_fn(|cx| {
        std::pin::Pin::new(&mut body).poll_next(cx)
    }))
    .next()
    .await
    .expect("reconnected SSE chunk")
    .expect("SSE bytes");
    let text = String::from_utf8(first_chunk.to_vec()).unwrap();
    assert_eq!(text, format!(": reconnected {sid}\n\n"));
    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn test_mcp_concurrent_requests() {
    setup_test_env();
    let test_name = "mcp_concurrent";
    let dashboard_state = create_test_dashboard_state(test_name).await;
    let app = test::init_service(
        App::new()
            .app_data(dashboard_state.clone())
            .configure(rustymail::api::mcp_http::configure_mcp_routes),
    )
    .await;
    let api_key = get_test_api_key();

    let futs = (1..=10).map(|id| {
        let req = test::TestRequest::post()
            .uri("/mcp")
            .insert_header(("X-Api-Key", api_key.as_str()))
            .set_json(json!({"jsonrpc": "2.0", "id": id, "method": "initialize", "params": {}}))
            .to_request();
        async {
            let resp = test::call_service(&app, req).await;
            let status = resp.status();
            let body: serde_json::Value = test::read_body_json(resp).await;
            (status, body)
        }
    });
    let results = futures::future::join_all(futs).await;
    let mut session_ids = HashSet::new();
    for (idx, (status, body)) in results.into_iter().enumerate() {
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["id"], idx + 1);
        let sid = body["result"]["_meta"]["sessionId"]
            .as_str()
            .expect("sessionId")
            .to_string();
        assert!(session_ids.insert(sid), "duplicate session ID returned");
    }
    assert_eq!(session_ids.len(), 10);
    cleanup_test_db(test_name);
}
