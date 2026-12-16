// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

use crate::imap::types::Email;
use chrono::{DateTime, Utc};
use log::{debug, info, warn};
use lru::LruCache;
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqlitePool};
use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::sync::Arc;
use thiserror::Error;
use tokio::sync::RwLock;

pub mod app_connections;
mod email_reads;
mod email_record;
mod email_writes;
pub mod focus;
mod folders;
pub mod follow_up_mail;
pub mod follow_ups;
pub mod inbox_activity;
pub mod mail_decisions;
mod mail_search;
mod person_summary;
pub mod process_queue;
mod search;
mod search_index;
mod stored_mail;
mod sync_state;

pub use email_record::{uids_missing_attachment_details, EmailRecord};
pub use stored_mail::StoredEmailCounts;

// Default account email for backwards compatibility wrapper methods
// This should match one of the actual accounts in the database
#[derive(Error, Debug)]
pub enum CacheError {
    #[error("Database error: {0}")]
    DatabaseError(#[from] sqlx::Error),
    #[error("Serialization error: {0}")]
    SerializationError(#[from] serde_json::Error),
    #[error("Cache not initialized")]
    NotInitialized,
    #[error("Cache operation failed: {0}")]
    OperationFailed(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedFolder {
    pub id: i64,
    pub name: String,
    pub delimiter: Option<String>,
    pub attributes: Vec<String>,
    pub uidvalidity: Option<i64>,
    pub uidnext: Option<i64>,
    pub total_messages: i32,
    pub unseen_messages: i32,
    pub cached_count: i32,
    pub last_sync: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedEmail {
    pub id: i64,
    pub folder_id: i64,
    pub uid: u32,
    pub message_id: Option<String>,
    pub subject: Option<String>,
    pub from_address: Option<String>,
    pub from_name: Option<String>,
    pub to_addresses: Vec<String>,
    pub cc_addresses: Vec<String>,
    pub date: Option<DateTime<Utc>>,
    pub internal_date: Option<DateTime<Utc>>,
    pub size: Option<i64>,
    pub flags: Vec<String>,
    pub body_text: Option<String>,
    pub body_html: Option<String>,
    pub cached_at: DateTime<Utc>,
    pub has_attachments: bool,
    pub in_reply_to: Option<String>,
    pub references_header: Option<String>,
    /// JSON array of attachment metadata: [{"filename","content_type","size"},...]
    pub attachment_parts: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SyncState {
    pub folder_id: i64,
    pub last_uid_synced: Option<u32>,
    pub last_full_sync: Option<DateTime<Utc>>,
    pub last_incremental_sync: Option<DateTime<Utc>>,
    pub sync_status: SyncStatus,
    pub error_message: Option<String>,
    pub emails_synced: i32,
    pub emails_total: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SyncStatus {
    Idle,
    Syncing,
    Error,
}

pub struct CacheService {
    pub db_pool: Option<SqlitePool>,
    memory_cache: Arc<RwLock<LruCache<String, CachedEmail>>>,
    folder_cache: Arc<RwLock<LruCache<String, CachedFolder>>>,
    config: CacheConfig,
}

impl std::fmt::Debug for CacheService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CacheService")
            .field("db_pool", &self.db_pool.is_some())
            .field("memory_cache", &"<LruCache>")
            .field("folder_cache", &"<LruCache>")
            .field("config", &self.config)
            .finish()
    }
}

#[derive(Debug, Clone)]
pub struct CacheConfig {
    pub database_url: String,
    pub max_memory_items: usize,
    pub max_folder_items: usize,
    pub max_cache_size_mb: u64,
    pub max_email_age_days: u32,
    pub sync_interval_seconds: u64,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            database_url: "sqlite:data/email_cache.db".to_string(),
            max_memory_items: 200,  // Reduced from 1000 to limit memory usage
            max_folder_items: 50,   // Reduced from 100
            max_cache_size_mb: 500, // Reduced from 1000
            max_email_age_days: 30,
            sync_interval_seconds: 300,
        }
    }
}

/// Where a database URL's options begin (`sqlite:mail.db?mode=rwc`); they are not part of the file's name.
const DATABASE_URL_OPTIONS_MARK: char = '?';

/// The file a database URL names, or `None` for an in-memory database, which has no file.
fn on_disk_database_path(database_url: &str) -> Option<&str> {
    let db_path = database_url.strip_prefix("sqlite:").unwrap_or(database_url);
    let is_memory = db_path == ":memory:"
        || db_path.starts_with(":memory:")
        || db_path.contains("mode=memory")
        || db_path.contains("mode%3Dmemory");
    let file_path = db_path
        .split(DATABASE_URL_OPTIONS_MARK)
        .next()
        .unwrap_or(db_path);
    (!is_memory).then_some(file_path)
}

impl CacheService {
    pub fn new(config: CacheConfig) -> Self {
        let memory_cache = Arc::new(RwLock::new(LruCache::new(
            NonZeroUsize::new(config.max_memory_items).unwrap(),
        )));
        let folder_cache = Arc::new(RwLock::new(LruCache::new(
            NonZeroUsize::new(config.max_folder_items).unwrap(),
        )));

        Self {
            db_pool: None,
            memory_cache,
            folder_cache,
            config,
        }
    }

    pub async fn initialize(&mut self) -> Result<(), CacheError> {
        info!(
            "Initializing cache service with database: {}",
            self.config.database_url
        );

        // Create on-disk DB file / parent dirs when needed. Skip for in-memory URLs
        // (sqlite::memory: or mode=memory) — those are invalid filesystem paths on Windows.
        if let Some(db_path) = on_disk_database_path(&self.config.database_url) {
            let path = std::path::Path::new(db_path);
            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent).map_err(|e| {
                        CacheError::OperationFailed(format!(
                            "Failed to create data directory: {}",
                            e
                        ))
                    })?;
                }
            }
            if !path.exists() {
                info!("Database file doesn't exist, creating: {}", db_path);
                std::fs::File::create(path).map_err(|e| {
                    CacheError::OperationFailed(format!("Failed to create database file: {}", e))
                })?;
            }
        }

        // Create database connection pool
        let pool = crate::sqlite_pool::connect(&self.config.database_url, 5).await?;
        match crate::sqlite_pool::enable_wal(&pool).await {
            Ok(mode) => info!("Cache database journal mode: {}", mode),
            Err(e) => warn!(
                "Cache database left in its journal mode (another process has it open?): {}",
                e
            ),
        }

        // Run migrations to ensure tables exist
        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .map_err(|e| CacheError::OperationFailed(format!("Failed to run migrations: {}", e)))?;

        let index_pool = pool.clone();
        tokio::spawn(async move {
            if let Err(error) = sqlx::query(inbox_activity::ACTIVITY_INDEX)
                .execute(&index_pool)
                .await
            {
                warn!("Could not index Inbox arrival times: {}", error);
            }
        });
        self.db_pool = Some(pool);

        // Load folders into cache
        self.load_folders_to_cache().await?;

        info!("Cache service initialized successfully");
        Ok(())
    }
}
