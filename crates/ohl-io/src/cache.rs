// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the caches kept on disk between runs share
//! ([`crate::cut_file`], [`crate::ground_file`]): their folder, the code
//! that made what they hold, and writing a file whole.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The code of this program ([`code`]).
static CODE: OnceLock<String> = OnceLock::new();

/// The variable naming the code in place of the program's own digest
/// (tests).
pub const CODE_VARIABLE: &str = "OHL_CODE_ID";

/// The code this program is built from (code review 2026-12-20, I2): what
/// a cache holds is taken only by a program of the same code, so that a
/// program built from changed code never takes what older code made,
/// though the version number is the same. The SHA-256 of the program's
/// own file (one build, one digest; nothing at build time), read once,
/// when first asked ([`code_soon`] asks off the window's thread);
/// `OHL_CODE_ID` in the environment names it instead; empty where the
/// file cannot be read (the version alone tells programs apart then).
pub fn code() -> &'static str {
    CODE.get_or_init(|| {
        if let Ok(id) = ohl_core::env::var(CODE_VARIABLE)
            && !id.trim().is_empty()
        {
            return id.trim().to_owned();
        }
        std::env::current_exe()
            .and_then(|exe| digest_of(&exe))
            .unwrap_or_default()
    })
}

/// Works out [`code`] on a thread of its own, once: what reads a cache
/// later finds it done (the window's thread never reads the program's
/// file).
pub fn code_soon() {
    static ASKED: std::sync::Once = std::sync::Once::new();
    ASKED.call_once(|| {
        let _ = std::thread::Builder::new()
            .name("code digest".into())
            .spawn(|| {
                code();
            });
    });
}

/// The SHA-256 of the file at `path`, hexadecimal, read in pieces.
fn digest_of(path: &Path) -> std::io::Result<String> {
    use sha2_hw::Digest as _;
    use std::io::Read as _;
    let mut file = std::fs::File::open(path)?;
    let mut h = sha2_hw::Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(ohl_core::text::hex(h.finalize().as_slice()))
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

    /// The code is the digest of the program's own file: the same when
    /// asked again, that of its bytes.
    #[test]
    fn the_code_is_the_programs_digest() {
        let path = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-cache-code-{}", std::process::id())),
        );
        std::fs::write(&path, b"abc").unwrap();
        let d = digest_of(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(
            d,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        if ohl_core::env::var(CODE_VARIABLE).is_err() {
            let exe = digest_of(&std::env::current_exe().unwrap()).unwrap();
            assert_eq!(code(), exe);
            assert_eq!(code(), exe);
        }
    }
}
