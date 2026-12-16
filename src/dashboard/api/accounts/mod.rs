// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

use crate::dashboard::services::oauth_config::{is_microsoft_imap_host, MICROSOFT_PROVIDER};
use crate::dashboard::services::{Account, AutoConfigResult, DashboardState};
use actix_web::{web, HttpResponse};
use log::{error, info};
use serde::{Deserialize, Serialize};

mod changes;
mod reading;

pub use changes::*;
pub use reading::*;

#[derive(Debug, Deserialize)]
pub struct AutoConfigRequest {
    pub email_address: String,
    pub password: Option<String>, // Optional for now, required for actual connection validation
}

#[derive(Debug, Deserialize)]
pub struct CreateAccountRequest {
    #[serde(alias = "account_name")]
    pub display_name: String,
    pub email_address: String,
    pub provider_type: Option<String>,
    pub imap_host: String,
    pub imap_port: i64,
    pub imap_user: String,
    pub imap_pass: String,
    pub imap_use_tls: bool,
    #[serde(default)]
    pub imap_use_starttls: bool,
    pub smtp_host: Option<String>,
    pub smtp_port: Option<i64>,
    pub smtp_user: Option<String>,
    pub smtp_pass: Option<String>,
    pub smtp_use_tls: Option<bool>,
    pub smtp_use_starttls: Option<bool>,
    #[serde(default)]
    pub is_default: bool,
    pub validate_connection: Option<bool>,
    /// Set to "microsoft" for an account that signs in with Microsoft instead of a
    /// password. It is saved without a connection test, since it has no token until the
    /// sign-in that follows.
    #[serde(default)]
    pub oauth_provider: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateAccountRequest {
    #[serde(alias = "account_name")]
    pub display_name: Option<String>,
    pub email_address: Option<String>,
    pub provider_type: Option<String>,
    pub imap_host: Option<String>,
    pub imap_port: Option<i64>,
    pub imap_user: Option<String>,
    pub imap_pass: Option<String>,
    pub imap_use_tls: Option<bool>,
    pub imap_use_starttls: Option<bool>,
    pub smtp_host: Option<String>,
    pub smtp_port: Option<i64>,
    pub smtp_user: Option<String>,
    pub smtp_pass: Option<String>,
    pub smtp_use_tls: Option<bool>,
    pub smtp_use_starttls: Option<bool>,
    pub is_active: Option<bool>,
    pub is_default: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct AccountResponse {
    pub success: bool,
    pub message: String,
    pub account: Option<Account>,
}

#[derive(Debug, Serialize)]
pub struct AccountListResponse {
    pub success: bool,
    pub accounts: Vec<Account>,
}

#[derive(Debug, Serialize)]
pub struct AutoConfigResponse {
    pub success: bool,
    pub config: AutoConfigResult,
}

/// Auto-configure email settings based on email address
pub async fn auto_configure(
    _state: web::Data<DashboardState>,
    req: web::Json<AutoConfigRequest>,
) -> HttpResponse {
    use crate::dashboard::services::autodiscovery::AutodiscoveryService;

    info!("Auto-configuring for email: {}", req.email_address);

    // Create autodiscovery service
    let autodiscovery_service = match AutodiscoveryService::new() {
        Ok(svc) => svc,
        Err(e) => {
            error!("Failed to create autodiscovery service: {}", e);
            return HttpResponse::InternalServerError().json(serde_json::json!({
                "success": false,
                "error": format!("Failed to initialize autodiscovery: {}", e)
            }));
        }
    };

    // Attempt autodiscovery
    match autodiscovery_service.discover(&req.email_address).await {
        Ok(config) => {
            info!("Autodiscovery successful for {}", req.email_address);

            // Microsoft's servers refuse a password, so the dashboard offers its sign-in.
            let provider = if is_microsoft_imap_host(&config.imap_host) {
                Some(MICROSOFT_PROVIDER)
            } else if matches!(
                config.imap_host.to_ascii_lowercase().as_str(),
                "imap.gmail.com" | "imap.googlemail.com"
            ) {
                Some("google")
            } else {
                None
            };

            // Convert EmailConfig to AutoConfigResult
            let result = AutoConfigResult {
                provider_found: true,
                provider_type: Some("Auto-discovered".to_string()),
                display_name: Some("Auto-discovered".to_string()),
                imap_host: Some(config.imap_host),
                imap_port: Some(config.imap_port as i64),
                imap_use_tls: Some(config.imap_use_tls),
                imap_use_starttls: Some(config.imap_use_starttls),
                smtp_host: config.smtp_host,
                smtp_port: config.smtp_port.map(|p| p as i64),
                smtp_use_tls: config.smtp_use_tls,
                smtp_use_starttls: config.smtp_use_starttls,
                supports_oauth: provider.is_some(),
                oauth_provider: provider.map(str::to_owned),
            };

            HttpResponse::Ok().json(AutoConfigResponse {
                success: true,
                config: result,
            })
        }
        Err(e) => {
            error!("Autodiscovery failed for {}: {}", req.email_address, e);
            HttpResponse::NotFound().json(serde_json::json!({
                "success": false,
                "error": format!("Could not autodiscover email settings: {}", e)
            }))
        }
    }
}

/// Create a new account
pub async fn create_account(
    state: web::Data<DashboardState>,
    req: web::Json<CreateAccountRequest>,
) -> HttpResponse {
    info!("Creating account: {}", req.display_name);

    let oauth_provider = req.oauth_provider.clone().filter(|p| !p.is_empty());
    if oauth_provider
        .as_deref()
        .is_some_and(|p| p != MICROSOFT_PROVIDER)
    {
        return HttpResponse::BadRequest().json(serde_json::json!({
            "success": false,
            "error": format!("Unsupported sign-in provider; only \"{}\" is supported", MICROSOFT_PROVIDER)
        }));
    }

    let account_service = state.account_service.lock().await;

    // Build Account struct from request
    let new_account = Account {
        email_address: req.email_address.clone(),
        id: req.email_address.clone(), // Set id to match email_address
        display_name: req.display_name.clone(),
        provider_type: req.provider_type.clone(),
        imap_host: req.imap_host.clone(),
        imap_port: req.imap_port,
        imap_user: req.imap_user.clone(),
        imap_pass: req.imap_pass.clone(),
        imap_use_tls: req.imap_use_tls,
        imap_use_starttls: req.imap_use_starttls,
        smtp_host: req.smtp_host.clone(),
        smtp_port: req.smtp_port,
        smtp_user: req.smtp_user.clone(),
        smtp_pass: req.smtp_pass.clone(),
        smtp_use_tls: req.smtp_use_tls,
        smtp_use_starttls: req.smtp_use_starttls,
        oauth_provider: oauth_provider.clone(),
        oauth_access_token: None,
        oauth_refresh_token: None,
        oauth_token_expiry: None,
        is_active: true,
        is_default: req.is_default,
        connection_status: None, // Will be populated after validation
    };

    // Validate connection if requested. A sign-in account cannot connect before it has a token.
    if oauth_provider.is_none() && req.validate_connection.unwrap_or(true) {
        if let Err(e) = account_service.validate_connection(&new_account).await {
            error!(
                "Connection validation failed for account {}: {}",
                req.display_name, e
            );
            return HttpResponse::BadRequest().json(serde_json::json!({
                "success": false,
                "error": format!("Connection validation failed: {}", e)
            }));
        }
    }

    // Create the account
    match account_service.create_account(new_account.clone()).await {
        Ok(account_id) => {
            info!(
                "Successfully created account {} with ID {}",
                req.display_name, account_id
            );

            // If this is marked as default, set it
            if req.is_default {
                if let Err(e) = account_service.set_default_account(&account_id).await {
                    error!("Failed to set default account {}: {}", account_id, e);
                }
            }

            HttpResponse::Ok().json(AccountResponse {
                success: true,
                message: "Account created successfully".to_string(),
                account: Some(new_account),
            })
        }
        Err(e) => {
            error!("Failed to create account {}: {}", req.display_name, e);
            HttpResponse::InternalServerError().json(serde_json::json!({
                "success": false,
                "error": format!("Failed to create account: {}", e)
            }))
        }
    }
}
