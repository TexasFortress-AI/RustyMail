// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The connection to Todo Tooling: set up on the dashboard's Connect screen and
//! kept with its token encrypted, or, for a server run without the dashboard, named
//! by `TODO_TOOLING_MCP_URL` and `TODO_TOOLING_TOKEN`.
//!
//! Todo Tooling is off until its owner turns it on, on the Connect screen; the
//! switch is kept, so it is still on after a restart. While it is off nothing is
//! sent there, whatever connection was made before. Naming a connection in the
//! server's settings is the same decision made where the server is started, and
//! counts as on.

use super::board::BoardError;
use super::http_board::{is_safe_address, TodoToolingBoard, URL_VAR};
use crate::dashboard::services::cache::app_connections::StoredConnection;
use crate::dashboard::services::cache::{CacheError, CacheService};
use crate::dashboard::services::encryption::CredentialEncryption;
use chrono::{DateTime, Utc};
use log::warn;
use serde::Serialize;

/// The name the connection is kept under.
pub const TODO_TOOLING_APP: &str = "todo_tooling";
const TODO_TOOLING_NAME: &str = "Todo Tooling";
/// Where Todo Tooling is reached unless the owner or the settings say otherwise.
const TODO_TOOLING_DEFAULT_URL: &str = "https://mcp.todotooling.com/mcp";

fn disclosure(url: &str) -> String {
    format!(
        "When connected, RustyMail sends each Waiting and Tasks entry off this Mac to Todo Tooling \
         at {url}. Each card stores the title (the email subject unless you change it), your notes, \
         the name of the person you’re waiting on, dates, the filing folder, task qualities and tags. \
         It can also include a link back to the entry. Completion syncs both ways. Changes to the \
         card’s title and due date sync back to RustyMail. No email is sent."
    )
}

/// Where a connection was set up.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SetIn {
    /// On the Connect screen: it can be changed and removed there.
    Dashboard,
    /// In the server's settings: it is changed where the server is started.
    Settings,
}

/// A connection as the Connect screen shows it. The token is never part of it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ConnectionView {
    pub app: &'static str,
    pub name: &'static str,
    pub what_it_does: String,
    /// Whether the app is in use: turned on here, or named in the server's settings.
    pub enabled: bool,
    pub connected: bool,
    pub set_in: Option<SetIn>,
    /// Where the app is reached, or would be if it were connected now.
    pub url: String,
    pub connected_at: Option<DateTime<Utc>>,
    pub checked_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum ConnectError {
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    Refused(#[from] BoardError),
    #[error("{0}")]
    Cache(#[from] CacheError),
}

fn default_url() -> String {
    std::env::var(URL_VAR)
        .ok()
        .map(|url| url.trim().to_string())
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| TODO_TOOLING_DEFAULT_URL.to_string())
}

/// Todo Tooling as it is connected now: by the Connect screen first, else by the
/// server's settings; none when it is not connected.
pub async fn board(
    cache: &CacheService,
    encryption: &CredentialEncryption,
) -> Option<TodoToolingBoard> {
    match kept_connection(cache).await {
        Ok(Some(kept)) => match encryption.decrypt(&kept.token) {
            Ok(token) => return Some(TodoToolingBoard::new(&kept.url, &token)),
            Err(e) => warn!("The saved Todo Tooling token cannot be read: {}", e),
        },
        Ok(None) => return TodoToolingBoard::from_env(),
        Err(e) => warn!("The Todo Tooling connection could not be read: {}", e),
    }
    // Never switch destinations because the disclosed connection could not be read.
    None
}

/// The connection made on the Connect screen, while Todo Tooling is turned on
/// there. Turned off, it is as if there were none: it is kept, but not used.
async fn kept_connection(cache: &CacheService) -> Result<Option<StoredConnection>, CacheError> {
    if !cache.app_is_on(TODO_TOOLING_APP).await? {
        return Ok(None);
    }
    cache.connection(TODO_TOOLING_APP).await
}

/// Turns Todo Tooling on or off, and keeps it so.
pub async fn turn(cache: &CacheService, on: bool) -> Result<(), CacheError> {
    cache.turn_app(TODO_TOOLING_APP, on).await
}

/// The connection as the Connect screen shows it.
pub async fn view(cache: &CacheService) -> Result<ConnectionView, CacheError> {
    let turned_on = cache.app_is_on(TODO_TOOLING_APP).await?;
    let saved = cache.connection(TODO_TOOLING_APP).await?;
    let kept = saved.as_ref().filter(|_| turned_on);
    let from_settings = kept.is_none() && TodoToolingBoard::from_env().is_some();
    // While off, disclose where switching back on would resume syncing.
    let url = match &saved {
        Some(connection) if !from_settings => connection.url.clone(),
        _ => default_url(),
    };
    Ok(ConnectionView {
        app: TODO_TOOLING_APP,
        name: TODO_TOOLING_NAME,
        what_it_does: disclosure(&url),
        enabled: turned_on || from_settings,
        connected: kept.is_some() || from_settings,
        set_in: match kept {
            Some(_) => Some(SetIn::Dashboard),
            None => from_settings.then_some(SetIn::Settings),
        },
        url,
        connected_at: kept.map(|k| k.connected_at),
        checked_at: kept.and_then(|k| k.checked_at),
        last_error: kept.and_then(|k| k.last_error.clone()),
    })
}

/// Connects to Todo Tooling at `url` with `token`. The connection is tried first
/// and kept only if it works, so a mistyped token never replaces a working one.
pub async fn connect(
    cache: &CacheService,
    encryption: &CredentialEncryption,
    url: &str,
    token: &str,
) -> Result<(), ConnectError> {
    let (url, token) = (url.trim(), token.trim());
    let turned_on = cache.app_is_on(TODO_TOOLING_APP).await?;
    if !turned_on && TodoToolingBoard::from_env().is_none() {
        return Err(ConnectError::Invalid(
            "Turn Todo Tooling on before connecting it.".to_string(),
        ));
    }
    if token.is_empty() {
        return Err(ConnectError::Invalid(
            "Enter the token Todo Tooling gave you.".to_string(),
        ));
    }
    if !is_safe_address(url) {
        return Err(ConnectError::Invalid(
            "The address must start with https:// so the token is not sent in the open."
                .to_string(),
        ));
    }
    TodoToolingBoard::new(url, token).check().await?;
    let stored = encryption
        .encrypt_if_needed(token)
        .map_err(|e| ConnectError::Invalid(format!("The token could not be kept safely: {e}")))?;
    cache
        .save_connection(TODO_TOOLING_APP, url, &stored)
        .await?;
    if !turned_on {
        // It was in use through the server's settings; connecting here takes over
        // from them, and the switch on this screen now says so.
        cache.turn_app(TODO_TOOLING_APP, true).await?;
    }
    Ok(())
}

/// Tries the connection as it is now and notes how that went, for the Connect
/// screen to show. A connection from the server's settings is tried but not noted.
pub async fn test(
    cache: &CacheService,
    encryption: &CredentialEncryption,
) -> Result<(), ConnectError> {
    let Some(board) = board(cache, encryption).await else {
        return Err(ConnectError::Invalid(
            "Todo Tooling is not connected.".to_string(),
        ));
    };
    let result = board.check().await;
    let error = result.as_ref().err().map(ToString::to_string);
    cache
        .note_connection_checked(TODO_TOOLING_APP, error.as_deref())
        .await?;
    Ok(result?)
}
