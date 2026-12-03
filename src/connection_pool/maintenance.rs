// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! ConnectionPool: the background loops that keep the pool warm, healthy and trimmed.

use super::*;

impl ConnectionPool {
    /// Maintain minimum pool size and clean up expired sessions
    pub(super) async fn maintain_pool(self: Arc<Self>) {
        let mut creation_backoff = FailureBackoff::new(BackoffPolicy::from_env());
        loop {
            if *self.is_shutting_down.lock().await {
                break;
            }

            let total_connections = self.connections.len();
            let _active = self.current_active.load(Ordering::SeqCst);

            if total_connections < self.config.min_connections
                && creation_backoff.is_due(Instant::now())
            {
                let needed = self.config.min_connections - total_connections;
                debug!("Pool below minimum, creating {} connections", needed);

                for _ in 0..needed {
                    match self.create_connection().await {
                        Ok(_) => creation_backoff.record_success(),
                        Err(e) => {
                            warn!("Failed to maintain minimum pool size: {}", e);
                            creation_backoff.record_failure(Instant::now());
                            break;
                        }
                    }
                }
            }

            // Clean up expired and stuck connections
            let mut expired_ids = Vec::new();
            let mut stuck_ids = Vec::new();

            // Idle connections are only closed when they are surplus (above
            // min_connections) or stale (no use and no passing NOOP recently).
            // Healthy warm connections are kept: closing and reopening them was
            // creating thousands of IMAP sessions per day.
            let liveness_window = self.liveness_window();
            let mut idle_candidates = Vec::new();
            for entry in self.connections.iter() {
                let (id, conn) = entry.pair();
                if conn.in_use {
                    // Detect stuck in-use connections
                    if conn.last_used.elapsed() > self.config.max_session_duration {
                        stuck_ids.push(*id);
                        warn!(
                            "Detected stuck connection {} (in use for > {:?})",
                            id, self.config.max_session_duration
                        );
                    }
                } else if conn.is_stale(liveness_window) {
                    expired_ids.push(*id);
                } else if conn.is_expired(self.config.idle_timeout) {
                    idle_candidates.push((*id, conn.last_used));
                }
            }
            let remaining = self.connections.len().saturating_sub(expired_ids.len());
            expired_ids.extend(select_surplus_idle(
                idle_candidates,
                remaining,
                self.config.min_connections,
            ));

            // Clean up expired connections with proper logout
            if !expired_ids.is_empty() {
                debug!(
                    "Cleaning up {} expired connections with logout",
                    expired_ids.len()
                );
                self.remove_connections_with_logout(expired_ids);
            }

            // Periodically rebuild the available queue to remove stale IDs
            // This prevents unbounded queue growth from accumulating stale UUIDs
            let valid_ids: Vec<Uuid> = self
                .connections
                .iter()
                .filter(|entry| {
                    let (_, conn) = entry.pair();
                    !conn.in_use && conn.is_healthy && !conn.is_stale(liveness_window)
                })
                .map(|entry| *entry.key())
                .collect();

            // Drain the old queue
            while self.available.pop().is_some() {
                // Drain all stale IDs
            }

            // Rebuild with only valid IDs
            for id in valid_ids {
                if self.available.push(id).is_err() {
                    warn!("Queue full during rebuild, skipping connection {}", id);
                }
            }
            debug!(
                "Rebuilt available queue with {} valid connections",
                self.available.len()
            );

            // Force-release stuck connections
            for id in stuck_ids {
                if let Some(mut conn_ref) = self.connections.get_mut(&id) {
                    if conn_ref.in_use {
                        // Force release
                        conn_ref.mark_available();
                        conn_ref.is_healthy = false; // Mark as unhealthy for reconnection
                        self.current_active.fetch_sub(1, Ordering::SeqCst);
                        warn!("Force-released stuck connection {}", id);
                    }
                }
            }

            sleep(Duration::from_secs(10)).await;
        }
    }

    /// Periodic health checking of connections
    pub(super) async fn health_check_loop(self: Arc<Self>) {
        loop {
            if *self.is_shutting_down.lock().await {
                break;
            }

            sleep(self.config.health_check_interval).await;

            let mut to_check = Vec::new();
            // Re-check anything idle that hasn't shown signs of life for about
            // half an interval (so each idle connection is NOOP'd once per loop).
            let recheck_after = self.config.health_check_interval / 2;
            for entry in self.connections.iter() {
                let (id, conn) = entry.pair();
                if !conn.in_use && conn.last_alive().elapsed() > recheck_after {
                    to_check.push((*id, conn.client.clone()));
                }
            }

            let mut unhealthy_ids = Vec::new();
            let mut to_reconnect = Vec::new();

            // Perform actual health checks
            for (id, client) in to_check {
                if !self.factory.validate(&client).await {
                    unhealthy_ids.push(id);
                    to_reconnect.push(id);
                    warn!("Connection {} failed health check", id);
                } else {
                    // Passing NOOP counts as proof of life, so the connection
                    // is kept instead of being recycled as "idle".
                    if let Some(mut conn_ref) = self.connections.get_mut(&id) {
                        conn_ref.last_validated = Instant::now();
                    }
                    debug!("Connection {} passed health check", id);
                }
            }

            // Mark connections as unhealthy (lock-free operations)
            for id in &unhealthy_ids {
                if let Some(mut conn_ref) = self.connections.get_mut(id) {
                    conn_ref.is_healthy = false;
                }
            }

            // Attempt to reconnect unhealthy connections
            for id in to_reconnect {
                tokio::spawn({
                    let pool = Arc::clone(&self);
                    async move {
                        pool.reconnect(id).await;
                    }
                });
            }
        }
    }

    /// Attempt to reconnect a failed connection
    async fn reconnect(&self, connection_id: Uuid) {
        info!("Attempting to reconnect connection {}", connection_id);

        // Check if connection is in use before attempting reconnect
        if let Some(conn_ref) = self.connections.get(&connection_id) {
            if conn_ref.in_use {
                warn!("Cannot reconnect in-use connection {}", connection_id);
                return;
            }
        }

        // Remove the old connection with proper logout
        self.remove_connection_with_logout(&connection_id).await;

        // Try to create a new connection
        let max_retries = 3;
        for attempt in 1..=max_retries {
            match self.factory.create().await {
                Ok(new_client) => {
                    let mut new_conn = PooledConnection::new(new_client);
                    new_conn.id = connection_id; // Reuse the same ID for tracking

                    // Add the new connection
                    self.connections.insert(connection_id, new_conn);

                    // Add to available queue (note: ArrayQueue doesn't have retain,
                    // but stale IDs will be filtered out during acquisition)
                    if self.available.push(connection_id).is_err() {
                        warn!(
                            "Available queue full during reconnect for connection {}",
                            connection_id
                        );
                    }

                    info!(
                        "Successfully reconnected connection {} on attempt {}",
                        connection_id, attempt
                    );
                    return;
                }
                Err(e) => {
                    warn!(
                        "Reconnection attempt {} failed for connection {}: {}",
                        attempt, connection_id, e
                    );
                    if attempt < max_retries {
                        sleep(Duration::from_secs(2u64.pow(attempt))).await;
                    }
                }
            }
        }

        error!(
            "Failed to reconnect connection {} after {} attempts",
            connection_id, max_retries
        );
    }
}
