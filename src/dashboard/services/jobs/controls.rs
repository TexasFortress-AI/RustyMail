// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! JobPersistenceService: pausing, resuming and cancelling jobs, and clearing finished ones.

use super::*;

impl JobPersistenceService {
    /// Delete all finished (completed, failed, cancelled) jobs
    pub async fn delete_finished_jobs(&self) -> Result<u64, String> {
        let result = sqlx::query(
            "DELETE FROM background_jobs WHERE status IN ('completed', 'failed', 'cancelled')",
        )
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Database error: {}", e))?;

        let deleted = result.rows_affected();
        if deleted > 0 {
            info!("Deleted {} finished background jobs", deleted);
        }

        Ok(deleted)
    }

    /// Pause a running job
    pub async fn pause_job(&self, job_id: &str) -> Result<bool, String> {
        debug!("Pausing job: {}", job_id);

        let result = sqlx::query(
            "UPDATE background_jobs SET status = 'paused' WHERE job_id = ? AND status = 'running'",
        )
        .bind(job_id)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Database error: {}", e))?;

        let updated = result.rows_affected() > 0;
        if updated {
            info!("Paused job: {}", job_id);
        }
        Ok(updated)
    }

    /// Resume a paused job
    pub async fn resume_job(&self, job_id: &str) -> Result<bool, String> {
        debug!("Resuming job: {}", job_id);

        let result = sqlx::query(
            "UPDATE background_jobs SET status = 'running' WHERE job_id = ? AND status = 'paused'",
        )
        .bind(job_id)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Database error: {}", e))?;

        let updated = result.rows_affected() > 0;
        if updated {
            info!("Resumed job: {}", job_id);
        }
        Ok(updated)
    }

    /// Cancel a job by updating its status
    pub async fn cancel_job(&self, job_id: &str) -> Result<bool, String> {
        debug!("Cancelling job: {}", job_id);

        let result = sqlx::query(
            r#"
            UPDATE background_jobs
            SET status = 'cancelled', completed_at = CURRENT_TIMESTAMP, error_message = 'Cancelled by user'
            WHERE job_id = ? AND status = 'running'
            "#
        )
        .bind(job_id)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Database error: {}", e))?;

        let updated = result.rows_affected() > 0;
        if updated {
            info!("Cancelled job: {}", job_id);
        } else {
            debug!("Job {} was not running or not found", job_id);
        }

        Ok(updated)
    }
}
