// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Real integration tests for `AutodiscoveryService` (autodiscovery.rs) and
//! Microsoft OAuth2 HTTP endpoints (src/dashboard/api/oauth.rs).

use super::fake_imap_server::spawn_fake_imap;
use super::mcp_http::{
    cleanup_test_db, create_test_dashboard_state, register_fake_imap_account, setup_test_env,
};
use actix_web::{test, web, App, HttpRequest, HttpResponse, HttpServer};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rustymail::dashboard::api::routes;
use rustymail::dashboard::services::autodiscovery::{AutodiscoveryError, AutodiscoveryService};
use rustymail::dashboard::services::oauth_config::{OAuthConfig, OAuthProviderConfig};
use rustymail::dashboard::services::oauth_service::OAuthService;
use rustymail::dashboard::services::DashboardState;
use serde_json::{json, Value};
use serial_test::serial;
use std::sync::Arc;

const API_KEY: &str = "test-rustymail-key-2024";

pub(super) struct EnvGuard {
    key: &'static str,
    prev: Option<String>,
}

impl EnvGuard {
    pub(super) fn set(key: &'static str, val: &str) -> Self {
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

pub(super) fn state_with_oauth(
    base: &DashboardState,
    oauth_service: Arc<OAuthService>,
) -> web::Data<DashboardState> {
    web::Data::new(DashboardState {
        client_manager: base.client_manager.clone(),
        metrics_service: base.metrics_service.clone(),
        cache_service: base.cache_service.clone(),
        config_service: base.config_service.clone(),
        ai_service: base.ai_service.clone(),
        email_service: base.email_service.clone(),
        sync_service: base.sync_service.clone(),
        account_service: base.account_service.clone(),
        smtp_service: base.smtp_service.clone(),
        outbox_queue_service: base.outbox_queue_service.clone(),
        sse_manager: base.sse_manager.clone(),
        event_bus: base.event_bus.clone(),
        health_service: base.health_service.clone(),
        config: base.config.clone(),
        imap_session_factory: base.imap_session_factory.clone(),
        jobs: base.jobs.clone(),
        job_persistence: base.job_persistence.clone(),
        oauth_service,
    })
}

fn fake_jwt(email: &str) -> String {
    let header = URL_SAFE_NO_PAD.encode(r#"{"alg":"RS256","typ":"JWT"}"#);
    let payload = URL_SAFE_NO_PAD.encode(format!(r#"{{"preferred_username":"{email}"}}"#));
    format!("{header}.{payload}.sig")
}

#[tokio::test]
#[serial]
async fn autodiscovery_fetch_autoconfig_falls_back_across_urls_and_parses_xml() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = HttpServer::new(|| {
        App::new().default_service(web::to(|req: HttpRequest| async move {
            match req.path() {
                "/404" => HttpResponse::NotFound().finish(),
                "/bad-xml" => HttpResponse::Ok().body("<not valid xml"),
                "/pop-only" => HttpResponse::Ok().body(
                    r#"<clientConfig version="1.1"><emailProvider id="p.test">
                        <incomingServer type="pop3">
                            <hostname>pop.p.test</hostname><port>995</port>
                            <socketType>SSL</socketType><username>%EMAILADDRESS%</username>
                        </incomingServer>
                    </emailProvider></clientConfig>"#,
                ),
                "/valid" => HttpResponse::Ok().body(
                    r#"<clientConfig version="1.1"><emailProvider id="ok.test">
                        <incomingServer type="imap">
                            <hostname>imap.ok.test</hostname><port>993</port>
                            <socketType>SSL</socketType><username>%EMAILADDRESS%</username>
                        </incomingServer>
                        <outgoingServer type="smtp">
                            <hostname>smtp.ok.test</hostname><port>587</port>
                            <socketType>STARTTLS</socketType><username>%EMAILADDRESS%</username>
                        </outgoingServer>
                    </emailProvider></clientConfig>"#,
                ),
                _ => HttpResponse::NotFound().finish(),
            }
        }))
    })
    .listen(listener)
    .unwrap()
    .run();
    tokio::spawn(server);

    let svc = AutodiscoveryService::new().expect("create AutodiscoveryService");

    // Rejects invalid email without '@'
    let bad_email = svc.discover("missing-at-sign").await.unwrap_err();
    assert!(matches!(bad_email, AutodiscoveryError::InvalidEmail(_)));

    // Skips 404, malformed XML, and POP3-only XML, then parses /valid
    let base = format!("http://127.0.0.1:{port}");
    let cfg = svc
        .fetch_autoconfig(
            vec![
                format!("{base}/404"),
                format!("{base}/bad-xml"),
                format!("{base}/pop-only"),
                format!("{base}/valid"),
            ],
            "ok.test",
        )
        .await
        .expect("fallback should succeed on /valid");
    assert_eq!(cfg.imap_host, "imap.ok.test");
    assert_eq!(cfg.imap_port, 993);
    assert!(cfg.imap_use_tls);
    assert!(!cfg.imap_use_starttls);
    assert_eq!(cfg.smtp_host.as_deref(), Some("smtp.ok.test"));
    assert_eq!(cfg.smtp_port, Some(587));
    assert_eq!(cfg.smtp_use_tls, Some(false));
    assert_eq!(cfg.smtp_use_starttls, Some(true));
    assert_eq!(cfg.username_pattern, "%EMAILADDRESS%");

    // When all candidate URLs fail -> NoConfigFound
    let none = svc
        .fetch_autoconfig(
            vec![format!("{base}/404"), format!("{base}/bad-xml")],
            "none.test",
        )
        .await
        .unwrap_err();
    assert!(matches!(none, AutodiscoveryError::NoConfigFound(d) if d == "none.test"));
}

#[tokio::test]
#[serial]
async fn oauth_status_authorize_and_callback_handle_unconfigured_errors_and_success() {
    setup_test_env();
    let name = "oauth_endpoints";
    let base = create_test_dashboard_state(name).await;

    // 1. Unconfigured OAuth -> status=false, authorize=503
    let app_unconf = test::init_service(
        App::new()
            .app_data(base.clone())
            .configure(routes::configure),
    )
    .await;
    let status_resp = test::call_service(
        &app_unconf,
        test::TestRequest::get()
            .uri("/api/dashboard/oauth/status")
            .insert_header(("X-API-Key", API_KEY))
            .to_request(),
    )
    .await;
    assert_eq!(status_resp.status(), 200);
    let body: Value = test::read_body_json(status_resp).await;
    assert_eq!(body["microsoft"], false);

    let auth_503 = test::call_service(
        &app_unconf,
        test::TestRequest::get()
            .uri("/api/dashboard/oauth/microsoft/authorize")
            .insert_header(("X-API-Key", API_KEY))
            .to_request(),
    )
    .await;
    assert_eq!(auth_503.status(), 503);

    // 2. Configured OAuth with stub token server
    let account_email = "oauth-user@example.test";
    let (imap_port, _) = spawn_fake_imap(vec![]).await;
    register_fake_imap_account(&base, account_email, imap_port).await;

    let access_jwt = fake_jwt("someone-else@example.test");
    let token_jwt = fake_jwt(account_email);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let token_port = listener.local_addr().unwrap().port();
    let token_server = HttpServer::new(move || {
        let jwt = token_jwt.clone();
        App::new().default_service(web::to(move || {
            let jwt = jwt.clone();
            async move {
                HttpResponse::Ok().json(json!({
                    "access_token": fake_jwt("someone-else@example.test"),
                    "id_token": jwt,
                    "refresh_token": "stub-refresh-token",
                    "expires_in": 3600,
                    "token_type": "Bearer"
                }))
            }
        }))
    })
    .listen(listener)
    .unwrap()
    .run();
    tokio::spawn(token_server);

    let _token_guard = EnvGuard::set(
        "MICROSOFT_TOKEN_URL",
        &format!("http://127.0.0.1:{token_port}/token"),
    );

    let oauth_svc = Arc::new(OAuthService::new(OAuthConfig {
        microsoft: Some(OAuthProviderConfig {
            client_id: "client-id-123".to_string(),
            client_secret: Some("secret-456".to_string()),
            redirect_base_url: "http://localhost:9439".to_string(),
        }),
    }));
    let state = state_with_oauth(base.as_ref(), oauth_svc);
    let app = test::init_service(
        App::new()
            .app_data(state.clone())
            .configure(routes::configure),
    )
    .await;

    // status -> true
    let st_ok = test::call_service(
        &app,
        test::TestRequest::get()
            .uri("/api/dashboard/oauth/status")
            .insert_header(("X-API-Key", API_KEY))
            .to_request(),
    )
    .await;
    assert_eq!(st_ok.status(), 200);
    let st_body: Value = test::read_body_json(st_ok).await;
    assert_eq!(st_body["microsoft"], true);

    // authorize -> 200 with authorization_url + state
    let auth_ok = test::call_service(
        &app,
        test::TestRequest::get()
            .uri("/api/dashboard/oauth/microsoft/authorize")
            .insert_header(("X-API-Key", API_KEY))
            .to_request(),
    )
    .await;
    assert_eq!(auth_ok.status(), 200);
    let auth_body: Value = test::read_body_json(auth_ok).await;
    let oauth_state = auth_body["state"].as_str().unwrap().to_string();
    assert!(auth_body["authorization_url"]
        .as_str()
        .unwrap()
        .contains("client_id=client-id-123"));

    // callback error paths -> 302 redirect with oauth=error
    for (uri, expected_fragment) in [
        (
            "/api/dashboard/oauth/callback/microsoft?error=access_denied&error_description=Denied",
            "oauth=error&message=Denied",
        ),
        (
            "/api/dashboard/oauth/callback/microsoft",
            "Missing+authorization+code",
        ),
        (
            "/api/dashboard/oauth/callback/microsoft?code=abc",
            "Missing+state+parameter",
        ),
        (
            "/api/dashboard/oauth/callback/microsoft?code=abc&state=bogus",
            "oauth=error&message=Token",
        ),
    ] {
        let resp = test::call_service(
            &app,
            test::TestRequest::get()
                .uri(uri)
                .insert_header(("X-API-Key", API_KEY))
                .to_request(),
        )
        .await;
        assert_eq!(resp.status(), 302, "uri {uri}");
        let loc = resp
            .headers()
            .get("location")
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        assert!(
            loc.contains(expected_fragment),
            "uri {uri}: expected '{expected_fragment}' in '{loc}'"
        );
    }

    // callback happy path -> exchanges code, persists tokens, redirects with oauth=success
    let cb_ok = test::call_service(
        &app,
        test::TestRequest::get()
            .uri(&format!(
                "/api/dashboard/oauth/callback/microsoft?code=auth-code-1&state={oauth_state}"
            ))
            .insert_header(("X-API-Key", API_KEY))
            .to_request(),
    )
    .await;
    assert_eq!(cb_ok.status(), 302);
    let loc = cb_ok
        .headers()
        .get("location")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    assert!(
        loc.contains("oauth=success") && loc.contains("oauth-user%40example.test"),
        "expected success redirect, got '{loc}'"
    );

    // Tokens were persisted to the account
    let updated = state
        .account_service
        .lock()
        .await
        .get_account(account_email)
        .await
        .unwrap();
    assert_eq!(
        updated.oauth_access_token.as_deref(),
        Some(access_jwt.as_str())
    );
    assert_eq!(
        updated.oauth_refresh_token.as_deref(),
        Some("stub-refresh-token")
    );

    cleanup_test_db(name);
}
