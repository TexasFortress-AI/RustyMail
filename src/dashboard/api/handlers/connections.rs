// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The Connect screen: the other apps this one talks to. Today that is Todo
//! Tooling. Each is off until turned on here. A token is taken in, tried and kept
//! encrypted; it is never given back.

use super::*;
use crate::dashboard::services::encryption::CredentialEncryption;
use crate::dashboard::services::todo_mirror::connection::{self, ConnectError, TODO_TOOLING_APP};

impl From<ConnectError> for ApiError {
    fn from(error: ConnectError) -> Self {
        match error {
            ConnectError::Invalid(message) => ApiError::BadRequest(message),
            ConnectError::Refused(refusal) => ApiError::BadRequest(refusal.to_string()),
            ConnectError::Cache(e) => ApiError::InternalError(e.to_string()),
        }
    }
}

fn known_app(app: &str) -> Result<(), ApiError> {
    if app == TODO_TOOLING_APP {
        Ok(())
    } else {
        Err(ApiError::NotFound(format!(
            "There is no app named {app} to connect to."
        )))
    }
}

async fn connection_view(state: &Data<DashboardState>) -> Result<HttpResponse, ApiError> {
    let view = connection::view(&state.cache_service)
        .await
        .map_err(|e| ApiError::InternalError(e.to_string()))?;
    Ok(HttpResponse::Ok().json(view))
}

/// GET /connections — the apps that can be connected, and how each stands.
pub async fn get_connections(state: Data<DashboardState>) -> Result<impl Responder, ApiError> {
    let view = connection::view(&state.cache_service)
        .await
        .map_err(|e| ApiError::InternalError(e.to_string()))?;
    Ok(HttpResponse::Ok().json(vec![view]))
}

#[derive(Deserialize)]
pub struct ConnectRequest {
    url: String,
    token: String,
}

/// PUT /connections/{app} — connects with the address and token given. The
/// connection is tried first; one that does not work is refused and nothing changes.
pub async fn connect_app(
    state: Data<DashboardState>,
    path: web::Path<String>,
    body: web::Json<ConnectRequest>,
) -> Result<impl Responder, ApiError> {
    known_app(&path)?;
    connection::connect(
        &state.cache_service,
        &CredentialEncryption::new(),
        &body.url,
        &body.token,
    )
    .await?;
    // Bring the lists into step right away, so the owner sees it working.
    mirror_in_background(&state);
    connection_view(&state).await
}

#[derive(Deserialize)]
pub struct SwitchRequest {
    enabled: bool,
}

/// PUT /connections/{app}/enabled — turns the app on or off, and keeps it so.
/// Off, nothing is sent to it; a connection already made is kept for next time.
pub async fn switch_app(
    state: Data<DashboardState>,
    path: web::Path<String>,
    body: web::Json<SwitchRequest>,
) -> Result<impl Responder, ApiError> {
    known_app(&path)?;
    connection::turn(&state.cache_service, body.enabled)
        .await
        .map_err(|e| ApiError::InternalError(e.to_string()))?;
    if body.enabled {
        // A connection kept from before is in use again: bring the lists into step.
        mirror_in_background(&state);
    }
    connection_view(&state).await
}

/// POST /connections/{app}/test — tries the connection as it is now.
pub async fn test_connection(
    state: Data<DashboardState>,
    path: web::Path<String>,
) -> Result<impl Responder, ApiError> {
    known_app(&path)?;
    let failure = match connection::test(&state.cache_service, &CredentialEncryption::new()).await {
        Ok(()) => None,
        // A connection that fails the test is still shown, with what went wrong.
        Err(ConnectError::Refused(refusal)) => Some(refusal.to_string()),
        Err(other) => return Err(other.into()),
    };
    let mut view = connection::view(&state.cache_service)
        .await
        .map_err(|e| ApiError::InternalError(e.to_string()))?;
    view.checked_at = Some(chrono::Utc::now());
    view.last_error = failure;
    Ok(HttpResponse::Ok().json(view))
}

/// DELETE /connections/{app} — forgets the connection and its token. Cards already
/// made in the other app stay there.
pub async fn disconnect_app(
    state: Data<DashboardState>,
    path: web::Path<String>,
) -> Result<impl Responder, ApiError> {
    known_app(&path)?;
    state
        .cache_service
        .forget_connection(TODO_TOOLING_APP)
        .await
        .map_err(|e| ApiError::InternalError(e.to_string()))?;
    connection_view(&state).await
}
