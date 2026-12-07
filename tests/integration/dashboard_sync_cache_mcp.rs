// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Real integration tests for Dashboard cached emails, sync status/trigger, and MCP tool endpoints.

use super::mcp_http::{cleanup_test_db, create_test_dashboard_state, setup_test_env};
use actix_web::{http::StatusCode, test, App};
use rustymail::dashboard::services::account::Account;
use rustymail::dashboard::services::cache::SyncStatus;
use rustymail::imap::types::{Address, Email, Envelope};
use serde_json::{json, Value};
use serial_test::serial;
use std::path::PathBuf;

fn api_key() -> String {
    std::env::var("RUSTYMAIL_API_KEY").expect("setup_test_env sets RUSTYMAIL_API_KEY")
}

struct SyncBinEnvGuard {
    prev_bin: Option<String>,
    prev_wait: Option<String>,
}
impl SyncBinEnvGuard {
    fn new() -> Self {
        let guard = Self {
            prev_bin: std::env::var("RUSTYMAIL_SYNC_BINARY").ok(),
            prev_wait: std::env::var("RUSTYMAIL_SYNC_CHECK_WAIT_MS").ok(),
        };
        std::env::set_var("RUSTYMAIL_SYNC_CHECK_WAIT_MS", "2000");
        guard
    }
}
impl Drop for SyncBinEnvGuard {
    fn drop(&mut self) {
        match &self.prev_bin {
            Some(prev) => std::env::set_var("RUSTYMAIL_SYNC_BINARY", prev),
            None => std::env::remove_var("RUSTYMAIL_SYNC_BINARY"),
        }
        match &self.prev_wait {
            Some(prev) => std::env::set_var("RUSTYMAIL_SYNC_CHECK_WAIT_MS", prev),
            None => std::env::remove_var("RUSTYMAIL_SYNC_CHECK_WAIT_MS"),
        }
    }
}

fn write_fake_sync_script(
    dir: &std::path::Path,
    name: &str,
    exit_code: i32,
    log_path: &std::path::Path,
) -> PathBuf {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let script_path = dir.join(format!("{name}.sh"));
        let content = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" > \"{}\"\nexit {exit_code}\n",
            log_path.display()
        );
        std::fs::write(&script_path, content).unwrap();
        std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o755)).unwrap();
        script_path
    }
    #[cfg(windows)]
    {
        let script_path = dir.join(format!("{name}.cmd"));
        let content = format!(
            "@echo off\r\necho %* > \"{}\"\r\nexit /b {exit_code}\r\n",
            log_path.display()
        );
        std::fs::write(&script_path, content).unwrap();
        script_path
    }
}

fn test_account(email: &str) -> Account {
    Account {
        email_address: email.to_string(),
        id: email.to_string(),
        display_name: email.to_string(),
        provider_type: None,
        imap_host: "127.0.0.1".to_string(),
        imap_port: 1993,
        imap_user: email.to_string(),
        imap_pass: "pw".to_string(),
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
        oauth_provider: None,
        oauth_access_token: None,
        oauth_refresh_token: None,
        oauth_token_expiry: None,
    }
}

fn sample_email(uid: u32, subject: &str) -> Email {
    Email {
        uid,
        flags: vec!["\\Seen".to_string()],
        internal_date: None,
        envelope: Some(Envelope {
            message_id: Some(format!("<uid-{uid}@example.test>")),
            subject: Some(subject.to_string()),
            from: vec![Address {
                name: Some("Sender".to_string()),
                mailbox: Some("sender".to_string()),
                host: Some("example.test".to_string()),
            }],
            to: vec![],
            cc: vec![],
            bcc: vec![],
            reply_to: vec![],
            date: None,
            in_reply_to: None,
        }),
        body: None,
        mime_parts: vec![],
        text_body: Some(format!("Body for {subject}")),
        html_body: None,
        attachments: vec![],
    }
}

macro_rules! dashboard_app {
    ($test_name:expr) => {{
        setup_test_env();
        let state = create_test_dashboard_state($test_name).await;
        let app = test::init_service(
            App::new()
                .app_data(state.clone())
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
async fn get_cached_emails_supports_folder_filtering_and_pagination() {
    let name = "dash_cached_emails";
    let (state, app) = dashboard_app!(name);
    let account = "cache@example.test";
    state
        .account_service
        .lock()
        .await
        .create_account(test_account(account))
        .await
        .unwrap();

    for (uid, subj) in [(1, "First"), (2, "Second"), (3, "Third")] {
        state
            .cache_service
            .cache_email("INBOX", &sample_email(uid, subj), account)
            .await
            .unwrap();
    }
    state
        .cache_service
        .cache_email("Archive", &sample_email(10, "Archived"), account)
        .await
        .unwrap();

    let (status, page1) = call_json!(
        &app,
        test::TestRequest::get().uri(
            "/api/dashboard/emails?account_id=cache@example.test&folder=INBOX&limit=2&offset=0"
        )
    );
    assert_eq!(status, StatusCode::OK, "body={page1}");
    assert_eq!(page1["folder"], "INBOX");
    assert_eq!(page1["count"], 3);
    assert_eq!(page1["emails"].as_array().unwrap().len(), 2);

    let (status2, page2) = call_json!(
        &app,
        test::TestRequest::get().uri(
            "/api/dashboard/emails?account_id=cache@example.test&folder=INBOX&limit=2&offset=2"
        )
    );
    assert_eq!(status2, StatusCode::OK);
    assert_eq!(page2["count"], 3);
    assert_eq!(page2["emails"].as_array().unwrap().len(), 1);

    let (arch_status, arch) = call_json!(
        &app,
        test::TestRequest::get()
            .uri("/api/dashboard/emails?account_id=cache@example.test&folder=Archive")
    );
    assert_eq!(arch_status, StatusCode::OK);
    assert_eq!(arch["count"], 1);
    assert_eq!(arch["emails"][0]["subject"], "Archived");

    let (missing_status, _) = call_json!(
        &app,
        test::TestRequest::get().uri("/api/dashboard/emails?account_id=unknown@example.test")
    );
    assert_eq!(missing_status, StatusCode::NOT_FOUND);
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn get_sync_status_reports_never_synced_and_persisted_sync_state() {
    let name = "dash_sync_status";
    let (state, app) = dashboard_app!(name);
    let account = "syncstatus@example.test";
    state
        .account_service
        .lock()
        .await
        .create_account(test_account(account))
        .await
        .unwrap();

    let (status, initial) = call_json!(
        &app,
        test::TestRequest::get()
            .uri("/api/dashboard/sync/status?account_id=syncstatus@example.test&folder=INBOX")
    );
    assert_eq!(status, StatusCode::OK, "body={initial}");
    assert_eq!(initial["folder"], "INBOX");
    assert_eq!(initial["status"], "never_synced");

    state
        .cache_service
        .update_sync_state("INBOX", 42, SyncStatus::Idle, account)
        .await
        .unwrap();

    let (status2, updated) = call_json!(
        &app,
        test::TestRequest::get()
            .uri("/api/dashboard/sync/status?account_id=syncstatus@example.test&folder=INBOX")
    );
    assert_eq!(status2, StatusCode::OK, "body={updated}");
    assert_eq!(updated["last_uid_synced"], 42);
    assert_eq!(updated["status"], "Idle");

    let (missing_status, _) = call_json!(
        &app,
        test::TestRequest::get().uri("/api/dashboard/sync/status?account_id=nobody@example.test")
    );
    assert_eq!(missing_status, StatusCode::NOT_FOUND);
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn trigger_email_sync_passes_args_and_handles_exit_codes() {
    let name = "dash_sync_trigger";
    let (_state, app) = dashboard_app!(name);
    let _guard = SyncBinEnvGuard::new();
    let temp = tempfile::tempdir().unwrap();
    let args_log = temp.path().join("args.txt");

    // Exit 0 -> completed, and CLI arguments forwarded
    let ok_bin = write_fake_sync_script(temp.path(), "sync_ok", 0, &args_log);
    std::env::set_var("RUSTYMAIL_SYNC_BINARY", &ok_bin);
    let (status_ok, body_ok) = call_json!(
        &app,
        test::TestRequest::post().uri(
            "/api/dashboard/sync/trigger?account_id=alice@example.test&folder=INBOX&force=true"
        )
    );
    assert_eq!(status_ok, StatusCode::OK, "body={body_ok}");
    assert_eq!(body_ok["status"], "completed");
    let recorded_args = std::fs::read_to_string(&args_log).unwrap();
    assert!(
        recorded_args.contains("--account alice@example.test")
            && recorded_args.contains("--folder INBOX")
            && recorded_args.contains("--force"),
        "unexpected args forwarded to sync binary: {recorded_args:?}"
    );

    // Exit 2 -> already in progress
    let busy_bin = write_fake_sync_script(temp.path(), "sync_busy", 2, &args_log);
    std::env::set_var("RUSTYMAIL_SYNC_BINARY", &busy_bin);
    let (status_busy, body_busy) = call_json!(
        &app,
        test::TestRequest::post().uri("/api/dashboard/sync/trigger")
    );
    assert_eq!(status_busy, StatusCode::OK, "body={body_busy}");
    assert_eq!(body_busy["status"], "in_progress");

    // Exit 1 -> 500 Internal Server Error
    let err_bin = write_fake_sync_script(temp.path(), "sync_err", 1, &args_log);
    std::env::set_var("RUSTYMAIL_SYNC_BINARY", &err_bin);
    let resp_err = test::call_service(
        &app,
        test::TestRequest::post()
            .uri("/api/dashboard/sync/trigger")
            .insert_header(("X-API-Key", api_key()))
            .to_request(),
    )
    .await;
    assert_eq!(resp_err.status(), StatusCode::INTERNAL_SERVER_ERROR);
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn list_and_execute_mcp_tools_via_dashboard_endpoints() {
    let name = "dash_mcp_tools";
    let (state, app) = dashboard_app!(name);
    let account = "mcpdash@example.test";
    state
        .account_service
        .lock()
        .await
        .create_account(test_account(account))
        .await
        .unwrap();
    state
        .cache_service
        .cache_email("INBOX", &sample_email(7, "Count Me"), account)
        .await
        .unwrap();

    // GET /mcp/tools (low-level default)
    let (low_status, low_body) = call_json!(
        &app,
        test::TestRequest::get().uri("/api/dashboard/mcp/tools")
    );
    assert_eq!(low_status, StatusCode::OK);
    let low_tools = low_body["tools"].as_array().expect("low-level tools array");
    assert_eq!(low_tools.len(), 37);
    assert!(low_tools
        .iter()
        .any(|t| t["name"] == "count_emails_in_folder"));

    // GET /mcp/tools?variant=high-level
    let (high_status, high_body) = call_json!(
        &app,
        test::TestRequest::get().uri("/api/dashboard/mcp/tools?variant=high-level")
    );
    assert_eq!(high_status, StatusCode::OK);
    assert_eq!(high_body["tools"].as_array().unwrap().len(), 21);

    // POST /mcp/execute runs count_emails_in_folder against the cache
    let (exec_status, exec_body) = call_json!(
        &app,
        test::TestRequest::post()
            .uri("/api/dashboard/mcp/execute")
            .set_json(json!({
                "tool": "count_emails_in_folder",
                "parameters": {
                    "account_id": account,
                    "folder": "INBOX"
                }
            }))
    );
    assert_eq!(exec_status, StatusCode::OK, "body={exec_body}");
    assert_eq!(exec_body["success"], true);
    assert_eq!(exec_body["data"]["count"], 1);
    assert_eq!(exec_body["data"]["folder"], "INBOX");

    // POST /mcp/execute without tool name returns 400
    let missing_resp = test::call_service(
        &app,
        test::TestRequest::post()
            .uri("/api/dashboard/mcp/execute")
            .insert_header(("X-API-Key", api_key()))
            .set_json(json!({ "parameters": {} }))
            .to_request(),
    )
    .await;
    assert_eq!(missing_resp.status(), StatusCode::BAD_REQUEST);
    cleanup_test_db(name);
}
