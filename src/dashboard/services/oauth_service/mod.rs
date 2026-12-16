// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! OAuth2 service for Microsoft 365 authorization code flow with PKCE.
//!
//! Handles:
//! - Generating authorization URLs with PKCE + state
//! - Exchanging authorization codes for tokens
//! - Refreshing expired access tokens

pub mod google;
mod types;

#[cfg(test)]
mod tests;

pub use types::{OAuthError, OAuthTokenResponse, OAuthTokens};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD as BASE64URL, Engine as _};
use log::{debug, error, info};
use rand::RngCore;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;

use super::encryption; // `types.rs` reaches it as `super::encryption`
#[cfg(test)]
use super::oauth_config::OAuthProviderConfig;
use super::oauth_config::{
    microsoft_auth_url, microsoft_token_url, OAuthConfig, MICROSOFT_PROVIDER, MICROSOFT_SCOPES,
};

/// Pending authorization data stored between the authorize redirect and callback.
#[derive(Debug, Clone)]
struct PendingAuth {
    code_verifier: String,
    provider: String,
    email: Option<String>, // the account this sign-in was started for, if named
}

/// OAuth2 service managing the authorization code flow with PKCE.
pub struct OAuthService {
    pub google: google::Google,
    config: OAuthConfig,
    http_client: reqwest::Client,
    /// Map from state parameter → pending auth data (in-memory, short-lived).
    pending_auths: Arc<Mutex<HashMap<String, PendingAuth>>>,
}

impl OAuthService {
    /// Create a new OAuthService from the given config.
    pub fn new(config: OAuthConfig) -> Self {
        Self {
            google: google::Google::from_env(),
            config,
            http_client: reqwest::Client::new(),
            pending_auths: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Returns true if Microsoft OAuth is configured.
    pub fn is_microsoft_configured(&self) -> bool {
        self.config.has_microsoft()
    }

    /// Returns the OAuth redirect base URL (e.g., "http://localhost:9439").
    /// Used by the callback handler to redirect back to the frontend after OAuth.
    pub fn redirect_base_url(&self) -> Option<&str> {
        self.config
            .microsoft
            .as_ref()
            .map(|c| c.redirect_base_url.as_str())
    }

    /// Generate a Microsoft OAuth2 authorization URL with PKCE.
    ///
    /// Returns `(authorization_url, state)`. The state is used to correlate
    /// the callback with this request.
    pub async fn generate_microsoft_auth_url(&self) -> Result<(String, String), OAuthError> {
        self.generate_microsoft_auth_url_for(None).await
    }

    /// The account a pending sign-in was started for, if the dashboard named one.
    pub async fn pending_email(&self, state: &str) -> Option<String> {
        let pending = self.pending_auths.lock().await;
        pending.get(state).and_then(|auth| auth.email.clone())
    }

    /// As `generate_microsoft_auth_url`, for one account: Microsoft's page opens on that
    /// address (`login_hint`) and the callback stores the tokens under it.
    pub async fn generate_microsoft_auth_url_for(
        &self,
        email: Option<&str>,
    ) -> Result<(String, String), OAuthError> {
        let ms_config = self
            .config
            .microsoft
            .as_ref()
            .ok_or(OAuthError::NotConfigured)?;

        let state = generate_random_string(32);
        let code_verifier = generate_code_verifier();
        let code_challenge = compute_code_challenge(&code_verifier);

        // Store pending auth for callback
        {
            let mut pending = self.pending_auths.lock().await;
            pending.insert(
                state.clone(),
                PendingAuth {
                    code_verifier,
                    provider: MICROSOFT_PROVIDER.to_string(),
                    email: email.map(str::to_string),
                },
            );
        }

        let scopes = MICROSOFT_SCOPES.join(" ");
        let redirect_uri = ms_config.microsoft_redirect_uri();

        let auth_url = format!(
            "{}?client_id={}&response_type=code&redirect_uri={}&scope={}&state={}&code_challenge={}&code_challenge_method=S256&response_mode=query",
            microsoft_auth_url(),
            urlencoding::encode(&ms_config.client_id),
            urlencoding::encode(&redirect_uri),
            urlencoding::encode(&scopes),
            urlencoding::encode(&state),
            urlencoding::encode(&code_challenge),
        );

        let auth_url = match email {
            Some(email) => format!("{}&login_hint={}", auth_url, urlencoding::encode(email)),
            None => auth_url,
        };
        debug!(
            "Generated Microsoft OAuth2 authorization URL (state={})",
            &state[..8]
        );
        Ok((auth_url, state))
    }

    /// Exchange an authorization code for tokens.
    ///
    /// `state` and `code` come from the OAuth callback query parameters.
    pub async fn exchange_code(
        &self,
        state: &str,
        code: &str,
    ) -> Result<OAuthTokenResponse, OAuthError> {
        let ms_config = self
            .config
            .microsoft
            .as_ref()
            .ok_or(OAuthError::NotConfigured)?;

        // Retrieve and remove the pending auth
        let pending = {
            let mut pending_map = self.pending_auths.lock().await;
            pending_map
                .remove(state)
                .ok_or_else(|| OAuthError::NoPendingAuth(state.to_string()))?
        };

        let redirect_uri = ms_config.microsoft_redirect_uri();

        let mut params = ms_config.client_fields();
        params.extend([
            ("code", code),
            ("redirect_uri", redirect_uri.as_str()),
            ("grant_type", "authorization_code"),
            ("code_verifier", pending.code_verifier.as_str()),
        ]);

        info!(
            "Exchanging authorization code for tokens (provider={})",
            pending.provider
        );

        let response = self
            .http_client
            .post(microsoft_token_url())
            .form(&params)
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            error!("Token exchange failed: HTTP {} - {}", status, body);
            return Err(OAuthError::TokenExchangeFailed(format!(
                "HTTP {}: {}",
                status, body
            )));
        }

        let token_response: OAuthTokenResponse = response
            .json()
            .await
            .map_err(|e| OAuthError::TokenExchangeFailed(format!("JSON parse: {}", e)))?;

        info!("Successfully exchanged authorization code for tokens");
        Ok(token_response)
    }

    /// Refresh an access token using a refresh token.
    pub async fn refresh_token(
        &self,
        refresh_token: &str,
    ) -> Result<OAuthTokenResponse, OAuthError> {
        let ms_config = self
            .config
            .microsoft
            .as_ref()
            .ok_or(OAuthError::NotConfigured)?;

        // Omit the optional scope on refresh to reuse the original grant.
        // Older grants used office365.com and did not request identity scopes.
        let mut params = ms_config.client_fields();
        params.extend([
            ("refresh_token", refresh_token),
            ("grant_type", "refresh_token"),
        ]);

        debug!("Refreshing Microsoft OAuth2 access token");

        let response = self
            .http_client
            .post(microsoft_token_url())
            .form(&params)
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            error!("Token refresh failed: HTTP {} - {}", status, body);
            return Err(OAuthError::TokenRefreshFailed(format!(
                "HTTP {}: {}",
                status, body
            )));
        }

        let token_response: OAuthTokenResponse = response
            .json()
            .await
            .map_err(|e| OAuthError::TokenRefreshFailed(format!("JSON parse: {}", e)))?;

        info!("Successfully refreshed Microsoft OAuth2 access token");
        Ok(token_response)
    }

    /// Build the XOAUTH2 token string for IMAP/SMTP authentication.
    ///
    /// Format: `user=<email>\x01auth=Bearer <access_token>\x01\x01`
    pub fn build_xoauth2_token(email: &str, access_token: &str) -> String {
        format!("user={}\x01auth=Bearer {}\x01\x01", email, access_token)
    }
}

/// Generate a cryptographically random URL-safe string of the given byte length.
fn generate_random_string(len: usize) -> String {
    let mut bytes = vec![0u8; len];
    rand::thread_rng().fill_bytes(&mut bytes);
    BASE64URL.encode(&bytes)
}

/// Generate an OAuth2 PKCE code verifier (43-128 character URL-safe string).
fn generate_code_verifier() -> String {
    generate_random_string(32) // 32 bytes → 43 base64url characters
}

/// Compute the S256 code challenge from a code verifier.
fn compute_code_challenge(verifier: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(verifier.as_bytes());
    let hash = hasher.finalize();
    BASE64URL.encode(hash)
}
