// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! JobPersistenceService: reading one job, running or resumable jobs, and the job list.

use super::*;

impl JobPersistenceService {
    /// Get a job by ID
    pub async fn get_job(&self, job_id: &str) -> Result<Option<PersistedJob>, String> {
        let row = sqlx::query_as::<
            _,
            (
                String,
                Option<String>,
                String,
                Option<String>,
                Option<String>,
                String,
                String,
                Option<String>,
                bool,
                Option<String>,
                i32,
                i32,
                Option<String>,
            ),
        >(
            r#"
            SELECT job_id, instruction, status, result_data, error_message,
                   started_at, updated_at, completed_at, resumable, resume_checkpoint,
                   retry_count, max_retries, account_id
            FROM background_jobs
            WHERE job_id = ?
            "#,
        )
        .bind(job_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| format!("Database error: {}", e))?;

        match row {
            Some((
                job_id,
                instruction,
                status,
                result_data,
                error_message,
                started_at,
                updated_at,
                completed_at,
                resumable,
                resume_checkpoint,
                retry_count,
                max_retries,
                account_id,
            )) => Ok(Some(PersistedJob {
                job_id,
                instruction,
                status,
                result_data,
                error_message,
                started_at: parse_sqlite_datetime(&started_at),
                updated_at: parse_sqlite_datetime(&updated_at),
                completed_at: completed_at.and_then(|s| parse_sqlite_datetime_opt(&s)),
                resumable,
                resume_checkpoint,
                retry_count,
                max_retries,
                account_id,
            })),
            None => Ok(None),
        }
    }

    /// Get all running jobs (for resume on startup)
    pub async fn get_running_jobs(&self) -> Result<Vec<PersistedJob>, String> {
        let rows = sqlx::query_as::<
            _,
            (
                String,
                Option<String>,
                String,
                Option<String>,
                Option<String>,
                String,
                String,
                Option<String>,
                bool,
                Option<String>,
                i32,
                i32,
                Option<String>,
            ),
        >(
            r#"
            SELECT job_id, instruction, status, result_data, error_message,
                   started_at, updated_at, completed_at, resumable, resume_checkpoint,
                   retry_count, max_retries, account_id
            FROM background_jobs
            WHERE status = 'running'
            ORDER BY started_at ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| format!("Database error: {}", e))?;

        let jobs: Vec<PersistedJob> = rows
            .into_iter()
            .map(
                |(
                    job_id,
                    instruction,
                    status,
                    result_data,
                    error_message,
                    started_at,
                    updated_at,
                    completed_at,
                    resumable,
                    resume_checkpoint,
                    retry_count,
                    max_retries,
                    account_id,
                )| {
                    PersistedJob {
                        job_id,
                        instruction,
                        status,
                        result_data,
                        error_message,
                        started_at: parse_sqlite_datetime(&started_at),
                        updated_at: parse_sqlite_datetime(&updated_at),
                        completed_at: completed_at.and_then(|s| parse_sqlite_datetime_opt(&s)),
                        resumable,
                        resume_checkpoint,
                        retry_count,
                        max_retries,
                        account_id,
                    }
                },
            )
            .collect();

        Ok(jobs)
    }

    /// Get resumable jobs that were interrupted
    pub async fn get_resumable_jobs(&self) -> Result<Vec<PersistedJob>, String> {
        let rows = sqlx::query_as::<
            _,
            (
                String,
                Option<String>,
                String,
                Option<String>,
                Option<String>,
                String,
                String,
                Option<String>,
                bool,
                Option<String>,
                i32,
                i32,
                Option<String>,
            ),
        >(
            r#"
            SELECT job_id, instruction, status, result_data, error_message,
                   started_at, updated_at, completed_at, resumable, resume_checkpoint,
                   retry_count, max_retries, account_id
            FROM background_jobs
            WHERE status = 'running' AND resumable = TRUE AND retry_count < max_retries
            ORDER BY started_at ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| format!("Database error: {}", e))?;

        let jobs: Vec<PersistedJob> = rows
            .into_iter()
            .map(
                |(
                    job_id,
                    instruction,
                    status,
                    result_data,
                    error_message,
                    started_at,
                    updated_at,
                    completed_at,
                    resumable,
                    resume_checkpoint,
                    retry_count,
                    max_retries,
                    account_id,
                )| {
                    PersistedJob {
                        job_id,
                        instruction,
                        status,
                        result_data,
                        error_message,
                        started_at: parse_sqlite_datetime(&started_at),
                        updated_at: parse_sqlite_datetime(&updated_at),
                        completed_at: completed_at.and_then(|s| parse_sqlite_datetime_opt(&s)),
                        resumable,
                        resume_checkpoint,
                        retry_count,
                        max_retries,
                        account_id,
                    }
                },
            )
            .collect();

        Ok(jobs)
    }

    /// Get all jobs with optional status and account_id filters, ordered by started_at descending
    pub async fn get_all_jobs(
        &self,
        status_filter: Option<&str>,
        limit: Option<i64>,
        account_id_filter: Option<&str>,
    ) -> Result<Vec<PersistedJob>, String> {
        let limit_val = limit.unwrap_or(100);

        // Build WHERE clauses dynamically
        let mut conditions = Vec::new();
        if status_filter.is_some() {
            conditions.push("status = ?");
        }
        if account_id_filter.is_some() {
            conditions.push("account_id = ?");
        }

        let where_clause = if conditions.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", conditions.join(" AND "))
        };

        let sql = format!(
            "SELECT job_id, instruction, status, result_data, error_message, \
             started_at, updated_at, completed_at, resumable, resume_checkpoint, \
             retry_count, max_retries, account_id \
             FROM background_jobs {} ORDER BY started_at DESC LIMIT ?",
            where_clause
        );

        // Audited: only fixed `status = ?` / `account_id = ?` conditions are spliced in.
        let mut query = sqlx::query_as::<
            _,
            (
                String,
                Option<String>,
                String,
                Option<String>,
                Option<String>,
                String,
                String,
                Option<String>,
                bool,
                Option<String>,
                i32,
                i32,
                Option<String>,
            ),
        >(sqlx::AssertSqlSafe(sql.as_str()));

        if let Some(status) = status_filter {
            query = query.bind(status.to_string());
        }
        if let Some(acct_id) = account_id_filter {
            query = query.bind(acct_id.to_string());
        }
        query = query.bind(limit_val);

        let rows = query.fetch_all(&self.pool).await;

        let rows = rows.map_err(|e| format!("Database error: {}", e))?;

        let jobs: Vec<PersistedJob> = rows
            .into_iter()
            .map(
                |(
                    job_id,
                    instruction,
                    status,
                    result_data,
                    error_message,
                    started_at,
                    updated_at,
                    completed_at,
                    resumable,
                    resume_checkpoint,
                    retry_count,
                    max_retries,
                    account_id,
                )| {
                    PersistedJob {
                        job_id,
                        instruction,
                        status,
                        result_data,
                        error_message,
                        started_at: parse_sqlite_datetime(&started_at),
                        updated_at: parse_sqlite_datetime(&updated_at),
                        completed_at: completed_at.and_then(|s| parse_sqlite_datetime_opt(&s)),
                        resumable,
                        resume_checkpoint,
                        retry_count,
                        max_retries,
                        account_id,
                    }
                },
            )
            .collect();

        Ok(jobs)
    }

    /// Get just the status string for a job (lightweight check for pause polling)
    pub async fn get_job_status(&self, job_id: &str) -> Result<Option<String>, String> {
        let row =
            sqlx::query_as::<_, (String,)>("SELECT status FROM background_jobs WHERE job_id = ?")
                .bind(job_id)
                .fetch_optional(&self.pool)
                .await
                .map_err(|e| format!("Database error: {}", e))?;

        Ok(row.map(|(status,)| status))
    }
}
