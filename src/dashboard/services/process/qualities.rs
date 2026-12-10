// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What the owner sets on a task beyond its title, description and dates. They
//! are kept with the entry and handed to Todo Tooling when its card is made;
//! after that they are changed there.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// The values Todo Tooling takes for how much energy a task needs.
pub const ENERGIES: [&str; 3] = ["low", "medium", "high"];
const DAY_FORMAT: &str = "%Y-%m-%d";

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CardQualities {
    /// The day the owner means to work on it, YYYY-MM-DD.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub planned_on: Option<String>,
    /// Important now.
    #[serde(default, skip_serializing_if = "is_false")]
    pub flagged: bool,
    /// One of `ENERGIES`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub energy: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estimate_minutes: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// What doing it gains the owner, in their own words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gain: Option<String>,
}

/// The text without the blanks around it; none when nothing is left.
pub(super) fn filled(text: Option<String>) -> Option<String> {
    text.map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

/// Whether `day` is a date as Todo Tooling takes one, YYYY-MM-DD.
pub(super) fn is_day(day: &str) -> bool {
    NaiveDate::parse_from_str(day, DAY_FORMAT).is_ok()
}

impl CardQualities {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The same qualities without blanks: empty text and empty tags are dropped.
    pub fn tidied(self) -> Self {
        Self {
            planned_on: filled(self.planned_on),
            flagged: self.flagged,
            energy: filled(self.energy),
            estimate_minutes: self.estimate_minutes,
            tags: self
                .tags
                .into_iter()
                .filter_map(|tag| filled(Some(tag)))
                .collect(),
            gain: filled(self.gain),
        }
    }

    /// Why these cannot be kept, for the owner to read; none when they can.
    pub fn problem(&self) -> Option<String> {
        if let Some(energy) = &self.energy {
            if !ENERGIES.contains(&energy.as_str()) {
                return Some(format!("Energy is one of {}.", ENERGIES.join(", ")));
            }
        }
        if let Some(day) = &self.planned_on {
            if !is_day(day) {
                return Some("The planned day is not a date.".to_string());
            }
        }
        if self.estimate_minutes == Some(0) {
            return Some("An estimate is at least a minute.".to_string());
        }
        None
    }

    /// As kept with an entry: JSON, or nothing when none is set.
    pub fn stored(&self) -> Option<String> {
        (!self.is_empty()).then(|| serde_json::to_string(self).unwrap_or_default())
    }

    /// Read back from an entry. What cannot be read counts as none set.
    pub fn from_stored(stored: Option<&str>) -> Self {
        stored
            .and_then(|json| serde_json::from_str(json).ok())
            .unwrap_or_default()
    }
}
