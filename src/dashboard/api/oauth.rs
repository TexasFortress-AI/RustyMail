// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! OAuth2 API endpoints for Microsoft 365 account linking.

use actix_web::http::header;
use actix_web::{web, HttpResponse};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use log::{error, info, warn};
use serde::{Deserialize, Serialize};

use crate::dashboard::services::sync_binary::start_account_sync;
use crate::dashboard::services::DashboardState;

/// Response for the authorize endpoint.
#[derive(Debug, Serialize)]
struct AuthorizeResponse {
    authorization_url: String,
    state: String,
}

/// Query parameters from the Microsoft OAuth callback.
/// Query of the authorize endpoint.
#[derive(Debug, Deserialize)]
pub struct AuthorizeQuery {
    /// The account being signed in. Optional: without it the callback reads the address
    /// from the access token, which works for Microsoft 365 but not for Outlook.com.
    pub email: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct OAuthCallbackQuery {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
    pub error_description: Option<String>,
}

/// Response after successful token exchange.
#[derive(Debug, Serialize)]
#[allow(dead_code)]
struct CallbackResponse {
    success: bool,
    email: Option<String>,
    message: String,
}

/// GET /api/dashboard/oauth/microsoft/authorize
///
/// Returns the Microsoft OAuth2 authorization URL for the frontend to redirect to.
pub async fn microsoft_authorize(
    query: web::Query<AuthorizeQuery>,
    state: web::Data<DashboardState>,
) -> HttpResponse {
    let oauth_service = &state.oauth_service;

    if !oauth_service.is_microsoft_configured() {
        return HttpResponse::ServiceUnavailable().json(serde_json::json!({
            "error": "Microsoft OAuth is not configured. Set MICROSOFT_CLIENT_ID and OAUTH_REDIRECT_BASE_URL (and MICROSOFT_CLIENT_SECRET for a web registration)."
        }));
    }

    let email = query.email.as_deref().filter(|email| !email.is_empty());
    match oauth_service.generate_microsoft_auth_url_for(email).await {
        Ok((auth_url, oauth_state)) => {
            info!("Generated Microsoft OAuth2 authorization URL");
            HttpResponse::Ok().json(AuthorizeResponse {
                authorization_url: auth_url,
                state: oauth_state,
            })
        }
        Err(e) => {
            error!("Failed to generate authorization URL: {}", e);
            HttpResponse::InternalServerError().json(serde_json::json!({
                "error": format!("Failed to generate authorization URL: {}", e)
            }))
        }
    }
}

/// GET /api/dashboard/oauth/callback/microsoft
///
/// Handles the Microsoft OAuth2 callback. Exchanges the authorization code
/// for access + refresh tokens and creates/updates the email account.
pub async fn microsoft_callback(
    query: web::Query<OAuthCallbackQuery>,
    state: web::Data<DashboardState>,
) -> HttpResponse {
    let oauth_service = &state.oauth_service;

    // Determine the frontend base URL to redirect back to after OAuth.
    // Falls back to "/" if OAUTH_REDIRECT_BASE_URL isn't available.
    let base_url = oauth_service
        .redirect_base_url()
        .unwrap_or("/")
        .trim_end_matches('/');

    // Check for error from Microsoft
    if let Some(error) = &query.error {
        let desc = query
            .error_description
            .as_deref()
            .unwrap_or("Unknown error");
        error!("Microsoft OAuth callback error: {} - {}", error, desc);
        let encoded_msg = urlencoding::encode(desc);
        return HttpResponse::Found()
            .insert_header((
                header::LOCATION,
                format!("{}/?oauth=error&message={}", base_url, encoded_msg),
            ))
            .finish();
    }

    let code = match &query.code {
        Some(c) => c,
        None => {
            return HttpResponse::Found()
                .insert_header((
                    header::LOCATION,
                    format!(
                        "{}/?oauth=error&message=Missing+authorization+code",
                        base_url
                    ),
                ))
                .finish();
        }
    };

    let oauth_state = match &query.state {
        Some(s) => s,
        None => {
            return HttpResponse::Found()
                .insert_header((
                    header::LOCATION,
                    format!("{}/?oauth=error&message=Missing+state+parameter", base_url),
                ))
                .finish();
        }
    };

    // Exchange authorization code for tokens
    // Read before the exchange, which consumes the pending sign-in.
    let named_email = oauth_service.pending_email(oauth_state).await;
    let token_response = match oauth_service.exchange_code(oauth_state, code).await {
        Ok(tokens) => tokens,
        Err(e) => {
            error!("Token exchange failed: {}", e);
            let msg = format!("Token exchange failed: {}", e);
            let encoded_msg = urlencoding::encode(&msg);
            return HttpResponse::Found()
                .insert_header((
                    header::LOCATION,
                    format!("{}/?oauth=error&message={}", base_url, encoded_msg),
                ))
                .finish();
        }
    };

    info!(
        "Microsoft OAuth2 token exchange successful (expires_in={}s)",
        token_response.expires_in
    );

    // Extract email from the JWT access token's preferred_username claim
    // The account the dashboard named comes first: an Outlook.com access token is opaque.
    let email = match named_email.or_else(|| extract_email_from_jwt(&token_response.access_token)) {
        Some(e) => e,
        None => {
            error!("Could not extract email from access token JWT");
            return HttpResponse::Found()
                .insert_header((
                    header::LOCATION,
                    format!(
                        "{}/?oauth=error&message=Could+not+identify+account+email",
                        base_url
                    ),
                ))
                .finish();
        }
    };

    // Compute expiry as Unix timestamp
    let expires_at = chrono::Utc::now().timestamp() + token_response.expires_in as i64;

    // Persist tokens to the matching account
    let account_service = state.account_service.lock().await;
    if let Err(e) = account_service
        .update_oauth_tokens(
            &email,
            &token_response.access_token,
            token_response.refresh_token.as_deref(),
            expires_at,
        )
        .await
    {
        error!("Failed to persist OAuth tokens for {}: {}", email, e);
        let msg = format!("Failed to save tokens: {}", e);
        let encoded_msg = urlencoding::encode(&msg);
        return HttpResponse::Found()
            .insert_header((
                header::LOCATION,
                format!("{}/?oauth=error&message={}", base_url, encoded_msg),
            ))
            .finish();
    }

    info!("OAuth tokens persisted for account: {}", email);

    // Validate the connection to update the connection status indicator
    match account_service.get_account(&email).await {
        Ok(account) => match account_service.validate_connection(&account).await {
            Ok(()) => {
                info!("OAuth re-auth: connection validated for {}", email);
                // Attempts made before sign-in failed and left the account waiting;
                // fetch its mail now instead of after that wait.
                start_account_sync(&email);
            }
            Err(e) => warn!(
                "OAuth re-auth: connection validation failed for {}: {}",
                email, e
            ),
        },
        Err(e) => warn!("OAuth re-auth: could not fetch account {}: {}", email, e),
    }

    let encoded_email = urlencoding::encode(&email);
    HttpResponse::Found()
        .insert_header((
            header::LOCATION,
            format!("{}/?oauth=success&email={}", base_url, encoded_email),
        ))
        .finish()
}

/// Extract the `preferred_username` (email) from a Microsoft JWT access token.
///
/// Microsoft access tokens are JWTs with 3 base64url-encoded segments.
/// We decode the payload (segment 1) and extract the `preferred_username` field.
/// No signature verification needed — we just received this from Microsoft's token endpoint.
fn extract_email_from_jwt(token: &str) -> Option<String> {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 {
        return None;
    }

    // JWT uses base64url encoding (no padding). The base64 crate's STANDARD
    // engine expects standard base64 with padding, so convert URL-safe chars.
    let payload_b64 = parts[1].replace('-', "+").replace('_', "/");

    // Add padding if needed
    let padded = match payload_b64.len() % 4 {
        2 => format!("{}==", payload_b64),
        3 => format!("{}=", payload_b64),
        _ => payload_b64,
    };

    let decoded = BASE64.decode(&padded).ok()?;
    let payload: serde_json::Value = serde_json::from_slice(&decoded).ok()?;

    // Microsoft tokens use "preferred_username" for the user's email, or fall back to "upn"
    payload
        .get("preferred_username")
        .or_else(|| payload.get("upn"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}

/// GET /api/dashboard/oauth/status
///
/// Returns which OAuth providers are configured.
pub async fn oauth_status(state: web::Data<DashboardState>) -> HttpResponse {
    HttpResponse::Ok().json(serde_json::json!({
        "microsoft": state.oauth_service.is_microsoft_configured(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::engine::general_purpose::STANDARD as BASE64;

    /// Build a fake JWT with the given JSON payload (no real signature).
    fn fake_jwt(payload_json: &str) -> String {
        let header = BASE64.encode(b"{\"alg\":\"none\"}");
        let payload = BASE64
            .encode(payload_json.as_bytes())
            .replace('+', "-")
            .replace('/', "_")
            .trim_end_matches('=')
            .to_string();
        format!("{}.{}.sig", header, payload)
    }

    #[test]
    fn test_extract_email_preferred_username() {
        let jwt = fake_jwt(r#"{"preferred_username":"user@outlook.com","sub":"abc"}"#);
        assert_eq!(
            extract_email_from_jwt(&jwt),
            Some("user@outlook.com".to_string())
        );
    }

    #[test]
    fn test_extract_email_upn_fallback() {
        let jwt = fake_jwt(r#"{"upn":"admin@contoso.com","sub":"abc"}"#);
        assert_eq!(
            extract_email_from_jwt(&jwt),
            Some("admin@contoso.com".to_string())
        );
    }

    #[test]
    fn test_extract_email_no_email_field() {
        let jwt = fake_jwt(r#"{"sub":"abc","name":"Test User"}"#);
        assert_eq!(extract_email_from_jwt(&jwt), None);
    }

    #[test]
    fn test_extract_email_invalid_jwt() {
        assert_eq!(extract_email_from_jwt("not-a-jwt"), None);
        assert_eq!(extract_email_from_jwt(""), None);
    }
}
