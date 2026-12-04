// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Security-focused integration tests for RustyMail
//!
//! These tests document and verify security-critical behavior including:
//! - CORS configuration
//! - Origin validation
//! - API key authentication
//! - Path traversal prevention
//! - Rate limiting
//!
//! IMPORTANT: These tests establish a baseline of current behavior.
//! Some tests may initially pass with INSECURE behavior - they will be
//! updated as security fixes are implemented to verify the fixes work.

use actix_web::{http::header, http::StatusCode, test, web, App};
use async_trait::async_trait;
use serde_json::json;
use serial_test::serial;
use sqlx::SqlitePool;
use std::fs;
use std::sync::Arc;
use tempfile::TempDir;
use tokio::sync::Mutex as TokioMutex;

use dashmap::DashMap;
use rustymail::config::Settings;
use rustymail::connection_pool::{ConnectionFactory, ConnectionPool, PoolConfig};
use rustymail::dashboard::api::sse::SseManager;
use rustymail::dashboard::services::{
    AccountService, AiService, CacheConfig, CacheService, ClientManager, ConfigService,
    DashboardState, EmailService, EventBus, MetricsService, OAuthConfig, OAuthService,
    OutboxQueueService, SmtpService, SyncService,
};
use rustymail::imap::{AsyncImapSessionWrapper, ImapClient, ImapError};
use rustymail::prelude::CloneableImapSessionFactory;

mod cors;
mod mcp_origin;
mod paths_and_auth;
mod rate_limits_and_headers;

/// Initialize test environment with required environment variables
fn setup_test_env() {
    std::env::set_var("REST_HOST", "127.0.0.1");
    std::env::set_var("REST_PORT", "9437");
    std::env::set_var("SSE_HOST", "127.0.0.1");
    std::env::set_var("SSE_PORT", "9438");
    std::env::set_var("DASHBOARD_PORT", "9439");
    std::env::set_var("RUSTYMAIL_API_KEY", "test-rustymail-key-2024");
    std::env::set_var("MCP_BACKEND_URL", "http://localhost:9437/mcp");
    std::env::set_var("MCP_TIMEOUT", "30");
    std::env::set_var("IMAP_HOST", "localhost");
    std::env::set_var("IMAP_PORT", "143");
}

/// Helper function to create a test DashboardState with all required services
async fn create_test_dashboard_state(test_name: &str) -> web::Data<DashboardState> {
    use std::time::Duration;

    let db_file_path = format!("test_data/security_{}_test.db", test_name);
    let db_url = format!("sqlite:{}", db_file_path);

    // Clean up old test files
    let _ = fs::remove_file(&db_file_path);
    let _ = fs::remove_file(format!("{}-shm", db_file_path));
    let _ = fs::remove_file(format!("{}-wal", db_file_path));

    fs::create_dir_all("test_data").unwrap();
    fs::File::create(&db_file_path).unwrap();

    let pool = SqlitePool::connect(&db_url).await.unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();

    let metrics_interval_duration = Duration::from_secs(5);
    let client_manager = Arc::new(ClientManager::new(metrics_interval_duration));
    let metrics_service = Arc::new(MetricsService::new(metrics_interval_duration));
    let config_service = Arc::new(ConfigService::new());

    let cache_config = CacheConfig {
        database_url: db_url.clone(),
        max_memory_items: 100,
        max_folder_items: 50,
        max_cache_size_mb: 100,
        max_email_age_days: 30,
        sync_interval_seconds: 300,
    };

    let mut cache_service = CacheService::new(cache_config);
    cache_service.initialize().await.unwrap();
    let cache_service = Arc::new(cache_service);

    let accounts_config_path = format!("test_data/security_{}_accounts.json", test_name);
    let _ = fs::remove_file(&accounts_config_path);

    let mut account_service_temp = AccountService::new(&accounts_config_path);
    let account_db_pool = SqlitePool::connect(&db_url).await.unwrap();
    account_service_temp
        .initialize(account_db_pool.clone())
        .await
        .unwrap();
    let account_service = Arc::new(TokioMutex::new(account_service_temp));

    let mock_factory: rustymail::imap::ImapSessionFactory = Box::new(|| {
        Box::pin(async {
            Err(rustymail::imap::ImapError::Connection(
                "Mock IMAP client".to_string(),
            ))
        })
    });
    let imap_session_factory = CloneableImapSessionFactory::new(mock_factory);

    struct MockConnectionFactory;

    #[async_trait]
    impl ConnectionFactory for MockConnectionFactory {
        async fn create(&self) -> Result<Arc<ImapClient<AsyncImapSessionWrapper>>, ImapError> {
            Err(ImapError::Connection("Mock connection pool".to_string()))
        }

        async fn validate(&self, _client: &Arc<ImapClient<AsyncImapSessionWrapper>>) -> bool {
            true
        }
    }

    let connection_pool =
        ConnectionPool::new(Arc::new(MockConnectionFactory), PoolConfig::default());

    let email_service = Arc::new(
        EmailService::new(imap_session_factory.clone(), connection_pool.clone())
            .with_cache(cache_service.clone())
            .with_account_service(account_service.clone()),
    );

    let sync_service = Arc::new(SyncService::new(
        imap_session_factory.clone(),
        cache_service.clone(),
        account_service.clone(),
        300,
    ));

    let ai_service = Arc::new(AiService::new_mock());
    let smtp_service = Arc::new(SmtpService::new(
        account_service.clone(),
        imap_session_factory.clone(),
    ));
    let outbox_queue_service = Arc::new(OutboxQueueService::new(account_db_pool.clone()));
    let event_bus = Arc::new(EventBus::new());

    // Create SSE manager with required arguments
    let mut sse_manager = SseManager::new(metrics_service.clone(), client_manager.clone());
    sse_manager.set_event_bus(Arc::clone(&event_bus));
    let sse_manager = Arc::new(sse_manager);

    // Create config
    let config = web::Data::new(Settings::default());

    web::Data::new(DashboardState {
        client_manager,
        metrics_service,
        cache_service,
        config_service,
        ai_service,
        email_service,
        sync_service,
        account_service,
        smtp_service,
        outbox_queue_service,
        sse_manager,
        event_bus,
        health_service: None,
        config,
        imap_session_factory,
        connection_pool,
        jobs: Arc::new(DashMap::new()),
        job_persistence: None,
        oauth_service: Arc::new(OAuthService::new(OAuthConfig { microsoft: None })),
    })
}
