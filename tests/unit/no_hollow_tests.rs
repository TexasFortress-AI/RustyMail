// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Every test must be able to fail. A test whose body has no assertion, no
//! `unwrap`/`expect`, no `?`, no `panic!` and no `matches!` passes whatever the
//! code does; 122 such tests once sat in this suite. This test finds them in
//! tests/ and src/ and fails on any that is not in the allowlist, and on any
//! allowlist entry that is no longer hollow or no longer exists, so the list
//! can only shrink.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const ALLOWLIST: &str = "tests/hollow_test_allowlist.txt";

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

fn is_test_attribute(line: &str) -> bool {
    let line = line.trim_start();
    [
        "#[test]",
        "#[tokio::test",
        "#[actix_web::test",
        "#[actix_rt::test",
    ]
    .iter()
    .any(|attr| line.starts_with(attr))
}

/// Something in the test that makes it fail when the code misbehaves.
fn can_fail(attributes: &str, body: &str) -> bool {
    if attributes.contains("should_panic") {
        return true;
    }
    [
        "assert",
        ".unwrap(",
        ".expect(",
        "panic!",
        "matches!",
        "?;",
        "?)",
        "unreachable!",
    ]
    .iter()
    .any(|needle| body.contains(needle))
}

/// `path::test_name` of every test in `file` that cannot fail.
fn hollow_tests_in(file: &Path, root: &Path) -> Vec<String> {
    let Ok(text) = fs::read_to_string(file) else {
        return Vec::new();
    };
    let lines: Vec<&str> = text.lines().collect();
    // Components joined with '/', so keys match the allowlist on every OS
    // (Windows paths use backslashes).
    let relative = file
        .strip_prefix(root)
        .unwrap_or(file)
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/");
    let mut hollow = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if !is_test_attribute(lines[i]) {
            i += 1;
            continue;
        }
        let attr_start = i;
        while i < lines.len() && !lines[i].trim_start().contains("fn ") {
            i += 1;
        }
        if i >= lines.len() {
            break;
        }
        let signature = lines[i];
        let indent = &signature[..signature.len() - signature.trim_start().len()];
        let name = signature
            .split("fn ")
            .nth(1)
            .and_then(|rest| rest.split(['(', '<']).next())
            .unwrap_or("?")
            .trim()
            .to_string();
        let closing = format!("{indent}}}");
        let mut end = i + 1;
        while end < lines.len() && lines[end] != closing {
            end += 1;
        }
        let body: String = lines[i + 1..end.min(lines.len())]
            .iter()
            .filter(|line| !line.trim_start().starts_with("//"))
            .map(|line| format!("{line}\n"))
            .collect();
        let attributes = lines[attr_start..i].join("\n");
        if !can_fail(&attributes, &body) {
            hollow.push(format!("{relative}::{name}"));
        }
        i = end;
    }
    hollow
}

fn all_hollow_tests(root: &Path) -> BTreeSet<String> {
    let mut files = Vec::new();
    rust_files(&root.join("tests"), &mut files);
    rust_files(&root.join("src"), &mut files);
    files
        .iter()
        .flat_map(|file| hollow_tests_in(file, root))
        .collect()
}

fn allowlist(root: &Path) -> BTreeSet<String> {
    fs::read_to_string(root.join(ALLOWLIST))
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_string)
        .collect()
}

#[test]
fn every_test_can_fail() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let found = all_hollow_tests(root);
    let allowed = allowlist(root);

    let new: Vec<_> = found.difference(&allowed).collect();
    assert!(
        new.is_empty(),
        "These tests cannot fail (no assertion, unwrap/expect, ?, panic! or matches!). \
         Make each one check the behaviour it is named after, or delete it:\n  {}",
        new.iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join("\n  ")
    );

    let stale: Vec<_> = allowed.difference(&found).collect();
    assert!(
        stale.is_empty(),
        "These allowlist entries are fixed or gone; remove them from {ALLOWLIST}:\n  {}",
        stale
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join("\n  ")
    );
}

#[test]
fn the_checker_tells_hollow_tests_from_real_ones() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("sample.rs");
    fs::write(
        &file,
        "#[test]\nfn prints_only() {\n    println!(\"ok\");\n    // assert!(false);\n}\n\n\
         #[tokio::test]\nasync fn asserts() {\n    assert_eq!(1 + 1, 2);\n}\n\n\
         #[test]\nfn unwraps() {\n    \"1\".parse::<u8>().unwrap();\n}\n\n\
         #[test]\n#[should_panic]\nfn panics_expected() {\n    run();\n}\n",
    )
    .unwrap();
    assert_eq!(
        hollow_tests_in(&file, dir.path()),
        vec!["sample.rs::prints_only".to_string()],
        "only the print-only test (its assert is commented out) is hollow"
    );
}
