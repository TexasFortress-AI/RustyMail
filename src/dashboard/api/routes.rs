// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

use super::accounts;
use super::attachments;
use super::auth_middleware::require_api_key;
use super::config;
use super::handlers;
use super::health;
use super::oauth;
use super::session::{self, SESSION_PATH};
use super::sse;
use actix_web::dev::HttpServiceFactory;
use actix_web::web;
use actix_web_lab::middleware::from_fn as mw_from_fn;
use log::info;

/// Path prefix of every dashboard API route.
pub const DASHBOARD_SCOPE: &str = "/api/dashboard";
/// Where Microsoft redirects the browser after sign-in (relative to the scope).
pub const GOOGLE_CALLBACK_PATH: &str = "/oauth/callback/google";
pub const MICROSOFT_CALLBACK_PATH: &str = "/oauth/callback/microsoft";

/// The dashboard API scope. Every route in it requires the API key
/// (see `auth_middleware`).
pub fn configure_routes() -> impl HttpServiceFactory {
    web::scope(DASHBOARD_SCOPE)
        .wrap(mw_from_fn(require_api_key))
        // Browser login (exempt from the key check), status and logout
        .route(SESSION_PATH, web::post().to(session::login))
        .route(SESSION_PATH, web::get().to(session::status))
        .route(SESSION_PATH, web::delete().to(session::logout))
        .route("/stats", web::get().to(handlers::get_dashboard_stats))
        .route("/clients", web::get().to(handlers::get_connected_clients))
        .route("/config", web::get().to(config::get_config))
        .route("/config/imap", web::put().to(config::update_imap))
        .route("/config/rest", web::put().to(config::update_rest))
        .route("/config/dashboard", web::put().to(config::update_dashboard))
        .route("/config/validate", web::get().to(config::validate_config))
        .route("/chatbot/query", web::post().to(handlers::query_chatbot))
        .route("/chatbot/stream", web::post().to(handlers::stream_chatbot))
        .route("/mcp/tools", web::get().to(handlers::list_mcp_tools))
        .route("/mcp/execute", web::post().to(handlers::execute_mcp_tool))
        // AI provider management endpoints
        .route("/ai/providers", web::get().to(handlers::get_ai_providers))
        .route(
            "/ai/providers/set",
            web::post().to(handlers::set_ai_provider),
        )
        // AI model management endpoints
        .route("/ai/models", web::get().to(handlers::get_ai_models))
        .route("/ai/models/set", web::post().to(handlers::set_ai_model))
        // AI model configuration endpoints (for tool-calling and drafting models)
        .route(
            "/ai/model-configs",
            web::get().to(handlers::get_model_configs),
        )
        .route(
            "/ai/model-configs",
            web::post().to(handlers::set_model_config),
        )
        .route(
            "/ai/models-for-provider",
            web::get().to(handlers::get_models_for_provider),
        )
        // AI sampler configuration endpoints
        .route(
            "/ai/sampler-configs",
            web::get().to(handlers::get_sampler_config),
        )
        .route(
            "/ai/sampler-configs",
            web::post().to(handlers::set_sampler_config),
        )
        .route(
            "/ai/sampler-configs",
            web::delete().to(handlers::delete_sampler_config),
        )
        .route(
            "/ai/sampler-configs/list",
            web::get().to(handlers::list_sampler_configs),
        )
        .route(
            "/ai/sampler-configs/defaults",
            web::get().to(handlers::get_env_defaults),
        )
        .route(
            "/ai/sampler-configs/presets",
            web::get().to(handlers::get_sampler_presets),
        )
        .route(
            "/ai/sampler-configs/presets/import",
            web::post().to(handlers::import_sampler_presets),
        )
        // Email sync endpoints
        .route(
            "/sync/trigger",
            web::post().to(handlers::trigger_email_sync),
        )
        .route("/sync/flags", web::post().to(handlers::sync_flags))
        .route("/sync/status", web::get().to(handlers::get_sync_status))
        .route("/sync/storage", web::get().to(handlers::get_mail_storage))
        // Email cache endpoints
        .route("/folders", web::get().to(handlers::list_folders))
        .route(
            "/cached-folders",
            web::get().to(handlers::list_cached_folders),
        )
        .route("/inbox/activity", web::get().to(handlers::inbox_activity))
        .route("/inbox/focus", web::post().to(handlers::focus_inbox))
        .route("/emails", web::get().to(handlers::get_cached_emails))
        // Search over every folder and account
        .route("/search", web::get().to(handlers::search_mail))
        .route(
            "/search/person",
            web::get().to(handlers::get_person_summary),
        )
        .route("/search/answer", web::get().to(handlers::answer_from_mail))
        // SMTP email sending endpoint
        .route("/emails/send", web::post().to(handlers::send_email))
        // Save a draft for the owner to review (sends nothing)
        .route("/emails/draft", web::post().to(handlers::save_draft))
        .route(
            "/emails/send/{id}",
            web::get().to(handlers::submission_status),
        )
        // Email deletion endpoint
        .route("/emails/delete", web::post().to(handlers::delete_email))
        .route("/emails/move", web::post().to(handlers::move_email))
        // Working through the inbox, and the lists the decisions fill
        .route("/process/queue", web::get().to(handlers::get_process_queue))
        .route("/process/decide", web::post().to(handlers::decide_mail))
        .route("/process/undo", web::post().to(handlers::undo_decision))
        .route(
            "/process/decisions",
            web::get().to(handlers::get_recent_decisions),
        )
        .route(
            "/process/remembered-folder",
            web::delete().to(handlers::forget_remembered_folder),
        )
        // The other apps this one talks to
        .route("/connections", web::get().to(handlers::get_connections))
        .route("/connections/{app}", web::put().to(handlers::connect_app))
        .route(
            "/connections/{app}/enabled",
            web::put().to(handlers::switch_app),
        )
        .route(
            "/connections/{app}",
            web::delete().to(handlers::disconnect_app),
        )
        .route(
            "/connections/{app}/test",
            web::post().to(handlers::test_connection),
        )
        .route("/follow-ups", web::get().to(handlers::get_follow_ups))
        .route(
            "/follow-ups/sync",
            web::post().to(handlers::sync_follow_ups),
        )
        .route("/follow-ups/{id}", web::get().to(handlers::get_follow_up))
        .route(
            "/follow-ups/{id}/done",
            web::post().to(handlers::set_follow_up_done),
        )
        .route("/events", web::get().to(sse::sse_handler))
        // Account management endpoints
        .route(
            "/accounts/auto-config",
            web::post().to(accounts::auto_configure),
        )
        .route("/accounts", web::post().to(accounts::create_account))
        .route("/accounts", web::get().to(accounts::list_accounts))
        .route(
            "/accounts/default",
            web::get().to(accounts::get_default_account),
        )
        .route("/accounts/{id}", web::get().to(accounts::get_account))
        .route("/accounts/{id}", web::put().to(accounts::update_account))
        .route("/accounts/{id}", web::delete().to(accounts::delete_account))
        .route(
            "/accounts/{id}/default",
            web::post().to(accounts::set_default_account),
        )
        .route(
            "/accounts/{id}/connection-status",
            web::get().to(accounts::get_connection_status),
        )
        .route(
            "/accounts/{id}/validate",
            web::post().to(accounts::validate_connection),
        )
        // Subscription management endpoints
        .route(
            "/events/types",
            web::get().to(handlers::get_available_event_types),
        )
        .route(
            "/clients/{client_id}/subscriptions",
            web::get().to(handlers::get_client_subscriptions),
        )
        .route(
            "/clients/{client_id}/subscriptions",
            web::put().to(handlers::update_client_subscriptions),
        )
        .route(
            "/clients/{client_id}/subscribe",
            web::post().to(handlers::subscribe_to_event),
        )
        .route(
            "/clients/{client_id}/unsubscribe",
            web::post().to(handlers::unsubscribe_from_event),
        )
        // Attachment management endpoints
        .route(
            "/attachments/list",
            web::get().to(attachments::list_attachments),
        )
        .route(
            "/attachments/{message_id}/zip",
            web::get().to(attachments::download_attachments_zip),
        )
        .route(
            "/attachments/{message_id}/inline/{content_id}",
            web::get().to(attachments::download_inline_attachment),
        )
        .route(
            "/attachments/{message_id}/{filename}",
            web::get().to(attachments::download_attachment),
        )
        // Jobs management endpoints
        .route("/jobs", web::get().to(handlers::get_jobs))
        .route(
            "/jobs/finished",
            web::delete().to(handlers::clear_finished_jobs),
        )
        .route("/jobs/cancel", web::post().to(handlers::cancel_job))
        .route("/jobs/pause", web::post().to(handlers::pause_job))
        .route("/jobs/resume", web::post().to(handlers::resume_job))
        .route(
            "/jobs/process-emails",
            web::post().to(handlers::start_process_email_instructions),
        )
        .route("/jobs/{job_id}", web::get().to(handlers::get_job))
        .route(
            "/jobs/{job_id}",
            web::delete().to(handlers::delete_job_handler),
        )
        // OAuth endpoints
        .route(
            "/oauth/google/authorize",
            web::post().to(oauth::google_authorize),
        )
        .route(
            "/oauth/google/complete",
            web::post().to(oauth::google_complete),
        )
        .route(GOOGLE_CALLBACK_PATH, web::get().to(oauth::google_callback))
        .route("/oauth/status", web::get().to(oauth::oauth_status))
        .route(
            "/oauth/microsoft/authorize",
            web::get().to(oauth::microsoft_authorize),
        )
        .route(
            MICROSOFT_CALLBACK_PATH,
            web::get().to(oauth::microsoft_callback),
        )
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    info!("Configuring dashboard routes (/api/dashboard)");
    cfg.service(configure_routes());

    // Add health check endpoints
    health::configure_health_routes(cfg);
}
