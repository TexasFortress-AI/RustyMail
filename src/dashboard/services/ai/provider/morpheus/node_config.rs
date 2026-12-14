// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Where the owner's Morpheus consumer node is, who RustyMail signs in as, and which
//! on-chain model it may use. Checked before anything is sent.

use crate::dashboard::services::ai::local_only::is_loopback_url;

/// Base URL of the owner's Morpheus consumer node (proxy-router).
pub const NODE_URL_VAR: &str = "MORPHEUS_NODE_URL";
/// The node's API user for RustyMail: an agent user, so the node caps its MOR spending.
pub const NODE_USER_VAR: &str = "MORPHEUS_NODE_USER";
/// That user's password.
pub const NODE_PASSWORD_VAR: &str = "MORPHEUS_NODE_PASSWORD";
/// The on-chain model ID (0x and 64 hex digits) of a `tee`-tagged model.
pub const MODEL_ID_VAR: &str = "MORPHEUS_MODEL_ID";
/// How long each session RustyMail opens lasts, in seconds.
pub const SESSION_SECONDS_VAR: &str = "MORPHEUS_SESSION_SECONDS";
/// The node's one uncapped user: its agent allowance check does not apply.
const UNCAPPED_USER: &str = "admin";
/// Hex digits in an on-chain model ID.
const MODEL_ID_HEX_DIGITS: usize = 64;

#[derive(Debug, Clone)]
pub struct MorpheusNodeConfig {
    pub node_url: String,
    pub user: String,
    pub password: String,
    pub model_id: String,
    pub session_seconds: u64,
}

impl MorpheusNodeConfig {
    /// Reads the node settings; `password` comes from the provider's configuration.
    /// Missing values stay empty so `validate` refuses them with a clear message.
    pub fn from_env(password: String) -> Self {
        let var = |name: &str| std::env::var(name).unwrap_or_default().trim().to_string();
        Self {
            node_url: var(NODE_URL_VAR),
            user: var(NODE_USER_VAR),
            password,
            model_id: var(MODEL_ID_VAR),
            session_seconds: var(SESSION_SECONDS_VAR).parse().unwrap_or(0),
        }
    }

    /// Refuses a node off this machine, the uncapped admin user, a model that is not an
    /// on-chain ID, and a session length of zero.
    pub fn validate(&self) -> Result<(), String> {
        if !is_loopback_url(&self.node_url) {
            return Err(format!(
                "{NODE_URL_VAR} must be the Morpheus node on this machine, not '{}'",
                self.node_url
            ));
        }
        if self.user.is_empty() || self.user.eq_ignore_ascii_case(UNCAPPED_USER) {
            return Err(format!(
                "{NODE_USER_VAR} must be an agent user of the Morpheus node, not '{UNCAPPED_USER}': \
                 only an agent user's MOR spending is capped by its allowance"
            ));
        }
        if !is_model_id(&self.model_id) {
            return Err(format!(
                "{MODEL_ID_VAR} must be an on-chain model ID (0x and {MODEL_ID_HEX_DIGITS} hex digits)"
            ));
        }
        if self.session_seconds == 0 {
            return Err(format!("{SESSION_SECONDS_VAR} must be a number of seconds"));
        }
        Ok(())
    }
}

fn is_model_id(id: &str) -> bool {
    id.strip_prefix("0x").is_some_and(|hex| {
        hex.len() == MODEL_ID_HEX_DIGITS && hex.chars().all(|c| c.is_ascii_hexdigit())
    })
}
