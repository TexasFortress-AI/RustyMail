// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Generating responses, and the guard that keeps mail on local models.

use super::*;

impl ProviderManager {
    // Generate response using ONLY the current selected provider - NO FALLBACKS
    pub async fn generate_response(
        &self,
        messages: &[AiChatMessage],
    ) -> Result<String, RestApiError> {
        // Use ONLY the current provider - no fallbacks
        if let Some(current_provider) = self.get_current_provider().await {
            let current_name = self
                .get_current_provider_name()
                .await
                .unwrap_or_else(|| "unknown".to_string());
            self.ensure_provider_is_local(&current_name).await?;
            info!(
                "Using provider: {} with model: {}",
                current_name,
                self.get_current_model_name()
                    .await
                    .unwrap_or_else(|| "unknown".to_string())
            );

            match current_provider.generate_response(messages).await {
                Ok(response) => {
                    info!("Successfully got response from provider: {}", current_name);
                    return Ok(response);
                }
                Err(e) => {
                    error!("Provider {} failed: {}. NO FALLBACK - user must select different provider.", current_name, e);
                    return Err(RestApiError::ServiceUnavailable {
                        service: format!(
                            "Provider '{}' failed: {}. Please select a different provider.",
                            current_name, e
                        ),
                    });
                }
            }
        }

        error!("No provider selected");
        Err(RestApiError::ServiceUnavailable {
            service: "No AI provider selected. Please select a provider first.".to_string(),
        })
    }

    // Generate response with specific provider and model
    pub async fn generate_response_with_override(
        &self,
        messages: &[AiChatMessage],
        provider_name: Option<String>,
        model_name: Option<String>,
    ) -> Result<String, RestApiError> {
        // If no override specified, use default generation
        if provider_name.is_none() && model_name.is_none() {
            return self.generate_response(messages).await;
        }

        // If provider override specified, use that provider
        if let Some(provider_name) = provider_name {
            self.ensure_provider_is_local(&provider_name).await?;
            let providers = self.providers.read().await;
            if let Some(provider) = providers.get(&provider_name) {
                // If model override specified, create a new provider instance with that model
                let provider_to_use = if let Some(ref model_override) = model_name {
                    // For Morpheus, we can update the model
                    if provider_name == "morpheus" {
                        if let Ok(api_key) = std::env::var(
                            crate::dashboard::services::ai::provider::morpheus::NODE_PASSWORD_VAR,
                        ) {
                            Arc::new(
                                crate::dashboard::services::ai::provider::morpheus::MorpheusAdapter::new(
                                    api_key,
                                    self.http_client.clone(),
                                )
                                .with_model(model_override.clone()),
                            )
                        } else {
                            provider.clone()
                        }
                    } else {
                        // For other providers, we'd need similar logic
                        provider.clone()
                    }
                } else {
                    provider.clone()
                };

                info!(
                    "Using override provider: {} with model: {}",
                    provider_name,
                    model_name.as_deref().unwrap_or("default")
                );

                match provider_to_use.generate_response(messages).await {
                    Ok(response) => {
                        info!(
                            "Successfully got response from override provider: {}",
                            provider_name
                        );
                        return Ok(response);
                    }
                    Err(e) => {
                        error!("Override provider {} failed: {}", provider_name, e);
                        return Err(RestApiError::ServiceUnavailable {
                            service: format!("Provider '{}' failed: {}", provider_name, e),
                        });
                    }
                }
            } else {
                return Err(RestApiError::NotFound {
                    resource: format!("Provider '{}' not found", provider_name),
                });
            }
        }

        // If only model override specified, use current provider with new model
        self.generate_response(messages).await
    }

    /// Refuse to send a prompt (which carries email content) to a provider
    /// that is not local, however it was registered.
    async fn ensure_provider_is_local(&self, name: &str) -> Result<(), RestApiError> {
        let configs = self.configs.read().await;
        let config = configs.iter().find(|c| c.name == name).ok_or_else(|| {
            RestApiError::UnprocessableEntity {
                message: format!("AI provider '{}' is not registered", name),
            }
        })?;
        local_only::ensure_local_type(&config.provider_type)
            .map_err(|message| RestApiError::UnprocessableEntity { message })
    }
}
