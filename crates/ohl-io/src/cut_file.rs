// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The jumpers' cut lengths kept on disk between runs (decided
//! 2026-12-16), so that a line opened again does not cut its jumpers to
//! their sags again.
//!
//! A cache, nothing more: one file per computer and user, in the system's
//! cache folder ([`default_path`]) — never in or beside a project, so that a
//! project on a read-only or network disk opens as any other and nothing
//! is copied or sent along with it. A length is found by the fingerprint of
//! everything it depends on ([`ohl_line::jumper::CutKey`]), not by its
//! project: a copy of a project, another version of it and the two
//! applications share them. Deleting the file costs only time.
//!
//! A length taken from it is the one cutting the jumper again gives, to the
//! last bit, or it is not taken:
//!
//! - the file names the program's version, the version of the method
//!   ([`ohl_line::jumper::CUT_METHOD`]), the kind of computer and the last
//!   digits of its sines, logarithms and the like (the system's own, which
//!   may differ between computers and after an update of the system);
//!   another one is not read;
//! - it ends with a checksum of all of it: a file damaged or cut off is not
//!   read. Nothing is said: the lengths are worked out again;
//! - it is written whole beside itself and renamed into place: a program
//!   reading it, or stopped while writing, never meets half of it. Two
//!   programs writing at once: the last one's file stays (it has what it
//!   read and its own), the other's new lengths are worked out again.
//!
//! The file holds at most [`ENTRIES_MOST`] lengths of 24 bytes (6 MB), the
//! ones used last first; what is beyond goes.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use ohl_line::jumper::{CUT_METHOD, CutKey, know_cuts, take_cuts};
use ohl_line::reference::StableHash;

/// The lengths the file holds at most: some 30 large networks of 8 000
/// jumpers given by their sag.
pub const ENTRIES_MOST: usize = 250_000;

/// The environment variable naming another file, or [`OFF`].
pub const VARIABLE: &str = "OHL_JUMPER_CUTS_FILE";

/// Given in place of a file: no file.
pub const OFF: &str = "off";

/// What the file begins with: its kind and the version of its layout.
const MAGIC: &[u8; 8] = b"OHLCUTS1";

/// The bytes of one length: its key and itself.
const ENTRY: usize = 24;

/// The checksum's bytes (hexadecimal digits).
const CHECK: usize = 32;

/// The file this program uses (none: none).
static IN_USE: OnceLock<Option<PathBuf>> = OnceLock::new();

/// What made the lengths: they are taken only by the same.
fn made_by() -> String {
    format!(
        "{} {CUT_METHOD} {} {} {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::ARCH,
        std::env::consts::OS,
        functions()
    )
}

/// The fingerprint of what the computer's mathematical functions give at
/// some places: where a last digit differs, so may a cut length's.
fn functions() -> &'static str {
    static FUNCTIONS: OnceLock<String> = OnceLock::new();
    FUNCTIONS.get_or_init(|| {
        let of: [fn(f64) -> f64; 16] = [
            f64::sin,
            f64::cos,
            f64::tan,
            |x| (x / 4.0).asin(),
            |x| (x / 4.0).acos(),
            f64::atan,
            |x| x.atan2(1.7),
            f64::sinh,
            f64::cosh,
            f64::tanh,
            f64::asinh,
            |x| (1.0 + x).acosh(),
            f64::exp,
            f64::ln,
            |x| x.powf(1.3),
            |x| x.hypot(0.7),
        ];
        let mut h = StableHash::default();
        for k in 1..=64_u32 {
            // (From 0.06 to 3.9, none of them round.)
            let x = std::hint::black_box(f64::from(k) * 0.061_803_398_874_989);
            for f in of {
                h.bytes(&f(x).to_bits().to_le_bytes());
            }
        }
        h.hex()
    })
}

/// The file when none is named: `jumper-cuts.bin` in OpenOHL's folder in the
/// system's cache folder (macOS `~/Library/Caches/OpenOHL`, Linux
/// `$XDG_CACHE_HOME/openohl` or `~/.cache/openohl`, Windows
/// `%LOCALAPPDATA%\OpenOHL\cache`); none where there is no such folder.
pub fn default_path() -> Option<PathBuf> {
    let home = std::env::home_dir();
    let dir = if cfg!(target_os = "macos") {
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
    };
    Some(dir.join("jumper-cuts.bin"))
}

/// Has the lengths read from the file (at the first jumper cut, not
/// before) and kept in it ([`save`]) from now on: the file `given`, else
/// the one [`VARIABLE`] names, else the [`default_path`]; [`OFF`]: none.
/// Once per program: the first one stays.
pub fn begin(given: Option<&Path>) {
    let path = IN_USE.get_or_init(|| {
        let named = given
            .map(Path::to_path_buf)
            .or_else(|| ohl_core::env::var_os(VARIABLE).map(PathBuf::from));
        match named {
            Some(p) if p.as_os_str().is_empty() || p == Path::new(OFF) => None,
            Some(p) => Some(p),
            None => default_path(),
        }
    });
    if let Some(path) = path.clone() {
        know_cuts(move || read(&path));
    }
}

/// The file in use ([`begin`]).
pub fn in_use() -> Option<&'static Path> {
    IN_USE.get()?.as_deref()
}

/// Writes the lengths made since the last time into the file in use; nothing
/// where there are none. What fails (a full or read-only disk) costs only
/// the time to make them again: not said.
pub fn save() {
    if let Some(path) = in_use() {
        let _ = write(path);
    }
}

/// The lengths of the file at `path`, the ones used last first; none where
/// it cannot be read, is damaged or was made by another program.
fn read(path: &Path) -> Vec<(CutKey, f64)> {
    let most = head().len() + ENTRIES_MOST * ENTRY + CHECK;
    // (Nothing larger is one of ours: not read into memory.)
    match std::fs::metadata(path) {
        Ok(m) if m.is_file() && m.len() <= most as u64 => {}
        _ => return Vec::new(),
    }
    std::fs::read(path)
        .ok()
        .and_then(|bytes| decode(&bytes))
        .unwrap_or_default()
}

/// What the file begins with: its kind and what made it.
fn head() -> Vec<u8> {
    let mut head = MAGIC.to_vec();
    head.extend(made_by().as_bytes());
    head.push(b'\n');
    head
}

fn check(bytes: &[u8]) -> String {
    let mut h = StableHash::default();
    h.bytes(bytes);
    h.hex()
}

fn encode(cuts: &[(CutKey, f64)]) -> Vec<u8> {
    let mut out = head();
    out.reserve(cuts.len() * ENTRY + CHECK);
    for ([a, b], length) in cuts {
        for word in [*a, *b, length.to_bits()] {
            out.extend(word.to_le_bytes());
        }
    }
    let check = check(&out);
    out.extend(check.as_bytes());
    out
}

fn decode(bytes: &[u8]) -> Option<Vec<(CutKey, f64)>> {
    let (body, sum) = bytes.split_at_checked(bytes.len().checked_sub(CHECK)?)?;
    let entries = body.strip_prefix(head().as_slice())?;
    let (entries, rest) = entries.as_chunks::<ENTRY>();
    if !rest.is_empty() || check(body).as_bytes() != sum {
        return None;
    }
    let entry = |e: &[u8; ENTRY]| {
        let (words, _) = e.as_chunks::<8>();
        let [a, b, length] = [0, 1, 2].map(|k| u64::from_le_bytes(words[k]));
        ([a, b], f64::from_bits(length))
    };
    Some(entries.iter().map(entry).collect())
}

/// Writes the lengths made since the last time into the file at `path`, with
/// those it holds; whether it was written. Also where lengths found in its
/// older half were used, so that those in use do not go.
fn write(path: &Path) -> std::io::Result<bool> {
    let taken = take_cuts();
    if taken.made.is_empty() && taken.found.is_empty() {
        return Ok(false);
    }
    let held = read(path);
    let old: std::collections::HashSet<CutKey> = held
        .iter()
        .skip(ENTRIES_MOST / 2)
        .map(|(key, _)| *key)
        .collect();
    if taken.made.is_empty() && !taken.found.iter().any(|(key, _)| old.contains(key)) {
        return Ok(false);
    }
    write_all(path, taken.made.into_iter().chain(taken.found).chain(held))?;
    Ok(true)
}

/// Writes `cuts` to `path`, the first of each key, at most [`ENTRIES_MOST`].
fn write_all(path: &Path, cuts: impl Iterator<Item = (CutKey, f64)>) -> std::io::Result<()> {
    static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut seen = std::collections::HashSet::new();
    let cuts: Vec<(CutKey, f64)> = cuts
        .filter(|(key, _)| seen.insert(*key))
        .take(ENTRIES_MOST)
        .collect();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let beside = path.with_extension(format!("{}-{n}.tmp", std::process::id()));
    std::fs::write(&beside, encode(&cuts))
        .and_then(|()| std::fs::rename(&beside, path))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&beside);
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-cut-file-{name}-{}", std::process::id())),
        );
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn cuts(n: u64) -> Vec<(CutKey, f64)> {
        (0..n)
            .map(|k| {
                (
                    [k, k.wrapping_mul(0x9e37_79b9_7f4a_7c15)],
                    1.0 + k as f64 / 3.0,
                )
            })
            .collect()
    }

    /// Read back bit for bit; a file with any byte changed, cut off at any
    /// place or with anything after its end is not read at all.
    #[test]
    fn damaged_files_are_not_read() {
        for n in [0, 1, 4] {
            let bytes = encode(&cuts(n));
            assert_eq!(decode(&bytes), Some(cuts(n)));
            for at in 0..bytes.len() {
                assert_eq!(decode(&bytes[..at]), None, "cut off at {at}");
                for bit in 0..8 {
                    let mut other = bytes.clone();
                    other[at] ^= 1 << bit;
                    assert_eq!(decode(&other), None, "byte {at}, bit {bit}");
                }
            }
            let mut longer = bytes.clone();
            longer.extend([0; ENTRY]);
            assert_eq!(decode(&longer), None);
            assert_eq!(decode(&[bytes.clone(), bytes].concat()), None);
        }
        assert_eq!(decode(&[]), None);
    }

    /// Sound, but of another program's version, method or computer: not
    /// read.
    #[test]
    fn files_of_others_are_not_read() {
        let sound = encode(&cuts(3));
        let made = made_by();
        for other in [
            made.replace(env!("CARGO_PKG_VERSION"), "0.0.0"),
            made.replace(&format!(" {CUT_METHOD} "), " 0 "),
            made.replace(std::env::consts::ARCH, "another"),
            made.replace(std::env::consts::OS, "another"),
        ] {
            assert_ne!(other, made);
            let body = &sound[..sound.len() - CHECK];
            let mut bytes = MAGIC.to_vec();
            bytes.extend(other.as_bytes());
            bytes.extend(&body[MAGIC.len() + made.len()..]);
            let sum = check(&bytes);
            bytes.extend(sum.as_bytes());
            assert_eq!(decode(&bytes), None, "{other}");
        }
    }

    /// At most so many lengths, the first of each key, and a file larger
    /// than that is not read.
    #[test]
    fn the_file_stays_within_its_size() {
        let path = folder("size").join("cuts.bin");
        let many = cuts(ENTRIES_MOST as u64 + 1_000);
        let newer = [(many[5].0, 99.0)];
        write_all(&path, newer.iter().chain(&many).copied()).unwrap();
        let held = read(&path);
        assert_eq!(held.len(), ENTRIES_MOST);
        assert_eq!(held[0], newer[0]);
        assert_eq!(held[1..6], many[..5]);
        assert_eq!(held[6], many[6]);
        let size = std::fs::metadata(&path).unwrap().len();
        assert!(size < 6_100_000, "{size}");
        let mut bytes = std::fs::read(&path).unwrap();
        bytes.extend([0; ENTRY]);
        std::fs::write(&path, bytes).unwrap();
        assert!(read(&path).is_empty());
        // No file, a folder: nothing.
        assert!(read(&path.with_extension("none")).is_empty());
        assert!(read(path.parent().unwrap()).is_empty());
    }

    /// Programs writing and reading at once: whoever reads finds one of
    /// the files written, whole.
    #[test]
    fn writers_at_once_leave_a_whole_file() {
        let path = folder("at-once").join("cuts.bin");
        write_all(&path, cuts(500).into_iter()).unwrap();
        std::thread::scope(|scope| {
            for writer in 1..=4_u64 {
                let path = &path;
                scope.spawn(move || {
                    for _ in 0..50 {
                        // (Windows may refuse to replace a file being read:
                        // then the one before stays.)
                        let _ = write_all(path, cuts(500 + writer).into_iter());
                    }
                });
            }
            for _ in 0..200 {
                let held = read(&path);
                if cfg!(windows) && held.is_empty() {
                    continue;
                }
                assert!((500..=504).contains(&held.len()), "{}", held.len());
                assert_eq!(held, cuts(held.len() as u64));
            }
        });
        let left = std::fs::read_dir(path.parent().unwrap()).unwrap().count();
        assert_eq!(left, 1, "nothing left beside it");
    }
}
