// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Cached email listings, sending and deleting mail.

use super::*;

pub async fn inbox_activity(state: Data<DashboardState>) -> Result<impl Responder, ApiError> {
    let rows = state
        .cache_service
        .inbox_activity(chrono::Utc::now().timestamp())
        .await
        .map_err(|_| ApiError::InternalError("Inbox activity is unavailable".into()))?;
    Ok(HttpResponse::Ok()
        .insert_header(("Cache-Control", "no-store"))
        .json(rows))
}

/// Read-only. The request body keeps sender preferences and filter text out of URLs.
pub async fn focus_inbox(
    state: Data<DashboardState>,
    request: web::Json<crate::dashboard::services::cache::focus::FocusRequest>,
) -> Result<impl Responder, ApiError> {
    validate_account_exists(&request.account_id, &state).await?;
    let sections = state
        .cache_service
        .focus_inbox(&request)
        .await
        .map_err(|_| ApiError::InternalError("Could not group the cached inbox".into()))?;
    Ok(HttpResponse::Ok().json(sections))
}

pub async fn get_cached_emails(
    state: Data<DashboardState>,
    query: web::Query<EmailQueryParams>,
) -> Result<impl Responder, ApiError> {
    let folder = query.folder.as_deref().unwrap_or("INBOX");
    let limit = query.limit.unwrap_or(50);
    let offset = query.offset.unwrap_or(0);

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

    info!(
        "Getting cached emails for folder: {}, account: {}, limit: {}, offset: {}",
        folder, account_id, limit, offset
    );

    // Dashboard UI needs full content for display
    match state
        .cache_service
        .get_cached_emails_for_account(folder, &account_email, limit, offset, false)
        .await
    {
        Ok(emails) => {
            // Get total count for this folder and account
            let total_count = state
                .cache_service
                .count_emails_in_folder_for_account(folder, &account_email)
                .await
                .unwrap_or(0);

            info!(
                "Retrieved {} of {} cached emails",
                emails.len(),
                total_count
            );
            Ok(HttpResponse::Ok().json(serde_json::json!({
                "emails": emails,
                "folder": folder,
                "count": total_count,
            })))
        }
        Err(e) => {
            error!("Failed to get cached emails: {}", e);
            Err(ApiError::InternalError(format!(
                "Failed to get cached emails: {}",
                e
            )))
        }
    }
}

/// Send an email via SMTP
#[derive(serde::Deserialize)]
pub struct SendEmailQueryParams {
    account_email: Option<String>,
}

pub async fn send_email(
    state: Data<DashboardState>,
    query: web::Query<SendEmailQueryParams>,
    body: web::Json<crate::dashboard::services::SendEmailRequest>,
) -> Result<impl Responder, ApiError> {
    use chrono::Utc;

    // REQUIRE account_email parameter - do NOT fall back to default account
    // This prevents accidentally sending from the wrong account
    let account_email = query
        .account_email
        .as_ref()
        .ok_or_else(|| {
            ApiError::BadRequest("account_email query parameter is required".to_string())
        })?
        .clone();

    info!("Queueing email from account: {}", account_email);

    let request = body.into_inner();

    // Get account details to build proper From header
    let account_service = state.account_service.lock().await;
    let account = account_service
        .get_account(&account_email)
        .await
        .map_err(|e| ApiError::NotFound(format!("Account not found: {}", e)))?;
    drop(account_service);

    let email = crate::dashboard::services::smtp::compose_message(&account, &request).map_err(
        |e| match e {
            crate::dashboard::services::SmtpError::InvalidAddress(message) => {
                ApiError::BadRequest(format!("Invalid {}", message))
            }
            other => ApiError::InternalError(format!("Failed to build email: {}", other)),
        },
    )?;

    // Get message ID and raw bytes
    let message_id = email.headers().get_raw("Message-ID").map(|v| v.to_string());
    let raw_email_bytes = email.formatted();

    // Create outbox queue item
    let queue_item = crate::dashboard::services::OutboxQueueItem {
        id: None,
        account_email: account_email.clone(),
        message_id: message_id.clone(),
        to_addresses: request.to.clone(),
        cc_addresses: request.cc.clone(),
        bcc_addresses: request.bcc.clone(),
        subject: request.subject.clone(),
        body_text: request.body.clone(),
        body_html: request.body_html.clone(),
        raw_email_bytes,
        status: crate::dashboard::services::OutboxStatus::Pending,
        smtp_sent: false,
        outbox_saved: false,
        sent_folder_saved: false,
        retry_count: 0,
        max_retries: 3,
        last_error: None,
        created_at: Utc::now(),
        smtp_sent_at: None,
        last_retry_at: None,
        completed_at: None,
    };

    // Enqueue the email
    match state.outbox_queue_service.enqueue(queue_item).await {
        Ok(queue_id) => {
            info!(
                "Email queued successfully with ID: {} (will be sent asynchronously)",
                queue_id
            );

            Ok(HttpResponse::Ok().json(serde_json::json!({
                "success": true, "message_id": message_id, "queue_id": queue_id,
                "message": "Message queued for sending."
            })))
        }
        Err(e) => {
            error!("Failed to queue email: {}", e);
            Err(ApiError::InternalError(format!(
                "Failed to queue email: {}",
                e
            )))
        }
    }
}

/// Save a message to the account's Drafts folder for the owner to review and
/// send; nothing is sent. Takes the same body as `send_email`, including
/// `in_reply_to` and `references` for a reply.
pub async fn save_draft(
    state: Data<DashboardState>,
    query: web::Query<SendEmailQueryParams>,
    body: web::Json<crate::dashboard::services::SendEmailRequest>,
) -> Result<impl Responder, ApiError> {
    use crate::dashboard::services::SmtpError;
    let account_email = query.account_email.as_ref().ok_or_else(|| {
        ApiError::BadRequest("account_email query parameter is required".to_string())
    })?;
    info!("Saving a draft for account: {}", account_email);
    match state
        .smtp_service
        .save_draft(account_email, &body.into_inner())
        .await
    {
        Ok(message_id) => Ok(HttpResponse::Ok().json(serde_json::json!({
            "success": true,
            "data": { "message_id": message_id, "saved_to": "Drafts" },
        }))),
        Err(SmtpError::AccountNotFound(account)) => Err(ApiError::NotFound(format!(
            "Account not found: {}",
            account
        ))),
        Err(SmtpError::InvalidAddress(message)) => {
            Err(ApiError::BadRequest(format!("Invalid {}", message)))
        }
        Err(e) => Err(ApiError::InternalError(format!(
            "Failed to save draft: {}",
            e
        ))),
    }
}

pub async fn submission_status(
    state: Data<DashboardState>,
    id: web::Path<i64>,
    query: web::Query<SendEmailQueryParams>,
) -> Result<impl Responder, ApiError> {
    let account = query
        .account_email
        .as_deref()
        .ok_or_else(|| ApiError::BadRequest("Sending account required".into()))?;
    let status = state
        .outbox_queue_service
        .submission_status(*id, account)
        .await
        .map_err(|_| ApiError::InternalError("Could not check sending status".into()))?
        .ok_or_else(|| ApiError::NotFound("Queued message not found".into()))?;
    Ok(HttpResponse::Ok()
        .insert_header(("Cache-Control", "no-store"))
        .json(status))
}

/// Delete email(s) from a folder
#[derive(serde::Deserialize)]
pub struct DeleteEmailRequest {
    pub folder: String,
    pub uids: Vec<u32>,
    pub account_email: String,
}

pub async fn delete_email(
    state: Data<DashboardState>,
    body: web::Json<DeleteEmailRequest>,
) -> Result<impl Responder, ApiError> {
    let request = body.into_inner();

    info!(
        "Deleting {} email(s) from folder {} for account {}",
        request.uids.len(),
        request.folder,
        request.account_email
    );

    if request.uids.is_empty() {
        return Err(ApiError::BadRequest("No UIDs provided".to_string()));
    }

    // Get account details
    let account_service = state.account_service.lock().await;
    let account = account_service
        .get_account(&request.account_email)
        .await
        .map_err(|e| ApiError::NotFound(format!("Account not found: {}", e)))?;
    drop(account_service);

    // Create IMAP session for this account
    let session = state
        .imap_session_factory
        .create_session_for_account(&account)
        .await
        .map_err(|e| ApiError::InternalError(format!("Failed to create IMAP session: {}", e)))?;

    // Select the folder
    session.select_folder(&request.folder).await.map_err(|e| {
        ApiError::InternalError(format!("Failed to select folder {}: {}", request.folder, e))
    })?;

    // Delete the messages
    session
        .delete_messages(&request.uids)
        .await
        .map_err(|e| ApiError::InternalError(format!("Failed to delete messages: {}", e)))?;

    // Log out so the server closes the IMAP session cleanly
    if let Err(e) = session.logout().await {
        warn!("Failed to logout IMAP session: {}", e);
    }

    info!(
        "Successfully deleted {} email(s) from {}",
        request.uids.len(),
        request.folder
    );

    // Remove deleted emails from cache
    if let Err(e) = state
        .cache_service
        .delete_emails_by_uids(&request.folder, &request.uids, &request.account_email)
        .await
    {
        warn!("Failed to remove deleted emails from cache: {}", e);
    }

    Ok(HttpResponse::Ok().json(serde_json::json!({
        "success": true,
        "deleted_count": request.uids.len(),
        "folder": request.folder
    })))
}

// ============================================================================
// Jobs API Handlers
// ============================================================================
