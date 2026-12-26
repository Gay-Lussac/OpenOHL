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
//!
//! Background images, drawings and a height model added to a joined copy
//! stay in it, also while it is joined ([`crate::remote::COPY_ONLY`]): the
//! note names those the server gave, and a copy holding another is kept
//! (2026-12-26).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use ohl_session::Session;
use serde::{Deserialize, Serialize};

/// What a joined copy holds, as far as telling offline work goes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    /// Its last log entry (0: none).
    pub seq: i64,
    /// Its revisions.
    pub revisions: usize,
    /// Its branches and tags.
    pub refs: usize,
    /// Its backgrounds ([`ohl_background::held`]): what each is and what
    /// tells it from another. `None`: not known (a note of a version before
    /// 2026-12-26).
    #[serde(default)]
    pub backgrounds: Option<BTreeSet<(String, String)>>,
}

impl Held {
    /// Of an open session, its backgrounds not looked at.
    pub fn of(session: &Session) -> Result<Self, String> {
        Ok(Self {
            seq: session.last_seq().map_err(|e| e.to_string())?,
            revisions: session.revisions().map_err(|e| e.to_string())?.len(),
            refs: session.refs().map_err(|e| e.to_string())?.len(),
            backgrounds: None,
        })
    }

    /// Of the project file `file` (read only: nothing written).
    pub fn of_file(file: &Path) -> Result<Self, String> {
        let mut held = Self::of(&Session::open_read_only(file).map_err(|e| e.to_string())?)?;
        let backgrounds = ohl_background::held(file).map_err(|e| e.to_string())?;
        held.backgrounds = Some(
            (backgrounds.into_iter())
                .map(|(what, tells)| (what.to_owned(), tells))
                .collect(),
        );
        Ok(held)
    }

    /// The backgrounds here that `given` does not name (not known what was
    /// given: every one), in words ("2 drawings, a height model"); none:
    /// nothing added.
    fn added_to(&self, given: Option<&Self>) -> Option<String> {
        let own = self.backgrounds.as_ref()?;
        let nothing = BTreeSet::new();
        let given = given
            .and_then(|g| g.backgrounds.as_ref())
            .unwrap_or(&nothing);
        let added: Vec<&str> = own
            .difference(given)
            .map(|(what, _)| what.as_str())
            .collect();
        let words: Vec<String> = ["background image", "drawing", "height model"]
            .iter()
            .filter_map(|what| match added.iter().filter(|a| *a == what).count() {
                0 => None,
                1 => Some(format!("a {what}")),
                n => Some(format!("{n} {what}s")),
            })
            .collect();
        (!words.is_empty()).then(|| words.join(", "))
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

/// Notes joined copy `file`, closed while joined and holding `held`: its
/// edits, revisions, branches and tags all came from the server, its
/// backgrounds are those named when it was joined.
pub fn note_closed(file: &Path, held: Held) {
    let backgrounds = noted(file).and_then(|n| n.backgrounds);
    note(
        file,
        Held {
            backgrounds,
            ..held
        },
    );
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
    /// Whether it holds backgrounds the server did not give.
    pub backgrounds: bool,
}

impl Kept {
    /// The sentence the join window's result and the status line say.
    pub fn message(&self) -> String {
        let backgrounds = if self.backgrounds {
            " A bundle takes no background images, drawings or height model: import them again, \
             for everyone on the hosting computer."
        } else {
            ""
        };
        format!(
            "The copy of your last join {}: kept as {} (nothing of it is deleted; open it with \
             File › Open, and bring its work back with a bundle).{backgrounds}",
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
    let given = noted(file);
    let added = (now.as_ref().ok()).and_then(|h| h.added_to(given.as_ref()));
    let why = match (&given, &now) {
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
            let made = (!what.is_empty()).then(|| {
                format!(
                    "{} made after the server gave it (perhaps not on the server)",
                    what.join(", ")
                )
            });
            let own = added.as_ref().map(|b| {
                if n.backgrounds.is_some() {
                    format!("{b} added to it alone (not on the server)")
                } else {
                    format!("{b}, perhaps added to it alone (its note does not say)")
                }
            });
            match (made, own) {
                (None, None) => return Ok(None),
                (made, own) => {
                    let all: Vec<String> = made.into_iter().chain(own).collect();
                    format!("holds {}", all.join(", and "))
                }
            }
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
    Ok(Some(Kept {
        path,
        why,
        backgrounds: added.is_some(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A joined copy of a project with a drawing of its own, noted as the
    /// server gave it: replaced as it is; with a drawing added while joined
    /// (closed while joined, so noted again), and with one replaced under
    /// the same name, kept and said. A note of an earlier version does not
    /// say which backgrounds were given: kept.
    #[test]
    fn backgrounds_added_to_the_copy_are_counted() {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-kept-bg-{}", std::process::id())),
        );
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("joined.ohl");
        let line = ohl_line::Line::load(
            &Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../examples/synthetic-line/synthetic-line.ohl.json"),
        )
        .unwrap();
        let mut s = Session::open(&file).unwrap();
        s.import(&line, "tester").unwrap();
        drop(s);
        let put = |name: &str, items: usize| {
            let mut d = ohl_background::Drawing::default();
            for k in 0..items {
                d.points.push(ohl_background::dxf::Mark {
                    layer: 0,
                    color: [0; 3],
                    at: [k as f64, 0.0, 0.0],
                });
            }
            let store = ohl_background::Store::open(&file).unwrap();
            store.put_drawing(name, "x.dxf", "", &d).unwrap();
        };
        put("of the project", 1);
        note_file(&file);
        assert_eq!(keep_before_join(&file).unwrap(), None);

        let close = || note_closed(&file, Held::of(&Session::open(&file).unwrap()).unwrap());
        put("mine", 1);
        close();
        let kept = keep_before_join(&file).unwrap().unwrap();
        assert_eq!(
            kept.why,
            "holds a drawing added to it alone (not on the server)"
        );
        assert!(kept.message().contains("A bundle takes no background"));
        let of = |p: &Path| Held::of_file(p).unwrap().backgrounds.unwrap().len();
        assert_eq!(of(&kept.path), 2);

        // Joined again: the copy as the server gives it, then its drawing
        // replaced under the same name.
        note_file(&file);
        close();
        assert_eq!(keep_before_join(&file).unwrap(), None);
        put("of the project", 2);
        assert!(keep_before_join(&file).unwrap().unwrap().backgrounds);

        // A note of an earlier version.
        note_file(&file);
        let old: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(note_path(&file)).unwrap()).unwrap();
        let mut old = old.as_object().unwrap().clone();
        old.remove("backgrounds").unwrap();
        std::fs::write(note_path(&file), serde_json::to_string(&old).unwrap()).unwrap();
        let why = keep_before_join(&file).unwrap().unwrap().why;
        assert!(why.contains("its note does not say"), "{why}");
    }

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
