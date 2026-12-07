// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Real integration tests for MCP read/search tools in
//! `src/dashboard/api/handlers/tools/{analysis,filters,lookups}.rs`.

use super::fake_imap_server::spawn_fake_imap;
use super::mcp_http::{
    cleanup_test_db, create_test_dashboard_state, register_fake_imap_account, setup_test_env,
};
use chrono::{Duration, Utc};
use rustymail::dashboard::api::handlers::execute_mcp_tool_inner;
use rustymail::imap::types::{Address, Email, Envelope};
use serde_json::json;
use serial_test::serial;

fn make_email(
    uid: u32,
    msg_id: &str,
    in_reply_to: Option<&str>,
    from_addr: &str,
    subject: &str,
    body: &str,
    flags: Vec<&str>,
    minutes_ago: i64,
) -> Email {
    let (mailbox, host) = from_addr.split_once('@').unwrap();
    let date = Utc::now() - Duration::minutes(minutes_ago);
    Email {
        uid,
        flags: flags.into_iter().map(String::from).collect(),
        internal_date: Some(date),
        envelope: Some(Envelope {
            date: Some(date.to_rfc2822()),
            subject: Some(subject.to_string()),
            from: vec![Address {
                name: Some(mailbox.to_string()),
                mailbox: Some(mailbox.to_string()),
                host: Some(host.to_string()),
            }],
            to: vec![Address {
                name: Some("Owner".to_string()),
                mailbox: Some("owner".to_string()),
                host: Some("example.test".to_string()),
            }],
            cc: vec![],
            bcc: vec![],
            reply_to: vec![],
            in_reply_to: in_reply_to.map(String::from),
            message_id: Some(msg_id.to_string()),
        }),
        body: None,
        mime_parts: vec![],
        text_body: Some(body.to_string()),
        html_body: None,
        attachments: vec![],
    }
}

#[tokio::test]
#[serial]
async fn analysis_tools_synopsis_thread_domain_address_report_and_sync() {
    setup_test_env();
    let name = "mcp_read_analysis";
    let state = create_test_dashboard_state(name).await;
    let account = "analysis@example.test";

    let (port, mailbox) = spawn_fake_imap(vec![(300, "<synced@acme.test>")]).await;
    mailbox.lock().unwrap().raw_bodies.insert(
        "<synced@acme.test>".to_string(),
        "From: carol@acme.test\r\nTo: analysis@example.test\r\nSubject: Synced Note\r\nMessage-ID: <synced@acme.test>\r\n\r\nFreshly synced body.\r\n".to_string(),
    );
    register_fake_imap_account(&state, account, port).await;

    let root = make_email(
        101,
        "<root@acme.test>",
        None,
        "alice@acme.test",
        "Contract Review",
        "First sentence of the contract. Second sentence with details. Third sentence here. Fourth sentence cut off.",
        vec!["\\Seen"],
        30,
    );
    let reply = make_email(
        102,
        "<reply@other.test>",
        Some("<root@acme.test>"),
        "bob@other.test",
        "Re: Contract Review",
        "Looks good to me.",
        vec![],
        10,
    );
    state
        .cache_service
        .cache_email("INBOX", &root, account)
        .await
        .unwrap();
    state
        .cache_service
        .cache_email("INBOX", &reply, account)
        .await
        .unwrap();

    // 1. get_email_synopsis respects max_lines and reports missing/not-found errors
    let syn = execute_mcp_tool_inner(
        state.as_ref(),
        "get_email_synopsis",
        json!({"account_id": account, "folder": "INBOX", "uid": 101, "max_lines": 2}),
    )
    .await;
    assert_eq!(syn["success"], true, "synopsis: {syn}");
    assert_eq!(syn["data"]["subject"], "Contract Review");
    let syn_text = syn["data"]["synopsis"].as_str().unwrap();
    assert!(syn_text.contains("First sentence of the contract"));
    assert!(syn_text.contains("Second sentence with details"));
    assert!(
        !syn_text.contains("Fourth sentence"),
        "max_lines=2 should truncate: {syn_text}"
    );
    let syn_missing = execute_mcp_tool_inner(
        state.as_ref(),
        "get_email_synopsis",
        json!({"account_id": account, "folder": "INBOX"}),
    )
    .await;
    assert_eq!(syn_missing["success"], false);
    let syn_404 = execute_mcp_tool_inner(
        state.as_ref(),
        "get_email_synopsis",
        json!({"account_id": account, "folder": "INBOX", "uid": 9999}),
    )
    .await;
    assert_eq!(syn_404["success"], false);

    // 2. get_email_thread reconstructs root + reply
    let thread = execute_mcp_tool_inner(
        state.as_ref(),
        "get_email_thread",
        json!({"account_id": account, "message_id": "<root@acme.test>"}),
    )
    .await;
    assert_eq!(thread["success"], true, "thread: {thread}");
    assert_eq!(thread["data"]["thread_count"], 2);
    let thread_missing = execute_mcp_tool_inner(
        state.as_ref(),
        "get_email_thread",
        json!({"account_id": account}),
    )
    .await;
    assert_eq!(thread_missing["success"], false);

    // 3. search_by_domain returns only acme.test sender
    let domain = execute_mcp_tool_inner(
        state.as_ref(),
        "search_by_domain",
        json!({"account_id": account, "domain": "acme.test", "search_in": ["from"]}),
    )
    .await;
    assert_eq!(domain["success"], true, "domain: {domain}");
    assert_eq!(domain["data"]["count"], 1);
    assert_eq!(domain["data"]["emails"][0]["uid"], 101);

    // 4. get_address_report summarizes senders
    let report = execute_mcp_tool_inner(
        state.as_ref(),
        "get_address_report",
        json!({"account_id": account}),
    )
    .await;
    assert_eq!(report["success"], true, "report: {report}");
    assert!(report["data"].to_string().contains("alice@acme.test"));

    // 5. sync_emails pulls UID 300 from fake IMAP into cache
    let synced = execute_mcp_tool_inner(
        state.as_ref(),
        "sync_emails",
        json!({"account_id": account, "folder": "INBOX"}),
    )
    .await;
    assert_eq!(synced["success"], true, "sync_emails: {synced}");
    let fetched = state
        .cache_service
        .get_email_by_uid_for_account("INBOX", 300, account)
        .await
        .unwrap();
    assert!(
        fetched.is_some(),
        "UID 300 must be cached after sync_emails"
    );

    cleanup_test_db(name);
}

#[tokio::test]
#[serial]
async fn filter_tools_by_flag_subject_and_batch_synopsis() {
    setup_test_env();
    let name = "mcp_read_filters";
    let state = create_test_dashboard_state(name).await;
    let account = "filters@example.test";
    let (port, _) = spawn_fake_imap(vec![]).await;
    register_fake_imap_account(&state, account, port).await;

    let seen_invoice = make_email(
        201,
        "<inv@billing.test>",
        None,
        "billing@billing.test",
        "Invoice #4421 Ready",
        "Your invoice for April is attached.",
        vec!["Seen", "Flagged"],
        20,
    );
    let unread_hello = make_email(
        202,
        "<hi@friend.test>",
        None,
        "sam@friend.test",
        "Quick Hello",
        "Checking in before Friday.",
        vec![],
        5,
    );
    state
        .cache_service
        .cache_email("INBOX", &seen_invoice, account)
        .await
        .unwrap();
    state
        .cache_service
        .cache_email("INBOX", &unread_hello, account)
        .await
        .unwrap();

    // 1. list_emails_by_flag with unread_only=true excludes UID 201 (\Seen)
    let unread = execute_mcp_tool_inner(
        state.as_ref(),
        "list_emails_by_flag",
        json!({"account_id": account, "folder": "INBOX", "unread_only": true}),
    )
    .await;
    assert_eq!(unread["success"], true, "unread: {unread}");
    assert_eq!(unread["count"], 1);
    assert_eq!(unread["data"][0]["uid"], 202);

    // flags_include=["Flagged"] returns only UID 201
    let flagged = execute_mcp_tool_inner(
        state.as_ref(),
        "list_emails_by_flag",
        json!({"account_id": account, "folder": "INBOX", "flags_include": ["Flagged"]}),
    )
    .await;
    assert_eq!(flagged["success"], true, "flagged: {flagged}");
    assert_eq!(flagged["count"], 1);
    assert_eq!(flagged["data"][0]["uid"], 201);

    // 2. filter_emails_by_subject matches Invoice and rejects missing params
    let subj = execute_mcp_tool_inner(
        state.as_ref(),
        "filter_emails_by_subject",
        json!({
            "account_id": account,
            "folder": "INBOX",
            "subject_patterns": ["Invoice"],
            "sender_filter": "billing.test"
        }),
    )
    .await;
    assert_eq!(subj["success"], true, "subject filter: {subj}");
    assert_eq!(subj["data"]["total_matched"], 1);
    assert_eq!(subj["data"]["results"][0]["uid"], 201);

    let subj_missing = execute_mcp_tool_inner(
        state.as_ref(),
        "filter_emails_by_subject",
        json!({"account_id": account, "folder": "INBOX"}),
    )
    .await;
    assert_eq!(subj_missing["success"], false);

    // 3. batch_get_synopsis returns 2 found + 1 error for nonexistent UID
    let batch = execute_mcp_tool_inner(
        state.as_ref(),
        "batch_get_synopsis",
        json!({
            "account_id": account,
            "folder": "INBOX",
            "uids": [201, 202, 999],
            "max_chars_per_synopsis": 80
        }),
    )
    .await;
    assert_eq!(batch["success"], true, "batch_get_synopsis: {batch}");
    assert_eq!(batch["data"]["requested"], 3);
    assert_eq!(batch["data"]["returned"], 2);
    assert_eq!(batch["data"]["errors"].as_array().unwrap().len(), 1);

    cleanup_test_db(name);
}

#[tokio::test]
#[serial]
async fn lookup_tools_list_cached_get_by_uid_and_get_by_index() {
    setup_test_env();
    let name = "mcp_read_lookups";
    let state = create_test_dashboard_state(name).await;
    let account = "lookups@example.test";
    let (port, _) = spawn_fake_imap(vec![]).await;
    register_fake_imap_account(&state, account, port).await;

    let older = make_email(
        301,
        "<older@example.test>",
        None,
        "a@example.test",
        "Older Message",
        "Older body text",
        vec![],
        60,
    );
    let newer = make_email(
        302,
        "<newer@example.test>",
        None,
        "b@example.test",
        "Newer Message",
        "Newer body text",
        vec![],
        5,
    );
    state
        .cache_service
        .cache_email("INBOX", &older, account)
        .await
        .unwrap();
    state
        .cache_service
        .cache_email("INBOX", &newer, account)
        .await
        .unwrap();

    // Populate attachment_metadata fallback on UID 302 to exercise attachment_parts enrichment
    let pool = state.cache_service.db_pool.as_ref().unwrap();
    sqlx::query("UPDATE emails SET has_attachments = 1, attachment_parts = NULL WHERE uid = 302")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO attachment_metadata (message_id, account_email, filename, content_type, size_bytes, storage_path)
         VALUES ('<newer@example.test>', ?, 'report.pdf', 'application/pdf', 1234, '/tmp/report.pdf')",
    )
    .bind(account)
    .execute(pool)
    .await
    .unwrap();

    // 1. list_cached_emails with pagination + unknown account error
    let listed = execute_mcp_tool_inner(
        state.as_ref(),
        "list_cached_emails",
        json!({"account_id": account, "folder": "INBOX", "limit": 1, "offset": 0, "preview_mode": true}),
    )
    .await;
    assert_eq!(listed["success"], true, "list_cached_emails: {listed}");
    assert_eq!(listed["count"], 1);
    assert_eq!(listed["data"][0]["uid"], 302);

    let bad_acct = execute_mcp_tool_inner(
        state.as_ref(),
        "list_cached_emails",
        json!({"account_id": "nobody@example.test", "folder": "INBOX"}),
    )
    .await;
    assert_eq!(bad_acct["success"], false);

    // 2. get_email_by_uid enriches attachment_parts from attachment_metadata
    let by_uid = execute_mcp_tool_inner(
        state.as_ref(),
        "get_email_by_uid",
        json!({"account_id": account, "folder": "INBOX", "uid": 302}),
    )
    .await;
    assert_eq!(by_uid["success"], true, "get_email_by_uid: {by_uid}");
    assert_eq!(by_uid["data"]["subject"], "Newer Message");
    assert_eq!(
        by_uid["data"]["attachment_parts"][0]["filename"],
        "report.pdf"
    );

    let uid_404 = execute_mcp_tool_inner(
        state.as_ref(),
        "get_email_by_uid",
        json!({"account_id": account, "folder": "INBOX", "uid": 9999}),
    )
    .await;
    assert_eq!(uid_404["success"], false);

    // 3. get_email_by_index returns newest at 0, older at 1, error out of bounds
    let idx0 = execute_mcp_tool_inner(
        state.as_ref(),
        "get_email_by_index",
        json!({"account_id": account, "folder": "INBOX", "index": 0}),
    )
    .await;
    assert_eq!(idx0["success"], true, "get_email_by_index(0): {idx0}");
    assert_eq!(idx0["data"]["uid"], 302);

    let idx1 = execute_mcp_tool_inner(
        state.as_ref(),
        "get_email_by_index",
        json!({"account_id": account, "folder": "INBOX", "index": 1}),
    )
    .await;
    assert_eq!(idx1["success"], true, "get_email_by_index(1): {idx1}");
    assert_eq!(idx1["data"]["uid"], 301);

    let idx_oob = execute_mcp_tool_inner(
        state.as_ref(),
        "get_email_by_index",
        json!({"account_id": account, "folder": "INBOX", "index": 99}),
    )
    .await;
    assert_eq!(idx_oob["success"], false);

    cleanup_test_db(name);
}
