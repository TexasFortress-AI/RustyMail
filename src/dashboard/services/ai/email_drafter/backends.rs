// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! EmailDrafter: generating a draft with Ollama, OpenAI, or an OpenAI-compatible server.

use super::*;

impl EmailDrafter {
    /// Generate text using Ollama
    pub(super) async fn generate_with_ollama(
        &self,
        config: &ModelConfiguration,
        prompt: &str,
        sampler_config: Option<&SamplerConfig>,
    ) -> Result<String, ApiError> {
        let base_url = config
            .base_url
            .as_deref()
            .map(|s| s.to_string())
            .or_else(|| std::env::var("OLLAMA_BASE_URL").ok())
            .ok_or_else(|| ApiError::BadRequest {
                message: "OLLAMA_BASE_URL environment variable or base_url config must be set"
                    .to_string(),
            })?;

        // Use native /api/chat for full sampler control
        let url = format!("{}/api/chat", base_url);

        debug!(
            "Calling Ollama native API at {} with model {}",
            url, config.model_name
        );

        // Build request with sampler config from database if available
        let request_body = if let Some(cfg) = sampler_config {
            info!("Applying sampler config to drafting: temp={:?}, top_p={:?}, min_p={:?}, num_ctx={:?}",
                  cfg.temperature, cfg.top_p, cfg.min_p, cfg.num_ctx);
            json!({
                "model": config.model_name,
                "messages": [
                    {
                        "role": "user",
                        "content": prompt
                    }
                ],
                "stream": false,
                "options": {
                    "temperature": cfg.effective_temperature(),
                    "top_p": cfg.effective_top_p(),
                    "top_k": cfg.top_k,
                    "min_p": cfg.effective_min_p(),
                    "repeat_penalty": cfg.effective_repeat_penalty(),
                    "num_ctx": cfg.effective_num_ctx(),
                    "think": cfg.effective_think_mode(),
                }
            })
        } else {
            json!({
                "model": config.model_name,
                "messages": [
                    {
                        "role": "user",
                        "content": prompt
                    }
                ],
                "stream": false,
                "options": {
                    "temperature": 0.7,
                }
            })
        };

        let response = self
            .http_client
            .post(&url)
            .header("Content-Type", "application/json")
            .json(&with_keep_alive(request_body))
            .timeout(std::time::Duration::from_secs(120)) // Longer timeout for generation
            .send()
            .await
            .map_err(|e| {
                error!("Failed to call Ollama API: {}", e);
                ApiError::ServiceUnavailable {
                    service: format!("Ollama API: {}", e),
                }
            })?;

        if !response.status().is_success() {
            let status = response.status();
            let error_body = response
                .text()
                .await
                .unwrap_or_else(|_| "<failed to read error>".to_string());
            error!("Ollama API returned error {}: {}", status, error_body);
            return Err(ApiError::ServiceUnavailable {
                service: format!("Ollama returned status {}: {}", status, error_body),
            });
        }

        let response_body: Value = response.json().await.map_err(|e| {
            error!("Failed to parse Ollama response: {}", e);
            ApiError::InternalError {
                message: format!("Failed to parse response: {}", e),
            }
        })?;

        // Native API returns: {"message": {"role": "assistant", "content": "..."}}
        let content = response_body
            .get("message")
            .and_then(|m| m.get("content"))
            .and_then(|c| c.as_str())
            .ok_or_else(|| {
                error!(
                    "Ollama native API response missing expected content field: {:?}",
                    response_body
                );
                ApiError::InternalError {
                    message: "Invalid response format from Ollama native API".to_string(),
                }
            })?;

        debug!(
            "Successfully generated draft with {} characters",
            content.len()
        );
        Ok(content.to_string())
    }

    /// Generate text using OpenAI
    pub(super) async fn generate_with_openai(
        &self,
        config: &ModelConfiguration,
        prompt: &str,
        sampler_config: Option<&SamplerConfig>,
    ) -> Result<String, ApiError> {
        let base_url = config
            .base_url
            .as_deref()
            .map(|s| s.to_string())
            .or_else(|| std::env::var("OPENAI_BASE_URL").ok())
            .ok_or_else(|| ApiError::BadRequest {
                message: "OPENAI_BASE_URL environment variable or base_url config must be set"
                    .to_string(),
            })?;
        let url = format!("{}/chat/completions", base_url);

        let api_key = config
            .api_key
            .as_deref()
            .ok_or_else(|| ApiError::BadRequest {
                message: "OpenAI API key not configured".to_string(),
            })?;

        debug!("Calling OpenAI API with model {}", config.model_name);

        // Apply sampler config if available (OpenAI supports temperature, top_p, max_tokens)
        let temperature = sampler_config
            .map(|c| c.effective_temperature())
            .unwrap_or(0.7);
        let top_p = sampler_config.and_then(|c| c.top_p);

        let mut request_body = json!({
            "model": config.model_name,
            "messages": [
                {
                    "role": "user",
                    "content": prompt
                }
            ],
            "temperature": temperature,
        });

        // Add optional parameters if present in sampler config
        if let Some(p) = top_p {
            request_body["top_p"] = json!(p);
        }
        if let Some(cfg) = sampler_config {
            if let Some(max) = cfg.max_tokens {
                request_body["max_tokens"] = json!(max);
            }
        }

        let response = self
            .http_client
            .post(&url)
            .header("Content-Type", "application/json")
            .header("Authorization", format!("Bearer {}", api_key))
            .json(&request_body)
            .timeout(std::time::Duration::from_secs(60))
            .send()
            .await
            .map_err(|e| {
                error!("Failed to call OpenAI API: {}", e);
                ApiError::ServiceUnavailable {
                    service: format!("OpenAI API: {}", e),
                }
            })?;

        if !response.status().is_success() {
            let status = response.status();
            let error_body = response
                .text()
                .await
                .unwrap_or_else(|_| "<failed to read error>".to_string());
            error!("OpenAI API returned error {}: {}", status, error_body);
            return Err(ApiError::ServiceUnavailable {
                service: format!("OpenAI returned status {}: {}", status, error_body),
            });
        }

        let response_body: Value = response.json().await.map_err(|e| {
            error!("Failed to parse OpenAI response: {}", e);
            ApiError::InternalError {
                message: format!("Failed to parse response: {}", e),
            }
        })?;

        // Extract the generated text
        let content = response_body
            .get("choices")
            .and_then(|c| c.get(0))
            .and_then(|c| c.get("message"))
            .and_then(|m| m.get("content"))
            .and_then(|c| c.as_str())
            .ok_or_else(|| {
                error!("OpenAI response missing expected content field");
                ApiError::InternalError {
                    message: "Invalid response format from OpenAI".to_string(),
                }
            })?;

        debug!(
            "Successfully generated draft with {} characters",
            content.len()
        );
        Ok(content.to_string())
    }

    /// Generate text using OpenAI-compatible API (llama.cpp, LM Studio)
    pub(super) async fn generate_with_openai_compatible(
        &self,
        config: &ModelConfiguration,
        prompt: &str,
        sampler_config: Option<&SamplerConfig>,
        env_var: &str,
    ) -> Result<String, ApiError> {
        let base_url = config
            .base_url
            .as_deref()
            .map(|s| s.to_string())
            .or_else(|| std::env::var(env_var).ok())
            .ok_or_else(|| ApiError::BadRequest {
                message: format!(
                    "{} environment variable or base_url config must be set",
                    env_var
                ),
            })?;

        let url = format!("{}/v1/chat/completions", base_url);

        debug!(
            "Calling OpenAI-compatible API at {} with model {}",
            url, config.model_name
        );

        // Apply sampler config if available; a server that owns its settings
        // gets none, not even a default temperature.
        let temperature = (!model_serve::server_owns_settings(&config.provider)).then(|| {
            sampler_config
                .map(|c| c.effective_temperature())
                .unwrap_or(0.7)
        });
        let top_p = sampler_config.and_then(|c| c.top_p);
        let min_p = sampler_config.and_then(|c| c.min_p);

        let mut request_body = json!({
            "model": config.model_name,
            "messages": [
                {
                    "role": "user",
                    "content": prompt
                }
            ],
            "stream": false,
        });
        if let Some(temperature) = temperature {
            request_body["temperature"] = json!(temperature);
        }

        // Add optional parameters if present
        if let Some(p) = top_p {
            request_body["top_p"] = json!(p);
        }
        if let Some(p) = min_p {
            request_body["min_p"] = json!(p);
        }
        if let Some(cfg) = sampler_config {
            if let Some(max) = cfg.max_tokens {
                request_body["max_tokens"] = json!(max);
            }
            if let Some(rp) = cfg.repeat_penalty {
                request_body["repeat_penalty"] = json!(rp);
            }
        }

        let response = self
            .http_client
            .post(&url)
            .header("Content-Type", "application/json")
            .json(&request_body)
            .timeout(std::time::Duration::from_secs(120)) // Longer timeout for local models
            .send()
            .await
            .map_err(|e| {
                error!("Failed to call OpenAI-compatible API: {}", e);
                ApiError::ServiceUnavailable {
                    service: format!("OpenAI-compatible API: {}", e),
                }
            })?;

        if !response.status().is_success() {
            let status = response.status();
            let error_body = response
                .text()
                .await
                .unwrap_or_else(|_| "<failed to read error>".to_string());
            error!(
                "OpenAI-compatible API returned error {}: {}",
                status, error_body
            );
            return Err(ApiError::ServiceUnavailable {
                service: format!(
                    "OpenAI-compatible API returned status {}: {}",
                    status, error_body
                ),
            });
        }

        let response_body: Value = response.json().await.map_err(|e| {
            error!("Failed to parse OpenAI-compatible response: {}", e);
            ApiError::InternalError {
                message: format!("Failed to parse response: {}", e),
            }
        })?;

        // OpenAI-compatible format: {"choices": [{"message": {"content": "..."}}]}
        let content = response_body
            .get("choices")
            .and_then(|c| c.get(0))
            .and_then(|c| c.get("message"))
            .and_then(|m| m.get("content"))
            .and_then(|c| c.as_str())
            .ok_or_else(|| {
                error!(
                    "OpenAI-compatible API response missing expected content field: {:?}",
                    response_body
                );
                ApiError::InternalError {
                    message: "Invalid response format from OpenAI-compatible API".to_string(),
                }
            })?;

        debug!(
            "Successfully generated draft with {} characters",
            content.len()
        );
        Ok(content.to_string())
    }
}
