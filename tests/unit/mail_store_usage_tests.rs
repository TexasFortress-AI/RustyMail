// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The disk space the stored mail occupies.

use rustymail::dashboard::services::mail_store_usage::{disk_bytes, mail_store_disk_bytes};
use std::fs;
use std::path::Path;

/// One megabyte of data that is really written, so the file takes at least that on disk.
const ONE_MEGABYTE: usize = 1024 * 1024;

/// What the operating system says a file occupies, read independently of the code under test.
#[cfg(unix)]
fn blocks_on_disk(path: &Path) -> u64 {
    use std::os::unix::fs::MetadataExt;
    fs::symlink_metadata(path).unwrap().blocks() * 512
}

#[cfg(not(unix))]
fn blocks_on_disk(path: &Path) -> u64 {
    fs::symlink_metadata(path).unwrap().len()
}

fn write(path: &Path, bytes: usize) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![7u8; bytes]).unwrap();
}

#[test]
fn a_file_counts_what_it_occupies_on_disk() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("email_cache.db");
    write(&file, ONE_MEGABYTE);

    assert_eq!(disk_bytes(&file), blocks_on_disk(&file));
    assert!(disk_bytes(&file) >= ONE_MEGABYTE as u64);
}

#[test]
fn a_small_file_takes_at_least_its_length() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("note.txt");
    write(&file, 10);

    assert_eq!(disk_bytes(&file), blocks_on_disk(&file));
    assert!(disk_bytes(&file) >= 10);
}

#[test]
fn a_folder_counts_everything_under_it() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("attachments");
    let first = root.join("owner@account.com/message-1/report.pdf");
    let second = root.join("owner@account.com/message-2/photo.jpg");
    let third = root.join("other@account.com/message-9/notes.txt");
    write(&first, ONE_MEGABYTE);
    write(&second, 3000);
    write(&third, 10);

    let files = blocks_on_disk(&first) + blocks_on_disk(&second) + blocks_on_disk(&third);
    assert!(disk_bytes(&root) >= files);
    assert!(disk_bytes(&root) >= (ONE_MEGABYTE + 3000 + 10) as u64);
    // The folders themselves may take a little; nothing else is counted.
    let folders: u64 = [
        root.clone(),
        root.join("owner@account.com"),
        root.join("owner@account.com/message-1"),
        root.join("owner@account.com/message-2"),
        root.join("other@account.com"),
        root.join("other@account.com/message-9"),
    ]
    .iter()
    .map(|folder| blocks_on_disk(folder))
    .sum();
    assert_eq!(disk_bytes(&root), files + folders);
}

#[test]
fn something_missing_counts_as_nothing() {
    let temp = tempfile::tempdir().unwrap();

    assert_eq!(disk_bytes(&temp.path().join("not-there.db-wal")), 0);
    assert_eq!(disk_bytes(&temp.path().join("no-attachments-yet")), 0);
}

#[cfg(unix)]
#[test]
fn a_link_is_not_followed_out_of_the_store() {
    let temp = tempfile::tempdir().unwrap();
    let outside = temp.path().join("outside/huge.bin");
    write(&outside, ONE_MEGABYTE);
    let root = temp.path().join("attachments");
    fs::create_dir_all(&root).unwrap();
    std::os::unix::fs::symlink(temp.path().join("outside"), root.join("shortcut")).unwrap();

    assert!(disk_bytes(&root) < ONE_MEGABYTE as u64);
}

#[test]
fn the_mail_store_is_the_database_files_plus_the_attachments() {
    let temp = tempfile::tempdir().unwrap();
    let database = temp.path().join("data/email_cache.db");
    let wal = temp.path().join("data/email_cache.db-wal");
    let shm = temp.path().join("data/email_cache.db-shm");
    let unrelated = temp.path().join("data/something_else.db");
    let attachment = temp
        .path()
        .join("attachments/owner@account.com/message-1/report.pdf");
    write(&database, ONE_MEGABYTE);
    write(&wal, 40_000);
    write(&unrelated, ONE_MEGABYTE);
    write(&attachment, 20_000);

    // The -shm file does not exist yet: it counts as nothing.
    let total = mail_store_disk_bytes(
        &[database.clone(), wal.clone(), shm],
        &temp.path().join("attachments"),
    );

    assert_eq!(
        total,
        disk_bytes(&database) + disk_bytes(&wal) + disk_bytes(&temp.path().join("attachments"))
    );
    assert!(total >= (ONE_MEGABYTE + 40_000 + 20_000) as u64);
    assert!(total < (2 * ONE_MEGABYTE) as u64);
}
