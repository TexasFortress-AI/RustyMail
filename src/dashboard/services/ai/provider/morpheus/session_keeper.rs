// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The session RustyMail opened for each node, user and model, kept until it nears its
//! end. Only sessions this process opened and confirmed are used. One lock makes
//! concurrent requests share one opening rather than each staking MOR.

use super::node_client::NodeClient;
use super::tee_rules::{ensure_real_session_id, ensure_session_usable, now_secs};
use crate::api::errors::ApiError as RestApiError;
use std::collections::HashMap;
use std::sync::LazyLock;
use tokio::sync::Mutex;

#[derive(Hash, PartialEq, Eq)]
struct SessionKey {
    node_url: String,
    user: String,
    model_id: String,
}

struct KeptSession {
    id: String,
    ends_at: u64,
}

static KEPT: LazyLock<Mutex<HashMap<SessionKey, KeptSession>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// The kept session if it lasts `margin_secs` more; otherwise opens one, confirms
/// with the node that it is for this model and live, and keeps it.
pub async fn live_session(node: &NodeClient<'_>, margin_secs: u64) -> Result<String, RestApiError> {
    let key = SessionKey {
        node_url: node.config.node_url.clone(),
        user: node.config.user.clone(),
        model_id: node.config.model_id.to_ascii_lowercase(),
    };
    let mut kept = KEPT.lock().await;
    if let Some(session) = kept.get(&key) {
        if session.ends_at > now_secs().saturating_add(margin_secs) {
            return Ok(session.id.clone());
        }
    }
    kept.remove(&key);
    let id = node.open_session().await?;
    ensure_real_session_id(&id).map_err(|message| RestApiError::UnprocessableEntity { message })?;
    let session = node.session(&id).await?;
    ensure_session_usable(&session, &node.config.model_id, now_secs(), margin_secs)
        .map_err(|message| RestApiError::UnprocessableEntity { message })?;
    kept.insert(
        key,
        KeptSession {
            id: id.clone(),
            ends_at: session.ends_at,
        },
    );
    Ok(id)
}
