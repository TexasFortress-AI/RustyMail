// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Mail reaches a Morpheus model only through the owner's own node, only for a
//! `tee`-tagged model, and only inside a session RustyMail opened and confirmed.

mod stub_node;

use rustymail::dashboard::services::ai::provider::morpheus::{MorpheusAdapter, MorpheusNodeConfig};
use rustymail::dashboard::services::ai::provider::{AiChatMessage, AiProvider};
use stub_node::{now_secs, spawn_stub_node, NodeState, OPENED_SESSION, PLAIN_MODEL, TEE_MODEL};

const AGENT_USER: &str = "rustymail-agent";
const AGENT_PASSWORD: &str = "not-a-real-password";
const SESSION_SECONDS: u64 = 600;

fn config(node_url: &str, model_id: &str) -> MorpheusNodeConfig {
    MorpheusNodeConfig {
        node_url: node_url.to_string(),
        user: AGENT_USER.to_string(),
        password: AGENT_PASSWORD.to_string(),
        model_id: model_id.to_string(),
        session_seconds: SESSION_SECONDS,
    }
}

fn mail_prompt() -> Vec<AiChatMessage> {
    vec![AiChatMessage {
        role: "user".to_string(),
        content: "Summarise this mail: the quarterly plan is attached.".to_string(),
    }]
}

async fn ask(config: MorpheusNodeConfig) -> Result<String, String> {
    MorpheusAdapter::with_config(config, reqwest::Client::new())
        .generate_response(&mail_prompt())
        .await
        .map_err(|e| e.to_string())
}

fn nothing_was_sent(state: &NodeState) -> bool {
    state.chats.lock().unwrap().is_empty()
}

#[tokio::test]
async fn a_tee_model_gets_the_prompt_inside_the_session_rustymail_opened() {
    let (url, state) = spawn_stub_node().await;
    let reply = ask(config(&url, TEE_MODEL)).await.expect("allowed");
    assert_eq!(reply, "attested reply");

    let chats = state.chats.lock().unwrap().clone();
    assert_eq!(chats.len(), 1);
    let (session_header, auth, body) = &chats[0];
    assert_eq!(session_header.as_deref(), Some(OPENED_SESSION));
    assert!(auth.as_deref().is_some_and(|a| a.starts_with("Basic ")));
    assert_eq!(body["stream"], false);
    assert!(body["messages"][0]["content"]
        .as_str()
        .unwrap()
        .contains("quarterly plan"));

    let opened = state.sessions_opened.lock().unwrap().clone();
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0].0, TEE_MODEL);
    assert_eq!(opened[0].1["sessionDuration"], SESSION_SECONDS);
    assert_eq!(opened[0].1["directPayment"], false);
}

#[tokio::test]
async fn a_live_session_is_reused_rather_than_opened_again() {
    let (url, state) = spawn_stub_node().await;
    let adapter = MorpheusAdapter::with_config(config(&url, TEE_MODEL), reqwest::Client::new());
    adapter.generate_response(&mail_prompt()).await.unwrap();
    adapter.generate_response(&mail_prompt()).await.unwrap();
    assert_eq!(state.sessions_opened.lock().unwrap().len(), 1);
    assert_eq!(state.chats.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn a_model_without_the_tee_tag_is_refused() {
    let (url, state) = spawn_stub_node().await;
    let err = ask(config(&url, PLAIN_MODEL)).await.unwrap_err();
    assert!(err.contains("tee"), "{err}");
    assert!(nothing_was_sent(&state));
    assert!(state.sessions_opened.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_model_the_node_does_not_list_is_refused() {
    let (url, state) = spawn_stub_node().await;
    state
        .models
        .lock()
        .unwrap()
        .retain(|(id, _)| id != TEE_MODEL);
    assert!(ask(config(&url, TEE_MODEL)).await.is_err());
    assert!(nothing_was_sent(&state));
}

#[tokio::test]
async fn the_tag_is_found_on_a_later_page_of_models() {
    let (url, state) = spawn_stub_node().await;
    {
        let mut models = state.models.lock().unwrap();
        let filler: Vec<_> = (0..450)
            .map(|i| (format!("0x{i:064x}"), vec!["llama".to_string()]))
            .collect();
        models.splice(0..0, filler);
    }
    assert!(ask(config(&url, TEE_MODEL)).await.is_ok());
}

#[tokio::test]
async fn a_node_older_than_v7_is_refused() {
    let (url, state) = spawn_stub_node().await;
    *state.version.lock().unwrap() = "v6.9.3".to_string();
    let err = ask(config(&url, TEE_MODEL)).await.unwrap_err();
    assert!(err.contains("7.0.0"), "{err}");
    assert!(nothing_was_sent(&state));
    assert!(state.sessions_opened.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_session_for_another_model_is_refused() {
    let (url, state) = spawn_stub_node().await;
    *state.session_model.lock().unwrap() = PLAIN_MODEL.to_string();
    assert!(ask(config(&url, TEE_MODEL)).await.is_err());
    assert!(nothing_was_sent(&state));
}

#[tokio::test]
async fn an_expired_session_is_refused() {
    let (url, state) = spawn_stub_node().await;
    *state.session_ends_at.lock().unwrap() = now_secs() - 1;
    assert!(ask(config(&url, TEE_MODEL)).await.is_err());
    assert!(nothing_was_sent(&state));
}

#[tokio::test]
async fn the_uncapped_admin_user_is_refused_before_anything_is_sent() {
    let (url, state) = spawn_stub_node().await;
    let mut admin = config(&url, TEE_MODEL);
    admin.user = "admin".to_string();
    let err = ask(admin).await.unwrap_err();
    assert!(err.contains("admin"), "{err}");
    assert!(nothing_was_sent(&state));
    assert!(state.sessions_opened.lock().unwrap().is_empty());
}

#[test]
fn only_a_node_on_this_machine_is_accepted() {
    assert!(config("http://127.0.0.1:8082", TEE_MODEL)
        .validate()
        .is_ok());
    for url in [
        "https://api.mor.org/api/v1",
        "http://192.168.1.5:8082",
        "nonsense",
    ] {
        assert!(config(url, TEE_MODEL).validate().is_err(), "{url}");
    }
}

#[test]
fn the_model_must_be_an_on_chain_id() {
    for model in ["", "LMR-Hermes-3-Llama-3.1-8B", "0x1234"] {
        assert!(
            config("http://127.0.0.1:8082", model).validate().is_err(),
            "{model}"
        );
    }
}
