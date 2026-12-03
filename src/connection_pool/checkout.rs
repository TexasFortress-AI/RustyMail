// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! ConnectionPool: opening connections, handing them out and taking them back.

use super::*;

impl ConnectionPool {
    /// Create a new connection and add to pool
    pub(super) async fn create_connection(&self) -> Result<Uuid, PoolError> {
        // Check connection limit semaphore
        let _permit = self
            .semaphore
            .acquire()
            .await
            .map_err(|_| PoolError::PoolExhausted)?;

        // Check creation rate limit semaphore
        let _creation_permit = self
            .creation_semaphore
            .acquire()
            .await
            .map_err(|_| PoolError::PoolExhausted)?;

        // Create new connection
        let client = match self.factory.create().await {
            Ok(client) => client,
            Err(e) => {
                self.creation_failures.fetch_add(1, Ordering::SeqCst);
                return Err(PoolError::ConnectionFailed(e.to_string()));
            }
        };

        let conn = PooledConnection::new(client);
        let conn_id = conn.id;

        // Add to connections map (lock-free)
        self.connections.insert(conn_id, conn);

        // Add to available queue (lock-free)
        if self.available.push(conn_id).is_err() {
            // Queue is full - this shouldn't happen with proper sizing
            warn!("Available queue full when creating connection {}", conn_id);
            self.connections.remove(&conn_id);
            return Err(PoolError::PoolExhausted);
        }

        self.total_created.fetch_add(1, Ordering::SeqCst);
        debug!(
            "Created new connection {} (total: {})",
            conn_id,
            self.connections.len()
        );

        Ok(conn_id)
    }

    /// Remove a connection from the pool with proper cleanup (logout).
    /// Logout closes the server-side IMAP session cleanly; the client's read
    /// buffers are freed when the last `Arc` to the client is dropped.
    pub(super) async fn remove_connection_with_logout(&self, conn_id: &Uuid) {
        if let Some((_, conn)) = self.connections.remove(conn_id) {
            // Log out so the server closes the session cleanly
            if let Err(e) = conn.client.logout().await {
                debug!("Logout failed for connection {} during cleanup (may already be disconnected): {}", conn_id, e);
            } else {
                debug!(
                    "Successfully logged out connection {} during cleanup",
                    conn_id
                );
            }
        }
    }

    /// Remove multiple connections with proper cleanup (spawns tasks for parallel logout)
    pub(super) fn remove_connections_with_logout(&self, conn_ids: Vec<Uuid>) {
        for conn_id in conn_ids {
            if let Some((_, conn)) = self.connections.remove(&conn_id) {
                // Spawn logout task to avoid blocking the maintenance loop
                tokio::spawn(async move {
                    if let Err(e) = conn.client.logout().await {
                        debug!(
                            "Logout failed for connection {} during cleanup: {}",
                            conn_id, e
                        );
                    } else {
                        debug!(
                            "Successfully logged out connection {} during cleanup",
                            conn_id
                        );
                    }
                    // Connection (and its read buffer) is dropped here
                });
            }
        }
    }

    /// Acquire a session handle from the pool (optimized for high concurrency)
    pub async fn acquire(self: Arc<Self>) -> Result<SessionHandle, PoolError> {
        use tokio::time::{timeout, Instant};

        let start_time = Instant::now();

        // Check if shutting down
        if *self.is_shutting_down.lock().await {
            return Err(PoolError::ShuttingDown);
        }

        // Fast path: try to get an available connection (lock-free)
        if let Some(conn_id) = self.available.pop() {
            if let Some(mut conn_ref) = self.connections.get_mut(&conn_id) {
                // Check if connection is still valid
                if !conn_ref.is_stale(self.liveness_window()) && conn_ref.is_healthy {
                    conn_ref.mark_in_use();
                    let client = conn_ref.client.clone();
                    drop(conn_ref); // Release the reference early

                    self.total_acquired.fetch_add(1, Ordering::SeqCst);
                    self.current_active.fetch_add(1, Ordering::SeqCst);

                    debug!("Acquired connection {} from pool (fast path)", conn_id);
                    return Ok(SessionHandle::new(conn_id, client, Arc::clone(&self)));
                } else {
                    // Remove stale/unhealthy connection with logout (non-blocking)
                    if let Some((_, conn)) = self.connections.remove(&conn_id) {
                        debug!(
                            "Removed stale/unhealthy connection {}, spawning logout task",
                            conn_id
                        );
                        tokio::spawn(async move {
                            if let Err(e) = conn.client.logout().await {
                                debug!("Logout failed for expired connection {}: {}", conn_id, e);
                            }
                        });
                    }
                }
            }
        }

        // Slow path: need to create a new connection or wait
        let total = self.connections.len();
        if total < self.config.max_connections {
            // Try to create a new connection with timeout
            match timeout(self.config.acquire_timeout, self.create_connection()).await {
                Ok(Ok(new_conn_id)) => {
                    // Immediately try to acquire the newly created connection
                    if let Some(mut conn_ref) = self.connections.get_mut(&new_conn_id) {
                        conn_ref.mark_in_use();
                        let client = conn_ref.client.clone();
                        drop(conn_ref);

                        self.total_acquired.fetch_add(1, Ordering::SeqCst);
                        self.current_active.fetch_add(1, Ordering::SeqCst);

                        debug!(
                            "Acquired newly created connection {} (slow path)",
                            new_conn_id
                        );
                        return Ok(SessionHandle::new(new_conn_id, client, Arc::clone(&self)));
                    }
                }
                Ok(Err(e)) => {
                    debug!("Failed to create new connection: {}", e);
                    return Err(e);
                }
                Err(_) => {
                    // Timeout
                    self.acquire_timeouts.fetch_add(1, Ordering::SeqCst);
                    warn!(
                        "Connection acquisition timed out after {:?}",
                        start_time.elapsed()
                    );
                    return Err(PoolError::PoolExhausted);
                }
            }
        }

        // Pool is at capacity
        warn!(
            "Connection pool exhausted (total: {}, active: {})",
            self.connections.len(),
            self.current_active.load(Ordering::SeqCst)
        );
        self.acquire_timeouts.fetch_add(1, Ordering::SeqCst);
        Err(PoolError::PoolExhausted)
    }

    /// Release a connection back to the pool (optimized for high concurrency)
    pub(super) async fn release_connection(&self, connection_id: Uuid) {
        if let Some(mut conn_ref) = self.connections.get_mut(&connection_id) {
            conn_ref.mark_available();
            drop(conn_ref); // Release the reference

            // Add back to available queue (lock-free)
            if self.available.push(connection_id).is_err() {
                // Queue is full - this shouldn't happen in normal operation
                warn!(
                    "Available queue full when releasing connection {}",
                    connection_id
                );
            }

            self.total_released.fetch_add(1, Ordering::SeqCst);
            self.current_active.fetch_sub(1, Ordering::SeqCst);

            debug!("Released connection {} back to pool", connection_id);
        } else {
            warn!("Attempted to release unknown connection {}", connection_id);
        }
    }
}
