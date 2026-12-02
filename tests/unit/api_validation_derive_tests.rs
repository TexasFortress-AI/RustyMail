// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The REST request structs check their fields through the `validator`
//! derive, which calls the custom validators named in `#[validate(...)]`.

use rustymail::api::validation::{ValidatedCreateEmailRequest, ValidatedCreateFolderRequest};
use validator::Validate;

#[test]
fn the_derive_runs_the_folder_name_validator() {
    let ok = ValidatedCreateFolderRequest {
        name: "Receipts".to_string(),
        parent: None,
    };
    assert!(ok.validate().is_ok());
    for bad in ["", "Folder/Name", "INBOX"] {
        let request = ValidatedCreateFolderRequest {
            name: bad.to_string(),
            parent: None,
        };
        assert!(request.validate().is_err(), "{bad:?} must be rejected");
    }
}

#[test]
fn the_derive_runs_the_base64_validator() {
    let bad = ValidatedCreateEmailRequest {
        content: "not-base64!@#".to_string(),
        flags: None,
    };
    assert!(bad.validate().is_err());
}
