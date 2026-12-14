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

/// Whether the From address's domain vouched for the message, by the results
/// the account's own server wrote (`trusted_auth`); Unknown without them.
pub fn sender_auth(message: &TriageMessage) -> SenderAuth {
    let Some(checks) = &message.trusted_auth else {
        return SenderAuth::Unknown;
    };
    let from_org = message
        .from_address
        .rsplit_once('@')
        .map(|(_, domain)| registrable_domain(domain))
        .unwrap_or_default();
    if !from_org.is_empty()
        && checks
            .iter()
            .any(|check| passes_for(&check.text, &from_org))
    {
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

/// One `;`-separated part of an Authentication-Results header, lowercased.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct AuthCheck {
    /// The check without comments or quoted strings, e.g. `dkim=pass header.d=a.test`.
    pub text: String,
    /// The text of its (comments), which the receiving server wrote.
    pub comments: String,
}

impl AuthCheck {
    /// The check's `method=result`, e.g. `spf=fail`: its first word only, so a
    /// property value the sender chose cannot pose as one.
    pub fn result(&self) -> &str {
        self.text.split_whitespace().next().unwrap_or("")
    }

    /// Whether one of its properties is exactly `property`, e.g. `policy.dmarc=none`.
    pub fn has_property(&self, property: &str) -> bool {
        self.text.split_whitespace().skip(1).any(|p| p == property)
    }
}

/// Believe the topmost Authentication-Results header only if one of `trusted`
/// (the account's own receiving servers) wrote it, as RFC 8601 section 7.1
/// asks: anyone can add the header, and only our server's is on top. Lower
/// headers are never read, even when they name our server.
///
/// Sets `message.trusted_auth`. Returns the name of the server that wrote the
/// header when it is not trusted, for the log.
pub fn trust_results_from(message: &mut TriageMessage, trusted: &[String]) -> Option<String> {
    message.trusted_auth = None;
    let mut checks = split_checks(&message.header(AUTH_RESULTS)?.to_ascii_lowercase());
    let writer = authserv_id(&checks[0]);
    if trusted
        .iter()
        .any(|server| server.eq_ignore_ascii_case(&writer))
    {
        checks.remove(0);
        message.trusted_auth = Some(checks);
        None
    } else {
        Some(writer)
    }
}

/// The server name (authserv-id) a header opens with, before its first `;`:
/// one word, optionally followed by a version number. A first part holding a
/// check (`dkim=pass ...`) names no server: Microsoft 365 writes it that way.
fn authserv_id(first: &AuthCheck) -> String {
    let mut words = first.text.split_whitespace();
    match (words.next(), words.next(), words.next()) {
        (Some(name), None, None) if !name.contains('=') => name.to_string(),
        (Some(name), Some(version), None)
            if !name.contains('=') && version.bytes().all(|b| b.is_ascii_digit()) =>
        {
            name.to_string()
        }
        _ => String::from("(no server name)"),
    }
}

/// The header split into its `;`-separated checks, per RFC 8601. Comments are kept apart from the check, and a quoted string
/// (e.g. an envelope local part the sender chose) is dropped, so neither can add
/// a check or a property.
fn split_checks(results: &str) -> Vec<AuthCheck> {
    let mut checks = vec![AuthCheck::default()];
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
            current
                .comments
                .push(if comment_depth > 0 { c } else { ' ' });
        } else if quoted {
            quoted = c != '"';
        } else {
            match c {
                '"' => quoted = true,
                '(' => comment_depth = 1,
                ';' => checks.push(AuthCheck::default()),
                _ => current.text.push(c),
            }
        }
    }
    checks
}
