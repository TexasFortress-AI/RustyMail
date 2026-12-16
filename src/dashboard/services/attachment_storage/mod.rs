// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

use crate::imap::types::{Email, MimePart};
use chrono::{DateTime, Utc};
use log::{debug, info, warn};
use serde::{Deserialize, Serialize};
use serde_json;
use sqlx::SqlitePool;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use thiserror::Error;

mod reading;
mod storing;
mod type_search;

pub use reading::*;
pub use storing::*;
pub use type_search::*;

#[derive(Error, Debug)]
pub enum AttachmentError {
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
    #[error("Database error: {0}")]
    DatabaseError(#[from] sqlx::Error),
    #[error("ZIP error: {0}")]
    ZipError(#[from] zip::result::ZipError),
    #[error("Attachment not found: {0}")]
    NotFound(String),
    #[error("Invalid message ID: {0}")]
    InvalidMessageId(String),
    #[error("Path traversal attempt detected")]
    PathTraversal,
    #[error("Invalid filename: {0}")]
    InvalidFilename(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttachmentInfo {
    pub filename: String,
    pub size_bytes: i64,
    pub content_type: Option<String>,
    pub content_id: Option<String>,
    pub downloaded_at: DateTime<Utc>,
    pub storage_path: String,
}

/// Result from searching emails by attachment content type.
/// Includes email context (uid, folder, subject) for cross-referencing.
#[derive(Debug, Clone, Serialize)]
pub struct AttachmentTypeMatch {
    pub uid: i64,
    pub folder: String,
    pub subject: Option<String>,
    pub filename: String,
    pub content_type: String,
    pub size: i64,
}

/// Sanitize message-id for safe filesystem use
/// Removes angle brackets and replaces invalid filesystem characters
pub fn sanitize_message_id(message_id: &str) -> String {
    message_id
        .trim_matches('<')
        .trim_matches('>')
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c => c,
        })
        .collect::<String>()
        .chars()
        .take(200) // Limit length for filesystem safety
        .collect()
}

/// Sanitize filename to prevent path traversal attacks
/// Rejects any filename containing path traversal patterns - fails closed for security
pub fn sanitize_filename(filename: &str) -> Result<String, AttachmentError> {
    // Reject null bytes
    if filename.contains('\0') {
        warn!("Path traversal attempt: null byte in filename");
        return Err(AttachmentError::InvalidFilename(
            "Null byte in filename".to_string(),
        ));
    }

    // Reject path traversal patterns - fail closed rather than silently sanitizing
    if filename.contains("..") {
        warn!("Path traversal attempt: '..' in filename '{}'", filename);
        return Err(AttachmentError::PathTraversal);
    }

    // Reject path separators - filenames shouldn't contain directory components
    if filename.contains('/') || filename.contains('\\') {
        warn!(
            "Path traversal attempt: path separator in filename '{}'",
            filename
        );
        return Err(AttachmentError::PathTraversal);
    }

    // Reject empty filenames
    if filename.is_empty() || filename == "." {
        warn!("Path traversal attempt: empty or dot filename");
        return Err(AttachmentError::InvalidFilename(
            "Invalid filename".to_string(),
        ));
    }

    // Additional sanitization: replace dangerous characters
    let sanitized: String = filename
        .chars()
        .map(|c| match c {
            ':' => '_', // Windows drive separator
            c => c,
        })
        .collect();

    // Limit length
    let result: String = sanitized.chars().take(255).collect();

    Ok(result)
}

/// Get the attachments storage root directory
pub fn get_storage_root() -> PathBuf {
    std::env::var("ATTACHMENTS_STORAGE_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("attachments"))
}

/// Validate that a path is safely contained within the storage root
/// Uses canonicalization to resolve symlinks and relative paths
fn validate_path_containment(
    storage_root: &Path,
    full_path: &Path,
) -> Result<PathBuf, AttachmentError> {
    // Ensure storage root exists and get its canonical form
    if !storage_root.exists() {
        fs::create_dir_all(storage_root)?;
    }
    let canonical_root = fs::canonicalize(storage_root)?;

    // For new files (that don't exist yet), we need to check the parent directory
    if full_path.exists() {
        // File exists - canonicalize it directly
        let canonical_path = fs::canonicalize(full_path)?;
        if !canonical_path.starts_with(&canonical_root) {
            warn!(
                "Path traversal attempt: {:?} escapes storage root {:?}",
                full_path, canonical_root
            );
            return Err(AttachmentError::PathTraversal);
        }
        Ok(canonical_path)
    } else {
        // File doesn't exist - check parent directory and construct path
        let parent = full_path
            .parent()
            .ok_or_else(|| AttachmentError::InvalidFilename("No parent directory".to_string()))?;

        // Ensure parent directory exists
        if !parent.exists() {
            fs::create_dir_all(parent)?;
        }

        let canonical_parent = fs::canonicalize(parent)?;
        if !canonical_parent.starts_with(&canonical_root) {
            warn!(
                "Path traversal attempt: parent {:?} escapes storage root {:?}",
                parent, canonical_root
            );
            return Err(AttachmentError::PathTraversal);
        }

        let filename = full_path
            .file_name()
            .ok_or_else(|| AttachmentError::InvalidFilename("No filename".to_string()))?;

        Ok(canonical_parent.join(filename))
    }
}

/// Ensure an email has a message-id, generating one if needed
pub fn ensure_message_id(email: &Email, account: &str) -> String {
    if let Some(envelope) = &email.envelope {
        if let Some(message_id) = &envelope.message_id {
            return message_id.clone();
        }
    }

    // Generate stable pseudo message-id from email metadata
    let uid = email.uid;
    let date = email.internal_date.map(|d| d.timestamp()).unwrap_or(0);
    format!(
        "rustymail-{}-{}-{}@local",
        account.replace('@', "_"),
        uid,
        date
    )
}

/// Get the storage path for an attachment with secure path validation
/// Format: {storage_root}/{sanitized_account}/{sanitized_message_id}/{sanitized_filename}
/// Returns error if path would escape the storage root
pub fn get_attachment_path(
    account: &str,
    message_id: &str,
    filename: &str,
) -> Result<PathBuf, AttachmentError> {
    // Sanitize all path components
    let sanitized_account = sanitize_message_id(account); // Reuse for account sanitization
    let sanitized_id = sanitize_message_id(message_id);
    let sanitized_filename = sanitize_filename(filename)?;

    let storage_root = get_storage_root();
    let relative_path = Path::new(&sanitized_account)
        .join(&sanitized_id)
        .join(&sanitized_filename);

    let full_path = storage_root.join(&relative_path);

    // Validate the constructed path is within the storage root
    validate_path_containment(&storage_root, &full_path)
}

/// Check if a content_type matches any of the MIME patterns.
/// Supports wildcard like "image/*" matching "image/png".
fn mime_pattern_matches(content_type: &str, patterns: &[String]) -> bool {
    let ct_lower = content_type.to_lowercase();
    patterns.iter().any(|pattern| {
        let p = pattern.to_lowercase();
        if p.ends_with("/*") {
            ct_lower.starts_with(&p[..p.len() - 1])
        } else {
            ct_lower == p
        }
    })
}

#[cfg(test)]
mod tests;
