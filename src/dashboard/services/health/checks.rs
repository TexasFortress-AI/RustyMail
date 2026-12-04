// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! HealthService: checking each component, refreshing resource metrics, and raising threshold alerts.

use super::*;

impl HealthService {
    // Check all system components
    pub(super) async fn check_all_components(&self) {
        // Check IMAP connection pool
        if let Some(pool) = &self.connection_pool {
            self.check_connection_pool(pool).await;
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
    pub(super) async fn check_thresholds_and_alert(&self) {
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
}
