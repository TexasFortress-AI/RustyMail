// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `ProviderManager::init_from_env`, provider by provider: which variables
//! switch each one on, what is listed and registered, which provider becomes
//! current, and every line that is logged.
//!
//! Its own test binary, because the tests change process-wide environment
//! variables and install a process-wide logger; in the `unit` binary both
//! would reach tests that are not marked `#[serial]`.

mod azure;
mod checks;
mod expected;
mod sandbox;

use azure::{
    azure_config, switch_azure_on, AZURE_DEPLOYMENT, AZURE_DEPLOYMENT_VAR, AZURE_ENDPOINT_VAR,
    AZURE_KEY, AZURE_KEY_VAR, AZURE_NAME, AZURE_STARTED_LOG,
};
use checks::{
    assert_listed, assert_only_mock, assert_own_adapter, assert_reads_as_today, assert_registered,
    current_name, info, init, made_current, mock_config, models_of, warning, MOCK_NAME,
    MOCK_STARTED_LOG,
};
use expected::{
    ANTHROPIC, DEEPSEEK, GEMINI, IN_BLOCK_ORDER, LLAMACPP, LMSTUDIO, MISTRAL, MORPHEUS, OLLAMA,
    OPENAI, OPENROUTER, TOGETHER, XAI,
};
use rustymail::dashboard::services::ai::provider_manager::ProviderConfig;
use sandbox::Sandbox;
use serial_test::serial;

#[tokio::test]
#[serial]
async fn openai_is_read_as_today() {
    assert_reads_as_today(&OPENAI).await;
}

#[tokio::test]
#[serial]
async fn openrouter_is_read_as_today() {
    assert_reads_as_today(&OPENROUTER).await;
}

#[tokio::test]
#[serial]
async fn morpheus_is_read_as_today() {
    assert_reads_as_today(&MORPHEUS).await;
}

#[tokio::test]
#[serial]
async fn ollama_is_read_as_today() {
    assert_reads_as_today(&OLLAMA).await;
}

#[tokio::test]
#[serial]
async fn llamacpp_is_read_as_today() {
    assert_reads_as_today(&LLAMACPP).await;
}

#[tokio::test]
#[serial]
async fn lmstudio_is_read_as_today() {
    assert_reads_as_today(&LMSTUDIO).await;
}

#[tokio::test]
#[serial]
async fn anthropic_is_read_as_today() {
    assert_reads_as_today(&ANTHROPIC).await;
}

#[tokio::test]
#[serial]
async fn deepseek_is_read_as_today() {
    assert_reads_as_today(&DEEPSEEK).await;
}

#[tokio::test]
#[serial]
async fn xai_is_read_as_today() {
    assert_reads_as_today(&XAI).await;
}

#[tokio::test]
#[serial]
async fn gemini_is_read_as_today() {
    assert_reads_as_today(&GEMINI).await;
}

#[tokio::test]
#[serial]
async fn mistral_is_read_as_today() {
    assert_reads_as_today(&MISTRAL).await;
}

#[tokio::test]
#[serial]
async fn together_is_read_as_today() {
    assert_reads_as_today(&TOGETHER).await;
}

#[tokio::test]
#[serial]
async fn mock_is_alone_and_current_when_nothing_is_set() {
    let sandbox = Sandbox::new();
    let manager = init().await;

    let expected = [info(MOCK_STARTED_LOG), made_current(MOCK_NAME)];
    assert_eq!(sandbox.take_log(), expected);
    assert_listed(&manager, &[mock_config()], "with nothing set").await;
    assert_eq!(current_name(&manager).await.as_deref(), Some(MOCK_NAME));
    assert_eq!(
        manager.get_current_model_name().await.as_deref(),
        Some("mock-model")
    );
    let models = models_of(&manager, MOCK_NAME).await;
    assert!(models.iter().all(|model| model.starts_with("mock-")));
}

#[tokio::test]
#[serial]
async fn all_providers_are_listed_by_priority_in_block_order() {
    let sandbox = Sandbox::new();
    for provider in IN_BLOCK_ORDER {
        provider.switch_on(&sandbox);
    }
    switch_azure_on(&sandbox);
    let manager = init().await;

    let mut expected_log: Vec<_> = IN_BLOCK_ORDER
        .iter()
        .map(|provider| info(provider.started_log))
        .collect();
    expected_log.extend([
        info(AZURE_STARTED_LOG),
        info(MOCK_STARTED_LOG),
        made_current("openai"),
    ]);
    assert_eq!(sandbox.take_log(), expected_log);

    let listed = manager.list_providers().await;
    let names: Vec<&str> = listed.iter().map(|config| config.name.as_str()).collect();
    let expected_names = [
        "openai",
        "openrouter",
        "morpheus",
        "ollama",
        "llamacpp",
        "lmstudio",
        "anthropic",
        "deepseek",
        "xai",
        "gemini",
        "mistral",
        "together",
        "azure",
        "mock",
    ];
    assert_eq!(names, expected_names);
    let priorities: Vec<u32> = listed.iter().map(|config| config.priority).collect();
    assert_eq!(priorities, [1, 2, 3, 4, 5, 6, 6, 7, 8, 9, 10, 11, 12, 99]);
    assert_eq!(current_name(&manager).await.as_deref(), Some("openai"));

    for provider in IN_BLOCK_ORDER {
        assert_own_adapter(&manager, provider).await;
    }
    assert_eq!(models_of(&manager, AZURE_NAME).await, [AZURE_DEPLOYMENT]);
    assert!(!models_of(&manager, MOCK_NAME).await.is_empty());
}

#[tokio::test]
#[serial]
async fn lmstudio_stays_ahead_of_anthropic_on_their_shared_priority() {
    let sandbox = Sandbox::new();
    ANTHROPIC.switch_on(&sandbox);
    LMSTUDIO.switch_on(&sandbox);
    let manager = init().await;

    assert_eq!(LMSTUDIO.priority, ANTHROPIC.priority);
    let listed = [
        LMSTUDIO.config(None, None),
        ANTHROPIC.config(None, None),
        mock_config(),
    ];
    assert_listed(&manager, &listed, "with LM Studio and Anthropic on").await;
    assert_eq!(current_name(&manager).await.as_deref(), Some(LMSTUDIO.name));
}

#[tokio::test]
#[serial]
async fn the_lowest_priority_number_becomes_current() {
    let sandbox = Sandbox::new();
    TOGETHER.switch_on(&sandbox);
    GEMINI.switch_on(&sandbox);
    OLLAMA.switch_on(&sandbox);
    let manager = init().await;

    let listed = [
        OLLAMA.config(None, None),
        GEMINI.config(None, None),
        TOGETHER.config(None, None),
        mock_config(),
    ];
    assert_listed(&manager, &listed, "with three providers on").await;
    assert_eq!(current_name(&manager).await.as_deref(), Some(OLLAMA.name));
    assert_eq!(
        manager.get_current_model_name().await,
        Some(OLLAMA.model_value())
    );
}

#[tokio::test]
#[serial]
async fn a_second_init_replaces_the_list_and_keeps_earlier_adapters() {
    let sandbox = Sandbox::new();
    OPENAI.switch_on(&sandbox);
    let mut manager = init().await;

    sandbox.unset(OPENAI.switch_var);
    DEEPSEEK.switch_on(&sandbox);
    manager.init_from_env().await.unwrap();

    let listed = [DEEPSEEK.config(None, None), mock_config()];
    assert_listed(&manager, &listed, "after a second init").await;
    assert_eq!(current_name(&manager).await.as_deref(), Some(DEEPSEEK.name));
    // No longer listed, but the adapter from the first init is still there.
    assert_registered(&manager, OPENAI.name).await;
}

#[tokio::test]
#[serial]
async fn empty_values_count_as_set() {
    let sandbox = Sandbox::new();
    sandbox.set("OPENAI_API_KEY", "");
    sandbox.set("OPENAI_MODEL", "");
    sandbox.set("LLAMACPP_BASE_URL", "");
    sandbox.set(AZURE_KEY_VAR, "");
    sandbox.set(AZURE_ENDPOINT_VAR, "");
    sandbox.set(AZURE_DEPLOYMENT_VAR, "");
    let manager = init().await;

    let openai = ProviderConfig {
        api_key: Some(String::new()),
        model: String::new(),
        ..OPENAI.config(None, None)
    };
    let listed = [
        openai,
        LLAMACPP.config(None, None),
        azure_config("", ""),
        mock_config(),
    ];
    assert_listed(&manager, &listed, "with empty values").await;
    for name in [OPENAI.name, LLAMACPP.name, AZURE_NAME] {
        assert_registered(&manager, name).await;
    }
}

#[cfg(unix)]
#[tokio::test]
#[serial]
async fn values_that_are_not_unicode_count_as_unset() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let not_unicode = OsStr::from_bytes(&[0x66, 0x6f, 0x80]);

    let sandbox = Sandbox::new();
    sandbox.set("OPENAI_API_KEY", not_unicode);
    sandbox.set("OPENAI_MODEL", OPENAI.model_value());
    sandbox.set(AZURE_KEY_VAR, AZURE_KEY);
    sandbox.set(AZURE_ENDPOINT_VAR, not_unicode);
    let manager = init().await;
    let quiet = [info(MOCK_STARTED_LOG), made_current(MOCK_NAME)];
    assert_eq!(sandbox.take_log(), quiet);
    assert_only_mock(&manager, OPENAI.name, "with a key that is not Unicode").await;

    sandbox.set("OPENAI_API_KEY", OPENAI.switch_value());
    sandbox.set("OPENAI_MODEL", not_unicode);
    let manager = init().await;
    let skipped = [
        warning("OPENAI_API_KEY is set but OPENAI_MODEL is not - skipping OpenAI provider"),
        info(MOCK_STARTED_LOG),
        made_current(MOCK_NAME),
    ];
    assert_eq!(sandbox.take_log(), skipped);
    assert_only_mock(&manager, OPENAI.name, "with a model that is not Unicode").await;
}
