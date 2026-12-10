// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Where the `rustymail-sync` program is.
//!
//! The server runs sync as a separate process, so it has to find the program.
//! In order: `RUSTYMAIL_SYNC_BINARY`, the copy beside the running executable
//! (an installed or bundled server, and `cargo` builds), the build directories
//! under the working directory, then `PATH`.

use std::path::{Path, PathBuf};

/// Names the sync program explicitly.
pub const SYNC_BINARY_ENV: &str = "RUSTYMAIL_SYNC_BINARY";
/// The program's file name, also what is looked up on `PATH`.
pub const SYNC_BINARY_NAME: &str = "rustymail-sync";
/// Places under the working directory where a build leaves the program.
const WORKING_DIRECTORY_CANDIDATES: [&str; 3] = [
    "./target/release/rustymail-sync",
    "./target/debug/rustymail-sync",
    "./rustymail-sync",
];

/// The sync program to run, from this process's environment and location.
pub fn sync_binary() -> String {
    let beside_executable = std::env::current_exe()
        .ok()
        .and_then(|executable| executable.parent().map(|dir| dir.join(SYNC_BINARY_NAME)));
    resolve_sync_binary(
        std::env::var(SYNC_BINARY_ENV).ok(),
        beside_executable,
        |path| path.exists(),
    )
}

/// The first of: `configured` (when not blank), `beside_executable` and the
/// working-directory candidates (when they exist), then the bare name for `PATH`.
pub fn resolve_sync_binary(
    configured: Option<String>,
    beside_executable: Option<PathBuf>,
    exists: impl Fn(&Path) -> bool,
) -> String {
    if let Some(path) = configured.filter(|path| !path.trim().is_empty()) {
        return path;
    }
    if let Some(path) = beside_executable.filter(|path| exists(path)) {
        return path.to_string_lossy().into_owned();
    }
    WORKING_DIRECTORY_CANDIDATES
        .iter()
        .find(|candidate| exists(Path::new(candidate)))
        .map(|candidate| candidate.to_string())
        .unwrap_or_else(|| SYNC_BINARY_NAME.to_string())
}
