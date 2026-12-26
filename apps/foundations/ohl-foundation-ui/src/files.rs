// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The files picked: read, edited, read again when they change, offered for
//! the next pick, and remembered per structure in the program's settings (what
//! a line says its structure stands on goes before that: [`crate::of_line`]).

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::times::Times;

/// The extension of a foundation's file and of a ground's.
pub(crate) const FOUNDATIONS: &str = "ohlfo";
pub(crate) const GROUNDS: &str = "ohlgr";
/// And of measured foot movements.
pub(crate) const MOVEMENTS: &str = "ohlfm";

/// Folders beside a structure looked in, too.
pub(crate) const BESIDE: [&str; 2] = ["Foundations", "Grounds"];

/// Most structures and folders remembered.
const PLACES: usize = 300;
const FOLDERS: usize = 4;

/// What was picked for one structure.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Chosen {
    pub foundation: Option<PathBuf>,
    pub ground: Option<PathBuf>,
    /// The norm (none: calculated, not checked).
    pub norm: Option<String>,
    /// How far its feet were measured to have moved.
    pub feet: Option<PathBuf>,
    /// The feet give under the loads.
    pub feet_give: bool,
    /// The slope as a whole is calculated too, and the longest a search for
    /// its worst body takes, min (none: as it stands there).
    pub slope: bool,
    pub slope_minutes: Option<u32>,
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
    /// The steps a size is dragged in, cm (none: 5; 0: no steps).
    steps_cm: Option<f64>,
}

impl Settings {
    /// How long runs take on this computer.
    pub fn times(&self) -> &Times {
        &self.times
    }

    /// The steps a size is dragged in, cm (0: none).
    pub(crate) fn steps_cm(&self) -> f64 {
        self.steps_cm.unwrap_or(5.0)
    }

    pub(crate) fn set_steps_cm(&mut self, cm: f64) {
        self.steps_cm = Some(cm.max(0.0));
    }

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
        let files = [&chosen.foundation, &chosen.ground, &chosen.feet];
        for file in files.into_iter().flatten() {
            if let Some(folder) = file.parent() {
                self.folders.retain(|f| f != folder);
                self.folders.push(folder.to_owned());
            }
        }
        let more = self.folders.len().saturating_sub(FOLDERS);
        self.folders.drain(..more);
    }

    /// The other structures a file was picked for on this computer, but
    /// `place`.
    pub(crate) fn others(&self, file: &Path, place: &str) -> Vec<String> {
        let same = |p: &Path| {
            p == file
                || (p.file_name() == file.file_name()
                    && p.canonicalize()
                        .is_ok_and(|p| file.canonicalize().is_ok_and(|f| p == f)))
        };
        (self.places.iter())
            .filter(|(p, c)| {
                p != place
                    && [&c.foundation, &c.ground, &c.feet]
                        .into_iter()
                        .flatten()
                        .any(|f| same(f))
            })
            .map(|(p, _)| p.rsplit(['/', '\\']).next().unwrap_or(p).trim().to_owned())
            .collect()
    }

    /// The files of `extension` to offer for a structure in the folder
    /// `dir`: there, in its `Foundations` and `Grounds`, and where the last
    /// ones were picked.
    pub(crate) fn offered(&self, dir: Option<&Path>, extension: &str) -> Vec<PathBuf> {
        let mut folders = folders_beside(dir);
        folders.extend(self.folders.iter().rev().cloned());
        files_in(&folders, extension)
    }
}

/// The folders of a structure's foundations and grounds: its own `dir`,
/// `Foundations` and `Grounds` there, and those one folder up.
fn folders_beside(dir: Option<&Path>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(d) = dir {
        out.push(d.to_owned());
        out.extend(BESIDE.map(|b| d.join(b)));
        if let Some(up) = d.parent() {
            out.extend(BESIDE.map(|b| up.join(b)));
        }
    }
    out
}

/// The files of `extension` that belong to a structure in the folder `dir`,
/// without those picked elsewhere before.
pub(crate) fn beside(dir: Option<&Path>, extension: &str) -> Vec<PathBuf> {
    files_in(&folders_beside(dir), extension)
}

fn files_in(folders: &[PathBuf], extension: &str) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for f in folders {
        let mut here: Vec<PathBuf> = (std::fs::read_dir(f).into_iter().flatten().flatten())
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

/// When a file was last written (none: it is not there).
pub(crate) fn written(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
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
    fn a_file_others_use_too_is_known_by_their_picks() {
        let mut s = Settings::default();
        let of = |f: &str| Chosen {
            ground: Some(f.into()),
            ..Chosen::default()
        };
        s.keep("/line/type-01.ohls T1", &of("/a/clay.ohlgr"));
        s.keep("/line/type-01.ohls T2", &of("/a/clay.ohlgr"));
        s.keep("/line/pole.ohls ", &of("/b/clay.ohlgr"));
        let others = |f: &str, place: &str| s.others(Path::new(f), place);
        assert_eq!(
            others("/a/clay.ohlgr", "/line/type-01.ohls T1"),
            ["type-01.ohls T2"]
        );
        assert_eq!(others("/b/clay.ohlgr", ""), ["pole.ohls"]);
        assert!(others("/c/clay.ohlgr", "").is_empty());
    }
}
