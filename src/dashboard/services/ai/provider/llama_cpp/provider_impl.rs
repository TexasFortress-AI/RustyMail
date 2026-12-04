// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! AiProvider for llama.cpp: listing models and generating responses.

use super::*;

#[async_trait]
impl AiProvider for LlamaCppAdapter {
    async fn get_available_models(&self) -> Result<Vec<String>, RestApiError> {
        debug!("Fetching available models from llama.cpp server");

        let url = format!("{}/v1/models", self.base_url);

        let response = self
            .http_client
            .get(&url)
            .header("Content-Type", "application/json")
            .timeout(get_ai_request_timeout())
            .send()
            .await
            .map_err(|e| RestApiError::ServiceUnavailable {
                service: format!("llama.cpp models: {}", e),
            })?;

        if !response.status().is_success() {
            let status = response.status();
            let error_body = response
                .text()
                .await
                .unwrap_or_else(|_| "<failed to read error body>".to_string());
            error!(
                "llama.cpp models API request failed with status {}: {}",
                status, error_body
            );
            return Err(RestApiError::ServiceUnavailable {
                service: format!(
                    "llama.cpp models API returned error status {}: {}",
                    status, error_body
                ),
            });
        }

        let response_body = response
            .json::<LlamaCppModelsResponse>()
            .await
            .map_err(|e| RestApiError::UnprocessableEntity {
                message: format!("Failed to deserialize llama.cpp models response: {}", e),
            })?;

        let models: Vec<String> = response_body
            .data
            .into_iter()
            .map(|model| model.id)
            .collect();

        debug!("Retrieved {} models from llama.cpp server", models.len());
        Ok(models)
    }

    async fn generate_response(&self, messages: &[AiChatMessage]) -> Result<String, RestApiError> {
        // llama.cpp server uses OpenAI-compatible chat completions endpoint
        let url = format!("{}/v1/chat/completions", self.base_url);

        // Convert messages to llama.cpp format
        let llama_messages: Vec<LlamaCppMessage> =
            messages.iter().map(LlamaCppMessage::from).collect();

        let request_payload = LlamaCppChatRequest {
            messages: llama_messages,
            temperature: self.options.temperature,
            top_p: self.options.top_p,
            top_k: self.options.top_k,
            min_p: self.options.min_p,
            repeat_penalty: self.options.repeat_penalty,
            n_predict: self.options.n_predict,
            stop: self.options.stop.clone(),
            seed: self.options.seed,
            cache_prompt: self.options.cache_prompt,
            stream: false,
        };

        info!("Sending request to llama.cpp server: base_url={}, messages_count={}, temp={:?}, min_p={:?}",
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
                service: format!("llama.cpp: {}", e),
            })?;

        if !response.status().is_success() {
            let status = response.status();
            let error_body = response
                .text()
                .await
                .unwrap_or_else(|_| "<failed to read error body>".to_string());
            error!(
                "llama.cpp API request failed with status {}: {}",
                status, error_body
            );
            return Err(RestApiError::ServiceUnavailable {
                service: format!(
                    "llama.cpp API returned error status {}: {}",
                    status, error_body
                ),
            });
        }

        let response_body = response.json::<LlamaCppChatResponse>().await.map_err(|e| {
            RestApiError::UnprocessableEntity {
                message: format!("Failed to deserialize llama.cpp response: {}", e),
            }
        })?;

        if let Some(choice) = response_body.choices.first() {
            if let Some(usage) = &response_body.usage {
                info!(
                    "llama.cpp response complete. Tokens: prompt={:?}, completion={:?}, total={:?}",
                    usage.prompt_tokens, usage.completion_tokens, usage.total_tokens
                );
            }
            Ok(choice.message.content.clone())
        } else {
            warn!("llama.cpp API response did not contain any choices");
            Err(RestApiError::UnprocessableEntity {
                message: "llama.cpp response was empty or missing choices".to_string(),
            })
        }
    }

    async fn generate_response_with_config(
        &self,
        messages: &[AiChatMessage],
        config: Option<&SamplerConfig>,
    ) -> Result<String, RestApiError> {
        // Use database config if provided, otherwise fall back to self.options
        let (temperature, top_p, top_k, min_p, repeat_penalty, n_predict, stop) = match config {
            Some(cfg) => {
                info!(
                    "Using sampler config from database for {}/{}",
                    cfg.provider, cfg.model_name
                );
                Self::sampler_config_to_request_options(cfg)
            }
            None => {
                debug!("No sampler config provided, using default options");
                (
                    self.options.temperature,
                    self.options.top_p,
                    self.options.top_k,
                    self.options.min_p,
                    self.options.repeat_penalty,
                    self.options.n_predict,
                    self.options.stop.clone(),
                )
            }
        };

        // llama.cpp server uses OpenAI-compatible chat completions endpoint
        let url = format!("{}/v1/chat/completions", self.base_url);

        // Convert messages to llama.cpp format
        let llama_messages: Vec<LlamaCppMessage> =
            messages.iter().map(LlamaCppMessage::from).collect();

        let request_payload = LlamaCppChatRequest {
            messages: llama_messages,
            temperature,
            top_p,
            top_k,
            min_p,
            repeat_penalty,
            n_predict,
            stop,
            seed: self.options.seed,
            cache_prompt: self.options.cache_prompt,
            stream: false,
        };

        info!("Sending request to llama.cpp server with config: base_url={}, messages_count={}, temp={:?}, min_p={:?}",
              self.base_url, request_payload.messages.len(), temperature, min_p);

        let response = self
            .http_client
            .post(&url)
            .header("Content-Type", "application/json")
            .json(&request_payload)
            .timeout(get_ai_generation_timeout())
            .send()
            .await
            .map_err(|e| RestApiError::ServiceUnavailable {
                service: format!("llama.cpp: {}", e),
            })?;

        if !response.status().is_success() {
            let status = response.status();
            let error_body = response
                .text()
                .await
                .unwrap_or_else(|_| "<failed to read error body>".to_string());
            error!(
                "llama.cpp API request failed with status {}: {}",
                status, error_body
            );
            return Err(RestApiError::ServiceUnavailable {
                service: format!(
                    "llama.cpp API returned error status {}: {}",
                    status, error_body
                ),
            });
        }

        let response_body = response.json::<LlamaCppChatResponse>().await.map_err(|e| {
            RestApiError::UnprocessableEntity {
                message: format!("Failed to deserialize llama.cpp response: {}", e),
            }
        })?;

        if let Some(choice) = response_body.choices.first() {
            if let Some(usage) = &response_body.usage {
                info!(
                    "llama.cpp response complete. Tokens: prompt={:?}, completion={:?}, total={:?}",
                    usage.prompt_tokens, usage.completion_tokens, usage.total_tokens
                );
            }
            Ok(choice.message.content.clone())
        } else {
            warn!("llama.cpp API response did not contain any choices");
            Err(RestApiError::UnprocessableEntity {
                message: "llama.cpp response was empty or missing choices".to_string(),
            })
        }
    }
}
