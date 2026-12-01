// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Sync opens only folders the server lets it select. Gmail lists "[Gmail]"
//! as a \Noselect container for its own folders; selecting it fails every
//! time, and Gmail starts throttling an account that keeps trying.

use rustymail::imap::folder_paths::{listed_paths, selectable_paths};
use rustymail::imap::types::Folder;

fn gmail() -> Vec<Folder> {
    Folder::build_hierarchy(
        [
            ("INBOX", vec![]),
            ("[Gmail]", vec!["NoSelect", "HasChildren"]),
            ("[Gmail]/Sent Mail", vec!["Sent", "HasNoChildren"]),
            ("[Gmail]/Spam", vec!["Junk", "HasNoChildren"]),
            ("Receipts", vec!["HasNoChildren"]),
        ]
        .into_iter()
        .map(|(path, attributes)| {
            (
                path.to_string(),
                Some("/".to_string()),
                attributes.into_iter().map(String::from).collect(),
            )
        })
        .collect(),
    )
}

#[test]
fn a_noselect_container_is_not_synced_but_its_children_are() {
    let mut paths = selectable_paths(&gmail());
    paths.sort();
    assert_eq!(
        paths,
        ["INBOX", "Receipts", "[Gmail]/Sent Mail", "[Gmail]/Spam"]
    );
}

#[test]
fn every_listed_folder_still_counts_as_on_the_server() {
    let mut paths = listed_paths(&gmail());
    paths.sort();
    assert_eq!(
        paths,
        [
            "INBOX",
            "Receipts",
            "[Gmail]",
            "[Gmail]/Sent Mail",
            "[Gmail]/Spam"
        ]
    );
}
