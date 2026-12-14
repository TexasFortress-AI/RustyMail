// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What `init_from_env` does for each provider that a single variable
//! switches on, written down by reading the function one block at a time.
//! Azure and the mock provider follow rules of their own and are spelled out
//! in the tests instead.

use rustymail::dashboard::services::ai::provider_manager::ProviderType;

pub enum Model {
    /// Read from `var`; when that is unset the provider is skipped and
    /// `skipped_log` is written as a warning.
    FromVar {
        var: &'static str,
        skipped_log: &'static str,
    },
    /// Always `model`. `unread_var` is the variable one would expect to
    /// change it, which is not read.
    Fixed {
        model: &'static str,
        unread_var: &'static str,
    },
}

/// How the adapter registered under the provider's name can be told apart
/// from every other adapter without a network.
pub enum Adapter {
    /// Asked for its models, it fails with a message that starts like this.
    FailsAs(&'static str),
    /// Refuses before sending anything, with a message that starts like this.
    RefusedAs(&'static str),
    /// Anthropic's adapter answers from a fixed list and sends nothing.
    ClaudeList,
}

pub struct EnvProvider {
    pub name: &'static str,
    pub provider_type: ProviderType,
    pub priority: u32,
    /// Setting this variable switches the provider on.
    pub switch_var: &'static str,
    /// Whether the switch variable's value is kept as the provider's API key
    /// (otherwise it is a base URL and no key is kept).
    pub switch_is_api_key: bool,
    pub model: Model,
    pub max_tokens_var: &'static str,
    pub temperature_var: &'static str,
    /// Whether the two variables above are read at all.
    pub reads_tuning: bool,
    pub started_log: &'static str,
    pub adapter: Adapter,
}

pub const OPENAI: EnvProvider = EnvProvider {
    name: "openai",
    provider_type: ProviderType::OpenAI,
    priority: 1,
    switch_var: "OPENAI_API_KEY",
    switch_is_api_key: true,
    model: Model::FromVar {
        var: "OPENAI_MODEL",
        skipped_log: "OPENAI_API_KEY is set but OPENAI_MODEL is not - skipping OpenAI provider",
    },
    max_tokens_var: "OPENAI_MAX_TOKENS",
    temperature_var: "OPENAI_TEMPERATURE",
    reads_tuning: true,
    started_log: "Initialized OpenAI provider",
    adapter: Adapter::FailsAs("OpenAI models: "),
};

pub const OPENROUTER: EnvProvider = EnvProvider {
    name: "openrouter",
    provider_type: ProviderType::OpenRouter,
    priority: 2,
    switch_var: "OPENROUTER_API_KEY",
    switch_is_api_key: true,
    model: Model::FromVar {
        var: "OPENROUTER_MODEL",
        skipped_log:
            "OPENROUTER_API_KEY is set but OPENROUTER_MODEL is not - skipping OpenRouter provider",
    },
    max_tokens_var: "OPENROUTER_MAX_TOKENS",
    temperature_var: "OPENROUTER_TEMPERATURE",
    reads_tuning: true,
    started_log: "Initialized OpenRouter provider",
    adapter: Adapter::FailsAs("OpenRouter models: "),
};

pub const MORPHEUS: EnvProvider = EnvProvider {
    name: "morpheus",
    provider_type: ProviderType::Morpheus,
    priority: 3,
    switch_var: "MORPHEUS_NODE_PASSWORD",
    switch_is_api_key: true,
    model: Model::FromVar {
        var: "MORPHEUS_MODEL_ID",
        skipped_log:
            "MORPHEUS_NODE_PASSWORD is set but MORPHEUS_MODEL_ID is not - skipping Morpheus provider",
    },
    max_tokens_var: "MORPHEUS_MAX_TOKENS",
    temperature_var: "MORPHEUS_TEMPERATURE",
    reads_tuning: true,
    started_log: "Initialized Morpheus provider",
    // The sandbox points MORPHEUS_NODE_URL nowhere: the TEE adapter refuses it.
    adapter: Adapter::RefusedAs("MORPHEUS_NODE_URL must be the Morpheus node on this machine"),
};

pub const OLLAMA: EnvProvider = EnvProvider {
    name: "ollama",
    provider_type: ProviderType::Ollama,
    priority: 4,
    switch_var: "OLLAMA_BASE_URL",
    switch_is_api_key: false,
    model: Model::FromVar {
        var: "OLLAMA_MODEL",
        skipped_log: "OLLAMA_BASE_URL is set but OLLAMA_MODEL is not - skipping Ollama provider",
    },
    max_tokens_var: "OLLAMA_MAX_TOKENS",
    temperature_var: "OLLAMA_TEMPERATURE",
    reads_tuning: true,
    started_log: "Initialized Ollama provider",
    adapter: Adapter::FailsAs("Ollama models: "),
};

pub const LLAMACPP: EnvProvider = EnvProvider {
    name: "llamacpp",
    provider_type: ProviderType::LlamaCpp,
    priority: 5,
    switch_var: "LLAMACPP_BASE_URL",
    switch_is_api_key: false,
    model: Model::Fixed {
        model: "local",
        unread_var: "LLAMACPP_MODEL",
    },
    max_tokens_var: "LLAMACPP_MAX_TOKENS",
    temperature_var: "LLAMACPP_TEMPERATURE",
    reads_tuning: true,
    started_log: "Initialized llama.cpp provider",
    adapter: Adapter::FailsAs("llama.cpp models: "),
};

pub const LMSTUDIO: EnvProvider = EnvProvider {
    name: "lmstudio",
    provider_type: ProviderType::LmStudio,
    priority: 6,
    switch_var: "LMSTUDIO_BASE_URL",
    switch_is_api_key: false,
    model: Model::Fixed {
        model: "local",
        unread_var: "LMSTUDIO_MODEL",
    },
    max_tokens_var: "LMSTUDIO_MAX_TOKENS",
    temperature_var: "LMSTUDIO_TEMPERATURE",
    reads_tuning: true,
    started_log: "Initialized LM Studio provider",
    adapter: Adapter::FailsAs("LM Studio models: "),
};

/// Shares priority 6 with LM Studio.
pub const ANTHROPIC: EnvProvider = EnvProvider {
    name: "anthropic",
    provider_type: ProviderType::Anthropic,
    priority: 6,
    switch_var: "ANTHROPIC_API_KEY",
    switch_is_api_key: true,
    model: Model::FromVar {
        var: "ANTHROPIC_MODEL",
        skipped_log:
            "ANTHROPIC_API_KEY is set but ANTHROPIC_MODEL is not - skipping Anthropic provider",
    },
    max_tokens_var: "ANTHROPIC_MAX_TOKENS",
    temperature_var: "ANTHROPIC_TEMPERATURE",
    reads_tuning: false,
    started_log: "Initialized Anthropic Claude provider",
    adapter: Adapter::ClaudeList,
};

pub const DEEPSEEK: EnvProvider = EnvProvider {
    name: "deepseek",
    provider_type: ProviderType::DeepSeek,
    priority: 7,
    switch_var: "DEEPSEEK_API_KEY",
    switch_is_api_key: true,
    model: Model::FromVar {
        var: "DEEPSEEK_MODEL",
        skipped_log:
            "DEEPSEEK_API_KEY is set but DEEPSEEK_MODEL is not - skipping DeepSeek provider",
    },
    max_tokens_var: "DEEPSEEK_MAX_TOKENS",
    temperature_var: "DEEPSEEK_TEMPERATURE",
    reads_tuning: false,
    started_log: "Initialized DeepSeek provider",
    adapter: Adapter::FailsAs("DeepSeek models: "),
};

pub const XAI: EnvProvider = EnvProvider {
    name: "xai",
    provider_type: ProviderType::XAI,
    priority: 8,
    switch_var: "XAI_API_KEY",
    switch_is_api_key: true,
    model: Model::FromVar {
        var: "XAI_MODEL",
        skipped_log: "XAI_API_KEY is set but XAI_MODEL is not - skipping xAI provider",
    },
    max_tokens_var: "XAI_MAX_TOKENS",
    temperature_var: "XAI_TEMPERATURE",
    reads_tuning: false,
    started_log: "Initialized xAI (Grok) provider",
    adapter: Adapter::FailsAs("xAI models: "),
};

pub const GEMINI: EnvProvider = EnvProvider {
    name: "gemini",
    provider_type: ProviderType::Gemini,
    priority: 9,
    switch_var: "GEMINI_API_KEY",
    switch_is_api_key: true,
    model: Model::FromVar {
        var: "GEMINI_MODEL",
        skipped_log: "GEMINI_API_KEY is set but GEMINI_MODEL is not - skipping Gemini provider",
    },
    max_tokens_var: "GEMINI_MAX_TOKENS",
    temperature_var: "GEMINI_TEMPERATURE",
    reads_tuning: false,
    started_log: "Initialized Google Gemini provider",
    adapter: Adapter::FailsAs("Gemini models: "),
};

pub const MISTRAL: EnvProvider = EnvProvider {
    name: "mistral",
    provider_type: ProviderType::Mistral,
    priority: 10,
    switch_var: "MISTRAL_API_KEY",
    switch_is_api_key: true,
    model: Model::FromVar {
        var: "MISTRAL_MODEL",
        skipped_log: "MISTRAL_API_KEY is set but MISTRAL_MODEL is not - skipping Mistral provider",
    },
    max_tokens_var: "MISTRAL_MAX_TOKENS",
    temperature_var: "MISTRAL_TEMPERATURE",
    reads_tuning: false,
    started_log: "Initialized Mistral AI provider",
    adapter: Adapter::FailsAs("Mistral models: "),
};

pub const TOGETHER: EnvProvider = EnvProvider {
    name: "together",
    provider_type: ProviderType::Together,
    priority: 11,
    switch_var: "TOGETHER_API_KEY",
    switch_is_api_key: true,
    model: Model::FromVar {
        var: "TOGETHER_MODEL",
        skipped_log:
            "TOGETHER_API_KEY is set but TOGETHER_MODEL is not - skipping Together provider",
    },
    max_tokens_var: "TOGETHER_MAX_TOKENS",
    temperature_var: "TOGETHER_TEMPERATURE",
    reads_tuning: false,
    started_log: "Initialized Together AI provider",
    adapter: Adapter::FailsAs("Together AI models: "),
};

/// In the order `init_from_env` looks at them.
pub const IN_BLOCK_ORDER: [&EnvProvider; 12] = [
    &OPENAI,
    &OPENROUTER,
    &MORPHEUS,
    &OLLAMA,
    &LLAMACPP,
    &LMSTUDIO,
    &ANTHROPIC,
    &DEEPSEEK,
    &XAI,
    &GEMINI,
    &MISTRAL,
    &TOGETHER,
];
