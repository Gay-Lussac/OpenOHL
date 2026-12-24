// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Files a project names in its settings: the weather case file used last,
//! the drawings' logos, a sheet template used from its file.
//!
//! A project may come from anybody, and what it names is read, shown and
//! kept in it. So such a file is read only where it lies **beside the
//! project** (in its folder or a folder in that,
//! [`ohl_structures::file_beside`]) or where **the user gave it**: a file
//! chosen or named on the command line since the program started, and a
//! logo added on this computer before ([`give_logo`], kept with the
//! program's own settings, never in the project). Any other is not looked
//! at — not even whether it is there — and the one who asks says so.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Files the user gave since the program started.
static GIVEN: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

/// The logos the user added on this computer, the last one last.
static LOGOS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// The storage key of the logos added.
const LOGOS_KEY: &str = "logos-added";

/// At most this many logos remembered.
const LOGOS_MOST: usize = 100;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The user gave file `path` (chosen in a file window, on the command
/// line): a project may name it from now on, until the program ends.
pub fn give(path: &Path) {
    let mut given = lock(&GIVEN);
    // As it is written, and as the settings hold it.
    if let Ok(whole) = std::fs::canonicalize(path) {
        given.insert(whole);
    }
    given.insert(path.to_path_buf());
}

/// The user added the logo `path`: remembered on this computer
/// ([`save`]), as a drawing with it is made again and again.
pub fn give_logo(path: &Path) {
    let mut logos = lock(&LOGOS);
    logos.retain(|p| p != path);
    logos.push(path.to_path_buf());
    let over = logos.len().saturating_sub(LOGOS_MOST);
    logos.drain(..over);
}

/// The logos added, as remembered on this computer.
pub fn load(storage: &dyn eframe::Storage) {
    let kept: Vec<PathBuf> = storage
        .get_string(LOGOS_KEY)
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    for p in kept {
        give_logo(&p);
    }
}

/// Remembers the logos added.
pub fn save(storage: &mut dyn eframe::Storage) {
    if let Ok(t) = serde_json::to_string(&*lock(&LOGOS)) {
        storage.set_string(LOGOS_KEY, t);
    }
}

/// The file `named` by the project at `project`, where it may be read
/// (whether it is there is not looked at), else that it is not beside the
/// project.
pub fn of_project(project: &Path, named: &str) -> Result<PathBuf, String> {
    let path = Path::new(named);
    if lock(&GIVEN).contains(path) {
        return Ok(path.to_path_buf());
    }
    let dir = ohl_core::files::dir_of(project);
    // The settings hold whole paths: the part after the project's folder.
    // (Only that folder is looked up, never the file named.)
    let folders = [std::path::absolute(&dir), std::fs::canonicalize(&dir)];
    let inside = folders
        .iter()
        .flatten()
        .find_map(|d| path.strip_prefix(d).ok())
        .map(|p| p.to_string_lossy().into_owned());
    ohl_structures::file_beside(&dir, inside.as_deref().unwrap_or(named))
        .map_err(|_| format!("{} is not beside the project", shown(named)))
}

/// [`of_project`] for a logo of the drawings: also one the user added on
/// this computer before.
pub fn logo(project: &Path, file: &Path) -> Result<PathBuf, String> {
    if lock(&LOGOS).iter().any(|p| p == file) {
        return Ok(file.to_path_buf());
    }
    of_project(project, &file.to_string_lossy()).map_err(|e| {
        format!(
            "the logo {e}: not read. Add it again (Logos › Add a logo…, the old entry off with \
             ×), or put it into the project's folder"
        )
    })
}

/// A name out of a project as it is shown: in quotes, on one line, short.
pub fn shown(named: &str) -> String {
    let n = named.chars().count();
    let end: String = named.chars().skip(n.saturating_sub(120)).collect();
    format!("{:?}", if n > 120 { format!("…{end}") } else { end })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_files_beside_the_project_or_given_are_read() {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-app-named-{}", std::process::id())),
        );
        let (inside, elsewhere) = (dir.join("project"), dir.join("elsewhere"));
        for d in [&inside, &elsewhere] {
            std::fs::create_dir_all(d.join("weather")).unwrap();
            std::fs::write(d.join("weather/a.ohlwc"), "").unwrap();
        }
        let project = inside.join("p.ohl");
        let text = |p: PathBuf| p.to_string_lossy().into_owned();
        // Beside: by its name, and by its whole path (however the
        // project's folder is written).
        let whole = std::fs::canonicalize(&inside).unwrap();
        for named in [
            "weather/a.ohlwc".to_owned(),
            text(inside.join("weather/a.ohlwc")),
            text(whole.join("weather/a.ohlwc")),
        ] {
            let p = of_project(&project, &named).unwrap();
            assert_eq!(p, inside.join("weather/a.ohlwc"), "{named}");
        }
        // Elsewhere: not, however it is written.
        let other = elsewhere.join("weather/a.ohlwc");
        for named in [
            text(other.clone()),
            "../elsewhere/weather/a.ohlwc".to_owned(),
            text(inside.join("../elsewhere/weather/a.ohlwc")),
            r"\\host\share\a.ohlwc".to_owned(),
            String::new(),
        ] {
            let e = of_project(&project, &named).unwrap_err();
            assert!(e.contains("not beside the project"), "{e}");
        }
        assert!(logo(&project, &other).is_err());
        // A logo added: for logos only.
        give_logo(&other);
        assert_eq!(logo(&project, &other).unwrap(), other);
        assert!(of_project(&project, &text(other.clone())).is_err());
        // Given by the user: read.
        give(&other);
        assert_eq!(of_project(&project, &text(other.clone())).unwrap(), other);
    }

    #[test]
    fn a_long_name_is_shown_shortly() {
        let s = shown(&format!("/{}\n/end.svg", "x".repeat(5000)));
        assert!(s.len() < 200 && s.contains("end.svg") && !s.contains('\n'));
    }
}
