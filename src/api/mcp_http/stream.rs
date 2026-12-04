// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! GET /mcp: the server-to-client SSE stream, with replay after reconnects.

use super::*;

/// GET handler for MCP endpoint
/// Opens an SSE stream for server-initiated messages with resumability support
pub async fn mcp_get_handler(
    req: HttpRequest,
    query: web::Query<McpQuery>,
    _state: web::Data<DashboardState>,
) -> Result<HttpResponse, ActixError> {
    let variant = query.variant.clone();
    info!(
        "MCP GET request received for SSE stream (variant: {})",
        variant
    );

    // Validate Origin header
    if !validate_origin(&req) {
        return Ok(HttpResponse::Forbidden().finish());
    }

    // Validate API key for authentication
    if let Err(error_response) = validate_api_key(&req) {
        return Ok(HttpResponse::Unauthorized()
            .insert_header(("WWW-Authenticate", "Bearer realm=\"MCP API\""))
            .json(error_response));
    }

    // Check Accept header - must request text/event-stream
    let accept_header = req
        .headers()
        .get(ACCEPT)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");

    if !accept_header.contains("text/event-stream") {
        return Ok(HttpResponse::MethodNotAllowed()
            .insert_header(("Allow", "POST"))
            .finish());
    }

    // Extract or create session ID
    let session_id = req
        .headers()
        .get("Mcp-Session-Id")
        .and_then(|h| h.to_str().ok())
        .map(|s| s.to_string())
        .unwrap_or_else(|| Uuid::new_v4().to_string());

    // Check for Last-Event-ID for connection resumption
    let last_event_id = req
        .headers()
        .get("Last-Event-ID")
        .and_then(|h| h.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok());

    info!(
        "Creating SSE stream for session: {} (last_event_id: {:?})",
        session_id, last_event_id
    );

    // Create channel for SSE messages
    let (sender, receiver) = mpsc::channel(100);

    // Check if this is a reconnection
    let mut missed_events = Vec::new();
    {
        let mut sessions = SSE_SESSIONS.write().await;

        if let Some(existing_session) = sessions.get_mut(&session_id) {
            // Resuming existing session
            info!("Resuming existing session: {}", session_id);
            existing_session.update_activity();

            // Get missed events if Last-Event-ID provided
            if let Some(last_id) = last_event_id {
                missed_events = existing_session.get_events_since(last_id);
                info!(
                    "Found {} missed events since ID {}",
                    missed_events.len(),
                    last_id
                );
            }

            // Update sender for new connection
            existing_session.sender = sender.clone();
        } else {
            // New session
            info!("Creating new session: {}", session_id);
            sessions.insert(
                session_id.clone(),
                SessionData::new(sender.clone(), variant.clone()),
            );
        }
    }

    // Send initial connection message
    let initial_msg = if last_event_id.is_some() {
        format!(": reconnected {}\n\n", session_id)
    } else {
        format!(": connected {}\n\n", session_id)
    };

    if let Err(e) = sender.send(initial_msg).await {
        error!("Failed to send initial SSE message: {}", e);
        return Ok(HttpResponse::InternalServerError().finish());
    }

    // Send missed events for reconnection
    for event in missed_events {
        if let Err(e) = sender.send(event).await {
            error!("Failed to send missed event: {}", e);
        }
    }

    // Create the SSE stream
    let stream = McpSseStream {
        receiver,
        heartbeat: IntervalStream::new(interval(Duration::from_secs(30))),
    };

    Ok(HttpResponse::Ok()
        .content_type("text/event-stream")
        .insert_header(("Cache-Control", "no-cache"))
        .insert_header(("X-Accel-Buffering", "no"))
        .insert_header(("Connection", "keep-alive"))
        .insert_header(("Mcp-Session-Id", session_id))
        .streaming(stream))
}
