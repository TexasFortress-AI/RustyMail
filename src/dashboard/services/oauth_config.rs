// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! OAuth2 configuration for Microsoft 365 and other providers.
//!
//! Loads client credentials from environment variables.
//! Microsoft endpoints are constants (they don't change).

use log::{debug, info};
use serde::{Deserialize, Serialize};

/// Microsoft OAuth2 authorization endpoint (tenant-specific or "common").
pub fn microsoft_auth_url() -> String {
    let tenant = std::env::var("MICROSOFT_TENANT_ID").unwrap_or_else(|_| "common".to_string());
    format!(
        "https://login.microsoftonline.com/{}/oauth2/v2.0/authorize",
        tenant
    )
}

/// Microsoft OAuth2 token endpoint (tenant-specific or "common", or overridden via MICROSOFT_TOKEN_URL).
pub fn microsoft_token_url() -> String {
    if let Ok(url) = std::env::var("MICROSOFT_TOKEN_URL") {
        if !url.is_empty() {
            return url;
        }
    }
    let tenant = std::env::var("MICROSOFT_TENANT_ID").unwrap_or_else(|_| "common".to_string());
    format!(
        "https://login.microsoftonline.com/{}/oauth2/v2.0/token",
        tenant
    )
}

/// The `oauth_provider` value of an account that signs in with Microsoft.
pub const MICROSOFT_PROVIDER: &str = "microsoft";

/// IMAP servers that belong to Microsoft: Microsoft 365, and Outlook.com, Hotmail and Live.
/// Microsoft no longer accepts a password on them, so their accounts sign in with OAuth2.
pub const MICROSOFT_IMAP_HOSTS: &[&str] = &[
    "outlook.office365.com",
    "outlook.office.com",
    "imap-mail.outlook.com",
];

/// Whether an IMAP server is one of Microsoft's.
pub fn is_microsoft_imap_host(host: &str) -> bool {
    let host = host.trim().trim_end_matches('.');
    MICROSOFT_IMAP_HOSTS
        .iter()
        .any(|known| known.eq_ignore_ascii_case(host))
}

/// Required scopes for IMAP + SMTP access via OAuth2. These are the strings Microsoft
/// documents for both Microsoft 365 and Outlook.com mailboxes.
pub const MICROSOFT_SCOPES: &[&str] = &[
    "https://outlook.office.com/IMAP.AccessAsUser.All",
    "https://outlook.office.com/SMTP.Send",
    "offline_access",
    "openid",
    "email",
];

/// OAuth2 provider configuration loaded from environment variables.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthProviderConfig {
    /// Azure AD application client ID.
    pub client_id: String,
    /// Azure AD application client secret. `None` for a registration made for a desktop
    /// app (a public client), which has no secret and proves itself with PKCE alone.
    pub client_secret: Option<String>,
    /// Base URL for OAuth callback redirects (e.g., "http://localhost:9439").
    pub redirect_base_url: String,
}

impl OAuthProviderConfig {
    /// The fields of a token request that say which application is asking. Microsoft
    /// requires the secret from a web registration and refuses one from a desktop
    /// registration, so it is sent only when there is one.
    pub fn client_fields(&self) -> Vec<(&'static str, &str)> {
        let mut fields = vec![("client_id", self.client_id.as_str())];
        if let Some(secret) = self.client_secret.as_deref() {
            fields.push(("client_secret", secret));
        }
        fields
    }

    /// Build the full redirect URI for the Microsoft OAuth callback.
    pub fn microsoft_redirect_uri(&self) -> String {
        format!(
            "{}{}{}",
            self.redirect_base_url.trim_end_matches('/'),
            crate::dashboard::api::routes::DASHBOARD_SCOPE,
            crate::dashboard::api::routes::MICROSOFT_CALLBACK_PATH
        )
    }
}

/// Top-level OAuth configuration that holds per-provider configs.
#[derive(Debug, Clone)]
pub struct OAuthConfig {
    /// Microsoft 365 OAuth credentials (None if not configured).
    pub microsoft: Option<OAuthProviderConfig>,
}

impl OAuthConfig {
    /// Load OAuth configuration from environment variables.
    ///
    /// Returns an `OAuthConfig` with `microsoft = Some(...)` only when
    /// `MICROSOFT_CLIENT_ID` and `OAUTH_REDIRECT_BASE_URL` are set and non-empty.
    /// `MICROSOFT_CLIENT_SECRET` is optional: a desktop registration has none.
    pub fn from_env() -> Self {
        let microsoft = Self::load_microsoft_config();

        if microsoft.is_some() {
            info!("Microsoft OAuth2 configuration loaded from environment");
        } else {
            debug!("Microsoft OAuth2 not configured (set MICROSOFT_CLIENT_ID and OAUTH_REDIRECT_BASE_URL)");
        }

        Self { microsoft }
    }

    /// Returns true if at least one OAuth provider is configured.
    pub fn has_any_provider(&self) -> bool {
        self.microsoft.is_some()
    }

    /// Returns true if Microsoft OAuth is configured.
    pub fn has_microsoft(&self) -> bool {
        self.microsoft.is_some()
    }

    fn load_microsoft_config() -> Option<OAuthProviderConfig> {
        let client_id = std::env::var("MICROSOFT_CLIENT_ID").ok()?;
        let redirect_base_url = std::env::var("OAUTH_REDIRECT_BASE_URL").ok()?;
        if client_id.is_empty() || redirect_base_url.is_empty() {
            return None;
        }
        let client_secret = std::env::var("MICROSOFT_CLIENT_SECRET")
            .ok()
            .filter(|secret| !secret.is_empty());

        Some(OAuthProviderConfig {
            client_id,
            client_secret,
            redirect_base_url,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serial_test::serial;

    #[test]
    #[serial]
    fn test_oauth_config_loads_when_all_vars_set() {
        std::env::set_var("MICROSOFT_CLIENT_ID", "test-client-id");
        std::env::set_var("MICROSOFT_CLIENT_SECRET", "test-client-secret");
        std::env::set_var("OAUTH_REDIRECT_BASE_URL", "http://localhost:9439");

        let config = OAuthConfig::from_env();
        assert!(config.has_microsoft());
        assert!(config.has_any_provider());

        let ms = config.microsoft.unwrap();
        assert_eq!(ms.client_id, "test-client-id");
        assert_eq!(ms.client_secret.as_deref(), Some("test-client-secret"));
        assert_eq!(ms.redirect_base_url, "http://localhost:9439");

        std::env::remove_var("MICROSOFT_CLIENT_ID");
        std::env::remove_var("MICROSOFT_CLIENT_SECRET");
        std::env::remove_var("OAUTH_REDIRECT_BASE_URL");
    }

    #[test]
    #[serial]
    fn test_oauth_config_none_when_vars_missing() {
        std::env::remove_var("MICROSOFT_CLIENT_ID");
        std::env::remove_var("MICROSOFT_CLIENT_SECRET");
        std::env::remove_var("OAUTH_REDIRECT_BASE_URL");

        let config = OAuthConfig::from_env();
        assert!(!config.has_microsoft());
        assert!(!config.has_any_provider());
    }

    #[test]
    #[serial]
    fn test_oauth_config_none_when_vars_empty() {
        std::env::set_var("MICROSOFT_CLIENT_ID", "");
        std::env::set_var("MICROSOFT_CLIENT_SECRET", "test-secret");
        std::env::set_var("OAUTH_REDIRECT_BASE_URL", "http://localhost:9439");

        let config = OAuthConfig::from_env();
        assert!(!config.has_microsoft());

        std::env::remove_var("MICROSOFT_CLIENT_ID");
        std::env::remove_var("MICROSOFT_CLIENT_SECRET");
        std::env::remove_var("OAUTH_REDIRECT_BASE_URL");
    }

    #[test]
    #[serial]
    fn test_oauth_config_loads_without_a_secret() {
        std::env::set_var("MICROSOFT_CLIENT_ID", "test-client-id");
        std::env::remove_var("MICROSOFT_CLIENT_SECRET");
        std::env::set_var("OAUTH_REDIRECT_BASE_URL", "http://localhost:9439");
        assert_eq!(
            OAuthConfig::from_env().microsoft.unwrap().client_secret,
            None
        );

        // A blank secret is no secret.
        std::env::set_var("MICROSOFT_CLIENT_SECRET", "");
        assert_eq!(
            OAuthConfig::from_env().microsoft.unwrap().client_secret,
            None
        );

        std::env::remove_var("MICROSOFT_CLIENT_ID");
        std::env::remove_var("MICROSOFT_CLIENT_SECRET");
        std::env::remove_var("OAUTH_REDIRECT_BASE_URL");
    }

    #[test]
    fn test_client_fields_carry_the_secret_only_when_there_is_one() {
        let mut provider = OAuthProviderConfig {
            client_id: "id".to_string(),
            client_secret: Some("secret".to_string()),
            redirect_base_url: "http://localhost:9439".to_string(),
        };
        assert_eq!(
            provider.client_fields(),
            [("client_id", "id"), ("client_secret", "secret")]
        );
        provider.client_secret = None;
        assert_eq!(provider.client_fields(), [("client_id", "id")]);
    }

    #[test]
    fn test_microsoft_redirect_uri() {
        let provider = OAuthProviderConfig {
            client_id: "id".to_string(),
            client_secret: Some("secret".to_string()),
            redirect_base_url: "http://localhost:9439".to_string(),
        };
        assert_eq!(
            provider.microsoft_redirect_uri(),
            "http://localhost:9439/api/dashboard/oauth/callback/microsoft"
        );
    }

    #[test]
    fn test_microsoft_redirect_uri_strips_trailing_slash() {
        let provider = OAuthProviderConfig {
            client_id: "id".to_string(),
            client_secret: Some("secret".to_string()),
            redirect_base_url: "http://localhost:9439/".to_string(),
        };
        assert_eq!(
            provider.microsoft_redirect_uri(),
            "http://localhost:9439/api/dashboard/oauth/callback/microsoft"
        );
    }

    #[test]
    fn test_microsoft_endpoints() {
        assert!(microsoft_auth_url().contains("login.microsoftonline.com"));
        assert!(microsoft_token_url().contains("login.microsoftonline.com"));
        assert!(MICROSOFT_SCOPES.contains(&"openid"));
        assert!(MICROSOFT_SCOPES.contains(&"email"));
        assert!(MICROSOFT_SCOPES.contains(&"offline_access"));
    }
}
