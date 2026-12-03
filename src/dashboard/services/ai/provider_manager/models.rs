// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Listing models, refreshing them from each provider, and the startup-model rule.

use super::*;

impl ProviderManager {
    // Get available models from the current provider
    pub async fn get_available_models(&self) -> Result<Vec<String>, RestApiError> {
        let current_provider = self.get_current_provider().await;

        match current_provider {
            Some(provider) => provider.get_available_models().await,
            None => Err(RestApiError::UnprocessableEntity {
                message: "No provider currently selected".to_string(),
            }),
        }
    }

    // Get available models for a specific provider by name
    pub async fn get_available_models_for_provider(
        &self,
        provider_name: &str,
    ) -> Result<Vec<String>, RestApiError> {
        let providers = self.providers.read().await;

        match providers.get(provider_name) {
            Some(provider) => provider.get_available_models().await,
            None => Err(RestApiError::UnprocessableEntity {
                message: format!("Provider '{}' not found", provider_name),
            }),
        }
    }

    // Give each provider a model: the configured one stays (a server may not
    // list every model it serves); only a provider with no model takes the
    // server's first.
    pub async fn update_models_from_api(&mut self) -> Result<(), RestApiError> {
        let mut updated_configs = Vec::new();

        // Get current configs
        let configs = self.configs.read().await.clone();

        for config in configs {
            // Skip mock provider
            if config.provider_type == ProviderType::Mock {
                updated_configs.push(config);
                continue;
            }

            // Get provider and fetch available models
            let providers = self.providers.read().await;
            if let Some(provider) = providers.get(&config.name) {
                match provider.get_available_models().await {
                    Ok(models) => updated_configs.push(with_startup_model(config, &models)),
                    Err(e) => {
                        warn!(
                            "Failed to fetch models for provider {}: {:?}",
                            config.name, e
                        );
                        // Keep original config if model fetching fails
                        updated_configs.push(config);
                    }
                }
            } else {
                updated_configs.push(config);
            }
        }

        // Update configs
        *self.configs.write().await = updated_configs;
        Ok(())
    }
}

/// `config` with the model it starts with, given the models its server lists.
fn with_startup_model(mut config: ProviderConfig, listed: &[String]) -> ProviderConfig {
    if !config.model.is_empty() && !listed.contains(&config.model) {
        warn!(
            "{} does not list the configured model {}; using it anyway",
            config.name, config.model
        );
    }
    match startup_model(&config.model, listed) {
        Some(first_model) => {
            info!(
                "Updated {} provider to use model: {}",
                config.name, first_model
            );
            config.model = first_model;
        }
        None if config.model.is_empty() => {
            warn!("No models available for provider: {}", config.name)
        }
        None => {}
    }
    config
}

/// The model a provider should start with, when it needs one: a provider
/// with a configured model keeps it (None); one without takes the first the
/// server lists.
pub fn startup_model(configured: &str, listed: &[String]) -> Option<String> {
    if configured.is_empty() {
        listed.first().cloned()
    } else {
        None
    }
}
