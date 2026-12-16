// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Which conversation a mail belongs to, from its threading headers.

const MESSAGE_ID_OPEN: char = '<';
const MESSAGE_ID_CLOSE: char = '>';
/// Key prefix for a mail that carries no Message-ID at all: it is its own conversation.
const LONE_MAIL_KEY_PREFIX: &str = "mail:";

/// The key every mail of one conversation shares: the Message-ID the conversation
/// started with. References lists the whole chain oldest first; a reply without it
/// still names its parent in In-Reply-To; the first mail has only its own id.
pub fn conversation_key(
    references: Option<&str>,
    in_reply_to: Option<&str>,
    message_id: Option<&str>,
    email_id: i64,
) -> String {
    [references, in_reply_to, message_id]
        .into_iter()
        .flatten()
        .find_map(first_message_id)
        .unwrap_or_else(|| format!("{LONE_MAIL_KEY_PREFIX}{email_id}"))
}

/// The first `<id>` in a header value; a bare value without brackets counts as one id.
fn first_message_id(header: &str) -> Option<String> {
    let header = header.trim();
    if header.is_empty() {
        return None;
    }
    let id = match header.find(MESSAGE_ID_OPEN) {
        Some(open) => {
            let from_id = &header[open + MESSAGE_ID_OPEN.len_utf8()..];
            let end = from_id.find(MESSAGE_ID_CLOSE).unwrap_or(from_id.len());
            &from_id[..end]
        }
        None => header.split_whitespace().next().unwrap_or(header),
    };
    let id = id.trim();
    (!id.is_empty()).then(|| id.to_lowercase())
}
