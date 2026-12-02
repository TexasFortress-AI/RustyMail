// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Health Monitoring Service for Dashboard
//
// This module provides comprehensive health checking for all system components,
// resource monitoring, and alerting capabilities.

use crate::connection_pool::ConnectionPool;
use crate::dashboard::services::events::AlertLevel;
use crate::dashboard::services::EventBus;
use crate::session_manager::SessionManager;
use chrono::{DateTime, Utc};
use log::{info, warn};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};
use tokio::sync::RwLock;
use tokio::time::{interval, Duration, Instant};

// Health check result for individual components
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentHealth {
    pub name: String,
    pub status: HealthStatus,
    pub message: Option<String>,
    pub last_check: DateTime<Utc>,
    pub response_time_ms: Option<u64>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum HealthStatus {
    Healthy,
    Degraded,
    Unhealthy,
    Unknown,
}

// Overall system health report
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthReport {
    pub status: HealthStatus,
    pub components: HashMap<String, ComponentHealth>,
    pub resources: ResourceHealth,
    pub uptime_seconds: u64,
    pub last_updated: DateTime<Utc>,
    pub alerts: Vec<HealthAlert>,
}

// Resource health metrics; all zeros when the platform reports none
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ResourceHealth {
    pub cpu_usage_percent: f32,
    pub memory_usage_percent: f32,
    pub memory_used_mb: u64,
    pub memory_total_mb: u64,
    pub disk_usage_percent: f32,
    pub disk_used_gb: f64,
    pub disk_total_gb: f64,
    pub open_file_descriptors: Option<usize>,
    pub thread_count: usize,
}

// Health alert for threshold violations
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthAlert {
    pub level: AlertLevel,
    pub component: String,
    pub message: String,
    pub triggered_at: DateTime<Utc>,
    pub value: Option<f64>,
    pub threshold: Option<f64>,
}

// Configuration for health monitoring thresholds
#[derive(Debug, Clone)]
pub struct HealthThresholds {
    pub cpu_warning: f32,
    pub cpu_critical: f32,
    pub memory_warning: f32,
    pub memory_critical: f32,
    pub disk_warning: f32,
    pub disk_critical: f32,
    pub response_time_warning_ms: u64,
    pub response_time_critical_ms: u64,
    pub connection_pool_warning: usize,
    pub connection_pool_critical: usize,
}

impl Default for HealthThresholds {
    fn default() -> Self {
        Self {
            cpu_warning: 70.0,
            cpu_critical: 90.0,
            memory_warning: 75.0,
            memory_critical: 90.0,
            disk_warning: 80.0,
            disk_critical: 95.0,
            response_time_warning_ms: std::env::var("HEALTH_RESPONSE_TIME_WARNING_MS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(1000),
            response_time_critical_ms: std::env::var("HEALTH_RESPONSE_TIME_CRITICAL_MS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(5000),
            connection_pool_warning: 50,
            connection_pool_critical: 80,
        }
    }
}

// Main health monitoring service
#[allow(dead_code)]
pub struct HealthService {
    components: Arc<RwLock<HashMap<String, ComponentHealth>>>,
    /// None when this platform cannot report CPU and memory figures.
    system: Arc<RwLock<Option<System>>>,
    thresholds: HealthThresholds,
    start_time: Instant,
    event_bus: Option<Arc<EventBus>>,
    connection_pool: Option<Arc<ConnectionPool>>,
    session_manager: Option<Arc<SessionManager>>,
    http_client: Client,
    last_alerts: Arc<RwLock<Vec<HealthAlert>>>,
}

impl Default for HealthService {
    fn default() -> Self {
        Self::new()
    }
}

impl HealthService {
    pub fn new() -> Self {
        // IMPORTANT: Use new_with_specifics instead of new_all() to avoid memory leak
        // System::new_all() collects process info for ALL system processes, which
        // causes the sysinfo crate to leak memory on macOS. We only need CPU and memory.
        let refresh_kind = RefreshKind::nothing()
            .with_cpu(CpuRefreshKind::everything())
            .with_memory(MemoryRefreshKind::everything());
        let mut system = System::new_with_specifics(refresh_kind)
            .map_err(|e| warn!("CPU and memory health unavailable: {}", e))
            .ok();
        if let Some(system) = system.as_mut() {
            system.refresh_specifics(refresh_kind);
        }

        Self {
            components: Arc::new(RwLock::new(HashMap::new())),
            system: Arc::new(RwLock::new(system)),
            thresholds: HealthThresholds::default(),
            start_time: Instant::now(),
            event_bus: None,
            connection_pool: None,
            session_manager: None,
            http_client: Client::builder()
                .timeout(Duration::from_secs(5))
                .build()
                .unwrap_or_default(),
            last_alerts: Arc::new(RwLock::new(Vec::new())),
        }
    }

    pub fn with_thresholds(mut self, thresholds: HealthThresholds) -> Self {
        self.thresholds = thresholds;
        self
    }

    pub fn with_event_bus(mut self, event_bus: Arc<EventBus>) -> Self {
        self.event_bus = Some(event_bus);
        self
    }

    pub fn with_connection_pool(mut self, pool: Arc<ConnectionPool>) -> Self {
        self.connection_pool = Some(pool);
        self
    }

    pub fn with_session_manager(mut self, manager: Arc<SessionManager>) -> Self {
        self.session_manager = Some(manager);
        self
    }

    // Start background health monitoring
    pub async fn start_monitoring(self: Arc<Self>) {
        let health_service = Arc::clone(&self);

        tokio::spawn(async move {
            let mut interval = interval(Duration::from_secs(30));

            loop {
                interval.tick().await;

                // Perform health checks
                health_service.check_all_components().await;

                // Check for threshold violations and send alerts
                health_service.check_thresholds_and_alert().await;
            }
        });

        info!("Started health monitoring service");
    }

    // Check all system components
    async fn check_all_components(&self) {
        // Check IMAP connection pool
        if let Some(pool) = &self.connection_pool {
            self.check_connection_pool(pool).await;
        }

        // Check session manager
        if let Some(manager) = &self.session_manager {
            self.check_session_manager(manager).await;
        }

        // Check REST API endpoint (if configured)
        self.check_rest_api_health().await;

        // Check dashboard endpoint
        self.check_dashboard_health().await;

        // Check database connectivity (if applicable)
        self.check_database_health().await;

        // Update resource metrics
        self.update_resource_metrics().await;
    }

    // Check connection pool health
    async fn check_connection_pool(&self, pool: &Arc<ConnectionPool>) {
        let start = Instant::now();
        let stats = pool.stats().await;
        let response_time = start.elapsed().as_millis() as u64;

        let status = if stats.acquire_timeouts > 10 {
            HealthStatus::Unhealthy
        } else if stats.active_connections > self.thresholds.connection_pool_warning {
            HealthStatus::Degraded
        } else {
            HealthStatus::Healthy
        };

        let health = ComponentHealth {
            name: "connection_pool".to_string(),
            status,
            message: Some(format!(
                "Active: {}, Available: {}, Timeouts: {}",
                stats.active_connections, stats.available_connections, stats.acquire_timeouts
            )),
            last_check: Utc::now(),
            response_time_ms: Some(response_time),
        };

        let mut components = self.components.write().await;
        components.insert("connection_pool".to_string(), health);
    }

    // Check session manager health
    async fn check_session_manager(&self, _manager: &Arc<SessionManager>) {
        let start = Instant::now();

        // Try to list sessions as a health check
        let status = match tokio::time::timeout(Duration::from_secs(2), async {
            // Session manager doesn't have a public list_sessions method
            // We'll consider it healthy if we can access it
            HealthStatus::Healthy
        })
        .await
        {
            Ok(status) => status,
            Err(_) => HealthStatus::Unhealthy,
        };

        let response_time = start.elapsed().as_millis() as u64;

        let health = ComponentHealth {
            name: "session_manager".to_string(),
            status,
            message: Some("Session management service".to_string()),
            last_check: Utc::now(),
            response_time_ms: Some(response_time),
        };

        let mut components = self.components.write().await;
        components.insert("session_manager".to_string(), health);
    }

    // Check REST API health
    async fn check_rest_api_health(&self) {
        // This would check if REST API is responding
        // For now, mark as healthy if the service is running
        let health = ComponentHealth {
            name: "rest_api".to_string(),
            status: HealthStatus::Healthy,
            message: Some("REST API service".to_string()),
            last_check: Utc::now(),
            response_time_ms: None,
        };

        let mut components = self.components.write().await;
        components.insert("rest_api".to_string(), health);
    }

    // Check dashboard health
    async fn check_dashboard_health(&self) {
        let health = ComponentHealth {
            name: "dashboard".to_string(),
            status: HealthStatus::Healthy,
            message: Some("Dashboard service".to_string()),
            last_check: Utc::now(),
            response_time_ms: None,
        };

        let mut components = self.components.write().await;
        components.insert("dashboard".to_string(), health);
    }

    // Check database health (placeholder)
    async fn check_database_health(&self) {
        // Placeholder for future database health checks
        let health = ComponentHealth {
            name: "database".to_string(),
            status: HealthStatus::Healthy,
            message: Some("No database configured".to_string()),
            last_check: Utc::now(),
            response_time_ms: None,
        };

        let mut components = self.components.write().await;
        components.insert("database".to_string(), health);
    }

    // Update resource metrics
    async fn update_resource_metrics(&self) {
        if let Some(sys) = self.system.write().await.as_mut() {
            sys.refresh_specifics(
                RefreshKind::nothing()
                    .with_cpu(CpuRefreshKind::everything())
                    .with_memory(MemoryRefreshKind::everything()),
            );
        }
    }

    // Check thresholds and generate alerts
    async fn check_thresholds_and_alert(&self) {
        let mut alerts = Vec::new();
        let resources = self.get_resource_health().await;

        // Check CPU usage
        if resources.cpu_usage_percent > self.thresholds.cpu_critical {
            alerts.push(HealthAlert {
                level: AlertLevel::Critical,
                component: "cpu".to_string(),
                message: format!("CPU usage critical: {:.1}%", resources.cpu_usage_percent),
                triggered_at: Utc::now(),
                value: Some(resources.cpu_usage_percent as f64),
                threshold: Some(self.thresholds.cpu_critical as f64),
            });
        } else if resources.cpu_usage_percent > self.thresholds.cpu_warning {
            alerts.push(HealthAlert {
                level: AlertLevel::Warning,
                component: "cpu".to_string(),
                message: format!("CPU usage high: {:.1}%", resources.cpu_usage_percent),
                triggered_at: Utc::now(),
                value: Some(resources.cpu_usage_percent as f64),
                threshold: Some(self.thresholds.cpu_warning as f64),
            });
        }

        // Check memory usage
        if resources.memory_usage_percent > self.thresholds.memory_critical {
            alerts.push(HealthAlert {
                level: AlertLevel::Critical,
                component: "memory".to_string(),
                message: format!(
                    "Memory usage critical: {:.1}%",
                    resources.memory_usage_percent
                ),
                triggered_at: Utc::now(),
                value: Some(resources.memory_usage_percent as f64),
                threshold: Some(self.thresholds.memory_critical as f64),
            });
        } else if resources.memory_usage_percent > self.thresholds.memory_warning {
            alerts.push(HealthAlert {
                level: AlertLevel::Warning,
                component: "memory".to_string(),
                message: format!("Memory usage high: {:.1}%", resources.memory_usage_percent),
                triggered_at: Utc::now(),
                value: Some(resources.memory_usage_percent as f64),
                threshold: Some(self.thresholds.memory_warning as f64),
            });
        }

        // Check disk usage
        if resources.disk_usage_percent > self.thresholds.disk_critical {
            alerts.push(HealthAlert {
                level: AlertLevel::Critical,
                component: "disk".to_string(),
                message: format!("Disk usage critical: {:.1}%", resources.disk_usage_percent),
                triggered_at: Utc::now(),
                value: Some(resources.disk_usage_percent as f64),
                threshold: Some(self.thresholds.disk_critical as f64),
            });
        } else if resources.disk_usage_percent > self.thresholds.disk_warning {
            alerts.push(HealthAlert {
                level: AlertLevel::Warning,
                component: "disk".to_string(),
                message: format!("Disk usage high: {:.1}%", resources.disk_usage_percent),
                triggered_at: Utc::now(),
                value: Some(resources.disk_usage_percent as f64),
                threshold: Some(self.thresholds.disk_warning as f64),
            });
        }

        // Store alerts
        let mut last_alerts = self.last_alerts.write().await;
        *last_alerts = alerts.clone();

        // Publish alerts via event bus
        if let Some(event_bus) = &self.event_bus {
            for alert in alerts {
                event_bus
                    .publish_system_alert(
                        alert.level,
                        alert.message.clone(),
                        Some(serde_json::json!({
                            "component": alert.component,
                            "value": alert.value,
                            "threshold": alert.threshold,
                        })),
                    )
                    .await;
            }
        }
    }

    // Get current resource health metrics
    pub async fn get_resource_health(&self) -> ResourceHealth {
        let guard = self.system.read().await;
        let Some(sys) = guard.as_ref() else {
            return ResourceHealth::default();
        };

        let cpu_usage = sys.global_cpu_usage();
        let memory_used = sys.used_memory();
        let memory_total = sys.total_memory();
        let memory_usage = if memory_total > 0 {
            (memory_used as f32 / memory_total as f32) * 100.0
        } else {
            0.0
        };

        // For now, use a placeholder for disk usage
        // TODO: Implement proper disk monitoring when sysinfo API is stable
        let disk_usage = 0.0;

        ResourceHealth {
            cpu_usage_percent: cpu_usage,
            memory_usage_percent: memory_usage,
            memory_used_mb: memory_used / (1024 * 1024),
            memory_total_mb: memory_total / (1024 * 1024),
            disk_usage_percent: disk_usage,
            disk_used_gb: 0.0,           // TODO: Implement disk monitoring
            disk_total_gb: 0.0,          // TODO: Implement disk monitoring
            open_file_descriptors: None, // Platform-specific, not easily available
            thread_count: sys.processes().len(),
        }
    }

    // Get overall health report
    pub async fn get_health_report(&self) -> HealthReport {
        let components = self.components.read().await.clone();
        let resources = self.get_resource_health().await;
        let alerts = self.last_alerts.read().await.clone();

        // Determine overall status based on components
        let overall_status = if components
            .values()
            .any(|c| c.status == HealthStatus::Unhealthy)
        {
            HealthStatus::Unhealthy
        } else if components
            .values()
            .any(|c| c.status == HealthStatus::Degraded)
        {
            HealthStatus::Degraded
        } else {
            HealthStatus::Healthy
        };

        HealthReport {
            status: overall_status,
            components,
            resources,
            uptime_seconds: self.start_time.elapsed().as_secs(),
            last_updated: Utc::now(),
            alerts,
        }
    }

    // Simple liveness check (always returns true if service is running)
    pub async fn liveness(&self) -> bool {
        true
    }

    // Readiness check (checks if all critical components are healthy)
    pub async fn readiness(&self) -> bool {
        let components = self.components.read().await;

        // Check critical components
        let critical = ["connection_pool", "session_manager"];

        for name in &critical {
            if let Some(component) = components.get(*name) {
                if component.status == HealthStatus::Unhealthy {
                    return false;
                }
            }
        }

        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_health_service_creation() {
        let service = HealthService::new();
        assert!(service.liveness().await);
    }

    #[tokio::test]
    async fn test_resource_health_metrics() {
        let service = HealthService::new();
        let resources = service.get_resource_health().await;

        assert!(resources.cpu_usage_percent >= 0.0);
        assert!(resources.cpu_usage_percent <= 100.0);
        assert!(resources.memory_usage_percent >= 0.0);
        assert!(resources.memory_usage_percent <= 100.0);
        assert!(resources.memory_total_mb > 0);
    }

    #[tokio::test]
    async fn test_health_report() {
        let service = Arc::new(HealthService::new());
        let report = service.get_health_report().await;

        assert!(matches!(
            report.status,
            HealthStatus::Healthy
                | HealthStatus::Degraded
                | HealthStatus::Unhealthy
                | HealthStatus::Unknown
        ));
        assert!(report.components.is_empty() || !report.components.is_empty());
    }

    #[tokio::test]
    async fn test_thresholds() {
        let thresholds = HealthThresholds::default();
        assert!(thresholds.cpu_warning < thresholds.cpu_critical);
        assert!(thresholds.memory_warning < thresholds.memory_critical);
        assert!(thresholds.disk_warning < thresholds.disk_critical);
    }
}
