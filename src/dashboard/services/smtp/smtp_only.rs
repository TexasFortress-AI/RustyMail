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

        let mailer = build_smtp_transport(&account)?;

        let envelope = stored_message_envelope(&account.email_address, recipients)?;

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

        drop(account_service);
        let mailer = build_smtp_transport(&account)?;
        if !mailer.test_connection().await? {
            return Err(SmtpError::ConfigError("SMTP connection closed".into()));
        }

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
