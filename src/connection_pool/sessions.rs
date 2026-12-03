// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! ConnectionPool: statistics, session listings, shutdown and forced disconnects.

use super::*;

impl ConnectionPool {
    /// Shutdown the pool gracefully
    pub async fn shutdown(&self) {
        info!("Shutting down connection pool");
        *self.is_shutting_down.lock().await = true;

        // Clear all connections
        self.connections.clear();
        // ArrayQueue doesn't have clear(), but we can drain it
        while self.available.pop().is_some() {
            // Drain the queue
        }

        info!("Connection pool shutdown complete");
    }

    /// Get pool statistics
    pub async fn stats(&self) -> PoolStats {
        let total = self.connections.len();
        let active = self.current_active.load(Ordering::SeqCst);
        let available = self.available.len();

        PoolStats {
            available_connections: available,
            active_connections: active,
            total_connections: total,
            max_connections: self.config.max_connections,
            total_created: self.total_created.load(Ordering::SeqCst),
            total_acquired: self.total_acquired.load(Ordering::SeqCst),
            total_released: self.total_released.load(Ordering::SeqCst),
            acquire_timeouts: self.acquire_timeouts.load(Ordering::SeqCst),
            creation_failures: self.creation_failures.load(Ordering::SeqCst),
        }
    }

    /// Get detailed session information
    pub async fn get_sessions(&self) -> Vec<SessionInfo> {
        self.connections
            .iter()
            .map(|entry| {
                let (_, conn) = entry.pair();
                SessionInfo {
                    id: conn.id,
                    created_at: conn.created_at,
                    last_used: conn.last_used,
                    is_healthy: conn.is_healthy,
                    in_use: conn.in_use,
                }
            })
            .collect()
    }

    /// Forcefully disconnect a specific session
    pub async fn force_disconnect(&self, session_id: Uuid) -> bool {
        if let Some(mut conn_ref) = self.connections.get_mut(&session_id) {
            if conn_ref.in_use {
                conn_ref.mark_available();
                conn_ref.is_healthy = false;
                self.current_active.fetch_sub(1, Ordering::SeqCst);
                warn!("Force-disconnected session {}", session_id);
                return true;
            }
        }
        false
    }

    /// Clean up all disconnected or unhealthy sessions
    pub async fn cleanup_disconnected(&self) {
        let mut to_remove = Vec::new();

        // Collect unhealthy connections
        for entry in self.connections.iter() {
            let (id, conn) = entry.pair();
            if !conn.is_healthy && !conn.in_use {
                to_remove.push(*id);
            }
        }

        // Remove unhealthy connections with proper logout
        if !to_remove.is_empty() {
            info!(
                "Cleaning up {} unhealthy connections with logout",
                to_remove.len()
            );
            self.remove_connections_with_logout(to_remove);
        }
    }

    /// Check if a session is still valid
    pub async fn is_session_valid(&self, session_id: Uuid) -> bool {
        if let Some(conn_ref) = self.connections.get(&session_id) {
            conn_ref.is_healthy
                && !conn_ref.is_stale(self.liveness_window())
                && (conn_ref.in_use
                    || conn_ref.last_used.elapsed() < self.config.max_session_duration)
        } else {
            false
        }
    }
}

/// Statistics about the pool
#[derive(Debug, Clone)]
pub struct PoolStats {
    pub available_connections: usize,
    pub active_connections: usize,
    pub total_connections: usize,
    pub max_connections: usize,
    pub total_created: usize,
    pub total_acquired: usize,
    pub total_released: usize,
    pub acquire_timeouts: usize,
    pub creation_failures: usize,
}

/// Information about a session
#[derive(Debug, Clone)]
pub struct SessionInfo {
    pub id: Uuid,
    pub created_at: Instant,
    pub last_used: Instant,
    pub is_healthy: bool,
    pub in_use: bool,
}
