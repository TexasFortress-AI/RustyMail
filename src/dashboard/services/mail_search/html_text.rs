// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The words of an HTML mail body, without its tags, scripts and styles.

/// Elements whose content is never something a person reads.
const SKIPPED_ELEMENTS: [&str; 3] = ["script", "style", "head"];
const TAG_OPEN: char = '<';
const TAG_CLOSE: char = '>';
const COMMENT_OPEN: &str = "<!--";
const COMMENT_CLOSE: &str = "-->";
const ENTITY_OPEN: char = '&';
const ENTITY_CLOSE: char = ';';
/// The longest entity worth looking for (`&#x10FFFF;`), counted after the `&`.
const ENTITY_MAX_LEN: usize = 9;
const NAMED_ENTITIES: [(&str, char); 6] = [
    ("amp", '&'),
    ("lt", '<'),
    ("gt", '>'),
    ("quot", '"'),
    ("apos", '\''),
    ("nbsp", ' '),
];

/// The readable text of `html`: tags dropped, entities decoded, runs of whitespace
/// collapsed to one space. Text between two tags stays separate words.
pub fn html_to_text(html: &str) -> String {
    let mut text = String::with_capacity(html.len() / 2);
    let mut rest = html;
    while let Some(open) = rest.find(TAG_OPEN) {
        push_decoded(&mut text, &rest[..open]);
        let from_tag = &rest[open..];
        match after_markup(from_tag) {
            Some(after) => {
                text.push(' ');
                rest = after;
            }
            // A lone "<" that never closes is text, not a tag.
            None => {
                text.push(TAG_OPEN);
                rest = &from_tag[TAG_OPEN.len_utf8()..];
            }
        }
    }
    push_decoded(&mut text, rest);
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What follows the comment, skipped element or tag that `from_tag` starts with.
fn after_markup(from_tag: &str) -> Option<&str> {
    if from_tag.starts_with(COMMENT_OPEN) {
        return Some(after(from_tag, COMMENT_CLOSE).unwrap_or(""));
    }
    let name = opening_tag_name(from_tag);
    match SKIPPED_ELEMENTS.iter().find(|skipped| **skipped == name) {
        Some(skipped) => Some(after_element(from_tag, skipped)),
        None => after(from_tag, &TAG_CLOSE.to_string()),
    }
}

/// The lower-case name of an opening tag; empty for a closing tag or anything else.
fn opening_tag_name(from_tag: &str) -> String {
    from_tag[TAG_OPEN.len_utf8()..]
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn after<'a>(text: &'a str, end: &str) -> Option<&'a str> {
    text.find(end).map(|at| &text[at + end.len()..])
}

/// What follows the closing tag of the element `from_tag` opens; nothing if it never closes.
fn after_element<'a>(from_tag: &'a str, name: &str) -> &'a str {
    let closing = format!("</{name}");
    // ASCII lower-casing keeps every byte offset, so the position holds for `from_tag`.
    match from_tag.to_ascii_lowercase().find(&closing) {
        Some(at) => after(&from_tag[at..], &TAG_CLOSE.to_string()).unwrap_or(""),
        None => "",
    }
}

/// Appends `chunk` (text between tags) with its entities decoded.
fn push_decoded(text: &mut String, chunk: &str) {
    let mut rest = chunk;
    while let Some(amp) = rest.find(ENTITY_OPEN) {
        text.push_str(&rest[..amp]);
        let body = &rest[amp + ENTITY_OPEN.len_utf8()..];
        let decoded = body
            .find(ENTITY_CLOSE)
            .filter(|end| *end <= ENTITY_MAX_LEN)
            .and_then(|end| decode_entity(&body[..end]).map(|c| (c, end)));
        match decoded {
            Some((c, end)) => {
                text.push(c);
                rest = &body[end + ENTITY_CLOSE.len_utf8()..];
            }
            None => {
                text.push(ENTITY_OPEN);
                rest = body;
            }
        }
    }
    text.push_str(rest);
}

fn decode_entity(name: &str) -> Option<char> {
    if let Some(number) = name.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => number.parse::<u32>().ok()?,
        };
        return char::from_u32(code);
    }
    NAMED_ENTITIES
        .iter()
        .find(|(named, _)| *named == name)
        .map(|(_, c)| *c)
}
