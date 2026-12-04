// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Reading stored attachments: metadata, lookup by Content-ID, ZIP archives and file content.

use super::*;

/// Get attachment metadata for an email by message-id
pub async fn get_attachments_metadata(
    pool: &SqlitePool,
    account: &str,
    message_id: &str,
) -> Result<Vec<AttachmentInfo>, AttachmentError> {
    let attachments = sqlx::query_as::<
        _,
        (
            String,
            i64,
            Option<String>,
            Option<String>,
            DateTime<Utc>,
            String,
        ),
    >(
        r#"
        SELECT filename, size_bytes, content_type, content_id, downloaded_at, storage_path
        FROM attachment_metadata
        WHERE message_id = ? AND account_email = ?
        ORDER BY downloaded_at ASC
        "#,
    )
    .bind(message_id)
    .bind(account)
    .fetch_all(pool)
    .await?;

    Ok(attachments
        .into_iter()
        .map(
            |(filename, size_bytes, content_type, content_id, downloaded_at, storage_path)| {
                AttachmentInfo {
                    filename,
                    size_bytes,
                    content_type,
                    content_id,
                    downloaded_at,
                    storage_path,
                }
            },
        )
        .collect())
}

/// Get an inline attachment by Content-ID
pub async fn get_attachment_by_content_id(
    pool: &SqlitePool,
    account: &str,
    message_id: &str,
    content_id: &str,
) -> Result<Option<AttachmentInfo>, AttachmentError> {
    // Normalize content_id by removing angle brackets if present
    let normalized_cid = content_id.trim_start_matches('<').trim_end_matches('>');

    let attachment = sqlx::query_as::<
        _,
        (
            String,
            i64,
            Option<String>,
            Option<String>,
            DateTime<Utc>,
            String,
        ),
    >(
        r#"
        SELECT filename, size_bytes, content_type, content_id, downloaded_at, storage_path
        FROM attachment_metadata
        WHERE message_id = ? AND account_email = ?
          AND (content_id = ? OR content_id = ? OR content_id = ?)
        LIMIT 1
        "#,
    )
    .bind(message_id)
    .bind(account)
    .bind(content_id) // Try exact match
    .bind(normalized_cid) // Try without brackets
    .bind(format!("<{}>", normalized_cid)) // Try with brackets
    .fetch_optional(pool)
    .await?;

    Ok(attachment.map(
        |(filename, size_bytes, content_type, content_id, downloaded_at, storage_path)| {
            AttachmentInfo {
                filename,
                size_bytes,
                content_type,
                content_id,
                downloaded_at,
                storage_path,
            }
        },
    ))
}

/// Create a ZIP archive of all attachments for an email
pub async fn create_zip_archive(
    pool: &SqlitePool,
    account: &str,
    message_id: &str,
    output_path: &Path,
) -> Result<PathBuf, AttachmentError> {
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    let storage_root = get_storage_root();
    let attachments = get_attachments_metadata(pool, account, message_id).await?;

    if attachments.is_empty() {
        return Err(AttachmentError::NotFound(
            "No attachments found".to_string(),
        ));
    }

    // Create output directory if needed
    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let file = fs::File::create(output_path)?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .unix_permissions(0o644);

    let mut files_added = 0;
    for attachment in &attachments {
        let path = Path::new(&attachment.storage_path);

        // Validate path containment before reading
        match validate_path_containment(&storage_root, path) {
            Ok(validated_path) => {
                if validated_path.exists() {
                    // Sanitize filename for ZIP entry (prevent zip slip attacks)
                    let safe_filename = sanitize_filename(&attachment.filename)
                        .unwrap_or_else(|_| format!("attachment_{}", files_added));

                    zip.start_file(&safe_filename, options)?;
                    let content = fs::read(&validated_path)?;
                    zip.write_all(&content)?;
                    debug!("Added {} to ZIP archive", safe_filename);
                    files_added += 1;
                } else {
                    warn!("Attachment file not found: {:?}", validated_path);
                }
            }
            Err(e) => {
                warn!("Skipping suspicious attachment path {:?}: {}", path, e);
            }
        }
    }

    zip.finish()?;
    info!(
        "Created ZIP archive at {:?} with {} files",
        output_path, files_added
    );

    Ok(output_path.to_path_buf())
}

/// Read a single attachment's content from disk, returning base64-encoded data
pub async fn read_attachment_content(
    pool: &SqlitePool,
    account: &str,
    message_id: &str,
    filename: &str,
) -> Result<(String, String, Vec<u8>), AttachmentError> {
    // Look up attachment metadata from DB
    let row = sqlx::query(
        "SELECT storage_path, content_type FROM attachment_metadata
         WHERE message_id = ? AND account_email = ? AND filename = ?",
    )
    .bind(message_id)
    .bind(account)
    .bind(filename)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| {
        AttachmentError::NotFound(format!(
            "Attachment '{}' not found for message {}",
            filename, message_id
        ))
    })?;

    let storage_path: String = sqlx::Row::get(&row, "storage_path");
    let content_type: Option<String> = sqlx::Row::get(&row, "content_type");

    if storage_path.is_empty() {
        return Err(AttachmentError::NotFound(format!(
            "Attachment '{}' has metadata only (not yet downloaded from IMAP)",
            filename
        )));
    }

    // Validate path is within storage root before reading
    let storage_root = get_storage_root();
    let full_path = PathBuf::from(&storage_path);
    validate_path_containment(&storage_root, &full_path)?;

    let content = fs::read(&full_path)?;
    let mime = content_type.unwrap_or_else(|| "application/octet-stream".to_string());

    Ok((filename.to_string(), mime, content))
}
