// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Reading the AI providers from the environment at startup.

use super::env_providers::{EnvProvider, ModelSource, ENV_PROVIDERS};
use super::*;

const AZURE_NAME: &str = "azure";
const AZURE_PRIORITY: u32 = 12;
const AZURE_API_KEY_VAR: &str = "AZURE_OPENAI_API_KEY";
const AZURE_ENDPOINT_VAR: &str = "AZURE_OPENAI_ENDPOINT";
const AZURE_DEPLOYMENT_VAR: &str = "AZURE_OPENAI_DEPLOYMENT";
const AZURE_DEPLOYMENT_REQUIRED: &str =
    "AZURE_OPENAI_DEPLOYMENT environment variable must be set when using Azure OpenAI provider";

const MOCK_NAME: &str = "mock";
const MOCK_MODEL: &str = "mock-model";
const MOCK_PRIORITY: u32 = 99;

impl ProviderManager {
    // Initialize from environment variables
    pub async fn init_from_env(&mut self) -> Result<(), RestApiError> {
        let mut configs = Vec::new();

        for spec in ENV_PROVIDERS {
            if let Some((config, provider)) = read_env_provider(spec, &self.http_client) {
                configs.push(config);
                self.register(spec.name, provider).await;
                info!("Initialized {} provider", spec.label);
            }
        }
        if let Some(config) = self.init_azure_from_env().await {
            configs.push(config);
        }
        configs.push(self.init_mock().await);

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

    async fn register(&self, name: &str, provider: Arc<dyn AiProvider>) {
        self.providers
            .write()
            .await
            .insert(name.to_string(), provider);
    }

    /// Azure OpenAI does not fit the list: it needs an endpoint as well as a
    /// key, takes its model from the deployment variable, and its adapter can
    /// fail to build. Returns its configuration when key and endpoint are set.
    async fn init_azure_from_env(&self) -> Option<ProviderConfig> {
        let api_key = std::env::var(AZURE_API_KEY_VAR).ok()?;
        // Azure requires endpoint to be set
        std::env::var(AZURE_ENDPOINT_VAR).ok()?;
        let config = ProviderConfig {
            name: AZURE_NAME.to_string(),
            provider_type: ProviderType::Azure,
            api_key: Some(api_key.clone()),
            model: std::env::var(AZURE_DEPLOYMENT_VAR).expect(AZURE_DEPLOYMENT_REQUIRED),
            max_tokens: None,
            temperature: None,
            priority: AZURE_PRIORITY,
            enabled: true,
        };
        match AzureOpenAIAdapter::new(api_key, self.http_client.clone()) {
            Ok(provider) => {
                self.register(AZURE_NAME, Arc::new(provider)).await;
                info!("Initialized Azure OpenAI provider");
            }
            Err(e) => {
                warn!("Failed to initialize Azure OpenAI provider: {:?}", e);
            }
        }
        Some(config)
    }

    /// Always add mock provider as fallback
    async fn init_mock(&self) -> ProviderConfig {
        self.register(MOCK_NAME, Arc::new(MockAiProvider)).await;
        info!("Initialized Mock provider as fallback");
        ProviderConfig {
            name: MOCK_NAME.to_string(),
            provider_type: ProviderType::Mock,
            api_key: None,
            model: MOCK_MODEL.to_string(),
            max_tokens: None,
            temperature: None,
            priority: MOCK_PRIORITY,
            enabled: true,
        }
    }
}

/// One listed provider's configuration and adapter, or `None` when its
/// switch variable is unset or its model is missing.
fn read_env_provider(
    spec: &EnvProvider,
    http_client: &Client,
) -> Option<(ProviderConfig, Arc<dyn AiProvider>)> {
    let switch_value = std::env::var(spec.switch.var()).ok()?;
    let model = read_model(spec)?;
    let config = ProviderConfig {
        name: spec.name.to_string(),
        provider_type: spec.provider_type.clone(),
        api_key: spec.switch.api_key(&switch_value),
        model: model.clone(),
        max_tokens: spec.tuning.as_ref().and_then(|t| parsed_env(t.max_tokens)),
        temperature: spec.tuning.as_ref().and_then(|t| parsed_env(t.temperature)),
        priority: spec.priority,
        enabled: true,
    };
    let provider = (spec.adapter)(switch_value, http_client.clone(), model);
    Some((config, provider))
}

/// The provider's model, with a warning when its variable is not set.
fn read_model(spec: &EnvProvider) -> Option<String> {
    match spec.model {
        ModelSource::Fixed(model) => Some(model.to_string()),
        ModelSource::EnvVar { var, skipped_as } => {
            let model = std::env::var(var).ok();
            if model.is_none() {
                warn!(
                    "{} is set but {} is not - skipping {} provider",
                    spec.switch.var(),
                    var,
                    skipped_as
                );
            }
            model
        }
    }
}

/// A variable's value parsed as `T`; `None` when unset or not parseable.
fn parsed_env<T: std::str::FromStr>(var: &str) -> Option<T> {
    std::env::var(var).ok().and_then(|v| v.parse().ok())
}
