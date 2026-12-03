// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Connection pool tests.

use super::*;

struct MockConnectionFactory;

#[async_trait]
impl ConnectionFactory for MockConnectionFactory {
    async fn create(&self) -> Result<Arc<ImapClient<AsyncImapSessionWrapper>>, ImapError> {
        // In real tests, we'd use a mock client
        Err(ImapError::Connection("Mock factory".to_string()))
    }

    async fn validate(&self, _client: &Arc<ImapClient<AsyncImapSessionWrapper>>) -> bool {
        // Mock validation always returns true
        true
    }
}

#[tokio::test]
async fn test_pool_creation() {
    let factory = Arc::new(MockConnectionFactory);
    let config = PoolConfig::default();
    let pool = ConnectionPool::new(factory, config);

    let stats = pool.stats().await;
    assert_eq!(stats.max_connections, 50); // Updated to match new memory-optimized default
}

#[test]
fn test_default_min_connections_is_one() {
    if std::env::var("POOL_MIN_CONNECTIONS").is_err() {
        assert_eq!(PoolConfig::default().min_connections, 1);
    }
}

#[test]
fn test_warm_connections_are_not_trimmed() {
    // Regression: idle connections at or below min_connections used to be
    // closed every idle_timeout and immediately recreated (~5,500
    // IMAP sessions/day with min=5, idle_timeout=60s).
    let now = Instant::now();
    let ids: Vec<Uuid> = (0..3).map(|_| Uuid::new_v4()).collect();
    let candidates: Vec<(Uuid, Instant)> = ids.iter().map(|id| (*id, now)).collect();

    // At the minimum: nothing is closed.
    assert!(select_surplus_idle(candidates.clone(), 3, 3).is_empty());
    // Below the minimum: nothing is closed.
    assert!(select_surplus_idle(candidates.clone(), 3, 5).is_empty());
    // One above the minimum: exactly one is closed.
    assert_eq!(select_surplus_idle(candidates, 3, 2).len(), 1);
}

#[test]
fn test_surplus_trim_closes_oldest_first() {
    let oldest = Instant::now();
    let older = oldest + Duration::from_secs(300);
    let newest = oldest + Duration::from_secs(600);
    let (a, b, c) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let picked = select_surplus_idle(vec![(a, newest), (b, oldest), (c, older)], 3, 1);
    assert_eq!(picked, vec![b, c]);
}

#[test]
fn test_passing_noop_keeps_idle_connection_fresh() {
    let window = Duration::from_secs(90);
    let t0 = Instant::now();
    let now = t0 + Duration::from_secs(3600);
    // Unused for an hour and never validated: stale.
    assert!(is_stale_at(t0, t0, window, now));
    // Unused for an hour but passed NOOP 30s ago: kept.
    let validated = now - Duration::from_secs(30);
    assert!(!is_stale_at(t0, validated, window, now));
}

#[test]
fn test_byte_pool_not_in_dependency_tree() {
    // async-imap < 0.9.1 used a process-global byte-pool that never
    // freed returned buffers, so every IMAP session leaked its read
    // buffers (17 GB after 11 days in production). Guard against it
    // coming back through a downgrade or another crate.
    let lock = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.lock"));
    assert!(
        !lock.contains("name = \"byte-pool\""),
        "byte-pool is back in Cargo.lock; see docs/MEMORY_LEAK_ANALYSIS.md"
    );
}
