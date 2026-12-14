// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The disk space the stored mail occupies: the cache database's files and the saved
//! attachment files.

use std::fs;
use std::path::{Path, PathBuf};

/// `st_blocks` counts in units of this many bytes, whatever the filesystem's own block size.
#[cfg(unix)]
const ALLOCATION_UNIT_BYTES: u64 = 512;

/// The bytes a file really takes on disk, which is what `du` and Finder's "on disk"
/// figure report. It differs from the file's length: a small file still takes a whole
/// block, and a file with holes takes less than its length.
#[cfg(unix)]
fn allocated_bytes(metadata: &fs::Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;
    metadata.blocks() * ALLOCATION_UNIT_BYTES
}

/// Where the platform does not report allocated blocks, the file's length stands in.
#[cfg(not(unix))]
fn allocated_bytes(metadata: &fs::Metadata) -> u64 {
    metadata.len()
}

/// Disk space taken by a file, or by a folder and everything under it. Whatever is
/// missing or unreadable counts as nothing. Links are counted themselves, not followed.
pub fn disk_bytes(path: &Path) -> u64 {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return 0;
    };
    let own = allocated_bytes(&metadata);
    if !metadata.is_dir() {
        return own;
    }
    let Ok(entries) = fs::read_dir(path) else {
        return own;
    };
    own + entries
        .flatten()
        .map(|entry| disk_bytes(&entry.path()))
        .sum::<u64>()
}

/// Disk space of the whole mail store: the cache database's files plus every saved
/// attachment. All accounts share the one database, so this cannot be split by account.
pub fn mail_store_disk_bytes(database_files: &[PathBuf], attachments_root: &Path) -> u64 {
    database_files
        .iter()
        .map(|file| disk_bytes(file))
        .sum::<u64>()
        + disk_bytes(attachments_root)
}
