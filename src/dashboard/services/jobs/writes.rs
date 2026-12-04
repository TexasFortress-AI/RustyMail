// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! JobPersistenceService: creating jobs, recording status, results, checkpoints and retries, and cleanup.

use super::*;

impl JobPersistenceService {
    /// Create a new job in the database
    pub async fn create_job(&self, job: &PersistedJob) -> Result<(), String> {
        debug!("Creating persisted job: {}", job.job_id);

        sqlx::query(
            r#"
            INSERT INTO background_jobs (job_id, instruction, status, resumable, max_retries, account_id)
            VALUES (?, ?, ?, ?, ?, ?)
            "#
        )
        .bind(&job.job_id)
        .bind(&job.instruction)
        .bind(&job.status)
        .bind(job.resumable)
        .bind(job.max_retries)
        .bind(&job.account_id)
        .execute(&self.pool)
        .await
        .map_err(|e| {
            error!("Failed to create job {}: {}", job.job_id, e);
            format!("Database error: {}", e)
        })?;

        debug!("Successfully created job: {}", job.job_id);
        Ok(())
    }

    /// Update job status
    pub async fn update_status(&self, job_id: &str, status: &str) -> Result<(), String> {
        debug!("Updating job {} status to: {}", job_id, status);

        let completed_at = if status == "completed" || status == "failed" || status == "cancelled" {
            Some(Utc::now())
        } else {
            None
        };

        sqlx::query(
            r#"
            UPDATE background_jobs
            SET status = ?, completed_at = ?
            WHERE job_id = ?
            "#,
        )
        .bind(status)
        .bind(completed_at)
        .bind(job_id)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Database error: {}", e))?;

        Ok(())
    }

    /// Complete a job with result data
    pub async fn complete_job(&self, job_id: &str, result: &Value) -> Result<(), String> {
        debug!("Completing job: {}", job_id);

        let result_json = serde_json::to_string(result)
            .map_err(|e| format!("Failed to serialize result: {}", e))?;

        sqlx::query(
            r#"
            UPDATE background_jobs
            SET status = 'completed', result_data = ?, completed_at = CURRENT_TIMESTAMP
            WHERE job_id = ?
            "#,
        )
        .bind(&result_json)
        .bind(job_id)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Database error: {}", e))?;

        Ok(())
    }

    /// Mark a job as failed
    pub async fn fail_job(&self, job_id: &str, error: &str) -> Result<(), String> {
        debug!("Failing job {}: {}", job_id, error);

        sqlx::query(
            r#"
            UPDATE background_jobs
            SET status = 'failed', error_message = ?, completed_at = CURRENT_TIMESTAMP
            WHERE job_id = ?
            "#,
        )
        .bind(error)
        .bind(job_id)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Database error: {}", e))?;

        Ok(())
    }

    /// Save a checkpoint for resume capability
    pub async fn save_checkpoint(&self, job_id: &str, checkpoint: &Value) -> Result<(), String> {
        debug!("Saving checkpoint for job: {}", job_id);

        let checkpoint_json = serde_json::to_string(checkpoint)
            .map_err(|e| format!("Failed to serialize checkpoint: {}", e))?;

        sqlx::query(
            r#"
            UPDATE background_jobs
            SET resume_checkpoint = ?
            WHERE job_id = ?
            "#,
        )
        .bind(&checkpoint_json)
        .bind(job_id)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Database error: {}", e))?;

        Ok(())
    }

    /// Increment retry count for a job
    pub async fn increment_retry(&self, job_id: &str) -> Result<i32, String> {
        sqlx::query(
            r#"
            UPDATE background_jobs
            SET retry_count = retry_count + 1
            WHERE job_id = ?
            "#,
        )
        .bind(job_id)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Database error: {}", e))?;

        // Get the new retry count
        let row =
            sqlx::query_as::<_, (i32,)>("SELECT retry_count FROM background_jobs WHERE job_id = ?")
                .bind(job_id)
                .fetch_one(&self.pool)
                .await
                .map_err(|e| format!("Database error: {}", e))?;

        Ok(row.0)
    }

    /// Delete a job
    pub async fn delete_job(&self, job_id: &str) -> Result<(), String> {
        sqlx::query("DELETE FROM background_jobs WHERE job_id = ?")
            .bind(job_id)
            .execute(&self.pool)
            .await
            .map_err(|e| format!("Database error: {}", e))?;

        Ok(())
    }

    /// Clean up old completed/failed jobs (older than specified days)
    pub async fn cleanup_old_jobs(&self, days_old: i64) -> Result<u64, String> {
        let result = sqlx::query(
            r#"
            DELETE FROM background_jobs
            WHERE status IN ('completed', 'failed', 'cancelled')
            AND completed_at < datetime('now', ? || ' days')
            "#,
        )
        .bind(-days_old)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Database error: {}", e))?;

        let deleted = result.rows_affected();
        if deleted > 0 {
            info!("Cleaned up {} old background jobs", deleted);
        }

        Ok(deleted)
    }

    /// Mark interrupted jobs as failed on startup (non-resumable ones)
    pub async fn mark_interrupted_jobs_failed(&self) -> Result<u64, String> {
        let result = sqlx::query(
            r#"
            UPDATE background_jobs
            SET status = 'failed', error_message = 'Job interrupted by server restart', completed_at = CURRENT_TIMESTAMP
            WHERE status = 'running' AND resumable = FALSE
            "#
        )
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Database error: {}", e))?;

        let updated = result.rows_affected();
        if updated > 0 {
            warn!("Marked {} interrupted jobs as failed", updated);
        }

        Ok(updated)
    }
}
