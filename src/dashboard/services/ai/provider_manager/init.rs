// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Reading the AI providers from the environment at startup.

use super::*;

impl ProviderManager {
    // Initialize from environment variables
    pub async fn init_from_env(&mut self) -> Result<(), RestApiError> {
        let mut configs = Vec::new();

        // Check for OpenAI configuration
        if let Ok(api_key) = std::env::var("OPENAI_API_KEY") {
            if let Ok(model) = std::env::var("OPENAI_MODEL") {
                let config = ProviderConfig {
                    name: "openai".to_string(),
                    provider_type: ProviderType::OpenAI,
                    api_key: Some(api_key.clone()),
                    model,
                    max_tokens: std::env::var("OPENAI_MAX_TOKENS")
                        .ok()
                        .and_then(|v| v.parse().ok()),
                    temperature: std::env::var("OPENAI_TEMPERATURE")
                        .ok()
                        .and_then(|v| v.parse().ok()),
                    priority: 1,
                    enabled: true,
                };
                configs.push(config);

                // Create OpenAI provider
                let provider = Arc::new(OpenAiAdapter::new(api_key, self.http_client.clone()));
                self.providers
                    .write()
                    .await
                    .insert("openai".to_string(), provider);
                info!("Initialized OpenAI provider");
            } else {
                warn!("OPENAI_API_KEY is set but OPENAI_MODEL is not - skipping OpenAI provider");
            }
        }

        // Check for OpenRouter configuration
        if let Ok(api_key) = std::env::var("OPENROUTER_API_KEY") {
            if let Ok(model) = std::env::var("OPENROUTER_MODEL") {
                let config = ProviderConfig {
                    name: "openrouter".to_string(),
                    provider_type: ProviderType::OpenRouter,
                    api_key: Some(api_key.clone()),
                    model,
                    max_tokens: std::env::var("OPENROUTER_MAX_TOKENS")
                        .ok()
                        .and_then(|v| v.parse().ok()),
                    temperature: std::env::var("OPENROUTER_TEMPERATURE")
                        .ok()
                        .and_then(|v| v.parse().ok()),
                    priority: 2,
                    enabled: true,
                };
                configs.push(config);

                // Create OpenRouter provider
                let provider = Arc::new(OpenRouterAdapter::new(api_key, self.http_client.clone()));
                self.providers
                    .write()
                    .await
                    .insert("openrouter".to_string(), provider);
                info!("Initialized OpenRouter provider");
            } else {
                warn!("OPENROUTER_API_KEY is set but OPENROUTER_MODEL is not - skipping OpenRouter provider");
            }
        }

        // Check for Morpheus configuration
        if let Ok(api_key) = std::env::var("MORPHEUS_API_KEY") {
            if let Ok(model) = std::env::var("MORPHEUS_MODEL") {
                let config = ProviderConfig {
                    name: "morpheus".to_string(),
                    provider_type: ProviderType::Morpheus,
                    api_key: Some(api_key.clone()),
                    model: model.clone(),
                    max_tokens: std::env::var("MORPHEUS_MAX_TOKENS")
                        .ok()
                        .and_then(|v| v.parse().ok()),
                    temperature: std::env::var("MORPHEUS_TEMPERATURE")
                        .ok()
                        .and_then(|v| v.parse().ok()),
                    priority: 3,
                    enabled: true,
                };
                configs.push(config.clone());

                // Create Morpheus provider
                let provider = Arc::new(
                    MorpheusAdapter::new(api_key, self.http_client.clone()).with_model(model),
                );
                self.providers
                    .write()
                    .await
                    .insert("morpheus".to_string(), provider);
                info!("Initialized Morpheus provider");
            } else {
                warn!("MORPHEUS_API_KEY is set but MORPHEUS_MODEL is not - skipping Morpheus provider");
            }
        }

        // Check for Ollama configuration
        if let Ok(base_url) = std::env::var("OLLAMA_BASE_URL") {
            if let Ok(model) = std::env::var("OLLAMA_MODEL") {
                let config = ProviderConfig {
                    name: "ollama".to_string(),
                    provider_type: ProviderType::Ollama,
                    api_key: None, // Ollama doesn't require an API key for local instances
                    model,
                    max_tokens: std::env::var("OLLAMA_MAX_TOKENS")
                        .ok()
                        .and_then(|v| v.parse().ok()),
                    temperature: std::env::var("OLLAMA_TEMPERATURE")
                        .ok()
                        .and_then(|v| v.parse().ok()),
                    priority: 4,
                    enabled: true,
                };
                configs.push(config.clone());

                // Create Ollama provider with model from env
                let provider = Arc::new(
                    OllamaAdapter::new(base_url, self.http_client.clone()).with_model(config.model),
                );
                self.providers
                    .write()
                    .await
                    .insert("ollama".to_string(), provider);
                info!("Initialized Ollama provider");
            } else {
                warn!("OLLAMA_BASE_URL is set but OLLAMA_MODEL is not - skipping Ollama provider");
            }
        }

        // Check for llama.cpp server configuration
        if let Ok(base_url) = std::env::var("LLAMACPP_BASE_URL") {
            let config = ProviderConfig {
                name: "llamacpp".to_string(),
                provider_type: ProviderType::LlamaCpp,
                api_key: None, // llama.cpp server doesn't require an API key
                model: "local".to_string(), // Model is loaded in server
                max_tokens: std::env::var("LLAMACPP_MAX_TOKENS")
                    .ok()
                    .and_then(|v| v.parse().ok()),
                temperature: std::env::var("LLAMACPP_TEMPERATURE")
                    .ok()
                    .and_then(|v| v.parse().ok()),
                priority: 5,
                enabled: true,
            };
            configs.push(config);

            // Create llama.cpp provider
            let provider = Arc::new(LlamaCppAdapter::new(base_url, self.http_client.clone()));
            self.providers
                .write()
                .await
                .insert("llamacpp".to_string(), provider);
            info!("Initialized llama.cpp provider");
        }

        // Check for LM Studio configuration
        if let Ok(base_url) = std::env::var("LMSTUDIO_BASE_URL") {
            let config = ProviderConfig {
                name: "lmstudio".to_string(),
                provider_type: ProviderType::LmStudio,
                api_key: None,              // LM Studio doesn't require an API key
                model: "local".to_string(), // Model is loaded in LM Studio
                max_tokens: std::env::var("LMSTUDIO_MAX_TOKENS")
                    .ok()
                    .and_then(|v| v.parse().ok()),
                temperature: std::env::var("LMSTUDIO_TEMPERATURE")
                    .ok()
                    .and_then(|v| v.parse().ok()),
                priority: 6,
                enabled: true,
            };
            configs.push(config);

            // Create LM Studio provider
            let provider = Arc::new(LmStudioAdapter::new(base_url, self.http_client.clone()));
            self.providers
                .write()
                .await
                .insert("lmstudio".to_string(), provider);
            info!("Initialized LM Studio provider");
        }

        // Check for Anthropic Claude configuration
        if let Ok(api_key) = std::env::var("ANTHROPIC_API_KEY") {
            if let Ok(model) = std::env::var("ANTHROPIC_MODEL") {
                let config = ProviderConfig {
                    name: "anthropic".to_string(),
                    provider_type: ProviderType::Anthropic,
                    api_key: Some(api_key.clone()),
                    model,
                    max_tokens: None,
                    temperature: None,
                    priority: 6,
                    enabled: true,
                };
                configs.push(config);
                let provider = Arc::new(AnthropicAdapter::new(api_key, self.http_client.clone()));
                self.providers
                    .write()
                    .await
                    .insert("anthropic".to_string(), provider);
                info!("Initialized Anthropic Claude provider");
            } else {
                warn!("ANTHROPIC_API_KEY is set but ANTHROPIC_MODEL is not - skipping Anthropic provider");
            }
        }

        // Check for DeepSeek configuration
        if let Ok(api_key) = std::env::var("DEEPSEEK_API_KEY") {
            if let Ok(model) = std::env::var("DEEPSEEK_MODEL") {
                let config = ProviderConfig {
                    name: "deepseek".to_string(),
                    provider_type: ProviderType::DeepSeek,
                    api_key: Some(api_key.clone()),
                    model,
                    max_tokens: None,
                    temperature: None,
                    priority: 7,
                    enabled: true,
                };
                configs.push(config);
                let provider = Arc::new(DeepSeekAdapter::new(api_key, self.http_client.clone()));
                self.providers
                    .write()
                    .await
                    .insert("deepseek".to_string(), provider);
                info!("Initialized DeepSeek provider");
            } else {
                warn!("DEEPSEEK_API_KEY is set but DEEPSEEK_MODEL is not - skipping DeepSeek provider");
            }
        }

        // Check for xAI (Grok) configuration
        if let Ok(api_key) = std::env::var("XAI_API_KEY") {
            if let Ok(model) = std::env::var("XAI_MODEL") {
                let config = ProviderConfig {
                    name: "xai".to_string(),
                    provider_type: ProviderType::XAI,
                    api_key: Some(api_key.clone()),
                    model,
                    max_tokens: None,
                    temperature: None,
                    priority: 8,
                    enabled: true,
                };
                configs.push(config);
                let provider = Arc::new(XAIAdapter::new(api_key, self.http_client.clone()));
                self.providers
                    .write()
                    .await
                    .insert("xai".to_string(), provider);
                info!("Initialized xAI (Grok) provider");
            } else {
                warn!("XAI_API_KEY is set but XAI_MODEL is not - skipping xAI provider");
            }
        }

        // Check for Google Gemini configuration
        if let Ok(api_key) = std::env::var("GEMINI_API_KEY") {
            if let Ok(model) = std::env::var("GEMINI_MODEL") {
                let config = ProviderConfig {
                    name: "gemini".to_string(),
                    provider_type: ProviderType::Gemini,
                    api_key: Some(api_key.clone()),
                    model,
                    max_tokens: None,
                    temperature: None,
                    priority: 9,
                    enabled: true,
                };
                configs.push(config);
                let provider = Arc::new(GeminiAdapter::new(api_key, self.http_client.clone()));
                self.providers
                    .write()
                    .await
                    .insert("gemini".to_string(), provider);
                info!("Initialized Google Gemini provider");
            } else {
                warn!("GEMINI_API_KEY is set but GEMINI_MODEL is not - skipping Gemini provider");
            }
        }

        // Check for Mistral AI configuration
        if let Ok(api_key) = std::env::var("MISTRAL_API_KEY") {
            if let Ok(model) = std::env::var("MISTRAL_MODEL") {
                let config = ProviderConfig {
                    name: "mistral".to_string(),
                    provider_type: ProviderType::Mistral,
                    api_key: Some(api_key.clone()),
                    model,
                    max_tokens: None,
                    temperature: None,
                    priority: 10,
                    enabled: true,
                };
                configs.push(config);
                let provider = Arc::new(MistralAdapter::new(api_key, self.http_client.clone()));
                self.providers
                    .write()
                    .await
                    .insert("mistral".to_string(), provider);
                info!("Initialized Mistral AI provider");
            } else {
                warn!(
                    "MISTRAL_API_KEY is set but MISTRAL_MODEL is not - skipping Mistral provider"
                );
            }
        }

        // Check for Together AI configuration
        if let Ok(api_key) = std::env::var("TOGETHER_API_KEY") {
            if let Ok(model) = std::env::var("TOGETHER_MODEL") {
                let config = ProviderConfig {
                    name: "together".to_string(),
                    provider_type: ProviderType::Together,
                    api_key: Some(api_key.clone()),
                    model,
                    max_tokens: None,
                    temperature: None,
                    priority: 11,
                    enabled: true,
                };
                configs.push(config);
                let provider = Arc::new(TogetherAdapter::new(api_key, self.http_client.clone()));
                self.providers
                    .write()
                    .await
                    .insert("together".to_string(), provider);
                info!("Initialized Together AI provider");
            } else {
                warn!("TOGETHER_API_KEY is set but TOGETHER_MODEL is not - skipping Together provider");
            }
        }

        // Check for Azure OpenAI configuration
        if let Ok(api_key) = std::env::var("AZURE_OPENAI_API_KEY") {
            // Azure requires endpoint to be set
            if std::env::var("AZURE_OPENAI_ENDPOINT").is_ok() {
                let config = ProviderConfig {
                    name: "azure".to_string(),
                    provider_type: ProviderType::Azure,
                    api_key: Some(api_key.clone()),
                    model: std::env::var("AZURE_OPENAI_DEPLOYMENT")
                        .expect("AZURE_OPENAI_DEPLOYMENT environment variable must be set when using Azure OpenAI provider"),
                    max_tokens: None,
                    temperature: None,
                    priority: 12,
                    enabled: true,
                };
                configs.push(config);
                match AzureOpenAIAdapter::new(api_key, self.http_client.clone()) {
                    Ok(provider) => {
                        self.providers
                            .write()
                            .await
                            .insert("azure".to_string(), Arc::new(provider));
                        info!("Initialized Azure OpenAI provider");
                    }
                    Err(e) => {
                        warn!("Failed to initialize Azure OpenAI provider: {:?}", e);
                    }
                }
            }
        }

        // Always add mock provider as fallback
        let mock_config = ProviderConfig {
            name: "mock".to_string(),
            provider_type: ProviderType::Mock,
            api_key: None,
            model: "mock-model".to_string(),
            max_tokens: None,
            temperature: None,
            priority: 99,
            enabled: true,
        };
        configs.push(mock_config);
        self.providers
            .write()
            .await
            .insert("mock".to_string(), Arc::new(MockAiProvider));
        info!("Initialized Mock provider as fallback");

        // Sort configs by priority
        configs.sort_by_key(|c| c.priority);

        // Set the first enabled provider as current
        if let Some(first_enabled) = configs.iter().find(|c| c.enabled) {
            *self.current_provider.write().await = Some(first_enabled.name.clone());
            info!("Set current provider to: {}", first_enabled.name);
        }

        *self.configs.write().await = configs;

        Ok(())
    }
}
