// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Tool results on their way to a model: each email in them keeps one body,
//! the text the owner sees (see `model_body`), and no raw HTML.

use super::model_body;
use serde_json::Value;

/// Plain-text and HTML body fields, as the cache (`body_*`) and the IMAP
/// fetch (`*_body`) name them.
const BODY_FIELDS: [(&str, &str); 2] = [("body_text", "body_html"), ("text_body", "html_body")];

/// Replace every email's plain and HTML bodies with the text a model reads.
pub fn for_model(value: &mut Value) {
    match value {
        Value::Object(object) => {
            for (text_field, html_field) in BODY_FIELDS {
                if let Some(html) = object.remove(html_field) {
                    let text = object.get(text_field).and_then(Value::as_str);
                    let body = model_body(text, html.as_str());
                    object.insert(text_field.to_string(), Value::String(body));
                }
            }
            object.values_mut().for_each(for_model);
        }
        Value::Array(items) => items.iter_mut().for_each(for_model),
        _ => {}
    }
}
