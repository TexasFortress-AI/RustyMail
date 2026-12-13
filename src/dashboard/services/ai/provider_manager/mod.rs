// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// src/dashboard/services/ai/provider_manager/mod.rs
// Unified AI Provider Management with dynamic selection and failover

use super::local_only;
use super::model_config::{get_model_config, set_model_config, ModelConfiguration};
use super::provider::{
    model_serve, AiChatMessage, AiProvider, AnthropicAdapter, AzureOpenAIAdapter, DeepSeekAdapter,
    GeminiAdapter, LlamaCppAdapter, LmStudioAdapter, MistralAdapter, MockAiProvider,
    ModelServeAdapter, MorpheusAdapter, OllamaAdapter, OpenAiAdapter, OpenRouterAdapter,
    TogetherAdapter, XAIAdapter,
};
use crate::api::errors::ApiError as RestApiError;
use crate::api::errors::ApiError; // For pattern matching
use log::{debug, error, info, warn};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

mod config_update;
mod conversation;
mod env_providers;
mod generation;
mod init;
mod models;
mod registration;

pub use conversation::*;
pub use models::*;

/// Role constant for chatbot configuration
pub const ROLE_CHATBOT: &str = "chatbot";

// Provider configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    pub name: String,
    pub provider_type: ProviderType,
    pub api_key: Option<String>,
    pub model: String,
    pub max_tokens: Option<usize>,
    pub temperature: Option<f32>,
    pub priority: u32, // Lower number = higher priority
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ProviderType {
    OpenAI,
    OpenRouter,
    Morpheus,
    Ollama,
    LlamaCpp,
    LmStudio,
    /// model_serve: its routes own the inference settings.
    ModelServe,
    Anthropic,
    DeepSeek,
    XAI,
    Gemini,
    Mistral,
    Together,
    Azure,
    Mock,
}

// Provider manager for handling multiple AI providers
#[derive(Clone)]
pub struct ProviderManager {
    providers: Arc<RwLock<HashMap<String, Arc<dyn AiProvider>>>>,
    configs: Arc<RwLock<Vec<ProviderConfig>>>,
    current_provider: Arc<RwLock<Option<String>>>,
    http_client: Client,
}

impl Default for ProviderManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ProviderManager {
    pub fn new() -> Self {
        Self {
            providers: Arc::new(RwLock::new(HashMap::new())),
            configs: Arc::new(RwLock::new(Vec::new())),
            current_provider: Arc::new(RwLock::new(None)),
            http_client: Client::new(),
        }
    }

    // Get current provider
    pub async fn get_current_provider(&self) -> Option<Arc<dyn AiProvider>> {
        let current = self.current_provider.read().await;
        if let Some(name) = current.as_ref() {
            let providers = self.providers.read().await;
            providers.get(name).cloned()
        } else {
            None
        }
    }

    // Set current provider (in-memory only - use set_current_provider_with_persistence to also save to DB)
    pub async fn set_current_provider(&self, name: String) -> Result<(), RestApiError> {
        let providers = self.providers.read().await;
        if !providers.contains_key(&name) {
            return Err(RestApiError::UnprocessableEntity {
                message: format!("Provider '{}' not found", name),
            });
        }
        drop(providers); // Release read lock before write

        *self.current_provider.write().await = Some(name.clone());
        info!("Switched current provider to: {}", name);
        Ok(())
    }

    /// Set current provider AND persist to database with role='chatbot'
    /// This ensures the user's Email Assistant model selection persists across restarts
    pub async fn set_current_provider_with_persistence(
        &self,
        pool: &SqlitePool,
        provider_name: String,
        model_name: String,
    ) -> Result<(), RestApiError> {
        // First validate provider exists
        let providers = self.providers.read().await;
        if !providers.contains_key(&provider_name) {
            return Err(RestApiError::UnprocessableEntity {
                message: format!("Provider '{}' not found", provider_name),
            });
        }
        drop(providers);

        // Update in-memory state
        *self.current_provider.write().await = Some(provider_name.clone());

        // Also update the in-memory config model name
        let mut configs = self.configs.write().await;
        if let Some(config) = configs.iter_mut().find(|c| c.name == provider_name) {
            config.model = model_name.clone();
        }
        drop(configs);

        // Persist to database with role='chatbot'
        let db_config = ModelConfiguration::new(ROLE_CHATBOT, &provider_name, &model_name);
        match set_model_config(pool, &db_config).await {
            Ok(_) => {
                info!(
                    "Persisted chatbot configuration to database: provider={}, model={}",
                    provider_name, model_name
                );
            }
            Err(e) => {
                // Log error but don't fail - in-memory state is already updated
                error!("Failed to persist chatbot configuration to database: {:?}. In-memory state updated.", e);
            }
        }

        info!(
            "Switched current provider to: {} with model: {}",
            provider_name, model_name
        );
        Ok(())
    }

    /// Load chatbot configuration from database and set as current provider
    /// Call this on startup to restore user's saved Email Assistant model selection
    pub async fn load_chatbot_config_from_db(
        &mut self,
        pool: &SqlitePool,
    ) -> Result<bool, RestApiError> {
        match get_model_config(pool, ROLE_CHATBOT).await {
            Ok(config) => {
                info!(
                    "Found saved chatbot configuration: provider={}, model={}",
                    config.provider, config.model_name
                );

                // Check if provider is available
                let providers = self.providers.read().await;
                if providers.contains_key(&config.provider) {
                    drop(providers);

                    // Set as current provider
                    *self.current_provider.write().await = Some(config.provider.clone());

                    // Update model name in configs
                    let mut configs = self.configs.write().await;
                    if let Some(cfg) = configs.iter_mut().find(|c| c.name == config.provider) {
                        cfg.model = config.model_name.clone();
                    }

                    info!(
                        "Restored chatbot provider from database: {}",
                        config.provider
                    );
                    Ok(true)
                } else {
                    warn!("Saved chatbot provider '{}' is not available, using first available provider",
                          config.provider);
                    Ok(false)
                }
            }
            Err(ApiError::NotFound { .. }) => {
                debug!("No saved chatbot configuration found in database");
                Ok(false)
            }
            Err(e) => {
                error!(
                    "Failed to load chatbot configuration from database: {:?}",
                    e
                );
                Err(e)
            }
        }
    }

    // Get current provider name
    pub async fn get_current_provider_name(&self) -> Option<String> {
        self.current_provider.read().await.clone()
    }

    pub async fn get_current_model_name(&self) -> Option<String> {
        let configs = self.configs.read().await;
        let current_name = self.current_provider.read().await.clone()?;

        configs
            .iter()
            .find(|c| c.name == current_name)
            .map(|c| c.model.clone())
    }

    // List available providers
    pub async fn list_providers(&self) -> Vec<ProviderConfig> {
        self.configs.read().await.clone()
    }

    // Enable/disable a provider
    pub async fn set_provider_enabled(
        &self,
        name: &str,
        enabled: bool,
    ) -> Result<(), RestApiError> {
        let mut configs = self.configs.write().await;

        if let Some(config) = configs.iter_mut().find(|c| c.name == name) {
            config.enabled = enabled;
            info!("Provider '{}' enabled: {}", name, enabled);
            Ok(())
        } else {
            Err(RestApiError::UnprocessableEntity {
                message: format!("Provider '{}' not found", name),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_conversation_context() {
        let mut context = ConversationContext::new("test".to_string());

        context.add_message("user".to_string(), "Hello".to_string());
        context.add_message("assistant".to_string(), "Hi there!".to_string());

        assert_eq!(context.messages.len(), 2);
        assert_eq!(context.messages[0].role, "user");
        assert_eq!(context.messages[1].role, "assistant");

        context.set_max_messages(1);
        assert_eq!(context.messages.len(), 1);
        assert_eq!(context.messages[0].role, "assistant");
    }

    #[tokio::test]
    async fn test_conversation_manager() {
        let manager = ConversationManager::new();

        let mut context = manager.get_or_create("session1".to_string()).await;
        context.add_message("user".to_string(), "Test message".to_string());

        manager.update("session1".to_string(), context).await;

        let retrieved = manager.get_or_create("session1".to_string()).await;
        assert_eq!(retrieved.messages.len(), 1);

        manager.remove("session1").await;
        let new_context = manager.get_or_create("session1".to_string()).await;
        assert_eq!(new_context.messages.len(), 0);
    }

    #[tokio::test]
    async fn test_provider_manager_init() {
        let mut manager = ProviderManager::new();

        // This should always succeed as it adds mock provider
        manager.init_from_env().await.unwrap();

        let providers = manager.list_providers().await;
        assert!(!providers.is_empty());

        // Should have at least mock provider
        assert!(providers
            .iter()
            .any(|p| p.provider_type == ProviderType::Mock));
    }
}
