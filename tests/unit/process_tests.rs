// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The rules of Process: how a mail reads, which folders are suggested for it, and
//! how batch mail is grouped.

use rustymail::dashboard::services::process::batches::into_batches;
use rustymail::dashboard::services::process::folder_choice::{
    folder_choices, folder_named_in, is_filing_folder, trash_folder, FolderChoice,
};
use rustymail::dashboard::services::process::processor::follow_up_kind;
use rustymail::dashboard::services::process::reading::{read_mail, MailFacts};
use rustymail::dashboard::services::process::{FollowUpKind, Lane, Outcome, QueueItem};

fn read(from: &str, subject: &str, body: &str) -> (Lane, Outcome) {
    let reading = read_mail(&MailFacts {
        from_address: from,
        subject,
        body,
        triage_bucket: None,
    });
    (reading.lane, reading.outcome)
}

#[test]
fn a_person_who_asks_is_answered_and_one_who_does_not_is_filed() {
    assert_eq!(
        read(
            "karen@hollis.example",
            "Backsplash tile",
            "What would that do to our price?"
        ),
        (Lane::OneAtATime, Outcome::Respond)
    );
    assert_eq!(
        read(
            "tess@crestline.example",
            "Timesheets need your approval by Thursday",
            "Six timesheets are waiting."
        ),
        (Lane::OneAtATime, Outcome::Respond)
    );
    assert_eq!(
        read(
            "marco@delgado.example",
            "Rough-in passed",
            "Passed this morning. Invoice to follow."
        ),
        (Lane::OneAtATime, Outcome::File)
    );
}

#[test]
fn automatic_mail_goes_to_a_batch_and_advertising_to_the_trash() {
    assert_eq!(
        read(
            "receipts@buildmart.example",
            "Your receipt for order 8841",
            "Total $214.41"
        ),
        (Lane::Batch, Outcome::File)
    );
    assert_eq!(
        read(
            "editor@builderweekly.example",
            "5 estimating mistakes",
            "Read more. Unsubscribe here."
        ),
        (Lane::Batch, Outcome::File)
    );
    assert_eq!(
        read("promo@toolbarn.example", "48 hours only", "Shop the sale."),
        (Lane::Batch, Outcome::Trash)
    );
}

#[test]
fn automatic_mail_about_money_owed_or_a_deadline_gets_a_look_of_its_own() {
    let reading = read_mail(&MailFacts {
        from_address: "claims@plainsmutual.example",
        subject: "Certificate of insurance expires in 14 days",
        body: "Work performed after expiry is not covered.",
        triage_bucket: None,
    });
    assert_eq!(
        (reading.lane, reading.outcome),
        (Lane::OneAtATime, Outcome::Defer)
    );
    assert!(
        reading.reason.contains("\"expire\""),
        "the reason names the word: {}",
        reading.reason
    );
    assert_eq!(
        read(
            "noreply@larkinportal.example",
            "Inspection scheduled",
            "Thursday between 8 and 12."
        ),
        (Lane::OneAtATime, Outcome::Defer)
    );
}

#[test]
fn a_lien_notice_a_person_sends_is_still_theirs_to_answer_or_file() {
    assert_eq!(
        read(
            "ar@larkinreadymix.example",
            "Notice of intent to file lien",
            "Payment within 10 days."
        ),
        (Lane::OneAtATime, Outcome::File)
    );
}

#[test]
fn what_triage_proposed_is_taken_into_account() {
    let with_bucket = |bucket| {
        let reading = read_mail(&MailFacts {
            from_address: "someone@firm.example",
            subject: "Statement",
            body: "Attached.",
            triage_bucket: Some(bucket),
        });
        (reading.lane, reading.outcome)
    };
    assert_eq!(
        with_bucket("Needs Reply"),
        (Lane::OneAtATime, Outcome::Respond)
    );
    assert_eq!(with_bucket("Noise"), (Lane::Batch, Outcome::File));
    assert_eq!(with_bucket("Spam"), (Lane::Batch, Outcome::Trash));
    assert_eq!(with_bucket("Keep"), (Lane::OneAtATime, Outcome::File));
}

fn names(folders: &[&str]) -> Vec<String> {
    folders.iter().map(|folder| folder.to_string()).collect()
}

#[test]
fn mail_is_filed_anywhere_but_the_inbox_and_the_mail_programs_own_folders() {
    for folder in [
        "Jobs/2417 Hollis",
        "Accounting/Receipts",
        "Archive",
        "INBOX.Jobs",
    ] {
        assert!(is_filing_folder(folder), "{folder}");
    }
    for folder in [
        "INBOX",
        "Sent",
        "INBOX.Sent",
        "Drafts",
        "[Gmail]/Trash",
        "Junk Email",
        "Deleted Items",
    ] {
        assert!(!is_filing_folder(folder), "{folder}");
    }
}

fn tree(paths: &[&str]) -> Vec<rustymail::imap::Folder> {
    rustymail::imap::Folder::build_hierarchy(
        paths
            .iter()
            .map(|path| (path.to_string(), Some(".".into()), vec![]))
            .collect(),
    )
}

#[test]
fn the_trash_folder_is_found_by_its_usual_names() {
    assert_eq!(
        trash_folder(&tree(&["INBOX", "Jobs", "Trash"])),
        Some("Trash".to_string())
    );
    assert_eq!(
        trash_folder(&tree(&["INBOX", "INBOX.Deleted Items"])),
        Some("INBOX.Deleted Items".to_string())
    );
    assert_eq!(trash_folder(&tree(&["INBOX", "Jobs/Trash talk"])), None);
}

#[test]
fn a_job_named_in_the_subject_points_to_its_outermost_folder() {
    let folders = names(&[
        "INBOX",
        "Jobs/2417 Hollis Kitchen",
        "Jobs/2417 Hollis Kitchen/Client",
        "Jobs/2422 Brazos Warehouse",
        "Jobs/2422 Brazos Warehouse/Subs",
        "Sent",
    ]);
    assert_eq!(
        folder_named_in("Hollis cabinets - two doors damaged", &folders),
        Some("Jobs/2417 Hollis Kitchen".to_string())
    );
    assert_eq!(
        folder_named_in("Brazos warehouse - dock levelers", &folders),
        Some("Jobs/2422 Brazos Warehouse".to_string())
    );
    assert_eq!(
        folder_named_in("Change order for job 2422", &folders),
        Some("Jobs/2422 Brazos Warehouse".to_string())
    );
    assert_eq!(
        folder_named_in("Lunch on Friday? Sent from my phone", &folders),
        None
    );
}

#[test]
fn the_remembered_folder_leads_then_the_senders_usual_ones_then_the_named_one() {
    let usual = vec![
        ("Jobs/Hollis/Client".to_string(), 3),
        ("Archive".to_string(), 1),
        ("Legal".to_string(), 1),
    ];
    let choices = folder_choices(
        Some("Jobs/Hollis"),
        &usual,
        Some("Jobs/Hollis/Client"),
        "Karen",
    );
    let folders: Vec<&str> = choices
        .iter()
        .map(|choice| choice.folder.as_str())
        .collect();
    assert_eq!(
        folders,
        vec!["Jobs/Hollis", "Jobs/Hollis/Client", "Archive"]
    );
    assert_eq!(
        choices[0].reason,
        "You asked to remember this folder for Karen."
    );
    assert_eq!(
        choices[1].reason,
        "3 earlier mails from Karen are filed here."
    );
    assert_eq!(
        choices[2].reason,
        "1 earlier mail from Karen is filed here."
    );
    assert_eq!(
        choices
            .iter()
            .map(|choice| choice.remembered)
            .collect::<Vec<_>>(),
        vec![true, false, false]
    );

    assert_eq!(
        folder_choices(None, &[], Some("Jobs/Brazos"), "Owen"),
        vec![FolderChoice {
            folder: "Jobs/Brazos".to_string(),
            reason: "The mail names this folder.".to_string(),
            remembered: false,
        }]
    );
    assert_eq!(folder_choices(None, &[], None, "Owen"), Vec::new());
}

fn batch_item(uid: u32, from: &str, name: &str, subject: &str) -> QueueItem {
    QueueItem {
        id: uid as i64,
        uid,
        message_id: None,
        subject: subject.to_string(),
        from_name: Some(name.to_string()),
        from_address: Some(from.to_string()),
        date: None,
        has_attachments: false,
        preview: String::new(),
        lane: Lane::Batch,
        outcome: Outcome::File,
        reason: String::new(),
        folders: Vec::new(),
        odd_one: false,
    }
}

#[test]
fn batch_mail_is_grouped_by_sender_with_the_largest_group_first() {
    let batches = into_batches(vec![
        batch_item(1, "news@weekly.example", "Builder Weekly", "Lumber prices"),
        batch_item(
            2,
            "Receipts@BuildMart.example",
            "BuildMart Pro",
            "Your receipt for order 8841",
        ),
        batch_item(
            3,
            "receipts@buildmart.example",
            "BuildMart Pro",
            "Your receipt for order 8827",
        ),
    ]);
    let groups: Vec<(&str, &str, usize)> = batches
        .iter()
        .map(|batch| (batch.key.as_str(), batch.label.as_str(), batch.items.len()))
        .collect();
    assert_eq!(
        groups,
        vec![
            ("receipts@buildmart.example", "BuildMart Pro", 2),
            ("news@weekly.example", "Builder Weekly", 1)
        ]
    );
}

#[test]
fn the_mail_unlike_the_rest_of_its_group_is_pointed_out() {
    let batches = into_batches(vec![
        batch_item(
            1,
            "receipts@buildmart.example",
            "BuildMart",
            "Your receipt for order 8841",
        ),
        batch_item(
            2,
            "receipts@buildmart.example",
            "BuildMart",
            "Your receipt for order 8827",
        ),
        batch_item(
            3,
            "receipts@buildmart.example",
            "BuildMart",
            "Your account was charged twice",
        ),
        batch_item(
            4,
            "receipts@buildmart.example",
            "BuildMart",
            "Your receipt for order 8790",
        ),
    ]);
    let odd: Vec<u32> = batches[0]
        .items
        .iter()
        .filter(|item| item.odd_one)
        .map(|item| item.uid)
        .collect();
    assert_eq!(odd, vec![3]);
}

#[test]
fn a_group_with_no_shared_subject_or_too_few_mails_has_no_odd_one() {
    let newsletters = into_batches(vec![
        batch_item(1, "news@weekly.example", "Weekly", "Lumber prices"),
        batch_item(2, "news@weekly.example", "Weekly", "New heat rule"),
        batch_item(3, "news@weekly.example", "Weekly", "Estimating mistakes"),
    ]);
    assert!(newsletters[0].items.iter().all(|item| !item.odd_one));
    let pair = into_batches(vec![
        batch_item(1, "a@b.example", "A", "Your receipt for order 1"),
        batch_item(2, "a@b.example", "A", "Something else entirely"),
    ]);
    assert!(pair[0].items.iter().all(|item| !item.odd_one));
}

#[test]
fn handing_a_mail_on_leaves_the_owner_waiting_and_the_rest_leaves_a_task() {
    for outcome in [Outcome::Delegate, Outcome::Forward, Outcome::Respond] {
        assert_eq!(follow_up_kind(outcome), FollowUpKind::Waiting);
    }
    for outcome in [Outcome::Defer, Outcome::File, Outcome::Trash] {
        assert_eq!(follow_up_kind(outcome), FollowUpKind::Task);
    }
}
