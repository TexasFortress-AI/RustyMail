// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Flag resync (POST /api/dashboard/sync/flags): the cached flags of a
//! folder are refreshed from the server, which fixes stale read state.

use super::fake_imap_server::spawn_fake_imap;
use super::fake_smtp_server::spawn_fake_smtp;
use super::mcp_http::{cleanup_test_db, create_test_dashboard_state, setup_test_env};
use super::outbox_worker::register_imap_and_smtp_account;
use rustymail::imap::types::Email;
use serial_test::serial;

#[tokio::test]
#[serial]
async fn flag_resync_copies_the_servers_flags_into_the_cache() {
    setup_test_env();
    let name = "flag_resync";
    let account = "flags@example.test";
    let state = create_test_dashboard_state(name).await;
    let (imap_port, mailbox) = spawn_fake_imap(vec![(1, "<replied@x.test>")]).await;
    mailbox
        .lock()
        .unwrap()
        .answered
        .insert("<replied@x.test>".to_string());
    let (smtp_port, _) = spawn_fake_smtp(false).await;
    register_imap_and_smtp_account(&state, account, imap_port, smtp_port).await;

    // The cache still holds the message as it was before it was answered.
    // (The cache stores flags without the backslash: ["Answered","Seen"].)
    let cached = Email {
        uid: 1,
        flags: vec![],
        envelope: None,
        internal_date: None,
        body: None,
        mime_parts: vec![],
        text_body: None,
        html_body: None,
        attachments: vec![],
    };
    let cache = &state.cache_service;
    cache.cache_email("INBOX", &cached, account).await.unwrap();

    state
        .sync_service
        .sync_flags_for_folder(account, "INBOX")
        .await
        .unwrap();

    let emails = cache
        .get_cached_emails_for_account("INBOX", account, 10, 0, true)
        .await
        .unwrap();
    assert_eq!(emails.len(), 1);
    assert!(
        emails[0].flags.iter().any(|f| f == "Answered"),
        "{:?}",
        emails[0].flags
    );
    cleanup_test_db(name);
}
