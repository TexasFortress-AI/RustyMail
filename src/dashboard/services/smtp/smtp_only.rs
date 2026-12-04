// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! SmtpService: sending without an IMAP copy, and testing an account's SMTP connection.

use super::*;

impl SmtpService {
    /// Send email via SMTP only (no IMAP operations) - used by outbox worker
    /// This method ONLY sends the email via SMTP and does not save to any IMAP folders
    pub async fn send_email_smtp_only(
        &self,
        account_email: &str,
        request: SendEmailRequest,
    ) -> Result<String, SmtpError> {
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

        // Build from address with properly quoted display name
        let from_mailbox: Mailbox = if account.display_name.is_empty() {
            account
                .email_address
                .parse()
                .map_err(|e| SmtpError::ConfigError(format!("Invalid from address: {}", e)))?
        } else {
            let quoted_name = if account
                .display_name
                .contains(|c: char| "()<>[]:;@\\,\"".contains(c))
            {
                format!("\"{}\"", account.display_name.replace('\"', "\\\""))
            } else {
                account.display_name.clone()
            };
            format!("{} <{}>", quoted_name, account.email_address)
                .parse()
                .map_err(|e| SmtpError::ConfigError(format!("Invalid from address: {}", e)))?
        };

        // Build email message
        let mut email_builder = Message::builder()
            .from(from_mailbox)
            .message_id(Some(new_message_id(&account.email_address)))
            .subject(&request.subject);

        // Add To recipients
        for to_addr in &request.to {
            email_builder = email_builder.to(to_addr.parse().map_err(|e| {
                SmtpError::ConfigError(format!("Invalid to address {}: {}", to_addr, e))
            })?);
        }

        // Add CC recipients
        if let Some(cc_addrs) = &request.cc {
            for cc_addr in cc_addrs {
                email_builder = email_builder.cc(cc_addr.parse().map_err(|e| {
                    SmtpError::ConfigError(format!("Invalid cc address {}: {}", cc_addr, e))
                })?);
            }
        }

        // Add BCC recipients
        if let Some(bcc_addrs) = &request.bcc {
            for bcc_addr in bcc_addrs {
                email_builder = email_builder.bcc(bcc_addr.parse().map_err(|e| {
                    SmtpError::ConfigError(format!("Invalid bcc address {}: {}", bcc_addr, e))
                })?);
            }
        }

        // Build multipart body (plain text + optional HTML)
        let email = if let Some(html_body) = &request.body_html {
            email_builder.multipart(
                MultiPart::alternative()
                    .singlepart(
                        SinglePart::builder()
                            .header(header::ContentType::TEXT_PLAIN)
                            .body(request.body.clone()),
                    )
                    .singlepart(
                        SinglePart::builder()
                            .header(header::ContentType::TEXT_HTML)
                            .body(html_body.clone()),
                    ),
            )?
        } else {
            email_builder
                .header(ContentType::TEXT_PLAIN)
                .body(request.body.clone())?
        };

        // Get message ID before sending
        let message_id = email
            .headers()
            .get_raw("Message-ID")
            .map(|v| v.to_string())
            .unwrap_or_else(|| "unknown".to_string());

        // Build SMTP transport
        let creds = Credentials::new(smtp_user.clone(), smtp_pass.clone());

        let mailer: AsyncSmtpTransport<Tokio1Executor> =
            smtp_transport_builder(smtp_host, use_starttls)?
                .port(smtp_port)
                .credentials(creds)
                .build();

        // Send via SMTP (no IMAP operations)
        log::info!("Sending email via SMTP only (no IMAP operations)...");
        mailer.send(email).await?;
        log::info!("Email sent successfully via SMTP");

        Ok(message_id)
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
