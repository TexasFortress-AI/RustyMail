// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The attachment endpoints, end to end against the real routes: listing,
//! downloading one attachment, downloading all of them as a ZIP, and the
//! not-found cases. Attachments are saved through the real storage code into
//! a temporary folder; each request names the message_id, so no IMAP server
//! is contacted.

use super::mcp_http::{cleanup_test_db, create_test_dashboard_state, setup_test_env};
use actix_web::{test, web, App};
use rustymail::dashboard::services::attachment_storage::save_attachment;
use rustymail::dashboard::services::DashboardState;
use rustymail::imap::types::{ContentDisposition, ContentType, MimePart};
use serde_json::{json, Value};
use serial_test::serial;
use std::collections::HashMap;
use std::io::Read;

const ACCOUNT: &str = "files@example.test";
const MESSAGE_ID: &str = "<attachments-test@example.test>";
const PDF: &[u8] = b"%PDF-1.4 pretend report bytes";
const NOTES: &[u8] = b"plain notes\nsecond line\n";

fn api_key() -> String {
    std::env::var("RUSTYMAIL_API_KEY").expect("setup_test_env sets RUSTYMAIL_API_KEY")
}

fn attachment(filename: &str, main: &str, sub: &str, body: &[u8]) -> MimePart {
    MimePart {
        content_type: ContentType {
            main_type: main.to_string(),
            sub_type: sub.to_string(),
            parameters: HashMap::new(),
        },
        content_transfer_encoding: None,
        content_disposition: Some(ContentDisposition {
            disposition_type: "attachment".to_string(),
            parameters: HashMap::from([("filename".to_string(), filename.to_string())]),
        }),
        content_id: None,
        content_description: None,
        headers: HashMap::new(),
        body: body.to_vec(),
        text_content: None,
        parts: vec![],
    }
}

/// Points ATTACHMENTS_STORAGE_PATH at a temporary folder for one test, and
/// removes the variable again when the test ends (even on failure), so later
/// tests in this process see the default storage root.
struct TempStorage {
    dir: tempfile::TempDir,
}

impl TempStorage {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("temporary attachment folder");
        std::env::set_var("ATTACHMENTS_STORAGE_PATH", dir.path());
        Self { dir }
    }

    fn path(&self) -> &std::path::Path {
        self.dir.path()
    }
}

impl Drop for TempStorage {
    fn drop(&mut self) {
        std::env::remove_var("ATTACHMENTS_STORAGE_PATH");
    }
}

fn encoded(text: &str) -> String {
    text.replace('<', "%3C")
        .replace('>', "%3E")
        .replace('@', "%40")
}

/// The dashboard routes over a fresh state, with two attachments of one
/// message saved under a temporary storage folder.
macro_rules! app_with_attachments {
    ($test_name:expr) => {{
        setup_test_env();
        let storage = TempStorage::new();
        let state: web::Data<DashboardState> = create_test_dashboard_state($test_name).await;
        let app = test::init_service(
            App::new()
                .app_data(state.clone())
                .configure(rustymail::dashboard::api::init_routes),
        )
        .await;
        let request = test::TestRequest::post()
            .uri("/api/dashboard/accounts")
            .insert_header(("X-API-Key", api_key()))
            .set_json(json!({
                "display_name": "Files", "email_address": ACCOUNT,
                "imap_host": "imap.example.test", "imap_port": 993, "imap_user": ACCOUNT,
                "imap_pass": "pw", "imap_use_tls": true, "validate_connection": false
            }))
            .to_request();
        assert!(test::call_service(&app, request).await.status().is_success());
        let pool = state.cache_service.db_pool.clone().expect("cache database");
        for part in [
            attachment("report.pdf", "application", "pdf", PDF),
            attachment("notes.txt", "text", "plain", NOTES),
        ] {
            save_attachment(&pool, ACCOUNT, MESSAGE_ID, &part)
                .await
                .expect("save an attachment");
        }
        (app, storage)
    }};
}

macro_rules! get {
    ($app:expr, $uri:expr) => {{
        let request = test::TestRequest::get()
            .uri($uri)
            .insert_header(("X-API-Key", api_key()))
            .to_request();
        let response = test::call_service($app, request).await;
        let status = response.status().as_u16();
        let bytes = test::read_body(response).await;
        (status, bytes)
    }};
}

#[actix_web::test]
#[serial]
async fn listing_gives_each_attachment_with_its_size_and_type() {
    let name = "attachments_list";
    let (app, _storage) = app_with_attachments!(name);
    let (status, bytes) = get!(
        &app,
        &format!(
            "/api/dashboard/attachments/list?account_id={}&message_id={}",
            encoded(ACCOUNT),
            encoded(MESSAGE_ID)
        )
    );
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&bytes));
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    let listed: Vec<(String, u64, String)> = body["attachments"]
        .as_array()
        .expect("an attachments array")
        .iter()
        .map(|a| {
            (
                a["filename"].as_str().unwrap_or_default().to_string(),
                a["size_bytes"].as_u64().unwrap_or_default(),
                a["content_type"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect();
    assert!(
        listed.contains(&(
            "report.pdf".to_string(),
            PDF.len() as u64,
            "application/pdf".to_string()
        )),
        "{:?}",
        listed
    );
    assert!(
        listed.contains(&(
            "notes.txt".to_string(),
            NOTES.len() as u64,
            "text/plain".to_string()
        )),
        "{:?}",
        listed
    );
    assert_eq!(listed.len(), 2);
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn downloading_an_attachment_returns_its_exact_bytes() {
    let name = "attachments_download";
    let (app, _storage) = app_with_attachments!(name);
    let (status, bytes) = get!(
        &app,
        &format!(
            "/api/dashboard/attachments/{}/report.pdf?account_id={}",
            encoded(MESSAGE_ID),
            encoded(ACCOUNT)
        )
    );
    assert_eq!(status, 200);
    assert_eq!(&bytes[..], PDF);
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn the_zip_holds_every_attachment_unchanged() {
    let name = "attachments_zip";
    let (app, _storage) = app_with_attachments!(name);
    let (status, bytes) = get!(
        &app,
        &format!(
            "/api/dashboard/attachments/{}/zip?account_id={}",
            encoded(MESSAGE_ID),
            encoded(ACCOUNT)
        )
    );
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&bytes));
    let mut archive =
        zip::ZipArchive::new(std::io::Cursor::new(bytes.to_vec())).expect("a valid ZIP");
    let mut contents = HashMap::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).unwrap();
        let entry_name = entry.name().expect("a readable entry name").to_string();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).unwrap();
        contents.insert(entry_name, data);
    }
    assert_eq!(contents.len(), 2, "{:?}", contents.keys());
    assert_eq!(contents.get("report.pdf").map(Vec::as_slice), Some(PDF));
    assert_eq!(contents.get("notes.txt").map(Vec::as_slice), Some(NOTES));
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn unknown_or_missing_attachments_are_not_found() {
    let name = "attachments_missing";
    let (app, storage) = app_with_attachments!(name);
    let (status, _) = get!(
        &app,
        &format!(
            "/api/dashboard/attachments/{}/nope.bin?account_id={}",
            encoded(MESSAGE_ID),
            encoded(ACCOUNT)
        )
    );
    assert_eq!(status, 404, "an attachment the message doesn't have");

    // The metadata is there but the file is gone from disk.
    for entry in walk(storage.path()) {
        if entry.file_name().map(|n| n == "notes.txt").unwrap_or(false) {
            std::fs::remove_file(&entry).unwrap();
        }
    }
    let (status, _) = get!(
        &app,
        &format!(
            "/api/dashboard/attachments/{}/notes.txt?account_id={}",
            encoded(MESSAGE_ID),
            encoded(ACCOUNT)
        )
    );
    assert_eq!(status, 404, "an attachment whose file is gone");
    cleanup_test_db(name);
}

#[actix_web::test]
#[serial]
async fn downloads_need_the_account() {
    let name = "attachments_no_account";
    let (app, _storage) = app_with_attachments!(name);
    let (status, _) = get!(
        &app,
        &format!(
            "/api/dashboard/attachments/{}/report.pdf",
            encoded(MESSAGE_ID)
        )
    );
    assert_eq!(status, 400);
    let (status, _) = get!(
        &app,
        &format!("/api/dashboard/attachments/{}/zip", encoded(MESSAGE_ID))
    );
    assert_eq!(status, 400);
    cleanup_test_db(name);
}

fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                files.extend(walk(&path));
            } else {
                files.push(path);
            }
        }
    }
    files
}
