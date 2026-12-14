// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Inline style declarations that hide an element's text from the reader.
//! The dashboard removes the same declarations so the owner sees that text
//! (frontend/.../utils/revealHiddenStyle.ts); keep the two lists in step.

/// Font sizes below these are unreadable, by unit.
const TINY_FONT: [(&str, f64); 5] = [
    ("px", 2.0),
    ("pt", 2.0),
    ("em", 0.2),
    ("rem", 0.2),
    ("%", 20.0),
];
const NEARLY_TRANSPARENT: f64 = 0.1;
const ZERO_SIZE_PROPERTIES: [&str; 5] =
    ["height", "max-height", "width", "max-width", "line-height"];

/// Whether any declaration in an inline `style` attribute hides the text.
pub fn hides_text(style: &str) -> bool {
    style.split(';').any(|declaration| {
        let Some((property, value)) = declaration.split_once(':') else {
            return false;
        };
        let value = value.to_ascii_lowercase().replace("!important", "");
        hides(&property.trim().to_ascii_lowercase(), value.trim())
    })
}

fn hides(property: &str, value: &str) -> bool {
    match property {
        "display" => value == "none",
        "visibility" => value == "hidden" || value == "collapse",
        "opacity" => value.parse::<f64>().is_ok_and(|o| o < NEARLY_TRANSPARENT),
        "font-size" => is_tiny_font(value),
        "mso-hide" => value == "all",
        "text-indent" => value.starts_with('-'),
        "position" => value == "absolute" || value == "fixed",
        "clip" | "clip-path" => true,
        "transform" => scales_to_zero(value),
        "color" => is_transparent(value),
        _ => {
            ZERO_SIZE_PROPERTIES.contains(&property)
                && number_and_unit(value).is_some_and(|(n, _)| n == 0.0)
        }
    }
}

fn number_and_unit(value: &str) -> Option<(f64, &str)> {
    let split = value
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .unwrap_or(value.len());
    let number = value[..split].parse().ok()?;
    let unit = value[split..].trim();
    unit.chars()
        .all(|c| c.is_ascii_lowercase() || c == '%')
        .then_some((number, unit))
}

fn is_tiny_font(value: &str) -> bool {
    number_and_unit(value).is_some_and(|(size, unit)| {
        size == 0.0
            || TINY_FONT
                .iter()
                .any(|(u, limit)| *u == unit && size < *limit)
    })
}

fn scales_to_zero(value: &str) -> bool {
    ["scale(", "scalex(", "scaley("].iter().any(|function| {
        value.match_indices(function).any(|(at, _)| {
            let argument = value[at + function.len()..]
                .split([',', ')'])
                .next()
                .unwrap_or("");
            argument.trim().parse::<f64>().is_ok_and(|n| n == 0.0)
        })
    })
}

fn is_transparent(value: &str) -> bool {
    value == "transparent"
        || value
            .strip_prefix("rgba(")
            .and_then(|args| args.trim_end_matches(')').rsplit(',').next())
            .is_some_and(|alpha| alpha.trim().parse::<f64>().is_ok_and(|a| a == 0.0))
}
