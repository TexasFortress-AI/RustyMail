// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

use chrono;
use lettre::message::header;
use lettre::{
    message::{header::ContentType, Mailbox, MultiPart, SinglePart},
    transport::smtp::{
        authentication::Credentials,
        client::{Tls, TlsParameters},
    },
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use thiserror::Error;
use tokio::sync::Mutex as TokioMutex;
use tokio::time::timeout;

use super::account::AccountService;
use super::message_id::new_message_id;
use crate::imap::client::ImapClient;
use crate::imap::error::ImapError;
use crate::imap::session::AsyncImapSessionWrapper;
use crate::imap::special_folders::{FolderTarget, SpecialUse};
use crate::prelude::CloneableImapSessionFactory;

mod drafts;
mod imap_copies;
mod smtp_only;

// Folder name constants (can be configured via environment or config file in the future)

fn smtp_transport_builder(
    host: &str,
    use_starttls: bool,
) -> Result<lettre::transport::smtp::AsyncSmtpTransportBuilder, SmtpError> {
    let tls = TlsParameters::builder(host.to_string())
        .dangerous_accept_invalid_certs(crate::imap::client::allow_invalid_mail_certs())
        .build()
        .map_err(|e| SmtpError::ConfigError(format!("SMTP TLS configuration error: {}", e)))?;

    if crate::imap::client::allow_invalid_mail_certs() {
        log::warn!("RUSTYMAIL_ALLOW_INVALID_MAIL_CERTS is enabled; SMTP certificate validation is disabled");
    }

    if use_starttls {
        Ok(AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(host).tls(Tls::Required(tls)))
    } else {
        Ok(AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(host).tls(Tls::Wrapper(tls)))
    }
}

#[derive(Error, Debug)]
pub enum SmtpError {
    #[error("SMTP configuration error: {0}")]
    ConfigError(String),

    #[error("Email building error: {0}")]
    BuildError(#[from] lettre::error::Error),

    #[error("Email sending error: {0}")]
    SendError(#[from] lettre::transport::smtp::Error),

    #[error("Account not found: {0}")]
    AccountNotFound(String),

    #[error("SMTP credentials not configured for account: {0}")]
    MissingCredentials(String),
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SendEmailRequest {
    pub to: Vec<String>,
    pub cc: Option<Vec<String>>,
    pub bcc: Option<Vec<String>>,
    pub subject: String,
    pub body: String,
    pub body_html: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SendEmailResponse {
    pub success: bool,
    pub message_id: Option<String>,
    pub message: String,
}

pub struct SmtpService {
    account_service: Arc<TokioMutex<AccountService>>,
    imap_session_factory: CloneableImapSessionFactory,
}

impl SmtpService {
    pub fn new(
        account_service: Arc<TokioMutex<AccountService>>,
        imap_session_factory: CloneableImapSessionFactory,
    ) -> Self {
        Self {
            account_service,
            imap_session_factory,
        }
    }

    pub async fn send_email(
        &self,
        account_email: &str,
        request: SendEmailRequest,
    ) -> Result<SendEmailResponse, SmtpError> {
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
            // Just use the email address if no display name
            account
                .email_address
                .parse()
                .map_err(|e| SmtpError::ConfigError(format!("Invalid from address: {}", e)))?
        } else {
            // Quote the display name if it contains special characters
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
        let message_id = email.headers().get_raw("Message-ID").map(|v| v.to_string());

        // Build SMTP transport
        let creds = Credentials::new(smtp_user.clone(), smtp_pass.clone());

        let mailer = smtp_transport_builder(smtp_host, use_starttls)?
            .port(smtp_port)
            .credentials(creds)
            .build();

        // Convert email to RFC822 format for IMAP operations
        let email_bytes = email.formatted();

        // Step 1: Save to Outbox FIRST (blocking, must succeed - proper Outbox pattern)
        log::info!("Saving email to the Outbox before sending (this may take up to 30 seconds)");
        match self
            .ensure_folder_exists_and_append(
                &account.email_address,
                &email_bytes,
                FolderTarget::Outbox,
            )
            .await
        {
            Ok(_) => {
                log::info!("Successfully saved email to the Outbox");
            }
            Err(e) => {
                // CRITICAL: If we can't save to Outbox, abort the send completely
                log::error!(
                    "CRITICAL: Failed to save email to the Outbox. Aborting send. Error: {}",
                    e
                );
                return Err(e);
            }
        }

        // Step 2: Now try to send via SMTP (Outbox has the email, so user can see it)
        log::info!("Attempting to send email via SMTP...");
        match mailer.send(email.clone()).await {
            Ok(_) => {
                log::info!("Email sent successfully via SMTP");

                // Step 3: Save to Sent folder (best-effort, don't fail if it doesn't work)
                match self
                    .ensure_folder_exists_and_append(
                        &account.email_address,
                        &email_bytes,
                        FolderTarget::Special(SpecialUse::Sent),
                    )
                    .await
                {
                    Ok(_) => {
                        log::info!("Successfully saved sent email to Sent folder");
                    }
                    Err(e) => {
                        log::warn!("Failed to save sent email to Sent folder: {}. Email was sent successfully.", e);
                    }
                }

                // Step 4: Clean up Outbox after successful send
                match self
                    .delete_from_outbox(&account.email_address, &message_id)
                    .await
                {
                    Ok(_) => {
                        log::debug!("Outbox cleanup finished (outcome logged above)");
                    }
                    Err(e) => {
                        log::warn!(
                            "Failed to remove email from Outbox: {}. Email was sent successfully.",
                            e
                        );
                    }
                }

                Ok(SendEmailResponse {
                    success: true,
                    message_id,
                    message: "Email sent successfully and moved to Sent folder".to_string(),
                })
            }
            Err(e) => {
                log::error!("SMTP send failed: {}. Email remains in Outbox - please check Outbox folder to retry.", e);
                Err(SmtpError::SendError(e))
            }
        }
    }
}
