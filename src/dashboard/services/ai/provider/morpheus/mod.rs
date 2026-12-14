// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Morpheus TEE providers, the one exception to "mail goes only to local models".
//!
//! Mail goes through the owner's own Morpheus consumer node on this machine, never
//! Morpheus's hosted gateway. The node (v7.0.0 or later) verifies a provider's TEE
//! attestation before it opens a session for a `tee`-tagged model. Before every
//! request RustyMail checks the node's version and the model's tag, and sends the
//! prompt only inside a session it opened and confirmed for that model. RustyMail
//! signs in as an agent user, so the node caps the MOR it may stake.

mod node_client;
mod node_config;
mod session_keeper;
mod tee_rules;

pub use node_config::{
    MorpheusNodeConfig, MODEL_ID_VAR, NODE_PASSWORD_VAR, NODE_URL_VAR, NODE_USER_VAR,
    SESSION_SECONDS_VAR,
};

use super::{get_ai_request_timeout, AiChatMessage, AiProvider};
use crate::api::errors::ApiError as RestApiError;
use async_trait::async_trait;
use log::debug;
use node_client::NodeClient;
use reqwest::Client;
use tee_rules::{ensure_supported_version, ensure_tee_model};

fn refused(message: String) -> RestApiError {
    RestApiError::UnprocessableEntity { message }
}

#[derive(Clone)]
pub struct MorpheusAdapter {
    config: MorpheusNodeConfig,
    http_client: Client,
}

impl MorpheusAdapter {
    /// The node settings come from the environment; `password` is the node user's.
    pub fn new(password: String, http_client: Client) -> Self {
        Self::with_config(MorpheusNodeConfig::from_env(password), http_client)
    }

    pub fn with_config(config: MorpheusNodeConfig, http_client: Client) -> Self {
        Self {
            config,
            http_client,
        }
    }

    /// Uses another on-chain model; it must pass the same checks.
    pub fn with_model(mut self, model_id: String) -> Self {
        self.config.model_id = model_id;
        self
    }

    fn node(&self) -> NodeClient<'_> {
        NodeClient {
            config: &self.config,
            http: &self.http_client,
        }
    }

    /// The settings are sound and the node verifies TEE attestation.
    async fn ensure_trusted_node(&self) -> Result<(), RestApiError> {
        self.config.validate().map_err(refused)?;
        let version = self.node().version().await?;
        ensure_supported_version(&version).map_err(refused)
    }
}

#[async_trait]
impl AiProvider for MorpheusAdapter {
    /// Only `tee`-tagged models, the ones mail may go to.
    async fn get_available_models(&self) -> Result<Vec<String>, RestApiError> {
        self.ensure_trusted_node().await?;
        let models = self.node().all_models().await?;
        let ids = models.iter().map(|m| m.id.clone()).collect::<Vec<_>>();
        Ok(ids
            .into_iter()
            .filter(|id| ensure_tee_model(&models, id).is_ok())
            .collect())
    }

    async fn generate_response(&self, messages: &[AiChatMessage]) -> Result<String, RestApiError> {
        self.ensure_trusted_node().await?;
        let node = self.node();
        let models = node.all_models().await?;
        ensure_tee_model(&models, &self.config.model_id).map_err(refused)?;
        let margin_secs = get_ai_request_timeout().as_secs();
        let session_id = session_keeper::live_session(&node, margin_secs).await?;
        debug!(
            "Sending {} messages to Morpheus TEE model {}",
            messages.len(),
            self.config.model_id
        );
        node.chat(&session_id, messages).await
    }
}
