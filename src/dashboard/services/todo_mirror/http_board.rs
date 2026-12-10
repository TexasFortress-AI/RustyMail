// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Todo Tooling reached over its MCP endpoint (JSON-RPC over HTTP, answered as
//! JSON or as an event stream).

use super::board::{capture_arguments, card_from, BoardError, Card, NewCard, TaskBoard};
use async_trait::async_trait;
use reqwest::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE};
use reqwest::StatusCode;
use serde_json::{json, Value};
use std::time::Duration;
use tokio::sync::Mutex;

const URL_VAR: &str = "TODO_TOOLING_MCP_URL";
const TOKEN_VAR: &str = "TODO_TOOLING_TOKEN";
const PROTOCOL_VERSION: &str = "2025-06-18";
const PROTOCOL_HEADER: &str = "MCP-Protocol-Version";
const SESSION_HEADER: &str = "Mcp-Session-Id";
const ACCEPTED_ANSWERS: &str = "application/json, text/event-stream";
const EVENT_STREAM: &str = "text/event-stream";
const EVENT_DATA_PREFIX: &str = "data:";
const CLIENT_NAME: &str = "local-mail";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);

/// A started MCP session; the server may or may not give it an id.
#[derive(Clone)]
struct Session {
    id: Option<String>,
}

pub struct TodoToolingBoard {
    url: String,
    authorization: String,
    http: reqwest::Client,
    session: Mutex<Option<Session>>,
}

/// A token is sent as a bearer token unless it already names its own scheme.
fn authorization(token: &str) -> String {
    let token = token.trim();
    if token.contains(' ') {
        token.to_string()
    } else {
        format!("Bearer {token}")
    }
}

/// The JSON-RPC answer in a response body, whichever of the two forms it came in.
fn rpc_answer(is_event_stream: bool, body: &str) -> Result<Value, BoardError> {
    let unreadable = || BoardError::Unreadable("it is not a JSON-RPC answer".to_string());
    let answer: Value = if is_event_stream {
        body.lines()
            .filter_map(|line| line.strip_prefix(EVENT_DATA_PREFIX))
            .filter_map(|data| serde_json::from_str::<Value>(data.trim()).ok())
            .find(|message| message.get("result").is_some() || message.get("error").is_some())
            .ok_or_else(unreadable)?
    } else {
        serde_json::from_str(body).map_err(|_| unreadable())?
    };
    if let Some(error) = answer.get("error") {
        let message = error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("no reason given");
        return Err(BoardError::Refused(message.to_string()));
    }
    answer.get("result").cloned().ok_or_else(unreadable)
}

/// What a tool answered: its structured content, or the JSON in its first text.
fn tool_payload(result: &Value) -> Result<Value, BoardError> {
    let text = result
        .pointer("/content/0/text")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if result.get("isError").and_then(Value::as_bool) == Some(true) {
        return Err(BoardError::Refused(text.to_string()));
    }
    match result.get("structuredContent") {
        Some(content) if content.is_object() => Ok(content.clone()),
        _ => serde_json::from_str(text)
            .map_err(|_| BoardError::Unreadable("the tool did not answer in JSON".to_string())),
    }
}

impl TodoToolingBoard {
    pub fn new(url: &str, token: &str) -> Self {
        Self {
            url: url.trim().to_string(),
            authorization: authorization(token),
            http: reqwest::Client::new(),
            session: Mutex::new(None),
        }
    }

    /// The board the settings name, if both the address and the token are set.
    pub fn from_env() -> Option<Self> {
        let set = |name: &str| {
            std::env::var(name)
                .ok()
                .filter(|value| !value.trim().is_empty())
        };
        Some(Self::new(&set(URL_VAR)?, &set(TOKEN_VAR)?))
    }

    async fn post(
        &self,
        body: &Value,
        session: Option<&Session>,
    ) -> Result<reqwest::Response, BoardError> {
        let mut request = self
            .http
            .post(&self.url)
            .timeout(REQUEST_TIMEOUT)
            .header(AUTHORIZATION, &self.authorization)
            .header(ACCEPT, ACCEPTED_ANSWERS)
            .header(CONTENT_TYPE, "application/json")
            .json(body);
        if let Some(session) = session {
            request = request.header(PROTOCOL_HEADER, PROTOCOL_VERSION);
            if let Some(id) = &session.id {
                request = request.header(SESSION_HEADER, id);
            }
        }
        request
            .send()
            .await
            .map_err(|e| BoardError::Unreachable(e.to_string()))
    }

    async fn answer(response: reqwest::Response) -> Result<Value, BoardError> {
        let status = response.status();
        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            return Err(BoardError::Refused(
                "the token was not accepted".to_string(),
            ));
        }
        if !status.is_success() {
            return Err(BoardError::Refused(format!("it answered {status}")));
        }
        let is_event_stream = response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.starts_with(EVENT_STREAM));
        let body = response
            .text()
            .await
            .map_err(|e| BoardError::Unreachable(e.to_string()))?;
        rpc_answer(is_event_stream, &body)
    }

    /// Starts an MCP session as the protocol asks: `initialize`, then the
    /// `initialized` notice.
    async fn start_session(&self) -> Result<Session, BoardError> {
        let hello = json!({
            "jsonrpc": "2.0", "id": 0, "method": "initialize",
            "params": {
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": { "name": CLIENT_NAME, "version": env!("CARGO_PKG_VERSION") },
            },
        });
        let response = self.post(&hello, None).await?;
        let id = response
            .headers()
            .get(SESSION_HEADER)
            .and_then(|value| value.to_str().ok())
            .map(str::to_string);
        Self::answer(response).await?;
        let session = Session { id };
        let ready = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
        self.post(&ready, Some(&session)).await?;
        Ok(session)
    }

    async fn session(&self) -> Result<Session, BoardError> {
        let mut kept = self.session.lock().await;
        if kept.is_none() {
            *kept = Some(self.start_session().await?);
        }
        Ok(kept.clone().expect("a session was just started"))
    }

    async fn call_tool(&self, name: &str, arguments: Value) -> Result<Value, BoardError> {
        let call = json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": { "name": name, "arguments": arguments },
        });
        let mut response = self.post(&call, Some(&self.session().await?)).await?;
        // A server that has dropped the session says so with 404: start again, once.
        if response.status() == StatusCode::NOT_FOUND {
            *self.session.lock().await = None;
            response = self.post(&call, Some(&self.session().await?)).await?;
        }
        tool_payload(&Self::answer(response).await?)
    }
}

#[async_trait]
impl TaskBoard for TodoToolingBoard {
    async fn create(&self, card: &NewCard) -> Result<Card, BoardError> {
        card_from(&self.call_tool("capture", capture_arguments(card)).await?)
    }

    async fn card(&self, id: &str) -> Result<Card, BoardError> {
        card_from(&self.call_tool("get_task", json!({ "id": id })).await?)
    }

    async fn set_done(&self, id: &str, done: bool, note: Option<&str>) -> Result<Card, BoardError> {
        let mut arguments = json!({ "id": id, "completed": done });
        if let Some(note) = note {
            arguments["note"] = json!(note);
        }
        card_from(&self.call_tool("complete_task", arguments).await?)
    }
}
