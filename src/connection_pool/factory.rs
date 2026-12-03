// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Connection factories: how the pool opens and validates IMAP connections.

use super::*;

/// Connection factory trait for creating new connections
#[async_trait]
pub trait ConnectionFactory: Send + Sync {
    async fn create(&self) -> Result<Arc<ImapClient<AsyncImapSessionWrapper>>, ImapError>;

    /// Validate that a connection is still healthy
    async fn validate(&self, client: &Arc<ImapClient<AsyncImapSessionWrapper>>) -> bool;
}

/// Default factory implementation using connection parameters
pub struct ImapConnectionFactory {
    server: String,
    port: u16,
    username: String,
    password: String,
}

impl ImapConnectionFactory {
    pub fn new(server: String, port: u16, username: String, password: String) -> Self {
        Self {
            server,
            port,
            username,
            password,
        }
    }
}

#[async_trait]
impl ConnectionFactory for ImapConnectionFactory {
    async fn create(&self) -> Result<Arc<ImapClient<AsyncImapSessionWrapper>>, ImapError> {
        let client = ImapClient::<AsyncImapSessionWrapper>::connect(
            &self.server,
            self.port,
            &self.username,
            &self.password,
        )
        .await?;
        Ok(Arc::new(client))
    }

    async fn validate(&self, _client: &Arc<ImapClient<AsyncImapSessionWrapper>>) -> bool {
        // TODO: Implement proper connection validation
        // For now, we'll rely on operations failing when connections are bad
        // and the reconnection logic will handle it
        true
    }
}
