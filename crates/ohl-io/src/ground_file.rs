// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The pieces of grounds triangulated from LiDAR points
//! ([`crate::ground_pieces`]) kept on disk between runs (built 2026-12-17),
//! so that a project opened again does not read its ground points and
//! triangulate them again (two thirds of the opening of a line of 175
//! million points).
//!
//! A cache, nothing more, as the jumpers' cut lengths are
//! ([`crate::cut_file`]): in the system's cache folder, never in or beside a
//! project; deleting it costs only time. One file per piece, found by the
//! fingerprint of what it is made from — the points near it as stored, the
//! corridor, the classes
//! ([`ohl_pointcloud::squares::SquareReader::digest`]), the cell, the
//! longest side — so a point changed, withheld or added near it, or another
//! setting, is another piece, and the pieces farther away stay.
//!
//! A piece taken from it is the one triangulating again gives, the same
//! points and triangles in the same order, or it is not taken:
//!
//! - the file names what made it: the program's version and code
//!   ([`crate::cache::code`]: a program built from other code, of the same
//!   version, does not take it) and the kind of computer;
//! - with it is the fingerprint of the points beyond the piece's border
//!   that its triangles at the edge of the data were tested against;
//! - it ends with a checksum of all of it: damaged or cut off, it is not
//!   read (nothing is said: the piece is made again);
//! - it is written whole beside itself and renamed into place.
//!
//! The folder holds at most [`BYTES_MOST`]: the pieces used last stay.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use ohl_terrain::pieces::{Circle, Key, Piece};
use sha2::{Digest, Sha256};

/// The folder's size at most: some two thousand kilometres of line
/// (2026-12-17: 3 GB, some ten lines, when only whole grounds were kept; a
/// country's line was never taken from it again).
pub const BYTES_MOST: u64 = 10_000_000_000;

/// The environment variable naming another folder, or [`OFF`].
pub const VARIABLE: &str = "OHL_GROUND_FOLDER";

/// Given in place of a folder: none.
pub const OFF: &str = "off";

/// What a file begins with: its kind and the version of its layout.
const MAGIC: &[u8; 8] = b"OHLGRND2";

/// The version of the way from points to triangles: raised with every
/// change of the lowest point per cell or of the triangulation
/// (`ohl_lidar::LowestPerCell`, [`ohl_terrain::pieces`], its library) that
/// may give another point or triangle. 2: in pieces, the highest of the
/// ways to join points on one circle (2026-12-17).
pub const METHOD: u32 = 2;

/// The checksum's bytes.
const CHECK: usize = 32;

/// The folder this program uses (none: none).
static IN_USE: OnceLock<Option<PathBuf>> = OnceLock::new();

/// Has grounds taken from the folder and kept in it from now on: the folder
/// `given`, else the one [`VARIABLE`] names, else `grounds` in OpenOHL's
/// cache folder ([`crate::cache::dir`]); [`OFF`]: none. Once per program:
/// the first one stays.
pub fn begin(given: Option<&Path>) {
    crate::cache::code_soon();
    IN_USE.get_or_init(|| {
        let named = given
            .map(Path::to_path_buf)
            .or_else(|| ohl_core::env::var_os(VARIABLE).map(PathBuf::from));
        match named {
            Some(p) if p.as_os_str().is_empty() || p == Path::new(OFF) => None,
            Some(p) => Some(p),
            None => Some(crate::cache::dir()?.join("grounds")),
        }
    });
}

/// The folder in use ([`begin`]).
pub fn in_use() -> Option<&'static Path> {
    IN_USE.get()?.as_deref()
}

/// The name of piece `key` of a ground made from `points` (what tells the
/// points near it from others) with cells of `cell` m and no side above
/// `max_edge` m.
pub fn key(points: &[u8; 32], key: Key, cell: f64, max_edge: f64) -> String {
    let mut h = Sha256::new();
    h.update(points);
    h.update(key.0.to_le_bytes());
    h.update(key.1.to_le_bytes());
    h.update(cell.to_bits().to_le_bytes());
    h.update(max_edge.to_bits().to_le_bytes());
    h.update(made_by().as_bytes());
    ohl_core::text::hex(&h.finalize())
}

/// What made a ground: it is taken only by the same.
fn made_by() -> String {
    format!(
        "{} {} {METHOD} {} {}",
        env!("CARGO_PKG_VERSION"),
        crate::cache::code(),
        std::env::consts::ARCH,
        std::env::consts::OS,
    )
}

fn path_of(folder: &Path, key: &str) -> PathBuf {
    folder.join(format!("{key}.ground"))
}

/// Keeps `piece` as `name` in `folder`, with the fingerprint `far` of the
/// points beyond its border it was tested against. What fails (a full or
/// read-only disk) costs only the time to make it again: not said.
pub fn keep(folder: &Path, name: &str, piece: &Piece, far: &[u8; 32]) {
    let _ = keep_in(folder, name, &encode(piece, far));
}

fn encode(piece: &Piece, far: &[u8; 32]) -> Vec<u8> {
    let (points, triangles, circles) = (piece.points(), piece.triangles(), piece.far());
    let mut out =
        Vec::with_capacity(72 + points.len() * 24 + triangles.len() * 12 + circles.len() * 24 + 32);
    out.extend(MAGIC);
    for n in [points.len(), piece.own(), triangles.len(), circles.len()] {
        out.extend((n as u64).to_le_bytes());
    }
    out.extend(far);
    for v in points.as_flattened() {
        out.extend(v.to_le_bytes());
    }
    for v in triangles.as_flattened() {
        out.extend(v.to_le_bytes());
    }
    for c in circles {
        for v in [c.middle[0], c.middle[1], c.radius] {
            out.extend(v.to_le_bytes());
        }
    }
    let check = Sha256::digest(&out);
    out.extend(check);
    out
}

fn decode(bytes: &[u8], key: Key) -> Option<(Piece, [u8; 32])> {
    let (body, sum) = bytes.split_at_checked(bytes.len().checked_sub(CHECK)?)?;
    let rest = body.strip_prefix(MAGIC)?;
    let (counts, rest) = rest.split_at_checked(32)?;
    let count = |k: usize| {
        let b: [u8; 8] = counts[8 * k..8 * k + 8].try_into().ok()?;
        usize::try_from(u64::from_le_bytes(b)).ok()
    };
    let (n, own, m, c) = (count(0)?, count(1)?, count(2)?, count(3)?);
    let (far, rest) = rest.split_at_checked(32)?;
    let (points, rest) = rest.split_at_checked(n.checked_mul(24)?)?;
    let (triangles, circles) = rest.split_at_checked(m.checked_mul(12)?)?;
    if circles.len() != c.checked_mul(24)? || Sha256::digest(body).as_slice() != sum {
        return None;
    }
    let three = |b: &[u8]| -> Vec<[f64; 3]> {
        let (all, _) = b.as_chunks::<24>();
        all.iter()
            .map(|p| {
                let (v, _) = p.as_chunks::<8>();
                [0, 1, 2].map(|k| f64::from_le_bytes(v[k]))
            })
            .collect()
    };
    let (corners, _) = triangles.as_chunks::<12>();
    let piece = Piece::kept(
        key,
        three(points),
        own,
        corners
            .iter()
            .map(|t| {
                let (v, _) = t.as_chunks::<4>();
                [0, 1, 2].map(|k| u32::from_le_bytes(v[k]))
            })
            .collect(),
        three(circles)
            .into_iter()
            .map(|[x, y, radius]| Circle {
                middle: [x, y],
                radius,
            })
            .collect(),
    )?;
    Some((piece, far.try_into().ok()?))
}

/// The piece `key` kept as `name` in `folder`, and the fingerprint of the
/// points beyond its border it was tested against; none where there is
/// none, or it is damaged.
pub fn take(folder: &Path, name: &str, key: Key) -> Option<(Piece, [u8; 32])> {
    let path = path_of(folder, name);
    let piece = decode(&std::fs::read(&path).ok()?, key)?;
    // Used now: the last to go.
    let _ = std::fs::File::options()
        .append(true)
        .open(&path)
        .and_then(|f| f.set_modified(std::time::SystemTime::now()));
    Some(piece)
}

fn keep_in(folder: &Path, name: &str, bytes: &[u8]) -> std::io::Result<()> {
    crate::cache::write_replacing(&path_of(folder, name), bytes)
}

/// Brings `folder` within [`BYTES_MOST`]: what was used longest ago goes
/// first.
pub fn tidy(folder: &Path) {
    let _ = tidy_to(folder, BYTES_MOST);
}

fn tidy_to(folder: &Path, most: u64) -> std::io::Result<()> {
    let mut held: Vec<(std::time::SystemTime, u64, PathBuf)> = std::fs::read_dir(folder)?
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "ground"))
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            Some((m.modified().ok()?, m.len(), e.path()))
        })
        .collect();
    held.sort();
    trim(held, most)
}

/// `held` (oldest first) removed from the oldest until what is left is
/// within `most` bytes.
fn trim(held: Vec<(std::time::SystemTime, u64, PathBuf)>, most: u64) -> std::io::Result<()> {
    let mut total: u64 = held.iter().map(|h| h.1).sum();
    for (_, n, old) in held {
        if total <= most {
            break;
        }
        // (Gone already: another program tidies too, code review
        // 2026-12-20, M7.)
        match std::fs::remove_file(old) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => total -= n,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ohl_terrain::pieces;

    fn folder(name: &str) -> PathBuf {
        crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-ground-file-{name}-{}", std::process::id())),
        )
    }

    /// A piece with corners beside it and circles leaving it.
    fn piece() -> Piece {
        // Along a bend, as LiDAR is kept: flat triangles at its edges have
        // circles reaching over other parts of it.
        let mut s = 11u64;
        let mut n = move || {
            s = s
                .wrapping_mul(0x5851_F42D_4C95_7F2D)
                .wrapping_add(0x1405_7B7E_F767_814F);
            ((s >> 33) as f64) / f64::from(1u32 << 31)
        };
        let points: Vec<[f64; 3]> = (0..14_000)
            .map(|k| {
                let s = f64::from(k) / 14_000.0 * 4.7;
                let r = 1300.0 + 110.0 * (n() - 0.5);
                let cm = |v: f64| (v * 100.0).round() / 100.0;
                [
                    cm(2_600_000.0 + r * s.cos()),
                    cm(1_200_000.0 + r * s.sin()),
                    cm(500.0 + 20.0 * n()),
                ]
            })
            .collect();
        let all = pieces::of_points(&points, 50.0).unwrap();
        let p = all
            .iter()
            .find(|p| p.own() < p.points().len() && !p.far().is_empty())
            .unwrap();
        Piece::clone(p)
    }

    /// Read back bit for bit; a file with any byte changed, cut off at any
    /// place or with anything after its end is not read at all.
    #[test]
    fn damaged_pieces_are_not_read() {
        let p = piece();
        let bytes = encode(&p, &[7; 32]);
        let (read, far) = decode(&bytes, p.key).unwrap();
        assert_eq!((&read, read.far(), far), (&p, p.far(), [7; 32]));
        for at in 0..bytes.len() {
            assert!(decode(&bytes[..at], p.key).is_none(), "cut off at {at}");
            let mut other = bytes.clone();
            other[at] ^= 4;
            assert!(decode(&other, p.key).is_none(), "byte {at}");
        }
        let mut longer = bytes.clone();
        longer.push(0);
        assert!(decode(&longer, p.key).is_none() && decode(&[], p.key).is_none());
    }

    /// Found by its name only; the folder is brought within its size, the
    /// piece used longest ago gone first.
    #[test]
    fn the_folder_is_brought_within_its_size() {
        let dir = folder("size");
        let p = piece();
        let there = |name: &str| take(&dir, name, p.key).is_some();
        assert!(!there("a"), "no folder yet");
        tidy(&dir);
        let age = |name: &str, seconds: u64| {
            let then = std::time::SystemTime::now() - std::time::Duration::from_secs(seconds);
            std::fs::File::options()
                .append(true)
                .open(path_of(&dir, name))
                .and_then(|f| f.set_modified(then))
                .unwrap();
        };
        for (name, old) in [("a", 300), ("b", 200), ("c", 100), ("d", 50)] {
            keep(&dir, name, &p, &[0; 32]);
            age(name, old);
        }
        let one = encode(&p, &[0; 32]).len() as u64;
        tidy_to(&dir, 4 * one).unwrap();
        // Used again: no longer the oldest.
        assert!(there("a"));
        tidy_to(&dir, 3 * one).unwrap();
        assert!(there("a") && !there("b") && there("c") && there("d"));
        let left = std::fs::read_dir(&dir).unwrap().count();
        assert_eq!(left, 3, "nothing left beside them");
        // One gone meanwhile (another program tidying): the others still
        // go until the folder is within its size (code review 2026-12-20,
        // M7).
        let t = std::time::SystemTime::UNIX_EPOCH;
        let listed = |name: &str| (t, one, path_of(&dir, name));
        trim(
            vec![listed("gone"), listed("a"), listed("c"), listed("d")],
            one,
        )
        .unwrap();
        assert!(!there("a") && !there("c") && there("d"));
    }

    /// Another place, cell, side or points: another piece.
    #[test]
    fn the_name_tells_pieces_apart() {
        let k = key(&[1; 32], (2, 3), 1.0, 50.0);
        assert_eq!(k, key(&[1; 32], (2, 3), 1.0, 50.0));
        for other in [
            key(&[2; 32], (2, 3), 1.0, 50.0),
            key(&[1; 32], (3, 2), 1.0, 50.0),
            key(&[1; 32], (2, 3), 2.0, 50.0),
            key(&[1; 32], (2, 3), 1.0, 51.0),
        ] {
            assert_ne!(k, other);
        }
    }
}
