// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Searching the cache: text search, threads, sender domains and the address report.

use super::*;

impl CacheService {
    /// Search cached emails for a specific account
    pub async fn search_cached_emails_for_account(
        &self,
        folder_name: &str,
        query: &str,
        limit: usize,
        account_id: &str,
    ) -> Result<Vec<CachedEmail>, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let search_pattern = format!("%{}%", query);

        let mut qb = sqlx::QueryBuilder::new(
            r#"
            SELECT DISTINCT e.id, e.folder_id, e.uid, e.message_id, e.subject, e.from_address, e.from_name,
                   e.to_addresses, e.cc_addresses, e.date, e.internal_date, e.size,
                   e.flags, e.body_text, e.body_html, e.cached_at, e.has_attachments,
                   e.in_reply_to, e.references_header, e.attachment_parts
            FROM emails e
            LEFT JOIN attachment_metadata a ON e.message_id = a.message_id AND a.account_email =
            "#,
        );
        qb.push_bind(account_id);
        qb.push(r#" WHERE (e.subject LIKE "#);
        qb.push_bind(&search_pattern);
        qb.push(r#" OR e.from_address LIKE "#);
        qb.push_bind(&search_pattern);
        qb.push(r#" OR e.from_name LIKE "#);
        qb.push_bind(&search_pattern);
        qb.push(r#" OR e.body_text LIKE "#);
        qb.push_bind(&search_pattern);
        qb.push(r#" OR e.body_html LIKE "#);
        qb.push_bind(&search_pattern);
        qb.push(r#" OR a.filename LIKE "#);
        qb.push_bind(&search_pattern);
        qb.push(r#") "#);

        if !folder_name.is_empty() {
            let folder = match self
                .get_folder_from_cache_for_account(folder_name, account_id)
                .await
            {
                Some(f) => f,
                None => return Ok(Vec::new()),
            };
            qb.push(" AND e.folder_id = ");
            qb.push_bind(folder.id);
        }

        qb.push(r#" ORDER BY COALESCE(e.date, e.internal_date) DESC LIMIT "#);
        qb.push_bind(limit as i64);

        let rows = qb.build().fetch_all(pool).await?;
        Ok(Self::cached_search_results(rows))
    }

    pub(super) fn cached_search_results(rows: Vec<sqlx::sqlite::SqliteRow>) -> Vec<CachedEmail> {
        let mut cached_emails = Vec::with_capacity(rows.len());
        for row in rows {
            let to_addresses_str: String = row.get("to_addresses");
            let cc_addresses_str: String = row.get("cc_addresses");
            let flags_str: String = row.get("flags");

            let cached_email = CachedEmail {
                id: row.get("id"),
                folder_id: row.get("folder_id"),
                uid: row.get::<i64, _>("uid") as u32,
                message_id: row.get("message_id"),
                subject: row.get("subject"),
                from_address: row.get("from_address"),
                from_name: row.get("from_name"),
                to_addresses: serde_json::from_str(&to_addresses_str).unwrap_or_default(),
                cc_addresses: serde_json::from_str(&cc_addresses_str).unwrap_or_default(),
                date: row.get("date"),
                internal_date: row.get("internal_date"),
                size: row.get("size"),
                flags: serde_json::from_str(&flags_str).unwrap_or_default(),
                body_text: row.get("body_text"),
                body_html: row.get("body_html"),
                cached_at: row.get("cached_at"),
                has_attachments: row.get::<i32, _>("has_attachments") != 0,
                in_reply_to: row.get("in_reply_to"),
                references_header: row.get("references_header"),
                attachment_parts: row.get("attachment_parts"),
            };
            cached_emails.push(cached_email);
        }

        cached_emails
    }

    /// Get all emails in the same thread as the given message_id
    pub async fn get_thread_emails(
        &self,
        message_id: &str,
        account_id: &str,
    ) -> Result<Vec<CachedEmail>, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;

        // Step 1: Look up the seed email to get its references chain
        let seed_row = sqlx::query(
            "SELECT in_reply_to, references_header FROM emails e
             JOIN folders f ON e.folder_id = f.id
             WHERE e.message_id = ? AND f.account_id = ?",
        )
        .bind(message_id)
        .bind(account_id)
        .fetch_optional(pool)
        .await?;

        // Step 2: Build the full set of message_ids in this thread
        let mut thread_ids: Vec<String> = vec![message_id.to_string()];
        if let Some(row) = &seed_row {
            if let Some(irt) = row.get::<Option<String>, _>("in_reply_to") {
                if !irt.is_empty() {
                    thread_ids.push(irt);
                }
            }
            if let Some(refs) = row.get::<Option<String>, _>("references_header") {
                for r in refs.split_whitespace() {
                    let r = r.trim_matches(|c| c == '<' || c == '>');
                    if !r.is_empty() && !thread_ids.contains(&r.to_string()) {
                        thread_ids.push(r.to_string());
                    }
                }
            }
        }

        // Step 3: Find all emails where message_id or in_reply_to is in thread_ids
        let placeholders: Vec<&str> = thread_ids.iter().map(|_| "?").collect();
        let ph_str = placeholders.join(", ");
        let sql = format!(
            "SELECT e.id, e.folder_id, e.uid, e.message_id, e.subject, e.from_address, e.from_name,
                    e.to_addresses, e.cc_addresses, e.date, e.internal_date, e.size,
                    e.flags, e.body_text, e.body_html, e.cached_at, e.has_attachments,
                    e.in_reply_to, e.references_header, e.attachment_parts
             FROM emails e
             JOIN folders f ON e.folder_id = f.id
             WHERE f.account_id = ? AND (e.message_id IN ({ph}) OR e.in_reply_to IN ({ph}))
             ORDER BY COALESCE(e.date, e.internal_date) ASC",
            ph = ph_str
        );

        // Audited: only `?` placeholders are spliced in; every message id is bound.
        let mut query = sqlx::query(sqlx::AssertSqlSafe(sql.as_str())).bind(account_id);
        // Bind thread_ids twice (once for message_id IN, once for in_reply_to IN)
        for id in &thread_ids {
            query = query.bind(id);
        }
        for id in &thread_ids {
            query = query.bind(id);
        }

        let rows = query.fetch_all(pool).await?;
        let mut emails = Vec::new();
        let mut seen_message_ids = std::collections::HashSet::new();
        for row in rows {
            // Defense-in-depth: skip duplicate message_ids in thread results
            let msg_id: Option<String> = row.get("message_id");
            if let Some(ref mid) = msg_id {
                if !seen_message_ids.insert(mid.clone()) {
                    continue;
                }
            }

            let to_str: String = row.get("to_addresses");
            let cc_str: String = row.get("cc_addresses");
            let flags_str: String = row.get("flags");
            emails.push(CachedEmail {
                id: row.get("id"),
                folder_id: row.get("folder_id"),
                uid: row.get::<i64, _>("uid") as u32,
                message_id: msg_id,
                subject: row.get("subject"),
                from_address: row.get("from_address"),
                from_name: row.get("from_name"),
                to_addresses: serde_json::from_str(&to_str).unwrap_or_default(),
                cc_addresses: serde_json::from_str(&cc_str).unwrap_or_default(),
                date: row.get("date"),
                internal_date: row.get("internal_date"),
                size: row.get("size"),
                flags: serde_json::from_str(&flags_str).unwrap_or_default(),
                body_text: row.get("body_text"),
                body_html: row.get("body_html"),
                cached_at: row.get("cached_at"),
                has_attachments: row.get::<i32, _>("has_attachments") != 0,
                in_reply_to: row.get("in_reply_to"),
                references_header: row.get("references_header"),
                attachment_parts: row.get("attachment_parts"),
            });
        }
        Ok(emails)
    }

    /// Search cached emails by sender/recipient domain
    pub async fn search_by_domain(
        &self,
        domain: &str,
        search_in: &[&str],
        account_id: &str,
        limit: usize,
    ) -> Result<Vec<CachedEmail>, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let domain_pattern = format!("%@{}%", domain.to_lowercase());

        let mut conditions = Vec::new();
        for field in search_in {
            match *field {
                "from" => conditions.push("LOWER(e.from_address) LIKE ?".to_string()),
                "to" => conditions.push("e.to_addresses LIKE ?".to_string()),
                "cc" => conditions.push("e.cc_addresses LIKE ?".to_string()),
                _ => {}
            }
        }
        if conditions.is_empty() {
            conditions.push("LOWER(e.from_address) LIKE ?".to_string());
        }

        let where_clause = conditions.join(" OR ");
        let sql = format!(
            "SELECT e.id, e.folder_id, e.uid, e.message_id, e.subject, e.from_address, e.from_name,
                    e.to_addresses, e.cc_addresses, e.date, e.internal_date, e.size,
                    e.flags, e.body_text, e.body_html, e.cached_at, e.has_attachments,
                    e.in_reply_to, e.references_header, e.attachment_parts
             FROM emails e
             JOIN folders f ON e.folder_id = f.id
             WHERE f.account_id = ? AND ({})
             ORDER BY COALESCE(e.date, e.internal_date) DESC
             LIMIT ?",
            where_clause
        );

        // Audited: only conditions from the fixed from/to/cc set are spliced in; the domain is bound.
        let mut query = sqlx::query(sqlx::AssertSqlSafe(sql.as_str())).bind(account_id);
        for _ in &conditions {
            query = query.bind(&domain_pattern);
        }
        query = query.bind(limit as i64);

        let rows = query.fetch_all(pool).await?;
        let mut emails = Vec::new();
        for row in rows {
            let to_str: String = row.get("to_addresses");
            let cc_str: String = row.get("cc_addresses");
            let flags_str: String = row.get("flags");
            emails.push(CachedEmail {
                id: row.get("id"),
                folder_id: row.get("folder_id"),
                uid: row.get::<i64, _>("uid") as u32,
                message_id: row.get("message_id"),
                subject: row.get("subject"),
                from_address: row.get("from_address"),
                from_name: row.get("from_name"),
                to_addresses: serde_json::from_str(&to_str).unwrap_or_default(),
                cc_addresses: serde_json::from_str(&cc_str).unwrap_or_default(),
                date: row.get("date"),
                internal_date: row.get("internal_date"),
                size: row.get("size"),
                flags: serde_json::from_str(&flags_str).unwrap_or_default(),
                body_text: row.get("body_text"),
                body_html: row.get("body_html"),
                cached_at: row.get("cached_at"),
                has_attachments: row.get::<i32, _>("has_attachments") != 0,
                in_reply_to: row.get("in_reply_to"),
                references_header: row.get("references_header"),
                attachment_parts: row.get("attachment_parts"),
            });
        }

        Ok(emails)
    }

    /// Get aggregated address/domain report for an account
    pub async fn get_address_report(
        &self,
        account_id: &str,
    ) -> Result<serde_json::Value, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;

        // Get unique sender addresses with counts
        let sender_rows = sqlx::query(
            "SELECT LOWER(e.from_address) as addr, COUNT(*) as cnt
             FROM emails e JOIN folders f ON e.folder_id = f.id
             WHERE f.account_id = ? AND e.from_address IS NOT NULL AND e.from_address != ''
             GROUP BY LOWER(e.from_address)
             ORDER BY cnt DESC",
        )
        .bind(account_id)
        .fetch_all(pool)
        .await?;

        let mut addresses: Vec<serde_json::Value> = Vec::new();
        let mut domains: std::collections::HashMap<String, i64> = std::collections::HashMap::new();

        for row in &sender_rows {
            let addr: String = row.get("addr");
            let count: i64 = row.get("cnt");

            // Skip Exchange internal routing addresses (not human-readable)
            if addr.starts_with("imceaex-") || addr.starts_with("IMCEAEX-") {
                continue;
            }

            addresses.push(serde_json::json!({"address": addr, "count": count}));

            if let Some(domain) = addr.split('@').nth(1) {
                // Skip bogus Exchange placeholder domains
                if domain == ".missing-host-name." || domain.is_empty() {
                    continue;
                }
                *domains.entry(domain.to_string()).or_insert(0) += count;
            }
        }

        let mut domain_list: Vec<serde_json::Value> = domains
            .into_iter()
            .map(|(d, c)| serde_json::json!({"domain": d, "count": c}))
            .collect();
        domain_list.sort_by(|a, b| b["count"].as_i64().cmp(&a["count"].as_i64()));

        Ok(serde_json::json!({
            "unique_addresses": addresses.len(),
            "unique_domains": domain_list.len(),
            "top_addresses": addresses.iter().take(50).collect::<Vec<_>>(),
            "top_domains": domain_list.iter().take(30).collect::<Vec<_>>(),
        }))
    }
}
