// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Mail saved by the `rustymail-sync` program (the periodic background sync)
//! keeps its attachment details, so it can be listed and searched by type.

use super::fake_imap_server::spawn_fake_imap;
use super::mcp_http::{
    cleanup_test_db, create_test_dashboard_state, register_fake_imap_account, setup_test_env,
};
use actix_web::web;
use rustymail::dashboard::api::handlers::execute_mcp_tool_inner;
use rustymail::dashboard::services::DashboardState;
use serde_json::json;
use serial_test::serial;

const ACCOUNT: &str = "sync-attachments@example.test";
const MESSAGE_ID: &str = "<invoice@acme.test>";
const UID: u32 = 10;

fn message_with_pdf() -> String {
    format!(
        "From: billing@acme.test\r\n\
         To: {ACCOUNT}\r\n\
         Subject: Invoice\r\n\
         Message-ID: {MESSAGE_ID}\r\n\
         MIME-Version: 1.0\r\n\
         Content-Type: multipart/mixed; boundary=\"part\"\r\n\
         \r\n\
         --part\r\n\
         Content-Type: text/plain; charset=utf-8\r\n\
         \r\n\
         The invoice is attached.\r\n\
         --part\r\n\
         Content-Type: application/pdf\r\n\
         Content-Disposition: attachment; filename=\"invoice.pdf\"\r\n\
         Content-Transfer-Encoding: base64\r\n\
         \r\n\
         JVBERi0xLjQK\r\n\
         --part--\r\n"
    )
}

/// Run the real sync program on the test database, from a scratch directory so
/// that its lock file and any `.env` stay out of the repository.
async fn run_sync_program(test_name: &str, limit: u32) {
    let database = std::env::current_dir()
        .unwrap()
        .join(format!("test_data/mcp_{test_name}_test.db"));
    let scratch = tempfile::tempdir().unwrap();
    std::fs::create_dir(scratch.path().join("data")).unwrap();

    // Async, so the fake IMAP server keeps answering while the program runs.
    let status = tokio::process::Command::new(env!("CARGO_BIN_EXE_rustymail-sync"))
        .env("RUSTYMAIL_ATTACHMENT_REPAIR_LIMIT", limit.to_string())
        .arg("--database-url")
        .arg(format!("sqlite:{}", database.display()))
        .args(["--account", ACCOUNT, "--folder", "INBOX"])
        .current_dir(scratch.path())
        .status()
        .await
        .expect("start rustymail-sync");
    assert!(status.success(), "rustymail-sync failed: {status}");
}

/// A mailbox holding one message with a PDF, saved by the sync program.
async fn synced_mailbox(test_name: &str) -> web::Data<DashboardState> {
    setup_test_env();
    let state = create_test_dashboard_state(test_name).await;
    let (port, mailbox) = spawn_fake_imap(vec![(UID, MESSAGE_ID)]).await;
    mailbox
        .lock()
        .unwrap()
        .raw_bodies
        .insert(MESSAGE_ID.to_string(), message_with_pdf());
    register_fake_imap_account(&state, ACCOUNT, port).await;
    run_sync_program(test_name, 5).await;
    state
}

async fn assert_pdf_found_by_type(state: &DashboardState) {
    let found = execute_mcp_tool_inner(
        state,
        "search_by_attachment_type",
        json!({"account_id": ACCOUNT, "mime_types": ["application/pdf"]}),
    )
    .await;
    assert_eq!(found["success"], true, "search: {found}");
    assert_eq!(found["count"], 1, "search: {found}");
    assert_eq!(found["data"][0]["filename"], "invoice.pdf");
}

#[tokio::test]
#[serial]
async fn synced_attachments_are_found_by_type_and_listed_from_the_cache() {
    let name = "sync_program_attachments";
    let state = synced_mailbox(name).await;

    assert_pdf_found_by_type(&state).await;

    let listed = execute_mcp_tool_inner(
        state.as_ref(),
        "list_email_attachments",
        json!({"account_id": ACCOUNT, "folder": "INBOX", "uid": UID}),
    )
    .await;
    assert_eq!(listed["success"], true, "list: {listed}");
    assert_eq!(listed["data"]["count"], 1, "list: {listed}");
    let attachment = &listed["data"]["attachments"][0];
    assert_eq!(attachment["filename"], "invoice.pdf", "list: {listed}");
    assert_eq!(attachment["content_type"], "application/pdf");
    // Only the cached answer names the folder; the others went to the server.
    assert_eq!(listed["data"]["folder"], "INBOX", "list: {listed}");

    cleanup_test_db(name);
}

/// Mail the sync program saved before it stored attachment details has the
/// attachment flag but no details. The next sync fetches it once more.
#[tokio::test]
#[serial]
async fn mail_saved_without_attachment_details_is_repaired_by_the_next_sync() {
    let name = "sync_program_attachment_repair";
    let state = synced_mailbox(name).await;
    let pool = state.cache_service.db_pool.as_ref().unwrap();
    for statement in [
        "UPDATE emails SET attachment_parts = NULL",
        "DELETE FROM attachment_metadata",
    ] {
        sqlx::query(statement).execute(pool).await.unwrap();
    }

    run_sync_program(name, 5).await;

    assert_pdf_found_by_type(&state).await;
    cleanup_test_db(name);
}

#[tokio::test]
#[serial]
async fn repairs_drain_in_uid_order_without_limiting_new_mail() {
    let name = "sync_repair_limit";
    setup_test_env();
    let state = create_test_dashboard_state(name).await;
    let pool = state.cache_service.db_pool.as_ref().unwrap();
    let messages = vec![(10, "<a@test>"), (20, "<b@test>"), (30, "<c@test>")];
    let (port, mailbox) = spawn_fake_imap(messages.clone()).await;
    for (_, id) in messages {
        mailbox
            .lock()
            .unwrap()
            .raw_bodies
            .insert(id.into(), message_with_pdf().replace(MESSAGE_ID, id));
    }
    register_fake_imap_account(&state, ACCOUNT, port).await;
    run_sync_program(name, 0).await;
    let rows = sqlx::query("UPDATE emails SET attachment_parts = NULL")
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(rows.rows_affected(), 3);
    {
        let mut server = mailbox.lock().unwrap();
        let id = "<new@test>";
        server
            .folders
            .get_mut("INBOX")
            .unwrap()
            .push(super::fake_imap_server::FakeMessage {
                uid: 40,
                message_id: id.into(),
            });
        server
            .raw_bodies
            .insert(id.into(), message_with_pdf().replace(MESSAGE_ID, id));
    }

    // The first run fetches both old UIDs within budget and the newly arrived message.
    for expected in [vec![10, 20, 40], vec![10, 20, 30, 40]] {
        run_sync_program(name, 2).await;
        let detailed: Vec<i64> = sqlx::query_scalar(
            "SELECT uid FROM emails WHERE attachment_parts IS NOT NULL ORDER BY uid",
        )
        .fetch_all(pool)
        .await
        .unwrap();
        assert_eq!(detailed, expected);
    }
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn dashboard_downloads_synced_pdf_and_refetches_evicted_bytes_for_zip() {
    use actix_web::{test, App};
    use rustymail::dashboard::services::attachment_storage;
    use std::io::{Cursor, Read};
    let name = "sync_dashboard_download";
    let state = synced_mailbox(name).await;
    let pool = state.cache_service.db_pool.as_ref().unwrap();
    let app = test::init_service(
        App::new()
            .app_data(state.clone())
            .configure(rustymail::dashboard::api::init_routes),
    )
    .await;
    let listing = test::TestRequest::get()
        .uri(&format!(
            "/api/dashboard/attachments/list?folder=INBOX&uid={UID}&account_id={ACCOUNT}"
        ))
        .insert_header(("X-API-Key", std::env::var("RUSTYMAIL_API_KEY").unwrap()))
        .to_request();
    let listed: serde_json::Value = test::call_and_read_body_json(&app, listing).await;
    let message = listed["message_id"].as_str().unwrap();
    let metadata = || attachment_storage::get_attachments_metadata(pool, ACCOUNT, message);
    let rows = metadata().await.unwrap();
    assert_eq!(rows.len(), 1);
    assert!(rows[0].storage_path.is_empty());
    let request = |file: &str, account: &str| {
        test::TestRequest::get()
            .uri(&format!(
                "/api/dashboard/attachments/{}/{}?account_id={}",
                urlencoding::encode(message),
                file,
                urlencoding::encode(account)
            ))
            .insert_header(("X-API-Key", std::env::var("RUSTYMAIL_API_KEY").unwrap()))
            .to_request()
    };
    let wrong = test::call_service(&app, request("invoice.pdf", "another@example.test")).await;
    assert_eq!(wrong.status(), 404);
    let response = test::call_service(&app, request("invoice.pdf", ACCOUNT)).await;
    assert_eq!(response.status(), 200);
    let bytes = test::read_body(response).await;
    assert_eq!(bytes.as_ref(), b"%PDF-1.4\n");
    let cached = &metadata().await.unwrap()[0].storage_path;
    assert_eq!(std::fs::read(cached).unwrap(), bytes);
    std::fs::remove_file(cached).unwrap();
    let zip = test::call_service(&app, request("zip", ACCOUNT)).await;
    assert_eq!(zip.status(), 200);
    let mut archive = zip::ZipArchive::new(Cursor::new(test::read_body(zip).await)).unwrap();
    assert_eq!(archive.len(), 1);
    let mut pdf = Vec::new();
    archive
        .by_name("invoice.pdf")
        .unwrap()
        .read_to_end(&mut pdf)
        .unwrap();
    assert_eq!(pdf, bytes);
    sqlx::query("INSERT INTO attachment_metadata(account_email,message_id,filename,storage_path,size_bytes) VALUES(?,?,'missing.pdf','',7)")
        .bind(ACCOUNT).bind(message).execute(pool).await.unwrap();
    let partial = test::call_service(&app, request("zip", ACCOUNT)).await;
    assert_eq!(partial.status(), 503);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("partial.zip");
    assert!(
        attachment_storage::create_zip_archive(pool, ACCOUNT, message, &path)
            .await
            .is_err()
    );
    assert!(!path.exists());
    cleanup_test_db(name);
}
