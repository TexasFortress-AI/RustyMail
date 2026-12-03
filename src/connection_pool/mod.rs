// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use crossbeam::queue::ArrayQueue;
use dashmap::DashMap;
use log::{debug, error, info, warn};
use thiserror::Error;
use tokio::sync::{Mutex as TokioMutex, Semaphore};
use tokio::time::sleep;
use uuid::Uuid;

use crate::backoff::{BackoffPolicy, FailureBackoff};
use crate::imap::{AsyncImapSessionWrapper, ImapClient, ImapError};

mod checkout;
mod factory;
mod maintenance;
mod sessions;

pub use factory::*;
pub use sessions::*;

/// Errors that can occur during pool operations
#[derive(Debug, Error, Clone)]
pub enum PoolError {
    #[error("Connection pool exhausted")]
    PoolExhausted,
    #[error("Failed to create connection: {0}")]
    ConnectionFailed(String),
    #[error("Connection unhealthy")]
    Unhealthy,
    #[error("Pool is shutting down")]
    ShuttingDown,
}

/// Configuration for the connection pool
#[derive(Debug, Clone)]
pub struct PoolConfig {
    /// Minimum number of idle connections to keep warm. These are kept alive
    /// with NOOP health checks and are never recycled just for being idle.
    pub min_connections: usize,
    /// Maximum number of connections allowed
    pub max_connections: usize,
    /// Time before a *surplus* idle connection (one above `min_connections`)
    /// is closed. Also the minimum "proof of life" window: a connection that
    /// has neither been used nor passed a NOOP health check within
    /// `max(idle_timeout, 3 * health_check_interval)` is treated as stale.
    pub idle_timeout: Duration,
    /// Time between health checks
    pub health_check_interval: Duration,
    /// Maximum wait time for acquiring a connection
    pub acquire_timeout: Duration,
    /// Maximum duration a session can be active
    pub max_session_duration: Duration,
    /// Maximum number of concurrent connection creations allowed
    pub max_concurrent_creations: usize,
}

impl Default for PoolConfig {
    fn default() -> Self {
        Self {
            // Default 1: every extra warm connection is another IMAP session the
            // server has to hold open. Bursts grow the pool on demand.
            min_connections: std::env::var("POOL_MIN_CONNECTIONS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(1),
            max_connections: std::env::var("MAX_CONNECTIONS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(50),
            idle_timeout: Duration::from_secs(
                std::env::var("POOL_IDLE_TIMEOUT_SECONDS")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(60),
            ),
            health_check_interval: Duration::from_secs(
                std::env::var("POOL_HEALTH_CHECK_INTERVAL_SECONDS")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(30),
            ),
            acquire_timeout: Duration::from_secs(
                std::env::var("POOL_ACQUIRE_TIMEOUT_SECONDS")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(5),
            ),
            max_session_duration: Duration::from_secs(
                std::env::var("POOL_MAX_SESSION_DURATION_SECONDS")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(300),
            ),
            max_concurrent_creations: std::env::var("POOL_MAX_CONCURRENT_CREATIONS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(10),
        }
    }
}

/// A pooled connection with metadata
#[derive(Debug, Clone)]
struct PooledConnection {
    id: Uuid,
    client: Arc<ImapClient<AsyncImapSessionWrapper>>,
    created_at: Instant,
    last_used: Instant,
    /// Last time this connection passed a NOOP health check
    last_validated: Instant,
    is_healthy: bool,
    in_use: bool,
}

impl PooledConnection {
    fn new(client: Arc<ImapClient<AsyncImapSessionWrapper>>) -> Self {
        let now = Instant::now();
        Self {
            id: Uuid::new_v4(),
            client,
            created_at: now,
            last_used: now,
            last_validated: now,
            is_healthy: true,
            in_use: false,
        }
    }

    fn touch(&mut self) {
        self.last_used = Instant::now();
    }

    /// Idle (unused) for longer than `idle_timeout`. Only surplus connections
    /// above `min_connections` are closed for this reason.
    fn is_expired(&self, idle_timeout: Duration) -> bool {
        self.last_used.elapsed() > idle_timeout
    }

    /// Most recent evidence that the connection works: last use or last
    /// successful NOOP, whichever is newer.
    fn last_alive(&self) -> Instant {
        self.last_used.max(self.last_validated)
    }

    /// No use and no successful health check within `window`.
    fn is_stale(&self, window: Duration) -> bool {
        is_stale_at(self.last_used, self.last_validated, window, Instant::now())
    }

    fn mark_in_use(&mut self) {
        self.in_use = true;
        self.touch();
    }

    fn mark_available(&mut self) {
        self.in_use = false;
        self.touch();
    }
}

/// Session handle that ensures proper lifecycle management
pub struct SessionHandle {
    connection_id: Uuid,
    client: Arc<ImapClient<AsyncImapSessionWrapper>>,
    pool: Arc<ConnectionPool>,
}

impl SessionHandle {
    fn new(
        connection_id: Uuid,
        client: Arc<ImapClient<AsyncImapSessionWrapper>>,
        pool: Arc<ConnectionPool>,
    ) -> Self {
        Self {
            connection_id,
            client,
            pool,
        }
    }

    /// Get the underlying IMAP client
    pub fn client(&self) -> &Arc<ImapClient<AsyncImapSessionWrapper>> {
        &self.client
    }
}

impl Drop for SessionHandle {
    fn drop(&mut self) {
        // Return connection to pool when handle is dropped
        let pool = Arc::clone(&self.pool);
        let connection_id = self.connection_id;

        tokio::spawn(async move {
            pool.release_connection(connection_id).await;
        });
    }
}

/// Connection pool implementation using Arc<TokioMutex<>>
pub struct ConnectionPool {
    /// All connections (both available and in-use) - lock-free concurrent map
    connections: Arc<DashMap<Uuid, PooledConnection>>,
    /// Queue of available connection IDs - lock-free queue
    available: Arc<ArrayQueue<Uuid>>,
    /// Factory for creating new connections
    factory: Arc<dyn ConnectionFactory>,
    /// Pool configuration
    config: PoolConfig,
    /// Semaphore to limit total connections
    semaphore: Arc<Semaphore>,
    /// Semaphore to limit concurrent connection creation
    creation_semaphore: Arc<Semaphore>,
    /// Flag to indicate if pool is shutting down
    is_shutting_down: Arc<TokioMutex<bool>>,
    /// Statistics
    total_created: Arc<AtomicUsize>,
    total_acquired: Arc<AtomicUsize>,
    total_released: Arc<AtomicUsize>,
    current_active: Arc<AtomicUsize>,
    /// High-concurrency metrics
    acquire_timeouts: Arc<AtomicUsize>,
    creation_failures: Arc<AtomicUsize>,
}

impl ConnectionPool {
    /// Create a new connection pool
    pub fn new(factory: Arc<dyn ConnectionFactory>, config: PoolConfig) -> Arc<Self> {
        let semaphore = Arc::new(Semaphore::new(config.max_connections));
        let creation_semaphore = Arc::new(Semaphore::new(config.max_concurrent_creations));
        // Use max_connections as queue capacity - should be sufficient
        let available_queue = Arc::new(ArrayQueue::new(config.max_connections));

        let pool = Arc::new(Self {
            connections: Arc::new(DashMap::new()),
            available: available_queue,
            factory,
            config: config.clone(),
            semaphore,
            creation_semaphore,
            is_shutting_down: Arc::new(TokioMutex::new(false)),
            total_created: Arc::new(AtomicUsize::new(0)),
            total_acquired: Arc::new(AtomicUsize::new(0)),
            total_released: Arc::new(AtomicUsize::new(0)),
            current_active: Arc::new(AtomicUsize::new(0)),
            acquire_timeouts: Arc::new(AtomicUsize::new(0)),
            creation_failures: Arc::new(AtomicUsize::new(0)),
        });

        // Start background tasks
        let pool_clone = Arc::clone(&pool);
        tokio::spawn(async move {
            pool_clone.maintain_pool().await;
        });

        let pool_clone = Arc::clone(&pool);
        tokio::spawn(async move {
            pool_clone.health_check_loop().await;
        });

        // Pre-warm the pool with minimum connections
        let pool_clone = Arc::clone(&pool);
        tokio::spawn(async move {
            for _ in 0..pool_clone.config.min_connections {
                if let Err(e) = pool_clone.create_connection().await {
                    warn!("Failed to pre-warm connection: {}", e);
                }
            }
        });

        pool
    }

    /// How long an idle connection may go without use or a passing NOOP
    /// before it is considered stale and replaced.
    fn liveness_window(&self) -> Duration {
        self.config
            .idle_timeout
            .max(self.config.health_check_interval * 3)
    }
}

/// True if neither use nor a passing health check happened within `window`
/// before `now`.
fn is_stale_at(
    last_used: Instant,
    last_validated: Instant,
    window: Duration,
    now: Instant,
) -> bool {
    now.saturating_duration_since(last_used.max(last_validated)) > window
}

/// Pick which idle connections to close so that at least `min_connections`
/// remain. `candidates` are idle-expired connections as `(id, last_used)`;
/// `total` is the current connection count. Oldest-idle connections go first.
fn select_surplus_idle(
    mut candidates: Vec<(Uuid, Instant)>,
    total: usize,
    min_connections: usize,
) -> Vec<Uuid> {
    let surplus = total.saturating_sub(min_connections);
    candidates.sort_by_key(|(_, last_used)| *last_used);
    candidates
        .into_iter()
        .take(surplus)
        .map(|(id, _)| id)
        .collect()
}

#[cfg(test)]
mod tests;
