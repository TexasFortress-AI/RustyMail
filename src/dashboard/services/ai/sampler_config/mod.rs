// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// src/dashboard/services/ai/sampler_config/mod.rs
// AI Sampler Configuration Management
// Handles per-model sampler settings with layered configuration:
//   1. Database (per-model overrides via Web UI) - highest priority
//   2. Environment variables (deployment-time defaults)
//   3. Code defaults (fallback)

use crate::api::errors::ApiError;
use log::{debug, error, info};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, SqlitePool};

mod presets;
mod storage;

pub use presets::*;
pub use storage::*;

/// Database row for ai_sampler_configs table
/// Used internally for SQLx queries (derives FromRow)
#[derive(Debug, FromRow)]
struct SamplerConfigRow {
    id: i64,
    provider: String,
    model_name: String,
    temperature: Option<f64>,
    top_p: Option<f64>,
    top_k: Option<i32>,
    min_p: Option<f64>,
    typical_p: Option<f64>,
    repeat_penalty: Option<f64>,
    num_ctx: Option<i32>,
    max_tokens: Option<i32>,
    think_mode: i32,
    stop_sequences: String,
    system_prompt: Option<String>,
    provider_options: String,
    description: Option<String>,
    created_at: Option<String>,
    updated_at: Option<String>,
}

impl SamplerConfigRow {
    /// Convert database row to SamplerConfig
    fn into_config(self) -> SamplerConfig {
        let stop_sequences: Vec<String> =
            serde_json::from_str(&self.stop_sequences).unwrap_or_default();
        let provider_options: serde_json::Value =
            serde_json::from_str(&self.provider_options).unwrap_or_else(|_| serde_json::json!({}));

        SamplerConfig {
            id: Some(self.id),
            provider: self.provider,
            model_name: self.model_name,
            temperature: self.temperature.map(|v| v as f32),
            top_p: self.top_p.map(|v| v as f32),
            top_k: self.top_k,
            min_p: self.min_p.map(|v| v as f32),
            typical_p: self.typical_p.map(|v| v as f32),
            repeat_penalty: self.repeat_penalty.map(|v| v as f32),
            num_ctx: self.num_ctx.map(|v| v as u32),
            max_tokens: self.max_tokens.map(|v| v as u32),
            think_mode: self.think_mode != 0,
            stop_sequences,
            system_prompt: self.system_prompt,
            provider_options,
            description: self.description,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

/// Default sampler values (code fallbacks)
/// These are only used when both DB and env vars are missing
mod defaults {
    pub const TEMPERATURE: f32 = 0.7;
    pub const TOP_P: f32 = 1.0;
    pub const MIN_P: f32 = 0.01;
    pub const REPEAT_PENALTY: f32 = 1.0;
    pub const NUM_CTX: u32 = 8192;
    pub const THINK_MODE: bool = false;
}

/// AI Sampler Configuration for a specific model
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SamplerConfig {
    pub id: Option<i64>,
    pub provider: String,
    pub model_name: String,
    pub temperature: Option<f32>,
    pub top_p: Option<f32>,
    pub top_k: Option<i32>,
    pub min_p: Option<f32>,
    pub typical_p: Option<f32>, // top-n-sigma / tail-free sampling
    pub repeat_penalty: Option<f32>,
    pub num_ctx: Option<u32>,
    pub max_tokens: Option<u32>,
    pub think_mode: bool,
    pub stop_sequences: Vec<String>,
    pub system_prompt: Option<String>, // Custom system prompt override
    pub provider_options: serde_json::Value,
    pub description: Option<String>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

impl SamplerConfig {
    /// Create a new sampler config with provider and model
    pub fn new(provider: impl Into<String>, model_name: impl Into<String>) -> Self {
        Self {
            id: None,
            provider: provider.into(),
            model_name: model_name.into(),
            temperature: None,
            top_p: None,
            top_k: None,
            min_p: None,
            typical_p: None,
            repeat_penalty: None,
            num_ctx: None,
            max_tokens: None,
            think_mode: false,
            stop_sequences: Vec::new(),
            system_prompt: None,
            provider_options: serde_json::json!({}),
            description: None,
            created_at: None,
            updated_at: None,
        }
    }

    /// Load defaults from environment variables
    pub fn from_env_defaults(provider: impl Into<String>, model_name: impl Into<String>) -> Self {
        let mut config = Self::new(provider, model_name);

        // Load from environment variables with code fallbacks
        config.temperature = std::env::var("SAMPLER_DEFAULT_TEMPERATURE")
            .ok()
            .and_then(|v| v.parse().ok())
            .or(Some(defaults::TEMPERATURE));

        config.top_p = std::env::var("SAMPLER_DEFAULT_TOP_P")
            .ok()
            .and_then(|v| v.parse().ok())
            .or(Some(defaults::TOP_P));

        config.top_k = std::env::var("SAMPLER_DEFAULT_TOP_K")
            .ok()
            .and_then(|v| v.parse().ok());

        config.min_p = std::env::var("SAMPLER_DEFAULT_MIN_P")
            .ok()
            .and_then(|v| v.parse().ok())
            .or(Some(defaults::MIN_P));

        config.repeat_penalty = std::env::var("SAMPLER_DEFAULT_REPEAT_PENALTY")
            .ok()
            .and_then(|v| v.parse().ok())
            .or(Some(defaults::REPEAT_PENALTY));

        config.num_ctx = std::env::var("SAMPLER_DEFAULT_NUM_CTX")
            .ok()
            .and_then(|v| v.parse().ok())
            .or(Some(defaults::NUM_CTX));

        config.max_tokens = std::env::var("SAMPLER_DEFAULT_MAX_TOKENS")
            .ok()
            .and_then(|v| v.parse().ok());

        config.think_mode = std::env::var("SAMPLER_DEFAULT_THINK_MODE")
            .ok()
            .map(|v| v.to_lowercase() == "true" || v == "1")
            .unwrap_or(defaults::THINK_MODE);

        config.typical_p = std::env::var("SAMPLER_DEFAULT_TYPICAL_P")
            .ok()
            .and_then(|v| v.parse().ok());

        config.system_prompt = std::env::var("SAMPLER_DEFAULT_SYSTEM_PROMPT").ok();

        config
    }

    /// Get effective temperature (with fallback chain)
    pub fn effective_temperature(&self) -> f32 {
        self.temperature.unwrap_or_else(|| {
            std::env::var("SAMPLER_DEFAULT_TEMPERATURE")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(defaults::TEMPERATURE)
        })
    }

    /// Get effective top_p (with fallback chain)
    pub fn effective_top_p(&self) -> f32 {
        self.top_p.unwrap_or_else(|| {
            std::env::var("SAMPLER_DEFAULT_TOP_P")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(defaults::TOP_P)
        })
    }

    /// Get effective min_p (with fallback chain)
    pub fn effective_min_p(&self) -> f32 {
        self.min_p.unwrap_or_else(|| {
            std::env::var("SAMPLER_DEFAULT_MIN_P")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(defaults::MIN_P)
        })
    }

    /// Get effective repeat_penalty (with fallback chain)
    pub fn effective_repeat_penalty(&self) -> f32 {
        self.repeat_penalty.unwrap_or_else(|| {
            std::env::var("SAMPLER_DEFAULT_REPEAT_PENALTY")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(defaults::REPEAT_PENALTY)
        })
    }

    /// Get effective num_ctx (with fallback chain)
    pub fn effective_num_ctx(&self) -> u32 {
        self.num_ctx.unwrap_or_else(|| {
            std::env::var("SAMPLER_DEFAULT_NUM_CTX")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(defaults::NUM_CTX)
        })
    }

    /// Get effective think_mode (with fallback chain)
    pub fn effective_think_mode(&self) -> bool {
        // For think_mode, DB value takes precedence
        // (think_mode field is never None, it's a bool with default false)
        self.think_mode
    }
}

/// Get current environment defaults (for display in UI)
pub fn get_env_defaults() -> SamplerConfig {
    SamplerConfig::from_env_defaults("env", "defaults")
}

// ============================================================================
// Sampler Configuration Presets
// ============================================================================
// Recommended configurations for popular models based on extensive testing.
// These can be imported into the database via the WebUI.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sampler_config_new() {
        let config = SamplerConfig::new("ollama", "test-model");
        assert_eq!(config.provider, "ollama");
        assert_eq!(config.model_name, "test-model");
        assert!(config.temperature.is_none());
        assert!(!config.think_mode);
    }

    #[test]
    fn test_sampler_config_from_env_defaults() {
        // This test uses code defaults since env vars aren't set
        let config = SamplerConfig::from_env_defaults("ollama", "test-model");
        assert_eq!(config.provider, "ollama");
        assert_eq!(config.effective_temperature(), defaults::TEMPERATURE);
        assert_eq!(config.effective_top_p(), defaults::TOP_P);
        assert_eq!(config.effective_min_p(), defaults::MIN_P);
        assert_eq!(config.effective_repeat_penalty(), defaults::REPEAT_PENALTY);
        assert_eq!(config.effective_num_ctx(), defaults::NUM_CTX);
    }

    #[test]
    fn test_effective_values_with_overrides() {
        let mut config = SamplerConfig::new("ollama", "test-model");
        config.temperature = Some(0.9);
        config.num_ctx = Some(32000);

        assert_eq!(config.effective_temperature(), 0.9);
        assert_eq!(config.effective_num_ctx(), 32000);
        // Other values should still use defaults
        assert_eq!(config.effective_top_p(), defaults::TOP_P);
    }
}
