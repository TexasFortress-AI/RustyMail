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
async fn run_sync_program(test_name: &str) {
    let database = std::env::current_dir()
        .unwrap()
        .join(format!("test_data/mcp_{test_name}_test.db"));
    let scratch = tempfile::tempdir().unwrap();
    std::fs::create_dir(scratch.path().join("data")).unwrap();

    // Async, so the fake IMAP server keeps answering while the program runs.
    let status = tokio::process::Command::new(env!("CARGO_BIN_EXE_rustymail-sync"))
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
    run_sync_program(test_name).await;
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

    run_sync_program(name).await;

    assert_pdf_found_by_type(&state).await;
    cleanup_test_db(name);
}
