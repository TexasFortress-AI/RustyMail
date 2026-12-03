// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! IMAP SEARCH criteria and how they are written on the wire.

use super::*;

// Custom SearchCriteria enum (ensure it's public)
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum SearchCriteria {
    All,
    Answered,
    Deleted,
    Draft,
    Flagged,
    New,
    Old,
    Recent,
    Seen,
    Unanswered,
    Undeleted,
    Undraft,
    Unflagged,
    Unseen,
    Before(DateTime<Utc>),
    On(DateTime<Utc>),
    Since(DateTime<Utc>),
    Body(String),
    From(String),
    Subject(String),
    Text(String),
    To(String),
    Uid(Vec<u32>),
    And(Vec<SearchCriteria>),
    Or(Vec<SearchCriteria>),
    Not(Box<SearchCriteria>),
}

impl fmt::Display for SearchCriteria {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SearchCriteria::All => write!(f, "ALL"),
            SearchCriteria::Answered => write!(f, "ANSWERED"),
            SearchCriteria::Deleted => write!(f, "DELETED"),
            SearchCriteria::Draft => write!(f, "DRAFT"),
            SearchCriteria::Flagged => write!(f, "FLAGGED"),
            SearchCriteria::New => write!(f, "NEW"),
            SearchCriteria::Old => write!(f, "OLD"),
            SearchCriteria::Recent => write!(f, "RECENT"),
            SearchCriteria::Seen => write!(f, "SEEN"),
            SearchCriteria::Unanswered => write!(f, "UNANSWERED"),
            SearchCriteria::Undeleted => write!(f, "UNDELETED"),
            SearchCriteria::Undraft => write!(f, "UNDRAFT"),
            SearchCriteria::Unflagged => write!(f, "UNFLAGGED"),
            SearchCriteria::Unseen => write!(f, "UNSEEN"),
            SearchCriteria::Before(date) => write!(f, "BEFORE {}", date.format("%d-%b-%Y")),
            SearchCriteria::On(date) => write!(f, "ON {}", date.format("%d-%b-%Y")),
            SearchCriteria::Since(date) => write!(f, "SINCE {}", date.format("%d-%b-%Y")),
            SearchCriteria::Body(text) => write!(f, "BODY \"{}\"", Self::escape_search_text(text)),
            SearchCriteria::From(text) => write!(f, "FROM \"{}\"", Self::escape_search_text(text)),
            SearchCriteria::Subject(text) => {
                write!(f, "SUBJECT \"{}\"", Self::escape_search_text(text))
            }
            SearchCriteria::Text(text) => write!(f, "TEXT \"{}\"", Self::escape_search_text(text)),
            SearchCriteria::To(text) => write!(f, "TO \"{}\"", Self::escape_search_text(text)),
            SearchCriteria::Uid(uids) => write!(
                f,
                "UID {}",
                uids.iter()
                    .map(|u| u.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            SearchCriteria::And(criteria) => write!(
                f,
                "({})",
                criteria
                    .iter()
                    .map(|c| c.to_string())
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
            SearchCriteria::Or(criteria) => write!(
                f,
                "(OR {})",
                criteria
                    .iter()
                    .map(|c| c.to_string())
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
            SearchCriteria::Not(criterion) => write!(f, "NOT {}", criterion),
        }
    }
}

impl SearchCriteria {
    /// Escapes text for IMAP search queries
    fn escape_search_text(text: &str) -> String {
        // Escape quotes and backslashes in search text
        text.replace('\\', "\\\\").replace('"', "\\\"")
    }

    /// Creates a compound AND search criteria
    pub fn and(criteria: Vec<SearchCriteria>) -> Self {
        SearchCriteria::And(criteria)
    }

    /// Creates a compound OR search criteria
    pub fn or(criteria: Vec<SearchCriteria>) -> Self {
        SearchCriteria::Or(criteria)
    }

    /// Creates a NOT search criteria
    #[allow(clippy::should_implement_trait)]
    pub fn not(criterion: SearchCriteria) -> Self {
        SearchCriteria::Not(Box::new(criterion))
    }

    /// Helper to create subject search
    pub fn subject<S: Into<String>>(text: S) -> Self {
        SearchCriteria::Subject(text.into())
    }

    /// Helper to create from search
    pub fn from<S: Into<String>>(text: S) -> Self {
        SearchCriteria::From(text.into())
    }

    /// Helper to create to search
    pub fn to<S: Into<String>>(text: S) -> Self {
        SearchCriteria::To(text.into())
    }

    /// Helper to create body search
    pub fn body<S: Into<String>>(text: S) -> Self {
        SearchCriteria::Body(text.into())
    }

    /// Helper to create text search (searches entire message)
    pub fn text<S: Into<String>>(text: S) -> Self {
        SearchCriteria::Text(text.into())
    }

    /// Helper to create date range search
    pub fn date_range(since: DateTime<Utc>, before: DateTime<Utc>) -> Self {
        SearchCriteria::And(vec![
            SearchCriteria::Since(since),
            SearchCriteria::Before(before),
        ])
    }
}

#[cfg(test)]
mod search_tests {
    use super::*;
    use chrono::{TimeZone, Utc};

    #[test]
    fn test_search_criteria_display() {
        // Test simple criteria
        assert_eq!(SearchCriteria::All.to_string(), "ALL");
        assert_eq!(SearchCriteria::Unseen.to_string(), "UNSEEN");
        assert_eq!(SearchCriteria::Flagged.to_string(), "FLAGGED");

        // Test text criteria with proper quoting
        assert_eq!(
            SearchCriteria::Subject("test".to_string()).to_string(),
            "SUBJECT \"test\""
        );
        assert_eq!(
            SearchCriteria::From("user@example.com".to_string()).to_string(),
            "FROM \"user@example.com\""
        );
        assert_eq!(
            SearchCriteria::Body("hello world".to_string()).to_string(),
            "BODY \"hello world\""
        );

        // Test text escaping
        assert_eq!(
            SearchCriteria::Subject("test \"quoted\"".to_string()).to_string(),
            "SUBJECT \"test \\\"quoted\\\"\""
        );
    }

    #[test]
    fn test_search_criteria_compound() {
        let criteria = SearchCriteria::And(vec![
            SearchCriteria::From("sender@example.com".to_string()),
            SearchCriteria::Unseen,
        ]);
        assert_eq!(criteria.to_string(), "(FROM \"sender@example.com\" UNSEEN)");

        let or_criteria = SearchCriteria::Or(vec![
            SearchCriteria::Subject("urgent".to_string()),
            SearchCriteria::Subject("important".to_string()),
        ]);
        assert_eq!(
            or_criteria.to_string(),
            "(OR SUBJECT \"urgent\" SUBJECT \"important\")"
        );
    }

    #[test]
    fn test_search_criteria_dates() {
        let date = Utc.with_ymd_and_hms(2024, 1, 15, 0, 0, 0).unwrap();
        assert_eq!(SearchCriteria::Since(date).to_string(), "SINCE 15-Jan-2024");
        assert_eq!(
            SearchCriteria::Before(date).to_string(),
            "BEFORE 15-Jan-2024"
        );
    }

    #[test]
    fn test_search_criteria_helpers() {
        assert_eq!(
            SearchCriteria::subject("test"),
            SearchCriteria::Subject("test".to_string())
        );
        assert_eq!(
            SearchCriteria::from("user@example.com"),
            SearchCriteria::From("user@example.com".to_string())
        );

        let and_criteria = SearchCriteria::and(vec![
            SearchCriteria::Unseen,
            SearchCriteria::subject("important"),
        ]);
        assert!(matches!(and_criteria, SearchCriteria::And(_)));
    }
}

// --- New Types for Added Features ---
