// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Integration tests for MCP HTTP endpoint
//! Tests the JSON-RPC over HTTP implementation at /mcp

use actix_web::{test, web, App};
use serde_json::json;
use serial_test::serial;
use sqlx::SqlitePool;
use std::fs;
use std::sync::Arc;
use tokio::sync::Mutex as TokioMutex;

use rustymail::config::Settings;
use rustymail::dashboard::api::sse::SseManager;
use rustymail::dashboard::services::{
    AccountService, AiService, CacheConfig, CacheService, ClientManager, ConfigService,
    DashboardState, EmailService, EventBus, MetricsService, OAuthConfig, OAuthService,
    OutboxQueueService, SmtpService, SyncService,
};
use rustymail::prelude::CloneableImapSessionFactory;

mod dashboard_consistency_and_flags;
mod folders_and_write_routing;
mod handshake_and_tools;
mod protocol_errors_and_transport;
mod sending_and_attachments;
mod sessions_and_sse;

/// Helper to get the test API key from environment
fn get_test_api_key() -> String {
    std::env::var("RUSTYMAIL_API_KEY").expect("RUSTYMAIL_API_KEY should be set by setup_test_env()")
}

/// Initialize test environment with required environment variables
pub fn setup_test_env() {
    // Set required environment variables for tests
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
pub async fn create_test_dashboard_state(test_name: &str) -> web::Data<DashboardState> {
    use std::time::Duration;

    // Create unique test database path
    let db_file_path = format!("test_data/mcp_{}_test.db", test_name);
    let db_url = format!("sqlite:{}", db_file_path);

    // Clean up old test files
    let _ = fs::remove_file(&db_file_path);
    let _ = fs::remove_file(format!("{}-shm", db_file_path));
    let _ = fs::remove_file(format!("{}-wal", db_file_path));

    // Create test data directory
    fs::create_dir_all("test_data").unwrap();

    // Create database file (required before SqlitePool::connect)
    fs::File::create(&db_file_path).unwrap();

    // Connect to database and run migrations
    let pool = SqlitePool::connect(&db_url).await.unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();

    // Create services
    let metrics_interval_duration = Duration::from_secs(5);
    let client_manager = Arc::new(ClientManager::new(metrics_interval_duration));
    let metrics_service = Arc::new(MetricsService::new(metrics_interval_duration));
    let config_service = Arc::new(ConfigService::new());

    // Initialize Cache Service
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

    // Initialize Account Service
    let accounts_config_path = format!("test_data/mcp_{}_accounts.json", test_name);
    let _ = fs::remove_file(&accounts_config_path); // Clean up old config

    let mut account_service_temp = AccountService::new(&accounts_config_path);
    let account_db_pool = SqlitePool::connect(&db_url).await.unwrap();
    account_service_temp
        .initialize(account_db_pool.clone())
        .await
        .unwrap();
    let account_service = Arc::new(TokioMutex::new(account_service_temp));

    // Create mock IMAP session factory (returns a function that creates mock clients)
    let mock_factory: rustymail::imap::ImapSessionFactory = Box::new(|| {
        Box::pin(async {
            // Return error for mock - tests don't need real IMAP
            Err(rustymail::imap::ImapError::Connection(
                "Mock IMAP client".to_string(),
            ))
        })
    });
    let imap_session_factory = CloneableImapSessionFactory::new(mock_factory);

    // Initialize Email Service
    let email_service = Arc::new(
        EmailService::new(imap_session_factory.clone())
            .with_cache(cache_service.clone())
            .with_account_service(account_service.clone()),
    );

    // Initialize Sync Service
    let sync_service = Arc::new(SyncService::new(
        imap_session_factory.clone(),
        cache_service.clone(),
        account_service.clone(),
        300,
    ));

    // Initialize AI Service (mock)
    let ai_service = Arc::new(AiService::new_mock());

    // Initialize SMTP Service
    let smtp_service = Arc::new(SmtpService::new(
        account_service.clone(),
        imap_session_factory.clone(),
    ));

    // Initialize Outbox Queue Service
    let outbox_queue_service = Arc::new(OutboxQueueService::new(account_db_pool.clone()));

    // Create event bus
    let event_bus = Arc::new(EventBus::new());

    // Create SSE manager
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
        jobs: std::sync::Arc::new(dashmap::DashMap::new()),
        job_persistence: None,
        oauth_service: Arc::new(OAuthService::new(OAuthConfig { microsoft: None })),
    })
}

/// Helper to register an account backed by the in-process TLS fake IMAP server.
pub async fn register_fake_imap_account(state: &web::Data<DashboardState>, email: &str, port: u16) {
    use rustymail::dashboard::services::account::Account;

    std::env::set_var("RUSTYMAIL_ALLOW_INVALID_MAIL_CERTS", "true");
    let account = Account {
        email_address: email.to_string(),
        id: email.to_string(),
        display_name: email.to_string(),
        provider_type: None,
        imap_host: "127.0.0.1".to_string(),
        imap_port: port as i64,
        imap_user: email.to_string(),
        imap_pass: "pw".to_string(),
        imap_use_tls: true,
        imap_use_starttls: false,
        smtp_host: None,
        smtp_port: None,
        smtp_user: None,
        smtp_pass: None,
        smtp_use_tls: None,
        smtp_use_starttls: None,
        is_active: true,
        is_default: true,
        connection_status: None,
        oauth_provider: None,
        oauth_access_token: None,
        oauth_refresh_token: None,
        oauth_token_expiry: None,
    };
    state
        .account_service
        .lock()
        .await
        .create_account(account)
        .await
        .expect("create fake IMAP account");
}

/// Helper function to clean up test database files
pub fn cleanup_test_db(test_name: &str) {
    let db_path = format!("test_data/mcp_{}_test.db", test_name);
    let _ = fs::remove_file(&db_path);
    let _ = fs::remove_file(format!("{}-shm", db_path));
    let _ = fs::remove_file(format!("{}-wal", db_path));
    let accounts_path = format!("test_data/mcp_{}_accounts.json", test_name);
    let _ = fs::remove_file(&accounts_path);
}
