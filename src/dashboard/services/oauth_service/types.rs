// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Errors and token types of the OAuth2 service.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Errors from OAuth2 operations.
#[derive(Error, Debug)]
pub enum OAuthError {
    #[error("Microsoft OAuth is not configured")]
    NotConfigured,
    #[error("Invalid state parameter (possible CSRF)")]
    InvalidState,
    #[error("No pending authorization for state: {0}")]
    NoPendingAuth(String),
    #[error("Token exchange failed: {0}")]
    TokenExchangeFailed(String),
    #[error("Token refresh failed: {0}")]
    TokenRefreshFailed(String),
    #[error("HTTP request failed: {0}")]
    HttpError(#[from] reqwest::Error),
    #[error("Encryption error: {0}")]
    EncryptionError(#[from] super::encryption::EncryptionError),
}

/// Token response from Microsoft OAuth2 token endpoint.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthTokenResponse {
    pub access_token: String,
    /// Returned at sign-in. Refresh responses need not include it.
    pub id_token: Option<String>,
    pub token_type: String,
    pub expires_in: u64,
    pub refresh_token: Option<String>,
    pub scope: Option<String>,
}

/// Stored OAuth tokens for an account (plaintext, encryption done at storage layer).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthTokens {
    pub access_token: String,
    pub refresh_token: String,
    /// Unix timestamp (seconds) when the access token expires.
    pub expires_at: i64,
    pub email: String,
}

impl OAuthTokens {
    /// Returns true if the access token is expired or will expire within `margin_seconds`.
    pub fn is_expired(&self, margin_seconds: i64) -> bool {
        let now = chrono::Utc::now().timestamp();
        self.expires_at - margin_seconds <= now
    }
}
