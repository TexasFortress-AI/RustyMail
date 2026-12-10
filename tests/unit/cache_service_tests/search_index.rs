// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The search index keeping step with the cached mail, and the person summary.

use super::mail_search::{mail, run, search, subjects, JOB_FOLDER, OWNER};
use super::*;

#[tokio::test]
#[serial]
async fn the_index_follows_changed_and_deleted_mail_and_ignores_flag_changes() {
    let test_name = "mail_search_index_follows";
    cleanup_test_db(test_name);
    let service = setup_service_with_account(test_name, OWNER).await;
    let pool = service.db_pool.as_ref().unwrap();

    service
        .cache_email(
            "INBOX",
            &mail(
                1,
                "Roof bid",
                "owen@brazos.example",
                "Reroof scope attached.",
                1,
            ),
            OWNER,
        )
        .await
        .unwrap();
    service
        .cache_email(
            "INBOX",
            &mail(
                2,
                "Permit comments",
                "renee@city.example",
                "Two sheets need revision.",
                1,
            ),
            OWNER,
        )
        .await
        .unwrap();
    // Caching the same mail again before it is indexed queues it once, not twice.
    service
        .cache_email(
            "INBOX",
            &mail(
                2,
                "Permit comments",
                "renee@city.example",
                "Two sheets need revision.",
                1,
            ),
            OWNER,
        )
        .await
        .unwrap();
    assert_eq!(service.pending_search_index_count().await.unwrap(), 2);
    assert_eq!(service.index_all_pending_emails().await.unwrap(), 2);
    assert_eq!(service.pending_search_index_count().await.unwrap(), 0);

    sqlx::query("UPDATE emails SET flags = '[\"\\\\Seen\",\"\\\\Flagged\"]' WHERE uid = 1")
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(
        service.pending_search_index_count().await.unwrap(),
        0,
        "a flag change queues nothing"
    );

    service
        .cache_email(
            "INBOX",
            &mail(
                1,
                "Warehouse reroof bid",
                "owen@brazos.example",
                "Revised scope attached.",
                1,
            ),
            OWNER,
        )
        .await
        .unwrap();
    assert_eq!(service.pending_search_index_count().await.unwrap(), 1);
    assert_eq!(
        subjects(&run(&service, &search("warehouse")).await),
        vec!["Warehouse reroof bid"]
    );
    assert_eq!(run(&service, &search("revised")).await.total_mails, 1);

    sqlx::query("DELETE FROM emails WHERE uid = 2")
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(run(&service, &search("permit")).await.total_mails, 0);
    assert_eq!(run(&service, &search("bid")).await.total_mails, 1);

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn a_person_summary_counts_mail_from_and_to_them_and_names_their_folders() {
    let test_name = "mail_search_person";
    cleanup_test_db(test_name);
    let service = setup_service_with_account(test_name, OWNER).await;
    let karen = "karen@hollis.example";

    service
        .cache_email(
            "INBOX",
            &mail(1, "Tile choice", karen, "Zellige.", 1),
            OWNER,
        )
        .await
        .unwrap();
    service
        .cache_email(
            JOB_FOLDER,
            &mail(2, "Contract", karen, "Signed.", 80),
            OWNER,
        )
        .await
        .unwrap();
    service
        .cache_email(JOB_FOLDER, &mail(3, "Schedule", karen, "Works.", 20), OWNER)
        .await
        .unwrap();
    let mut sent = mail(4, "Re: Schedule", OWNER, "Cabinets on the 7th.", 19);
    let to = &mut sent.envelope.as_mut().unwrap().to[0];
    to.mailbox = Some("karen".to_string());
    to.host = Some("hollis.example".to_string());
    service.cache_email("Sent", &sent, OWNER).await.unwrap();
    service
        .cache_email(
            "INBOX",
            &mail(5, "Unrelated", "ray@summit.example", "Drain run.", 2),
            OWNER,
        )
        .await
        .unwrap();

    let summary = service
        .person_summary("Karen@Hollis.example", Some(OWNER))
        .await
        .unwrap();
    assert_eq!((summary.mails_from, summary.mails_to), (3, 1));
    assert_eq!(summary.name.as_deref(), Some("Test User"));
    let age = |date: Option<chrono::DateTime<Utc>>| (Utc::now() - date.unwrap()).num_days();
    assert_eq!((age(summary.first), age(summary.latest)), (80, 1));
    let folders: Vec<(&str, i64)> = summary
        .folders
        .iter()
        .map(|f| (f.folder.as_str(), f.mails))
        .collect();
    assert_eq!(folders, vec![(JOB_FOLDER, 2), ("INBOX", 1), ("Sent", 1)]);

    let nobody = service
        .person_summary("nobody@nowhere.example", None)
        .await
        .unwrap();
    assert_eq!(
        (nobody.mails_from, nobody.mails_to, nobody.first),
        (0, 0, None)
    );

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn a_mail_gives_its_plain_text_or_the_words_of_its_html() {
    let test_name = "mail_search_body_text";
    cleanup_test_db(test_name);
    let service = setup_service_with_account(test_name, OWNER).await;
    let pool = service.db_pool.as_ref().unwrap();

    service
        .cache_email(
            "INBOX",
            &mail(1, "Plain", "karen@hollis.example", "Allowance is $6.50.", 1),
            OWNER,
        )
        .await
        .unwrap();
    let mut receipt = mail(2, "Receipt", "receipts@buildmart.example", "", 1);
    receipt.text_body = None;
    receipt.html_body = Some("<p>Total <b>$214.41</b></p>".to_string());
    service.cache_email("INBOX", &receipt, OWNER).await.unwrap();
    let id = |uid: i64| async move {
        sqlx::query_scalar::<_, i64>("SELECT id FROM emails WHERE uid = ?")
            .bind(uid)
            .fetch_one(pool)
            .await
            .unwrap()
    };

    assert_eq!(
        service.mail_body_text(id(1).await).await.unwrap(),
        "Allowance is $6.50."
    );
    assert_eq!(
        service.mail_body_text(id(2).await).await.unwrap(),
        "Total $214.41"
    );
    assert_eq!(service.mail_body_text(987_654).await.unwrap(), "");

    cleanup_test_db(test_name);
}
