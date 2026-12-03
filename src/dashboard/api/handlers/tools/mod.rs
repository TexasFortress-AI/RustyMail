// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! One async fn per MCP tool, grouped by area; execute_mcp_tool_inner dispatches to them.

pub(super) mod analysis;
pub(super) mod attachment_files;
pub(super) mod attachments;
pub(super) mod evidence;
pub(super) mod filters;
pub(super) mod flags;
pub(super) mod folders;
pub(super) mod jobs;
pub(super) mod lookups;
pub(super) mod mailbox_info;
pub(super) mod moves;
pub(super) mod sending;

use super::*;

/// Inner function that executes MCP tools and returns raw JSON result
/// Can be called from both HTTP handler and MCP protocol handler
pub async fn execute_mcp_tool_inner(
    state: &DashboardState,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
    debug!(
        "Executing MCP tool: {} with params: {:?}",
        tool_name, params
    );

    // Get the email service from the state
    let email_service = state.email_service.clone();

    // Create a temporary web::Data wrapper for helper functions that need it
    let state_data = web::Data::new(state.clone());

    // Execute the appropriate tool
    let result = match tool_name {
        "list_folders" => folders::list_folders(state_data, email_service, tool_name, params).await,
        "list_folders_hierarchical" => {
            folders::list_folders_hierarchical(state_data, email_service, tool_name, params).await
        }
        "create_folder" => {
            folders::create_folder(state_data, email_service, tool_name, params).await
        }
        "delete_folder" => {
            folders::delete_folder(state_data, email_service, tool_name, params).await
        }
        "rename_folder" => {
            folders::rename_folder(state_data, email_service, tool_name, params).await
        }
        "fetch_emails_with_mime" => {
            mailbox_info::fetch_emails_with_mime(state_data, email_service, tool_name, params).await
        }
        // Cache-based tools
        "list_cached_emails" => {
            lookups::list_cached_emails(state, state_data, tool_name, params).await
        }
        "get_email_by_uid" => lookups::get_email_by_uid(state, state_data, tool_name, params).await,
        "get_email_by_index" => {
            lookups::get_email_by_index(state, state_data, tool_name, params).await
        }
        "count_emails_in_folder" => {
            mailbox_info::count_emails_in_folder(state, state_data, tool_name, params).await
        }
        "get_folder_stats" => {
            mailbox_info::get_folder_stats(state, state_data, tool_name, params).await
        }
        "search_cached_emails" => {
            mailbox_info::search_cached_emails(state, state_data, tool_name, params).await
        }
        "atomic_move_message" => {
            moves::atomic_move_message(state_data, email_service, tool_name, params).await
        }
        "atomic_batch_move" => {
            moves::atomic_batch_move(state_data, email_service, tool_name, params).await
        }
        "mark_as_read" => flags::mark_as_read(state_data, email_service, tool_name, params).await,
        "mark_as_unread" => {
            flags::mark_as_unread(state_data, email_service, tool_name, params).await
        }
        "mark_as_deleted" => {
            flags::mark_as_deleted(state_data, email_service, tool_name, params).await
        }
        "delete_messages" => {
            flags::delete_messages(state_data, email_service, tool_name, params).await
        }
        "undelete_messages" => {
            flags::undelete_messages(state_data, email_service, tool_name, params).await
        }
        "expunge" => moves::expunge(state_data, email_service, tool_name, params).await,
        "list_accounts" => mailbox_info::list_accounts(state, tool_name).await,
        "send_email" => sending::send_email(state, tool_name, params).await,
        "list_email_attachments" => {
            attachments::list_email_attachments(state, state_data, email_service, tool_name, params)
                .await
        }
        "download_email_attachments" => {
            attachment_files::download_email_attachments(
                state,
                state_data,
                email_service,
                tool_name,
                params,
            )
            .await
        }
        "cleanup_attachments" => {
            attachments::cleanup_attachments(state, state_data, tool_name, params).await
        }
        "get_attachment_content" => {
            attachment_files::get_attachment_content(
                state,
                state_data,
                email_service,
                tool_name,
                params,
            )
            .await
        }
        // === Job Management Tools ===
        "list_jobs" => jobs::list_jobs(state, tool_name, params).await,
        "get_job_status" => jobs::get_job_status(state, tool_name, params).await,
        "cancel_job" => jobs::cancel_job(state, tool_name, params).await,
        "get_email_synopsis" => {
            analysis::get_email_synopsis(state, state_data, tool_name, params).await
        }
        "get_email_thread" => {
            analysis::get_email_thread(state, state_data, tool_name, params).await
        }
        "search_by_domain" => {
            analysis::search_by_domain(state, state_data, tool_name, params).await
        }
        "get_address_report" => {
            analysis::get_address_report(state, state_data, tool_name, params).await
        }
        "list_emails_by_flag" => {
            filters::list_emails_by_flag(state, state_data, tool_name, params).await
        }
        "search_by_attachment_type" => {
            evidence::search_by_attachment_type(state, state_data, tool_name, params).await
        }
        "sync_emails" => analysis::sync_emails(state, state_data, tool_name, params).await,
        "export_folder_metadata" => {
            evidence::export_folder_metadata(state, state_data, tool_name, params).await
        }
        "filter_emails_by_subject" => {
            filters::filter_emails_by_subject(state, state_data, tool_name, params).await
        }
        "batch_get_synopsis" => {
            filters::batch_get_synopsis(state, state_data, tool_name, params).await
        }
        "export_evidence" => evidence::export_evidence(state, state_data, tool_name, params).await,
        _ => {
            // For other tools not yet implemented
            serde_json::json!({
                "success": false,
                "message": format!("Tool '{}' execution not yet implemented", tool_name),
                "tool": tool_name
            })
        }
    };

    result
}
