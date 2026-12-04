// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Saving attachments to disk with their metadata, and deleting them.

use super::*;

/// Save an attachment to filesystem and record metadata in database
pub async fn save_attachment(
    pool: &SqlitePool,
    account: &str,
    message_id: &str,
    mime_part: &MimePart,
) -> Result<AttachmentInfo, AttachmentError> {
    // Get filename from content disposition or generate one
    let filename = mime_part
        .content_disposition
        .as_ref()
        .and_then(|cd| cd.filename())
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            // Generate filename from content type
            let ext = match mime_part.content_type.sub_type.as_str() {
                "pdf" => "pdf",
                "jpeg" | "jpg" => "jpg",
                "png" => "png",
                "gif" => "gif",
                "plain" => "txt",
                "html" => "html",
                _ => "bin",
            };
            format!("attachment_{}.{}", Utc::now().timestamp(), ext)
        });

    // Get secure storage path with validation
    let storage_path = get_attachment_path(account, message_id, &filename)?;

    // Note: validate_path_containment already creates directories as needed
    // Write attachment to filesystem using the validated path
    let mut file = fs::File::create(&storage_path)?;
    file.write_all(&mime_part.body)?;

    debug!("Saved attachment {} to {:?}", filename, storage_path);

    let size_bytes = mime_part.body.len() as i64;
    let content_type = Some(mime_part.content_type.mime_type());
    let content_id = mime_part.content_id.clone();
    let relative_path = storage_path.to_string_lossy().to_string();

    // Insert metadata into database
    sqlx::query(
        r#"
        INSERT INTO attachment_metadata
            (message_id, account_email, filename, size_bytes, content_type, content_id, storage_path)
        VALUES (?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT(message_id, account_email, filename) DO UPDATE SET
            size_bytes = excluded.size_bytes,
            content_type = excluded.content_type,
            content_id = excluded.content_id,
            storage_path = excluded.storage_path,
            downloaded_at = CURRENT_TIMESTAMP
        "#
    )
    .bind(message_id)
    .bind(account)
    .bind(&filename)
    .bind(size_bytes)
    .bind(&content_type)
    .bind(&content_id)
    .bind(&relative_path)
    .execute(pool)
    .await?;

    info!(
        "Saved attachment metadata for {} (message: {}, content_id: {:?})",
        filename, message_id, content_id
    );

    Ok(AttachmentInfo {
        filename,
        size_bytes,
        content_type,
        content_id,
        downloaded_at: Utc::now(),
        storage_path: relative_path,
    })
}

/// Delete all attachments for an email
pub async fn delete_attachments_for_email(
    pool: &SqlitePool,
    message_id: &str,
    account: &str,
) -> Result<(), AttachmentError> {
    let storage_root = get_storage_root();

    // Get attachment metadata before deleting
    let attachments = get_attachments_metadata(pool, account, message_id).await?;

    // Delete from filesystem with path validation
    for attachment in &attachments {
        // Re-validate path containment before deletion to prevent symlink attacks
        let path = Path::new(&attachment.storage_path);
        match validate_path_containment(&storage_root, path) {
            Ok(validated_path) => {
                if validated_path.exists() {
                    if let Err(e) = fs::remove_file(&validated_path) {
                        warn!(
                            "Failed to delete attachment file {:?}: {}",
                            validated_path, e
                        );
                    } else {
                        debug!("Deleted attachment file: {:?}", validated_path);
                    }
                }
            }
            Err(e) => {
                warn!("Skipping deletion of suspicious path {:?}: {}", path, e);
            }
        }
    }

    // Clean up empty directories with sanitization
    let sanitized_account = sanitize_message_id(account);
    let sanitized_id = sanitize_message_id(message_id);
    let message_dir = storage_root.join(&sanitized_account).join(&sanitized_id);

    // Validate the directory path before attempting removal
    if let Ok(validated_dir) = validate_path_containment(&storage_root, &message_dir) {
        if validated_dir.exists() {
            if let Err(e) = fs::remove_dir(&validated_dir) {
                debug!(
                    "Could not remove message dir {:?}: {} (may not be empty)",
                    validated_dir, e
                );
            }
        }
    }

    // Delete from database
    let deleted =
        sqlx::query("DELETE FROM attachment_metadata WHERE message_id = ? AND account_email = ?")
            .bind(message_id)
            .bind(account)
            .execute(pool)
            .await?
            .rows_affected();

    info!(
        "Deleted {} attachment(s) for message {} (account: {})",
        deleted, message_id, account
    );

    Ok(())
}

/// Store attachment metadata during email sync without downloading file contents.
/// Uses empty storage_path since files are not yet downloaded.
/// On conflict, only updates metadata fields (size, content_type, content_id)
/// and preserves any existing storage_path from a prior download.
pub async fn store_attachment_metadata_from_mime(
    pool: &SqlitePool,
    account: &str,
    message_id: &str,
    attachments: &[MimePart],
) -> Result<usize, AttachmentError> {
    let mut stored = 0;
    for mime_part in attachments {
        let filename = mime_part
            .content_disposition
            .as_ref()
            .and_then(|d| d.filename().cloned())
            .unwrap_or_else(|| {
                let ext = match mime_part.content_type.sub_type.as_str() {
                    "pdf" => "pdf",
                    "jpeg" | "jpg" => "jpg",
                    "png" => "png",
                    "gif" => "gif",
                    "plain" => "txt",
                    "html" => "html",
                    _ => "bin",
                };
                format!("attachment_{}.{}", stored, ext)
            });

        let size_bytes = mime_part.body.len() as i64;
        let content_type = Some(mime_part.content_type.mime_type());
        let content_id = mime_part.content_id.clone();

        sqlx::query(
            r#"
            INSERT INTO attachment_metadata
                (message_id, account_email, filename, size_bytes, content_type, content_id, storage_path)
            VALUES (?, ?, ?, ?, ?, ?, '')
            ON CONFLICT(message_id, account_email, filename) DO UPDATE SET
                size_bytes = excluded.size_bytes,
                content_type = excluded.content_type,
                content_id = excluded.content_id
            "#
        )
        .bind(message_id)
        .bind(account)
        .bind(&filename)
        .bind(size_bytes)
        .bind(&content_type)
        .bind(&content_id)
        .execute(pool)
        .await?;

        stored += 1;
    }
    Ok(stored)
}
