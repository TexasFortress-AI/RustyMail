// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Readiness means "this server can serve requests", and every request needs
//! the cache database. So the server is ready only while the database
//! answers, and the health report shows the database's real state.

use rustymail::dashboard::services::health::{HealthService, HealthStatus};
use sqlx::SqlitePool;
use std::sync::Arc;
use std::time::{Duration, Instant};

async fn database() -> (tempfile::TempDir, SqlitePool) {
    let dir = tempfile::tempdir().expect("temporary folder");
    let url = format!("sqlite:{}?mode=rwc", dir.path().join("cache.db").display());
    let pool = rustymail::sqlite_pool::connect(&url, 1)
        .await
        .expect("open the test database");
    (dir, pool)
}

#[tokio::test]
async fn ready_only_while_the_database_answers() {
    let (_dir, pool) = database().await;
    let health = HealthService::new().with_database(pool.clone());
    assert!(health.readiness().await, "ready while the database answers");

    pool.close().await;
    assert!(
        !health.readiness().await,
        "not ready once the database is gone"
    );
}

/// The database entry of the health report, once the monitor has written it.
async fn database_status(health: Arc<HealthService>) -> (HealthStatus, Option<String>) {
    Arc::clone(&health).start_monitoring().await;
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let report = health.get_health_report().await;
        if let Some(component) = report.components.get("database") {
            return (component.status, component.message.clone());
        }
        assert!(
            Instant::now() < deadline,
            "the monitor never checked the database"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test]
async fn the_health_report_shows_the_real_database_state() {
    let (_dir, pool) = database().await;
    let (status, _) =
        database_status(Arc::new(HealthService::new().with_database(pool.clone()))).await;
    assert_eq!(
        status,
        HealthStatus::Healthy,
        "an answering database is healthy"
    );

    let (_dir, closed) = database().await;
    closed.close().await;
    let (status, message) =
        database_status(Arc::new(HealthService::new().with_database(closed))).await;
    assert_eq!(
        status,
        HealthStatus::Unhealthy,
        "a closed database is unhealthy"
    );
    assert_ne!(message.as_deref(), Some("No database configured"));
}
