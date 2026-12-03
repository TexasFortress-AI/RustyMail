// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! MCP tool: Exporting evidence and folder metadata; finding mail by attachment type.

use super::super::*;

pub(crate) async fn export_folder_metadata(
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

    let format = params.get("format").and_then(|v| v.as_str());
    let fields = params.get("fields").and_then(|v| v.as_str());
    let limit = params
        .get("limit")
        .and_then(|v| v.as_u64())
        .map(|v| v as usize);

    match state.cache_service.db_pool.as_ref() {
        Some(pool) => {
            let exporter = crate::metadata_export::MetadataExporter::new(pool.clone());
            match exporter
                .export(&account_id, &folder, format, fields, limit)
                .await
            {
                Ok(result) => serde_json::json!({
                    "success": true,
                    "data": {
                        "file_path": result.file_path,
                        "email_count": result.email_count,
                        "format": result.format,
                    },
                    "tool": tool_name
                }),
                Err(e) => serde_json::json!({
                    "success": false,
                    "error": format!("Metadata export failed: {}", e),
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

pub(crate) async fn export_evidence(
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

    let folder = params.get("folder").and_then(|v| v.as_str());
    let search_query = params.get("search_query").and_then(|v| v.as_str());
    let output_path = params.get("output_path").and_then(|v| v.as_str());

    match state.cache_service.db_pool.as_ref() {
        Some(pool) => {
            let exporter = crate::evidence_export::EvidenceExporter::new(
                state.cache_service.clone(),
                pool.clone(),
            );
            match exporter
                .export(&account_id, folder, search_query, output_path)
                .await
            {
                Ok(result) => serde_json::json!({
                    "success": true,
                    "data": {
                        "export_path": result.export_path,
                        "email_count": result.email_count,
                        "attachment_count": result.attachment_count,
                    },
                    "tool": tool_name
                }),
                Err(e) => serde_json::json!({
                    "success": false,
                    "error": format!("Export failed: {}", e),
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

pub(crate) async fn search_by_attachment_type(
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

    let mime_types: Vec<String> = params
        .get("mime_types")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();

    let limit = params.get("limit").and_then(|v| v.as_u64()).unwrap_or(50) as usize;

    let pool = state.cache_service.db_pool.as_ref();
    match pool {
        Some(pool) => {
            match crate::dashboard::services::attachment_storage::search_by_attachment_type(
                pool,
                &account_id,
                &mime_types,
                limit,
            )
            .await
            {
                Ok(results) => serde_json::json!({
                    "success": true,
                    "data": results,
                    "count": results.len(),
                    "tool": tool_name
                }),
                Err(e) => serde_json::json!({
                    "success": false,
                    "error": format!("Search failed: {}", e),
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
