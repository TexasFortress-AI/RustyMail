// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The /api/dashboard/events endpoint: one SSE stream per dashboard client.

use super::*;

// SSE event handler endpoint
pub async fn sse_handler(
    state: web::Data<DashboardState>,
    sse_manager: web::Data<Arc<SseManager>>,
    req: HttpRequest,
) -> Sse<impl Stream<Item = Result<sse::Event, Infallible>>> {
    let (tx, rx) = mpsc::channel(100);
    let client_id = Uuid::new_v4().to_string();
    let _client_id_clone = client_id.clone(); // Clone for the welcome message

    // Register client with the client manager first to get the managed client ID
    let client_manager = Arc::clone(&state.client_manager);
    // Extract relevant info from request headers
    let user_agent = req
        .headers()
        .get(actix_web::http::header::USER_AGENT)
        .and_then(|h| h.to_str().ok())
        .map(String::from);
    let ip_address = req.peer_addr().map(|addr| addr.ip().to_string());

    let managed_client_id = client_manager
        .register_client(
            crate::dashboard::api::models::ClientType::Sse,
            ip_address,
            user_agent,
        )
        .await;

    // Check for Last-Event-ID header (browser reconnection)
    let last_event_id = req
        .headers()
        .get("Last-Event-ID")
        .and_then(|h| h.to_str().ok())
        .map(String::from);

    if let Some(ref last_id) = last_event_id {
        info!(
            "Client {} reconnecting with Last-Event-ID: {}",
            managed_client_id, last_id
        );
    }

    // Register client with SSE manager using the managed client ID
    sse_manager
        .register_client(managed_client_id.clone(), tx.clone())
        .await;

    // --- Send Welcome Message Immediately ---
    let welcome_event = SseEvent::new(
        "welcome".to_string(),
        format!(
            r#"{{"clientId":"{}","message":"Connected to RustyMail SSE","reconnect":{}}}"#,
            managed_client_id,
            last_event_id.is_some()
        ),
    );
    if tx.send(welcome_event).await.is_err() {
        warn!(
            "Failed to send initial welcome message to client {} in handler",
            managed_client_id
        );
        // If we can't send the first message, probably futile to continue
        // Consider returning an error response or empty stream here
    }
    // --- End Welcome Message ---

    // Replay missed events if reconnecting
    if last_event_id.is_some() {
        let replay_events = sse_manager
            .get_replay_events(last_event_id.as_deref(), &managed_client_id)
            .await;

        for replay_event in replay_events {
            if tx.send(replay_event).await.is_err() {
                warn!(
                    "Failed to send replay event to client {}",
                    managed_client_id
                );
                break;
            }
        }
    }

    // Convert the receiver to a stream
    let event_stream = ReceiverStream::new(rx).map(move |event: SseEvent| {
        // Create event using Data::new and event type, include ID for reconnection support
        let sse_event = sse::Event::Data(
            sse::Data::new(&*event.data)
                .event(&*event.event_type)
                .id(&*event.id),
        );
        Ok::<_, Infallible>(sse_event)
    });

    // Create a heartbeat stream
    let heartbeat_interval = IntervalStream::new(interval(Duration::from_secs(15))).map(|_| {
        // Create event comment
        let event = sse::Event::Comment("heartbeat".into());
        Ok::<_, Infallible>(event)
    });

    // Merge the event stream and heartbeat stream
    let stream = futures::stream::select(event_stream, heartbeat_interval);

    // Create a cleanup-aware stream that handles disconnection
    let managed_client_id_for_cleanup = managed_client_id.clone();
    let sse_manager_for_cleanup = Arc::clone(&sse_manager);
    let client_manager_for_cleanup = Arc::clone(&client_manager);

    let cleanup_stream = stream.chain(futures::stream::once(async move {
        // This runs when the stream ends (client disconnects)
        info!(
            "SSE client {} disconnected - performing cleanup",
            managed_client_id_for_cleanup
        );

        // Remove from SSE manager
        sse_manager_for_cleanup
            .remove_client(&managed_client_id_for_cleanup)
            .await;

        // Remove from client manager
        client_manager_for_cleanup
            .remove_client(&managed_client_id_for_cleanup)
            .await;

        info!(
            "Cleanup completed for disconnected SSE client {}",
            managed_client_id_for_cleanup
        );

        // Return a final event (this will never be sent since stream is ending)
        Ok::<_, Infallible>(sse::Event::Comment("cleanup".into()))
    }));

    // Return SSE streaming response with cleanup handling
    Sse::from_stream(cleanup_stream)
}
