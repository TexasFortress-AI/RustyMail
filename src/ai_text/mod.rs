// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The text of an email that an AI model reads: what the owner sees. The
//! dashboard shows the HTML part when there is one, so a model reads that
//! part's visible text, not a plain-text part that may say something else.

mod hiding_style;
mod tool_result;
mod visible_text;

pub use tool_result::for_model;
pub use visible_text::visible_text;

/// The body a model reads: the visible text of the HTML part if the email has
/// one, otherwise its plain-text part.
pub fn model_body(text: Option<&str>, html: Option<&str>) -> String {
    match html.filter(|h| !h.trim().is_empty()) {
        Some(html) => visible_text(html),
        None => text.unwrap_or_default().to_string(),
    }
}
