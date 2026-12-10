// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The server finds `rustymail-sync` wherever it was installed.

use rustymail::dashboard::services::sync_binary::{resolve_sync_binary, SYNC_BINARY_NAME};
use std::path::{Path, PathBuf};

fn bundled() -> PathBuf {
    PathBuf::from("/Applications/Mail.app/Contents/MacOS/rustymail-sync")
}

#[test]
fn an_explicit_setting_wins() {
    let chosen = resolve_sync_binary(Some("/opt/sync".to_string()), Some(bundled()), |_| true);
    assert_eq!(chosen, "/opt/sync");
}

#[test]
fn a_blank_setting_is_ignored() {
    let chosen = resolve_sync_binary(Some("  ".to_string()), Some(bundled()), |_| true);
    assert_eq!(chosen, bundled().to_string_lossy());
}

#[test]
fn the_copy_beside_the_server_is_used_from_any_working_directory() {
    // An installed server: nothing under the working directory, only the sibling.
    let chosen = resolve_sync_binary(None, Some(bundled()), |path| path == bundled());
    assert_eq!(chosen, bundled().to_string_lossy());
}

#[test]
fn a_build_directory_is_used_when_there_is_no_sibling() {
    let release = Path::new("./target/release/rustymail-sync");
    let chosen = resolve_sync_binary(None, Some(bundled()), |path| path == release);
    assert_eq!(chosen, "./target/release/rustymail-sync");
}

#[test]
fn falls_back_to_the_name_for_path_lookup() {
    let chosen = resolve_sync_binary(None, None, |_| false);
    assert_eq!(chosen, SYNC_BINARY_NAME);
}
