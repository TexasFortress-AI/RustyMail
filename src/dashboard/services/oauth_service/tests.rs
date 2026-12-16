// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Unit tests of the OAuth2 service.

use super::*;

#[test]
fn test_generate_random_string_length() {
    let s = generate_random_string(32);
    // 32 bytes base64url encoded = 43 chars
    assert_eq!(s.len(), 43);
}

#[test]
fn test_generate_random_string_uniqueness() {
    let s1 = generate_random_string(32);
    let s2 = generate_random_string(32);
    assert_ne!(s1, s2);
}

#[test]
fn test_code_verifier_length() {
    let verifier = generate_code_verifier();
    // Must be 43-128 chars per RFC 7636
    assert!(verifier.len() >= 43 && verifier.len() <= 128);
}

#[test]
fn test_code_challenge_is_base64url() {
    let verifier = generate_code_verifier();
    let challenge = compute_code_challenge(&verifier);
    // SHA256 = 32 bytes → 43 base64url chars
    assert_eq!(challenge.len(), 43);
    // Should only contain URL-safe base64 chars
    assert!(challenge
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
}

#[test]
fn test_code_challenge_deterministic() {
    let verifier = "test-verifier-string";
    let c1 = compute_code_challenge(verifier);
    let c2 = compute_code_challenge(verifier);
    assert_eq!(c1, c2);
}

#[test]
fn test_code_challenge_different_for_different_verifiers() {
    let c1 = compute_code_challenge("verifier-1");
    let c2 = compute_code_challenge("verifier-2");
    assert_ne!(c1, c2);
}

#[test]
fn test_build_xoauth2_token() {
    let token = OAuthService::build_xoauth2_token("user@outlook.com", "my-access-token");
    assert_eq!(
        token,
        "user=user@outlook.com\x01auth=Bearer my-access-token\x01\x01"
    );
}

#[test]
fn test_oauth_tokens_is_expired() {
    let now = chrono::Utc::now().timestamp();

    // Token that expires in 10 minutes — not expired
    let tokens = OAuthTokens {
        access_token: "test".to_string(),
        refresh_token: "test".to_string(),
        expires_at: now + 600,
        email: "user@test.com".to_string(),
    };
    assert!(!tokens.is_expired(300)); // 5-min margin → still valid

    // Token that expires in 2 minutes — expired with 5-min margin
    let tokens_soon = OAuthTokens {
        access_token: "test".to_string(),
        refresh_token: "test".to_string(),
        expires_at: now + 120,
        email: "user@test.com".to_string(),
    };
    assert!(tokens_soon.is_expired(300)); // 5-min margin → considered expired

    // Token already expired
    let tokens_past = OAuthTokens {
        access_token: "test".to_string(),
        refresh_token: "test".to_string(),
        expires_at: now - 60,
        email: "user@test.com".to_string(),
    };
    assert!(tokens_past.is_expired(0));
}

#[tokio::test]
async fn test_oauth_service_not_configured() {
    let config = OAuthConfig { microsoft: None };
    let service = OAuthService::new(config);

    assert!(!service.is_microsoft_configured());

    let result = service.generate_microsoft_auth_url().await;
    assert!(result.is_err());
    assert!(matches!(result.unwrap_err(), OAuthError::NotConfigured));
}

#[tokio::test]
async fn test_generate_auth_url_format() {
    let config = OAuthConfig {
        microsoft: Some(OAuthProviderConfig {
            client_id: "test-client-id".to_string(),
            client_secret: Some("test-secret".to_string()),
            redirect_base_url: "http://localhost:9439".to_string(),
        }),
    };
    let service = OAuthService::new(config);

    let (url, state) = service.generate_microsoft_auth_url().await.unwrap();

    assert!(url.starts_with(&microsoft_auth_url()));
    assert!(url.contains("client_id=test-client-id"));
    assert!(url.contains("response_type=code"));
    assert!(url.contains("code_challenge_method=S256"));
    assert!(url.contains(urlencoding::encode(&state).as_ref()));
    assert!(url.contains("IMAP.AccessAsUser.All"));
    assert!(url.contains("SMTP.Send"));
    assert!(url.contains("offline_access"));
}

#[tokio::test]
async fn test_exchange_code_invalid_state() {
    let config = OAuthConfig {
        microsoft: Some(OAuthProviderConfig {
            client_id: "id".to_string(),
            client_secret: Some("secret".to_string()),
            redirect_base_url: "http://localhost:9439".to_string(),
        }),
    };
    let service = OAuthService::new(config);

    let result = service
        .exchange_code("nonexistent-state", "some-code")
        .await;
    assert!(result.is_err());
    assert!(matches!(result.unwrap_err(), OAuthError::NoPendingAuth(_)));
}

#[tokio::test]
async fn test_pending_auth_consumed_on_exchange() {
    let config = OAuthConfig {
        microsoft: Some(OAuthProviderConfig {
            client_id: "id".to_string(),
            client_secret: Some("secret".to_string()),
            redirect_base_url: "http://localhost:9439".to_string(),
        }),
    };
    let service = OAuthService::new(config);

    // Generate URL stores pending auth
    let (_url, state) = service.generate_microsoft_auth_url().await.unwrap();

    // Verify it's stored
    {
        let pending = service.pending_auths.lock().await;
        assert!(pending.contains_key(&state));
    }

    // Exchange will fail (no real server) but should consume the pending auth
    let _result = service.exchange_code(&state, "fake-code").await;

    // Pending auth should be consumed
    {
        let pending = service.pending_auths.lock().await;
        assert!(!pending.contains_key(&state));
    }
}
