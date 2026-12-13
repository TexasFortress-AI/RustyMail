// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Adding a new Microsoft account from the dashboard. Microsoft refuses a password on
//! Outlook.com and Hotmail, so the account is saved without one and then signed in, and
//! the access token it gets back is not a JWT the address could be read from.

use super::autodiscovery_and_oauth::{state_with_oauth, EnvGuard};
use super::fake_imap_server::spawn_fake_imap;
use super::mcp_http::{cleanup_test_db, create_test_dashboard_state, setup_test_env};
use actix_web::{test, web, App, HttpResponse, HttpServer};
use rustymail::dashboard::api::routes;
use rustymail::dashboard::services::oauth_config::{
    OAuthConfig, OAuthProviderConfig, MICROSOFT_PROVIDER,
};
use rustymail::dashboard::services::oauth_service::OAuthService;
use serde_json::{json, Value};
use serial_test::serial;
use std::sync::Arc;

const API_KEY: &str = "test-rustymail-key-2024";
const EMAIL: &str = "new-user@hotmail.test";
/// Shaped like an Outlook.com access token: one opaque string, not three JWT parts.
const OPAQUE_TOKEN: &str = "EwBIA8l6BAAUopaqueOutlookDotComToken";

/// A stand-in for Microsoft's token endpoint that hands out `OPAQUE_TOKEN`.
async fn spawn_token_server() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = HttpServer::new(|| {
        App::new().default_service(web::to(|| async {
            HttpResponse::Ok().json(json!({
                "access_token": OPAQUE_TOKEN,
                "refresh_token": "stub-refresh-token",
                "expires_in": 3600,
                "token_type": "Bearer"
            }))
        }))
    })
    .listen(listener)
    .unwrap()
    .run();
    tokio::spawn(server);
    port
}

/// A stand-in for Microsoft's token endpoint as it treats a desktop registration: a
/// request that carries a client secret is refused.
async fn spawn_desktop_registration_token_server() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = HttpServer::new(|| {
        App::new().default_service(web::to(|form: web::Bytes| async move {
            if String::from_utf8_lossy(&form).contains("client_secret") {
                return HttpResponse::Unauthorized().json(json!({"error": "invalid_client"}));
            }
            HttpResponse::Ok().json(json!({
                "access_token": OPAQUE_TOKEN,
                "refresh_token": "stub-refresh-token",
                "expires_in": 3600,
                "token_type": "Bearer"
            }))
        }))
    })
    .listen(listener)
    .unwrap()
    .run();
    tokio::spawn(server);
    port
}

fn oauth_service(client_secret: Option<&str>) -> OAuthService {
    OAuthService::new(OAuthConfig {
        microsoft: Some(OAuthProviderConfig {
            client_id: "client-id-123".to_string(),
            client_secret: client_secret.map(str::to_string),
            redirect_base_url: "http://localhost:9439".to_string(),
        }),
    })
}

#[tokio::test]
#[serial]
async fn a_desktop_registration_signs_in_and_refreshes_without_a_secret() {
    let token_port = spawn_desktop_registration_token_server().await;
    let _token_url = EnvGuard::set(
        "MICROSOFT_TOKEN_URL",
        &format!("http://127.0.0.1:{token_port}/token"),
    );

    let without_secret = oauth_service(None);
    let (_, state) = without_secret.generate_microsoft_auth_url().await.unwrap();
    let tokens = without_secret.exchange_code(&state, "auth-code-1").await;
    assert_eq!(tokens.unwrap().access_token, OPAQUE_TOKEN);
    let refreshed = without_secret.refresh_token("stub-refresh-token").await;
    assert_eq!(refreshed.unwrap().access_token, OPAQUE_TOKEN);

    // The stand-in does tell the two apart: a secret is still sent when there is one.
    let with_secret = oauth_service(Some("secret-456"));
    let (_, state) = with_secret.generate_microsoft_auth_url().await.unwrap();
    assert!(with_secret
        .exchange_code(&state, "auth-code-2")
        .await
        .is_err());
    assert!(with_secret
        .refresh_token("stub-refresh-token")
        .await
        .is_err());
}

fn new_account(imap_port: u16, oauth_provider: Option<&str>) -> Value {
    json!({
        "account_name": "New user",
        "email_address": EMAIL,
        "imap_host": "127.0.0.1",
        "imap_port": imap_port,
        "imap_user": EMAIL,
        "imap_pass": "",
        "imap_use_tls": true,
        "is_default": true,
        "oauth_provider": oauth_provider,
    })
}

#[tokio::test]
#[serial]
async fn a_new_microsoft_account_is_saved_without_a_password_then_signed_in() {
    setup_test_env();
    let name = "microsoft_sign_in";
    let base = create_test_dashboard_state(name).await;
    let _certs = EnvGuard::set("RUSTYMAIL_ALLOW_INVALID_MAIL_CERTS", "true");
    let token_port = spawn_token_server().await;
    let _token_url = EnvGuard::set(
        "MICROSOFT_TOKEN_URL",
        &format!("http://127.0.0.1:{token_port}/token"),
    );
    let (imap_port, _) = spawn_fake_imap(vec![]).await;

    let oauth = Arc::new(OAuthService::new(OAuthConfig {
        microsoft: Some(OAuthProviderConfig {
            client_id: "client-id-123".to_string(),
            client_secret: Some("secret-456".to_string()),
            redirect_base_url: "http://localhost:9439".to_string(),
        }),
    }));
    let state = state_with_oauth(base.as_ref(), oauth);
    let app = test::init_service(
        App::new()
            .app_data(state.clone())
            .configure(routes::configure),
    )
    .await;
    let post_account = |body: Value| {
        test::TestRequest::post()
            .uri("/api/dashboard/accounts")
            .insert_header(("X-API-Key", API_KEY))
            .set_json(body)
            .to_request()
    };

    // A provider the server cannot sign in is refused, and nothing is saved.
    let refused =
        test::call_service(&app, post_account(new_account(imap_port, Some("other")))).await;
    assert_eq!(refused.status(), 400);

    // Saved with no password and no connection test: it has no token yet.
    let created = test::call_service(
        &app,
        post_account(new_account(imap_port, Some(MICROSOFT_PROVIDER))),
    )
    .await;
    assert_eq!(created.status(), 200);
    let saved = state.account_service.lock().await.get_account(EMAIL).await;
    let saved = saved.expect("the account was saved");
    assert_eq!(saved.oauth_provider.as_deref(), Some(MICROSOFT_PROVIDER));
    assert_eq!(saved.oauth_access_token, None);

    // The dashboard names the account when it starts the sign-in.
    let authorize = test::call_service(
        &app,
        test::TestRequest::get()
            .uri("/api/dashboard/oauth/microsoft/authorize?email=new-user%40hotmail.test")
            .insert_header(("X-API-Key", API_KEY))
            .to_request(),
    )
    .await;
    assert_eq!(authorize.status(), 200);
    let body: Value = test::read_body_json(authorize).await;
    let url = body["authorization_url"].as_str().unwrap();
    assert!(url.contains("login_hint=new-user%40hotmail.test"), "{url}");
    let oauth_state = body["state"].as_str().unwrap();

    // The token says nothing readable about whose it is; the named account receives it.
    let callback = test::call_service(
        &app,
        test::TestRequest::get()
            .uri(&format!(
                "/api/dashboard/oauth/callback/microsoft?code=auth-code-1&state={oauth_state}"
            ))
            .to_request(),
    )
    .await;
    assert_eq!(callback.status(), 302);
    let location = callback
        .headers()
        .get("location")
        .unwrap()
        .to_str()
        .unwrap();
    assert!(
        location.contains("oauth=success") && location.contains("new-user%40hotmail.test"),
        "expected a success redirect, got '{location}'"
    );
    let signed_in = state.account_service.lock().await.get_account(EMAIL).await;
    let signed_in = signed_in.unwrap();
    assert_eq!(signed_in.oauth_access_token.as_deref(), Some(OPAQUE_TOKEN));
    assert_eq!(
        signed_in.oauth_refresh_token.as_deref(),
        Some("stub-refresh-token")
    );

    cleanup_test_db(name);
}
