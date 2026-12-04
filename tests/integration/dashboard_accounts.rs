// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The dashboard's account endpoints, end to end against the real routes:
//! create, read, list, update, set default, read the default, delete. Each
//! test uses its own accounts file; no mail server is contacted except a
//! closed local port, to check that a failed connection test saves nothing.

use super::mcp_http::{cleanup_test_db, create_test_dashboard_state, setup_test_env};
use actix_web::{test, App};
use serde_json::{json, Value};
use serial_test::serial;

fn api_key() -> String {
    std::env::var("RUSTYMAIL_API_KEY").expect("setup_test_env sets RUSTYMAIL_API_KEY")
}

fn new_account(email: &str, name: &str) -> Value {
    json!({
        "display_name": name,
        "email_address": email,
        "imap_host": "imap.example.test",
        "imap_port": 993,
        "imap_user": email,
        "imap_pass": "secret-imap-password",
        "imap_use_tls": true,
        "smtp_host": "smtp.example.test",
        "smtp_port": 587,
        "smtp_user": email,
        "smtp_pass": "secret-smtp-password",
        "validate_connection": false
    })
}

/// Sends one request to the dashboard routes and returns the status and JSON body.
macro_rules! call {
    ($app:expr, $req:expr) => {{
        let response = test::call_service(
            $app,
            $req.insert_header(("X-API-Key", api_key())).to_request(),
        )
        .await;
        let status = response.status().as_u16();
        let body: Value = test::read_body_json(response).await;
        (status, body)
    }};
}

macro_rules! dashboard_app {
    ($test_name:expr) => {{
        setup_test_env();
        let state = create_test_dashboard_state($test_name).await;
        test::init_service(
            App::new()
                .app_data(state)
                .configure(rustymail::dashboard::api::init_routes),
        )
        .await
    }};
}

fn accounts_file(test_name: &str) -> String {
    std::fs::read_to_string(format!("test_data/mcp_{}_accounts.json", test_name))
        .unwrap_or_default()
}

#[actix_web::test]
#[serial]
async fn created_accounts_are_saved_listed_and_read_back() {
    let name = "dash_accounts_create";
    let app = dashboard_app!(name);

    let (status, body) = call!(
        &app,
        test::TestRequest::post()
            .uri("/api/dashboard/accounts")
            .set_json(new_account("one@example.test", "One"))
    );
    assert_eq!(status, 200, "{}", body);
    assert_eq!(body["success"], true);
    assert_eq!(body["account"]["email_address"], "one@example.test");
    assert_eq!(body["account"]["id"], "one@example.test");
    assert!(
        accounts_file(name).contains("one@example.test"),
        "the account is written to accounts.json"
    );

    let (status, body) = call!(
        &app,
        test::TestRequest::get().uri("/api/dashboard/accounts")
    );
    assert_eq!(status, 200);
    let emails: Vec<&str> = body["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|a| a["email_address"].as_str())
        .collect();
    assert!(emails.contains(&"one@example.test"), "{:?}", emails);

    let (status, body) = call!(
        &app,
        test::TestRequest::get().uri("/api/dashboard/accounts/one@example.test")
    );
    assert_eq!(status, 200, "{}", body);
    assert_eq!(body["account"]["account_name"], "One");
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn responses_never_include_passwords() {
    let name = "dash_accounts_secrets";
    let app = dashboard_app!(name);
    let (_, created) = call!(
        &app,
        test::TestRequest::post()
            .uri("/api/dashboard/accounts")
            .set_json(new_account("two@example.test", "Two"))
    );
    let (_, listed) = call!(
        &app,
        test::TestRequest::get().uri("/api/dashboard/accounts")
    );
    let (_, read) = call!(
        &app,
        test::TestRequest::get().uri("/api/dashboard/accounts/two@example.test")
    );
    for body in [created, listed, read] {
        let text = body.to_string();
        assert!(
            !text.contains("secret-imap-password") && !text.contains("secret-smtp-password"),
            "a password was returned: {}",
            text
        );
    }
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn updates_change_the_saved_account() {
    let name = "dash_accounts_update";
    let app = dashboard_app!(name);
    call!(
        &app,
        test::TestRequest::post()
            .uri("/api/dashboard/accounts")
            .set_json(new_account("three@example.test", "Three"))
    );

    let (status, body) = call!(
        &app,
        test::TestRequest::put()
            .uri("/api/dashboard/accounts/three@example.test")
            .set_json(json!({"display_name": "Renamed"}))
    );
    assert_eq!(status, 200, "{}", body);
    let (_, body) = call!(
        &app,
        test::TestRequest::get().uri("/api/dashboard/accounts/three@example.test")
    );
    assert_eq!(body["account"]["account_name"], "Renamed");
    assert!(
        accounts_file(name).contains("Renamed"),
        "the change is written to accounts.json"
    );

    let (status, _) = call!(
        &app,
        test::TestRequest::put()
            .uri("/api/dashboard/accounts/nobody@example.test")
            .set_json(json!({"display_name": "X"}))
    );
    assert_eq!(status, 404, "updating an unknown account is a 404");
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn exactly_one_account_is_the_default_and_it_can_be_read() {
    let name = "dash_accounts_default";
    let app = dashboard_app!(name);
    call!(
        &app,
        test::TestRequest::post()
            .uri("/api/dashboard/accounts")
            .set_json(new_account("four@example.test", "Four"))
    );
    call!(
        &app,
        test::TestRequest::post()
            .uri("/api/dashboard/accounts")
            .set_json(new_account("five@example.test", "Five"))
    );

    let (status, body) = call!(
        &app,
        test::TestRequest::post().uri("/api/dashboard/accounts/five@example.test/default")
    );
    assert_eq!(status, 200, "{}", body);
    let (_, body) = call!(
        &app,
        test::TestRequest::get().uri("/api/dashboard/accounts")
    );
    let defaults: Vec<&str> = body["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["is_default"] == true)
        .filter_map(|a| a["email_address"].as_str())
        .collect();
    assert_eq!(
        defaults,
        vec!["five@example.test"],
        "only the chosen account is the default"
    );

    let (status, body) = call!(
        &app,
        test::TestRequest::get().uri("/api/dashboard/accounts/default")
    );
    assert_eq!(status, 200, "{}", body);
    assert_eq!(body["account"]["email_address"], "five@example.test");
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn deleted_accounts_are_gone() {
    let name = "dash_accounts_delete";
    let app = dashboard_app!(name);
    call!(
        &app,
        test::TestRequest::post()
            .uri("/api/dashboard/accounts")
            .set_json(new_account("six@example.test", "Six"))
    );

    let (status, body) = call!(
        &app,
        test::TestRequest::delete().uri("/api/dashboard/accounts/six@example.test")
    );
    assert_eq!(status, 200, "{}", body);
    let (status, _) = call!(
        &app,
        test::TestRequest::get().uri("/api/dashboard/accounts/six@example.test")
    );
    assert_eq!(status, 404);
    let (_, body) = call!(
        &app,
        test::TestRequest::get().uri("/api/dashboard/accounts")
    );
    assert!(!body.to_string().contains("six@example.test"));
    assert!(
        !accounts_file(name).contains("six@example.test"),
        "the account is removed from accounts.json"
    );
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn a_failed_connection_test_saves_nothing() {
    let name = "dash_accounts_validate";
    let app = dashboard_app!(name);
    // A closed local port: the connection test fails at once.
    let closed_port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let mut account = new_account("seven@example.test", "Seven");
    account["imap_host"] = json!("127.0.0.1");
    account["imap_port"] = json!(closed_port);
    account["validate_connection"] = json!(true);

    let (status, body) = call!(
        &app,
        test::TestRequest::post()
            .uri("/api/dashboard/accounts")
            .set_json(account)
    );
    assert_eq!(status, 400, "{}", body);
    let (status, _) = call!(
        &app,
        test::TestRequest::get().uri("/api/dashboard/accounts/seven@example.test")
    );
    assert_eq!(status, 404, "nothing was saved");
    cleanup_test_db(name);
}
