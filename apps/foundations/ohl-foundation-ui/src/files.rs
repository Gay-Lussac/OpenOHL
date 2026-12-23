// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The files picked: read, read again when they change, offered for the
//! next pick, and remembered per structure in the program's settings (not in
//! a project: which foundation a structure of a line stands on has no place
//! there yet).

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::times::Times;

/// The extension of a foundation's file and of a ground's.
pub(crate) const FOUNDATIONS: &str = "ohlfo";
pub(crate) const GROUNDS: &str = "ohlgr";

/// Folders beside a structure looked in, too.
const BESIDE: [&str; 2] = ["Foundations", "Grounds"];

/// Most structures and folders remembered.
const PLACES: usize = 300;
const FOLDERS: usize = 4;

/// What was picked for one structure.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Chosen {
    pub foundation: Option<PathBuf>,
    pub ground: Option<PathBuf>,
    /// The norm (none: calculated, not checked).
    pub norm: Option<String>,
}

/// What the panel keeps between two starts of its program.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Per structure, the last picked last.
    places: Vec<(String, Chosen)>,
    /// The folders files were picked from, the last one last.
    folders: Vec<PathBuf>,
    pub(crate) times: Times,
}

impl Settings {
    /// What was picked for `place`.
    pub(crate) fn chosen(&self, place: &str) -> Chosen {
        (self.places.iter())
            .find(|(p, _)| p == place)
            .map(|(_, c)| c.clone())
            .unwrap_or_default()
    }

    pub(crate) fn keep(&mut self, place: &str, chosen: &Chosen) {
        self.places.retain(|(p, _)| p != place);
        if *chosen != Chosen::default() {
            self.places.push((place.to_owned(), chosen.clone()));
        }
        let more = self.places.len().saturating_sub(PLACES);
        self.places.drain(..more);
        for file in [&chosen.foundation, &chosen.ground].into_iter().flatten() {
            if let Some(folder) = file.parent() {
                self.folders.retain(|f| f != folder);
                self.folders.push(folder.to_owned());
            }
        }
        let more = self.folders.len().saturating_sub(FOLDERS);
        self.folders.drain(..more);
    }

    /// The files of `extension` to offer for a structure in the folder
    /// `dir`: there, in its `Foundations` and `Grounds`, and where the last
    /// ones were picked.
    pub(crate) fn offered(&self, dir: Option<&Path>, extension: &str) -> Vec<PathBuf> {
        let mut folders: Vec<PathBuf> = Vec::new();
        if let Some(d) = dir {
            folders.push(d.to_owned());
            folders.extend(BESIDE.map(|b| d.join(b)));
            if let Some(up) = d.parent() {
                folders.extend(BESIDE.map(|b| up.join(b)));
            }
        }
        folders.extend(self.folders.iter().rev().cloned());
        let mut out: Vec<PathBuf> = Vec::new();
        for f in folders {
            let mut here: Vec<PathBuf> = (std::fs::read_dir(&f).into_iter().flatten().flatten())
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == extension))
                .collect();
            here.sort();
            for p in here {
                if !out.contains(&p) {
                    out.push(p);
                }
            }
        }
        out
    }
}

/// When a file was last written (none: it is not there).
pub(crate) fn written(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// A file picked, as last read.
pub(crate) struct Picked<T> {
    pub path: PathBuf,
    seen: Option<SystemTime>,
    /// Of its text.
    pub stamp: u64,
    pub read: Result<T, String>,
    parse: fn(&str) -> Result<T, String>,
}

impl<T> Picked<T> {
    pub fn open(path: PathBuf, parse: fn(&str) -> Result<T, String>) -> Self {
        let mut p = Self {
            path,
            seen: None,
            stamp: 0,
            read: Err(String::new()),
            parse,
        };
        p.read();
        p
    }

    fn read(&mut self) {
        // (Its time first: written once more while it is read, it is read
        // again.)
        self.seen = written(&self.path);
        let text = std::fs::read_to_string(&self.path);
        let mut h = DefaultHasher::new();
        text.as_ref().ok().hash(&mut h);
        self.stamp = h.finish();
        self.read = (text.map_err(|e| e.to_string()))
            .and_then(|t| (self.parse)(&t))
            .map_err(|e| format!("{}: {e}", self.path.display()));
    }

    /// Reads it again when it was written since.
    pub fn look(&mut self) {
        if written(&self.path) != self.seen {
            self.read();
        }
    }

    /// Its name in a list.
    pub fn name(&self) -> String {
        name(&self.path)
    }
}

/// A file's name without its extension.
pub(crate) fn name(path: &Path) -> String {
    path.file_stem()
        .map_or(String::new(), |s| s.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_picked_comes_back_for_its_structure_only() {
        let mut s = Settings::default();
        let of = |f: &str| Chosen {
            foundation: Some(f.into()),
            ..Chosen::default()
        };
        s.keep("P1", &of("/a/pad.ohlfo"));
        s.keep("P2", &of("/b/block.ohlfo"));
        s.keep("P1", &of("/c/pad.ohlfo"));
        assert_eq!(s.chosen("P1"), of("/c/pad.ohlfo"));
        assert_eq!(s.chosen("P2"), of("/b/block.ohlfo"));
        assert_eq!(s.chosen("P3"), Chosen::default());
        for k in 0..2 * PLACES {
            s.keep(&format!("T{k}"), &of("/c/pad.ohlfo"));
        }
        assert_eq!(s.places.len(), PLACES);
        assert!(s.folders.len() <= FOLDERS);
        s.keep("T9999", &Chosen::default());
        assert_eq!(s.places.len(), PLACES);
    }

    #[test]
    fn a_file_written_again_is_read_again() {
        let path = std::env::temp_dir().join(format!("ohl-picked-{}.ohlfo", std::process::id()));
        std::fs::write(&path, "one").unwrap();
        let mut p = Picked::open(path.clone(), |t| Ok(t.to_owned()));
        let first = p.stamp;
        assert_eq!(p.read.as_deref(), Ok("one"));
        std::fs::write(&path, "two").unwrap();
        let later = SystemTime::now() + std::time::Duration::from_secs(5);
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(later).unwrap();
        p.look();
        assert_eq!(p.read.as_deref(), Ok("two"));
        assert_ne!(p.stamp, first);
        std::fs::remove_file(&path).unwrap();
        p.look();
        assert!(p.read.is_err());
    }
}
