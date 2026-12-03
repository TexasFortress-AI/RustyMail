// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! High-level tools: reading and setting the AI models used for tool calling and drafting.

use super::*;

pub(super) async fn handle_get_model_configurations(state: &DashboardState) -> Value {
    use crate::dashboard::services::ai::model_config;

    let pool = match state.cache_service.db_pool.as_ref() {
        Some(p) => p,
        None => {
            return json!({
                "success": false,
                "error": "Database not initialized"
            })
        }
    };

    match model_config::get_all_model_configs(pool).await {
        Ok(configs) => {
            json!({
                "success": true,
                "data": configs
            })
        }
        Err(e) => {
            error!("Failed to get model configurations: {}", e);
            json!({
                "success": false,
                "error": format!("Failed to get model configurations: {}", e)
            })
        }
    }
}

pub(super) async fn handle_set_tool_calling_model(
    state: &DashboardState,
    arguments: Value,
) -> Value {
    use crate::dashboard::services::ai::model_config::{set_model_config, ModelConfiguration};

    let pool = match state.cache_service.db_pool.as_ref() {
        Some(p) => p,
        None => {
            return json!({
                "success": false,
                "error": "Database not initialized"
            })
        }
    };

    let provider = match arguments.get("provider").and_then(|v| v.as_str()) {
        Some(p) => p,
        None => {
            return json!({
                "success": false,
                "error": "Missing required parameter: provider"
            })
        }
    };

    let model_name = match arguments.get("model_name").and_then(|v| v.as_str()) {
        Some(m) => m,
        None => {
            return json!({
                "success": false,
                "error": "Missing required parameter: model_name"
            })
        }
    };

    let mut config = ModelConfiguration::new("tool_calling", provider, model_name);

    if let Some(base_url) = arguments.get("base_url").and_then(|v| v.as_str()) {
        config = config.with_base_url(base_url);
    }

    if let Some(api_key) = arguments.get("api_key").and_then(|v| v.as_str()) {
        config = config.with_api_key(api_key);
    }

    match set_model_config(pool, &config).await {
        Ok(_) => {
            json!({
                "success": true,
                "data": {
                    "message": "Tool-calling model configured successfully",
                    "config": config
                }
            })
        }
        Err(e) => {
            error!("Failed to set tool-calling model: {}", e);
            json!({
                "success": false,
                "error": format!("Failed to set tool-calling model: {}", e)
            })
        }
    }
}

pub(super) async fn handle_set_drafting_model(state: &DashboardState, arguments: Value) -> Value {
    use crate::dashboard::services::ai::model_config::{set_model_config, ModelConfiguration};

    let pool = match state.cache_service.db_pool.as_ref() {
        Some(p) => p,
        None => {
            return json!({
                "success": false,
                "error": "Database not initialized"
            })
        }
    };

    let provider = match arguments.get("provider").and_then(|v| v.as_str()) {
        Some(p) => p,
        None => {
            return json!({
                "success": false,
                "error": "Missing required parameter: provider"
            })
        }
    };

    let model_name = match arguments.get("model_name").and_then(|v| v.as_str()) {
        Some(m) => m,
        None => {
            return json!({
                "success": false,
                "error": "Missing required parameter: model_name"
            })
        }
    };

    let mut config = ModelConfiguration::new("drafting", provider, model_name);

    if let Some(base_url) = arguments.get("base_url").and_then(|v| v.as_str()) {
        config = config.with_base_url(base_url);
    }

    if let Some(api_key) = arguments.get("api_key").and_then(|v| v.as_str()) {
        config = config.with_api_key(api_key);
    }

    match set_model_config(pool, &config).await {
        Ok(_) => {
            json!({
                "success": true,
                "data": {
                    "message": "Drafting model configured successfully",
                    "config": config
                }
            })
        }
        Err(e) => {
            error!("Failed to set drafting model: {}", e);
            json!({
                "success": false,
                "error": format!("Failed to set drafting model: {}", e)
            })
        }
    }
}
