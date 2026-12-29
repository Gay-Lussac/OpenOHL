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

/// [`ohl_in`] watched: the program is stopped, and the test fails, once it
/// holds more than 1 GB or runs for more than a minute (a search without a
/// limit held 93 GB, 2026-12-29).
pub fn ohl_watched(dir: &Path, args: &[&str]) -> Output {
    let said = [dir.join("watched.out"), dir.join("watched.err")];
    let [out, err] = said.each_ref().map(|p| std::fs::File::create(p).unwrap());
    let mut child = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .env("OHL_JUMPER_CUTS_FILE", "off")
        .current_dir(dir)
        .args(args)
        .stdout(out)
        .stderr(err)
        .spawn()
        .unwrap();
    let from = std::time::Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        let id = child.id().to_string();
        let ps = Command::new("ps").args(["-o", "rss=", "-p", &id]).output();
        let kb = ps.map_or(0, |o| {
            let text = String::from_utf8_lossy(&o.stdout).into_owned();
            text.trim().parse::<u64>().unwrap_or(0)
        });
        if kb > 1 << 20 || from.elapsed().as_secs() > 60 {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("{args:?} stopped: {} MB, {:.0?}", kb / 1024, from.elapsed());
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    let [stdout, stderr] = said.map(|p| std::fs::read(p).unwrap());
    Output {
        status,
        stdout,
        stderr,
    }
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
