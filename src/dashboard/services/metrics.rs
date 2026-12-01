// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

use crate::dashboard::api::models::{DashboardStats, SystemHealth, SystemStatus};
use chrono::Utc;
use log::{debug, info, warn};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};
use tokio::sync::RwLock;

// Store for metrics data
#[derive(Debug)]
struct MetricsStore {
    active_imap_connections: usize, // Now tracks actual IMAP connections from pool
    cpu_usage: f32,
    memory_usage: f32,
    #[allow(dead_code)] // Keep for potential future uptime calculation
    start_time: Instant,
    last_updated: chrono::DateTime<Utc>,
    // Store timestamps of requests within the last minute (or other interval)
    request_timestamps: VecDeque<Instant>,
    // Store response times for requests within the last minute
    response_times_ms: VecDeque<u128>,
}

impl Default for MetricsStore {
    fn default() -> Self {
        Self {
            active_imap_connections: 0, // Now tracks actual IMAP connections from pool
            cpu_usage: 0.0,
            memory_usage: 0.0,
            start_time: Instant::now(),
            last_updated: Utc::now(),
            request_timestamps: VecDeque::with_capacity(1000), // Estimate capacity
            response_times_ms: VecDeque::with_capacity(1000),
        }
    }
}

pub struct MetricsService {
    metrics_store: Arc<RwLock<MetricsStore>>,
    #[allow(dead_code)] // May be used later for dynamic interval adjustment
    collection_interval: Duration,
}

impl MetricsService {
    // Static initialization function
    pub fn init() {
        debug!("Initializing metrics service");
        // In a real implementation, this would set up the service
        // and potentially store it in a global registry
    }

    pub fn new(collection_interval: Duration) -> Self {
        let metrics_store = Arc::new(RwLock::new(MetricsStore::default()));
        // Don't spawn task here, will be spawned from main.rs after state is created
        Self {
            metrics_store,
            collection_interval,
        }
    }

    async fn collect_metrics(
        sys: Option<&mut System>,
        store: Arc<RwLock<MetricsStore>>,
        connection_pool: Arc<crate::connection_pool::ConnectionPool>,
    ) {
        let mut store_guard = store.write().await;

        // System metrics, when this platform reports them
        if let Some(sys) = sys {
            sys.refresh_specifics(
                RefreshKind::nothing()
                    .with_cpu(CpuRefreshKind::everything())
                    .with_memory(MemoryRefreshKind::everything()),
            );
            store_guard.cpu_usage = sys.global_cpu_usage();
            store_guard.memory_usage =
                (sys.used_memory() as f32 / sys.total_memory() as f32) * 100.0;
        }

        // --- Get active IMAP connection count from connection pool ---
        let pool_stats = connection_pool.stats().await;
        store_guard.active_imap_connections = pool_stats.active_connections;
        debug!(
            "Collected IMAP connection pool stats: active={}, total={}, available={}",
            pool_stats.active_connections,
            pool_stats.total_connections,
            pool_stats.available_connections
        );
        // --- End connection count ---

        // TODO: Update request_rate_points (needs tracking mechanism)
        if store_guard.request_timestamps.len() >= 24 {
            store_guard.request_timestamps.pop_front();
        }
        store_guard.request_timestamps.push_back(Instant::now());

        store_guard.last_updated = Utc::now();
        debug!(
            "Collected metrics - CPU: {:.1}%, Mem: {:.1}%, Active IMAP Connections: {}",
            store_guard.cpu_usage, store_guard.memory_usage, store_guard.active_imap_connections
        );
    }

    pub async fn get_current_stats(&self) -> DashboardStats {
        // Read store data
        let store = self.metrics_store.read().await;

        // Calculate Requests Per Minute (RPM)
        let now = Instant::now();
        let cutoff = now.checked_sub(Duration::from_secs(60)).unwrap_or(now);
        let requests_in_last_minute = store
            .request_timestamps
            .iter()
            .filter(|ts| **ts >= cutoff)
            .count();
        let requests_per_minute = requests_in_last_minute as f64;

        // Calculate Average Response Time
        let total_response_time_ms: u128 = store.response_times_ms.iter().sum();
        let response_count = store.response_times_ms.len();
        let average_response_time_ms = if response_count > 0 {
            total_response_time_ms as f64 / response_count as f64
        } else {
            0.0
        };

        // Determine system health status
        let status = if store.cpu_usage > 90.0 || store.memory_usage > 90.0 {
            SystemStatus::Critical
        } else if store.cpu_usage > 70.0 || store.memory_usage > 70.0 {
            SystemStatus::Degraded
        } else {
            SystemStatus::Healthy
        };

        DashboardStats {
            active_dashboard_sse_clients: store.active_imap_connections, // Now tracks actual IMAP connections
            requests_per_minute,
            average_response_time_ms,
            system_health: SystemHealth {
                status,
                cpu_usage: store.cpu_usage,
                memory_usage: store.memory_usage,
            },
            last_updated: store.last_updated.to_rfc3339(),
        }
    }

    // Method to be called when a request starts
    pub async fn record_request_start(&self) {
        let mut store = self.metrics_store.write().await;
        let now = Instant::now();
        store.request_timestamps.push_back(now);
        // Prune old timestamps (e.g., older than 60 seconds)
        let cutoff = now - Duration::from_secs(60);
        while let Some(ts) = store.request_timestamps.front() {
            if *ts < cutoff {
                store.request_timestamps.pop_front();
            } else {
                break;
            }
        }
    }

    // Method to be called when a request finishes, with its duration
    pub async fn record_response_time(&self, duration: Duration) {
        let mut store = self.metrics_store.write().await;
        let now = Instant::now();
        let duration_ms = duration.as_millis();
        store.response_times_ms.push_back(duration_ms);
        // Prune old response times (e.g., older than 60 seconds)
        // We need a way to associate response times with timestamps or just keep a fixed window
        // For simplicity, let's prune based on count for now, keeping last N entries
        const MAX_RESPONSE_TIMES: usize = 1000;
        while store.response_times_ms.len() > MAX_RESPONSE_TIMES {
            store.response_times_ms.pop_front();
        }
        // Also prune request timestamps to avoid unbounded growth if response isn't recorded
        let cutoff = now - Duration::from_secs(60);
        while let Some(ts) = store.request_timestamps.front() {
            if *ts < cutoff {
                store.request_timestamps.pop_front();
            } else {
                break;
            }
        }
    }

    // Start background collection task with only the connection pool (breaks circular reference)
    pub fn start_background_collection(
        &self,
        connection_pool: Arc<crate::connection_pool::ConnectionPool>,
    ) {
        let metrics_store_clone = Arc::clone(&self.metrics_store);
        let collection_interval = self.collection_interval;

        tokio::spawn(async move {
            let mut interval = tokio::time::interval(collection_interval);
            let refresh_kind = RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::everything())
                .with_memory(MemoryRefreshKind::everything());
            let mut sys = System::new_with_specifics(refresh_kind)
                .map_err(|e| warn!("CPU and memory metrics unavailable: {}", e))
                .ok();

            loop {
                interval.tick().await;
                // Only pass the connection pool, not the entire DashboardState
                MetricsService::collect_metrics(
                    sys.as_mut(),
                    metrics_store_clone.clone(),
                    connection_pool.clone(),
                )
                .await;
            }
        });
        info!("Started background metrics collection task");
    }
}
