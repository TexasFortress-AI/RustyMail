// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Authentication-Results count only when the account's own receiving server
//! wrote them (RFC 8601 section 7.1): anyone can add the header to a message.

use rustymail::triage::auth_servers::TrustedAuthServers;
use rustymail::triage::message::TriageMessage;
use rustymail::triage::rules::{apply_rules, SenderRules};
use rustymail::triage::sender_auth::{sender_auth, trust_results_from, SenderAuth};
use rustymail::triage::Bucket;

const OWN_SERVER: &str = "mx.example.test";

fn msg(auth_results: &[&str]) -> TriageMessage {
    let headers: String = auth_results
        .iter()
        .map(|value| format!("Authentication-Results: {value}\r\n"))
        .collect();
    let raw = format!(
        "{headers}From: billing@vendor.example\r\nTo: owner@example.test\r\n\
         Subject: Invoice 1042\r\nMessage-ID: <a@example.test>\r\n\r\nPlease pay.\r\n"
    );
    TriageMessage::from_raw(1, raw.as_bytes(), 200).unwrap()
}

fn trusted(message: &mut TriageMessage) -> Option<String> {
    trust_results_from(message, &[OWN_SERVER.to_string()])
}

fn is_rule_spam(message: &TriageMessage) -> bool {
    apply_rules(
        message,
        &SenderRules::default(),
        chrono::Duration::hours(24),
    )
    .is_some_and(|p| p.bucket == Bucket::Spam)
}

#[test]
fn results_the_own_server_wrote_are_read() {
    let mut m = msg(&["mx.example.test; dkim=pass header.d=vendor.example"]);
    assert_eq!(trusted(&mut m), None);
    assert_eq!(sender_auth(&m), SenderAuth::Aligned);
}

#[test]
fn results_another_server_wrote_are_ignored_and_named() {
    let mut m = msg(&["forged.example; dkim=pass header.d=vendor.example"]);
    assert_eq!(trusted(&mut m).as_deref(), Some("forged.example"));
    assert_eq!(sender_auth(&m), SenderAuth::Unknown);

    let mut failing = msg(&["forged.example; spf=fail smtp.mailfrom=x@vendor.example; dkim=none"]);
    trusted(&mut failing);
    assert!(
        !is_rule_spam(&failing),
        "a failure another server reports is not ours"
    );
}

#[test]
fn a_trusted_name_below_an_untrusted_header_is_ignored() {
    // Only the topmost header can be ours; a lower one naming our server is planted.
    let mut m = msg(&[
        "forged.example; dkim=none",
        "mx.example.test; dkim=pass header.d=vendor.example",
    ]);
    trusted(&mut m);
    assert_eq!(sender_auth(&m), SenderAuth::Unknown);
}

#[test]
fn the_server_name_must_match_exactly() {
    for header in [
        "mx.example.test.attacker.example; dkim=pass header.d=vendor.example",
        "attacker-mx.example.test; dkim=pass header.d=vendor.example",
        "dkim=pass header.d=vendor.example",
        "dkim=pass header.d=mx.example.test; spf=pass",
    ] {
        let mut m = msg(&[header]);
        assert!(trusted(&mut m).is_some(), "{header}");
        assert_eq!(sender_auth(&m), SenderAuth::Unknown, "{header}");
    }
    for header in [
        "MX.Example.Test; dkim=pass header.d=vendor.example",
        "mx.example.test 1; dkim=pass header.d=vendor.example",
        "(our server) mx.example.test; dkim=pass header.d=vendor.example",
    ] {
        let mut m = msg(&[header]);
        assert_eq!(trusted(&mut m), None, "{header}");
        assert_eq!(sender_auth(&m), SenderAuth::Aligned, "{header}");
    }
}

#[test]
fn a_header_naming_no_server_is_logged_as_such() {
    let mut m = msg(&["dkim=pass; spf=pass smtp.mailfrom=x@vendor.example"]);
    assert_eq!(trusted(&mut m).as_deref(), Some("(no server name)"));
}

#[test]
fn with_no_trusted_server_nothing_is_read() {
    let mut m = msg(&["mx.example.test; spf=fail smtp.mailfrom=x@vendor.example; dkim=none"]);
    assert_eq!(trust_results_from(&mut m, &[]).as_deref(), Some(OWN_SERVER));
    assert!(!is_rule_spam(&m));
    assert_eq!(sender_auth(&m), SenderAuth::Unknown);
}

#[test]
fn an_unchecked_message_reads_no_results() {
    // The runner must call trust_results_from; until it does, nothing counts.
    let m = msg(&["mx.example.test; spf=fail smtp.mailfrom=x@vendor.example; dkim=none"]);
    assert!(!is_rule_spam(&m));
    assert_eq!(sender_auth(&m), SenderAuth::Unknown);
}

#[test]
fn each_account_trusts_only_its_own_servers() {
    let servers = TrustedAuthServers::parse(
        "Owner@Example.test=mx.example.test, owner@example.test=backup.example.test,\
         other@gmail.example=mx.gmail.example",
    )
    .unwrap();
    assert_eq!(
        servers.for_account("owner@example.test"),
        ["mx.example.test", "backup.example.test"]
    );
    assert_eq!(
        servers.for_account("OTHER@gmail.example"),
        ["mx.gmail.example"]
    );
    assert!(servers.for_account("unlisted@example.test").is_empty());
    assert!(TrustedAuthServers::parse("")
        .unwrap()
        .for_account("owner@example.test")
        .is_empty());
}

#[test]
fn a_malformed_entry_is_refused() {
    for list in [
        "mx.example.test",
        "owner@example.test=",
        "=mx.example.test",
        "owner=mx.example.test",
    ] {
        assert!(TrustedAuthServers::parse(list).is_err(), "{list}");
    }
}
