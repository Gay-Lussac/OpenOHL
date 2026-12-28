// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The tests' folders and files in the temporary folder, removed when the
//! test ends (2026-12-15: some 40 000 were left behind by the test runs,
//! some 900 by each run of the workspace's tests). Each test runs on a
//! thread of its own (also one by one, and under `cargo nextest`, one
//! process each); what it hands to [`removed_at_end`] is removed when that
//! thread ends, the test passed or failed.
//! A folder several tests of one process share (their names hold the
//! process only) goes with the last of them (2026-12-27: the first to end
//! removed it under the others). Included by the crates' tests
//! with `#[path]` (as `build_id.rs` is by the build scripts), so that no
//! crate depends on another for it.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// How many running tests of this process use each.
static USED: Mutex<BTreeMap<PathBuf, usize>> = Mutex::new(BTreeMap::new());

/// What this thread removes when it ends.
struct Removed(RefCell<Vec<PathBuf>>);

impl Drop for Removed {
    fn drop(&mut self) {
        // (Held while removing: a test beginning with the same name waits.)
        let mut used = USED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for p in self.0.borrow().iter() {
            if let Some(n) = used.get_mut(p) {
                *n -= 1;
                if *n > 0 {
                    continue;
                }
                used.remove(p);
            }
            if p.is_dir() {
                // (Again when a thread the test left writes into it
                // meanwhile: a file added stops the removal.)
                for _ in 0..100 {
                    if std::fs::remove_dir_all(p).is_ok() || !p.exists() {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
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
/// files) removed when this test's thread ends, or the last one's that
/// handed it in; returned as given. Before it is made, and on the test's
/// own thread: one that nobody waits for may be stopped by the end of the
/// program before it has removed anything.
pub fn removed_at_end(path: impl AsRef<Path>) -> PathBuf {
    let path = path.as_ref().to_owned();
    REMOVED.with(|r| {
        let mut mine = r.0.borrow_mut();
        if !mine.contains(&path) {
            let mut used = USED
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            *used.entry(path.clone()).or_default() += 1;
            mine.push(path.clone());
        }
    });
    path
}
