// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

use lettre::AsyncTransport;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use thiserror::Error;
use tokio::sync::Mutex as TokioMutex;
use tokio::time::timeout;

use super::account::AccountService;
use crate::imap::client::ImapClient;
use crate::imap::error::ImapError;
use crate::imap::session::AsyncImapSessionWrapper;
use crate::imap::special_folders::{FolderTarget, SpecialUse};
use crate::prelude::CloneableImapSessionFactory;

mod compose;
mod drafts;
mod imap_copies;
mod smtp_only;

use super::smtp_auth::{build_smtp_transport, gmail_saves_sent_copy};
pub use compose::{compose_message, reply_references};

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

    /// A recipient address the caller gave could not be parsed.
    #[error("Invalid {0}")]
    InvalidAddress(String),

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
    /// Message-ID being replied to, with angle brackets (`<id@host>`).
    #[serde(default)]
    pub in_reply_to: Option<String>,
    /// The thread's Message-IDs, oldest first, separated by spaces.
    #[serde(default)]
    pub references: Option<String>,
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

        let mailer = build_smtp_transport(&account)?;

        let email = compose_message(&account, &request)?;

        // Get message ID before sending
        let message_id = email.headers().get_raw("Message-ID").map(|v| v.to_string());

        // Gmail files its own Sent copy. An IMAP APPEND would create a duplicate.
        if gmail_saves_sent_copy(&account) {
            mailer.send(email).await?;
            return Ok(SendEmailResponse {
                success: true,
                message_id,
                message: "Gmail accepted the message.".into(),
            });
        }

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
