// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! SseManager: keeping recent events for replay, and delivering events to clients.

use super::*;

impl SseManager {
    // Store an event for potential replay
    async fn store_event(&self, event: &SseEvent, delivered_to: HashSet<String>) {
        let mut store = self.event_store.write().await;

        // Remove old events if we exceed the limit
        while store.len() >= MAX_STORED_EVENTS {
            store.pop_front();
        }

        // Also remove events older than the replay window
        let cutoff_time = chrono::Utc::now() - chrono::Duration::seconds(EVENT_REPLAY_WINDOW);
        while let Some(front) = store.front() {
            if front.event.timestamp < cutoff_time {
                store.pop_front();
            } else {
                break;
            }
        }

        // Add the new event
        store.push_back(StoredEvent {
            event: event.clone(),
            delivered_to,
        });

        debug!(
            "Stored event {} for replay, store size: {}",
            event.id,
            store.len()
        );
    }

    // Get events for replay based on Last-Event-ID
    pub async fn get_replay_events(
        &self,
        last_event_id: Option<&str>,
        client_id: &str,
    ) -> Vec<SseEvent> {
        let store = self.event_store.read().await;
        let clients = self.clients.read().await;

        // Get client's subscriptions for filtering
        let subscriptions = clients
            .get(client_id)
            .map(|c| c.subscriptions.clone())
            .unwrap_or_else(|| {
                // Default subscriptions if client not found
                let mut subs = HashSet::new();
                subs.insert(EventType::StatsUpdate);
                subs.insert(EventType::ClientConnected);
                subs.insert(EventType::ClientDisconnected);
                subs.insert(EventType::SystemAlert);
                subs.insert(EventType::ConfigurationUpdated);
                subs.insert(EventType::DashboardEvent);
                subs
            });

        let mut replay_events = Vec::new();
        let mut found_last_event = last_event_id.is_none(); // If no last_event_id, replay all recent events

        for stored_event in store.iter() {
            // Skip until we find the last event ID
            if !found_last_event {
                if Some(stored_event.event.id.as_str()) == last_event_id {
                    found_last_event = true;
                }
                continue; // Skip this event and all before it
            }

            // Check if this event type should be sent to this client
            if let Some(event_type) = EventType::from_string(&stored_event.event.event_type) {
                if subscriptions.contains(&event_type) {
                    // Don't resend events the client already received
                    if !stored_event.delivered_to.contains(client_id) {
                        replay_events.push(stored_event.event.clone());
                    }
                }
            }
        }

        info!(
            "Replaying {} events for reconnected client {}",
            replay_events.len(),
            client_id
        );
        replay_events
    }

    // Broadcast an event to all connected clients with filtering
    pub async fn broadcast(&self, event: SseEvent) {
        let clients = self.clients.read().await;

        // Parse event type for filtering
        let event_type = EventType::from_string(&event.event_type);

        // Track which clients receive this event
        let mut delivered_to = HashSet::new();

        for (client_id, client) in clients.iter() {
            // Check if client is subscribed to this event type
            let should_send = match &event_type {
                Some(et) => client.is_subscribed_to(et),
                None => {
                    // Unknown event type - send to all clients (backward compatibility)
                    warn!(
                        "Unknown event type '{}', sending to all clients",
                        event.event_type
                    );
                    true
                }
            };

            if should_send {
                if client.sender.send(event.clone()).await.is_err() {
                    debug!("Failed to send event to client {}", client_id);
                    // We'll handle client removal on the next heartbeat
                } else {
                    delivered_to.insert(client_id.clone());
                }
            } else {
                debug!(
                    "Filtered out event '{}' for client {} (not subscribed)",
                    event.event_type, client_id
                );
            }
        }

        // Store event for potential replay (but not welcome events)
        if event.event_type != "welcome" {
            self.store_event(&event, delivered_to).await;
        }
    }

    // Broadcast an event to a specific client (bypasses subscription filtering)
    pub async fn send_to_client(&self, client_id: &str, event: SseEvent) -> bool {
        let clients = self.clients.read().await;
        if let Some(client) = clients.get(client_id) {
            match client.sender.send(event.clone()).await {
                Ok(_) => {
                    debug!("Sent event '{}' to client {}", event.event_type, client_id);
                    true
                }
                Err(_) => {
                    debug!("Failed to send event to client {}", client_id);
                    false
                }
            }
        } else {
            warn!("Tried to send event to non-existent client: {}", client_id);
            false
        }
    }
}
