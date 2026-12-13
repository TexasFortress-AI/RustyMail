// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The calls RustyMail makes to the owner's Morpheus consumer node (proxy-router v7).
//! Models and sessions arrive with Go field names (`Id`, `Tags`, `EndsAt`).

use super::node_config::MorpheusNodeConfig;
use crate::api::errors::ApiError as RestApiError;
use crate::dashboard::services::ai::provider::{get_ai_request_timeout, AiChatMessage};
use reqwest::{Client, RequestBuilder};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::json;

/// Models asked for per page; the node accepts at most 255.
const MODELS_PAGE_SIZE: usize = 200;

#[derive(Deserialize)]
pub struct NodeModel {
    #[serde(rename = "Id", alias = "id")]
    pub id: String,
    #[serde(rename = "Tags", alias = "tags", default)]
    pub tags: Vec<String>,
    #[serde(rename = "IsDeleted", alias = "isDeleted", default)]
    pub is_deleted: bool,
}

#[derive(Deserialize)]
pub struct NodeSession {
    #[serde(rename = "ModelAgentId", alias = "modelAgentId")]
    pub model_id: String,
    #[serde(rename = "EndsAt", alias = "endsAt")]
    pub ends_at: u64,
    #[serde(rename = "ClosedAt", alias = "closedAt", default)]
    pub closed_at: u64,
}

#[derive(Deserialize)]
struct ConfigRes {
    version: String,
}
#[derive(Deserialize)]
struct ModelsRes {
    models: Vec<NodeModel>,
}
#[derive(Deserialize)]
struct OpenSessionRes {
    #[serde(rename = "sessionID")]
    session_id: String,
}
#[derive(Deserialize)]
struct SessionRes {
    session: NodeSession,
}
#[derive(Deserialize)]
struct ChatRes {
    choices: Vec<ChatChoice>,
}
#[derive(Deserialize)]
struct ChatChoice {
    message: AiChatMessage,
}

pub struct NodeClient<'a> {
    pub config: &'a MorpheusNodeConfig,
    pub http: &'a Client,
}

fn unreachable(what: &str, detail: impl std::fmt::Display) -> RestApiError {
    RestApiError::ServiceUnavailable {
        service: format!("Morpheus {what}: {detail}"),
    }
}

impl NodeClient<'_> {
    fn url(&self, path: &str) -> String {
        format!("{}{}", self.config.node_url.trim_end_matches('/'), path)
    }

    async fn send<T: DeserializeOwned>(
        &self,
        what: &str,
        req: RequestBuilder,
    ) -> Result<T, RestApiError> {
        let response = req
            .basic_auth(&self.config.user, Some(&self.config.password))
            .timeout(get_ai_request_timeout())
            .send()
            .await
            .map_err(|e| unreachable(what, e))?;
        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(unreachable(what, format!("node returned {status}: {body}")));
        }
        response.json::<T>().await.map_err(|e| unreachable(what, e))
    }

    pub async fn version(&self) -> Result<String, RestApiError> {
        let res: ConfigRes = self
            .send("node", self.http.get(self.url("/config")))
            .await?;
        Ok(res.version)
    }

    async fn models_page(&self, offset: usize) -> Result<Vec<NodeModel>, RestApiError> {
        let url = self.url(&format!(
            "/blockchain/models?offset={offset}&limit={MODELS_PAGE_SIZE}"
        ));
        let res: ModelsRes = self.send("models", self.http.get(url)).await?;
        Ok(res.models)
    }

    /// Every model on chain, read page by page.
    pub async fn all_models(&self) -> Result<Vec<NodeModel>, RestApiError> {
        let mut all = Vec::new();
        loop {
            let page = self.models_page(all.len()).await?;
            let last = page.len() < MODELS_PAGE_SIZE;
            all.extend(page);
            if last {
                return Ok(all);
            }
        }
    }

    pub async fn open_session(&self) -> Result<String, RestApiError> {
        let url = self.url(&format!(
            "/blockchain/models/{}/session",
            self.config.model_id
        ));
        let body = json!({
            "sessionDuration": self.config.session_seconds,
            "directPayment": false,
            "failover": true,
        });
        let res: OpenSessionRes = self
            .send("session", self.http.post(url).json(&body))
            .await?;
        Ok(res.session_id)
    }

    pub async fn session(&self, session_id: &str) -> Result<NodeSession, RestApiError> {
        let url = self.url(&format!("/blockchain/sessions/{session_id}"));
        let res: SessionRes = self.send("session", self.http.get(url)).await?;
        Ok(res.session)
    }

    /// Sends the prompt through the given session; the node routes it to that
    /// session's attested provider.
    pub async fn chat(
        &self,
        session_id: &str,
        messages: &[AiChatMessage],
    ) -> Result<String, RestApiError> {
        let body = json!({ "messages": messages, "stream": false });
        let req = self
            .http
            .post(self.url("/v1/chat/completions"))
            .header("session_id", session_id)
            .json(&body);
        let res: ChatRes = self.send("chat", req).await?;
        res.choices
            .into_iter()
            .next()
            .map(|choice| choice.message.content)
            .ok_or_else(|| RestApiError::UnprocessableEntity {
                message: "Morpheus reply had no choices".to_string(),
            })
    }
}
