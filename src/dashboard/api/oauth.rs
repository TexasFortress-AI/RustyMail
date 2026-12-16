// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! OAuth2 API endpoints for Microsoft 365 account linking.

use actix_web::http::header;
use actix_web::{web, HttpResponse};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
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

/// Query of the authorize endpoint.
#[derive(Debug, Deserialize)]
pub struct AuthorizeQuery {
    /// If supplied, this must match the address Microsoft returns in the ID token.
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

    // A login hint does not control which account the browser signs in.
    // Check the token endpoint's identity before touching either account.
    let signed_in = token_response
        .id_token
        .as_deref()
        .and_then(extract_email_from_jwt);
    let Some(signed_in) = signed_in else {
        return HttpResponse::Found()
            .insert_header((
                header::LOCATION,
                format!("{base_url}/?oauth=error&message=Could+not+identify+Microsoft+account"),
            ))
            .finish();
    };
    let email = named_email.unwrap_or_else(|| signed_in.clone());
    if !signed_in.eq_ignore_ascii_case(&email) {
        let message = format!("Microsoft signed in as {signed_in}. Please sign in as {email}.");
        return HttpResponse::Found()
            .insert_header((
                header::LOCATION,
                format!(
                    "{base_url}/?oauth=error&message={}",
                    urlencoding::encode(&message)
                ),
            ))
            .finish();
    }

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

/// Read only the ID token returned directly by the configured token endpoint
/// during the code exchange. The mail access token may be opaque.
fn extract_email_from_jwt(token: &str) -> Option<String> {
    let mut parts = token.split('.');
    let (header, payload, signature) = (parts.next()?, parts.next()?, parts.next()?);
    if header.is_empty() || signature.is_empty() || parts.next().is_some() {
        return None;
    }
    let decoded = URL_SAFE_NO_PAD.decode(payload).ok()?;
    let claims: serde_json::Value = serde_json::from_slice(&decoded).ok()?;
    let address = claims
        .get("email")
        .or_else(|| claims.get("preferred_username"))?
        .as_str()?;
    let (local, domain) = address.split_once('@')?;
    if local.is_empty()
        || domain.is_empty()
        || domain.contains('@')
        || address.contains(char::is_whitespace)
    {
        return None;
    }
    Some(address.to_owned())
}

/// GET /api/dashboard/oauth/status
///
/// Returns which OAuth providers are configured.
pub async fn oauth_status(state: web::Data<DashboardState>) -> HttpResponse {
    HttpResponse::Ok().json(serde_json::json!({
        "google": state.oauth_service.google.configured(),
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
    fn test_email_takes_priority_over_preferred_username() {
        let jwt =
            fake_jwt(r#"{"email":"admin@contoso.com","preferred_username":"other@contoso.com"}"#);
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
        assert_eq!(
            extract_email_from_jwt(&fake_jwt(r#"{"preferred_username":"not-an-address"}"#)),
            None
        );
    }
}

pub async fn google_authorize(
    data: web::Json<crate::dashboard::services::oauth_service::google::Request>,
    app: web::Data<DashboardState>,
) -> HttpResponse {
    if !crate::dashboard::services::encryption::CredentialEncryption::new().is_enabled() {
        return HttpResponse::ServiceUnavailable().json(serde_json::json!({"error":"Account encryption is unavailable. Check Local Mail settings."}));
    }
    match app.oauth_service.google.begin(data.into_inner()).await {
        Ok((authorization_url, state)) => HttpResponse::Ok()
            .insert_header(("Cache-Control", "no-store"))
            .json(AuthorizeResponse {
                authorization_url,
                state,
            }),
        Err(error) => HttpResponse::BadRequest().json(serde_json::json!({"error":error})),
    }
}

pub async fn google_callback(
    query: web::Query<OAuthCallbackQuery>,
    app: web::Data<DashboardState>,
) -> HttpResponse {
    let q = query.into_inner();
    let code = if q.error.is_some() { None } else { q.code };
    let received = app
        .oauth_service
        .google
        .receive(q.state.as_deref().unwrap_or_default(), code)
        .await;
    let text = if received {
        "Return to Local Mail to finish connecting your account. You can close this tab."
    } else {
        "This sign-in has expired or was already used. Return to Local Mail."
    };
    HttpResponse::Ok().insert_header(("Cache-Control","no-store")).insert_header(("Referrer-Policy","no-referrer"))
        .content_type("text/html; charset=utf-8")
        .body(format!("<!doctype html><meta charset=utf-8><title>Local Mail</title><main style='font:18px system-ui;margin:15vh auto;max-width:28em;padding:20px'><h1>Local Mail</h1><p>{text}</p></main>"))
}

#[derive(Deserialize)]
pub struct GooglePoll {
    state: String,
    #[serde(default)]
    cancel: bool,
}

pub async fn google_complete(
    data: web::Json<GooglePoll>,
    app: web::Data<DashboardState>,
) -> HttpResponse {
    let google = &app.oauth_service.google;
    if data.cancel {
        google.cancel(&data.state).await;
        return HttpResponse::NoContent().finish();
    }
    let fail = |error: &str| HttpResponse::BadRequest().json(serde_json::json!({"error":error}));
    google
        .wait_for_browser(&data.state, std::time::Duration::from_secs(20))
        .await;
    let account = match google.finish(&data.state).await {
        Ok(None) => return HttpResponse::Accepted().finish(),
        Ok(Some(a)) => a,
        Err(e) => return fail(e),
    };
    let service = app.account_service.lock().await;
    let Ok(accounts) = service.list_accounts().await else {
        return fail("Could not read saved accounts.");
    };
    let email = account.email_address.clone();
    let make_default = account.is_default;
    if let Some(existing) = accounts
        .iter()
        .find(|a| a.email_address.eq_ignore_ascii_case(&email))
    {
        if existing.oauth_provider.as_deref() != Some("google") {
            return fail("This address is already connected with a different sign-in method.");
        }
        if service
            .update_oauth_tokens(
                &existing.email_address,
                account.oauth_access_token.as_deref().unwrap(),
                account.oauth_refresh_token.as_deref(),
                account.oauth_token_expiry.unwrap(),
            )
            .await
            .is_err()
        {
            return fail("Could not save the renewed Google sign-in.");
        }
    } else if service.create_account(account).await.is_err() {
        return fail("Could not save the Google account on this Mac.");
    }
    if make_default && service.set_default_account(&email).await.is_err() {
        return fail("Account connected. Select the default account in Accounts.");
    }
    HttpResponse::Ok().json(serde_json::json!({"success":true}))
}
