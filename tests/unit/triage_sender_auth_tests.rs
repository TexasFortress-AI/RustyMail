// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A sender counts as someone the owner deals with only when the owner's own mail
//! server vouches that the message really came from the From address's domain.

use rustymail::triage::counterparty::is_new_counterparty;
use rustymail::triage::message::TriageMessage;
use rustymail::triage::people::KnownPeople;
use rustymail::triage::sender_auth::{sender_auth, trust_results_from, SenderAuth};

const KNOWN_VENDOR: &str = "billing@vendor.example";

fn msg(from: &str, auth_results: &[&str]) -> TriageMessage {
    let headers: String = auth_results
        .iter()
        .map(|value| format!("Authentication-Results: {value}\r\n"))
        .collect();
    let raw = format!(
        "{headers}From: {from}\r\nTo: owner@example.test\r\nSubject: Invoice 1042\r\n\
         Message-ID: <a@example.test>\r\n\r\nPlease pay invoice 1042.\r\n"
    );
    let mut message = TriageMessage::from_raw(1, raw.as_bytes(), 200).unwrap();
    // As the runner does, trusting the test's receiving server.
    trust_results_from(&mut message, &["mx.example.test".to_string()]);
    message
}

fn known() -> KnownPeople {
    KnownPeople::new([KNOWN_VENDOR])
}

#[test]
fn a_dkim_signature_from_the_senders_own_domain_vouches_for_it() {
    let m = msg(
        KNOWN_VENDOR,
        &["mx.example.test; dkim=pass header.i=@vendor.example header.s=s1 header.b=abc; spf=neutral"],
    );
    assert_eq!(sender_auth(&m), SenderAuth::Aligned);
}

#[test]
fn a_subdomain_of_the_same_organisation_counts() {
    let m = msg(
        KNOWN_VENDOR,
        &["mx.example.test; dkim=pass (2048-bit key) header.d=mail.vendor.example"],
    );
    assert_eq!(sender_auth(&m), SenderAuth::Aligned);
}

#[test]
fn spf_for_the_senders_own_domain_vouches_for_it() {
    let m = msg(
        KNOWN_VENDOR,
        &["mx.example.test; spf=pass (domain of bounce@vendor.example designates 192.0.2.1) smtp.mailfrom=bounce@vendor.example"],
    );
    assert_eq!(sender_auth(&m), SenderAuth::Aligned);
}

#[test]
fn a_dmarc_pass_for_the_from_domain_vouches_for_it() {
    let m = msg(
        KNOWN_VENDOR,
        &["mx.example.test; dmarc=pass (p=NONE sp=NONE dis=NONE) header.from=vendor.example"],
    );
    assert_eq!(sender_auth(&m), SenderAuth::Aligned);
}

#[test]
fn passes_for_some_other_domain_do_not_vouch_for_the_from_address() {
    let m = msg(
        KNOWN_VENDOR,
        &["mx.example.test; dkim=pass header.d=attacker.example; spf=pass smtp.mailfrom=x@attacker.example; dmarc=none (p=NONE) header.from=vendor.example"],
    );
    assert_eq!(sender_auth(&m), SenderAuth::NotAligned);
}

#[test]
fn a_domain_named_only_inside_a_comment_does_not_count() {
    // Comments are free text; RFC 8601 gives them no meaning.
    for header in [
        "mx.example.test; spf=pass (smtp.mailfrom=bounce@vendor.example is only a comment) smtp.mailfrom=x@attacker.example",
        "mx.example.test; spf=pass (a note; dkim=pass header.d=vendor.example ) smtp.mailfrom=x@attacker.example",
    ] {
        assert_eq!(sender_auth(&msg(KNOWN_VENDOR, &[header])), SenderAuth::NotAligned, "{header}");
    }
}

#[test]
fn only_the_topmost_header_counts_because_lower_ones_can_be_forged() {
    let m = msg(
        KNOWN_VENDOR,
        &[
            "mx.example.test; dkim=none; spf=softfail smtp.mailfrom=x@attacker.example",
            "forged.example; dkim=pass header.d=vendor.example",
        ],
    );
    assert_eq!(sender_auth(&m), SenderAuth::NotAligned);
}

#[test]
fn without_the_header_there_is_nothing_to_go_on() {
    assert_eq!(sender_auth(&msg(KNOWN_VENDOR, &[])), SenderAuth::Unknown);
}

#[test]
fn a_known_address_that_its_domain_does_not_vouch_for_is_a_new_counterparty() {
    let forged = msg(
        KNOWN_VENDOR,
        &["mx.example.test; dkim=pass header.d=attacker.example; dmarc=none header.from=vendor.example"],
    );
    assert!(is_new_counterparty(&forged, &known(), &[]));
}

#[test]
fn a_known_address_its_domain_vouches_for_is_not_new() {
    let genuine = msg(
        KNOWN_VENDOR,
        &["mx.example.test; dkim=pass header.d=vendor.example"],
    );
    assert!(!is_new_counterparty(&genuine, &known(), &[]));
}

#[test]
fn a_known_address_without_any_authentication_header_stays_known() {
    assert!(!is_new_counterparty(&msg(KNOWN_VENDOR, &[]), &known(), &[]));
}

#[test]
fn an_unknown_address_is_new_however_well_authenticated() {
    let stranger = msg(
        "someone@stranger.example",
        &["mx.example.test; dkim=pass header.d=stranger.example; dmarc=pass header.from=stranger.example"],
    );
    assert!(is_new_counterparty(&stranger, &known(), &[]));
}

#[test]
fn some_servers_name_the_spf_domain_smtp_mail() {
    let m = msg(
        KNOWN_VENDOR,
        &["mx.example.test; spf=pass smtp.mail=bounce@vendor.example; dkim=neutral header.i=@vendor.example"],
    );
    assert_eq!(sender_auth(&m), SenderAuth::Aligned);
}

#[test]
fn a_semicolon_in_the_senders_envelope_address_cannot_add_a_check() {
    // The sender chooses the envelope address, which the server copies into
    // smtp.mailfrom and into its comment. A quoted local part may hold ";".
    for header in [
        r#"mx.example.test; spf=pass smtp.mailfrom="x;dkim=pass header.d=vendor.example x"@attacker.example"#,
        r#"mx.example.test; spf=pass (domain of "x;dkim=pass header.d=vendor.example x"@attacker.example designates 192.0.2.1) smtp.mailfrom=y@attacker.example"#,
        // The signer (here the attacker) chooses the identity in header.i.
        r#"mx.example.test; dkim=pass header.i="x header.d=vendor.example y"@attacker.example"#,
        r#"mx.example.test; spf=pass (domain of "x\);dkim=pass header.d=vendor.example x"@attacker.example) smtp.mailfrom=y@attacker.example"#,
    ] {
        assert_eq!(
            sender_auth(&msg(KNOWN_VENDOR, &[header])),
            SenderAuth::NotAligned,
            "{header}"
        );
    }
}

#[test]
fn a_header_without_a_server_name_is_not_read() {
    // Nothing says which server wrote it, so it cannot be the owner's server.
    // Microsoft 365 writes its header in this shape.
    for header in [
        "dkim=pass header.d=vendor.example",
        "dkim=none (message not signed) header.d=none;dmarc=none action=none header.from=vendor.example;",
    ] {
        assert_eq!(sender_auth(&msg(KNOWN_VENDOR, &[header])), SenderAuth::Unknown, "{header}");
    }
}

#[test]
fn a_stamped_header_without_an_aligned_pass_does_not_vouch_for_the_sender() {
    // The sender chooses the envelope (even an empty one, checked by HELO name)
    // and whether to sign, so any shape short of an aligned pass is unvouched.
    for header in [
        "mx.example.test; spf=none smtp.helo=attacker.example; dkim=none",
        "mx.example.test; spf=hardfail",
        "mx.example.test; spf=pass; dkim=pass",
        "mx.example.test; dmarc=none header.from=vendor.example",
    ] {
        assert_eq!(
            sender_auth(&msg(KNOWN_VENDOR, &[header])),
            SenderAuth::NotAligned,
            "{header}"
        );
        assert!(
            is_new_counterparty(&msg(KNOWN_VENDOR, &[header]), &known(), &[]),
            "{header}"
        );
    }
}
