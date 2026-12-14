// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Builds outgoing messages: the one place sends and drafts are composed.

use super::{SendEmailRequest, SmtpError};
use crate::dashboard::services::account::Account;
use crate::dashboard::services::message_id::new_message_id;
use lettre::message::header::ContentType;
use lettre::message::{Mailbox, MultiPart, SinglePart};
use lettre::Message;

/// Compose `request` as a message from `account`: the account's name in
/// From, a new Message-ID, reply headers when given, and a plain-text body
/// with an HTML alternative when there is one. Bcc recipients go into the
/// envelope only; lettre drops the Bcc header when building.
pub fn compose_message(
    account: &Account,
    request: &SendEmailRequest,
) -> Result<Message, SmtpError> {
    let mut builder = Message::builder()
        .from(from_mailbox(account)?)
        .message_id(Some(new_message_id(&account.email_address)))
        .subject(&request.subject);
    if let Some(id) = &request.in_reply_to {
        builder = builder.in_reply_to(id.clone());
    }
    if let Some(ids) = &request.references {
        builder = builder.references(ids.clone());
    }
    for address in &request.to {
        builder = builder.to(parse_mailbox("to", address)?);
    }
    for address in request.cc.iter().flatten() {
        builder = builder.cc(parse_mailbox("cc", address)?);
    }
    for address in request.bcc.iter().flatten() {
        builder = builder.bcc(parse_mailbox("bcc", address)?);
    }
    let message = match &request.body_html {
        Some(html) => builder.multipart(
            MultiPart::alternative()
                .singlepart(
                    SinglePart::builder()
                        .header(ContentType::TEXT_PLAIN)
                        .body(request.body.clone()),
                )
                .singlepart(
                    SinglePart::builder()
                        .header(ContentType::TEXT_HTML)
                        .body(html.clone()),
                ),
        )?,
        None => builder
            .header(ContentType::TEXT_PLAIN)
            .body(request.body.clone())?,
    };
    Ok(message)
}

/// The account as a From mailbox, its display name quoted when it holds
/// characters that would otherwise be read as address syntax.
fn from_mailbox(account: &Account) -> Result<Mailbox, SmtpError> {
    let text = if account.display_name.is_empty() {
        account.email_address.clone()
    } else if account
        .display_name
        .contains(|c: char| "()<>[]:;@\\,\"".contains(c))
    {
        format!(
            "\"{}\" <{}>",
            account.display_name.replace('"', "\\\""),
            account.email_address
        )
    } else {
        format!("{} <{}>", account.display_name, account.email_address)
    };
    text.parse()
        .map_err(|e| SmtpError::ConfigError(format!("Invalid from address: {}", e)))
}

fn parse_mailbox(field: &str, address: &str) -> Result<Mailbox, SmtpError> {
    address
        .parse()
        .map_err(|e| SmtpError::InvalidAddress(format!("{} address {}: {}", field, address, e)))
}

/// The References header for a reply: the parent's References, then the
/// parent's Message-ID (RFC 5322 section 3.6.4).
pub fn reply_references(parent_message_id: &str, parent_references: Option<&str>) -> String {
    match parent_references.map(str::trim).filter(|r| !r.is_empty()) {
        Some(thread) => format!("{} {}", thread, parent_message_id),
        None => parent_message_id.to_string(),
    }
}
