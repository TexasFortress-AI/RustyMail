// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! POST /api/dashboard/emails/draft saves a message to the account's Drafts
//! folder for the owner to review and send; it never sends anything. A
//! reply draft carries In-Reply-To and References, so it stays in its thread.

use super::fake_imap_server::spawn_fake_imap;
use super::mcp_http::{cleanup_test_db, create_test_dashboard_state, setup_test_env};
use super::outbox_worker::register_imap_and_smtp_account;
use actix_web::{test, App};
use serde_json::{json, Value};
use serial_test::serial;

const ACCOUNT: &str = "drafter@example.test";

#[actix_web::test]
#[serial]
async fn a_reply_draft_is_saved_to_drafts_in_its_thread() {
    setup_test_env();
    let name = "save_draft_reply";
    let state = create_test_dashboard_state(name).await;
    let (imap_port, mailbox) = spawn_fake_imap(vec![]).await;
    mailbox
        .lock()
        .unwrap()
        .folders
        .insert("Drafts".to_string(), Vec::new());
    // SMTP port 1 has no server: a draft must not try to send.
    register_imap_and_smtp_account(&state, ACCOUNT, imap_port, 1).await;
    let app = test::init_service(
        App::new()
            .app_data(state.clone())
            .configure(rustymail::dashboard::api::init_routes),
    )
    .await;

    let request = test::TestRequest::post()
        .uri(&format!(
            "/api/dashboard/emails/draft?account_email={}",
            ACCOUNT
        ))
        .insert_header((
            "X-API-Key",
            std::env::var("RUSTYMAIL_API_KEY").expect("setup_test_env sets it"),
        ))
        .set_json(json!({
            "to": ["list@example.test"],
            "subject": "Re: Proposal",
            "body": "A progress update.",
            "in_reply_to": "<original@example.test>",
            "references": "<original@example.test>"
        }))
        .to_request();
    let response = test::call_service(&app, request).await;
    let status = response.status().as_u16();
    let body: Value = test::read_body_json(response).await;
    assert_eq!(status, 200, "{}", body);

    {
        let mb = mailbox.lock().unwrap();
        let drafts: Vec<_> = mb
            .appended
            .iter()
            .filter(|a| a.folder == "Drafts")
            .collect();
        assert_eq!(drafts.len(), 1, "one draft saved: {:?}", mb.appended);
        assert!(
            drafts[0].flags.as_deref().unwrap_or("").contains("\\Draft"),
            "saved with the \\Draft flag: {:?}",
            drafts[0].flags
        );
        let saved = &mb.raw_bodies[&drafts[0].message_id];
        for expected in [
            "In-Reply-To: <original@example.test>",
            "References: <original@example.test>",
            "Subject: Re: Proposal",
            "A progress update.",
            "Outbox Tester",
        ] {
            assert!(
                saved.contains(expected),
                "draft lacks {expected:?}:\n{saved}"
            );
        }
        assert_eq!(
            body["data"]["message_id"].as_str(),
            Some(drafts[0].message_id.as_str()),
            "the response reports the draft's Message-ID: {}",
            body
        );
    }
    let queued = state
        .outbox_queue_service
        .get_by_account(ACCOUNT)
        .await
        .unwrap();
    assert!(queued.is_empty(), "nothing is queued for sending");
    cleanup_test_db(name);
}
