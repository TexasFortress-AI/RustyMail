// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A stand-in for the owner's Morpheus consumer node (proxy-router v7), speaking the
//! JSON the real node sends: Go field names (`Id`, `Tags`, `EndsAt`) for models and
//! sessions, `sessionID` for an opened session, OpenAI JSON for a chat reply.

use actix_web::{web, App, HttpRequest, HttpResponse, HttpServer};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

pub const TEE_MODEL: &str = "0x1111111111111111111111111111111111111111111111111111111111111111";
pub const PLAIN_MODEL: &str = "0x2222222222222222222222222222222222222222222222222222222222222222";
pub const OPENED_SESSION: &str =
    "0x3333333333333333333333333333333333333333333333333333333333333333";

/// What the stub answers, and what it was asked.
#[derive(Clone)]
pub struct NodeState {
    pub version: Arc<Mutex<String>>,
    /// (Id, Tags) of every model on chain, in order.
    pub models: Arc<Mutex<Vec<(String, Vec<String>)>>>,
    /// The `ModelAgentId` and `EndsAt` the opened session reports.
    pub session_model: Arc<Mutex<String>>,
    pub session_ends_at: Arc<Mutex<u64>>,
    pub sessions_opened: Arc<Mutex<Vec<(String, Value)>>>,
    /// (session_id header, authorization header, body) of every chat request.
    pub chats: Arc<Mutex<Vec<(Option<String>, Option<String>, Value)>>>,
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

impl NodeState {
    fn new() -> Self {
        Self {
            version: Arc::new(Mutex::new("v7.0.0".to_string())),
            models: Arc::new(Mutex::new(vec![
                (PLAIN_MODEL.to_string(), vec!["llama".to_string()]),
                (
                    TEE_MODEL.to_string(),
                    vec!["llama".to_string(), "TEE".to_string()],
                ),
            ])),
            session_model: Arc::new(Mutex::new(TEE_MODEL.to_string())),
            session_ends_at: Arc::new(Mutex::new(now_secs() + 3600)),
            sessions_opened: Arc::new(Mutex::new(Vec::new())),
            chats: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

#[derive(Deserialize)]
struct Page {
    offset: Option<usize>,
    limit: Option<usize>,
}

fn header(req: &HttpRequest, name: &str) -> Option<String> {
    req.headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(String::from)
}

async fn config(st: web::Data<NodeState>) -> HttpResponse {
    let version = st.version.lock().unwrap().clone();
    HttpResponse::Ok().json(json!({"version": version, "commit": "test", "config": {}}))
}

async fn models(st: web::Data<NodeState>, page: web::Query<Page>) -> HttpResponse {
    let all = st.models.lock().unwrap().clone();
    let offset = page.offset.unwrap_or(0);
    let limit = page.limit.unwrap_or(all.len()).max(1);
    let listed: Vec<Value> = all
        .iter()
        .skip(offset)
        .take(limit)
        .map(|(id, tags)| json!({"Id": id, "Name": "m", "Tags": tags, "IsDeleted": false}))
        .collect();
    HttpResponse::Ok().json(json!({ "models": listed }))
}

async fn open_session(
    st: web::Data<NodeState>,
    path: web::Path<String>,
    body: web::Json<Value>,
) -> HttpResponse {
    st.sessions_opened
        .lock()
        .unwrap()
        .push((path.into_inner(), body.into_inner()));
    HttpResponse::Ok().json(json!({ "sessionID": OPENED_SESSION }))
}

async fn session(st: web::Data<NodeState>, path: web::Path<String>) -> HttpResponse {
    let model = st.session_model.lock().unwrap().clone();
    let ends_at = *st.session_ends_at.lock().unwrap();
    HttpResponse::Ok().json(json!({"session": {
        "Id": path.into_inner(), "ModelAgentId": model,
        "OpenedAt": now_secs(), "EndsAt": ends_at, "ClosedAt": 0
    }}))
}

async fn chat(st: web::Data<NodeState>, req: HttpRequest, body: web::Json<Value>) -> HttpResponse {
    st.chats.lock().unwrap().push((
        header(&req, "session_id"),
        header(&req, "authorization"),
        body.into_inner(),
    ));
    HttpResponse::Ok()
        .json(json!({"choices": [{"message": {"role": "assistant", "content": "attested reply"}}]}))
}

/// Starts the stub on a free loopback port; returns its base URL and state.
pub async fn spawn_stub_node() -> (String, NodeState) {
    let state = NodeState::new();
    let shared = state.clone();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = HttpServer::new(move || {
        App::new()
            .app_data(web::Data::new(shared.clone()))
            .route("/config", web::get().to(config))
            .route("/blockchain/models", web::get().to(models))
            .route(
                "/blockchain/models/{id}/session",
                web::post().to(open_session),
            )
            .route("/blockchain/sessions/{id}", web::get().to(session))
            .route("/v1/chat/completions", web::post().to(chat))
    })
    .listen(listener)
    .unwrap()
    .run();
    tokio::spawn(server);
    (format!("http://127.0.0.1:{port}"), state)
}
