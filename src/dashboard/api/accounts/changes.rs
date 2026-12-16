// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Account handlers that change accounts: update, delete, and set the default.

use super::*;

/// Update account
pub async fn update_account(
    state: web::Data<DashboardState>,
    path: web::Path<String>,
    req: web::Json<UpdateAccountRequest>,
) -> HttpResponse {
    let account_id = path.into_inner();
    info!("Updating account ID: {}", account_id);

    let account_service = state.account_service.lock().await;

    // Get existing account
    let mut account = match account_service.get_account(&account_id).await {
        Ok(acc) => acc,
        Err(e) => {
            error!("Failed to get account {}: {}", account_id, e);
            return HttpResponse::NotFound().json(serde_json::json!({
                "success": false,
                "error": format!("Account not found: {}", e)
            }));
        }
    };

    // Apply updates from request (only non-None fields)
    if let Some(name) = &req.display_name {
        account.display_name = name.clone();
    }
    if let Some(email) = &req.email_address {
        account.email_address = email.clone();
    }
    if let Some(provider) = &req.provider_type {
        account.provider_type = Some(provider.clone());
    }
    if let Some(host) = &req.imap_host {
        account.imap_host = host.clone();
    }
    if let Some(port) = req.imap_port {
        account.imap_port = port;
    }
    if let Some(user) = &req.imap_user {
        account.imap_user = user.clone();
    }
    // Only update password if provided and non-empty
    if let Some(pass) = &req.imap_pass {
        if !pass.is_empty() {
            account.imap_pass = pass.clone();
        }
    }
    if let Some(use_tls) = req.imap_use_tls {
        account.imap_use_tls = use_tls;
    }
    if let Some(use_starttls) = req.imap_use_starttls {
        account.imap_use_starttls = use_starttls;
    }
    if let Some(smtp_host) = &req.smtp_host {
        account.smtp_host = Some(smtp_host.clone());
    }
    if let Some(smtp_port) = req.smtp_port {
        account.smtp_port = Some(smtp_port);
    }
    if let Some(smtp_user) = &req.smtp_user {
        account.smtp_user = Some(smtp_user.clone());
    }
    // Only update SMTP password if provided and non-empty
    if let Some(smtp_pass) = &req.smtp_pass {
        if !smtp_pass.is_empty() {
            account.smtp_pass = Some(smtp_pass.clone());
        }
    }
    if let Some(smtp_tls) = req.smtp_use_tls {
        account.smtp_use_tls = Some(smtp_tls);
    }
    if let Some(smtp_starttls) = req.smtp_use_starttls {
        account.smtp_use_starttls = Some(smtp_starttls);
    }
    if let Some(is_active) = req.is_active {
        account.is_active = is_active;
    }

    // Handle is_default separately - need to call set_default_account
    let set_as_default = req.is_default.unwrap_or(false);

    // A Google grant is issued only for the Google mail servers.
    if account.oauth_provider.as_deref() == Some("google")
        && (account.email_address != account_id
            || account.imap_host != "imap.gmail.com"
            || account.smtp_host.as_deref() != Some("smtp.gmail.com")
            || !account.imap_use_tls
            || account.smtp_use_tls != Some(true)
            || account.imap_port != 993
            || account.smtp_port != Some(465)
            || account.imap_use_starttls
            || account.smtp_use_starttls == Some(true)
            || account.imap_user != account_id
            || account.smtp_user.as_deref() != Some(account_id.as_str())
            || !account.imap_pass.is_empty()
            || !account.smtp_pass.as_deref().unwrap_or_default().is_empty())
    {
        return HttpResponse::BadRequest().json(
            serde_json::json!({"error":"Google manages the server settings for this account."}),
        );
    }

    // Update the account
    match account_service
        .update_account(&account_id, account.clone())
        .await
    {
        Ok(()) => {
            // If setting as default, do that too
            if set_as_default {
                if let Err(e) = account_service.set_default_account(&account_id).await {
                    error!("Failed to set default account {}: {}", account_id, e);
                }
            }

            HttpResponse::Ok().json(AccountResponse {
                success: true,
                message: "Account updated successfully".to_string(),
                account: Some(account),
            })
        }
        Err(e) => {
            error!("Failed to update account {}: {}", account_id, e);
            HttpResponse::InternalServerError().json(serde_json::json!({
                "success": false,
                "error": format!("Failed to update account: {}", e)
            }))
        }
    }
}

/// Delete account
pub async fn delete_account(
    state: web::Data<DashboardState>,
    path: web::Path<String>,
) -> HttpResponse {
    let account_id = path.into_inner();
    use crate::dashboard::services::account::AccountError;
    let account_service = state.account_service.lock().await;

    match account_service.delete_account(&account_id).await {
        Ok(()) => HttpResponse::Ok().json(serde_json::json!({ "success": true })),
        Err(e @ (AccountError::SyncBusy | AccountError::WorkPending)) => HttpResponse::Conflict()
            .json(serde_json::json!({
                "success": false,
                "error": e.to_string()
            })),
        Err(_) => {
            error!("Local account removal did not finish");
            HttpResponse::InternalServerError().json(serde_json::json!({
                "success": false,
                "error": "Removal didn’t finish. Retry or restart Local Mail to resume cleanup."
            }))
        }
    }
}

/// Set default account
pub async fn set_default_account(
    state: web::Data<DashboardState>,
    path: web::Path<String>,
) -> HttpResponse {
    let account_id = path.into_inner();
    info!("Setting default account to ID: {}", account_id);

    let account_service = state.account_service.lock().await;

    match account_service.set_default_account(&account_id).await {
        Ok(()) => HttpResponse::Ok().json(serde_json::json!({
            "success": true,
            "message": "Default account set successfully"
        })),
        Err(e) => {
            error!("Failed to set default account {}: {}", account_id, e);
            HttpResponse::InternalServerError().json(serde_json::json!({
                "success": false,
                "error": format!("Failed to set default account: {}", e)
            }))
        }
    }
}
