// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The text of an HTML email as the owner sees it in the dashboard, without
//! what the dashboard never shows (scripts, styles, the head) and without text
//! hidden by inline styles, which can carry instructions aimed at a model.

use super::hiding_style::hides_text;
use ego_tree::iter::Edge;
use scraper::{Html, Node};

/// Elements whose content the dashboard's sanitiser drops (DOMPurify's
/// FORBID_CONTENTS defaults that can hold text). The parser keeps text in
/// <head> only inside these, so <head> itself needs no entry.
const NEVER_SHOWN: [&str; 12] = [
    "title", "script", "style", "template", "noscript", "iframe", "object", "svg", "math",
    "noembed", "noframes", "xmp",
];
/// Elements that start a new line.
const BLOCKS: [&str; 20] = [
    "p",
    "div",
    "br",
    "tr",
    "li",
    "ul",
    "ol",
    "table",
    "blockquote",
    "pre",
    "hr",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "center",
    "section",
    "article",
];
/// Table cells: separated by a space on their line.
const CELLS: [&str; 2] = ["td", "th"];

/// The visible text, one line per block, with runs of spaces collapsed.
pub fn visible_text(html: &str) -> String {
    let document = Html::parse_document(html);
    let mut raw = String::new();
    let mut hidden_until = None;
    for edge in document.tree.root().traverse() {
        match edge {
            Edge::Open(node) if hidden_until.is_none() => match node.value() {
                Node::Text(text) => raw.push_str(text),
                Node::Element(element) => {
                    let name = element.name();
                    let hidden = NEVER_SHOWN.contains(&name)
                        || element.attr("style").is_some_and(hides_text);
                    if hidden {
                        hidden_until = Some(node.id());
                    } else if BLOCKS.contains(&name) {
                        raw.push('\n');
                    }
                }
                _ => {}
            },
            Edge::Close(node) if hidden_until == Some(node.id()) => hidden_until = None,
            Edge::Close(node) if hidden_until.is_none() => {
                if let Node::Element(element) = node.value() {
                    if BLOCKS.contains(&element.name()) {
                        raw.push('\n');
                    } else if CELLS.contains(&element.name()) {
                        raw.push(' ');
                    }
                }
            }
            _ => {}
        }
    }
    tidy(&raw)
}

/// One line per non-empty line of `raw`, each with its whitespace collapsed.
fn tidy(raw: &str) -> String {
    raw.lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}
