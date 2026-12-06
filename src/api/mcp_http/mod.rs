// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

use actix_web::http::header::{ACCEPT, ORIGIN};
use actix_web::web::Bytes;
use actix_web::{web, Error as ActixError, HttpRequest, HttpResponse};
use futures::stream::Stream;
use futures::StreamExt;
use log::{debug, error, info, warn};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, RwLock};
use tokio::time::interval;
use tokio_stream::wrappers::IntervalStream;
use uuid::Uuid;

use crate::api::api_key::{check_api_key, ApiKeyCheck};
use crate::dashboard::services::DashboardState;

mod requests;
mod stream;

pub use requests::*;
pub use stream::*;

const SESSION_TIMEOUT: Duration = Duration::from_secs(600); // 10 minutes
const EVENT_HISTORY_SIZE: usize = 100;
const CLEANUP_INTERVAL: Duration = Duration::from_secs(60); // 1 minute

/// Query parameters for MCP endpoint
#[derive(Deserialize)]
pub struct McpQuery {
    #[serde(default = "default_variant")]
    variant: String,
}

fn default_variant() -> String {
    "standard".to_string()
}

/// Session data with event history for resumability
#[allow(dead_code)]
struct SessionData {
    sender: mpsc::Sender<String>,
    last_activity: Instant,
    event_history: VecDeque<(u64, String)>,
    next_event_id: u64,
    variant: String, // "standard" or "high-level"
}

impl SessionData {
    fn new(sender: mpsc::Sender<String>, variant: String) -> Self {
        Self {
            sender,
            last_activity: Instant::now(),
            event_history: VecDeque::with_capacity(EVENT_HISTORY_SIZE),
            next_event_id: 1,
            variant,
        }
    }

    fn update_activity(&mut self) {
        self.last_activity = Instant::now();
    }

    #[allow(dead_code)]
    fn is_expired(&self) -> bool {
        self.last_activity.elapsed() > SESSION_TIMEOUT
    }

    #[allow(dead_code)]
    async fn send_event(&mut self, data: String) -> Result<(), String> {
        let event_id = self.next_event_id;
        self.next_event_id += 1;

        // Format as SSE with event ID
        let message = format!("id: {}\ndata: {}\n\n", event_id, data);

        // Store in history
        self.event_history.push_back((event_id, data.clone()));
        if self.event_history.len() > EVENT_HISTORY_SIZE {
            self.event_history.pop_front();
        }

        self.sender.send(message).await.map_err(|e| e.to_string())?;

        self.update_activity();
        Ok(())
    }

    fn get_events_since(&self, last_event_id: u64) -> Vec<String> {
        self.event_history
            .iter()
            .filter(|(id, _)| *id > last_event_id)
            .map(|(id, data)| format!("id: {}\ndata: {}\n\n", id, data))
            .collect()
    }
}

// Global state to manage SSE connections and their message queues
lazy_static::lazy_static! {
    static ref SSE_SESSIONS: Arc<RwLock<HashMap<String, SessionData>>> =
        Arc::new(RwLock::new(HashMap::new()));
}

// Start background cleanup task
pub fn start_session_cleanup() {
    tokio::spawn(async {
        let mut cleanup_interval = interval(CLEANUP_INTERVAL);
        loop {
            cleanup_interval.tick().await;
            cleanup_expired_sessions().await;
        }
    });
}

async fn cleanup_expired_sessions() {
    let mut sessions = SSE_SESSIONS.write().await;
    let initial_count = sessions.len();

    sessions.retain(|session_id, session| {
        if session.is_expired() {
            info!("Cleaning up expired session: {}", session_id);
            false
        } else {
            true
        }
    });

    let removed = initial_count - sessions.len();
    if removed > 0 {
        info!("Cleaned up {} expired sessions", removed);
    }
}

/// SSE stream implementation for Streamable HTTP transport
struct McpSseStream {
    receiver: mpsc::Receiver<String>,
    heartbeat: IntervalStream,
}

impl Stream for McpSseStream {
    type Item = Result<Bytes, ActixError>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        // Check for messages first
        match self.receiver.poll_recv(cx) {
            Poll::Ready(Some(msg)) => {
                cx.waker().wake_by_ref();
                return Poll::Ready(Some(Ok(Bytes::from(msg))));
            }
            Poll::Ready(None) => {
                error!("MCP SSE receiver channel closed, terminating stream");
                return Poll::Ready(None);
            }
            Poll::Pending => {}
        }

        // Send heartbeat if no messages
        if let Poll::Ready(Some(_)) = self.heartbeat.poll_next_unpin(cx) {
            let heartbeat = ": heartbeat\n\n".to_string();
            cx.waker().wake_by_ref();
            return Poll::Ready(Some(Ok(Bytes::from(heartbeat))));
        }

        Poll::Pending
    }
}

/// Validate Origin header to prevent DNS rebinding and CSRF attacks
/// Uses exact origin matching from ALLOWED_ORIGINS environment variable
fn validate_origin(req: &HttpRequest) -> bool {
    // Get allowed origins from environment (same as CORS config)
    // Fallback uses DASHBOARD_PORT env var to avoid hardcoding port numbers
    let allowed_origins_str = std::env::var("ALLOWED_ORIGINS").unwrap_or_else(|_| {
        let port = std::env::var("DASHBOARD_PORT").unwrap_or_else(|_| "9439".to_string());
        format!("http://localhost:{},http://127.0.0.1:{}", port, port)
    });

    let allowed_origins: Vec<String> = allowed_origins_str
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    if let Some(origin) = req.headers().get(ORIGIN) {
        if let Ok(origin_str) = origin.to_str() {
            // Use exact string matching - not substring matching
            // This prevents attacks like "evil.localhost.com" bypassing validation
            if allowed_origins.iter().any(|allowed| allowed == origin_str) {
                return true;
            }
            warn!(
                "Rejected request from non-whitelisted origin: {}",
                origin_str
            );
            return false;
        }
    }
    // Allow requests without Origin header (e.g., from non-browser clients like CLI tools)
    // Browser-based requests always include Origin header, so this is safe
    true
}

/// Validate API key from request headers
/// Extracts key from X-Api-Key or Authorization: Bearer header
/// Returns Ok(()) if valid, Err with JSON-RPC error response if invalid
fn validate_api_key(req: &HttpRequest) -> Result<(), Value> {
    let (code, message) = match check_api_key(req.headers()) {
        ApiKeyCheck::Valid => {
            debug!("MCP API key validation successful");
            return Ok(());
        }
        ApiKeyCheck::NotConfigured => {
            warn!("MCP API key validation failed: RUSTYMAIL_API_KEY not configured");
            (-32001, "Server configuration error: API key not configured")
        }
        ApiKeyCheck::Invalid => {
            warn!("MCP API key validation failed: invalid key provided");
            (-32002, "Unauthorized: invalid API key")
        }
        ApiKeyCheck::Missing => {
            debug!("MCP API key validation failed: no key provided");
            (
                -32002,
                "Unauthorized: API key required. Provide via X-Api-Key header or Authorization: Bearer",
            )
        }
    };
    Err(json!({
        "jsonrpc": "2.0",
        "error": { "code": code, "message": message }
    }))
}

/// Configure MCP Streamable HTTP routes
pub fn configure_mcp_routes(cfg: &mut web::ServiceConfig) {
    info!("Configuring MCP Streamable HTTP transport routes");

    // Main MCP endpoint supporting both GET and POST
    cfg.service(
        web::resource("/mcp")
            .route(web::post().to(mcp_post_handler))
            .route(web::get().to(mcp_get_handler)),
    );

    // API versioned endpoint
    cfg.service(
        web::resource("/mcp/v1")
            .route(web::post().to(mcp_post_handler))
            .route(web::get().to(mcp_get_handler)),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn cleanup_removes_expired_sessions_and_keeps_active_ones() {
        let (tx_expired, _rx1) = mpsc::channel(4);
        let (tx_active, _rx2) = mpsc::channel(4);
        let expired_id = format!("test-expired-{}", Uuid::new_v4());
        let active_id = format!("test-active-{}", Uuid::new_v4());

        let mut expired = SessionData::new(tx_expired, "standard".to_string());
        expired.last_activity = Instant::now() - SESSION_TIMEOUT - Duration::from_secs(5);
        let active = SessionData::new(tx_active, "standard".to_string());

        {
            let mut sessions = SSE_SESSIONS.write().await;
            sessions.insert(expired_id.clone(), expired);
            sessions.insert(active_id.clone(), active);
        }

        cleanup_expired_sessions().await;

        let mut sessions = SSE_SESSIONS.write().await;
        assert!(
            !sessions.contains_key(&expired_id),
            "expired session must be removed by cleanup_expired_sessions"
        );
        assert!(
            sessions.contains_key(&active_id),
            "active session must be retained by cleanup_expired_sessions"
        );
        sessions.remove(&active_id);
    }

    #[tokio::test]
    async fn session_event_history_replays_only_missed_events() {
        let (tx, mut rx) = mpsc::channel(8);
        let mut session = SessionData::new(tx, "standard".to_string());
        session.send_event("first".to_string()).await.unwrap();
        session.send_event("second".to_string()).await.unwrap();
        session.send_event("third".to_string()).await.unwrap();
        assert!(rx.try_recv().is_ok());

        let missed = session.get_events_since(1);
        assert_eq!(missed.len(), 2);
        assert_eq!(missed[0], "id: 2\ndata: second\n\n");
        assert_eq!(missed[1], "id: 3\ndata: third\n\n");
    }
}
