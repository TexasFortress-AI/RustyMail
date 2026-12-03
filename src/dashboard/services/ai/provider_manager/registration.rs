// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Adding providers and updating their configuration.

use super::*;

impl ProviderManager {
    // Add a provider with configuration
    pub async fn add_provider(&mut self, config: ProviderConfig) -> Result<(), RestApiError> {
        local_only::ensure_local_type(&config.provider_type)
            .map_err(|message| RestApiError::UnprocessableEntity { message })?;
        let provider: Arc<dyn AiProvider> = match config.provider_type {
            ProviderType::OpenAI => {
                let api_key =
                    config
                        .api_key
                        .as_ref()
                        .ok_or_else(|| RestApiError::UnprocessableEntity {
                            message: "OpenAI provider requires API key".to_string(),
                        })?;
                Arc::new(OpenAiAdapter::new(
                    api_key.clone(),
                    self.http_client.clone(),
                ))
            }
            ProviderType::OpenRouter => {
                let api_key =
                    config
                        .api_key
                        .as_ref()
                        .ok_or_else(|| RestApiError::UnprocessableEntity {
                            message: "OpenRouter provider requires API key".to_string(),
                        })?;
                Arc::new(
                    OpenRouterAdapter::new(api_key.clone(), self.http_client.clone())
                        .with_model(config.model.clone()),
                )
            }
            ProviderType::Morpheus => {
                let api_key =
                    config
                        .api_key
                        .as_ref()
                        .ok_or_else(|| RestApiError::UnprocessableEntity {
                            message: "Morpheus provider requires API key".to_string(),
                        })?;
                Arc::new(
                    MorpheusAdapter::new(api_key.clone(), self.http_client.clone())
                        .with_model(config.model.clone()),
                )
            }
            ProviderType::Ollama => {
                // For Ollama, we need a base URL from environment variable
                let base_url = std::env::var("OLLAMA_BASE_URL")
                    .map_err(|_| RestApiError::UnprocessableEntity {
                        message: "Ollama provider requires OLLAMA_BASE_URL environment variable to be set".to_string()
                    })?;
                Arc::new(
                    OllamaAdapter::new(base_url, self.http_client.clone())
                        .with_model(config.model.clone()),
                )
            }
            ProviderType::LlamaCpp => {
                // For llama.cpp, we need a base URL from environment variable
                let base_url = std::env::var("LLAMACPP_BASE_URL")
                    .map_err(|_| RestApiError::UnprocessableEntity {
                        message: "llama.cpp provider requires LLAMACPP_BASE_URL environment variable to be set".to_string()
                    })?;
                Arc::new(LlamaCppAdapter::new(base_url, self.http_client.clone()))
            }
            ProviderType::ModelServe => {
                let base_url = std::env::var(model_serve::BASE_URL_ENV).map_err(|_| {
                    RestApiError::UnprocessableEntity {
                        message: format!(
                            "model_serve provider requires {} to be set",
                            model_serve::BASE_URL_ENV
                        ),
                    }
                })?;
                Arc::new(ModelServeAdapter::new(
                    base_url,
                    self.http_client.clone(),
                    config.model.clone(),
                ))
            }
            ProviderType::LmStudio => {
                // For LM Studio, we need a base URL from environment variable
                let base_url = std::env::var("LMSTUDIO_BASE_URL")
                    .map_err(|_| RestApiError::UnprocessableEntity {
                        message: "LM Studio provider requires LMSTUDIO_BASE_URL environment variable to be set".to_string()
                    })?;
                Arc::new(LmStudioAdapter::new(base_url, self.http_client.clone()))
            }
            ProviderType::Anthropic => {
                let api_key =
                    config
                        .api_key
                        .as_ref()
                        .ok_or_else(|| RestApiError::UnprocessableEntity {
                            message: "Anthropic provider requires API key".to_string(),
                        })?;
                Arc::new(
                    AnthropicAdapter::new(api_key.clone(), self.http_client.clone())
                        .with_model(config.model.clone()),
                )
            }
            ProviderType::DeepSeek => {
                let api_key =
                    config
                        .api_key
                        .as_ref()
                        .ok_or_else(|| RestApiError::UnprocessableEntity {
                            message: "DeepSeek provider requires API key".to_string(),
                        })?;
                Arc::new(
                    DeepSeekAdapter::new(api_key.clone(), self.http_client.clone())
                        .with_model(config.model.clone()),
                )
            }
            ProviderType::XAI => {
                let api_key =
                    config
                        .api_key
                        .as_ref()
                        .ok_or_else(|| RestApiError::UnprocessableEntity {
                            message: "xAI provider requires API key".to_string(),
                        })?;
                Arc::new(
                    XAIAdapter::new(api_key.clone(), self.http_client.clone())
                        .with_model(config.model.clone()),
                )
            }
            ProviderType::Gemini => {
                let api_key =
                    config
                        .api_key
                        .as_ref()
                        .ok_or_else(|| RestApiError::UnprocessableEntity {
                            message: "Gemini provider requires API key".to_string(),
                        })?;
                Arc::new(
                    GeminiAdapter::new(api_key.clone(), self.http_client.clone())
                        .with_model(config.model.clone()),
                )
            }
            ProviderType::Mistral => {
                let api_key =
                    config
                        .api_key
                        .as_ref()
                        .ok_or_else(|| RestApiError::UnprocessableEntity {
                            message: "Mistral provider requires API key".to_string(),
                        })?;
                Arc::new(
                    MistralAdapter::new(api_key.clone(), self.http_client.clone())
                        .with_model(config.model.clone()),
                )
            }
            ProviderType::Together => {
                let api_key =
                    config
                        .api_key
                        .as_ref()
                        .ok_or_else(|| RestApiError::UnprocessableEntity {
                            message: "Together AI provider requires API key".to_string(),
                        })?;
                Arc::new(
                    TogetherAdapter::new(api_key.clone(), self.http_client.clone())
                        .with_model(config.model.clone()),
                )
            }
            ProviderType::Azure => {
                let api_key =
                    config
                        .api_key
                        .as_ref()
                        .ok_or_else(|| RestApiError::UnprocessableEntity {
                            message: "Azure OpenAI provider requires API key".to_string(),
                        })?;
                AzureOpenAIAdapter::new(api_key.clone(), self.http_client.clone())
                    .map(|adapter| Arc::new(adapter) as Arc<dyn AiProvider>)?
            }
            ProviderType::Mock => Arc::new(MockAiProvider),
        };

        self.providers
            .write()
            .await
            .insert(config.name.clone(), provider);

        let mut configs = self.configs.write().await;
        configs.push(config.clone());
        configs.sort_by_key(|c| c.priority);

        info!("Added provider: {}", config.name);
        Ok(())
    }

    // Update provider configuration
    pub async fn update_provider_config(
        &self,
        name: &str,
        config: ProviderConfig,
    ) -> Result<(), RestApiError> {
        local_only::ensure_local_type(&config.provider_type)
            .map_err(|message| RestApiError::UnprocessableEntity { message })?;
        // Remove old provider
        self.providers.write().await.remove(name);

        // Create new provider with updated config
        let provider: Arc<dyn AiProvider> = match config.provider_type {
            ProviderType::OpenAI => {
                let api_key =
                    config
                        .api_key
                        .as_ref()
                        .ok_or_else(|| RestApiError::UnprocessableEntity {
                            message: "OpenAI provider requires API key".to_string(),
                        })?;
                Arc::new(OpenAiAdapter::new(
                    api_key.clone(),
                    self.http_client.clone(),
                ))
            }
            ProviderType::OpenRouter => {
                let api_key =
                    config
                        .api_key
                        .as_ref()
                        .ok_or_else(|| RestApiError::UnprocessableEntity {
                            message: "OpenRouter provider requires API key".to_string(),
                        })?;
                Arc::new(
                    OpenRouterAdapter::new(api_key.clone(), self.http_client.clone())
                        .with_model(config.model.clone()),
                )
            }
            ProviderType::Morpheus => {
                let api_key =
                    config
                        .api_key
                        .as_ref()
                        .ok_or_else(|| RestApiError::UnprocessableEntity {
                            message: "Morpheus provider requires API key".to_string(),
                        })?;
                Arc::new(
                    MorpheusAdapter::new(api_key.clone(), self.http_client.clone())
                        .with_model(config.model.clone()),
                )
            }
            ProviderType::Ollama => {
                let base_url = std::env::var("OLLAMA_BASE_URL")
                    .map_err(|_| RestApiError::UnprocessableEntity {
                        message: "Ollama provider requires OLLAMA_BASE_URL environment variable to be set".to_string()
                    })?;
                Arc::new(
                    OllamaAdapter::new(base_url, self.http_client.clone())
                        .with_model(config.model.clone()),
                )
            }
            ProviderType::LlamaCpp => {
                let base_url = std::env::var("LLAMACPP_BASE_URL")
                    .map_err(|_| RestApiError::UnprocessableEntity {
                        message: "llama.cpp provider requires LLAMACPP_BASE_URL environment variable to be set".to_string()
                    })?;
                Arc::new(LlamaCppAdapter::new(base_url, self.http_client.clone()))
            }
            ProviderType::ModelServe => {
                let base_url = std::env::var(model_serve::BASE_URL_ENV).map_err(|_| {
                    RestApiError::UnprocessableEntity {
                        message: format!(
                            "model_serve provider requires {} to be set",
                            model_serve::BASE_URL_ENV
                        ),
                    }
                })?;
                Arc::new(ModelServeAdapter::new(
                    base_url,
                    self.http_client.clone(),
                    config.model.clone(),
                ))
            }
            ProviderType::LmStudio => {
                let base_url = std::env::var("LMSTUDIO_BASE_URL")
                    .map_err(|_| RestApiError::UnprocessableEntity {
                        message: "LM Studio provider requires LMSTUDIO_BASE_URL environment variable to be set".to_string()
                    })?;
                Arc::new(LmStudioAdapter::new(base_url, self.http_client.clone()))
            }
            ProviderType::Anthropic => {
                let api_key =
                    config
                        .api_key
                        .as_ref()
                        .ok_or_else(|| RestApiError::UnprocessableEntity {
                            message: "Anthropic provider requires API key".to_string(),
                        })?;
                Arc::new(
                    AnthropicAdapter::new(api_key.clone(), self.http_client.clone())
                        .with_model(config.model.clone()),
                )
            }
            ProviderType::DeepSeek => {
                let api_key =
                    config
                        .api_key
                        .as_ref()
                        .ok_or_else(|| RestApiError::UnprocessableEntity {
                            message: "DeepSeek provider requires API key".to_string(),
                        })?;
                Arc::new(
                    DeepSeekAdapter::new(api_key.clone(), self.http_client.clone())
                        .with_model(config.model.clone()),
                )
            }
            ProviderType::XAI => {
                let api_key =
                    config
                        .api_key
                        .as_ref()
                        .ok_or_else(|| RestApiError::UnprocessableEntity {
                            message: "xAI provider requires API key".to_string(),
                        })?;
                Arc::new(
                    XAIAdapter::new(api_key.clone(), self.http_client.clone())
                        .with_model(config.model.clone()),
                )
            }
            ProviderType::Gemini => {
                let api_key =
                    config
                        .api_key
                        .as_ref()
                        .ok_or_else(|| RestApiError::UnprocessableEntity {
                            message: "Gemini provider requires API key".to_string(),
                        })?;
                Arc::new(
                    GeminiAdapter::new(api_key.clone(), self.http_client.clone())
                        .with_model(config.model.clone()),
                )
            }
            ProviderType::Mistral => {
                let api_key =
                    config
                        .api_key
                        .as_ref()
                        .ok_or_else(|| RestApiError::UnprocessableEntity {
                            message: "Mistral provider requires API key".to_string(),
                        })?;
                Arc::new(
                    MistralAdapter::new(api_key.clone(), self.http_client.clone())
                        .with_model(config.model.clone()),
                )
            }
            ProviderType::Together => {
                let api_key =
                    config
                        .api_key
                        .as_ref()
                        .ok_or_else(|| RestApiError::UnprocessableEntity {
                            message: "Together AI provider requires API key".to_string(),
                        })?;
                Arc::new(
                    TogetherAdapter::new(api_key.clone(), self.http_client.clone())
                        .with_model(config.model.clone()),
                )
            }
            ProviderType::Azure => {
                let api_key =
                    config
                        .api_key
                        .as_ref()
                        .ok_or_else(|| RestApiError::UnprocessableEntity {
                            message: "Azure OpenAI provider requires API key".to_string(),
                        })?;
                AzureOpenAIAdapter::new(api_key.clone(), self.http_client.clone())
                    .map(|adapter| Arc::new(adapter) as Arc<dyn AiProvider>)?
            }
            ProviderType::Mock => Arc::new(MockAiProvider),
        };

        // Add provider to the providers map
        self.providers
            .write()
            .await
            .insert(config.name.clone(), provider);

        // Update configs
        let mut configs = self.configs.write().await;
        // Remove old config
        configs.retain(|c| c.name != name);
        // Add new config
        configs.push(config.clone());
        configs.sort_by_key(|c| c.priority);

        info!("Updated provider: {}", config.name);
        Ok(())
    }
}
