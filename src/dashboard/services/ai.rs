// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

pub mod agent_executor;
pub mod chat_closing;
pub mod chat_tool_gate;
pub mod email_drafter;
pub mod local_only;
pub mod model_config;
pub mod nlp_processor;
pub mod provider;
pub mod provider_manager;
pub mod sampler_config;
pub mod tool_converter;
pub mod tool_policy;
pub mod tool_prompt;
pub mod untrusted;

use crate::api::errors::ApiError;
use crate::dashboard::api::models::{
    ChatbotQuery, ChatbotResponse, EmailData, EmailFolder, EmailMessage,
};
use crate::dashboard::services::ai::nlp_processor::NlpProcessor;
use crate::dashboard::services::ai::provider::AiChatMessage;
use crate::dashboard::services::ai::provider_manager::ProviderManager;
use chat_tool_gate::ChatToolOutcome;
use log::{debug, error, info, warn};
use reqwest::Client;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use thiserror::Error;
use tokio::sync::RwLock;
use uuid::Uuid;

mod email_context;
mod email_context_data;
mod mcp_tools;
mod mock_replies;
mod plain_generation;
mod query;

// Conversation history entry
#[derive(Debug, Clone)]
#[allow(dead_code)]
struct ConversationEntry {
    message: AiChatMessage, // Use the common message struct
    timestamp: chrono::DateTime<chrono::Utc>,
}

// Conversation history
#[derive(Debug, Clone, Default)]
struct Conversation {
    entries: Vec<ConversationEntry>,
    last_activity: chrono::DateTime<chrono::Utc>,
}

// Helper struct to hold both string context and structured email data
#[derive(Debug, Clone)]
#[allow(dead_code)]
struct EmailContextData {
    context_string: String,
    email_data: EmailData,
}

#[allow(dead_code)]
pub struct AiService {
    conversations: RwLock<HashMap<String, Conversation>>,
    provider_manager: ProviderManager,
    nlp_processor: NlpProcessor,
    email_service: Option<Arc<super::email::EmailService>>,
    mock_mode: bool, // Flag to force mock responses
    http_client: Client,
    mcp_base_url: String,
    api_key: String,
    mcp_tools: RwLock<Vec<Value>>, // Cached MCP tools from API
}

impl std::fmt::Debug for AiService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AiService")
            .field(
                "conversations_count",
                &self.conversations.try_read().map(|g| g.len()).unwrap_or(0),
            )
            .field("mock_mode", &self.mock_mode)
            .finish()
    }
}

// Define AI Service Error
#[derive(Error, Debug)]
pub enum AiError {
    #[error("Provider error: {0}")]
    ProviderError(String),
    #[error("Configuration error: {0}")]
    ConfigurationError(String),
    #[error("API Error during AI operation: {0}")]
    ApiError(#[from] crate::api::errors::ApiError),
    #[error("Provider not found: {0}")]
    ProviderNotFound(String),
}

impl AiService {
    /// Creates a new mock AiService instance for testing
    pub fn new_mock() -> Self {
        let provider_manager = ProviderManager::new();
        let nlp_processor = NlpProcessor::new(provider_manager.clone());

        Self {
            provider_manager,
            nlp_processor,
            conversations: RwLock::new(HashMap::new()),
            email_service: None,
            mock_mode: true, // Force mock mode
            http_client: Client::new(),
            mcp_base_url: std::env::var("RUSTYMAIL_API_URL").unwrap_or_else(|_| String::new()),
            api_key: std::env::var("RUSTYMAIL_API_KEY").unwrap_or_else(|_| String::new()),
            mcp_tools: RwLock::new(Vec::new()),
        }
    }

    pub async fn new(
        ollama_base_url: Option<String>,
        api_key: Option<String>,
    ) -> Result<Self, String> {
        let mut provider_manager = ProviderManager::new();
        let mut has_real_provider = false;

        // Only local providers are registered: email content never goes to a
        // cloud model (see ai::local_only).
        if let Some(_base_url) = ollama_base_url {
            // Model MUST come from OLLAMA_MODEL env var - no hardcoded default
            let ollama_model = std::env::var("OLLAMA_MODEL")
                .expect("OLLAMA_MODEL environment variable must be set when using Ollama");
            provider_manager
                .add_provider(provider_manager::ProviderConfig {
                    name: "ollama".to_string(),
                    provider_type: provider_manager::ProviderType::Ollama,
                    api_key: None, // Ollama doesn't need an API key for local instances
                    model: ollama_model,
                    max_tokens: Some(2000),
                    temperature: Some(0.7),
                    priority: 4,
                    enabled: true,
                })
                .await
                .ok();
            has_real_provider = true;
        }

        // model_serve, when configured, comes before Ollama: its routes own
        // the inference settings, so every caller shares one loaded model.
        if let Some(model) = provider::model_serve::configured_model() {
            provider_manager
                .add_provider(provider_manager::ProviderConfig {
                    name: provider::model_serve::PROVIDER.to_string(),
                    provider_type: provider_manager::ProviderType::ModelServe,
                    api_key: None,
                    model,
                    max_tokens: None,
                    temperature: None,
                    priority: 3,
                    enabled: true,
                })
                .await
                .ok();
            has_real_provider = true;
        }

        // Always add mock provider as fallback
        // Priority is lower so real providers are used first when available
        provider_manager
            .add_provider(provider_manager::ProviderConfig {
                name: "mock".to_string(),
                provider_type: provider_manager::ProviderType::Mock,
                api_key: None,
                model: "mock-model".to_string(),
                max_tokens: Some(2000),
                temperature: Some(0.7),
                priority: if has_real_provider { 99 } else { 1 }, // Lower priority if real providers exist
                enabled: true,
            })
            .await
            .ok();

        // Give providers without a configured model the first one their server lists
        if has_real_provider {
            match provider_manager.update_models_from_api().await {
                Ok(()) => info!("Successfully updated provider models from APIs"),
                Err(e) => warn!("Failed to update some provider models from APIs: {:?}", e),
            }
        }

        // Set the first available provider as current (highest priority = lowest number)
        let providers = provider_manager.list_providers().await;
        if let Some(first_provider) = providers
            .iter()
            .filter(|p| p.enabled)
            .min_by_key(|p| p.priority)
        {
            provider_manager
                .set_current_provider(first_provider.name.clone())
                .await
                .ok();
            info!("Set initial current provider to: {}", first_provider.name);
        }

        let nlp_processor = NlpProcessor::new(provider_manager.clone());

        Ok(Self {
            provider_manager,
            nlp_processor,
            conversations: RwLock::new(HashMap::new()),
            email_service: None,
            mock_mode: !has_real_provider, // Set mock mode if no real providers
            http_client: Client::new(),
            mcp_base_url: format!(
                "http://{}:{}/api",
                std::env::var("REST_HOST").expect("REST_HOST environment variable must be set"),
                std::env::var("REST_PORT").expect("REST_PORT environment variable must be set")
            ),
            api_key: api_key.unwrap_or_else(|| {
                std::env::var("RUSTYMAIL_API_KEY")
                    .expect("RUSTYMAIL_API_KEY environment variable must be set")
            }),
            mcp_tools: RwLock::new(Vec::new()),
        })
    }

    // Provider management methods
    pub async fn list_providers(
        &self,
    ) -> Vec<crate::dashboard::services::ai::provider_manager::ProviderConfig> {
        self.provider_manager.list_providers().await
    }

    pub async fn get_current_provider_name(&self) -> Option<String> {
        self.provider_manager.get_current_provider_name().await
    }

    pub async fn set_current_provider(&self, name: String) -> Result<(), String> {
        self.provider_manager
            .set_current_provider(name)
            .await
            .map_err(|e| format!("Failed to set provider: {}", e))
    }

    /// Set current provider and persist to database with role='chatbot'
    /// This ensures the Email Assistant model selection persists across restarts
    pub async fn set_current_provider_with_persistence(
        &self,
        pool: &sqlx::SqlitePool,
        provider_name: String,
        model_name: String,
    ) -> Result<(), String> {
        self.provider_manager
            .set_current_provider_with_persistence(pool, provider_name, model_name)
            .await
            .map_err(|e| format!("Failed to set provider: {}", e))
    }

    /// Load chatbot configuration from database on startup
    /// Returns true if a saved configuration was found and applied
    pub async fn load_chatbot_config_from_db(
        &mut self,
        pool: &sqlx::SqlitePool,
    ) -> Result<bool, String> {
        self.provider_manager
            .load_chatbot_config_from_db(pool)
            .await
            .map_err(|e| format!("Failed to load chatbot config: {}", e))
    }

    pub async fn update_provider_config(
        &self,
        name: &str,
        config: provider_manager::ProviderConfig,
    ) -> Result<(), String> {
        self.provider_manager
            .update_provider_config(name, config)
            .await
            .map_err(|e| format!("Failed to update provider config: {:?}", e))
    }

    pub async fn get_available_models(&self) -> Result<Vec<String>, ApiError> {
        self.provider_manager.get_available_models().await
    }

    pub async fn get_available_models_for_provider(
        &self,
        provider_name: &str,
    ) -> Result<Vec<String>, ApiError> {
        self.provider_manager
            .get_available_models_for_provider(provider_name)
            .await
    }

    /// Set the email service for fetching real emails
    pub fn set_email_service(&mut self, email_service: Arc<super::email::EmailService>) {
        self.email_service = Some(email_service);
    }

    // Clean up old conversations
    #[allow(dead_code)]
    async fn cleanup_old_conversations(&self, conversations: &mut HashMap<String, Conversation>) {
        let now = chrono::Utc::now();
        let mut to_remove = Vec::new();

        // Find conversations older than 24 hours
        for (id, convo) in conversations.iter() {
            if (now - convo.last_activity).num_hours() > 24 {
                to_remove.push(id.clone());
            }
        }

        // Remove old conversations
        for id in to_remove {
            conversations.remove(&id);
            debug!("Removed old conversation: {}", id);
        }
    }
}
