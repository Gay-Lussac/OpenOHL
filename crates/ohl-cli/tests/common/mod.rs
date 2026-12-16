// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the command line's tests share: the repository's root, the
//! synthetic example line's files and running `ohl`. Each test program
//! uses only some of it.

#![allow(dead_code)]

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The repository's root.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A file of the synthetic example line.
pub fn example(name: &str) -> PathBuf {
    root().join("examples/synthetic-line").join(name)
}

/// `ohl` run with these arguments (no jumper cut lengths kept on disk,
/// unless `--jumper-cuts-file` names a file).
pub fn ohl<S: AsRef<OsStr>>(args: &[S]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ohl"))
        .env("OHL_JUMPER_CUTS_FILE", "off")
        .args(args)
        .output()
        .unwrap()
}

/// `ohl` run in `dir` with these arguments.
pub fn ohl_in(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ohl"))
        .env("OHL_JUMPER_CUTS_FILE", "off")
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

/// `ohl` run: whether it succeeded, its standard output and its errors.
pub fn ohl_status<S: AsRef<OsStr>>(args: &[S]) -> (bool, String, String) {
    let out = ohl(args);
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// The standard output of a run that must have succeeded (else the
/// test fails with both outputs).
pub fn ok(out: &Output) -> String {
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    stdout
}

/// A run's standard output and errors, a line apart.
pub fn text(out: &Output) -> String {
    format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}
