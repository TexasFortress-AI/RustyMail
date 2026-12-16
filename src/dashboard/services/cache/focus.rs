// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Focus changes presentation only. No IMAP operations or Process decisions.
use super::*;
use futures_util::TryStreamExt;
use sha2::{Digest, Sha256};

const PAGE_SIZE: usize = 5;

#[derive(Debug, Deserialize, Serialize, Clone, Copy, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Group {
    People,
    Notifications,
    Newsletters,
}

#[derive(Deserialize, Default)]
pub struct FocusRequest {
    pub account_id: String,
    #[serde(default)]
    pub pages: HashMap<Group, usize>,
    #[serde(default)]
    pub rules: HashMap<String, Group>,
    #[serde(default)]
    pub filter: String,
}

#[derive(Serialize)]
pub struct Section {
    group: Group,
    count: usize,
    page: usize,
    page_count: usize,
    emails: Vec<FocusEmail>,
}

#[derive(Serialize)]
struct FocusEmail {
    #[serde(flatten)]
    email: CachedEmail,
    sender_key: Option<String>,
}

// No plain-text sender or account in the browser's preference keys.
fn sender_key(account: &str, sender: &str) -> String {
    hex::encode(Sha256::digest(format!("{account}\0{sender}")))
}

fn classify(sender: &str, subject: &str, reply: bool) -> Group {
    use Group::*;
    let local = sender.split('@').next().unwrap_or_default();
    let mailbox = local.split('+').next().unwrap_or_default();
    let name = mailbox.replace(['-', '_', '.'], "");
    let subject = subject.trim_start().to_ascii_lowercase();
    let starts = |patterns: &[&str]| patterns.iter().any(|p| subject.starts_with(p));
    if reply || starts(&["re:", "fw:", "fwd:"]) {
        return People;
    }
    if matches!(
        name.as_str(),
        "news"
            | "newsletter"
            | "newsletters"
            | "digest"
            | "marketing"
            | "promotions"
            | "deals"
            | "offers"
            | "promo"
            | "bulletin"
    ) || starts(&[
        "weekly digest",
        "daily digest",
        "your weekly digest",
        "your daily digest",
        "monthly newsletter",
        "weekly newsletter",
        "newsletter:",
        "newsletter #",
    ]) {
        return Newsletters;
    }
    if matches!(
        name.as_str(),
        "noreply"
            | "donotreply"
            | "notification"
            | "notifications"
            | "notify"
            | "alert"
            | "alerts"
            | "receipts"
            | "receipt"
            | "billing"
            | "reminders"
            | "tracking"
            | "automated"
            | "updates"
            | "mailerdaemon"
            | "orders"
            | "shipping"
    ) || name.ends_with("noreply")
        || starts(&[
            "your verification code",
            "your order has shipped",
            "your receipt from ",
            "security alert:",
            "your package has been delivered",
        ])
    {
        return Notifications;
    }
    People
}

impl CacheService {
    /// Group the entire cached Inbox before paging. Only decode bodies for the
    /// rows displayed, in one snapshot, even when many recent messages are bulk.
    pub async fn focus_inbox(&self, request: &FocusRequest) -> Result<Vec<Section>, CacheError> {
        let pool = self.db_pool.as_ref().ok_or(CacheError::NotInitialized)?;
        let mut tx = pool.begin().await?;
        let mut groups: HashMap<Group, Vec<i64>> = HashMap::new();
        let filter = request.filter.trim().to_lowercase();
        {
            let mut rows = sqlx::query(
                "SELECT e.id, e.from_address, e.from_name, e.subject, e.in_reply_to
                 FROM emails e JOIN folders f ON f.id = e.folder_id
                 WHERE f.account_id = ? AND f.name = 'INBOX' COLLATE NOCASE
                 ORDER BY COALESCE(e.date,e.internal_date) DESC, e.uid DESC",
            )
            .bind(&request.account_id)
            .fetch(&mut *tx);
            while let Some(row) = rows.try_next().await? {
                let field = |name: &str| row.get::<Option<&str>, _>(name).unwrap_or_default();
                let sender = field("from_address").trim().to_lowercase();
                let subject = field("subject");
                if !filter.is_empty()
                    && !sender.contains(&filter)
                    && !subject.to_lowercase().contains(&filter)
                    && !field("from_name").to_lowercase().contains(&filter)
                {
                    continue;
                }
                let rule = if sender.is_empty() || request.rules.is_empty() {
                    None
                } else {
                    request
                        .rules
                        .get(&sender_key(&request.account_id, &sender))
                        .copied()
                };
                let group = rule.unwrap_or_else(|| {
                    classify(&sender, subject, !field("in_reply_to").trim().is_empty())
                });
                groups.entry(group).or_default().push(row.get("id"));
            }
        }
        let mut sections = Vec::new();
        for group in [Group::People, Group::Notifications, Group::Newsletters] {
            let ids = groups.remove(&group).unwrap_or_default();
            let count = ids.len();
            let page_count = count.div_ceil(PAGE_SIZE).max(1);
            let page = request
                .pages
                .get(&group)
                .copied()
                .unwrap_or(1)
                .clamp(1, page_count);
            let start = (page - 1) * PAGE_SIZE;
            let mut emails = Vec::new();
            if count > 0 {
                let ids = &ids[start..count.min(start + PAGE_SIZE)];
                let rows = sqlx::query(
                    "SELECT e.* FROM json_each(?) j JOIN emails e ON e.id = j.value ORDER BY j.key",
                )
                .bind(serde_json::to_string(ids)?)
                .fetch_all(&mut *tx)
                .await?;
                for row in rows {
                    let email = Self::decode_list_email(row);
                    let sender_key = email
                        .from_address
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(|s| sender_key(&request.account_id, &s.to_lowercase()));
                    emails.push(FocusEmail { email, sender_key });
                }
            }
            sections.push(Section {
                group,
                count,
                page,
                page_count,
                emails,
            });
        }
        tx.commit().await?;
        Ok(sections)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_are_conservative() {
        use Group::*;
        assert_eq!(
            classify("news+us@example.test", "Today", false),
            Newsletters
        );
        assert_eq!(
            classify("no-reply@example.test", "Your weekly digest", false),
            Newsletters
        );
        assert_eq!(
            classify("no_reply@example.test", "Delivery", false),
            Notifications
        );
        assert_eq!(
            classify("pat@example.test", "Can we update our newsletter?", false),
            People
        );
        assert_eq!(classify("newsome@example.test", "Hello", false), People);
        assert_eq!(classify("updates@example.test", "Re: Hello", false), People);
        assert_eq!(classify("alerts@example.test", "Changes", true), People);
        assert_eq!(classify("", "", false), People);
    }

    #[tokio::test]
    async fn group_before_paging_and_keep_the_inbox_unchanged() {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&db).await.unwrap();
        for account in ["a", "b"] {
            sqlx::query(
                "INSERT INTO accounts(email_address,display_name,imap_host,imap_user,imap_pass)
                         VALUES(?1,?1,'example.test',?1,'')",
            )
            .bind(account)
            .execute(&db)
            .await
            .unwrap();
        }
        sqlx::query(
            "INSERT INTO folders(account_id,name) VALUES ('a','INBOX'),('b','INBOX'),('a','Sent')",
        )
        .execute(&db)
        .await
        .unwrap();
        for uid in 1..=29 {
            let folder = match uid {
                28 => 2,
                29 => 3,
                _ => 1,
            };
            let sender = match uid {
                1 => "Jo@example.test",
                2 => "notify@example.test",
                _ => "news@example.test",
            };
            sqlx::query("INSERT INTO emails(folder_id,uid,from_address,subject,flags,to_addresses,cc_addresses,internal_date)
                VALUES(?,?,?,?,'[]','[]','[]','2026-01-01 12:00:00')")
                .bind(folder).bind(uid).bind(sender).bind(format!("Note {uid}")).execute(&db).await.unwrap();
        }
        let mut cache = CacheService::new(CacheConfig::default());
        cache.db_pool = Some(db);
        let mut req = FocusRequest {
            account_id: "a".into(),
            ..Default::default()
        };
        let groups = cache.focus_inbox(&req).await.unwrap();
        let counts = |s: &[Section]| s.iter().map(|g| g.count).collect::<Vec<_>>();
        assert_eq!(counts(&groups), [1, 1, 25]);
        assert_eq!(groups[0].emails[0].email.uid, 1);
        assert_eq!(groups[2].emails[0].email.uid, 27);
        assert_eq!(groups[2].emails.len(), PAGE_SIZE);
        req.pages.insert(Group::Newsletters, 999);
        let page = cache.focus_inbox(&req).await.unwrap();
        assert_eq!(page[2].page, 5);
        assert_eq!(page[2].emails[4].email.uid, 3);
        let key = groups[2].emails[0].sender_key.clone().unwrap();
        assert_ne!(key, sender_key("b", "news@example.test"));
        req.rules.insert(key, Group::People);
        assert_eq!(counts(&cache.focus_inbox(&req).await.unwrap()), [26, 1, 0]);
        req.rules.clear();
        req.filter = "JO@".into();
        assert_eq!(counts(&cache.focus_inbox(&req).await.unwrap()), [1, 0, 0]);
        let classic = cache
            .get_cached_emails_for_account("INBOX", "a", 30, 0, false)
            .await
            .unwrap();
        assert_eq!(classic.len(), 27);
        assert_eq!(classic[0].uid, 27);
        assert!(classic.iter().all(|email| email.flags.is_empty()));
    }
}
