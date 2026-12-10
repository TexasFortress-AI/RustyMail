// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Keeping the Waiting-for and Tasks lists in step with Todo Tooling.

use super::*;
use crate::dashboard::services::todo_mirror::TodoMirror;

/// POST /follow-ups/sync — brings the two lists and Todo Tooling into step and
/// says what that took. `connected` is false when Todo Tooling is not connected.
pub async fn sync_follow_ups(state: Data<DashboardState>) -> Result<impl Responder, ApiError> {
    let Some(mirror) = TodoMirror::connected(state.cache_service.clone()).await else {
        return Ok(HttpResponse::Ok().json(serde_json::json!({ "connected": false })));
    };
    let report = mirror
        .sync()
        .await
        .map_err(|e| ApiError::InternalError(e.to_string()))?;
    Ok(HttpResponse::Ok().json(serde_json::json!({
        "connected": true,
        "created": report.created,
        "changed": report.changed,
        "failed": report.failed,
    })))
}

/// Brings the lists and Todo Tooling into step without making the caller wait.
/// What fails is tried again by the next pass.
pub(super) fn mirror_in_background(state: &Data<DashboardState>) {
    let cache = state.cache_service.clone();
    tokio::spawn(async move {
        let Some(mirror) = TodoMirror::connected(cache).await else {
            return;
        };
        match mirror.sync().await {
            Ok(report) if report.failed.is_empty() => {}
            Ok(report) => warn!("Todo Tooling is out of step: {}", report.failed.join("; ")),
            Err(e) => warn!("The lists could not be read for Todo Tooling: {}", e),
        }
    });
}

/// Completes the cards of entries an undo took off the lists.
pub(super) fn retire_cards_in_background(state: &Data<DashboardState>, card_ids: Vec<String>) {
    if card_ids.is_empty() {
        return;
    }
    let cache = state.cache_service.clone();
    tokio::spawn(async move {
        let Some(mirror) = TodoMirror::connected(cache).await else {
            return;
        };
        for card_id in card_ids {
            if let Err(e) = mirror.retire(&card_id).await {
                warn!(
                    "A Todo Tooling card could not be completed after an undo: {}",
                    e
                );
            }
        }
    });
}
