// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The wire library of a command, its left-out wire types said.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Mutex;

use ohl_cables::{Library, Skipped};

/// The wire library at `path` (a file or a folder), each wire type it
/// leaves out said ([`say_left_out`]).
pub(crate) fn load(path: &Path) -> Result<Library, String> {
    let library = Library::load(path).map_err(|e| e.to_string())?;
    say_left_out(&library);
    Ok(library)
}

/// Says each wire type `library` left out, with its reason, on the
/// standard error: what a command prints or writes for a program to read
/// stays as it is. Once in a run, though a command reads its library
/// again for a part of its work (a report's checks).
pub(crate) fn say_left_out(library: &Library) {
    static SAID: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
    let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
    for s in library.skipped() {
        if said.insert(key(s)) {
            eprintln!("warning: wire library: {s}");
        }
    }
}

/// A left-out wire type as the same one read again: by its file's name
/// (a project's libraries are read from a working folder of each time).
fn key(s: &Skipped) -> String {
    let file = s.file.file_name().unwrap_or_default().to_string_lossy();
    format!("{file}\n{:?}\n{}", s.id, s.reason)
}
