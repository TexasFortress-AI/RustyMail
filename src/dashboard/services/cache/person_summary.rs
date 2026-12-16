// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Everything to and from one address, summed up for the search screen's person view.

use super::mail_search::push_person_condition;
use super::*;
use crate::dashboard::services::mail_search::{PersonFolder, PersonSummary};
use sqlx::{QueryBuilder, Sqlite};

/// Folders listed for a person, fullest first.
const PERSON_TOP_FOLDERS: i64 = 3;
const MAIL_OF_FOLDERS: &str = " FROM emails e JOIN folders f ON f.id = e.folder_id WHERE ";

impl CacheService {
    /// Counts the mail from and to `address`, when it started and last arrived, and
    /// the folders most of it is in. `account_id` narrows it to one account.
    pub async fn person_summary(
        &self,
        address: &str,
        account_id: Option<&str>,
    ) -> Result<PersonSummary, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;

        let mut from = QueryBuilder::<Sqlite>::new("SELECT COUNT(*)");
        from.push(MAIL_OF_FOLDERS);
        from.push("e.from_address = ");
        from.push_bind(address.to_string());
        from.push(" COLLATE NOCASE");
        push_account(&mut from, account_id);
        let mails_from: i64 = from.build_query_scalar().fetch_one(pool).await?;

        let mut all = QueryBuilder::<Sqlite>::new(
            "SELECT COUNT(*) AS mails, MIN(COALESCE(e.date, e.internal_date)) AS first, \
             MAX(COALESCE(e.date, e.internal_date)) AS latest",
        );
        all.push(MAIL_OF_FOLDERS);
        push_person_condition(&mut all, address);
        push_account(&mut all, account_id);
        let totals = all.build().fetch_one(pool).await?;
        let mails: i64 = totals.get("mails");

        let mut name = QueryBuilder::<Sqlite>::new("SELECT e.from_name");
        name.push(MAIL_OF_FOLDERS);
        name.push("e.from_name IS NOT NULL AND e.from_name <> '' AND e.from_address = ");
        name.push_bind(address.to_string());
        name.push(" COLLATE NOCASE");
        push_account(&mut name, account_id);
        name.push(" ORDER BY COALESCE(e.date, e.internal_date) DESC LIMIT 1");
        let name: Option<String> = name.build_query_scalar().fetch_optional(pool).await?;

        let mut folders =
            QueryBuilder::<Sqlite>::new("SELECT f.account_id, f.name, COUNT(*) AS mails");
        folders.push(MAIL_OF_FOLDERS);
        push_person_condition(&mut folders, address);
        push_account(&mut folders, account_id);
        folders.push(" GROUP BY f.id ORDER BY mails DESC, f.name LIMIT ");
        folders.push_bind(PERSON_TOP_FOLDERS);
        let folders = folders
            .build()
            .fetch_all(pool)
            .await?
            .iter()
            .map(|row| PersonFolder {
                account_id: row.get("account_id"),
                folder: row.get("name"),
                mails: row.get("mails"),
            })
            .collect();

        Ok(PersonSummary {
            address: address.to_string(),
            name,
            mails_from,
            // A mail the person sent with themselves in copy counts once, as from them.
            mails_to: mails - mails_from,
            first: totals.get("first"),
            latest: totals.get("latest"),
            folders,
        })
    }
}

fn push_account(qb: &mut QueryBuilder<Sqlite>, account_id: Option<&str>) {
    if let Some(account_id) = account_id {
        qb.push(" AND f.account_id = ");
        qb.push_bind(account_id.to_string());
    }
}
