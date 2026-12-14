// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Ranked search over the cached mail, its index, and the person summary.

use super::*;
use chrono::Duration;
use rustymail::dashboard::services::mail_search::marked_text::TextPart;
use rustymail::dashboard::services::mail_search::{MailSearchRequest, MailSearchResults};

pub(super) const OWNER: &str = "owner@account.com";
pub(super) const JOB_FOLDER: &str = "Jobs/2417 Hollis/Client";

/// A mail from `from` with its own subject, body and age.
pub(super) fn mail(uid: u32, subject: &str, from: &str, body: &str, days_old: i64) -> Email {
    let mut email = create_test_email(uid, subject, from);
    email.text_body = Some(body.to_string());
    email.body = Some(body.as_bytes().to_vec());
    let envelope = email.envelope.as_mut().unwrap();
    envelope.date = Some((Utc::now() - Duration::days(days_old)).to_rfc2822());
    envelope.message_id = Some(format!("<{from}-{uid}-{days_old}@mail.example>"));
    email
}

pub(super) fn search(query: &str) -> MailSearchRequest {
    MailSearchRequest {
        query: query.to_string(),
        limit: 50,
        ..Default::default()
    }
}

pub(super) async fn run(service: &CacheService, request: &MailSearchRequest) -> MailSearchResults {
    service.index_all_pending_emails().await.unwrap();
    service.search_mail(request).await.unwrap()
}

pub(super) fn subjects(results: &MailSearchResults) -> Vec<String> {
    results
        .conversations
        .iter()
        .map(|c| plain(&c.top.subject))
        .collect()
}

pub(super) fn plain(parts: &[TextPart]) -> String {
    parts.iter().map(|p| p.text.as_str()).collect()
}

pub(super) fn hits(parts: &[TextPart]) -> Vec<&str> {
    parts
        .iter()
        .filter(|p| p.hit)
        .map(|p| p.text.as_str())
        .collect()
}

#[tokio::test]
#[serial]
async fn a_word_is_found_in_every_folder_and_account_from_the_start_of_a_word() {
    let test_name = "mail_search_everywhere";
    cleanup_test_db(test_name);
    let other = "bids@account.com";
    let service = setup_service_with_account(test_name, OWNER).await;
    create_test_account(&service, other).await.unwrap();

    let notice = mail(
        1,
        "Notice of intent to file lien",
        "gwen@readymix.example",
        "A mechanic's lien will be filed.",
        2,
    );
    let client = mail(
        2,
        "Client walkthrough",
        "karen@hollis.example",
        "Our client wants a walkthrough.",
        2,
    );
    let filed = mail(
        3,
        "Old liens released",
        "gwen@readymix.example",
        "Both were released.",
        400,
    );
    let elsewhere = mail(
        1,
        "Lien waiver form",
        "owen@brazos.example",
        "Please sign.",
        5,
    );
    service.cache_email("INBOX", &notice, OWNER).await.unwrap();
    service.cache_email("INBOX", &client, OWNER).await.unwrap();
    service
        .cache_email(JOB_FOLDER, &filed, OWNER)
        .await
        .unwrap();
    service
        .cache_email("INBOX", &elsewhere, other)
        .await
        .unwrap();

    let results = run(&service, &search("lien")).await;

    assert_eq!(
        subjects(&results),
        vec!["Notice of intent to file lien", "Lien waiver form", "Old liens released"],
        "subject and body matches rank above a subject-only match of an old mail, and \"client\" is no match"
    );
    assert_eq!(results.total_mails, 3);
    assert!(!results.is_question);
    let top = &results.conversations[0].top;
    assert_eq!(
        (top.folder.as_str(), top.account_id.as_str()),
        ("INBOX", OWNER)
    );
    assert_eq!(hits(&top.subject), vec!["lien"]);
    assert_eq!(hits(&top.snippet), vec!["lien"]);
    assert_eq!(results.conversations[1].top.account_id, other);
    assert_eq!(results.conversations[2].top.folder, JOB_FOLDER);
    assert_eq!(hits(&results.conversations[2].top.subject), vec!["liens"]);

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn words_must_all_match_but_a_question_matches_any_of_its_words() {
    let test_name = "mail_search_all_or_any";
    cleanup_test_db(test_name);
    let service = setup_service_with_account(test_name, OWNER).await;

    let tile = mail(
        1,
        "Backsplash tile",
        "karen@hollis.example",
        "The tile allowance is $6.50.",
        1,
    );
    let cabinets = mail(
        2,
        "Hollis cabinets delivered",
        "luis@ridgeline.example",
        "Two doors damaged.",
        1,
    );
    service.cache_email("INBOX", &tile, OWNER).await.unwrap();
    service
        .cache_email("INBOX", &cabinets, OWNER)
        .await
        .unwrap();

    assert_eq!(
        subjects(&run(&service, &search("hollis tile")).await),
        vec!["Backsplash tile"]
    );
    assert_eq!(
        subjects(&run(&service, &search("hollis cabinets tile")).await),
        Vec::<String>::new()
    );

    let question = run(
        &service,
        &search("what did we agree on the tile allowance or cabinets?"),
    )
    .await;
    assert!(question.is_question);
    assert_eq!(
        question.terms,
        vec!["agree", "tile", "allowance", "cabinets"]
    );
    assert_eq!(
        subjects(&question),
        vec!["Backsplash tile", "Hollis cabinets delivered"],
        "the mail matching more of the question's words comes first"
    );

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn an_html_only_mail_is_found_by_its_words_and_shown_without_tags() {
    let test_name = "mail_search_html";
    cleanup_test_db(test_name);
    let service = setup_service_with_account(test_name, OWNER).await;

    let mut receipt = mail(1, "Your receipt", "receipts@buildmart.example", "", 1);
    receipt.text_body = None;
    receipt.html_body = Some(
        "<html><head><style>td{font-family:compactor}</style></head><body><table><tr>\
         <td>Returned:</td><td>1 plate <b>compactor</b></td></tr></table></body></html>"
            .to_string(),
    );
    service.cache_email("INBOX", &receipt, OWNER).await.unwrap();

    let results = run(&service, &search("compactor")).await;
    assert_eq!(results.total_mails, 1);
    assert_eq!(
        plain(&results.conversations[0].top.snippet),
        "Returned: 1 plate compactor"
    );
    assert_eq!(
        subjects(&run(&service, &search("font-family")).await),
        Vec::<String>::new()
    );

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn mails_of_one_conversation_come_back_as_one_entry() {
    let test_name = "mail_search_conversations";
    cleanup_test_db(test_name);
    let service = setup_service_with_account(test_name, OWNER).await;

    let first = mail(
        1,
        "Kitchen schedule",
        "karen@hollis.example",
        "When do the cabinets deliver?",
        9,
    );
    let root = first.envelope.as_ref().unwrap().message_id.clone().unwrap();
    service.cache_email("INBOX", &first, OWNER).await.unwrap();
    for (uid, days_old) in [(2, 8), (3, 7)] {
        let mut reply = mail(
            uid,
            "Re: Kitchen schedule",
            "karen@hollis.example",
            "Cabinets the week of the 7th.",
            days_old,
        );
        reply.envelope.as_mut().unwrap().in_reply_to = Some(root.clone());
        reply.body =
            Some(format!("References: {root}\r\n\r\nCabinets the week of the 7th.").into_bytes());
        service
            .cache_email(JOB_FOLDER, &reply, OWNER)
            .await
            .unwrap();
    }
    let unrelated = mail(
        4,
        "Cabinets on sale",
        "deals@lumber.example",
        "Stock cabinets 20 percent off.",
        7,
    );
    service
        .cache_email("INBOX", &unrelated, OWNER)
        .await
        .unwrap();

    let results = run(&service, &search("cabinets")).await;
    assert_eq!(results.total_mails, 4);
    assert_eq!(results.conversations.len(), 2);
    let kitchen = results
        .conversations
        .iter()
        .find(|c| plain(&c.top.subject).contains("Kitchen"))
        .unwrap();
    assert_eq!(kitchen.matching_mails, 3);

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn filters_narrow_the_search_and_work_without_any_text() {
    let test_name = "mail_search_filters";
    cleanup_test_db(test_name);
    let service = setup_service_with_account(test_name, OWNER).await;
    let karen = "karen@hollis.example";

    service
        .cache_email(
            "INBOX",
            &mail(1, "Tile choice", karen, "We like the zellige tile.", 1),
            OWNER,
        )
        .await
        .unwrap();
    service
        .cache_email(
            JOB_FOLDER,
            &mail(2, "Signed contract", karen, "Tile allowance as agreed.", 80),
            OWNER,
        )
        .await
        .unwrap();
    service
        .cache_email(
            "Jobs/2417 Hollis",
            &mail(
                3,
                "Tile delivery",
                "ray@summit.example",
                "Tile lands Tuesday.",
                3,
            ),
            OWNER,
        )
        .await
        .unwrap();
    service
        .cache_email(
            "Jobs-archive",
            &mail(
                4,
                "Tile leftovers",
                "ray@summit.example",
                "Spare tile boxes.",
                3,
            ),
            OWNER,
        )
        .await
        .unwrap();
    let pool = service.db_pool.as_ref().unwrap();
    sqlx::query("UPDATE emails SET has_attachments = 1, attachment_parts = ? WHERE subject = 'Signed contract'")
        .bind("[{\"filename\":\"Contract-2417-signed.pdf\",\"content_type\":\"application/pdf\",\"size\":9}]")
        .execute(pool)
        .await
        .unwrap();

    let in_folder = MailSearchRequest {
        folder: Some("Jobs".to_string()),
        ..search("tile")
    };
    assert_eq!(
        subjects(&run(&service, &in_folder).await),
        vec!["Tile delivery", "Signed contract"],
        "a folder holds its subfolders, and \"Jobs-archive\" is not under \"Jobs\""
    );

    let from_karen = MailSearchRequest {
        person: Some(karen.to_string()),
        ..search("")
    };
    assert_eq!(
        subjects(&run(&service, &from_karen).await),
        vec!["Tile choice", "Signed contract"],
        "without text the newest comes first"
    );
    let to_recipient = MailSearchRequest {
        person: Some("recipient@example.com".to_string()),
        ..search("tile")
    };
    assert_eq!(run(&service, &to_recipient).await.total_mails, 4);

    let recent = MailSearchRequest {
        since: Some(Utc::now() - Duration::days(30)),
        ..search("tile")
    };
    assert_eq!(run(&service, &recent).await.total_mails, 3);

    let with_file = MailSearchRequest {
        has_attachment: true,
        ..search("")
    };
    let with_file = run(&service, &with_file).await;
    assert_eq!(subjects(&with_file), vec!["Signed contract"]);
    assert_eq!(
        with_file.conversations[0].top.attachment_names,
        vec!["Contract-2417-signed.pdf"]
    );
    assert_eq!(
        subjects(&run(&service, &search("contract-2417")).await),
        vec!["Signed contract"]
    );

    cleanup_test_db(test_name);
}

#[tokio::test]
#[serial]
async fn indexed_message_search_shares_dashboard_terms_and_respects_account_and_folder() {
    let test_name = "indexed_message_scope";
    cleanup_test_db(test_name);
    let other = "bids@account.com";
    let service = setup_service_with_account(test_name, OWNER).await;
    create_test_account(&service, other).await.unwrap();
    for (uid, account, folder) in [
        (1, OWNER, "INBOX"),
        (2, OWNER, "INBOX/Child"),
        (3, other, "INBOX"),
    ] {
        let email = mail(
            uid,
            "Apollo update",
            "alice@mail.example",
            "Launch Friday",
            1,
        );
        service.cache_email(folder, &email, account).await.unwrap();
    }

    // Split prefixes across the body and subject. The tool must index new mail itself.
    let query = "fri apol";
    let inbox = service
        .search_indexed_emails_for_account("INBOX", query, 20, OWNER)
        .await
        .unwrap();
    assert_eq!(inbox.len(), 1);
    assert_eq!(inbox[0].uid, 1);
    assert_eq!(inbox[0].body_text.as_deref(), Some("Launch Friday"));

    let mut request = search(query);
    request.account_id = Some(OWNER.to_string());
    let dashboard = service.search_mail(&request).await.unwrap();
    let all = service
        .search_indexed_emails_for_account("", query, 20, OWNER)
        .await
        .unwrap();
    assert_eq!(dashboard.total_mails, 2);
    assert_eq!(all.len(), dashboard.total_mails);
    let mut uids: Vec<_> = all.iter().map(|m| m.uid).collect();
    uids.sort_unstable();
    assert_eq!(uids, [1, 2]);
    assert_eq!(
        service
            .search_indexed_emails_for_account("", query, 1, OWNER)
            .await
            .unwrap()
            .len(),
        1
    );
    for (folder, text) in [("Missing", query), ("INBOX", "%_*"), ("", " ")] {
        assert!(service
            .search_indexed_emails_for_account(folder, text, 20, OWNER)
            .await
            .unwrap()
            .is_empty());
    }
    cleanup_test_db(test_name);
}
