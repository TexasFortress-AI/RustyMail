// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! SseManager: the dashboard's event kinds, and the loops that relay the event bus and stats.

use super::*;

impl SseManager {
    // Broadcast a stats updated event
    pub async fn broadcast_stats_updated(&self) {
        let stats = self.metrics_service.get_current_stats().await;

        // Transform stats for SSE compatibility (add active_connections field expected by tests)
        let sse_stats = json!({
            "active_dashboard_sse_clients": stats.active_dashboard_sse_clients,
            "active_connections": stats.active_dashboard_sse_clients, // For test compatibility
            "requests_per_minute": stats.requests_per_minute,
            "average_response_time_ms": stats.average_response_time_ms,
            "system_health": stats.system_health,
            "last_updated": stats.last_updated,
        });

        let event = SseEvent::new(
            "stats_update".to_string(),
            serde_json::to_string(&sse_stats).unwrap_or_else(|e| {
                error!("Failed to serialize stats: {}", e);
                "{}".to_string()
            }),
        );

        self.broadcast(event).await;
    }

    // Broadcast a client connected event
    pub async fn broadcast_client_connected(&self, client_id: &str) {
        let data = json!({
            "client": {
                "id": client_id,
                "type": "SSE",
                "connectedAt": Utc::now().to_rfc3339(),
                "status": "Active",
            }
        });

        let event = SseEvent::new(
            "client_connected".to_string(),
            serde_json::to_string(&data).unwrap_or_else(|e| {
                error!("Failed to serialize client connected data: {}", e);
                "{}".to_string()
            }),
        );

        self.broadcast(event).await;
    }

    // Broadcast a client disconnected event
    pub async fn broadcast_client_disconnected(&self, client_id: &str) {
        let data = json!({
            "client": {
                "id": client_id,
                "disconnectedAt": Utc::now().to_rfc3339(),
            }
        });

        let event = SseEvent::new(
            "client_disconnected".to_string(),
            serde_json::to_string(&data).unwrap_or_else(|e| {
                error!("Failed to serialize client disconnected data: {}", e);
                "{}".to_string()
            }),
        );

        self.broadcast(event).await;
    }

    // Broadcast a system alert
    pub async fn broadcast_system_alert(&self, alert_type: &str, message: &str) {
        let data = json!({
            "type": alert_type,
            "message": message,
            "timestamp": Utc::now().to_rfc3339(),
        });

        let event = SseEvent::new(
            "system_alert".to_string(),
            serde_json::to_string(&data).unwrap_or_else(|e| {
                error!("Failed to serialize system alert data: {}", e);
                "{}".to_string()
            }),
        );

        self.broadcast(event).await;
    }

    // Start listening to the event bus and forward events to SSE clients
    pub async fn start_event_bus_listener(&self) {
        if let Some(event_bus) = &self.event_bus {
            let sse_manager = Arc::new(self.clone());
            let mut subscription = event_bus.subscribe().await;

            tokio::spawn(async move {
                info!("Started event bus listener for SSE broadcasting");

                while let Some(event) = subscription.recv().await {
                    // Convert DashboardEvent to SseEvent
                    let sse_event = match event {
                        DashboardEvent::MetricsUpdated { stats, timestamp } => {
                            // Transform stats for SSE compatibility (add active_connections field expected by tests)
                            let sse_stats = json!({
                                "active_dashboard_sse_clients": stats.active_dashboard_sse_clients,
                                "active_connections": stats.active_dashboard_sse_clients, // For test compatibility
                                "requests_per_minute": stats.requests_per_minute,
                                "average_response_time_ms": stats.average_response_time_ms,
                                "system_health": stats.system_health,
                                "last_updated": stats.last_updated,
                                "timestamp": timestamp.to_rfc3339(),
                            });
                            SseEvent::new(
                                "stats_update".to_string(),
                                serde_json::to_string(&sse_stats).unwrap_or_default(),
                            )
                        }
                        DashboardEvent::ClientConnected {
                            client_id,
                            client_type,
                            ip_address,
                            user_agent,
                            timestamp,
                        } => {
                            let data = json!({
                                "clientId": client_id,
                                "clientType": client_type,
                                "ipAddress": ip_address,
                                "userAgent": user_agent,
                                "timestamp": timestamp.to_rfc3339(),
                            });
                            SseEvent::new(
                                "client_connected".to_string(),
                                serde_json::to_string(&data).unwrap_or_default(),
                            )
                        }
                        DashboardEvent::ClientDisconnected {
                            client_id,
                            reason,
                            timestamp,
                        } => {
                            let data = json!({
                                "clientId": client_id,
                                "reason": reason,
                                "timestamp": timestamp.to_rfc3339(),
                            });
                            SseEvent::new(
                                "client_disconnected".to_string(),
                                serde_json::to_string(&data).unwrap_or_default(),
                            )
                        }
                        DashboardEvent::ConfigurationUpdated {
                            section,
                            changes,
                            timestamp,
                        } => {
                            let data = json!({
                                "section": section,
                                "changes": changes,
                                "timestamp": timestamp.to_rfc3339(),
                            });
                            SseEvent::new(
                                "configuration_updated".to_string(),
                                serde_json::to_string(&data).unwrap_or_default(),
                            )
                        }
                        DashboardEvent::SystemAlert {
                            level,
                            message,
                            details,
                            timestamp,
                        } => {
                            let data = json!({
                                "level": level,
                                "message": message,
                                "details": details,
                                "timestamp": timestamp.to_rfc3339(),
                            });
                            SseEvent::new(
                                "system_alert".to_string(),
                                serde_json::to_string(&data).unwrap_or_default(),
                            )
                        }
                        _ => {
                            // For other events, use a generic format
                            SseEvent::new(
                                "dashboard_event".to_string(),
                                serde_json::to_string(&event).unwrap_or_default(),
                            )
                        }
                    };

                    // Broadcast to all SSE clients
                    sse_manager.broadcast(sse_event).await;
                }

                warn!("Event bus listener stopped - subscription ended");
            });
        } else {
            warn!("Cannot start event bus listener - no event bus configured");
        }
    }

    // Start background task to broadcast stats periodically
    pub async fn start_stats_broadcast(&self, dashboard_state: web::Data<DashboardState>) {
        let sse_manager = Arc::new(self.clone());

        // Start background task to broadcast stats every 5 seconds
        tokio::spawn(async move {
            let mut interval = interval(Duration::from_secs(5));

            // Send initial stats immediately (without waiting for first tick)
            info!("Broadcasting initial stats to SSE clients");
            Self::broadcast_current_stats(&sse_manager, &dashboard_state).await;

            loop {
                interval.tick().await;
                Self::broadcast_current_stats(&sse_manager, &dashboard_state).await;
            }
        });

        info!("Started stats broadcast for SSE clients");
    }

    // Helper method to broadcast current stats
    async fn broadcast_current_stats(
        sse_manager: &Arc<SseManager>,
        dashboard_state: &web::Data<DashboardState>,
    ) {
        // Get current stats
        let stats = dashboard_state.metrics_service.get_current_stats().await;

        // Transform stats for SSE compatibility (add active_connections field expected by tests)
        let sse_stats = json!({
            "active_dashboard_sse_clients": stats.active_dashboard_sse_clients,
            "active_connections": stats.active_dashboard_sse_clients, // For test compatibility
            "requests_per_minute": stats.requests_per_minute,
            "average_response_time_ms": stats.average_response_time_ms,
            "system_health": stats.system_health,
            "last_updated": stats.last_updated,
        });

        // Serialize to JSON
        match serde_json::to_string(&sse_stats) {
            Ok(json) => {
                // Create event and broadcast
                let event = SseEvent::new("stats_update".to_string(), json);
                debug!(
                    "Broadcasting stats_update event to {} clients",
                    sse_manager.get_active_client_count().await
                );
                sse_manager.broadcast(event).await;
            }
            Err(e) => {
                warn!("Failed to serialize stats for SSE broadcast: {}", e);
            }
        }
    }
}
