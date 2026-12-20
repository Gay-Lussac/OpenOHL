// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the caches kept on disk between runs share
//! ([`crate::cut_file`], [`crate::ground_file`]): their folder, the code
//! that made what they hold, and writing a file whole.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The code of this program ([`set_code`]).
static CODE: OnceLock<String> = OnceLock::new();

/// Names the code this program is built from (code review 2026-12-20, I2):
/// what a cache holds is taken only by a program of the same code. The
/// applications give their build's (`OHL_CODE_ID`: the git commit, and
/// where files differ from it a fingerprint of the differences), so that
/// a program built from changed code never takes what older code made,
/// though the version number is the same. Once per program: the first
/// stays.
pub fn set_code(id: &str) {
    let _ = CODE.set(id.to_owned());
}

/// The code named ([`set_code`]); empty where none was (the version alone
/// tells programs apart then).
pub fn code() -> &'static str {
    CODE.get().map_or("", String::as_str)
}

/// OpenOHL's folder in the system's cache folder (macOS
/// `~/Library/Caches/OpenOHL`, Linux `$XDG_CACHE_HOME/openohl` or
/// `~/.cache/openohl`, Windows `%LOCALAPPDATA%\OpenOHL\cache`); none where
/// there is no such folder.
pub fn dir() -> Option<PathBuf> {
    let home = std::env::home_dir();
    Some(if cfg!(target_os = "macos") {
        home?.join("Library").join("Caches").join("OpenOHL")
    } else if cfg!(windows) {
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("OpenOHL")
            .join("cache")
    } else {
        std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| home.map(|h| h.join(".cache")))?
            .join("openohl")
    })
}

/// Writes `bytes` to `path` (its folder made where needed) whole: beside
/// it first, then renamed into place, so that a program reading it, or
/// this one stopped while writing, never meets half of it. What was
/// written beside it goes where the rename fails.
pub fn write_replacing(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let beside = path.with_extension(format!("{}-{n}.tmp", std::process::id()));
    std::fs::write(&beside, bytes)
        .and_then(|()| std::fs::rename(&beside, path))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&beside);
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Written whole, replacing what was there, its folder made; nothing
    /// left beside it.
    #[test]
    fn a_file_is_written_whole_in_place() {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-cache-write-{}", std::process::id())),
        );
        let path = dir.join("a").join("b.bin");
        write_replacing(&path, b"one").unwrap();
        write_replacing(&path, b"two").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        let names: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, ["b.bin"]);
    }
}
