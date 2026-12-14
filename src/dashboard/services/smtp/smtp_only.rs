// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! SmtpService: sending without an IMAP copy, and testing an account's SMTP connection.

use super::*;

impl SmtpService {
    /// Deliver a stored message exactly as it is, over SMTP only (no IMAP
    /// operations) - used by the outbox worker. The copy saved to Sent and the
    /// Message-ID reported to the sender are then the ones recipients get.
    /// `recipients` is every To, Cc and Bcc address: the stored message has no
    /// Bcc header, so Bcc recipients are reached through the envelope alone.
    pub async fn send_stored_email(
        &self,
        account_email: &str,
        recipients: &[String],
        raw_message: &[u8],
    ) -> Result<(), SmtpError> {
        // Get account details
        // Read the account, then release the lock: the Outbox, Sent and IMAP
        // helpers called below take it themselves, and a Tokio mutex is not
        // re-entrant, so holding it here would deadlock them.
        let account = {
            let account_service = self.account_service.lock().await;
            account_service
                .get_account(account_email)
                .await
                .map_err(|_| SmtpError::AccountNotFound(account_email.to_string()))?
        };

        // Validate SMTP configuration
        let smtp_host = account
            .smtp_host
            .as_ref()
            .ok_or_else(|| SmtpError::MissingCredentials(account_email.to_string()))?;
        let smtp_user = account
            .smtp_user
            .as_ref()
            .ok_or_else(|| SmtpError::MissingCredentials(account_email.to_string()))?;
        let smtp_pass = account
            .smtp_pass
            .as_ref()
            .ok_or_else(|| SmtpError::MissingCredentials(account_email.to_string()))?;

        let smtp_port = account.smtp_port.unwrap_or(587) as u16;
        let use_starttls = account.smtp_use_starttls.unwrap_or(true);

        let envelope = stored_message_envelope(&account.email_address, recipients)?;

        // Build SMTP transport
        let creds = Credentials::new(smtp_user.clone(), smtp_pass.clone());

        let mailer: AsyncSmtpTransport<Tokio1Executor> =
            smtp_transport_builder(smtp_host, use_starttls)?
                .port(smtp_port)
                .credentials(creds)
                .build();

        log::info!("Sending stored email via SMTP only (no IMAP operations)...");
        mailer.send_raw(&envelope, raw_message).await?;
        log::info!("Email sent successfully via SMTP");

        Ok(())
    }

    pub async fn test_smtp_connection(&self, account_email: &str) -> Result<(), SmtpError> {
        // Get account details
        let account_service = self.account_service.lock().await;
        let account = account_service
            .get_account(account_email)
            .await
            .map_err(|_| SmtpError::AccountNotFound(account_email.to_string()))?;

        // Validate SMTP configuration
        let smtp_host = account
            .smtp_host
            .as_ref()
            .ok_or_else(|| SmtpError::MissingCredentials(account_email.to_string()))?;
        let smtp_user = account
            .smtp_user
            .as_ref()
            .ok_or_else(|| SmtpError::MissingCredentials(account_email.to_string()))?;
        let smtp_pass = account
            .smtp_pass
            .as_ref()
            .ok_or_else(|| SmtpError::MissingCredentials(account_email.to_string()))?;

        let smtp_port = account.smtp_port.unwrap_or(587) as u16;
        let use_starttls = account.smtp_use_starttls.unwrap_or(true);

        // Build SMTP transport
        let creds = Credentials::new(smtp_user.clone(), smtp_pass.clone());

        let mailer: AsyncSmtpTransport<Tokio1Executor> =
            smtp_transport_builder(smtp_host, use_starttls)?
                .port(smtp_port)
                .credentials(creds)
                .build();

        // Test connection
        mailer.test_connection().await?;

        Ok(())
    }
}

/// The SMTP envelope for a stored message: the account as sender, and every
/// recipient, Bcc included.
fn stored_message_envelope(
    account_email: &str,
    recipients: &[String],
) -> Result<lettre::address::Envelope, SmtpError> {
    let parse = |address: &str| {
        address
            .parse::<lettre::Address>()
            .map_err(|e| SmtpError::ConfigError(format!("Invalid address {}: {}", address, e)))
    };
    let to = recipients
        .iter()
        .map(|r| parse(r))
        .collect::<Result<Vec<_>, _>>()?;
    lettre::address::Envelope::new(Some(parse(account_email)?), to)
        .map_err(|e| SmtpError::ConfigError(format!("Invalid envelope: {}", e)))
}
