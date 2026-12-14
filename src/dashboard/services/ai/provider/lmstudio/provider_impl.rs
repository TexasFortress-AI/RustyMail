// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! AiProvider for LM Studio: listing models and generating responses.

use super::*;

#[async_trait]
impl AiProvider for LmStudioAdapter {
    async fn get_available_models(&self) -> Result<Vec<String>, RestApiError> {
        debug!("Fetching available models from LM Studio server");

        let url = format!("{}/v1/models", self.base_url);

        let response = self
            .http_client
            .get(&url)
            .header("Content-Type", "application/json")
            .timeout(get_ai_request_timeout())
            .send()
            .await
            .map_err(|e| RestApiError::ServiceUnavailable {
                service: format!("LM Studio models: {}", e),
            })?;

        if !response.status().is_success() {
            let status = response.status();
            let error_body = response
                .text()
                .await
                .unwrap_or_else(|_| "<failed to read error body>".to_string());
            error!(
                "LM Studio models API request failed with status {}: {}",
                status, error_body
            );
            return Err(RestApiError::ServiceUnavailable {
                service: format!(
                    "LM Studio models API returned error status {}: {}",
                    status, error_body
                ),
            });
        }

        let response_body = response
            .json::<LmStudioModelsResponse>()
            .await
            .map_err(|e| RestApiError::UnprocessableEntity {
                message: format!("Failed to deserialize LM Studio models response: {}", e),
            })?;

        let models: Vec<String> = response_body
            .data
            .into_iter()
            .map(|model| model.id)
            .collect();

        debug!("Retrieved {} models from LM Studio server", models.len());
        Ok(models)
    }

    async fn generate_response(&self, messages: &[AiChatMessage]) -> Result<String, RestApiError> {
        let url = format!("{}/v1/chat/completions", self.base_url);

        // Convert messages to LM Studio format
        let lmstudio_messages: Vec<LmStudioMessage> =
            messages.iter().map(LmStudioMessage::from).collect();

        let request_payload = LmStudioChatRequest {
            messages: lmstudio_messages,
            temperature: self.options.temperature,
            top_p: self.options.top_p,
            top_k: self.options.top_k,
            min_p: self.options.min_p,
            repeat_penalty: self.options.repeat_penalty,
            frequency_penalty: self.options.frequency_penalty,
            presence_penalty: self.options.presence_penalty,
            max_tokens: self.options.max_tokens,
            stop: self.options.stop.clone(),
            seed: self.options.seed,
            stream: false,
        };

        info!("Sending request to LM Studio server: base_url={}, messages_count={}, temp={:?}, min_p={:?}",
              self.base_url, request_payload.messages.len(), self.options.temperature, self.options.min_p);

        let response = self
            .http_client
            .post(&url)
            .header("Content-Type", "application/json")
            .json(&request_payload)
            .timeout(get_ai_generation_timeout())
            .send()
            .await
            .map_err(|e| RestApiError::ServiceUnavailable {
                service: format!("LM Studio: {}", e),
            })?;

        if !response.status().is_success() {
            let status = response.status();
            let error_body = response
                .text()
                .await
                .unwrap_or_else(|_| "<failed to read error body>".to_string());
            error!(
                "LM Studio API request failed with status {}: {}",
                status, error_body
            );
            return Err(RestApiError::ServiceUnavailable {
                service: format!(
                    "LM Studio API returned error status {}: {}",
                    status, error_body
                ),
            });
        }

        let response_body = response.json::<LmStudioChatResponse>().await.map_err(|e| {
            RestApiError::UnprocessableEntity {
                message: format!("Failed to deserialize LM Studio response: {}", e),
            }
        })?;

        if let Some(choice) = response_body.choices.first() {
            if let Some(usage) = &response_body.usage {
                info!(
                    "LM Studio response complete. Tokens: prompt={:?}, completion={:?}, total={:?}",
                    usage.prompt_tokens, usage.completion_tokens, usage.total_tokens
                );
            }
            Ok(choice.message.content.clone())
        } else {
            warn!("LM Studio API response did not contain any choices");
            Err(RestApiError::UnprocessableEntity {
                message: "LM Studio response was empty or missing choices".to_string(),
            })
        }
    }

    async fn generate_response_with_config(
        &self,
        messages: &[AiChatMessage],
        config: Option<&SamplerConfig>,
    ) -> Result<String, RestApiError> {
        // Use database config if provided, otherwise fall back to self.options
        let options = match config {
            Some(cfg) => {
                info!(
                    "Using sampler config from database for {}/{}",
                    cfg.provider, cfg.model_name
                );
                Self::sampler_config_to_options(cfg)
            }
            None => {
                debug!("No sampler config provided, using default options");
                self.options.clone()
            }
        };

        let url = format!("{}/v1/chat/completions", self.base_url);

        // Convert messages to LM Studio format
        let lmstudio_messages: Vec<LmStudioMessage> =
            messages.iter().map(LmStudioMessage::from).collect();

        let request_payload = LmStudioChatRequest {
            messages: lmstudio_messages,
            temperature: options.temperature,
            top_p: options.top_p,
            top_k: options.top_k,
            min_p: options.min_p,
            repeat_penalty: options.repeat_penalty,
            frequency_penalty: options.frequency_penalty,
            presence_penalty: options.presence_penalty,
            max_tokens: options.max_tokens,
            stop: options.stop.clone(),
            seed: options.seed,
            stream: false,
        };

        info!("Sending request to LM Studio server with config: base_url={}, messages_count={}, temp={:?}, min_p={:?}",
              self.base_url, request_payload.messages.len(), options.temperature, options.min_p);

        let response = self
            .http_client
            .post(&url)
            .header("Content-Type", "application/json")
            .json(&request_payload)
            .timeout(get_ai_generation_timeout())
            .send()
            .await
            .map_err(|e| RestApiError::ServiceUnavailable {
                service: format!("LM Studio: {}", e),
            })?;

        if !response.status().is_success() {
            let status = response.status();
            let error_body = response
                .text()
                .await
                .unwrap_or_else(|_| "<failed to read error body>".to_string());
            error!(
                "LM Studio API request failed with status {}: {}",
                status, error_body
            );
            return Err(RestApiError::ServiceUnavailable {
                service: format!(
                    "LM Studio API returned error status {}: {}",
                    status, error_body
                ),
            });
        }

        let response_body = response.json::<LmStudioChatResponse>().await.map_err(|e| {
            RestApiError::UnprocessableEntity {
                message: format!("Failed to deserialize LM Studio response: {}", e),
            }
        })?;

        if let Some(choice) = response_body.choices.first() {
            if let Some(usage) = &response_body.usage {
                info!(
                    "LM Studio response complete. Tokens: prompt={:?}, completion={:?}, total={:?}",
                    usage.prompt_tokens, usage.completion_tokens, usage.total_tokens
                );
            }
            Ok(choice.message.content.clone())
        } else {
            warn!("LM Studio API response did not contain any choices");
            Err(RestApiError::UnprocessableEntity {
                message: "LM Studio response was empty or missing choices".to_string(),
            })
        }
    }
}
