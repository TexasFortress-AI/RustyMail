// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! One test's view of the process: no AI provider variable set, no cloud
//! API reachable, and every line the provider manager logs kept for
//! inspection. Whatever the variables held before the test is put back when
//! the sandbox is dropped.

use log::{Level, LevelFilter, Log, Metadata, Record};
use std::ffi::{OsStr, OsString};
use std::sync::{Mutex, Once};

/// Every variable `init_from_env`, or an adapter it constructs, reads, plus
/// the ones a provider could be expected to read and does not.
pub const PROVIDER_VARS: &[&str] = &[
    "OPENAI_API_KEY",
    "OPENAI_MODEL",
    "OPENAI_MAX_TOKENS",
    "OPENAI_TEMPERATURE",
    "OPENROUTER_API_KEY",
    "OPENROUTER_MODEL",
    "OPENROUTER_MAX_TOKENS",
    "OPENROUTER_TEMPERATURE",
    "MORPHEUS_NODE_PASSWORD",
    "MORPHEUS_MODEL_ID",
    "MORPHEUS_NODE_USER",
    "MORPHEUS_SESSION_SECONDS",
    "MORPHEUS_MAX_TOKENS",
    "MORPHEUS_TEMPERATURE",
    "OLLAMA_BASE_URL",
    "OLLAMA_MODEL",
    "OLLAMA_MAX_TOKENS",
    "OLLAMA_TEMPERATURE",
    "LLAMACPP_BASE_URL",
    "LLAMACPP_MODEL",
    "LLAMACPP_MAX_TOKENS",
    "LLAMACPP_TEMPERATURE",
    "LMSTUDIO_BASE_URL",
    "LMSTUDIO_MODEL",
    "LMSTUDIO_MAX_TOKENS",
    "LMSTUDIO_TEMPERATURE",
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_MODEL",
    "ANTHROPIC_MAX_TOKENS",
    "ANTHROPIC_TEMPERATURE",
    "DEEPSEEK_API_KEY",
    "DEEPSEEK_MODEL",
    "DEEPSEEK_MAX_TOKENS",
    "DEEPSEEK_TEMPERATURE",
    "XAI_API_KEY",
    "XAI_MODEL",
    "XAI_MAX_TOKENS",
    "XAI_TEMPERATURE",
    "GEMINI_API_KEY",
    "GEMINI_MODEL",
    "GEMINI_MAX_TOKENS",
    "GEMINI_TEMPERATURE",
    "MISTRAL_API_KEY",
    "MISTRAL_MODEL",
    "MISTRAL_MAX_TOKENS",
    "MISTRAL_TEMPERATURE",
    "TOGETHER_API_KEY",
    "TOGETHER_MODEL",
    "TOGETHER_MAX_TOKENS",
    "TOGETHER_TEMPERATURE",
    "AZURE_OPENAI_API_KEY",
    "AZURE_OPENAI_ENDPOINT",
    "AZURE_OPENAI_DEPLOYMENT",
    "AZURE_OPENAI_API_VERSION",
];

/// Where each cloud adapter sends its requests. `init_from_env` does not read
/// these; the sandbox points them nowhere so that no test can reach a real API.
const CLOUD_BASE_URL_VARS: &[&str] = &[
    "OPENAI_BASE_URL",
    "OPENROUTER_BASE_URL",
    "MORPHEUS_NODE_URL",
    "ANTHROPIC_BASE_URL",
    "DEEPSEEK_BASE_URL",
    "XAI_BASE_URL",
    "GEMINI_BASE_URL",
    "MISTRAL_BASE_URL",
    "TOGETHER_BASE_URL",
];

/// Not a URL, so a request to it fails before anything is sent.
const NOWHERE: &str = "nowhere-on-purpose";

/// Only what the provider manager itself logs is kept.
const PROVIDER_MANAGER_LOG_TARGET: &str = "rustymail::dashboard::services::ai::provider_manager";

static CAPTURED: Mutex<Vec<(Level, String)>> = Mutex::new(Vec::new());

struct CapturingLogger;

impl Log for CapturingLogger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.target().starts_with(PROVIDER_MANAGER_LOG_TARGET)
    }
    fn log(&self, record: &Record) {
        if self.enabled(record.metadata()) {
            CAPTURED
                .lock()
                .unwrap()
                .push((record.level(), record.args().to_string()));
        }
    }
    fn flush(&self) {}
}

static LOGGER: CapturingLogger = CapturingLogger;
static INSTALL: Once = Once::new();

fn capture_logs() {
    INSTALL.call_once(|| {
        log::set_logger(&LOGGER).expect("only this binary installs a logger");
        log::set_max_level(LevelFilter::Trace);
    });
}

pub struct Sandbox {
    before: Vec<(&'static str, Option<OsString>)>,
}

impl Sandbox {
    /// Unsets every provider variable, cuts the cloud adapters off and
    /// empties the captured log.
    pub fn new() -> Self {
        capture_logs();
        let before = PROVIDER_VARS
            .iter()
            .chain(CLOUD_BASE_URL_VARS)
            .map(|var| (*var, std::env::var_os(var)))
            .collect();
        for var in PROVIDER_VARS {
            std::env::remove_var(var);
        }
        for var in CLOUD_BASE_URL_VARS {
            std::env::set_var(var, NOWHERE);
        }
        CAPTURED.lock().unwrap().clear();
        Self { before }
    }

    pub fn set(&self, var: &str, value: impl AsRef<OsStr>) {
        assert!(
            PROVIDER_VARS.contains(&var),
            "{var} is not in PROVIDER_VARS, so it would not be put back after the test"
        );
        std::env::set_var(var, value);
    }

    pub fn unset(&self, var: &str) {
        std::env::remove_var(var);
    }

    /// What the provider manager has logged since the last call, in order.
    pub fn take_log(&self) -> Vec<(Level, String)> {
        std::mem::take(&mut *CAPTURED.lock().unwrap())
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        for (var, value) in &self.before {
            match value {
                Some(value) => std::env::set_var(var, value),
                None => std::env::remove_var(var),
            }
        }
    }
}
