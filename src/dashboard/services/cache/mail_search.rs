// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Ranked search over every folder and account, grouped by conversation.

use super::*;
use crate::dashboard::services::mail_search::conversations::conversation_key;
use crate::dashboard::services::mail_search::index_text::{attachment_names, body_for_index};
use crate::dashboard::services::mail_search::marked_text::{
    split_marked, unmarked, TextPart, HIT_END, HIT_START,
};
use crate::dashboard::services::mail_search::query::{fts_match_expression, parse_query};
use crate::dashboard::services::mail_search::{
    Conversation, MailHit, MailSearchRequest, MailSearchResults, MAX_CONVERSATION_LIMIT,
};
use sqlx::{QueryBuilder, Sqlite};

/// The most matching mails one search looks at before grouping them.
const MAX_HITS_SCANNED: usize = 400;
/// How much a match counts in each indexed column, in the index's column order:
/// subject, sender, recipients, body, attachments.
const COLUMN_WEIGHTS: [f64; 5] = [5.0, 3.0, 1.0, 1.0, 2.0];
const SUBJECT_COLUMN: usize = 0;
const BODY_COLUMN: usize = 3;
/// Words of the body shown around a match.
const SNIPPET_WORDS: usize = 28;
const SNIPPET_ELLIPSIS: &str = "…";
/// Characters of the body shown when nothing in it had to match.
const UNMATCHED_SNIPPET_CHARS: usize = 180;
/// A mail from today ranks this much above an equal match older than the window.
const RECENCY_BONUS_MAX: f64 = 2.0;
const RECENCY_WINDOW_DAYS: f64 = 90.0;
const SECONDS_PER_DAY: f64 = 86_400.0;
/// The separators IMAP servers put between a folder and its subfolders.
const FOLDER_DELIMITERS: [char; 2] = ['/', '.'];
const LIKE_ESCAPE: char = '\\';
const LIKE_WILDCARDS: [char; 2] = ['%', '_'];

const HIT_COLUMNS: &str = "e.id, e.uid, e.message_id, e.from_address, e.from_name, e.date, \
     e.internal_date, e.has_attachments, e.attachment_parts, e.in_reply_to, \
     e.references_header, f.name AS folder_name, f.account_id AS account_id";

impl CacheService {
    /// The readable text of one cached email: its plain text, else the words of
    /// its HTML. Empty for an email that is not cached.
    pub async fn mail_body_text(&self, email_id: i64) -> Result<String, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let row = sqlx::query("SELECT body_text, body_html FROM emails WHERE id = ?")
            .bind(email_id)
            .fetch_optional(pool)
            .await?;
        Ok(row.map_or_else(String::new, |row| {
            body_for_index(
                row.get::<Option<String>, _>("body_text").as_deref(),
                row.get::<Option<String>, _>("body_html").as_deref(),
            )
        }))
    }

    /// MCP returns individual messages in one account, optionally in one exact
    /// folder. Use the dashboard's index, query rules and column weights without
    /// grouping conversations or broadening the caller's folder to descendants.
    pub async fn search_indexed_emails_for_account(
        &self,
        folder_name: &str,
        query: &str,
        limit: usize,
        account_id: &str,
    ) -> Result<Vec<CachedEmail>, CacheError> {
        let Some(expression) = fts_match_expression(&parse_query(query)) else {
            return Ok(Vec::new());
        };
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let mut qb: QueryBuilder<Sqlite> = QueryBuilder::new(
            "SELECT e.* FROM email_search JOIN emails e ON e.id = email_search.rowid \
             JOIN folders f ON f.id = e.folder_id WHERE email_search MATCH ",
        );
        qb.push_bind(expression)
            .push(" AND f.account_id = ")
            .push_bind(account_id);
        if !folder_name.is_empty() {
            let Some(folder) = self
                .get_folder_from_cache_for_account(folder_name, account_id)
                .await
            else {
                return Ok(Vec::new());
            };
            qb.push(" AND e.folder_id = ").push_bind(folder.id);
        }
        qb.push(" ORDER BY ")
            .push(relevance_sql())
            .push(", e.id DESC LIMIT ");
        qb.push_bind(i64::try_from(limit).unwrap_or(i64::MAX));

        self.index_pending_emails().await?;
        let rows = qb.build().fetch_all(pool).await?;
        Ok(Self::cached_search_results(rows))
    }

    /// Finds mail by the typed text and the filters, best match first, one entry per
    /// conversation. Without text, the filters alone select mail, newest first.
    pub async fn search_mail(
        &self,
        request: &MailSearchRequest,
    ) -> Result<MailSearchResults, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let parsed = parse_query(&request.query);
        let match_expression = fts_match_expression(&parsed);

        let mut qb: QueryBuilder<Sqlite> = QueryBuilder::new("SELECT ");
        qb.push(HIT_COLUMNS);
        qb.push(match match_expression {
            Some(_) => matched_columns(),
            None => unmatched_columns(),
        });
        qb.push(
            " FROM email_search JOIN emails e ON e.id = email_search.rowid \
             JOIN folders f ON f.id = e.folder_id WHERE 1 = 1",
        );
        if let Some(expression) = &match_expression {
            qb.push(" AND email_search MATCH ");
            qb.push_bind(expression.clone());
        }
        push_filters(&mut qb, request);
        qb.push(match match_expression {
            Some(_) => " ORDER BY relevance",
            None => " ORDER BY COALESCE(e.date, e.internal_date) DESC",
        });
        qb.push(" LIMIT ");
        qb.push_bind((MAX_HITS_SCANNED + 1) as i64);

        let rows = qb.build().fetch_all(pool).await?;
        let truncated = rows.len() > MAX_HITS_SCANNED;
        let now = Utc::now();
        let mut hits: Vec<ScoredHit> = rows
            .iter()
            .take(MAX_HITS_SCANNED)
            .map(|row| scored_hit(row, now))
            .collect();
        if match_expression.is_some() {
            hits.sort_by(|a, b| b.score.total_cmp(&a.score));
        }

        let total_mails = hits.len();
        let limit = request.limit.clamp(1, MAX_CONVERSATION_LIMIT);
        Ok(MailSearchResults {
            terms: parsed.terms,
            is_question: parsed.is_question,
            total_mails,
            truncated,
            conversations: group_by_conversation(hits, limit),
        })
    }
}

struct ScoredHit {
    hit: MailHit,
    conversation: String,
    score: f64,
}

fn relevance_sql() -> String {
    let weights = COLUMN_WEIGHTS.map(|w| w.to_string()).join(", ");
    format!("bm25(email_search, {weights})")
}

fn matched_columns() -> String {
    let relevance = relevance_sql();
    let (start, end) = (HIT_START as u32, HIT_END as u32);
    format!(
        ", {relevance} AS relevance, \
         highlight(email_search, {SUBJECT_COLUMN}, char({start}), char({end})) AS subject_marked, \
         snippet(email_search, {BODY_COLUMN}, char({start}), char({end}), '{SNIPPET_ELLIPSIS}', {SNIPPET_WORDS}) AS body_marked"
    )
}

fn unmatched_columns() -> String {
    format!(
        ", 0.0 AS relevance, e.subject AS subject_marked, \
         substr(email_search.body, 1, {UNMATCHED_SNIPPET_CHARS}) AS body_marked"
    )
}

/// Adds the filter chips to the WHERE clause.
fn push_filters(qb: &mut QueryBuilder<Sqlite>, request: &MailSearchRequest) {
    if let Some(account_id) = &request.account_id {
        qb.push(" AND f.account_id = ");
        qb.push_bind(account_id.clone());
    }
    if let Some(folder) = &request.folder {
        qb.push(" AND (f.name = ");
        qb.push_bind(folder.clone());
        for delimiter in FOLDER_DELIMITERS {
            qb.push(" OR f.name LIKE ");
            qb.push_bind(format!("{}{delimiter}%", like_literal(folder)));
            qb.push(format!(" ESCAPE '{LIKE_ESCAPE}'"));
        }
        qb.push(")");
    }
    if let Some(person) = &request.person {
        qb.push(" AND ");
        push_person_condition(qb, person);
    }
    if let Some(since) = request.since {
        qb.push(" AND COALESCE(e.date, e.internal_date) >= ");
        qb.push_bind(since);
    }
    if request.has_attachment {
        qb.push(" AND e.has_attachments = 1");
    }
}

/// Mail from `address`, or with it among the To and Cc addresses.
pub(super) fn push_person_condition(qb: &mut QueryBuilder<Sqlite>, address: &str) {
    let anywhere = format!("%{}%", like_literal(address));
    qb.push("(e.from_address = ");
    qb.push_bind(address.to_string());
    qb.push(" COLLATE NOCASE");
    for column in ["e.to_addresses", "e.cc_addresses"] {
        qb.push(format!(" OR {column} LIKE "));
        qb.push_bind(anywhere.clone());
        qb.push(format!(" ESCAPE '{LIKE_ESCAPE}'"));
    }
    qb.push(")");
}

/// `text` as a LIKE pattern that matches only itself.
fn like_literal(text: &str) -> String {
    let mut literal = String::with_capacity(text.len());
    for c in text.chars() {
        if c == LIKE_ESCAPE || LIKE_WILDCARDS.contains(&c) {
            literal.push(LIKE_ESCAPE);
        }
        literal.push(c);
    }
    literal
}

fn scored_hit(row: &sqlx::sqlite::SqliteRow, now: DateTime<Utc>) -> ScoredHit {
    let id: i64 = row.get("id");
    let message_id: Option<String> = row.get("message_id");
    let in_reply_to: Option<String> = row.get("in_reply_to");
    let references: Option<String> = row.get("references_header");
    let date = row
        .get::<Option<DateTime<Utc>>, _>("date")
        .or(row.get::<Option<DateTime<Utc>>, _>("internal_date"));
    let attachment_parts: Option<String> = row.get("attachment_parts");
    let relevance: f64 = row.get("relevance");

    ScoredHit {
        conversation: conversation_key(
            references.as_deref(),
            in_reply_to.as_deref(),
            message_id.as_deref(),
            id,
        ),
        // bm25 is smaller for a better match.
        score: recency_bonus(date, now) - relevance,
        hit: MailHit {
            id,
            uid: row.get::<i64, _>("uid") as u32,
            account_id: row.get("account_id"),
            folder: row.get("folder_name"),
            message_id,
            subject: marked_parts(row.get("subject_marked")),
            from_name: row.get("from_name"),
            from_address: row.get("from_address"),
            date,
            has_attachments: row.get::<i32, _>("has_attachments") != 0,
            attachment_names: attachment_names(attachment_parts.as_deref()),
            snippet: marked_parts(row.get("body_marked")),
        },
    }
}

fn marked_parts(marked: Option<String>) -> Vec<TextPart> {
    match marked {
        Some(text) if text.contains(HIT_START) => split_marked(&text),
        Some(text) => unmarked(&text),
        None => Vec::new(),
    }
}

/// Between `RECENCY_BONUS_MAX` for a mail dated now and nothing for one older than the window.
fn recency_bonus(date: Option<DateTime<Utc>>, now: DateTime<Utc>) -> f64 {
    let Some(date) = date else { return 0.0 };
    let age_days = (now - date).num_seconds() as f64 / SECONDS_PER_DAY;
    RECENCY_BONUS_MAX * (1.0 - age_days / RECENCY_WINDOW_DAYS).clamp(0.0, 1.0)
}

/// One entry per conversation, in the order its best mail came, at most `limit` of them.
fn group_by_conversation(hits: Vec<ScoredHit>, limit: usize) -> Vec<Conversation> {
    let mut conversations: Vec<Conversation> = Vec::new();
    let mut position: HashMap<String, usize> = HashMap::new();
    for scored in hits {
        match position.get(&scored.conversation) {
            Some(at) => conversations[*at].matching_mails += 1,
            None => {
                position.insert(scored.conversation.clone(), conversations.len());
                conversations.push(Conversation {
                    key: scored.conversation,
                    matching_mails: 1,
                    top: scored.hit,
                });
            }
        }
    }
    conversations.truncate(limit);
    conversations
}
