// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A file named inside another file: the model (`model = "….ohlfe"`) or
//! the pole (`pole = "….ohlp"`) of a structure type, a field plan's logo.
//!
//! Such a name is a file **beside** the one that names it, in its folder
//! or a folder in that. A library or a project may come from anybody, and
//! what it names is read, shown and kept in the project: so a name never
//! leads out of the folder. (Sheet templates follow the same rule:
//! `ohl_drawing::template`.)

use std::path::{Path, PathBuf};

/// The file `name` beside a file in folder `dir`, or in words why the
/// name is not one: it names a place of its own (`/…`, `C:…`, `\\…`), goes
/// up (`..`) or is a device's (`NUL`). Whether the file is there is not
/// looked at.
pub fn file_beside(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let device = |part: &str| {
        let stem = part.split('.').next().unwrap_or("").trim_end();
        let is = |d: &str| stem.eq_ignore_ascii_case(d);
        ["CON", "PRN", "AUX", "NUL"].iter().any(|d| is(d))
            || (stem.len() == 4
                && stem.is_ascii()
                && ["COM", "LPT"]
                    .iter()
                    .any(|d| stem[..3].eq_ignore_ascii_case(d))
                && stem.as_bytes()[3].is_ascii_digit())
    };
    let plain = |part: &str| {
        !part.is_empty() && part != ".." && !part.contains([':', '\0']) && !device(part)
    };
    if name.split(['/', '\\']).all(plain) {
        Ok(dir.join(name))
    } else {
        let shown: String = name.chars().take(80).collect();
        Err(format!(
            "{shown:?} is not the name of a file beside this one (no full path, no \"..\"): put \
             the file into the folder of the file that names it"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_files_of_the_folder_are_beside() {
        let dir = Path::new("lib");
        for name in [
            "a.ohlfe",
            "Pole 30 m.ohlp",
            "Models/a.ohlfe",
            "./a.svg",
            "a..b",
        ] {
            assert_eq!(file_beside(dir, name).unwrap(), dir.join(name), "{name}");
        }
        for name in [
            "",
            "/etc/hosts",
            "../a.ohlfe",
            "Models/../../a",
            "..\\a",
            "C:\\a.ohlfe",
            "C:a",
            "\\\\host\\share\\a",
            "//host/share/a",
            "nul",
            "NUL.ohlfe",
            "com1.txt",
            "a\0b",
        ] {
            let e = file_beside(dir, name).unwrap_err();
            assert!(e.contains("beside"), "{name}: {e}");
        }
        // A name is quoted shortly and on one line.
        let e = file_beside(dir, &format!("/{}\n", "x".repeat(4000))).unwrap_err();
        assert!(e.len() < 400 && !e.contains('\n'), "{e}");
    }
}
