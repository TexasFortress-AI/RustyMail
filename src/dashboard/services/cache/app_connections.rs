// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The other apps this one is connected to (the dashboard's Connect screen).

use super::*;

/// A connection as it is kept. The token is as stored: encrypted when the server
/// has an encryption key.
#[derive(Debug, Clone)]
pub struct StoredConnection {
    pub app: String,
    pub url: String,
    pub token: String,
    pub connected_at: DateTime<Utc>,
    pub checked_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
}

impl CacheService {
    /// Keeps the connection to `app`, replacing an earlier one.
    pub async fn save_connection(
        &self,
        app: &str,
        url: &str,
        stored_token: &str,
    ) -> Result<(), CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let now = Utc::now();
        sqlx::query(
            "INSERT INTO app_connections (app, url, token, connected_at, checked_at, last_error)
             VALUES (?, ?, ?, ?, ?, NULL)
             ON CONFLICT(app) DO UPDATE SET url = excluded.url, token = excluded.token,
                connected_at = excluded.connected_at, checked_at = excluded.checked_at, last_error = NULL",
        )
        .bind(app)
        .bind(url)
        .bind(stored_token)
        .bind(now)
        .bind(now)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn connection(&self, app: &str) -> Result<Option<StoredConnection>, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let row = sqlx::query(
            "SELECT app, url, token, connected_at, checked_at, last_error FROM app_connections WHERE app = ?",
        )
        .bind(app)
        .fetch_optional(pool)
        .await?;
        Ok(row.map(|row| StoredConnection {
            app: row.get("app"),
            url: row.get("url"),
            token: row.get("token"),
            connected_at: row.get("connected_at"),
            checked_at: row.get("checked_at"),
            last_error: row.get("last_error"),
        }))
    }

    /// Notes that the connection was just tried, and what went wrong if it failed.
    pub async fn note_connection_checked(
        &self,
        app: &str,
        error: Option<&str>,
    ) -> Result<(), CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        sqlx::query("UPDATE app_connections SET checked_at = ?, last_error = ? WHERE app = ?")
            .bind(Utc::now())
            .bind(error)
            .bind(app)
            .execute(pool)
            .await?;
        Ok(())
    }

    /// Whether `app` is in use. Every app is off until it is turned on.
    pub async fn app_is_on(&self, app: &str) -> Result<bool, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let row = sqlx::query("SELECT is_on FROM app_switches WHERE app = ?")
            .bind(app)
            .fetch_optional(pool)
            .await?;
        Ok(row.is_some_and(|row| row.get("is_on")))
    }

    /// Turns `app` on or off and keeps it that way. A connection already made is
    /// left as it is, so turning the app on again picks it up.
    pub async fn turn_app(&self, app: &str, on: bool) -> Result<(), CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        sqlx::query(
            "INSERT INTO app_switches (app, is_on, changed_at) VALUES (?, ?, ?)
             ON CONFLICT(app) DO UPDATE SET is_on = excluded.is_on, changed_at = excluded.changed_at",
        )
        .bind(app)
        .bind(on)
        .bind(Utc::now())
        .execute(pool)
        .await?;
        Ok(())
    }

    /// Forgets the connection and its token. Answers whether there was one.
    pub async fn forget_connection(&self, app: &str) -> Result<bool, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let result = sqlx::query("DELETE FROM app_connections WHERE app = ?")
            .bind(app)
            .execute(pool)
            .await?;
        Ok(result.rows_affected() > 0)
    }
}
