// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The copy a join replaces (help review V1-3, 2026-12-08). File › Connect
//! to… writes a shared project into OHL-Design's folder of joined projects,
//! one file per server and user, and a network's working set into one per
//! server, user and line; the next join replaces it. Work done in that file offline
//! (opened with File › Open) would be lost without a word: before a join
//! replaces it, a copy that may hold something the server lacks is kept
//! beside it under a dated name — never deleted by OpenOHL — and said.
//!
//! How it is told: beside each joined copy a small note
//! (`NAME.ohl.joined`) holds what the copy held when the server last gave
//! it — its last log entry, its revisions and its branches and tags —
//! written when the join is done and again when the copy is closed while
//! joined (every edit of a joined copy comes from the server). A copy that
//! holds anything else (an edit, a revision, a branch made while not
//! joined), or has no note (joined by an older version, or the program
//! ended before it wrote one), is kept: on the safe side, a copy too many
//! rather than work lost.

use std::path::{Path, PathBuf};

use ohl_session::Session;
use serde::{Deserialize, Serialize};

/// What a joined copy holds, as far as telling offline work goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    /// Its last log entry (0: none).
    pub seq: i64,
    /// Its revisions.
    pub revisions: usize,
    /// Its branches and tags.
    pub refs: usize,
}

impl Held {
    /// Of an open session.
    pub fn of(session: &Session) -> Result<Self, String> {
        Ok(Self {
            seq: session.last_seq().map_err(|e| e.to_string())?,
            revisions: session.revisions().map_err(|e| e.to_string())?.len(),
            refs: session.refs().map_err(|e| e.to_string())?.len(),
        })
    }

    /// Of the project file `file` (read only: nothing written).
    pub fn of_file(file: &Path) -> Result<Self, String> {
        Self::of(&Session::open_read_only(file).map_err(|e| e.to_string())?)
    }
}

/// The note beside joined copy `file`.
pub fn note_path(file: &Path) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(".joined");
    PathBuf::from(name)
}

/// Notes what joined copy `file` holds as the server gave it.
pub fn note(file: &Path, held: Held) {
    let text = serde_json::to_string(&held).expect("serialises");
    if let Err(e) = std::fs::write(note_path(file), text) {
        log::warn!("{}: {e}", note_path(file).display());
    }
}

/// Notes joined copy `file` as it is now (after a join).
pub fn note_file(file: &Path) {
    match Held::of_file(file) {
        Ok(h) => note(file, h),
        Err(e) => log::warn!("{}: {e}", file.display()),
    }
}

fn noted(file: &Path) -> Option<Held> {
    serde_json::from_str(&std::fs::read_to_string(note_path(file)).ok()?).ok()
}

/// A copy kept before a join replaced it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    /// Where.
    pub path: PathBuf,
    /// Why, in words.
    pub why: String,
}

impl Kept {
    /// The sentence the join window's result and the status line say.
    pub fn message(&self) -> String {
        format!(
            "The copy of your last join {}: kept as {} (nothing of it is deleted; open it with \
             File › Open, and bring its work back with a bundle).",
            self.why,
            self.path.display()
        )
    }
}

/// The dated name beside `file` for a copy kept at `secs` after
/// 1970-01-01 UTC: `NAME-kept-YYYY-MM-DD-HHMMSS.ohl` (`-2`, `-3` … when
/// taken).
pub fn dated(file: &Path, secs: u64) -> PathBuf {
    let days = (secs / 86_400) as i64;
    let (y, m, d) = ohl_core::time::civil_from_days(days);
    let t = secs % 86_400;
    let stem = file
        .file_stem()
        .map_or_else(|| "joined".into(), |s| s.to_string_lossy().into_owned());
    let dir = file.parent().unwrap_or(Path::new("."));
    let base = format!(
        "{stem}-kept-{y:04}-{m:02}-{d:02}-{:02}{:02}{:02}",
        t / 3600,
        t % 3600 / 60,
        t % 60
    );
    let mut path = dir.join(format!("{base}.ohl"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{base}-{n}.ohl"));
        n += 1;
    }
    path
}

/// Before a join replaces joined copy `file`: when it may hold anything
/// the server lacks (it holds more than its note says, or it has no
/// note), a copy of it is written beside it under a dated name. `None`:
/// nothing to keep (no copy yet, or it holds just what the server gave).
/// Refused (the join must not go on) when the copy cannot be written.
pub fn keep_before_join(file: &Path) -> Result<Option<Kept>, String> {
    if !file.is_file() {
        return Ok(None);
    }
    let now = Held::of_file(file);
    let why = match (noted(file), &now) {
        (Some(n), Ok(h)) if n == *h => return Ok(None),
        (Some(n), Ok(h)) => {
            let mut what = Vec::new();
            if h.seq != n.seq {
                what.push("edits".to_owned());
            }
            if h.revisions != n.revisions {
                what.push("revisions".to_owned());
            }
            if h.refs != n.refs {
                what.push("branches or tags".to_owned());
            }
            format!(
                "holds {} made after the server gave it (perhaps not on the server)",
                what.join(", ")
            )
        }
        (None, Ok(_)) => "could not be told apart from offline work (no note of what the \
                          server gave it)"
            .to_owned(),
        (_, Err(e)) => format!("could not be read ({e})"),
    };
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let path = dated(file, secs);
    let copied = match now {
        // Consistent, with what the write-ahead log holds.
        Ok(_) => Session::open_read_only(file)
            .and_then(|s| s.copy_to(&path))
            .map_err(|e| e.to_string()),
        Err(e) => Err(e),
    };
    if copied.is_err() || !path.is_file() {
        // As it is on disk, byte for byte.
        std::fs::copy(file, &path)
            .map_err(|e| format!("keeping {} as {}: {e}", file.display(), path.display()))?;
    }
    Ok(Some(Kept { path, why }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dated_names_never_overwrite() {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-kept-{}", std::process::id())),
        );
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("192_0_2_20_4433-tester.ohl");
        // 2026-12-08 09:05:07 UTC.
        let secs = 20_795 * 86_400 + 9 * 3600 + 5 * 60 + 7;
        let a = dated(&file, secs);
        assert_eq!(
            a.file_name().unwrap().to_string_lossy(),
            "192_0_2_20_4433-tester-kept-2026-12-08-090507.ohl"
        );
        std::fs::write(&a, b"x").unwrap();
        let b = dated(&file, secs);
        assert!(b.to_string_lossy().ends_with("-090507-2.ohl"), "{b:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
