// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Text with the matched words marked, as pieces a page can show without parsing HTML.

use serde::Serialize;

/// The search index wraps each matched word in these two control characters, which
/// never occur in mail text, so the text itself needs no escaping.
pub const HIT_START: char = '\u{1}';
pub const HIT_END: char = '\u{2}';

/// A run of text that is, or is not, a matched word.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TextPart {
    pub text: String,
    pub hit: bool,
}

/// Splits text marked with `HIT_START`/`HIT_END` into its matched and unmatched runs.
pub fn split_marked(marked: &str) -> Vec<TextPart> {
    let mut parts = Vec::new();
    let mut rest = marked;
    while let Some(start) = rest.find(HIT_START) {
        push_part(&mut parts, &rest[..start], false);
        let from_hit = &rest[start + HIT_START.len_utf8()..];
        let end = from_hit.find(HIT_END).unwrap_or(from_hit.len());
        push_part(&mut parts, &from_hit[..end], true);
        rest = from_hit.get(end + HIT_END.len_utf8()..).unwrap_or("");
    }
    push_part(&mut parts, rest, false);
    parts
}

/// Text with nothing marked.
pub fn unmarked(text: &str) -> Vec<TextPart> {
    let mut parts = Vec::new();
    push_part(&mut parts, text, false);
    parts
}

fn push_part(parts: &mut Vec<TextPart>, text: &str, hit: bool) {
    if !text.is_empty() {
        parts.push(TextPart {
            text: text.to_string(),
            hit,
        });
    }
}

/// The text of `parts` without the marks.
pub fn plain(parts: &[TextPart]) -> String {
    parts.iter().map(|part| part.text.as_str()).collect()
}
