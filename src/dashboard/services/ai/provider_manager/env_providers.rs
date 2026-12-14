// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The AI providers that are read from the environment in the common way,
//! one list entry each. `init.rs` reads the list; to add such a provider,
//! add an entry here. The order of the list matters: two providers with the
//! same priority stay in list order.

use super::*;
use crate::dashboard::services::ai::provider::morpheus;

/// Model name for a server that decides for itself which model is loaded.
const SERVER_LOADED_MODEL: &str = "local";

/// Builds a provider's adapter from the value of its switch variable, the
/// shared HTTP client and the provider's model.
type AdapterBuilder = fn(String, Client, String) -> Arc<dyn AiProvider>;

/// The variable that switches a provider on when it is set.
pub(super) enum Switch {
    /// An API key, which is kept in the provider's configuration.
    ApiKey(&'static str),
    /// The base URL of a local server, which needs no API key.
    BaseUrl(&'static str),
}

impl Switch {
    pub(super) fn var(&self) -> &'static str {
        match self {
            Switch::ApiKey(var) | Switch::BaseUrl(var) => var,
        }
    }

    /// The API key to keep in the configuration, given the variable's value.
    pub(super) fn api_key(&self, value: &str) -> Option<String> {
        match self {
            Switch::ApiKey(_) => Some(value.to_string()),
            Switch::BaseUrl(_) => None,
        }
    }
}

/// Where a provider's model name comes from.
pub(super) enum ModelSource {
    /// A variable that must be set: without it the provider is skipped, and
    /// the warning names the provider as `skipped_as`.
    EnvVar {
        var: &'static str,
        skipped_as: &'static str,
    },
    /// Always this name; nothing is read.
    Fixed(&'static str),
}

/// The optional variables that hold a provider's token limit and temperature.
pub(super) struct TuningVars {
    pub(super) max_tokens: &'static str,
    pub(super) temperature: &'static str,
}

pub(super) struct EnvProvider {
    pub(super) name: &'static str,
    pub(super) provider_type: ProviderType,
    /// Lower number = higher priority.
    pub(super) priority: u32,
    pub(super) switch: Switch,
    pub(super) model: ModelSource,
    /// `None` for a provider whose token limit and temperature are not read.
    pub(super) tuning: Option<TuningVars>,
    /// The provider's name in the "Initialized ... provider" log line.
    pub(super) label: &'static str,
    pub(super) adapter: AdapterBuilder,
}

pub(super) const ENV_PROVIDERS: &[EnvProvider] = &[
    EnvProvider {
        name: "openai",
        provider_type: ProviderType::OpenAI,
        priority: 1,
        switch: Switch::ApiKey("OPENAI_API_KEY"),
        model: ModelSource::EnvVar {
            var: "OPENAI_MODEL",
            skipped_as: "OpenAI",
        },
        tuning: Some(TuningVars {
            max_tokens: "OPENAI_MAX_TOKENS",
            temperature: "OPENAI_TEMPERATURE",
        }),
        label: "OpenAI",
        adapter: |api_key, client, _| Arc::new(OpenAiAdapter::new(api_key, client)),
    },
    EnvProvider {
        name: "openrouter",
        provider_type: ProviderType::OpenRouter,
        priority: 2,
        switch: Switch::ApiKey("OPENROUTER_API_KEY"),
        model: ModelSource::EnvVar {
            var: "OPENROUTER_MODEL",
            skipped_as: "OpenRouter",
        },
        tuning: Some(TuningVars {
            max_tokens: "OPENROUTER_MAX_TOKENS",
            temperature: "OPENROUTER_TEMPERATURE",
        }),
        label: "OpenRouter",
        adapter: |api_key, client, _| Arc::new(OpenRouterAdapter::new(api_key, client)),
    },
    EnvProvider {
        name: "morpheus",
        provider_type: ProviderType::Morpheus,
        priority: 3,
        // The node user's password; the node URL and user are read by the adapter.
        switch: Switch::ApiKey(morpheus::NODE_PASSWORD_VAR),
        model: ModelSource::EnvVar {
            var: morpheus::MODEL_ID_VAR,
            skipped_as: "Morpheus",
        },
        tuning: Some(TuningVars {
            max_tokens: "MORPHEUS_MAX_TOKENS",
            temperature: "MORPHEUS_TEMPERATURE",
        }),
        label: "Morpheus",
        adapter: |api_key, client, model| {
            Arc::new(MorpheusAdapter::new(api_key, client).with_model(model))
        },
    },
    EnvProvider {
        name: "ollama",
        provider_type: ProviderType::Ollama,
        priority: 4,
        switch: Switch::BaseUrl("OLLAMA_BASE_URL"),
        model: ModelSource::EnvVar {
            var: "OLLAMA_MODEL",
            skipped_as: "Ollama",
        },
        tuning: Some(TuningVars {
            max_tokens: "OLLAMA_MAX_TOKENS",
            temperature: "OLLAMA_TEMPERATURE",
        }),
        label: "Ollama",
        adapter: |base_url, client, model| {
            Arc::new(OllamaAdapter::new(base_url, client).with_model(model))
        },
    },
    EnvProvider {
        name: "llamacpp",
        provider_type: ProviderType::LlamaCpp,
        priority: 5,
        switch: Switch::BaseUrl("LLAMACPP_BASE_URL"),
        model: ModelSource::Fixed(SERVER_LOADED_MODEL),
        tuning: Some(TuningVars {
            max_tokens: "LLAMACPP_MAX_TOKENS",
            temperature: "LLAMACPP_TEMPERATURE",
        }),
        label: "llama.cpp",
        adapter: |base_url, client, _| Arc::new(LlamaCppAdapter::new(base_url, client)),
    },
    EnvProvider {
        name: "lmstudio",
        provider_type: ProviderType::LmStudio,
        priority: 6,
        switch: Switch::BaseUrl("LMSTUDIO_BASE_URL"),
        model: ModelSource::Fixed(SERVER_LOADED_MODEL),
        tuning: Some(TuningVars {
            max_tokens: "LMSTUDIO_MAX_TOKENS",
            temperature: "LMSTUDIO_TEMPERATURE",
        }),
        label: "LM Studio",
        adapter: |base_url, client, _| Arc::new(LmStudioAdapter::new(base_url, client)),
    },
    // Same priority as LM Studio, which stays ahead by coming first here.
    EnvProvider {
        name: "anthropic",
        provider_type: ProviderType::Anthropic,
        priority: 6,
        switch: Switch::ApiKey("ANTHROPIC_API_KEY"),
        model: ModelSource::EnvVar {
            var: "ANTHROPIC_MODEL",
            skipped_as: "Anthropic",
        },
        tuning: None,
        label: "Anthropic Claude",
        adapter: |api_key, client, _| Arc::new(AnthropicAdapter::new(api_key, client)),
    },
    EnvProvider {
        name: "deepseek",
        provider_type: ProviderType::DeepSeek,
        priority: 7,
        switch: Switch::ApiKey("DEEPSEEK_API_KEY"),
        model: ModelSource::EnvVar {
            var: "DEEPSEEK_MODEL",
            skipped_as: "DeepSeek",
        },
        tuning: None,
        label: "DeepSeek",
        adapter: |api_key, client, _| Arc::new(DeepSeekAdapter::new(api_key, client)),
    },
    EnvProvider {
        name: "xai",
        provider_type: ProviderType::XAI,
        priority: 8,
        switch: Switch::ApiKey("XAI_API_KEY"),
        model: ModelSource::EnvVar {
            var: "XAI_MODEL",
            skipped_as: "xAI",
        },
        tuning: None,
        label: "xAI (Grok)",
        adapter: |api_key, client, _| Arc::new(XAIAdapter::new(api_key, client)),
    },
    EnvProvider {
        name: "gemini",
        provider_type: ProviderType::Gemini,
        priority: 9,
        switch: Switch::ApiKey("GEMINI_API_KEY"),
        model: ModelSource::EnvVar {
            var: "GEMINI_MODEL",
            skipped_as: "Gemini",
        },
        tuning: None,
        label: "Google Gemini",
        adapter: |api_key, client, _| Arc::new(GeminiAdapter::new(api_key, client)),
    },
    EnvProvider {
        name: "mistral",
        provider_type: ProviderType::Mistral,
        priority: 10,
        switch: Switch::ApiKey("MISTRAL_API_KEY"),
        model: ModelSource::EnvVar {
            var: "MISTRAL_MODEL",
            skipped_as: "Mistral",
        },
        tuning: None,
        label: "Mistral AI",
        adapter: |api_key, client, _| Arc::new(MistralAdapter::new(api_key, client)),
    },
    EnvProvider {
        name: "together",
        provider_type: ProviderType::Together,
        priority: 11,
        switch: Switch::ApiKey("TOGETHER_API_KEY"),
        model: ModelSource::EnvVar {
            var: "TOGETHER_MODEL",
            skipped_as: "Together",
        },
        tuning: None,
        label: "Together AI",
        adapter: |api_key, client, _| Arc::new(TogetherAdapter::new(api_key, client)),
    },
];
