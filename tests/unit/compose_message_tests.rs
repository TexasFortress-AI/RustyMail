// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! compose_message builds every outgoing message, sent or drafted: the
//! account's name in From, a Message-ID, and reply headers when replying.

use rustymail::dashboard::services::account::Account;
use rustymail::dashboard::services::smtp::compose_message;
use rustymail::dashboard::services::SendEmailRequest;

fn account(display_name: &str) -> Account {
    Account {
        email_address: "me@example.test".to_string(),
        id: "me@example.test".to_string(),
        display_name: display_name.to_string(),
        provider_type: None,
        imap_host: "127.0.0.1".to_string(),
        imap_port: 993,
        imap_user: "me@example.test".to_string(),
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
        oauth_provider: None,
        oauth_access_token: None,
        oauth_refresh_token: None,
        oauth_token_expiry: None,
    }
}

fn request(in_reply_to: Option<&str>, references: Option<&str>) -> SendEmailRequest {
    SendEmailRequest {
        to: vec!["list@example.test".to_string()],
        cc: None,
        bcc: Some(vec!["hidden@example.test".to_string()]),
        subject: "Re: Proposal".to_string(),
        body: "The body".to_string(),
        body_html: None,
        in_reply_to: in_reply_to.map(str::to_string),
        references: references.map(str::to_string),
    }
}

fn composed(account: &Account, request: &SendEmailRequest) -> String {
    let message = compose_message(account, request).expect("composes");
    String::from_utf8(message.formatted()).unwrap()
}

#[test]
fn a_reply_carries_in_reply_to_and_references() {
    let text = composed(
        &account("Chris"),
        &request(
            Some("<original@example.test>"),
            Some("<root@example.test> <original@example.test>"),
        ),
    );
    assert!(
        text.contains("In-Reply-To: <original@example.test>\r\n"),
        "{text}"
    );
    assert!(
        text.contains("References: <root@example.test> <original@example.test>\r\n"),
        "{text}"
    );
}

#[test]
fn a_new_message_has_no_reply_headers() {
    let text = composed(&account("Chris"), &request(None, None));
    assert!(!text.contains("In-Reply-To:"), "{text}");
    assert!(!text.contains("References:"), "{text}");
}

#[test]
fn from_names_the_account_and_a_message_id_is_set() {
    let text = composed(&account("Chris (Example)"), &request(None, None));
    let parsed = mail_parser::MessageParser::default()
        .parse(text.as_bytes())
        .expect("parses");
    let from = parsed
        .from()
        .and_then(|f| f.first())
        .expect("a From address");
    assert_eq!(from.name(), Some("Chris (Example)"), "{text}");
    assert_eq!(from.address(), Some("me@example.test"), "{text}");
    assert!(text.contains("Message-ID: <"), "{text}");
    assert!(
        text.contains("@example.test>\r\n"),
        "the id uses the account's domain:\n{text}"
    );
    let unnamed = composed(&account(""), &request(None, None));
    assert!(unnamed.contains("From: me@example.test\r\n"), "{unnamed}");
}

#[test]
fn bcc_recipients_are_not_written_into_the_message() {
    let text = composed(&account("Chris"), &request(None, None));
    assert!(!text.to_ascii_lowercase().contains("bcc:"), "{text}");
}

#[test]
fn an_invalid_recipient_is_refused() {
    let mut bad = request(None, None);
    bad.to = vec!["not an address".to_string()];
    assert!(compose_message(&account("Chris"), &bad).is_err());
}

#[test]
fn a_reply_references_the_whole_thread_then_its_parent() {
    use rustymail::dashboard::services::smtp::reply_references;
    assert_eq!(
        reply_references("<parent@x.test>", Some("<root@x.test> <middle@x.test>")),
        "<root@x.test> <middle@x.test> <parent@x.test>"
    );
    assert_eq!(reply_references("<parent@x.test>", None), "<parent@x.test>");
    assert_eq!(
        reply_references("<parent@x.test>", Some("  ")),
        "<parent@x.test>",
        "blank References count as none"
    );
}
