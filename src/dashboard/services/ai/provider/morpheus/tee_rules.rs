// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! When mail may go to a Morpheus provider: the node checks TEE attestation (v7.0.0
//! and later), the model is tagged `tee`, and the session is for that model and live.

use super::node_client::{NodeModel, NodeSession};

/// The first node release that verifies a provider's TEE attestation before a session.
const MIN_TEE_NODE_VERSION: [u64; 3] = [7, 0, 0];
/// The on-chain tag the node uses to require attestation (it compares case-insensitively).
const TEE_TAG: &str = "tee";

/// `v7.0.0`, `7.1.2-rc1` → [7, 0, 0], [7, 1, 2]; None if it is not a version.
fn parse_version(version: &str) -> Option<[u64; 3]> {
    let core = version.trim().trim_start_matches('v');
    let core = core.split(['-', '+']).next()?;
    let parts: Vec<u64> = core
        .split('.')
        .map(|p| p.parse().ok())
        .collect::<Option<_>>()?;
    match parts[..] {
        [major, minor, patch] => Some([major, minor, patch]),
        _ => None,
    }
}

pub fn ensure_supported_version(version: &str) -> Result<(), String> {
    match parse_version(version) {
        Some(found) if found >= MIN_TEE_NODE_VERSION => Ok(()),
        _ => Err(format!(
            "Morpheus node version '{version}' does not verify TEE attestation; 7.0.0 or later is needed"
        )),
    }
}

fn same_id(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

/// The model must be listed, not deleted, and tagged `tee`.
pub fn ensure_tee_model(models: &[NodeModel], model_id: &str) -> Result<(), String> {
    let model = models
        .iter()
        .find(|m| same_id(&m.id, model_id) && !m.is_deleted)
        .ok_or_else(|| format!("Morpheus model {model_id} is not listed by the node"))?;
    if model
        .tags
        .iter()
        .any(|t| t.trim().eq_ignore_ascii_case(TEE_TAG))
    {
        Ok(())
    } else {
        Err(format!(
            "Morpheus model {model_id} is not tagged '{TEE_TAG}'; mail goes only to attested TEE providers"
        ))
    }
}

/// The session must be for this model, open, and last at least `margin_secs` more.
pub fn ensure_session_usable(
    session: &NodeSession,
    model_id: &str,
    now_secs: u64,
    margin_secs: u64,
) -> Result<(), String> {
    if !same_id(&session.model_id, model_id) {
        return Err(format!(
            "Morpheus session is for model {}, not {model_id}",
            session.model_id
        ));
    }
    if session.closed_at != 0 || session.ends_at <= now_secs.saturating_add(margin_secs) {
        return Err("Morpheus session is closed or about to end".to_string());
    }
    Ok(())
}

/// A zero session ID tells the node to use its own unattested models-config URL.
pub fn ensure_real_session_id(session_id: &str) -> Result<(), String> {
    let hex = session_id.trim().trim_start_matches("0x");
    if hex.is_empty() || hex.chars().all(|c| c == '0') {
        return Err("Morpheus node returned no session".to_string());
    }
    Ok(())
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
