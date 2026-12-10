// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Writing one fetched email into the cache.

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
