// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Azure OpenAI, which follows rules of its own: it needs a key and an
//! endpoint, takes its model from the deployment variable, and panics when
//! that one is missing.

use crate::checks::{
    assert_listed, assert_only_mock, current_name, info, init, made_current, mock_config,
    models_of, MOCK_NAME, MOCK_STARTED_LOG,
};
use crate::sandbox::Sandbox;
use rustymail::dashboard::services::ai::provider_manager::{ProviderConfig, ProviderType};
use serial_test::serial;

pub const AZURE_NAME: &str = "azure";
pub const AZURE_KEY_VAR: &str = "AZURE_OPENAI_API_KEY";
pub const AZURE_ENDPOINT_VAR: &str = "AZURE_OPENAI_ENDPOINT";
pub const AZURE_DEPLOYMENT_VAR: &str = "AZURE_OPENAI_DEPLOYMENT";
pub const AZURE_KEY: &str = "azure-key-value";
const AZURE_ENDPOINT: &str = "azure-endpoint-value";
pub const AZURE_DEPLOYMENT: &str = "azure-deployment-value";
pub const AZURE_STARTED_LOG: &str = "Initialized Azure OpenAI provider";

pub fn azure_config(api_key: &str, deployment: &str) -> ProviderConfig {
    ProviderConfig {
        name: AZURE_NAME.to_string(),
        provider_type: ProviderType::Azure,
        api_key: Some(api_key.to_string()),
        model: deployment.to_string(),
        max_tokens: None,
        temperature: None,
        priority: 12,
        enabled: true,
    }
}

pub fn switch_azure_on(sandbox: &Sandbox) {
    sandbox.set(AZURE_KEY_VAR, AZURE_KEY);
    sandbox.set(AZURE_ENDPOINT_VAR, AZURE_ENDPOINT);
    sandbox.set(AZURE_DEPLOYMENT_VAR, AZURE_DEPLOYMENT);
}

#[tokio::test]
#[serial]
async fn azure_is_on_with_key_endpoint_and_deployment() {
    let sandbox = Sandbox::new();
    switch_azure_on(&sandbox);
    let manager = init().await;

    let expected = [
        info(AZURE_STARTED_LOG),
        info(MOCK_STARTED_LOG),
        made_current(AZURE_NAME),
    ];
    assert_eq!(sandbox.take_log(), expected);
    let listed = [azure_config(AZURE_KEY, AZURE_DEPLOYMENT), mock_config()];
    assert_listed(&manager, &listed, "with Azure on").await;
    assert_eq!(current_name(&manager).await.as_deref(), Some(AZURE_NAME));
    assert_eq!(models_of(&manager, AZURE_NAME).await, [AZURE_DEPLOYMENT]);
}

#[tokio::test]
#[serial]
async fn azure_without_an_endpoint_is_skipped_without_a_warning() {
    let sandbox = Sandbox::new();
    sandbox.set(AZURE_KEY_VAR, AZURE_KEY);
    sandbox.set(AZURE_DEPLOYMENT_VAR, AZURE_DEPLOYMENT);
    let manager = init().await;

    let expected = [info(MOCK_STARTED_LOG), made_current(MOCK_NAME)];
    assert_eq!(sandbox.take_log(), expected);
    assert_only_mock(&manager, AZURE_NAME, "with Azure lacking an endpoint").await;
}

#[tokio::test]
#[serial]
async fn azure_without_a_key_is_off() {
    let sandbox = Sandbox::new();
    sandbox.set(AZURE_ENDPOINT_VAR, AZURE_ENDPOINT);
    sandbox.set(AZURE_DEPLOYMENT_VAR, AZURE_DEPLOYMENT);
    let manager = init().await;

    let expected = [info(MOCK_STARTED_LOG), made_current(MOCK_NAME)];
    assert_eq!(sandbox.take_log(), expected);
    assert_only_mock(&manager, AZURE_NAME, "with Azure lacking a key").await;
}

#[tokio::test]
#[serial]
#[should_panic(
    expected = "AZURE_OPENAI_DEPLOYMENT environment variable must be set when using Azure OpenAI provider"
)]
async fn azure_with_key_and_endpoint_but_no_deployment_panics() {
    let sandbox = Sandbox::new();
    sandbox.set(AZURE_KEY_VAR, AZURE_KEY);
    sandbox.set(AZURE_ENDPOINT_VAR, AZURE_ENDPOINT);
    init().await;
}
