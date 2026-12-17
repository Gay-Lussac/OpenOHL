// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Grounds triangulated from LiDAR points kept on disk between runs (built
//! 2026-12-17), so that a project opened again does not read its ground
//! points and triangulate them again (two thirds of the opening of a line
//! of 175 million points).
//!
//! A cache, nothing more, as the jumpers' cut lengths are
//! ([`crate::cut_file`]): in the system's cache folder, never in or beside a
//! project; deleting it costs only time. One file per ground, found by the
//! fingerprint of everything it is made from — the blocks of points as
//! stored, the corridor, the classes
//! ([`ohl_pointcloud::Store::digest`]), the cell, the
//! longest side — so a point changed, withheld or added inside it, or
//! another setting, is another ground.
//!
//! A ground taken from it is the one triangulating again gives, the same
//! points and triangles in the same order, or it is not taken:
//!
//! - the file names what made it: the program's version and the kind of
//!   computer;
//! - it ends with a checksum of all of it: damaged or cut off, it is not
//!   read (nothing is said: the ground is made again);
//! - it is written whole beside itself and renamed into place.
//!
//! The folder holds at most [`BYTES_MOST`]: the grounds used last stay.

use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use sha2::{Digest, Sha256};

/// The folder's size at most: some ten lines of a hundred kilometres.
pub const BYTES_MOST: u64 = 3_000_000_000;

/// The environment variable naming another folder, or [`OFF`].
pub const VARIABLE: &str = "OHL_GROUND_FOLDER";

/// Given in place of a folder: none.
pub const OFF: &str = "off";

/// What a file begins with: its kind and the version of its layout.
const MAGIC: &[u8; 8] = b"OHLGRND1";

/// The version of the way from points to triangles: raised with every
/// change of the lowest point per cell or of the triangulation
/// (`ohl_lidar::LowestPerCell`, `ohl_terrain::Terrain::from_xyz`, its
/// library) that may give another point or triangle.
pub const METHOD: u32 = 1;

/// The bytes hashed by one thread at a time.
const PIECE: usize = 8 << 20;

/// The checksum's bytes.
const CHECK: usize = 32;

/// The folder this program uses (none: none).
static IN_USE: OnceLock<Option<PathBuf>> = OnceLock::new();

/// A ground's points (x, y, z) and triangles (indices into them).
pub type Mesh = (Vec<[f64; 3]>, Vec<[u32; 3]>);

/// Has grounds taken from the folder and kept in it from now on: the folder
/// `given`, else the one [`VARIABLE`] names, else `grounds` beside the
/// jumpers' file ([`crate::cut_file::default_path`]); [`OFF`]: none. Once
/// per program: the first one stays.
pub fn begin(given: Option<&Path>) {
    IN_USE.get_or_init(|| {
        let named = given
            .map(Path::to_path_buf)
            .or_else(|| ohl_core::env::var_os(VARIABLE).map(PathBuf::from));
        match named {
            Some(p) if p.as_os_str().is_empty() || p == Path::new(OFF) => None,
            Some(p) => Some(p),
            None => Some(crate::cut_file::default_path()?.with_file_name("grounds")),
        }
    });
}

/// The folder in use ([`begin`]).
pub fn in_use() -> Option<&'static Path> {
    IN_USE.get()?.as_deref()
}

/// The fingerprint of a ground made from `points` (what tells its points
/// from others) with cells of `cell` m and no side above `max_edge` m.
pub fn key(points: &str, cell: f64, max_edge: f64) -> String {
    let mut h = Sha256::new();
    h.update(points.as_bytes());
    h.update(cell.to_bits().to_le_bytes());
    h.update(max_edge.to_bits().to_le_bytes());
    h.update(made_by().as_bytes());
    hex(&h.finalize())
}

/// What made a ground: it is taken only by the same.
fn made_by() -> String {
    format!(
        "{} {METHOD} {} {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::ARCH,
        std::env::consts::OS,
    )
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn path_of(folder: &Path, key: &str) -> PathBuf {
    folder.join(format!("{key}.ground"))
}

/// Keeps the ground of `key` in `folder`, those used longest ago gone where
/// there is no room. What fails (a full or read-only disk) costs only the
/// time to make it again: not said.
pub fn keep(folder: &Path, key: &str, points: &[[f64; 3]], triangles: &[[u32; 3]]) {
    let _ = keep_in(folder, key, points, triangles, BYTES_MOST);
}

/// The hash of `bytes`: that of the hashes of its pieces, made on every
/// core.
fn check(bytes: &[u8]) -> [u8; CHECK] {
    let pieces: Vec<&[u8]> = bytes.chunks(PIECE).collect();
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let per = pieces.len().div_ceil(threads).max(1);
    let mut whole = Sha256::new();
    std::thread::scope(|s| {
        let handles: Vec<_> = pieces
            .chunks(per)
            .map(|part| s.spawn(move || part.iter().map(Sha256::digest).collect::<Vec<_>>()))
            .collect();
        for h in handles {
            for d in h.join().expect("a hashing thread") {
                whole.update(d);
            }
        }
    });
    whole.finalize().into()
}

fn encode(points: &[[f64; 3]], triangles: &[[u32; 3]]) -> Vec<u8> {
    let mut out = Vec::with_capacity(24 + points.len() * 24 + triangles.len() * 12 + CHECK);
    out.extend(MAGIC);
    out.extend((points.len() as u64).to_le_bytes());
    out.extend((triangles.len() as u64).to_le_bytes());
    for v in points.as_flattened() {
        out.extend(v.to_le_bytes());
    }
    for v in triangles.as_flattened() {
        out.extend(v.to_le_bytes());
    }
    let check = check(&out);
    out.extend(check);
    out
}

fn decode(bytes: &[u8]) -> Option<Mesh> {
    let (body, sum) = bytes.split_at_checked(bytes.len().checked_sub(CHECK)?)?;
    let rest = body.strip_prefix(MAGIC)?;
    let (counts, rest) = rest.split_at_checked(16)?;
    let count = |at: usize| {
        let b: [u8; 8] = counts[at..at + 8].try_into().ok()?;
        usize::try_from(u64::from_le_bytes(b)).ok()
    };
    let (n, m) = (count(0)?, count(8)?);
    let (points, triangles) = rest.split_at_checked(n.checked_mul(24)?)?;
    if triangles.len() != m.checked_mul(12)? || check(body) != sum {
        return None;
    }
    let (points, _) = points.as_chunks::<24>();
    let (triangles, _) = triangles.as_chunks::<12>();
    Some((
        points
            .iter()
            .map(|p| {
                let (v, _) = p.as_chunks::<8>();
                [0, 1, 2].map(|k| f64::from_le_bytes(v[k]))
            })
            .collect(),
        triangles
            .iter()
            .map(|t| {
                let (v, _) = t.as_chunks::<4>();
                [0, 1, 2].map(|k| u32::from_le_bytes(v[k]))
            })
            .collect(),
    ))
}

/// The ground of `key` in `folder`; none where there is none, or it is
/// damaged.
pub fn take(folder: &Path, key: &str) -> Option<Mesh> {
    let path = path_of(folder, key);
    let mut file = std::fs::File::open(&path).ok()?;
    let size = file
        .metadata()
        .ok()
        .filter(std::fs::Metadata::is_file)?
        .len();
    // (Nothing larger is one of ours: not read into memory.)
    if size > BYTES_MOST {
        return None;
    }
    let mut bytes = Vec::with_capacity(usize::try_from(size).ok()?);
    file.read_to_end(&mut bytes).ok()?;
    let mesh = decode(&bytes)?;
    // Used now: the last to go.
    let _ = std::fs::File::options()
        .append(true)
        .open(&path)
        .and_then(|f| f.set_modified(std::time::SystemTime::now()));
    Some(mesh)
}

fn keep_in(
    folder: &Path,
    key: &str,
    points: &[[f64; 3]],
    triangles: &[[u32; 3]],
    most: u64,
) -> std::io::Result<()> {
    static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let size = (24 + points.len() * 24 + triangles.len() * 12 + CHECK) as u64;
    if size > most {
        return Ok(());
    }
    std::fs::create_dir_all(folder)?;
    // The others, the one used longest ago first: gone until this one fits.
    let path = path_of(folder, key);
    let mut held: Vec<(std::time::SystemTime, u64, PathBuf)> = std::fs::read_dir(folder)?
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "ground") && e.path() != path)
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            Some((m.modified().ok()?, m.len(), e.path()))
        })
        .collect();
    held.sort();
    let mut total: u64 = held.iter().map(|h| h.1).sum();
    for (_, n, old) in held {
        if total + size <= most {
            break;
        }
        std::fs::remove_file(old)?;
        total -= n;
    }
    let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let beside = path.with_extension(format!("{}-{n}.tmp", std::process::id()));
    std::fs::File::create(&beside)
        .and_then(|mut f| f.write_all(&encode(points, triangles)))
        .and_then(|()| std::fs::rename(&beside, &path))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&beside);
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-ground-file-{name}-{}", std::process::id())),
        )
    }

    fn mesh(n: u32) -> Mesh {
        (
            (0..n)
                .map(|k| {
                    [
                        f64::from(k) / 3.0,
                        -f64::from(k),
                        1.0e6 + f64::from(k) * 0.1,
                    ]
                })
                .collect(),
            (2..n).map(|k| [0, k - 1, k]).collect(),
        )
    }

    /// Read back bit for bit; a file with any byte changed, cut off at any
    /// place or with anything after its end is not read at all.
    #[test]
    fn damaged_grounds_are_not_read() {
        for n in [0, 3, 5] {
            let (points, triangles) = mesh(n);
            let bytes = encode(&points, &triangles);
            assert_eq!(decode(&bytes), Some((points, triangles)));
            for at in 0..bytes.len() {
                assert_eq!(decode(&bytes[..at]), None, "cut off at {at}");
                let mut other = bytes.clone();
                other[at] ^= 4;
                assert_eq!(decode(&other), None, "byte {at}");
            }
            let mut longer = bytes.clone();
            longer.push(0);
            assert_eq!(decode(&longer), None);
        }
        assert_eq!(decode(&[]), None);
    }

    /// Found by its key only; the folder stays within its size, the ground
    /// used longest ago gone first; one larger than the folder is not kept.
    #[test]
    fn the_folder_stays_within_its_size() {
        let dir = folder("size");
        assert_eq!(take(&dir, "a"), None, "no folder yet");
        let (p, t) = mesh(10);
        let one = encode(&p, &t).len() as u64;
        let age = |key: &str, seconds: u64| {
            std::fs::File::options()
                .append(true)
                .open(path_of(&dir, key))
                .and_then(|f| {
                    f.set_modified(
                        std::time::SystemTime::now() - std::time::Duration::from_secs(seconds),
                    )
                })
                .unwrap();
        };
        for (key, old) in [("a", 300), ("b", 200), ("c", 100)] {
            keep_in(&dir, key, &p, &t, 3 * one).unwrap();
            age(key, old);
        }
        // Used again: no longer the oldest.
        assert_eq!(take(&dir, "a"), Some((p.clone(), t.clone())));
        keep_in(&dir, "d", &p, &t, 3 * one).unwrap();
        assert_eq!(take(&dir, "b"), None, "used longest ago");
        for key in ["a", "c", "d"] {
            assert!(take(&dir, key).is_some(), "{key}");
        }
        keep_in(&dir, "e", &p, &t, one - 1).unwrap();
        assert_eq!(take(&dir, "e"), None, "larger than the folder");
        assert_eq!(
            std::fs::read_dir(&dir).unwrap().count(),
            3,
            "nothing left beside them"
        );
    }

    /// Another cell, side or points: another ground.
    #[test]
    fn the_key_tells_grounds_apart() {
        let k = key("ab", 1.0, 50.0);
        assert_eq!(k, key("ab", 1.0, 50.0));
        for other in [
            key("ac", 1.0, 50.0),
            key("ab", 2.0, 50.0),
            key("ab", 1.0, 51.0),
        ] {
            assert_ne!(k, other);
        }
    }
}
