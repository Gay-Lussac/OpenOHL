// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The manual's pages opened from here, on this computer
//! (`ohl_ui::manual`).

use std::path::Path;
#[cfg(test)]
use std::path::PathBuf;

use ohl_ui::manual::{Section, section};

/// Files and addresses opened (tests: nothing is started).
#[cfg(test)]
pub static OPENED: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// Opens `path` with the system's program for it.
pub fn open(path: &Path) -> Result<(), String> {
    #[cfg(test)]
    {
        OPENED.lock().unwrap().push(path.to_path_buf());
        Ok(())
    }
    #[cfg(not(test))]
    ohl_ui::manual::open(path)
}

/// Opens the manual's `page` at `anchor`.
pub fn open_section((page, anchor): (&str, &str)) -> Result<(), String> {
    match section(page, anchor)? {
        #[cfg(not(test))]
        Section::Address(url) => ohl_ui::manual::open_url(&url),
        #[cfg(test)]
        Section::Address(url) => open(&PathBuf::from(url)),
        Section::File(p) => open(&p),
    }
}
