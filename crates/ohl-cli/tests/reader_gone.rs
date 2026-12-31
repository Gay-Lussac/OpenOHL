// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A command whose reader stops early (`ohl … | head -2`) ends quietly; a
//! failure to write of another kind is still an error.

#![cfg(unix)]

use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError};

mod common;
use common::{example, root};

fn commands() -> Vec<Vec<String>> {
    let text = |p: std::path::PathBuf| p.display().to_string();
    let line = text(example("synthetic-line.ohl.json"));
    vec![
        vec!["info".into()],
        vec!["line".into(), line.clone()],
        vec!["bom".into(), text(example("synthetic-line-typed.ohl.json"))],
        vec![
            "validate".into(),
            text(root().join("benchmarks")),
            "--list".into(),
        ],
    ]
}

/// One command at a time: a process started by another test between the
/// making of a pipe and its mark "closed in a child" (two steps on macOS)
/// holds the reader's end open as long as it runs.
static ALONE: Mutex<()> = Mutex::new(());

/// The reader gone before the command prints: nothing said, the exit code
/// a shell gives for it.
#[test]
fn a_reader_that_is_gone_ends_the_command_quietly() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    for args in commands() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        drop(ours);
        let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
            .args(&args)
            .stdout(Stdio::from(OwnedFd::from(theirs)))
            .stderr(Stdio::piped())
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(141), "{args:?}: {said}");
        assert!(
            !said.contains("panicked") && !said.contains("printing"),
            "{args:?}: {said}"
        );
    }
}

/// The first line read from a pipe, then the reader gone: as `| head -1`.
#[test]
fn a_reader_that_stops_early_has_what_it_read() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let args = &commands()[1];
    let mut child = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut first = String::new();
    let mut reader = BufReader::with_capacity(16, child.stdout.take().unwrap());
    reader.read_line(&mut first).unwrap();
    assert!(!first.trim().is_empty());
    drop(reader);
    let mut said = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut said)
        .unwrap();
    // Quiet, whether the whole output fitted the pipe before it closed.
    assert!(!said.contains("panicked"), "{said}");
    let code = child.wait().unwrap().code();
    assert!(matches!(code, Some(0 | 141)), "{code:?}: {said}");
}

/// Output that cannot be written for another reason (here one that would
/// have to wait, where a full disk cannot be had): said, exit code 2.
#[test]
fn another_failure_to_write_is_an_error() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let (_ours, mut theirs) = UnixStream::pair().unwrap();
    theirs.set_nonblocking(true).unwrap();
    while theirs.write(&[b' '; 1024]).is_ok() {}
    while theirs.write(b" ").is_ok() {}
    let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .arg("info")
        .stdout(Stdio::from(OwnedFd::from(theirs)))
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{said}");
    assert!(
        said.contains("error: failed printing to stdout: ") && !said.contains("panicked"),
        "{said}"
    );
}
