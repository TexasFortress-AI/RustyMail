// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! MCP tool: Downloading attachments and reading their content.

use super::super::*;
use crate::dashboard::services::email::EmailService;
use std::sync::Arc;

pub(crate) async fn download_email_attachments(
    state: &DashboardState,
    state_data: web::Data<DashboardState>,
    email_service: Arc<EmailService>,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
    use crate::dashboard::services::attachment_storage;

    // Get account ID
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

    // Get database pool
    let db_pool = match state.cache_service.db_pool.as_ref() {
        Some(pool) => pool,
        None => {
            return serde_json::json!({
                "success": false,
                "error": "Database not available",
                "tool": tool_name
            })
        }
    };

    // Determine message_id - either directly provided or resolve from folder+uid
    // Also track folder and uid for potential IMAP fetch
    let (message_id, folder_opt, uid_opt) =
        if let Some(msg_id) = params.get("message_id").and_then(|v| v.as_str()) {
            // message_id provided directly - no folder/uid available
            (msg_id.to_string(), None, None)
        } else {
            // Resolve from folder + uid
            let folder = match params.get("folder").and_then(|v| v.as_str()) {
                Some(f) => f,
                None => {
                    return serde_json::json!({
                        "success": false,
                        "error": "folder parameter required when message_id not provided",
                        "tool": tool_name
                    })
                }
            };

            let uid = match params.get("uid").and_then(|v| v.as_u64()) {
                Some(u) => u as u32,
                None => {
                    return serde_json::json!({
                        "success": false,
                        "error": "uid parameter required when message_id not provided",
                        "tool": tool_name
                    })
                }
            };

            // Fetch email to get message_id
            let msg_id = match email_service
                .fetch_emails_for_account(folder, &[uid], &account_id)
                .await
            {
                Ok(mut emails) if !emails.is_empty() => {
                    let email = emails.remove(0);
                    attachment_storage::ensure_message_id(&email, &account_id)
                }
                Ok(_) => {
                    return serde_json::json!({
                        "success": false,
                        "error": format!("Email with UID {} not found", uid),
                        "tool": tool_name
                    })
                }
                Err(e) => {
                    return serde_json::json!({
                        "success": false,
                        "error": format!("Failed to fetch email: {}", e),
                        "tool": tool_name
                    })
                }
            };

            (msg_id, Some(folder.to_string()), Some(uid))
        };

    // Check if attachments exist in database, fetch from IMAP if not
    let attachments =
        match attachment_storage::get_attachments_metadata(db_pool, &account_id, &message_id).await
        {
            Ok(atts) => atts,
            Err(e) => {
                return serde_json::json!({
                    "success": false,
                    "error": format!("Failed to get attachments: {}", e),
                    "tool": tool_name
                })
            }
        };

    // Unless every attachment is already on disk (sync records them as
    // metadata only), fetch them from IMAP when we have folder+uid
    let on_disk = crate::dashboard::services::attachment_presence::all_downloaded(&attachments);
    if let (false, Some(folder), Some(uid)) = (on_disk, folder_opt.as_ref(), uid_opt) {
        debug!(
            "No attachments in database for message_id {}. Fetching from IMAP...",
            message_id
        );

        // Fetch email with attachments from IMAP (this will save them to DB)
        match email_service
            .fetch_email_with_attachments(folder, uid, &account_id)
            .await
        {
            Ok((_, attachment_infos)) => {
                // Attachments now saved to database
                debug!(
                    "Successfully fetched and saved {} attachments from IMAP",
                    attachment_infos.len()
                );

                // Re-query to confirm attachments were persisted (ZIP path reloads from DB).
                if let Err(e) =
                    attachment_storage::get_attachments_metadata(db_pool, &account_id, &message_id)
                        .await
                {
                    return serde_json::json!({
                        "success": false,
                        "error": format!("Failed to get attachments after IMAP fetch: {}", e),
                        "tool": tool_name
                    });
                }
            }
            Err(e) => {
                return serde_json::json!({
                    "success": false,
                    "error": format!("Failed to fetch attachments from IMAP: {}", e),
                    "tool": tool_name
                })
            }
        }
    }

    // Check if user wants ZIP archive
    let create_zip = params
        .get("create_zip")
        .and_then(|v| v.as_bool())
        .unwrap_or(true); // Default to ZIP for convenience

    if create_zip {
        // Create ZIP archive
        let temp_dir = std::env::temp_dir();
        let sanitized_id = attachment_storage::sanitize_message_id(&message_id);
        let zip_path = temp_dir.join(format!("rustymail_attachments_{}.zip", sanitized_id));

        match attachment_storage::create_zip_archive(db_pool, &account_id, &message_id, &zip_path)
            .await
        {
            Ok(result_path) => {
                serde_json::json!({
                    "success": true,
                    "data": {
                        "message": "ZIP archive created",
                        "zip_path": result_path.to_string_lossy(),
                        "message_id": message_id,
                        "account_id": account_id,
                    },
                    "tool": tool_name
                })
            }
            Err(e) => {
                serde_json::json!({
                    "success": false,
                    "error": format!("Failed to create ZIP: {}", e),
                    "tool": tool_name
                })
            }
        }
    } else {
        // Just list attachment paths without creating ZIP
        match attachment_storage::get_attachments_metadata(db_pool, &account_id, &message_id).await
        {
            Ok(attachments) => {
                let paths: Vec<String> =
                    attachments.iter().map(|a| a.storage_path.clone()).collect();

                serde_json::json!({
                    "success": true,
                    "data": {
                        "message": "Attachment paths retrieved",
                        "paths": paths,
                        "attachments": attachments,
                        "message_id": message_id,
                        "account_id": account_id,
                    },
                    "tool": tool_name
                })
            }
            Err(e) => {
                serde_json::json!({
                    "success": false,
                    "error": format!("Failed to get attachments: {}", e),
                    "tool": tool_name
                })
            }
        }
    }
}

pub(crate) async fn get_attachment_content(
    state: &DashboardState,
    state_data: web::Data<DashboardState>,
    email_service: Arc<EmailService>,
    tool_name: &str,
    params: serde_json::Value,
) -> serde_json::Value {
    use crate::dashboard::api::attachment_content_reply::attachment_content_reply;
    use crate::dashboard::services::attachment_storage;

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

    let filename = match params.get("filename").and_then(|v| v.as_str()) {
        Some(f) => f.to_string(),
        None => {
            return serde_json::json!({
                "success": false,
                "error": "filename parameter is required",
                "tool": tool_name
            })
        }
    };

    let db_pool = match state.cache_service.db_pool.as_ref() {
        Some(pool) => pool,
        None => {
            return serde_json::json!({
                "success": false,
                "error": "Database not available",
                "tool": tool_name
            })
        }
    };

    // Resolve message_id from params or folder+uid
    let message_id = if let Some(mid) = params.get("message_id").and_then(|v| v.as_str()) {
        mid.to_string()
    } else {
        let folder = match params.get("folder").and_then(|v| v.as_str()) {
            Some(f) => f,
            None => {
                return serde_json::json!({
                    "success": false,
                    "error": "folder parameter required when message_id not provided",
                    "tool": tool_name
                })
            }
        };
        let uid = match params.get("uid").and_then(|v| v.as_u64()) {
            Some(u) => u as u32,
            None => {
                return serde_json::json!({
                    "success": false,
                    "error": "uid parameter required when message_id not provided",
                    "tool": tool_name
                })
            }
        };
        match state
            .cache_service
            .get_email_by_uid_for_account(folder, uid, &account_id)
            .await
        {
            Ok(Some(email)) => email.message_id.unwrap_or_default(),
            Ok(None) => {
                return serde_json::json!({
                    "success": false,
                    "error": format!("Email UID {} not found in {}", uid, folder),
                    "tool": tool_name
                })
            }
            Err(e) => {
                return serde_json::json!({
                    "success": false,
                    "error": format!("Failed to look up email: {}", e),
                    "tool": tool_name
                })
            }
        }
    };

    // Try reading from disk first; if metadata-only, fetch from IMAP
    match attachment_storage::read_attachment_content(db_pool, &account_id, &message_id, &filename)
        .await
    {
        Ok((_name, content_type, content)) => {
            attachment_content_reply(tool_name, &filename, &content_type, &content, &message_id)
        }
        Err(attachment_storage::AttachmentError::NotFound(msg))
            if msg.contains("not yet downloaded") =>
        {
            // Metadata exists but file not on disk - need IMAP fetch
            let folder = params
                .get("folder")
                .and_then(|v| v.as_str())
                .unwrap_or("INBOX");
            let uid = params.get("uid").and_then(|v| v.as_u64()).map(|u| u as u32);

            if let Some(uid) = uid {
                match email_service
                    .fetch_email_with_attachments(folder, uid, &account_id)
                    .await
                {
                    Ok(_) => {
                        // Retry reading after IMAP download
                        match attachment_storage::read_attachment_content(
                            db_pool,
                            &account_id,
                            &message_id,
                            &filename,
                        )
                        .await
                        {
                            Ok((_name, content_type, content)) => attachment_content_reply(
                                tool_name,
                                &filename,
                                &content_type,
                                &content,
                                &message_id,
                            ),
                            Err(e) => serde_json::json!({
                                "success": false,
                                "error": format!("Failed to read after IMAP fetch: {}", e),
                                "tool": tool_name
                            }),
                        }
                    }
                    Err(e) => serde_json::json!({
                        "success": false,
                        "error": format!("Failed to fetch from IMAP: {}", e),
                        "tool": tool_name
                    }),
                }
            } else {
                serde_json::json!({
                    "success": false,
                    "error": "Attachment not yet downloaded. Provide folder+uid to trigger IMAP fetch.",
                    "tool": tool_name
                })
            }
        }
        Err(e) => serde_json::json!({
            "success": false,
            "error": format!("Failed to read attachment: {}", e),
            "tool": tool_name
        }),
    }
}
