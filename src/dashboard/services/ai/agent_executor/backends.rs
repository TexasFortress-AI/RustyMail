// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! AgentExecutor: one tool-calling model turn, with Ollama or an OpenAI-compatible server.

use super::*;

impl AgentExecutor {
    /// Call the model with tools available
    pub(super) async fn call_model_with_tools(
        &self,
        config: &ModelConfiguration,
        messages: &[Value],
        tools: &[Value],
        sampler_config: Option<&SamplerConfig>,
    ) -> Result<Value, ApiError> {
        match config.provider.as_str() {
            "ollama" => {
                self.call_ollama_with_tools(config, messages, tools, sampler_config)
                    .await
            }
            "llamacpp" => {
                self.call_openai_compatible_with_tools(
                    config,
                    messages,
                    tools,
                    sampler_config,
                    "LLAMACPP_BASE_URL",
                )
                .await
            }
            "lmstudio" => {
                self.call_openai_compatible_with_tools(
                    config,
                    messages,
                    tools,
                    sampler_config,
                    "LMSTUDIO_BASE_URL",
                )
                .await
            }
            // model_serve's routes own the settings: none are sent.
            model_serve::PROVIDER => {
                self.call_openai_compatible_with_tools(
                    config,
                    messages,
                    tools,
                    None,
                    model_serve::BASE_URL_ENV,
                )
                .await
            }
            provider => {
                error!(
                    "Unsupported provider for tool calling: {}. Supported providers: {:?}",
                    provider, TOOL_CALLING_PROVIDERS
                );
                Err(ApiError::BadRequest {
                    message: format!(
                        "Unsupported tool-calling provider: '{}'. Supported providers: {}",
                        provider,
                        TOOL_CALLING_PROVIDERS.join(", ")
                    ),
                })
            }
        }
    }

    /// Call Ollama with tool calling enabled using native /api/chat endpoint
    /// Native API has better tool support than the OpenAI-compatible endpoint
    async fn call_ollama_with_tools(
        &self,
        config: &ModelConfiguration,
        messages: &[Value],
        tools: &[Value],
        sampler_config: Option<&SamplerConfig>,
    ) -> Result<Value, ApiError> {
        let base_url = config
            .base_url
            .as_deref()
            .map(|s| s.to_string())
            .or_else(|| std::env::var("OLLAMA_BASE_URL").ok())
            .ok_or_else(|| ApiError::BadRequest {
                message: "OLLAMA_BASE_URL environment variable or base_url config must be set"
                    .to_string(),
            })?;
        let base_url = base_url.as_str();

        // Use native /api/chat endpoint for better tool support
        let url = format!("{}/api/chat", base_url);

        debug!(
            "Calling Ollama native API at {} with model {} and {} tools",
            url,
            config.model_name,
            tools.len()
        );

        // Convert tools from OpenAI format to native Ollama format
        // Native format expects tools directly (same structure but without "type": "function" wrapper)
        let native_tools: Vec<Value> = tools.to_vec();

        // Build request body with sampler config from database if available
        let request_body = if let Some(cfg) = sampler_config {
            info!("Applying sampler config to Ollama tool call: temp={:?}, top_p={:?}, min_p={:?}, num_ctx={:?}, think={}",
                  cfg.temperature, cfg.top_p, cfg.min_p, cfg.num_ctx, cfg.think_mode);
            json!({
                "model": config.model_name,
                "messages": messages,
                "tools": native_tools,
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
                "messages": messages,
                "tools": native_tools,
                "stream": false,
            })
        };

        let response = self
            .http_client
            .post(&url)
            .header("Content-Type", "application/json")
            .json(&with_keep_alive(request_body))
            .timeout(std::time::Duration::from_secs(300)) // 5 minutes for large tool contexts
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
            error!(
                "Ollama native API returned error {}: {}",
                status, error_body
            );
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

        // Native API returns message directly, not in choices array
        // Format: {"message": {"role": "assistant", "content": "...", "tool_calls": [...]}}
        let message = response_body.get("message").ok_or_else(|| {
            error!(
                "Ollama native API response missing 'message' field: {:?}",
                response_body
            );
            ApiError::InternalError {
                message: "Invalid response format from Ollama native API".to_string(),
            }
        })?;

        Ok(message.clone())
    }

    /// Call an OpenAI-compatible API with tool calling (llama.cpp, LM Studio)
    /// These APIs use /v1/chat/completions with OpenAI tool format
    async fn call_openai_compatible_with_tools(
        &self,
        config: &ModelConfiguration,
        messages: &[Value],
        tools: &[Value],
        sampler_config: Option<&SamplerConfig>,
        env_var: &str,
    ) -> Result<Value, ApiError> {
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
            "Calling OpenAI-compatible API at {} with {} tools",
            url,
            tools.len()
        );

        // Build request with sampler config if available
        let mut request_body = if let Some(cfg) = sampler_config {
            info!(
                "Applying sampler config to OpenAI-compatible tool call: temp={:?}, top_p={:?}",
                cfg.temperature, cfg.top_p
            );
            json!({
                "model": config.model_name,
                "messages": messages,
                "tools": tools,
                "stream": false,
                "temperature": cfg.effective_temperature(),
                "top_p": cfg.effective_top_p(),
            })
        } else {
            json!({
                "model": config.model_name,
                "messages": messages,
                "tools": tools,
                "stream": false,
            })
        };

        // Add max_tokens if specified
        if let Some(cfg) = sampler_config {
            if let Some(max_tokens) = cfg.max_tokens {
                request_body["max_tokens"] = json!(max_tokens);
            }
        }

        let response = self
            .http_client
            .post(&url)
            .header("Content-Type", "application/json")
            .json(&request_body)
            .timeout(std::time::Duration::from_secs(300)) // 5 minutes for large tool contexts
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

        // OpenAI format returns: {"choices": [{"message": {"role": "...", "content": "...", "tool_calls": [...]}}]}
        let message = response_body
            .get("choices")
            .and_then(|c| c.get(0))
            .and_then(|c| c.get("message"))
            .ok_or_else(|| {
                error!(
                    "OpenAI-compatible API response missing expected fields: {:?}",
                    response_body
                );
                ApiError::InternalError {
                    message: "Invalid response format from OpenAI-compatible API".to_string(),
                }
            })?;

        Ok(message.clone())
    }
}
