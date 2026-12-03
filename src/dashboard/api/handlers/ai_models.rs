// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! AI providers, models and per-role model configuration.

use super::*;

#[derive(Debug, Deserialize)]
pub struct SetProviderRequest {
    pub provider_name: String,
    #[serde(default)]
    pub model_name: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ProvidersResponse {
    pub current_provider: Option<String>,
    pub available_providers: Vec<ProviderConfig>,
}

#[derive(Debug, Deserialize)]
pub struct SetModelRequest {
    pub model_name: String,
}

#[derive(Debug, Serialize)]
pub struct ModelsResponse {
    pub current_model: Option<String>,
    pub available_models: Vec<String>,
    pub provider: Option<String>,
}

// Handler for getting AI provider status and list
pub async fn get_ai_providers(
    state: web::Data<DashboardState>,
) -> Result<impl Responder, ApiError> {
    debug!("Handling GET /api/dashboard/ai/providers");

    let providers = state.ai_service.list_providers().await;
    let current_provider = state.ai_service.get_current_provider_name().await;

    let response = ProvidersResponse {
        current_provider,
        available_providers: providers,
    };

    Ok(HttpResponse::Ok().json(response))
}

// Handler for setting the current AI provider
pub async fn set_ai_provider(
    req: web::Json<SetProviderRequest>,
    state: web::Data<DashboardState>,
) -> Result<impl Responder, ApiError> {
    debug!(
        "Handling POST /api/dashboard/ai/providers/set with provider: {}, model: {:?}",
        req.provider_name, req.model_name
    );

    // Get the model name - use provided one or get current model for this provider
    let model_name = match &req.model_name {
        Some(name) => name.clone(),
        None => {
            // Look up the current model from provider configs
            let providers = state.ai_service.list_providers().await;
            providers
                .iter()
                .find(|p| p.name == req.provider_name)
                .map(|p| p.model.clone())
                .unwrap_or_else(|| "default".to_string())
        }
    };

    // Try to persist to database if pool is available
    if let Some(pool) = state.cache_service.db_pool.as_ref() {
        state
            .ai_service
            .set_current_provider_with_persistence(
                pool,
                req.provider_name.clone(),
                model_name.clone(),
            )
            .await
            .map_err(ApiError::BadRequest)?;

        info!(
            "Persisted chatbot provider selection to database: provider={}, model={}",
            req.provider_name, model_name
        );
    } else {
        // Fallback to in-memory only if no database
        warn!("No database pool available, provider selection will not persist across restarts");
        state
            .ai_service
            .set_current_provider(req.provider_name.clone())
            .await
            .map_err(ApiError::BadRequest)?;
    }

    Ok(HttpResponse::Ok().json(serde_json::json!({
        "message": format!("Successfully switched to provider: {} with model: {}", req.provider_name, model_name),
        "current_provider": req.provider_name,
        "current_model": model_name
    })))
}

// Handler for getting available models for current AI provider
pub async fn get_ai_models(state: web::Data<DashboardState>) -> Result<impl Responder, ApiError> {
    debug!("Handling GET /api/dashboard/ai/models");

    let current_provider = state.ai_service.get_current_provider_name().await;
    let providers = state.ai_service.list_providers().await;

    // Get current model from the current provider
    let current_model = if let Some(ref provider_name) = current_provider {
        providers
            .iter()
            .find(|p| p.name == *provider_name)
            .map(|p| p.model.clone())
    } else {
        None
    };

    // Dynamically fetch available models from the current provider
    let available_models = if let Some(provider_name) = current_provider.as_deref() {
        match state.ai_service.get_available_models().await {
            Ok(models) => models,
            Err(e) => {
                warn!(
                    "Failed to fetch models from provider {}: {:?}",
                    provider_name, e
                );
                // Fallback to empty list if API call fails
                vec![]
            }
        }
    } else {
        vec![]
    };

    let response = ModelsResponse {
        current_model,
        available_models,
        provider: current_provider,
    };

    Ok(HttpResponse::Ok().json(response))
}

// Handler for setting the model for current AI provider
pub async fn set_ai_model(
    req: web::Json<SetModelRequest>,
    state: web::Data<DashboardState>,
) -> Result<impl Responder, ApiError> {
    debug!(
        "Handling POST /api/dashboard/ai/models/set with model: {}",
        req.model_name
    );

    let current_provider = state.ai_service.get_current_provider_name().await;

    if let Some(provider_name) = current_provider {
        // Get current provider config
        let providers = state.ai_service.list_providers().await;
        if let Some(current_config) = providers.iter().find(|p| p.name == provider_name) {
            // Create updated config with new model
            let mut new_config = current_config.clone();
            new_config.model = req.model_name.clone();

            // Update the provider config
            state
                .ai_service
                .update_provider_config(&provider_name, new_config)
                .await
                .map_err(|e| ApiError::BadRequest(format!("Failed to update model: {}", e)))?;

            Ok(HttpResponse::Ok().json(serde_json::json!({
                "message": format!("Successfully set model to: {}", req.model_name),
                "model": req.model_name,
                "provider": provider_name
            })))
        } else {
            Err(ApiError::BadRequest(
                "Current provider configuration not found".to_string(),
            ))
        }
    } else {
        Err(ApiError::BadRequest("No current provider set".to_string()))
    }
}

// Request types for model configuration endpoints
#[derive(Debug, Deserialize)]
pub struct SetModelConfigRequest {
    pub role: String,
    pub provider: String,
    pub model_name: String,
    pub base_url: Option<String>,
    pub api_key: Option<String>,
}

// Handler for getting all model configurations (tool-calling, drafting)
pub async fn get_model_configs(
    state: web::Data<DashboardState>,
) -> Result<impl Responder, ApiError> {
    debug!("Handling GET /api/dashboard/ai/model-configs");

    let pool = match state.cache_service.db_pool.as_ref() {
        Some(p) => p,
        None => {
            return Err(ApiError::InternalError(
                "Database not initialized".to_string(),
            ))
        }
    };

    use crate::dashboard::services::ai::model_config;

    match model_config::get_all_model_configs(pool).await {
        Ok(configs) => Ok(HttpResponse::Ok().json(serde_json::json!({
            "configs": configs
        }))),
        Err(e) => {
            error!("Failed to get model configurations: {:?}", e);
            Err(ApiError::InternalError(format!(
                "Failed to get model configurations: {:?}",
                e
            )))
        }
    }
}

// Handler for setting a model configuration
pub async fn set_model_config(
    req: web::Json<SetModelConfigRequest>,
    state: web::Data<DashboardState>,
) -> Result<impl Responder, ApiError> {
    debug!(
        "Handling POST /api/dashboard/ai/model-configs with role: {}",
        req.role
    );

    let pool = match state.cache_service.db_pool.as_ref() {
        Some(p) => p,
        None => {
            return Err(ApiError::InternalError(
                "Database not initialized".to_string(),
            ))
        }
    };

    use crate::dashboard::services::ai::model_config::{
        set_model_config as save_model_config, ModelConfiguration,
    };

    let mut config = ModelConfiguration::new(&req.role, &req.provider, &req.model_name);

    if let Some(ref base_url) = req.base_url {
        config = config.with_base_url(base_url);
    }

    if let Some(ref api_key) = req.api_key {
        config = config.with_api_key(api_key);
    }

    match save_model_config(pool, &config).await {
        Ok(_) => Ok(HttpResponse::Ok().json(serde_json::json!({
            "message": format!("Successfully set {} model configuration", req.role),
            "config": config
        }))),
        Err(e) => {
            error!("Failed to set model configuration: {:?}", e);
            Err(ApiError::InternalError(format!(
                "Failed to set model configuration: {:?}",
                e
            )))
        }
    }
}

// Handler for getting models for a specific provider
pub async fn get_models_for_provider(
    query: web::Query<GetModelsForProviderQuery>,
    state: web::Data<DashboardState>,
) -> Result<impl Responder, ApiError> {
    debug!(
        "Handling GET /api/dashboard/ai/models-for-provider?provider={}",
        query.provider
    );

    // Get available models from the specified provider
    let available_models = match state
        .ai_service
        .get_available_models_for_provider(&query.provider)
        .await
    {
        Ok(models) => models,
        Err(e) => {
            warn!(
                "Failed to fetch models from provider {}: {:?}",
                query.provider, e
            );
            // Return empty list if API call fails
            vec![]
        }
    };

    Ok(HttpResponse::Ok().json(serde_json::json!({
        "provider": query.provider,
        "available_models": available_models
    })))
}

#[derive(Debug, Deserialize)]
pub struct GetModelsForProviderQuery {
    pub provider: String,
}

// ============================================================================
// Sampler Configuration API
// ============================================================================
