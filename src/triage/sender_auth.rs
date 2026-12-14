// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Whether the owner's mail server vouches that a message came from its From
//! address's domain. Anyone can write any From address; only a DKIM signature,
//! an SPF pass or a DMARC pass for that domain (or another domain of the same
//! organisation, as DMARC's relaxed alignment allows) shows the domain sent it.
//!
//! Only the topmost Authentication-Results header is read: the owner's receiving
//! server adds it above everything the sender wrote, so lower ones can be forged.

use super::counterparty::registrable_domain;
use super::message::TriageMessage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SenderAuth {
    /// A pass for the From address's own organisation.
    Aligned,
    /// The server checked, and nothing passed for the From address's organisation
    /// (fails closed: the sender chooses the envelope and whether to sign).
    NotAligned,
    /// No Authentication-Results header: the server says nothing either way.
    Unknown,
}

const AUTH_RESULTS: &str = "authentication-results";

pub fn sender_auth(message: &TriageMessage) -> SenderAuth {
    let Some(results) = message.header(AUTH_RESULTS) else {
        return SenderAuth::Unknown;
    };
    let from_org = message
        .from_address
        .rsplit_once('@')
        .map(|(_, domain)| registrable_domain(domain))
        .unwrap_or_default();
    // The first part is the server's own name, which never reads as a check.
    let checks = split_checks(&results.to_ascii_lowercase());
    if !from_org.is_empty() && checks.iter().any(|check| passes_for(check, &from_org)) {
        SenderAuth::Aligned
    } else {
        SenderAuth::NotAligned
    }
}

/// One check, e.g. `dkim=pass header.d=example.com`, passed for `from_org`.
fn passes_for(check: &str, from_org: &str) -> bool {
    let mut words = check.split_whitespace();
    let Some(method) = words.next() else {
        return false;
    };
    let properties: Vec<&str> = words.collect();
    let domain_of = |key: &str| {
        properties
            .iter()
            .find_map(|p| p.strip_prefix(key))
            .map(|value| value.rsplit('@').next().unwrap_or(value).to_string())
    };
    let same_org = |domain: Option<String>| {
        domain.is_some_and(|d| !d.is_empty() && registrable_domain(&d) == from_org)
    };
    match method {
        "dkim=pass" => same_org(domain_of("header.d=").or_else(|| domain_of("header.i="))),
        // RFC 8601 names it smtp.mailfrom; some servers still write smtp.mail.
        "spf=pass" => same_org(domain_of("smtp.mailfrom=").or_else(|| domain_of("smtp.mail="))),
        // DMARC passes only for the From domain; header.from names it.
        "dmarc=pass" => domain_of("header.from=").is_none_or(|d| same_org(Some(d))),
        _ => false,
    }
}

/// The header split into its `;`-separated checks, per RFC 8601: comments are
/// dropped, and so is a quoted string (e.g. an envelope local part the sender
/// chose), so neither can add a check or a property.
fn split_checks(results: &str) -> Vec<String> {
    let mut checks = vec![String::new()];
    let (mut comment_depth, mut quoted, mut escaped) = (0usize, false, false);
    for c in results.chars() {
        let current = checks.last_mut().expect("never empty");
        if escaped {
            escaped = false;
        } else if c == '\\' && (quoted || comment_depth > 0) {
            escaped = true;
        } else if comment_depth > 0 {
            match c {
                '(' => comment_depth += 1,
                ')' => comment_depth -= 1,
                _ => {}
            }
        } else if quoted {
            quoted = c != '"';
        } else {
            match c {
                '"' => quoted = true,
                '(' => comment_depth = 1,
                ';' => checks.push(String::new()),
                _ => current.push(c),
            }
        }
    }
    checks
}
