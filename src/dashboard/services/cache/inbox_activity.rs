// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A single snapshot for the Mac footer. No IMAP, message bodies or read-state changes.
use super::*;

// Optional performance index only. Keep the cache usable by earlier desktop builds.
// Build off the startup path, never as a side effect of the read endpoint.
pub(super) const ACTIVITY_INDEX: &str =
    "CREATE INDEX IF NOT EXISTS idx_mail_arrival ON emails(folder_id, unixepoch(internal_date))";

#[derive(Serialize, sqlx::FromRow)]
pub struct InboxActivity {
    account: String,
    hour: i64,
    suggested: i64,
    day: i64,
    checked: Option<i64>,
    progress: Option<i64>,
    failed: bool,
}

impl CacheService {
    pub async fn inbox_activity(&self, now: i64) -> Result<Vec<InboxActivity>, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        // Folder SELECT stamps last_sync before the search or downloads can fail.
        // Only the completion clock in sync_state qualifies as a check.
        let rows = sqlx::query_as::<_, InboxActivity>(
            r#"SELECT a.email_address AS account,
               (SELECT COUNT(*) FROM triage_proposals p
                WHERE p.account_id = a.email_address AND p.applied_at IS NULL
                  AND p.folder = 'INBOX' COLLATE NOCASE
                  AND lower(coalesce(p.correction, p.bucket)) <> 'keep') AS suggested,
               COUNT(CASE WHEN unixepoch(e.internal_date) > ?1 - 3600 THEN 1 END) AS hour,
               COUNT(e.id) AS day,
               unixepoch(s.last_incremental_sync) AS checked,
               CASE WHEN lower(s.sync_status) = 'syncing' THEN unixepoch(s.updated_at) END AS progress,
               (COALESCE(b.consecutive_failures,0) > 0 OR lower(COALESCE(s.sync_status,'')) = 'error') AS failed
               FROM accounts a
               LEFT JOIN folders f ON f.id = (
                   SELECT id FROM folders WHERE account_id = a.email_address AND name = 'INBOX' COLLATE NOCASE
                   ORDER BY name = 'INBOX' DESC, id LIMIT 1
               )
               LEFT JOIN sync_state s ON s.folder_id = f.id
               LEFT JOIN sync_backoff b ON b.account_id = a.email_address
               LEFT JOIN emails e ON e.folder_id = f.id
                  AND unixepoch(e.internal_date) > ?1 - 86400 AND unixepoch(e.internal_date) <= ?1
               WHERE a.is_active = 1 GROUP BY a.email_address ORDER BY a.email_address"#,
        )
        .bind(now)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn inbox_activity_counts_delivery_not_import_or_read_time() {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&db).await.unwrap();
        sqlx::query(ACTIVITY_INDEX).execute(&db).await.unwrap();
        let mut cache = CacheService::new(CacheConfig::default());
        cache.db_pool = Some(db.clone());
        let now = 1800000000;
        assert!(cache.inbox_activity(now).await.unwrap().is_empty());
        for a in ["a", "b", "c", "d"] {
            sqlx::query("INSERT INTO accounts(email_address,display_name,imap_host,imap_user,imap_pass,is_active)
                VALUES(?1,?1,'example.test',?1,'',?1!='d')").bind(a).execute(&db).await.unwrap();
        }
        sqlx::query(
            "INSERT INTO folders(account_id,name,last_sync) VALUES ('a','INBOX',CURRENT_TIMESTAMP),
            ('a','All Mail',NULL),('b','Inbox',NULL),('d','INBOX',NULL)",
        )
        .execute(&db)
        .await
        .unwrap();
        for (uid, (folder, age)) in [
            (1, 0),
            (1, 3599),
            (1, 3600),
            (1, 86399),
            (1, 86400),
            (1, -1),
            (2, 1),
            (3, 2),
            (4, 3),
        ]
        .iter()
        .enumerate()
        {
            sqlx::query("INSERT INTO emails(folder_id,uid,internal_date,flags) VALUES(?,?,datetime(?,'unixepoch'),'[]')")
                .bind(folder).bind(uid as i64).bind(now - age).execute(&db).await.unwrap();
        }
        sqlx::query("INSERT INTO emails(folder_id,uid,internal_date,date) VALUES(1,99,NULL,CURRENT_TIMESTAMP)").execute(&db).await.unwrap();
        sqlx::query("INSERT INTO sync_state(folder_id,sync_status,last_incremental_sync) VALUES(1,'Idle',datetime(?,'unixepoch'))")
            .bind(now-80).execute(&db).await.unwrap();
        sqlx::query("INSERT INTO sync_backoff VALUES('b',1,?)")
            .bind(now + 60)
            .execute(&db)
            .await
            .unwrap();
        sqlx::query("INSERT INTO triage_proposals(account_id,folder,uidvalidity,uid,from_address,subject,bucket,source,reason,correction,applied_at) VALUES
            ('a','Inbox',1,1,'','','Alerts','rule','',NULL,NULL),
            ('a','Inbox',1,2,'','','Alerts','rule','','Keep',NULL),
            ('a','Inbox',1,3,'','','Noise','rule','',NULL,CURRENT_TIMESTAMP),
            ('b','Inbox',1,4,'','','Keep','rule','',NULL,NULL)")
            .execute(&db).await.unwrap();
        let rows = cache.inbox_activity(now).await.unwrap();
        assert_eq!((rows[0].suggested, rows[1].suggested), (1, 0));
        assert_eq!(rows.len(), 3);
        assert_eq!(
            (rows[0].hour, rows[0].day, rows[0].checked),
            (2, 4, Some(now - 80))
        );
        assert_eq!((rows[1].hour, rows[1].failed), (1, true));
        assert_eq!((rows[2].day, rows[2].checked), (0, None));
        sqlx::query("UPDATE sync_state SET sync_status='Syncing'")
            .execute(&db)
            .await
            .unwrap();
        assert!(cache.inbox_activity(now).await.unwrap()[0]
            .progress
            .is_some());
        sqlx::query("UPDATE sync_state SET sync_status='Error'")
            .execute(&db)
            .await
            .unwrap();
        assert!(cache.inbox_activity(now).await.unwrap()[0].failed);
    }
}
