// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! High-level tools: listing, inspecting and cancelling background jobs.

use super::*;

pub(super) async fn handle_list_jobs(state: &DashboardState, arguments: Value) -> Value {
    let status_filter = arguments.get("status_filter").and_then(|v| v.as_str());

    let jobs: Vec<_> = state
        .jobs
        .iter()
        .filter(|entry| {
            match status_filter {
                Some("running") => matches!(entry.value().status, JobStatus::Running),
                Some("completed") => matches!(entry.value().status, JobStatus::Completed(_)),
                Some("failed") => matches!(entry.value().status, JobStatus::Failed(_)),
                _ => true, // No filter, return all
            }
        })
        .map(|entry| {
            let job = entry.value();
            json!({
                "job_id": job.job_id,
                "instruction": job.instruction,
                "status": &job.status,
                "elapsed_seconds": job.started_at.elapsed().as_secs()
            })
        })
        .collect();

    json!({
        "success": true,
        "data": {
            "jobs": jobs,
            "total": jobs.len()
        }
    })
}

pub(super) async fn handle_get_job_status(state: &DashboardState, arguments: Value) -> Value {
    let job_id = match arguments.get("job_id").and_then(|v| v.as_str()) {
        Some(id) => id,
        None => {
            return json!({
                "success": false,
                "error": "Missing required parameter: job_id"
            })
        }
    };

    match state.jobs.get(job_id) {
        Some(job) => json!({
            "success": true,
            "data": {
                "job_id": job.job_id,
                "instruction": job.instruction,
                "status": &job.status,
                "elapsed_seconds": job.started_at.elapsed().as_secs()
            }
        }),
        None => json!({
            "success": false,
            "error": "Job not found"
        }),
    }
}

pub(super) async fn handle_cancel_job(state: &DashboardState, arguments: Value) -> Value {
    let job_id = match arguments.get("job_id").and_then(|v| v.as_str()) {
        Some(id) => id,
        None => {
            return json!({
                "success": false,
                "error": "Missing required parameter: job_id"
            })
        }
    };

    // Remove the job and get its last status
    match state.jobs.remove(job_id) {
        Some((_, job)) => {
            let was_running = matches!(job.status, JobStatus::Running);
            json!({
                "success": true,
                "data": {
                    "job_id": job.job_id,
                    "last_status": &job.status,
                    "was_running": was_running,
                    "message": if was_running {
                        "Job cancelled (note: async task may still complete in background)"
                    } else {
                        "Job removed from job list"
                    }
                }
            })
        }
        None => json!({
            "success": false,
            "error": "Job not found"
        }),
    }
}
