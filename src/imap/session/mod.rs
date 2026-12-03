// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Standard library imports
use std::{fmt::Debug, future::Future, pin::Pin, sync::Arc, time::Duration};

// Async runtime and utilities
use async_trait::async_trait;
use futures_util::stream::TryStreamExt;
use log::{debug, error, info, warn};

// IMAP types and client
use async_imap::{
    types::{Fetch, Flag, Mailbox as AsyncImapMailbox, Name as AsyncImapName},
    Session as AsyncImapSession,
};

// Local types
use crate::imap::{
    error::ImapError,
    flag_changes::{self, FlagChanges},
    targeted_expunge,
    types::{Email, FlagOperation, MailboxInfo, SearchCriteria},
};

// TLS Stream types
use tokio::net::TcpStream as TokioTcpStream;
use tokio::sync::Mutex as TokioMutex;
use tokio_native_tls::{native_tls, TlsConnector};
use tokio_util::compat::TokioAsyncReadCompatExt;

mod connect;
mod ops;

// Type aliases
pub type TlsCompatibleStream =
    tokio_util::compat::Compat<tokio_native_tls::TlsStream<TokioTcpStream>>;
pub type TlsImapSession = async_imap::Session<TlsCompatibleStream>;
pub type ImapClientFactory = fn(TlsCompatibleStream) -> async_imap::Client<TlsCompatibleStream>;

// Define a constant for the delimiter
pub const DEFAULT_MAILBOX_DELIMITER: &str = "/";

/// Trait defining asynchronous IMAP operations
#[async_trait]
pub trait AsyncImapOps: Send + Sync + Debug {
    async fn login(&self, username: &str, password: &str) -> Result<(), ImapError>;
    async fn logout(&self) -> Result<(), ImapError>;
    async fn list_folders(&self) -> Result<Vec<String>, ImapError>;
    async fn list_folders_hierarchical(&self)
        -> Result<Vec<crate::imap::types::Folder>, ImapError>;
    async fn create_folder(&self, name: &str) -> Result<(), ImapError>;
    async fn delete_folder(&self, name: &str) -> Result<(), ImapError>;
    async fn rename_folder(&self, old_name: &str, new_name: &str) -> Result<(), ImapError>;
    async fn select_folder(&self, name: &str) -> Result<MailboxInfo, ImapError>;
    async fn search_emails(&self, criteria: &str) -> Result<Vec<u32>, ImapError>;
    async fn search_emails_structured(
        &self,
        criteria: &SearchCriteria,
    ) -> Result<Vec<u32>, ImapError>;
    async fn fetch_emails(&self, uids: &[u32]) -> Result<Vec<Email>, ImapError>;
    /// Fetch only FLAGS for the given UIDs (lightweight, no body download).
    async fn fetch_flags(&self, uids: &[u32]) -> Result<Vec<(u32, Vec<String>)>, ImapError>;
    /// Select `folder` and fetch the flags changed since `since` (a
    /// HIGHESTMODSEQ), or all of them; see `flag_changes`.
    async fn fetch_flag_changes(
        &self,
        _folder: &str,
        _since: Option<u64>,
    ) -> Result<FlagChanges, ImapError> {
        Err(ImapError::Other(
            "fetch_flag_changes is not supported by this session".to_string(),
        ))
    }
    /// Fetch only the Message-ID for a UID (lightweight, no body download).
    async fn fetch_message_id(&self, _uid: u32) -> Result<Option<String>, ImapError> {
        Ok(None)
    }
    async fn move_email(
        &self,
        uid: u32,
        from_folder: &str,
        to_folder: &str,
    ) -> Result<(), ImapError>;
    async fn store_flags(
        &self,
        uids: &[u32],
        operation: FlagOperation,
        flags: &[String],
    ) -> Result<(), ImapError>;
    async fn append(&self, folder: &str, content: &[u8], flags: &[String])
        -> Result<(), ImapError>;
    /// APPEND keeping the message's arrival time (INTERNALDATE, "dd-Mon-yyyy hh:mm:ss
    /// +zzzz"); without it the server stamps the copy with the time of the APPEND.
    /// The default ignores the date, for test doubles.
    async fn append_dated(
        &self,
        folder: &str,
        content: &[u8],
        flags: &[String],
        _internal_date: &str,
    ) -> Result<(), ImapError> {
        self.append(folder, content, flags).await
    }
    async fn fetch_raw_message(&self, uid: u32) -> Result<Vec<u8>, ImapError>;
    async fn expunge(&self) -> Result<(), ImapError>;
    /// Permanently removes only these UIDs (already marked `\Deleted`) from
    /// the selected folder, never other messages marked `\Deleted`.
    async fn expunge_uids(&self, uids: &[u32]) -> Result<(), ImapError>;
    async fn copy_messages(&self, uids: &[u32], to_folder: &str) -> Result<(), ImapError>;
    async fn move_messages(
        &self,
        uids: &[u32],
        from_folder: &str,
        to_folder: &str,
    ) -> Result<(), ImapError>;
    async fn mark_as_deleted(&self, uids: &[u32]) -> Result<(), ImapError>;
    async fn delete_messages(&self, uids: &[u32]) -> Result<(), ImapError>;
    async fn undelete_messages(&self, uids: &[u32]) -> Result<(), ImapError>;
    async fn noop(&self) -> Result<(), ImapError>;
}

// Wrapper definition using Arc<Mutex<...>>
#[derive(Debug, Clone)]
pub struct AsyncImapSessionWrapper {
    session: Arc<TokioMutex<TlsImapSession>>,
    current_folder: Arc<TokioMutex<Option<String>>>,
    append_timeout: Duration,
}

impl AsyncImapSessionWrapper {
    /// APPEND, with the INTERNALDATE ("dd-Mon-yyyy hh:mm:ss +zzzz") when given.
    async fn append_with_date(
        &self,
        folder: &str,
        content: &[u8],
        flags: &[String],
        internal_date: Option<&str>,
    ) -> Result<(), ImapError> {
        let session_arc = self.session.clone();
        // async-imap takes the flag list as written on the wire: "(\Seen \Draft)".
        let flag_list = (!flags.is_empty()).then(|| format!("({})", flags.join(" ")));
        let date = internal_date.map(|d| format!("\"{}\"", d));
        let folder_str = folder.to_string();
        let folder_for_error = folder_str.clone();
        let content = content.to_vec();
        let append_timeout = self.append_timeout;

        info!(
            "Starting IMAP APPEND to folder '{}' with spawn_blocking (timeout: {:?})",
            folder_str, append_timeout
        );

        let blocking_task = tokio::task::spawn_blocking(move || {
            let runtime_handle = tokio::runtime::Handle::current();
            let mut session_guard = runtime_handle.block_on(session_arc.lock());
            debug!(
                "Executing IMAP APPEND in blocking thread for folder '{}'",
                folder_str
            );
            runtime_handle.block_on(session_guard.append(
                folder_str,
                flag_list.as_deref(),
                date.as_deref(),
                &content,
            ))
        });

        match tokio::time::timeout(append_timeout, blocking_task).await {
            Ok(Ok(Ok(()))) => {
                info!(
                    "APPEND to folder '{}' completed successfully",
                    folder_for_error
                );
                Ok(())
            }
            Ok(Ok(Err(e))) => {
                error!("APPEND to folder '{}' failed: {}", folder_for_error, e);
                Err(ImapError::from(e))
            }
            Ok(Err(join_err)) => {
                error!("APPEND spawn_blocking task panicked: {}", join_err);
                Err(ImapError::Other(format!(
                    "APPEND task panicked: {}",
                    join_err
                )))
            }
            Err(_elapsed) => {
                error!("APPEND to folder '{}' timed out after {:?}. The blocking thread was terminated.", folder_for_error, append_timeout);
                Err(ImapError::Timeout(format!(
                    "APPEND operation timed out after {:?}.",
                    append_timeout
                )))
            }
        }
    }

    pub fn new(session: TlsImapSession) -> Self {
        Self::with_append_timeout(session, Duration::from_secs(35))
    }

    pub fn with_append_timeout(session: TlsImapSession, append_timeout: Duration) -> Self {
        Self {
            session: Arc::new(TokioMutex::new(session)),
            current_folder: Arc::new(TokioMutex::new(None)),
            append_timeout,
        }
    }

    pub async fn current_folder(&self) -> Option<String> {
        self.current_folder.lock().await.clone()
    }

    pub async fn ensure_folder_selected(&self, folder: &str) -> Result<(), ImapError> {
        let current = self.current_folder().await;
        if current.as_deref() != Some(folder) {
            let mut session_guard = self.session.lock().await;
            session_guard
                .select(folder)
                .await
                .map_err(ImapError::from)?;
            drop(session_guard);
            let mut folder_guard = self.current_folder.lock().await;
            *folder_guard = Some(folder.to_string());
        }
        Ok(())
    }
}
