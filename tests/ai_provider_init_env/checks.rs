// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The checks that hold `init_from_env` to a row of `expected.rs`.

use crate::expected::{Adapter, EnvProvider, Model};
use crate::sandbox::Sandbox;
use log::Level;
use rustymail::api::errors::ApiError;
use rustymail::dashboard::services::ai::provider_manager::{
    ProviderConfig, ProviderManager, ProviderType,
};

pub const MOCK_NAME: &str = "mock";
pub const MOCK_STARTED_LOG: &str = "Initialized Mock provider as fallback";

const MAX_TOKENS_TEXT: &str = "4096";
const MAX_TOKENS: usize = 4096;
const TEMPERATURE_TEXT: &str = "0.25";
const TEMPERATURE: f32 = 0.25;
/// A leading space is enough to stop a number parsing.
const UNPARSEABLE_MAX_TOKENS: &str = " 4096";
const UNPARSEABLE_TEMPERATURE: &str = "warm";
const UNREAD_MODEL: &str = "a-model-nobody-reads";

pub fn info(message: impl Into<String>) -> (Level, String) {
    (Level::Info, message.into())
}

pub fn warning(message: impl Into<String>) -> (Level, String) {
    (Level::Warn, message.into())
}

pub fn made_current(name: &str) -> (Level, String) {
    info(format!("Set current provider to: {name}"))
}

/// The fallback that is always added.
pub fn mock_config() -> ProviderConfig {
    ProviderConfig {
        name: MOCK_NAME.to_string(),
        provider_type: ProviderType::Mock,
        api_key: None,
        model: "mock-model".to_string(),
        max_tokens: None,
        temperature: None,
        priority: 99,
        enabled: true,
    }
}

pub async fn init() -> ProviderManager {
    let mut manager = ProviderManager::new();
    manager
        .init_from_env()
        .await
        .expect("init_from_env has no failing path");
    manager
}

pub async fn models_of(manager: &ProviderManager, name: &str) -> Vec<String> {
    manager
        .get_available_models_for_provider(name)
        .await
        .expect("this adapter lists its models without a request")
}

pub async fn current_name(manager: &ProviderManager) -> Option<String> {
    manager.get_current_provider_name().await
}

/// Every field of every listed provider, in order.
pub async fn assert_listed(manager: &ProviderManager, expected: &[ProviderConfig], when: &str) {
    let listed = serde_json::to_value(manager.list_providers().await).unwrap();
    let expected = serde_json::to_value(expected).unwrap();
    assert_eq!(listed, expected, "providers listed {when}");
}

pub async fn assert_registered(manager: &ProviderManager, name: &str) {
    let selected = manager.set_current_provider(name.to_string()).await;
    assert!(selected.is_ok(), "{name} should have an adapter registered");
}

pub async fn assert_not_registered(manager: &ProviderManager, name: &str) {
    let selected = manager.set_current_provider(name.to_string()).await;
    assert!(
        selected.is_err(),
        "{name} should have no adapter registered"
    );
}

/// Nothing but the fallback: listed, current, and no adapter under `absent`.
pub async fn assert_only_mock(manager: &ProviderManager, absent: &str, when: &str) {
    assert_listed(manager, &[mock_config()], when).await;
    assert_eq!(
        manager.get_current_provider_name().await.as_deref(),
        Some(MOCK_NAME),
        "current provider {when}"
    );
    assert_not_registered(manager, absent).await;
}

impl EnvProvider {
    pub fn switch_value(&self) -> String {
        format!("{}-switch-value", self.name)
    }

    pub fn model_value(&self) -> String {
        match self.model {
            Model::FromVar { .. } => format!("{}-model-value", self.name),
            Model::Fixed { model, .. } => model.to_string(),
        }
    }

    /// The variable a model is, or would be expected to be, read from.
    fn model_var(&self) -> &'static str {
        match self.model {
            Model::FromVar { var, .. } => var,
            Model::Fixed { unread_var, .. } => unread_var,
        }
    }

    /// Sets everything the provider needs to be registered.
    pub fn switch_on(&self, sandbox: &Sandbox) {
        sandbox.set(self.switch_var, self.switch_value());
        if let Model::FromVar { var, .. } = self.model {
            sandbox.set(var, self.model_value());
        }
    }

    pub fn config(&self, max_tokens: Option<usize>, temperature: Option<f32>) -> ProviderConfig {
        ProviderConfig {
            name: self.name.to_string(),
            provider_type: self.provider_type.clone(),
            api_key: self.switch_is_api_key.then(|| self.switch_value()),
            model: self.model_value(),
            max_tokens,
            temperature,
            priority: self.priority,
            enabled: true,
        }
    }

    fn started_logs(&self) -> [(Level, String); 3] {
        [
            info(self.started_log),
            info(MOCK_STARTED_LOG),
            made_current(self.name),
        ]
    }
}

/// The adapter under the provider's name is that provider's own.
pub async fn assert_own_adapter(manager: &ProviderManager, provider: &EnvProvider) {
    let name = provider.name;
    let answer = manager.get_available_models_for_provider(name).await;
    match provider.adapter {
        Adapter::FailsAs(prefix) => match answer {
            Err(ApiError::ServiceUnavailable { service }) => assert!(
                service.starts_with(prefix),
                "{name}: adapter failed as {service:?}, expected {prefix:?}"
            ),
            other => panic!("{name}: expected its adapter's request to fail, got {other:?}"),
        },
        Adapter::RefusedAs(prefix) => match answer {
            Err(ApiError::UnprocessableEntity { message }) => assert!(
                message.starts_with(prefix),
                "{name}: adapter refused with {message:?}, expected {prefix:?}"
            ),
            other => panic!("{name}: expected its adapter to refuse, got {other:?}"),
        },
        Adapter::ClaudeList => {
            let models = answer.expect("Anthropic's adapter lists models without a request");
            assert!(
                !models.is_empty() && models.iter().all(|model| model.starts_with("claude-")),
                "{name}: expected only Claude models, got {models:?}"
            );
        }
    }
}

/// Switch and model set: listed with today's fields, made current, logged,
/// and registered with its own adapter.
async fn assert_switched_on(provider: &EnvProvider) {
    let name = provider.name;
    let sandbox = Sandbox::new();
    provider.switch_on(&sandbox);
    let manager = init().await;

    assert_eq!(sandbox.take_log(), provider.started_logs(), "{name} on");
    let expected = [provider.config(None, None), mock_config()];
    assert_listed(&manager, &expected, &format!("with {name} on")).await;
    assert_eq!(
        manager.get_current_provider_name().await.as_deref(),
        Some(name)
    );
    assert_eq!(
        manager.get_current_model_name().await,
        Some(provider.model_value())
    );
    assert_own_adapter(&manager, provider).await;
}

/// Switch set, model variable unset: skipped with a warning where the model
/// is read from a variable; registered all the same where it is fixed.
async fn assert_model_rule(provider: &EnvProvider) {
    let name = provider.name;
    let sandbox = Sandbox::new();
    sandbox.set(provider.switch_var, provider.switch_value());
    match provider.model {
        Model::FromVar { skipped_log, .. } => {
            let manager = init().await;
            let expected = [
                warning(skipped_log),
                info(MOCK_STARTED_LOG),
                made_current(MOCK_NAME),
            ];
            assert_eq!(sandbox.take_log(), expected, "{name} without a model");
            assert_only_mock(&manager, name, &format!("with {name} lacking a model")).await;
        }
        Model::Fixed { unread_var, .. } => {
            sandbox.set(unread_var, UNREAD_MODEL);
            let manager = init().await;
            let expected = [provider.config(None, None), mock_config()];
            assert_listed(&manager, &expected, &format!("with {unread_var} set")).await;
        }
    }
}

/// Everything set except the switch: nothing happens and nothing is said.
async fn assert_off_without_switch(provider: &EnvProvider) {
    let name = provider.name;
    let sandbox = Sandbox::new();
    sandbox.set(provider.model_var(), UNREAD_MODEL);
    sandbox.set(provider.max_tokens_var, MAX_TOKENS_TEXT);
    sandbox.set(provider.temperature_var, TEMPERATURE_TEXT);
    let manager = init().await;

    let expected = [info(MOCK_STARTED_LOG), made_current(MOCK_NAME)];
    assert_eq!(sandbox.take_log(), expected, "{name} without its switch");
    assert_only_mock(&manager, name, &format!("with {name} lacking its switch")).await;
}

/// The token limit and temperature variables: parsed where the provider
/// reads them, dropped without a warning when they do not parse, and ignored
/// by the providers that do not read them.
async fn assert_tuning_rule(provider: &EnvProvider) {
    let name = provider.name;
    let sandbox = Sandbox::new();
    provider.switch_on(&sandbox);
    sandbox.set(provider.max_tokens_var, MAX_TOKENS_TEXT);
    sandbox.set(provider.temperature_var, TEMPERATURE_TEXT);
    let tuned = if provider.reads_tuning {
        provider.config(Some(MAX_TOKENS), Some(TEMPERATURE))
    } else {
        provider.config(None, None)
    };
    let manager = init().await;
    assert_listed(
        &manager,
        &[tuned, mock_config()],
        &format!("with {name} tuned"),
    )
    .await;

    sandbox.set(provider.max_tokens_var, UNPARSEABLE_MAX_TOKENS);
    sandbox.set(provider.temperature_var, UNPARSEABLE_TEMPERATURE);
    sandbox.take_log();
    let manager = init().await;
    let untuned = [provider.config(None, None), mock_config()];
    assert_listed(&manager, &untuned, &format!("with {name} mistuned")).await;
    assert_eq!(
        sandbox.take_log(),
        provider.started_logs(),
        "{name} mistuned"
    );
}

/// Every rule `init_from_env` applies to one provider.
pub async fn assert_reads_as_today(provider: &EnvProvider) {
    assert_switched_on(provider).await;
    assert_model_rule(provider).await;
    assert_off_without_switch(provider).await;
    assert_tuning_rule(provider).await;
}
