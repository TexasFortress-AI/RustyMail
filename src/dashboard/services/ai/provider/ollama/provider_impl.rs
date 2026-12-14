// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! AiProvider for Ollama: listing models and generating responses.

use super::*;

#[async_trait]
impl AiProvider for OllamaAdapter {
    async fn get_available_models(&self) -> Result<Vec<String>, RestApiError> {
        debug!("Fetching available models from Ollama API");

        // Ollama's own list reports each model's capabilities
        let url = format!("{}/api/tags", self.base_url);

        let response = self
            .http_client
            .get(&url)
            .header("Content-Type", "application/json")
            .timeout(get_ai_request_timeout())
            .send()
            .await
            .map_err(|e| RestApiError::ServiceUnavailable {
                service: format!("Ollama models: {}", e),
            })?;

        if !response.status().is_success() {
            let status = response.status();
            let error_body = response
                .text()
                .await
                .unwrap_or_else(|_| "<failed to read error body>".to_string());
            error!(
                "Ollama models API request failed with status {}: {}",
                status, error_body
            );
            return Err(RestApiError::ServiceUnavailable {
                service: format!(
                    "Ollama models API returned error status {}: {}",
                    status, error_body
                ),
            });
        }

        let unreadable = |e: String| RestApiError::UnprocessableEntity {
            message: format!("Failed to deserialize Ollama models response: {}", e),
        };
        let tags = response
            .json::<serde_json::Value>()
            .await
            .map_err(|e| unreadable(e.to_string()))?;
        let models = chat_model_names(&tags).map_err(|e| unreadable(e.to_string()))?;

        debug!("Retrieved {} models from Ollama API", models.len());
        Ok(models)
    }

    async fn generate_response(&self, messages: &[AiChatMessage]) -> Result<String, RestApiError> {
        // Use NATIVE Ollama API for full control over options
        let url = format!("{}/api/chat", self.base_url);

        // Convert messages to Ollama format
        let ollama_messages: Vec<OllamaMessage> =
            messages.iter().map(OllamaMessage::from).collect();

        let request_payload = OllamaNativeChatRequest {
            model: self.model.clone(),
            messages: ollama_messages,
            stream: false,
            options: Some(self.options.clone()),
            keep_alive: configured_keep_alive(),
        };

        info!("Sending request to Ollama native API: base_url={}, model={}, messages_count={}, options={:?}",
              self.base_url, request_payload.model, request_payload.messages.len(), self.options);

        let response = self
            .http_client
            .post(&url)
            .header("Content-Type", "application/json")
            .json(&request_payload)
            .timeout(get_ai_generation_timeout())
            .send()
            .await
            .map_err(|e| RestApiError::ServiceUnavailable {
                service: format!("Ollama: {}", e),
            })?;

        if !response.status().is_success() {
            let status = response.status();
            let error_body = response
                .text()
                .await
                .unwrap_or_else(|_| "<failed to read error body>".to_string());
            error!(
                "Ollama API request failed with status {}: {}",
                status, error_body
            );
            return Err(RestApiError::ServiceUnavailable {
                service: format!(
                    "Ollama API returned error status {}: {}",
                    status, error_body
                ),
            });
        }

        let response_body = response
            .json::<OllamaNativeChatResponse>()
            .await
            .map_err(|e| RestApiError::UnprocessableEntity {
                message: format!("Failed to deserialize Ollama response: {}", e),
            })?;

        if response_body.done {
            info!(
                "Ollama response complete. Tokens: prompt={:?}, eval={:?}",
                response_body.prompt_eval_count, response_body.eval_count
            );
            Ok(response_body.message.content)
        } else {
            warn!("Ollama API response was not marked as done");
            Ok(response_body.message.content)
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

        // Use NATIVE Ollama API for full control over options
        let url = format!("{}/api/chat", self.base_url);

        // Convert messages to Ollama format
        let ollama_messages: Vec<OllamaMessage> =
            messages.iter().map(OllamaMessage::from).collect();

        let request_payload = OllamaNativeChatRequest {
            model: self.model.clone(),
            messages: ollama_messages,
            stream: false,
            options: Some(options.clone()),
            keep_alive: configured_keep_alive(),
        };

        info!("Sending request to Ollama native API with config: base_url={}, model={}, messages_count={}, options={:?}",
              self.base_url, request_payload.model, request_payload.messages.len(), options);

        let response = self
            .http_client
            .post(&url)
            .header("Content-Type", "application/json")
            .json(&request_payload)
            .timeout(get_ai_generation_timeout())
            .send()
            .await
            .map_err(|e| RestApiError::ServiceUnavailable {
                service: format!("Ollama: {}", e),
            })?;

        if !response.status().is_success() {
            let status = response.status();
            let error_body = response
                .text()
                .await
                .unwrap_or_else(|_| "<failed to read error body>".to_string());
            error!(
                "Ollama API request failed with status {}: {}",
                status, error_body
            );
            return Err(RestApiError::ServiceUnavailable {
                service: format!(
                    "Ollama API returned error status {}: {}",
                    status, error_body
                ),
            });
        }

        let response_body = response
            .json::<OllamaNativeChatResponse>()
            .await
            .map_err(|e| RestApiError::UnprocessableEntity {
                message: format!("Failed to deserialize Ollama response: {}", e),
            })?;

        if response_body.done {
            info!(
                "Ollama response complete. Tokens: prompt={:?}, eval={:?}",
                response_body.prompt_eval_count, response_body.eval_count
            );
            Ok(response_body.message.content)
        } else {
            warn!("Ollama API response was not marked as done");
            Ok(response_body.message.content)
        }
    }
}
