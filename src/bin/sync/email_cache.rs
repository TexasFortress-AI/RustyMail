// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Writing one fetched email into the cache, and finding mail to write again.

use super::*;

/// Cache an email to the database, the same way the dashboard's CacheService does.
pub(super) async fn cache_email(
    pool: &SqlitePool,
    folder_name: &str,
    email: &rustymail::imap::Email,
    account_id: &str,
) -> Result<(), CacheError> {
    let folder_id = get_or_create_folder_id(pool, folder_name, account_id).await?;
    EmailRecord::from_email(email)
        .save(pool, folder_id, email, account_id)
        .await?;
    Ok(())
}

/// UIDs to fetch again because they were saved without attachment details.
/// A failed lookup only postpones the repair to the next sync.
pub(super) async fn uids_to_repair(
    pool: &SqlitePool,
    folder_name: &str,
    account_id: &str,
) -> HashSet<u32> {
    // A repair downloads the whole body, sometimes once per label on the same account.
    const DEFAULT_REPAIR_LIMIT: u32 = 5;
    let limit = std::env::var("RUSTYMAIL_ATTACHMENT_REPAIR_LIMIT")
        .ok()
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(DEFAULT_REPAIR_LIMIT);
    let lookup = uids_missing_attachment_details(pool, account_id, folder_name, limit).await;
    lookup.unwrap_or_else(|e| {
        warn!(
            "Failed to look for mail missing attachment details in {}: {}",
            folder_name, e
        );
        HashSet::new()
    })
}
