// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Starting a mail sync, refreshing flags, and sync progress.

use super::*;

/// Trigger an email sync using the separate sync process.
/// This spawns the rustymail-sync binary which exits after sync, ensuring memory is returned to OS.
///
/// Query parameters:
///   - account_id: Optional email address to sync only one account
///   - folder: Optional folder name to sync only one folder (requires account_id)
///
/// If a sync is already running (exit code 2), returns success with status "in_progress".
pub async fn trigger_email_sync(
    state: Data<DashboardState>,
    query: web::Query<serde_json::Value>,
) -> Result<impl Responder, ApiError> {
    // Extract optional account and folder from query params
    // No account specified → sync all
    let account_id = get_account_id_to_use(&query.0, &state).await.ok();
    let folder = query
        .get("folder")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let force = query
        .get("force")
        .and_then(|v| v.as_str())
        .map(|s| s == "true")
        .unwrap_or(false);

    let mode_desc = match (&account_id, &folder) {
        (Some(acc), Some(f)) => format!("account {} folder {}", acc, f),
        (Some(acc), None) => format!("account {}", acc),
        (None, _) => "all accounts".to_string(),
    };
    info!(
        "Triggering email sync via separate process for {}",
        mode_desc
    );

    // Find the sync binary - honour RUSTYMAIL_SYNC_BINARY if set, then fall back to standard locations
    let sync_binary = std::env::var("RUSTYMAIL_SYNC_BINARY")
        .ok()
        .filter(|p| !p.trim().is_empty())
        .unwrap_or_else(|| {
            if std::path::Path::new("./target/release/rustymail-sync").exists() {
                "./target/release/rustymail-sync".to_string()
            } else if std::path::Path::new("./target/debug/rustymail-sync").exists() {
                "./target/debug/rustymail-sync".to_string()
            } else if std::path::Path::new("./rustymail-sync").exists() {
                "./rustymail-sync".to_string()
            } else {
                "rustymail-sync".to_string()
            }
        });

    // Build command with optional arguments
    let mut cmd = std::process::Command::new(&sync_binary);
    if let Some(ref acc) = account_id {
        cmd.arg("--account").arg(acc);
    }
    if let Some(ref f) = folder {
        cmd.arg("--folder").arg(f);
    }
    if force {
        cmd.arg("--force");
    }

    // Spawn the sync process and wait for it to complete (or detect already running)
    match cmd.spawn() {
        Ok(mut child) => {
            let pid = child.id();
            info!("Spawned sync process (pid: {})", pid);

            // Poll briefly to see if it exits immediately (e.g. exit code 2 = already running)
            let wait_ms = std::env::var("RUSTYMAIL_SYNC_CHECK_WAIT_MS")
                .ok()
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(100);
            let deadline = tokio::time::Instant::now() + std::time::Duration::from_millis(wait_ms);
            let wait_result = loop {
                match child.try_wait() {
                    Ok(None) if tokio::time::Instant::now() < deadline => {
                        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                    }
                    other => break other,
                }
            };

            match wait_result {
                Ok(Some(status)) => {
                    // Process exited already
                    if status.code() == Some(2) {
                        // Exit code 2 = already running
                        info!("Sync process reports another sync is already in progress");
                        Ok(HttpResponse::Ok().json(serde_json::json!({
                            "message": "Email sync is already in progress",
                            "status": "in_progress"
                        })))
                    } else if status.success() {
                        // Completed very quickly (unlikely but possible for empty sync)
                        Ok(HttpResponse::Ok().json(serde_json::json!({
                            "message": format!("Email sync completed for {}", mode_desc),
                            "status": "completed"
                        })))
                    } else {
                        // Some other error
                        error!("Sync process exited with error code: {:?}", status.code());
                        Err(ApiError::InternalError(format!(
                            "Sync process failed with exit code: {:?}",
                            status.code()
                        )))
                    }
                }
                Ok(None) => {
                    // Still running - this is the normal case
                    reap_in_background(child, "Sync");
                    Ok(HttpResponse::Ok().json(serde_json::json!({
                        "message": format!("Email sync started for {}", mode_desc),
                        "status": "syncing",
                        "pid": pid
                    })))
                }
                Err(e) => {
                    error!("Failed to check sync process status: {}", e);
                    // Assume it's running
                    reap_in_background(child, "Sync");
                    Ok(HttpResponse::Ok().json(serde_json::json!({
                        "message": format!("Email sync started for {}", mode_desc),
                        "status": "syncing",
                        "pid": pid
                    })))
                }
            }
        }
        Err(e) => {
            error!("Failed to spawn sync process '{}': {}", sync_binary, e);
            Err(ApiError::InternalError(format!(
                "Failed to start sync process: {}",
                e
            )))
        }
    }
}

/// Resync only FLAGS from the IMAP server for cached emails (lightweight, no body download).
pub async fn sync_flags(
    state: Data<DashboardState>,
    query: web::Query<serde_json::Value>,
) -> Result<impl Responder, ApiError> {
    let account_id = get_account_id_to_use(&query.0, &state).await?;
    let folder = query
        .get("folder")
        .and_then(|v| v.as_str())
        .unwrap_or("INBOX");

    info!(
        "Triggering flag resync for account {} folder {}",
        account_id, folder
    );

    let sync_service = state.sync_service.clone();
    let account_id_owned = account_id.clone();
    let folder_owned = folder.to_string();

    tokio::spawn(async move {
        if let Err(e) = sync_service
            .sync_flags_for_folder(&account_id_owned, &folder_owned)
            .await
        {
            error!(
                "Flag resync failed for {}/{}: {}",
                account_id_owned, folder_owned, e
            );
        }
    });

    Ok(HttpResponse::Ok().json(serde_json::json!({
        "message": format!("Flag resync started for folder {} on account {}", folder, account_id),
        "status": "syncing_flags"
    })))
}

/// Get the current sync status
pub async fn get_sync_status(
    state: Data<DashboardState>,
    query: web::Query<EmailQueryParams>,
) -> Result<impl Responder, ApiError> {
    // Get account ID from query parameters or use default
    let account_id = match query.account_id.as_ref() {
        Some(id) => id.clone(),
        None => {
            // Get default account if no account_id provided
            let account_service = state.account_service.lock().await;
            match account_service.get_default_account().await {
                Ok(Some(account)) => account.email_address,
                Ok(None) => {
                    return Err(ApiError::NotFound(
                        "No default account configured".to_string(),
                    ))
                }
                Err(e) => {
                    return Err(ApiError::InternalError(format!(
                        "Failed to get default account: {}",
                        e
                    )))
                }
            }
        }
    };

    let account_email = match validate_account_exists(&account_id, &state).await {
        Ok(id) => id,
        Err(e) => {
            error!("Failed to lookup database account ID: {}", e);
            return Err(e);
        }
    };

    let folder = query.folder.as_deref().unwrap_or("INBOX");

    // Get sync state for folder
    match state
        .cache_service
        .get_sync_state(folder, &account_email)
        .await
    {
        Ok(Some(sync_state)) => Ok(HttpResponse::Ok().json(serde_json::json!({
            "folder": folder,
            "status": format!("{:?}", sync_state.sync_status),
            "last_uid_synced": sync_state.last_uid_synced,
            "last_full_sync": sync_state.last_full_sync,
            "last_incremental_sync": sync_state.last_incremental_sync,
            "error_message": sync_state.error_message,
            "emails_synced": sync_state.emails_synced,
            "emails_total": sync_state.emails_total
        }))),
        Ok(None) => Ok(HttpResponse::Ok().json(serde_json::json!({
            "folder": folder,
            "status": "never_synced",
            "last_uid_synced": null,
            "last_full_sync": null,
            "last_incremental_sync": null,
            "error_message": null,
            "emails_synced": 0,
            "emails_total": 0
        }))),
        Err(e) => {
            error!("Failed to get sync status: {}", e);
            Err(ApiError::InternalError(format!(
                "Failed to get sync status: {}",
                e
            )))
        }
    }
}
