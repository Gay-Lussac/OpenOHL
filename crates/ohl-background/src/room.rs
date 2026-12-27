// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The room left on a disk: an import that would fill it is refused before
//! it starts, and stops by itself when others fill it meanwhile.

use std::path::Path;

/// Left free on the disk at least, bytes (5 GB): a database or a system on
/// the same disk needs room to go on.
pub const RESERVE: u64 = 5_000_000_000;

/// Bytes free for this user on the disk that holds `path` (or its folder,
/// when it is not there yet); `None` where the system is not asked.
pub fn free(path: &Path) -> Option<u64> {
    let there = path.ancestors().find(|p| p.exists());
    let there = there.unwrap_or(Path::new("."));
    of_disk(there)
}

#[cfg(unix)]
#[allow(clippy::unnecessary_cast, clippy::cast_sign_loss)]
fn of_disk(path: &Path) -> Option<u64> {
    // (The types of both numbers differ between systems.)
    let s = rustix::fs::statfs(path).ok()?;
    Some((s.f_bavail as u64).saturating_mul(s.f_bsize as u64))
}

#[cfg(not(unix))]
fn of_disk(_: &Path) -> Option<u64> {
    None
}

/// Whether `bytes` more go on the disk of `path` with [`RESERVE`] left:
/// `Ok` with a word where the room is not known, `Err` where it is too
/// little.
pub fn check(path: &Path, bytes: u64) -> Result<Option<&'static str>, String> {
    let Some(free) = free(path) else {
        return Ok(Some(
            "how much room the disk has is not known on this system: look yourself before Run",
        ));
    };
    if fits(free, bytes) {
        return Ok(None);
    }
    Err(format!(
        "not enough room: about {} needed and {} kept free, the disk of {} has {}. Nothing was \
         written. Take a narrower corridor or coarser pictures, or another disk",
        size(bytes),
        size(RESERVE),
        path.display(),
        size(free)
    ))
}

/// Whether `bytes` fit in `free` with [`RESERVE`] left.
pub fn fits(free: u64, bytes: u64) -> bool {
    free.checked_sub(RESERVE).is_some_and(|room| bytes <= room)
}

/// A size in words: "12.3 MB", "1.25 TB".
pub fn size(bytes: u64) -> String {
    let b = bytes as f64;
    match b {
        b if b >= 1e12 => format!("{:.2} TB", b * 1e-12),
        b if b >= 1e9 => format!("{:.2} GB", b * 1e-9),
        b if b >= 1e6 => format!("{:.1} MB", b * 1e-6),
        b => format!("{:.0} kB", b * 1e-3),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_import_that_does_not_fit_is_refused_before_it_starts() {
        assert!(fits(10_000_000_000, 5_000_000_000));
        assert!(!fits(10_000_000_000, 5_000_000_001));
        assert!(!fits(u64::MAX, u64::MAX));
        let here = std::env::temp_dir();
        // (A file not there yet: its folder's disk.)
        let there = here.join("not-there").join("not-there-either.ohlbg");
        #[cfg(unix)]
        {
            assert!(free(&there).is_some_and(|b| b > 0));
            let e = check(&there, u64::MAX / 2).unwrap_err();
            assert!(e.starts_with("not enough room"), "{e}");
        }
        #[cfg(not(unix))]
        assert!(check(&there, 1).unwrap().is_some());
        assert_eq!(size(1_250_000_000_000), "1.25 TB");
        assert_eq!(size(12_300_000), "12.3 MB");
    }
}
