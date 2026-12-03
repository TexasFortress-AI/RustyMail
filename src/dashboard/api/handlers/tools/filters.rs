// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! MCP tool: Finding mail by flag or subject, and batch synopses.

use super::super::*;

pub(crate) async fn list_emails_by_flag(
    state: &DashboardState,
    state_data: web::Data<DashboardState>,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
    let account_id = match get_account_id_to_use(&params, &state_data).await {
        Ok(id) => id,
        Err(e) => {
            return serde_json::json!({
                "success": false,
                "error": format!("Failed to determine account: {}", e),
                "tool": tool_name
            })
        }
    };

    let folder = params
        .get("folder")
        .and_then(|v| v.as_str())
        .unwrap_or("INBOX");
    let limit = params.get("limit").and_then(|v| v.as_u64()).unwrap_or(50) as usize;
    let offset = params.get("offset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;

    let flags_include: Vec<String> = params
        .get("flags_include")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    let flags_exclude: Vec<String> = params
        .get("flags_exclude")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();

    // Shorthand: unread_only adds "Seen" to exclude list
    if params
        .get("unread_only")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        let mut exclude = flags_exclude;
        if !exclude.contains(&"Seen".to_string()) {
            exclude.push("Seen".to_string());
        }
        match state
            .cache_service
            .get_cached_emails_by_flags(
                folder,
                &account_id,
                &flags_include,
                &exclude,
                limit,
                offset,
            )
            .await
        {
            Ok(emails) => serde_json::json!({
                "success": true,
                "data": emails,
                "count": emails.len(),
                "folder": folder,
                "tool": tool_name
            }),
            Err(e) => serde_json::json!({
                "success": false,
                "error": format!("Failed to filter emails: {}", e),
                "tool": tool_name
            }),
        }
    } else {
        match state
            .cache_service
            .get_cached_emails_by_flags(
                folder,
                &account_id,
                &flags_include,
                &flags_exclude,
                limit,
                offset,
            )
            .await
        {
            Ok(emails) => serde_json::json!({
                "success": true,
                "data": emails,
                "count": emails.len(),
                "folder": folder,
                "tool": tool_name
            }),
            Err(e) => serde_json::json!({
                "success": false,
                "error": format!("Failed to filter emails: {}", e),
                "tool": tool_name
            }),
        }
    }
}

pub(crate) async fn filter_emails_by_subject(
    state: &DashboardState,
    state_data: web::Data<DashboardState>,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
    let account_id = match get_account_id_to_use(&params, &state_data).await {
        Ok(id) => id,
        Err(e) => {
            return serde_json::json!({
                "success": false,
                "error": format!("Failed to determine account: {}", e),
                "tool": tool_name
            })
        }
    };

    let folder = match params.get("folder").and_then(|v| v.as_str()) {
        Some(f) => f.to_string(),
        None => {
            return serde_json::json!({
                "success": false,
                "error": "folder parameter is required",
                "tool": tool_name
            })
        }
    };

    let patterns: Vec<String> = match params.get("subject_patterns").and_then(|v| v.as_array()) {
        Some(arr) => arr
            .iter()
            .filter_map(|v| v.as_str().map(|s| s.to_string()))
            .collect(),
        None => {
            return serde_json::json!({
                "success": false,
                "error": "subject_patterns parameter is required (array of strings)",
                "tool": tool_name
            })
        }
    };

    let match_mode = params.get("match_mode").and_then(|v| v.as_str());
    let sender_filter = params.get("sender_filter").and_then(|v| v.as_str());
    let recipient_filter = params.get("recipient_filter").and_then(|v| v.as_str());
    let date_after = params.get("date_after").and_then(|v| v.as_str());
    let date_before = params.get("date_before").and_then(|v| v.as_str());
    let max_results = params
        .get("max_results")
        .and_then(|v| v.as_u64())
        .map(|v| v as usize);

    match state.cache_service.db_pool.as_ref() {
        Some(pool) => {
            let filter = crate::filter_emails::SubjectFilter::new(pool.clone());
            match filter
                .filter(
                    &account_id,
                    &folder,
                    &patterns,
                    match_mode,
                    sender_filter,
                    recipient_filter,
                    date_after,
                    date_before,
                    max_results,
                )
                .await
            {
                Ok(result) => serde_json::json!({
                    "success": true,
                    "data": {
                        "account": result.account,
                        "folder": result.folder,
                        "patterns_used": result.patterns_used,
                        "match_mode": result.match_mode,
                        "total_matched": result.total_matched,
                        "results": result.results,
                    },
                    "tool": tool_name
                }),
                Err(e) => serde_json::json!({
                    "success": false,
                    "error": format!("Subject filter failed: {}", e),
                    "tool": tool_name
                }),
            }
        }
        None => serde_json::json!({
            "success": false,
            "error": "Database not available",
            "tool": tool_name
        }),
    }
}

pub(crate) async fn batch_get_synopsis(
    state: &DashboardState,
    state_data: web::Data<DashboardState>,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
    let account_id = match get_account_id_to_use(&params, &state_data).await {
        Ok(id) => id,
        Err(e) => {
            return serde_json::json!({
                "success": false,
                "error": format!("Failed to determine account: {}", e),
                "tool": tool_name
            })
        }
    };

    let folder = match params.get("folder").and_then(|v| v.as_str()) {
        Some(f) => f.to_string(),
        None => {
            return serde_json::json!({
                "success": false,
                "error": "folder parameter is required",
                "tool": tool_name
            })
        }
    };

    let uids: Vec<i64> = match params.get("uids").and_then(|v| v.as_array()) {
        Some(arr) => arr.iter().filter_map(|v| v.as_i64()).collect(),
        None => {
            return serde_json::json!({
                "success": false,
                "error": "uids parameter is required (array of integers)",
                "tool": tool_name
            })
        }
    };

    let max_chars = params
        .get("max_chars_per_synopsis")
        .and_then(|v| v.as_u64())
        .map(|v| v as usize);

    match state.cache_service.db_pool.as_ref() {
        Some(pool) => {
            let processor = crate::batch_synopsis::BatchSynopsisProcessor::new(pool.clone());
            match processor
                .process(&account_id, &folder, &uids, max_chars)
                .await
            {
                Ok(result) => serde_json::json!({
                    "success": true,
                    "data": {
                        "account": result.account,
                        "folder": result.folder,
                        "requested": result.requested,
                        "returned": result.returned,
                        "synopses": result.synopses,
                        "errors": result.errors,
                    },
                    "tool": tool_name
                }),
                Err(e) => serde_json::json!({
                    "success": false,
                    "error": format!("Batch synopsis failed: {}", e),
                    "tool": tool_name
                }),
            }
        }
        None => serde_json::json!({
            "success": false,
            "error": "Database not available",
            "tool": tool_name
        }),
    }
}
