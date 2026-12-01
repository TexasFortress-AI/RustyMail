// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The health service reads CPU and memory through sysinfo. On the
//! platforms RustyMail runs on, those figures must be real, not the
//! all-zero "unavailable" report.

use rustymail::dashboard::services::health::HealthService;

#[tokio::test]
async fn resource_health_reports_this_machines_memory() {
    let service = HealthService::new();
    let resources = service.get_resource_health().await;
    assert!(resources.memory_total_mb > 0, "{resources:?}");
    assert!(resources.memory_used_mb > 0, "{resources:?}");
    assert!(resources.memory_used_mb <= resources.memory_total_mb);
    assert!(resources.memory_usage_percent > 0.0 && resources.memory_usage_percent <= 100.0);
}
