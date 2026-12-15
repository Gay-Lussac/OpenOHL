// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The tests' folders and files in the temporary folder, removed when the
//! test ends (2026-12-15: some 40 000 were left behind by the test runs,
//! some 900 by each run of the workspace's tests). Each test runs on a
//! thread of its own (also one by one, and under `cargo nextest`, one
//! process each); what it hands to [`removed_at_end`] is removed when that
//! thread ends, the test passed or failed. Included by the crates' tests
//! with `#[path]` (as `build_id.rs` is by the build scripts), so that no
//! crate depends on another for it.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

/// What this thread removes when it ends.
struct Removed(RefCell<Vec<PathBuf>>);

impl Drop for Removed {
    fn drop(&mut self) {
        for p in self.0.borrow().iter() {
            if p.is_dir() {
                let _ = std::fs::remove_dir_all(p);
            } else {
                // A file, a project file with its journal files.
                for ext in ["", "-wal", "-shm"] {
                    let _ = std::fs::remove_file(format!("{}{ext}", p.display()));
                }
            }
        }
    }
}

thread_local! {
    static REMOVED: Removed = const { Removed(RefCell::new(Vec::new())) };
}

/// `path` (a folder with everything in it, or a file with its journal
/// files) removed when this test's thread ends; returned as given.
pub fn removed_at_end(path: impl AsRef<Path>) -> PathBuf {
    let path = path.as_ref().to_owned();
    REMOVED.with(|r| r.0.borrow_mut().push(path.clone()));
    path
}
