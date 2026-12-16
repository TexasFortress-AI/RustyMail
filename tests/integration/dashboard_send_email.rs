// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! POST /api/dashboard/emails/send, end to end against the real route. The
//! route checks the request and queues the message in the Outbox for the
//! background worker; it never talks to an SMTP server itself. So each test
//! reads the queue back: a valid request queues exactly the message asked
//! for, and an invalid one queues nothing.

use super::mcp_http::{cleanup_test_db, create_test_dashboard_state, setup_test_env};
use actix_web::{test, web, App};
use rustymail::dashboard::services::{DashboardState, OutboxQueueItem, OutboxStatus};
use serde_json::{json, Value};
use serial_test::serial;

const SENDER: &str = "sender@example.test";

fn api_key() -> String {
    std::env::var("RUSTYMAIL_API_KEY").expect("setup_test_env sets RUSTYMAIL_API_KEY")
}

macro_rules! post {
    ($app:expr, $uri:expr, $body:expr) => {{
        let request = test::TestRequest::post()
            .uri($uri)
            .insert_header(("X-API-Key", api_key()))
            .set_json($body)
            .to_request();
        let response = test::call_service($app, request).await;
        let status = response.status().as_u16();
        let body: Value = test::read_body_json(response).await;
        (status, body)
    }};
}

/// The dashboard routes over a fresh test state with one sending account.
macro_rules! app_with_sender {
    ($test_name:expr) => {{
        setup_test_env();
        let state: web::Data<DashboardState> = create_test_dashboard_state($test_name).await;
        let app = test::init_service(
            App::new()
                .app_data(state.clone())
                .configure(rustymail::dashboard::api::init_routes),
        )
        .await;
        let (status, body) = post!(&app, "/api/dashboard/accounts", json!({
            "display_name": "Sender", "email_address": SENDER,
            "imap_host": "imap.example.test", "imap_port": 993, "imap_user": SENDER,
            "imap_pass": "pw", "imap_use_tls": true,
            "smtp_host": "smtp.example.test", "smtp_port": 587, "smtp_user": SENDER,
            "smtp_pass": "pw", "validate_connection": false
        }));
        assert_eq!(status, 200, "creating the sending account: {}", body);
        (app, state)
    }};
}

async fn queued(state: &web::Data<DashboardState>) -> Vec<OutboxQueueItem> {
    state
        .outbox_queue_service
        .get_by_account(SENDER)
        .await
        .expect("read the outbox queue")
}

#[actix_web::test]
#[serial]
async fn a_valid_message_is_queued_exactly_as_asked() {
    let name = "send_valid";
    let (app, state) = app_with_sender!(name);
    let (status, body) = post!(
        &app,
        &format!("/api/dashboard/emails/send?account_email={}", SENDER),
        json!({
            "to": ["to@example.test"],
            "cc": ["cc@example.test"],
            "bcc": ["bcc@example.test"],
            "subject": "Quarterly numbers",
            "body": "Plain text body",
            "body_html": "<p>HTML body</p>"
        })
    );
    assert_eq!(status, 200, "{}", body);
    assert_eq!(body["success"], true);

    let id = body["queue_id"].as_i64().unwrap();
    let check = || {
        test::TestRequest::get()
            .uri(&format!(
                "/api/dashboard/emails/send/{id}?account_email={SENDER}"
            ))
            .insert_header(("X-API-Key", api_key()))
            .to_request()
    };
    let status: String = test::call_and_read_body_json(&app, check()).await;
    assert_eq!(status, "pending");
    let items = queued(&state).await;
    assert_eq!(items.len(), 1, "exactly one message is queued");
    let item = &items[0];
    assert_eq!(item.to_addresses, vec!["to@example.test"]);
    assert_eq!(
        item.cc_addresses.as_deref(),
        Some(&["cc@example.test".to_string()][..])
    );
    assert_eq!(
        item.bcc_addresses.as_deref(),
        Some(&["bcc@example.test".to_string()][..])
    );
    assert_eq!(item.subject, "Quarterly numbers");
    assert_eq!(item.body_text, "Plain text body");
    assert_eq!(item.body_html.as_deref(), Some("<p>HTML body</p>"));
    assert!(
        matches!(item.status, OutboxStatus::Pending),
        "queued, not yet sent"
    );
    assert!(!item.smtp_sent, "the route itself sends nothing");

    let raw = String::from_utf8_lossy(&item.raw_email_bytes);
    assert!(
        raw.contains("Subject: Quarterly numbers"),
        "the built message has the subject"
    );
    assert!(
        raw.contains(SENDER),
        "the built message is from the chosen account"
    );
    assert!(
        !raw.contains("bcc@example.test"),
        "Bcc recipients are not written into the message"
    );
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn the_sending_account_must_be_named() {
    let name = "send_no_account";
    let (app, state) = app_with_sender!(name);
    let (status, _) = post!(
        &app,
        "/api/dashboard/emails/send",
        json!({
            "to": ["to@example.test"], "subject": "S", "body": "B"
        })
    );
    assert_eq!(status, 400, "without account_email the request is refused");
    assert!(queued(&state).await.is_empty(), "nothing is queued");
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn an_unknown_sending_account_is_not_found() {
    let name = "send_unknown_account";
    let (app, state) = app_with_sender!(name);
    let (status, body) = post!(
        &app,
        "/api/dashboard/emails/send?account_email=nobody@example.test",
        json!({
            "to": ["to@example.test"], "subject": "S", "body": "B"
        })
    );
    assert_eq!(status, 404, "{}", body);
    assert!(queued(&state).await.is_empty(), "nothing is queued");
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn invalid_addresses_are_refused_and_nothing_is_queued() {
    let name = "send_bad_addresses";
    let (app, state) = app_with_sender!(name);
    for (field, value) in [
        ("to", json!(["not an address"])),
        ("cc", json!(["also not"])),
        ("bcc", json!(["@nope"])),
    ] {
        let mut request = json!({"to": ["to@example.test"], "subject": "S", "body": "B"});
        request[field] = value;
        let (status, body) = post!(
            &app,
            &format!("/api/dashboard/emails/send?account_email={}", SENDER),
            request
        );
        assert_eq!(
            status, 400,
            "an invalid {} address is refused: {}",
            field, body
        );
    }
    assert!(queued(&state).await.is_empty(), "nothing is queued");
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn deleting_for_an_unknown_account_is_not_found() {
    // The account is looked up before any IMAP connection, so no mail is touched.
    let name = "delete_unknown_account";
    let (app, _state) = app_with_sender!(name);
    let (status, body) = post!(
        &app,
        "/api/dashboard/emails/delete",
        json!({
            "folder": "INBOX", "uids": [1], "account_email": "nobody@example.test"
        })
    );
    assert_eq!(status, 404, "{}", body);
    cleanup_test_db(name);
}
