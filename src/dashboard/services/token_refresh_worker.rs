// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Background worker that automatically refreshes expiring OAuth tokens.
//!
//! Periodically checks all OAuth-configured accounts and refreshes their
//! access tokens before they expire, preventing silent IMAP auth failures.

use crate::backoff::{BackoffPolicy, FailureBackoff};
use crate::dashboard::services::{AccountService, OAuthService, OAuthTokens};
use log::{debug, error, info, warn};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::Mutex as TokioMutex;
use tokio::time::sleep;

/// Default interval between token refresh checks (seconds).
const DEFAULT_CHECK_INTERVAL_SECONDS: u64 = 300;

/// Default margin before expiry to trigger a refresh (seconds).
/// Tokens expiring within this window will be proactively refreshed.
const DEFAULT_REFRESH_MARGIN_SECONDS: i64 = 3600;

/// Background worker that checks for expiring OAuth tokens and refreshes them.
pub struct TokenRefreshWorker {
    account_service: Arc<TokioMutex<AccountService>>,
    oauth_service: Arc<OAuthService>,
    poll_interval: Duration,
    refresh_margin_seconds: i64,
    /// Per-account backoff after a refused refresh.
    refresh_backoff: Mutex<HashMap<String, FailureBackoff>>,
}

impl TokenRefreshWorker {
    /// Create a new TokenRefreshWorker.
    ///
    /// Reads `TOKEN_REFRESH_CHECK_INTERVAL_SECONDS` from the environment
    /// (default: 300 seconds = 5 minutes).
    pub fn new(
        account_service: Arc<TokioMutex<AccountService>>,
        oauth_service: Arc<OAuthService>,
    ) -> Self {
        let poll_interval = std::env::var("TOKEN_REFRESH_CHECK_INTERVAL_SECONDS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(DEFAULT_CHECK_INTERVAL_SECONDS);

        Self {
            account_service,
            oauth_service,
            poll_interval: Duration::from_secs(poll_interval),
            refresh_margin_seconds: DEFAULT_REFRESH_MARGIN_SECONDS,
            refresh_backoff: Mutex::new(HashMap::new()),
        }
    }

    /// Start the background worker loop. Runs indefinitely.
    pub async fn start(self: Arc<Self>) {
        info!(
            "Starting token refresh worker with {} second poll interval (refresh margin: {}s)",
            self.poll_interval.as_secs(),
            self.refresh_margin_seconds,
        );

        loop {
            self.check_and_refresh_all().await;
            sleep(self.poll_interval).await;
        }
    }

    /// Check all OAuth accounts and refresh tokens that are expiring soon.
    pub async fn check_and_refresh_all(&self) {
        // Lock account_service briefly to get the account list, then release
        let accounts = {
            let service = self.account_service.lock().await;
            match service.list_accounts().await {
                Ok(accts) => accts,
                Err(e) => {
                    error!("Token refresh: failed to list accounts: {}", e);
                    return;
                }
            }
        };

        let oauth_accounts: Vec<_> = accounts
            .into_iter()
            .filter(|a| a.oauth_provider.is_some())
            .collect();

        if oauth_accounts.is_empty() {
            debug!("Token refresh: no OAuth accounts configured, skipping");
            return;
        }

        debug!(
            "Token refresh: checking {} OAuth account(s)",
            oauth_accounts.len()
        );

        for account in oauth_accounts {
            let email = &account.email_address;

            // Skip accounts without a refresh token
            let refresh_token = match &account.oauth_refresh_token {
                Some(rt) if !rt.is_empty() => rt.clone(),
                _ => {
                    debug!("Token refresh: skipping {} (no refresh token)", email);
                    continue;
                }
            };

            // Build OAuthTokens to check expiry
            let tokens = OAuthTokens {
                access_token: account.oauth_access_token.clone().unwrap_or_default(),
                refresh_token: refresh_token.clone(),
                expires_at: account.oauth_token_expiry.unwrap_or(0),
                email: email.clone(),
            };

            let google = account.oauth_provider.as_deref() == Some("google");
            // Google access tokens last about an hour. A one-hour margin
            // would renew on every five-minute poll.
            if !tokens.is_expired(if google {
                600
            } else {
                self.refresh_margin_seconds
            }) {
                debug!(
                    "Token refresh: {} token still valid (expires_at={}, margin={}s)",
                    email, tokens.expires_at, self.refresh_margin_seconds,
                );
                continue;
            }

            if !self.refresh_is_due(email) {
                debug!(
                    "Token refresh: {} backing off after a failed refresh",
                    email
                );
                continue;
            }

            info!("Token refresh: refreshing expiring token for {}", email);

            let renewal = match account.oauth_provider.as_deref() {
                Some("google") => self
                    .oauth_service
                    .google
                    .refresh(&refresh_token)
                    .await
                    .map_err(|e| super::OAuthError::TokenRefreshFailed(e.into())),
                Some("microsoft") => self.oauth_service.refresh_token(&refresh_token).await,
                _ => continue,
            };
            self.record_refresh(email, renewal.is_ok());
            match renewal {
                Ok(token_response) => {
                    let new_expires_at =
                        chrono::Utc::now().timestamp() + token_response.expires_in as i64;

                    let service = self.account_service.lock().await;
                    // An interactive reconnection may have finished while we waited.
                    if google
                        && !service.get_account(email).await.is_ok_and(|a| {
                            a.oauth_provider == account.oauth_provider
                                && a.oauth_refresh_token == account.oauth_refresh_token
                                && a.oauth_access_token == account.oauth_access_token
                        })
                    {
                        continue;
                    }
                    if let Err(e) = service
                        .update_oauth_tokens(
                            email,
                            &token_response.access_token,
                            token_response.refresh_token.as_deref(),
                            new_expires_at,
                        )
                        .await
                    {
                        error!(
                            "Token refresh: failed to persist new tokens for {}: {}",
                            email, e
                        );
                    } else {
                        info!(
                            "Token refresh: successfully refreshed token for {} (new expiry: {})",
                            email, new_expires_at,
                        );
                    }
                }
                Err(e) => {
                    warn!(
                        "Token refresh: failed to refresh token for {} (backing off): {}",
                        email, e,
                    );
                }
            }
        }
    }
}

impl TokenRefreshWorker {
    /// False while this account is backing off after a failed refresh.
    fn refresh_is_due(&self, email: &str) -> bool {
        let backoff = self
            .refresh_backoff
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        backoff.get(email).is_none_or(|b| b.is_due(Instant::now()))
    }

    /// Records a refresh; failures back off exponentially, a success resets.
    fn record_refresh(&self, email: &str, succeeded: bool) {
        let mut backoff = self
            .refresh_backoff
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let entry = backoff
            .entry(email.to_string())
            .or_insert_with(|| FailureBackoff::new(BackoffPolicy::from_env()));
        if succeeded {
            entry.record_success();
        } else {
            entry.record_failure(Instant::now());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_token_needs_refresh_when_expired() {
        let now = chrono::Utc::now().timestamp();
        let tokens = OAuthTokens {
            access_token: "test".to_string(),
            refresh_token: "refresh".to_string(),
            expires_at: now - 60, // Already expired
            email: "user@test.com".to_string(),
        };
        assert!(tokens.is_expired(0));
        assert!(tokens.is_expired(DEFAULT_REFRESH_MARGIN_SECONDS));
    }

    #[test]
    fn test_token_needs_refresh_within_margin() {
        let now = chrono::Utc::now().timestamp();
        let tokens = OAuthTokens {
            access_token: "test".to_string(),
            refresh_token: "refresh".to_string(),
            expires_at: now + 1800, // 30 min left
            email: "user@test.com".to_string(),
        };
        // 1-hour margin: should need refresh (30 min < 60 min margin)
        assert!(tokens.is_expired(DEFAULT_REFRESH_MARGIN_SECONDS));
        // 0 margin: still valid
        assert!(!tokens.is_expired(0));
    }

    #[test]
    fn test_token_valid_outside_margin() {
        let now = chrono::Utc::now().timestamp();
        let tokens = OAuthTokens {
            access_token: "test".to_string(),
            refresh_token: "refresh".to_string(),
            expires_at: now + 7200, // 2 hours left
            email: "user@test.com".to_string(),
        };
        // 1-hour margin: should NOT need refresh (2h > 1h margin)
        assert!(!tokens.is_expired(DEFAULT_REFRESH_MARGIN_SECONDS));
    }

    #[test]
    fn test_token_with_zero_expiry_always_expired() {
        let tokens = OAuthTokens {
            access_token: "test".to_string(),
            refresh_token: "refresh".to_string(),
            expires_at: 0, // Missing/zero expiry
            email: "user@test.com".to_string(),
        };
        assert!(tokens.is_expired(DEFAULT_REFRESH_MARGIN_SECONDS));
    }
}
