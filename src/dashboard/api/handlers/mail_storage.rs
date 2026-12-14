// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! How many emails are stored and the disk space the stored mail takes.

use super::*;
use crate::dashboard::services::{attachment_storage, mail_store_usage};

/// All accounts share one cache database, so the disk space is reported for all of
/// them together and says so.
const DISK_SCOPE_ALL_ACCOUNTS: &str = "all_accounts";

/// Reports the emails stored for one folder and for its whole account, and the disk
/// space of the mail store (cache database files plus saved attachments).
///
/// Query parameters, both required:
///   - account_id: the account's email address
///   - folder: the folder to count
pub async fn get_mail_storage(
    state: Data<DashboardState>,
    query: web::Query<EmailQueryParams>,
) -> Result<impl Responder, ApiError> {
    let account_id = query
        .account_id
        .as_deref()
        .ok_or_else(|| ApiError::BadRequest("account_id parameter is required".to_string()))?;
    let folder = query
        .folder
        .as_deref()
        .ok_or_else(|| ApiError::BadRequest("folder parameter is required".to_string()))?;
    let account_email = validate_account_exists(account_id, &state).await?;

    let counts = state
        .cache_service
        .count_stored_emails(folder, &account_email)
        .await
        .map_err(|e| {
            error!("Failed to count stored emails: {}", e);
            ApiError::InternalError(format!("Failed to count stored emails: {}", e))
        })?;

    // Walking the attachment folders reads the disk, so it runs off the async workers.
    let database_files = state.cache_service.database_files();
    let attachments_root = attachment_storage::get_storage_root();
    let disk_bytes = web::block(move || {
        mail_store_usage::mail_store_disk_bytes(&database_files, &attachments_root)
    })
    .await
    .map_err(|e| ApiError::InternalError(format!("Failed to measure the mail store: {}", e)))?;

    Ok(HttpResponse::Ok().json(serde_json::json!({
        "folder": folder,
        "folder_emails": counts.folder_emails,
        "account_emails": counts.account_emails,
        "disk_bytes": disk_bytes,
        "disk_scope": DISK_SCOPE_ALL_ACCOUNTS
    })))
}
