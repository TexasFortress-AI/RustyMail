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
use std::process::Command;

use log::{error, info};

use super::child_reaper::reap_in_background;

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

/// The Mac app can defer downloads while the user checks account access.
pub fn downloads_paused() -> bool {
    std::env::var("LOCAL_MAIL_PAUSE_DOWNLOADS").as_deref() == Ok("1")
}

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

/// The command that syncs one account now. Naming the account makes the sync program
/// skip the wait it keeps after failed attempts, and a sync that works clears that wait.
pub fn account_sync_command(sync_binary: &str, account: &str) -> Command {
    let mut command = Command::new(sync_binary);
    command.arg("--account").arg(account);
    command
}

/// Starts a sync of one account in its own process, without waiting for it.
pub fn start_account_sync(account: &str) {
    if downloads_paused() {
        info!("Download after authentication deferred by user setting");
        return;
    }
    let sync_binary = sync_binary();
    match account_sync_command(&sync_binary, account).spawn() {
        Ok(child) => {
            info!("Spawned sync process (pid: {}) for {}", child.id(), account);
            reap_in_background(child, "Sync");
        }
        Err(e) => error!("Failed to spawn sync process '{}': {}", sync_binary, e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_sync_command_names_the_account() {
        let command = account_sync_command("/opt/rustymail-sync", "someone@hotmail.com");
        assert_eq!(command.get_program(), "/opt/rustymail-sync");
        let arguments: Vec<_> = command.get_args().collect();
        assert_eq!(arguments, ["--account", "someone@hotmail.com"]);
    }
}
