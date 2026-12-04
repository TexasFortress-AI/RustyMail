// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Reading, saving, listing and deleting sampler configs in the database.

use super::*;

/// Get sampler config for a specific provider and model
/// Returns config from DB if exists, otherwise returns env-based defaults
pub async fn get_sampler_config(
    pool: &SqlitePool,
    provider: &str,
    model_name: &str,
) -> Result<SamplerConfig, ApiError> {
    debug!(
        "Fetching sampler config for provider: {}, model: {}",
        provider, model_name
    );

    // Try to get from database first
    let row = sqlx::query_as::<_, SamplerConfigRow>(
        "SELECT id, provider, model_name, temperature, top_p, top_k, min_p, typical_p, repeat_penalty,
                num_ctx, max_tokens, think_mode, stop_sequences, system_prompt, provider_options,
                description, created_at, updated_at
         FROM ai_sampler_configs
         WHERE provider = ? AND model_name = ?"
    )
    .bind(provider)
    .bind(model_name)
    .fetch_optional(pool)
    .await
    .map_err(|e| {
        error!("Database error fetching sampler config: {}", e);
        ApiError::InternalError { message: format!("Failed to fetch sampler config: {}", e) }
    })?;

    match row {
        Some(db_row) => {
            info!(
                "Found sampler config in database for {}/{}",
                provider, model_name
            );
            Ok(db_row.into_config())
        }
        None => {
            debug!(
                "No sampler config in DB for {}/{}, using env defaults",
                provider, model_name
            );
            Ok(SamplerConfig::from_env_defaults(provider, model_name))
        }
    }
}

/// Save sampler config to database
/// Uses UPSERT to insert or update existing config
pub async fn save_sampler_config(
    pool: &SqlitePool,
    config: &SamplerConfig,
) -> Result<i64, ApiError> {
    debug!(
        "Saving sampler config for provider: {}, model: {}",
        config.provider, config.model_name
    );

    // Serialize stop_sequences to JSON
    let stop_seq_json =
        serde_json::to_string(&config.stop_sequences).unwrap_or_else(|_| "[]".to_string());

    // Serialize provider_options to JSON
    let prov_opts_json =
        serde_json::to_string(&config.provider_options).unwrap_or_else(|_| "{}".to_string());

    let result = sqlx::query(
        "INSERT INTO ai_sampler_configs (
            provider, model_name, temperature, top_p, top_k, min_p, typical_p, repeat_penalty,
            num_ctx, max_tokens, think_mode, stop_sequences, system_prompt, provider_options, description
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT(provider, model_name) DO UPDATE SET
            temperature = excluded.temperature,
            top_p = excluded.top_p,
            top_k = excluded.top_k,
            min_p = excluded.min_p,
            typical_p = excluded.typical_p,
            repeat_penalty = excluded.repeat_penalty,
            num_ctx = excluded.num_ctx,
            max_tokens = excluded.max_tokens,
            think_mode = excluded.think_mode,
            stop_sequences = excluded.stop_sequences,
            system_prompt = excluded.system_prompt,
            provider_options = excluded.provider_options,
            description = excluded.description"
    )
    .bind(&config.provider)
    .bind(&config.model_name)
    .bind(config.temperature.map(|v| v as f64))
    .bind(config.top_p.map(|v| v as f64))
    .bind(config.top_k)
    .bind(config.min_p.map(|v| v as f64))
    .bind(config.typical_p.map(|v| v as f64))
    .bind(config.repeat_penalty.map(|v| v as f64))
    .bind(config.num_ctx.map(|v| v as i32))
    .bind(config.max_tokens.map(|v| v as i32))
    .bind(if config.think_mode { 1 } else { 0 })
    .bind(&stop_seq_json)
    .bind(&config.system_prompt)
    .bind(&prov_opts_json)
    .bind(&config.description)
    .execute(pool)
    .await
    .map_err(|e| {
        error!("Database error saving sampler config: {}", e);
        ApiError::InternalError { message: format!("Failed to save sampler config: {}", e) }
    })?;

    info!(
        "Saved sampler config for {}/{}",
        config.provider, config.model_name
    );
    Ok(result.last_insert_rowid())
}

/// List all sampler configs from database
pub async fn list_sampler_configs(pool: &SqlitePool) -> Result<Vec<SamplerConfig>, ApiError> {
    debug!("Listing all sampler configs");

    let rows = sqlx::query_as::<_, SamplerConfigRow>(
        "SELECT id, provider, model_name, temperature, top_p, top_k, min_p, typical_p, repeat_penalty,
                num_ctx, max_tokens, think_mode, stop_sequences, system_prompt, provider_options,
                description, created_at, updated_at
         FROM ai_sampler_configs
         ORDER BY provider, model_name"
    )
    .fetch_all(pool)
    .await
    .map_err(|e| {
        error!("Database error listing sampler configs: {}", e);
        ApiError::InternalError { message: format!("Failed to list sampler configs: {}", e) }
    })?;

    let configs = rows.into_iter().map(|row| row.into_config()).collect();
    Ok(configs)
}

/// List sampler configs for a specific provider
pub async fn list_sampler_configs_by_provider(
    pool: &SqlitePool,
    provider: &str,
) -> Result<Vec<SamplerConfig>, ApiError> {
    debug!("Listing sampler configs for provider: {}", provider);

    let rows = sqlx::query_as::<_, SamplerConfigRow>(
        "SELECT id, provider, model_name, temperature, top_p, top_k, min_p, typical_p, repeat_penalty,
                num_ctx, max_tokens, think_mode, stop_sequences, system_prompt, provider_options,
                description, created_at, updated_at
         FROM ai_sampler_configs
         WHERE provider = ?
         ORDER BY model_name"
    )
    .bind(provider)
    .fetch_all(pool)
    .await
    .map_err(|e| {
        error!("Database error listing sampler configs by provider: {}", e);
        ApiError::InternalError { message: format!("Failed to list sampler configs: {}", e) }
    })?;

    let configs = rows.into_iter().map(|row| row.into_config()).collect();
    Ok(configs)
}

/// Delete a sampler config by provider and model
pub async fn delete_sampler_config(
    pool: &SqlitePool,
    provider: &str,
    model_name: &str,
) -> Result<(), ApiError> {
    debug!(
        "Deleting sampler config for provider: {}, model: {}",
        provider, model_name
    );

    let result =
        sqlx::query("DELETE FROM ai_sampler_configs WHERE provider = ? AND model_name = ?")
            .bind(provider)
            .bind(model_name)
            .execute(pool)
            .await
            .map_err(|e| {
                error!("Database error deleting sampler config: {}", e);
                ApiError::InternalError {
                    message: format!("Failed to delete sampler config: {}", e),
                }
            })?;

    if result.rows_affected() == 0 {
        return Err(ApiError::NotFound {
            resource: format!("Sampler config for {}/{}", provider, model_name),
        });
    }

    info!("Deleted sampler config for {}/{}", provider, model_name);
    Ok(())
}
