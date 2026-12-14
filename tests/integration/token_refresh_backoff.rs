// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The token refresh worker checks OAuth accounts every few minutes. When a
//! refresh fails (a revoked refresh token, say) it must back off, not ask the
//! identity provider again on every pass.

use super::mcp_http::{cleanup_test_db, create_test_dashboard_state, setup_test_env};
use rustymail::dashboard::services::account::Account;
use rustymail::dashboard::services::oauth_config::{OAuthConfig, OAuthProviderConfig};
use rustymail::dashboard::services::{OAuthService, TokenRefreshWorker};
use serial_test::serial;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// A token endpoint that counts requests, refuses the first `refusals`, then
/// grants tokens that expire at once (so the next pass refreshes again).
async fn token_endpoint(refusals: usize) -> (String, Arc<AtomicUsize>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/token", listener.local_addr().unwrap());
    let requests = Arc::new(AtomicUsize::new(0));
    let counter = requests.clone();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let seen = counter.fetch_add(1, Ordering::SeqCst);
            let mut buffer = [0u8; 4096];
            let _ = socket.read(&mut buffer).await;
            let (status, body) = if seen < refusals {
                ("400 Bad Request", r#"{"error":"invalid_grant"}"#)
            } else {
                (
                    "200 OK",
                    r#"{"access_token":"fresh","token_type":"Bearer","expires_in":0}"#,
                )
            };
            let reply = format!(
                "HTTP/1.1 {}\r\nContent-Type: application/json\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n{}",
                status,
                body.len(),
                body
            );
            let _ = socket.write_all(reply.as_bytes()).await;
        }
    });
    (url, requests)
}

/// Removes the test's environment overrides when the test ends, pass or fail.
struct EnvOverrides;
impl Drop for EnvOverrides {
    fn drop(&mut self) {
        std::env::remove_var("MICROSOFT_TOKEN_URL");
        std::env::remove_var("FAILURE_BACKOFF_BASE_SECONDS");
    }
}

fn worker_for(
    state: &actix_web::web::Data<rustymail::dashboard::services::DashboardState>,
) -> TokenRefreshWorker {
    let oauth = OAuthService::new(OAuthConfig {
        microsoft: Some(OAuthProviderConfig {
            client_id: "client".to_string(),
            client_secret: Some("secret".to_string()),
            redirect_base_url: "http://127.0.0.1".to_string(),
        }),
    });
    TokenRefreshWorker::new(state.account_service.clone(), Arc::new(oauth))
}

fn oauth_account(email: &str) -> Account {
    Account {
        email_address: email.to_string(),
        id: email.to_string(),
        display_name: "OAuth Tester".to_string(),
        provider_type: None,
        imap_host: "127.0.0.1".to_string(),
        imap_port: 993,
        imap_user: email.to_string(),
        imap_pass: String::new(),
        imap_use_tls: true,
        imap_use_starttls: false,
        smtp_host: None,
        smtp_port: None,
        smtp_user: None,
        smtp_pass: None,
        smtp_use_tls: None,
        smtp_use_starttls: None,
        is_active: true,
        is_default: true,
        connection_status: None,
        oauth_provider: Some("microsoft".to_string()),
        oauth_access_token: Some("expired-access".to_string()),
        oauth_refresh_token: Some("revoked-refresh".to_string()),
        oauth_token_expiry: Some(0),
    }
}

#[tokio::test]
#[serial]
async fn a_failed_refresh_is_not_retried_on_the_next_pass() {
    setup_test_env();
    let name = "token_refresh_backoff";
    let state = create_test_dashboard_state(name).await;
    let (url, requests) = token_endpoint(usize::MAX).await;
    std::env::set_var("MICROSOFT_TOKEN_URL", &url);
    let _restore = EnvOverrides;
    state
        .account_service
        .lock()
        .await
        .create_account(oauth_account("revoked@example.test"))
        .await
        .expect("register the OAuth account");
    let worker = worker_for(&state);

    worker.check_and_refresh_all().await;
    assert_eq!(
        requests.load(Ordering::SeqCst),
        1,
        "the first pass asks for a new token"
    );

    worker.check_and_refresh_all().await;
    assert_eq!(
        requests.load(Ordering::SeqCst),
        1,
        "right after a refused refresh, the next pass backs off instead of asking again"
    );
    cleanup_test_db(name);
}

#[tokio::test]
#[serial]
async fn a_successful_refresh_clears_the_backoff() {
    setup_test_env();
    let name = "token_refresh_backoff_reset";
    let state = create_test_dashboard_state(name).await;
    let (url, requests) = token_endpoint(1).await;
    std::env::set_var("MICROSOFT_TOKEN_URL", &url);
    std::env::set_var("FAILURE_BACKOFF_BASE_SECONDS", "1");
    let _restore = EnvOverrides;
    state
        .account_service
        .lock()
        .await
        .create_account(oauth_account("recovers@example.test"))
        .await
        .expect("register the OAuth account");
    let worker = worker_for(&state);

    worker.check_and_refresh_all().await; // refused: backs off for 1 second
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    worker.check_and_refresh_all().await; // granted, but expires at once
    assert_eq!(
        requests.load(Ordering::SeqCst),
        2,
        "the retry after the wait is granted"
    );

    worker.check_and_refresh_all().await;
    assert_eq!(
        requests.load(Ordering::SeqCst),
        3,
        "after a success there is no backoff left, so the expired token is refreshed at once"
    );
    cleanup_test_db(name);
}
