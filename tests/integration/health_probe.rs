// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `GET /health` is the liveness probe that the Dockerfile, the compose files
//! and the deploy script call. It must answer 200, without the API key.

use super::mcp_http::{cleanup_test_db, create_test_dashboard_state, setup_test_env};
use actix_web::{test, App};
use serial_test::serial;

#[actix_web::test]
#[serial]
async fn bare_health_answers_alive_without_a_key() {
    setup_test_env();
    let state = create_test_dashboard_state("health_probe").await;
    let app = test::init_service(
        App::new()
            .app_data(state)
            .configure(rustymail::dashboard::api::init_routes),
    )
    .await;

    for path in ["/health", "/health/live"] {
        let response =
            test::call_service(&app, test::TestRequest::get().uri(path).to_request()).await;
        assert_eq!(response.status(), 200, "{}", path);
        let body: serde_json::Value = test::read_body_json(response).await;
        assert_eq!(body["status"], "alive", "{}", path);
    }

    cleanup_test_db("health_probe");
}
