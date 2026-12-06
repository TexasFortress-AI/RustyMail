// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The dashboard's "Active Connections" figure (the stats field
//! `active_dashboard_sse_clients`) counts the dashboards connected to the
//! event stream: it rises when one connects and falls when it leaves.

use rustymail::dashboard::api::SseManager;
use rustymail::dashboard::services::{ClientManager, MetricsService};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;

#[tokio::test]
async fn active_connections_count_the_connected_dashboards() {
    let metrics = Arc::new(MetricsService::new(Duration::from_secs(60)));
    let sse = SseManager::new(
        metrics.clone(),
        Arc::new(ClientManager::new(Duration::from_secs(60))),
    );
    assert_eq!(
        metrics
            .get_current_stats()
            .await
            .active_dashboard_sse_clients,
        0
    );

    let (first, _rx1) = mpsc::channel(8);
    let (second, _rx2) = mpsc::channel(8);
    sse.register_client("dashboard-1".to_string(), first).await;
    sse.register_client("dashboard-2".to_string(), second).await;
    assert_eq!(
        metrics
            .get_current_stats()
            .await
            .active_dashboard_sse_clients,
        2,
        "two dashboards connected"
    );

    sse.remove_client("dashboard-1").await;
    assert_eq!(
        metrics
            .get_current_stats()
            .await
            .active_dashboard_sse_clients,
        1,
        "one left"
    );
}
