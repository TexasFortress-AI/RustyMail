// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! High-level tool: process_email_instructions, run by the AI agent as a background job.

use super::*;

/// Starts a background job to process email instructions using the AI agent
/// Returns immediately with a job_id that can be polled for status
pub async fn handle_process_email_instructions(state: &DashboardState, arguments: Value) -> Value {
    use crate::dashboard::services::ai::agent_executor::AgentExecutor;
    use std::time::Instant;

    let job_id = Uuid::new_v4().to_string();

    let pool = match state.cache_service.db_pool.as_ref() {
        Some(p) => p.clone(),
        None => return json!({ "success": false, "error": "Database not initialized" }),
    };

    let instruction = match arguments.get("instruction").and_then(|v| v.as_str()) {
        Some(i) => i.to_string(),
        None => {
            return json!({ "success": false, "error": "Missing required parameter: instruction" })
        }
    };

    let account_id = match arguments.get("account_id").and_then(|v| v.as_str()) {
        Some(a) => a.to_string(),
        None => {
            return json!({ "success": false, "error": "Missing required parameter: account_id" })
        }
    };

    debug!(
        "Processing email instruction for account {}: {}",
        account_id, instruction
    );

    let low_level_tools = crate::dashboard::api::handlers::get_mcp_tools_jsonrpc_format();

    let drafting_tools = vec![
        json!({
            "name": "draft_reply",
            "description": "Generate a draft reply to an email",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "email_uid": {"type": "integer"},
                    "folder": {"type": "string"},
                    "instruction": {"type": "string"},
                    "account_id": {"type": "string"}
                },
                "required": ["email_uid", "folder", "account_id"]
            }
        }),
        json!({
            "name": "draft_email",
            "description": "Generate a draft email from scratch",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "to": {"type": "string"},
                    "subject": {"type": "string"},
                    "context": {"type": "string"},
                    "account_id": {"type": "string"}
                },
                "required": ["to", "subject", "context", "account_id"]
            }
        }),
    ];

    let mut all_tools = low_level_tools;
    all_tools.extend(drafting_tools);

    let state_clone = state.clone();
    let job_id_clone = job_id.clone();

    let job_record = JobRecord {
        job_id: job_id.clone(),
        status: JobStatus::Running,
        started_at: Instant::now(),
        instruction: Some(instruction.clone()),
    };
    state.jobs.insert(job_id.clone(), job_record);

    // Persist job to database for restart survival
    if let Some(ref job_persistence) = state.job_persistence {
        use crate::dashboard::services::jobs::PersistedJob;
        let persisted = PersistedJob::new_resumable(
            job_id.clone(),
            Some(instruction.clone()),
            Some(account_id.clone()),
        );
        if let Err(e) = job_persistence.create_job(&persisted).await {
            warn!("Failed to persist job {}: {}", job_id, e);
        }
    }

    // Spawn the job with panic handling
    let state_for_panic = state.clone();
    let job_id_for_panic = job_id.clone();

    let handle = tokio::spawn(async move {
        let executor = AgentExecutor::new();
        let result = executor
            .execute_with_tools(
                &pool,
                &state_clone,
                &instruction,
                Some(&account_id),
                all_tools,
                Some(&job_id_clone),
            )
            .await;

        let final_status =
            match &result {
                Ok(r) if r.success => JobStatus::Completed(json!(r)),
                Ok(r) => JobStatus::Failed(r.error.clone().unwrap_or_else(|| {
                    "Agent failed without a specific error message".to_string()
                })),
                Err(e) => JobStatus::Failed(e.to_string()),
            };

        // Update in-memory state
        state_clone
            .jobs
            .entry(job_id_clone.clone())
            .and_modify(|record| {
                record.status = final_status;
            });

        // Update persistent storage
        if let Some(ref job_persistence) = state_clone.job_persistence {
            match &result {
                Ok(r) if r.success => {
                    if let Err(e) = job_persistence.complete_job(&job_id_clone, &json!(r)).await {
                        warn!("Failed to persist job completion {}: {}", job_id_clone, e);
                    }
                }
                Ok(r) => {
                    let error = r
                        .error
                        .clone()
                        .unwrap_or_else(|| "Agent failed".to_string());
                    if let Err(e) = job_persistence.fail_job(&job_id_clone, &error).await {
                        warn!("Failed to persist job failure {}: {}", job_id_clone, e);
                    }
                }
                Err(e) => {
                    if let Err(pe) = job_persistence
                        .fail_job(&job_id_clone, &e.to_string())
                        .await
                    {
                        warn!("Failed to persist job failure {}: {}", job_id_clone, pe);
                    }
                }
            }
        }
    });

    // Monitor the spawned task for panics
    tokio::spawn(async move {
        if let Err(join_error) = handle.await {
            let error_msg = if join_error.is_panic() {
                "Job task panicked unexpectedly".to_string()
            } else if join_error.is_cancelled() {
                "Job task was cancelled".to_string()
            } else {
                format!("Job task failed: {}", join_error)
            };
            error!("Job {} failed: {}", job_id_for_panic, error_msg);
            state_for_panic
                .jobs
                .entry(job_id_for_panic.clone())
                .and_modify(|record| {
                    record.status = JobStatus::Failed(error_msg.clone());
                });

            // Persist the failure
            if let Some(ref job_persistence) = state_for_panic.job_persistence {
                if let Err(e) = job_persistence
                    .fail_job(&job_id_for_panic, &error_msg)
                    .await
                {
                    warn!(
                        "Failed to persist job panic failure {}: {}",
                        job_id_for_panic, e
                    );
                }
            }
        }
    });

    json!({ "success": true, "status": "started", "jobId": job_id })
}
