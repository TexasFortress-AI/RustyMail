// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! SMTP transport builder with OAuth2 XOAUTH2 support.
//!
//! Provides a helper to build an `AsyncSmtpTransport` that uses either
//! password-based PLAIN auth or XOAUTH2, depending on the account's
//! `oauth_provider` field.

use lettre::{
    transport::smtp::{
        authentication::{Credentials, Mechanism},
        client::{Tls, TlsParameters},
    },
    AsyncSmtpTransport, Tokio1Executor,
};
use log::warn;

use super::account::Account;
use super::smtp::SmtpError;

fn smtp_transport_builder(
    host: &str,
    use_starttls: bool,
) -> Result<lettre::transport::smtp::AsyncSmtpTransportBuilder, SmtpError> {
    let tls = TlsParameters::builder(host.to_string())
        .dangerous_accept_invalid_certs(crate::imap::client::allow_invalid_mail_certs())
        .build()
        .map_err(|e| SmtpError::ConfigError(format!("SMTP TLS configuration error: {}", e)))?;

    if crate::imap::client::allow_invalid_mail_certs() {
        warn!("RUSTYMAIL_ALLOW_INVALID_MAIL_CERTS is enabled; SMTP certificate validation is disabled");
    }

    if use_starttls {
        Ok(AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(host).tls(Tls::Required(tls)))
    } else {
        Ok(AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(host).tls(Tls::Wrapper(tls)))
    }
}

/// Gmail automatically files SMTP submissions, including Workspace custom domains.
pub(crate) fn gmail_saves_sent_copy(account: &Account) -> bool {
    account.oauth_provider.as_deref() == Some("google")
        && account.smtp_host.as_deref() == Some("smtp.gmail.com")
}

fn oauth_credentials(account: &Account) -> Result<Credentials, SmtpError> {
    let token = account
        .oauth_access_token
        .as_ref()
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| {
            SmtpError::MissingCredentials("Sign in again before sending mail.".into())
        })?;
    Ok(Credentials::new(
        account.email_address.clone(),
        token.clone(),
    ))
}

/// OAuth accounts never fall back to the stored SMTP password.
pub fn build_smtp_transport(
    account: &Account,
) -> Result<AsyncSmtpTransport<Tokio1Executor>, SmtpError> {
    let smtp_host = account
        .smtp_host
        .as_ref()
        .ok_or_else(|| SmtpError::MissingCredentials(account.email_address.clone()))?;
    let smtp_port = account.smtp_port.unwrap_or(587) as u16;
    let use_starttls = account.smtp_use_starttls.unwrap_or(true);

    if account.is_oauth() {
        let creds = oauth_credentials(account)?;
        let mailer = smtp_transport_builder(smtp_host, use_starttls)?
            .port(smtp_port)
            .credentials(creds)
            .authentication(vec![Mechanism::Xoauth2])
            .build();

        Ok(mailer)
    } else {
        let smtp_user = account
            .smtp_user
            .as_ref()
            .ok_or_else(|| SmtpError::MissingCredentials(account.email_address.clone()))?;
        let smtp_pass = account
            .smtp_pass
            .as_ref()
            .ok_or_else(|| SmtpError::MissingCredentials(account.email_address.clone()))?;

        let creds = Credentials::new(smtp_user.clone(), smtp_pass.clone());

        let mailer = smtp_transport_builder(smtp_host, use_starttls)?
            .port(smtp_port)
            .credentials(creds)
            .build();

        Ok(mailer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_test_account(oauth: bool) -> Account {
        Account {
            email_address: "user@outlook.com".to_string(),
            id: "user@outlook.com".to_string(),
            display_name: "Test User".to_string(),
            provider_type: Some("outlook".to_string()),
            imap_host: "outlook.office365.com".to_string(),
            imap_port: 993,
            imap_user: "user@outlook.com".to_string(),
            imap_pass: String::new(),
            imap_use_tls: true,
            imap_use_starttls: false,
            smtp_host: Some("smtp.office365.com".to_string()),
            smtp_port: Some(587),
            smtp_user: if oauth {
                None
            } else {
                Some("user@outlook.com".to_string())
            },
            smtp_pass: if oauth {
                None
            } else {
                Some("password".to_string())
            },
            smtp_use_tls: Some(true),
            smtp_use_starttls: Some(true),
            oauth_provider: if oauth {
                Some("microsoft".to_string())
            } else {
                None
            },
            oauth_access_token: if oauth {
                Some("test-token".to_string())
            } else {
                None
            },
            oauth_refresh_token: if oauth {
                Some("test-refresh".to_string())
            } else {
                None
            },
            oauth_token_expiry: if oauth { Some(9999999999) } else { None },
            is_active: true,
            is_default: false,
            connection_status: None,
        }
    }

    #[test]
    fn google_smtp_uses_primary_identity_and_current_token() {
        let mut account = make_test_account(true);
        account.email_address = "tester@work.example".into();
        account.oauth_provider = Some("google".into());
        account.smtp_host = Some("smtp.gmail.com".into());
        account.smtp_port = Some(465);
        account.smtp_use_starttls = Some(false);
        account.smtp_user = Some("stale".into());
        account.smtp_pass = Some(String::new());
        assert!(gmail_saves_sent_copy(&account));
        assert!(build_smtp_transport(&account).is_ok());
        assert_eq!(
            Mechanism::Xoauth2
                .response(&oauth_credentials(&account).unwrap(), None)
                .unwrap(),
            "user=tester@work.example\x01auth=Bearer test-token\x01\x01"
        );
        account.oauth_access_token = Some("  ".into());
        assert!(build_smtp_transport(&account).is_err());
        assert!(!gmail_saves_sent_copy(&make_test_account(false)));
        assert!(!gmail_saves_sent_copy(&make_test_account(true)));
    }

    #[test]
    fn test_build_password_transport() {
        let account = make_test_account(false);
        let result = build_smtp_transport(&account);
        // This should succeed (transport built, not connected)
        assert!(result.is_ok());
    }

    #[test]
    fn test_build_oauth_transport() {
        let account = make_test_account(true);
        let result = build_smtp_transport(&account);
        assert!(result.is_ok());
    }

    #[test]
    fn test_build_oauth_transport_missing_token() {
        let mut account = make_test_account(true);
        account.oauth_access_token = None; // Remove token
        let result = build_smtp_transport(&account);
        assert!(result.is_err());
    }

    #[test]
    fn test_build_transport_missing_smtp_host() {
        let mut account = make_test_account(false);
        account.smtp_host = None;
        let result = build_smtp_transport(&account);
        assert!(result.is_err());
    }
}
