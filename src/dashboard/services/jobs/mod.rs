// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

use chrono::{DateTime, NaiveDateTime, Utc};
use log::{debug, error, info, warn};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::SqlitePool;
use std::time::Instant;

mod controls;
mod reads;
mod writes;

/// Parse a datetime string from SQLite, trying RFC3339 first, then SQLite's format.
/// SQLite stores timestamps as "YYYY-MM-DD HH:MM:SS" (no timezone), which we treat as UTC.
fn parse_sqlite_datetime(s: &str) -> DateTime<Utc> {
    // Try RFC3339 first (e.g. "2026-01-25T10:43:55+00:00")
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return dt.with_timezone(&Utc);
    }
    // Try SQLite's CURRENT_TIMESTAMP format (e.g. "2026-01-25 10:43:55")
    if let Ok(naive) = NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S") {
        return naive.and_utc();
    }
    warn!("Failed to parse datetime '{}', falling back to now", s);
    Utc::now()
}

/// Parse an optional datetime string from SQLite.
fn parse_sqlite_datetime_opt(s: &str) -> Option<DateTime<Utc>> {
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return Some(dt.with_timezone(&Utc));
    }
    if let Ok(naive) = NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S") {
        return Some(naive.and_utc());
    }
    None
}

/// Status of a background job
#[derive(Serialize, Clone)]
#[serde(tag = "status", content = "data")]
pub enum JobStatus {
    Running,
    Completed(Value),
    Failed(String),
}

/// A background job record (in-memory)
#[derive(Clone)]
pub struct JobRecord {
    pub job_id: String,
    pub status: JobStatus,
    pub started_at: Instant,
    pub instruction: Option<String>,
}

// Custom Serialize implementation for JobRecord to control output
impl Serialize for JobRecord {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("JobRecord", 3)?;
        state.serialize_field("job_id", &self.job_id)?;
        state.serialize_field("status", &self.status)?;
        state.serialize_field("instruction", &self.instruction)?;
        state.end()
    }
}

/// Persistent job record stored in database
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedJob {
    pub job_id: String,
    pub instruction: Option<String>,
    pub status: String, // "running", "completed", "failed", "cancelled"
    pub result_data: Option<String>, // JSON string
    pub error_message: Option<String>,
    pub started_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    pub resumable: bool,
    pub resume_checkpoint: Option<String>, // JSON checkpoint data
    pub retry_count: i32,
    pub max_retries: i32,
    pub account_id: Option<String>,
}

impl PersistedJob {
    /// Create a new job record
    pub fn new(job_id: String, instruction: Option<String>, account_id: Option<String>) -> Self {
        let now = Utc::now();
        Self {
            job_id,
            instruction,
            status: "running".to_string(),
            result_data: None,
            error_message: None,
            started_at: now,
            updated_at: now,
            completed_at: None,
            resumable: false,
            resume_checkpoint: None,
            retry_count: 0,
            max_retries: 3,
            account_id,
        }
    }

    /// Create a resumable job
    pub fn new_resumable(
        job_id: String,
        instruction: Option<String>,
        account_id: Option<String>,
    ) -> Self {
        let mut job = Self::new(job_id, instruction, account_id);
        job.resumable = true;
        job
    }
}

/// Service for persisting jobs to the database
pub struct JobPersistenceService {
    pool: SqlitePool,
}

impl JobPersistenceService {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}
