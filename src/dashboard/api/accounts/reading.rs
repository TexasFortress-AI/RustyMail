// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Account handlers that read: one account, the list, the default, connection status, and validating a connection.

use super::*;

/// Get account by ID
pub async fn get_account(
    state: web::Data<DashboardState>,
    path: web::Path<String>,
) -> HttpResponse {
    let account_id = path.into_inner();
    info!("Getting account ID: {}", account_id);

    let account_service = state.account_service.lock().await;

    match account_service.get_account(&account_id).await {
        Ok(account) => HttpResponse::Ok().json(AccountResponse {
            success: true,
            message: "Account retrieved successfully".to_string(),
            account: Some(account),
        }),
        Err(e) => {
            error!("Failed to get account {}: {}", account_id, e);
            HttpResponse::NotFound().json(serde_json::json!({
                "success": false,
                "error": format!("Account not found: {}", e)
            }))
        }
    }
}

/// List all accounts
pub async fn list_accounts(state: web::Data<DashboardState>) -> HttpResponse {
    info!("Listing all accounts");

    let account_service = state.account_service.lock().await;

    match account_service.list_accounts().await {
        Ok(accounts) => HttpResponse::Ok().json(AccountListResponse {
            success: true,
            accounts,
        }),
        Err(e) => {
            error!("Failed to list accounts: {}", e);
            HttpResponse::InternalServerError().json(serde_json::json!({
                "success": false,
                "error": format!("Failed to list accounts: {}", e)
            }))
        }
    }
}

/// Get default account
pub async fn get_default_account(state: web::Data<DashboardState>) -> HttpResponse {
    info!("Getting default account");

    let account_service = state.account_service.lock().await;

    match account_service.get_default_account().await {
        Ok(Some(account)) => HttpResponse::Ok().json(AccountResponse {
            success: true,
            message: "Default account retrieved successfully".to_string(),
            account: Some(account),
        }),
        Ok(None) => HttpResponse::NotFound().json(serde_json::json!({
            "success": false,
            "error": "No default account is set"
        })),
        Err(e) => {
            error!("Failed to get default account: {}", e);
            HttpResponse::InternalServerError().json(serde_json::json!({
                "success": false,
                "error": format!("Failed to get default account: {}", e)
            }))
        }
    }
}

/// Get connection status for an account
pub async fn get_connection_status(
    state: web::Data<DashboardState>,
    path: web::Path<String>,
) -> HttpResponse {
    let account_id = path.into_inner();
    info!("Getting connection status for account ID: {}", account_id);

    let account_service = state.account_service.lock().await;

    match account_service.get_connection_status(&account_id).await {
        Ok(status) => HttpResponse::Ok().json(serde_json::json!({
            "success": true,
            "status": status
        })),
        Err(e) => {
            error!(
                "Failed to get connection status for account {}: {}",
                account_id, e
            );
            HttpResponse::InternalServerError().json(serde_json::json!({
                "success": false,
                "error": format!("Failed to get connection status: {}", e)
            }))
        }
    }
}

/// Validate account connection
pub async fn validate_connection(
    state: web::Data<DashboardState>,
    path: web::Path<String>,
) -> HttpResponse {
    let account_id = path.into_inner();
    info!("Validating connection for account ID: {}", account_id);

    let account_service = state.account_service.lock().await;

    // First get the account
    let account = match account_service.get_account(&account_id).await {
        Ok(acc) => acc,
        Err(e) => {
            error!("Failed to get account {}: {}", account_id, e);
            return HttpResponse::NotFound().json(serde_json::json!({
                "success": false,
                "error": format!("Account not found: {}", e)
            }));
        }
    };

    // Then validate the connection
    match account_service.validate_connection(&account).await {
        Ok(()) => HttpResponse::Ok().json(serde_json::json!({
            "success": true,
            "message": "Connection validated successfully"
        })),
        Err(e) => {
            error!(
                "Connection validation failed for account {}: {}",
                account_id, e
            );
            HttpResponse::BadRequest().json(serde_json::json!({
                "success": false,
                "error": format!("Connection validation failed: {}", e)
            }))
        }
    }
}
