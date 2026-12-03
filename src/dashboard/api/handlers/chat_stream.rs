// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Streaming chatbot replies over server-sent events.

use super::*;

// Handler for streaming chatbot responses via SSE
pub async fn stream_chatbot(
    state: web::Data<DashboardState>,
    req: web::Json<ChatbotQuery>,
) -> Result<Sse<impl futures_util::Stream<Item = Result<sse::Event, Infallible>>>, ApiError> {
    // The query text can quote email, so only its length is logged.
    debug!(
        "Handling POST /api/dashboard/chatbot/stream ({} chars)",
        req.query.len()
    );

    let (tx, rx) = mpsc::channel(100);
    let ai_service = state.ai_service.clone();
    let query = req.into_inner();

    // Spawn task to process query and stream response
    tokio::spawn(async move {
        // First send a "start" event
        let start_event = sse::Data::new(serde_json::json!({
            "type": "start",
            "conversation_id": query.conversation_id.clone().unwrap_or_else(|| uuid::Uuid::new_v4().to_string())
        }).to_string())
            .event("chatbot");

        if tx.send(Ok(sse::Event::Data(start_event))).await.is_err() {
            return;
        }

        // Process the query
        match ai_service.process_query(query).await {
            Ok(response) => {
                // For now, send the full response at once
                // TODO: Implement actual token-by-token streaming when provider supports it
                let content_event = sse::Data::new(
                    serde_json::json!({
                        "type": "content",
                        "text": response.text,
                        "conversation_id": response.conversation_id,
                        "email_data": response.email_data,
                        "followup_suggestions": response.followup_suggestions,
                        "pending_actions": response.pending_actions
                    })
                    .to_string(),
                )
                .event("chatbot");

                let _ = tx.send(Ok(sse::Event::Data(content_event))).await;

                // Send completion event
                let complete_event = sse::Data::new(
                    serde_json::json!({
                        "type": "complete"
                    })
                    .to_string(),
                )
                .event("chatbot");

                let _ = tx.send(Ok(sse::Event::Data(complete_event))).await;
            }
            Err(e) => {
                // Send error event
                let error_event = sse::Data::new(
                    serde_json::json!({
                        "type": "error",
                        "error": format!("AI service error: {}", e)
                    })
                    .to_string(),
                )
                .event("chatbot");

                let _ = tx.send(Ok(sse::Event::Data(error_event))).await;
            }
        }
    });

    // Convert receiver to stream
    let stream = ReceiverStream::new(rx);

    Ok(Sse::from_stream(stream))
}
