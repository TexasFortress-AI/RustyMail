// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What the owner typed in the search box, as terms the search index understands.

/// A query that starts with one of these is a question, not a list of words to find.
const QUESTION_WORDS: [&str; 11] = [
    "what", "when", "who", "why", "how", "did", "does", "is", "are", "where", "which",
];
const QUESTION_MARK: char = '?';
/// Words of a question that say nothing about which mail is meant.
const QUESTION_STOP_WORDS: [&str; 38] = [
    "what", "when", "who", "why", "how", "did", "does", "do", "is", "are", "was", "were", "the",
    "a", "an", "on", "of", "for", "to", "in", "we", "our", "my", "i", "it", "and", "or", "with",
    "about", "that", "this", "be", "have", "has", "where", "which", "us", "me",
];

/// The search box's text, split into the terms to look for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedQuery {
    /// Lower-case terms, each starting and ending with a letter or digit.
    pub terms: Vec<String>,
    /// A question matches mail holding any of its terms; anything else must hold all of them.
    pub is_question: bool,
}

pub fn parse_query(input: &str) -> ParsedQuery {
    let trimmed = input.trim();
    let first_word = trimmed
        .split_whitespace()
        .next()
        .map(|word| word.to_lowercase())
        .unwrap_or_default();
    let is_question =
        trimmed.ends_with(QUESTION_MARK) || QUESTION_WORDS.contains(&first_word.as_str());
    let terms = trimmed
        .split_whitespace()
        .map(|word| {
            word.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
        })
        .filter(|term| !term.is_empty())
        .filter(|term| !(is_question && QUESTION_STOP_WORDS.contains(&term.as_str())))
        .collect();
    ParsedQuery { terms, is_question }
}

/// The FTS5 MATCH expression for the query: every term matches from the start of a
/// word ("lien" finds "liens", never "client"). `None` when there is nothing to look for.
pub fn fts_match_expression(parsed: &ParsedQuery) -> Option<String> {
    if parsed.terms.is_empty() {
        return None;
    }
    let joiner = if parsed.is_question { " OR " } else { " AND " };
    let phrases: Vec<String> = parsed
        .terms
        .iter()
        .map(|term| format!("\"{}\"*", term.replace('"', "\"\"")))
        .collect();
    Some(phrases.join(joiner))
}
