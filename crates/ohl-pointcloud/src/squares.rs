// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A stored cloud's points by the squares they are stored in (its chunks),
//! read one square at a time on as many threads as wanted: what a ground
//! made in pieces reads.
//!
//! The points of a square come in the order [`Store::visit`] gives them.

use std::collections::BTreeMap;
use std::path::PathBuf;

use ohl_lidar::Corridor;
use rusqlite::OptionalExtension as _;
use sha2::{Digest, Sha256};

use crate::codec::Columns;
use crate::{CloudInfo, Selected, Store, chunk_box};

/// The digest of each block's points kept beside the blocks (2026-12-19):
/// the SHA-256 of its encoded points (`xyz`), what a square's digest
/// ([`SquareReader::digest`]) is made of. Taking a ground piece kept in its
/// folder asks for the digests of all the squares it was made from; worked
/// out, they read every point there again (on a country of 4.8 billion
/// points, 25 s of the 38 s until the ground near a route at the second
/// opening). Kept, a digest is a row read.
///
/// Optional, made with the first digest kept: files without it read as
/// before, and the schema number stays 2. Its triggers forget a block's
/// digest when the block is written, inserted (also by a replacement) or
/// deleted, by any build: they are in the file.
pub const BLOCK_DIGESTS: &str = "CREATE TABLE IF NOT EXISTS pointcloud_digest (
         block INTEGER PRIMARY KEY, sha BLOB NOT NULL);
     CREATE TRIGGER IF NOT EXISTS pointcloud_digest_inserted
         AFTER INSERT ON pointcloud_block
         BEGIN DELETE FROM pointcloud_digest WHERE block = NEW.id; END;
     CREATE TRIGGER IF NOT EXISTS pointcloud_digest_written
         AFTER UPDATE OF id, xyz ON pointcloud_block
         BEGIN DELETE FROM pointcloud_digest WHERE block IN (OLD.id, NEW.id); END;
     CREATE TRIGGER IF NOT EXISTS pointcloud_digest_deleted
         AFTER DELETE ON pointcloud_block
         BEGIN DELETE FROM pointcloud_digest WHERE block = OLD.id; END;";

/// Points by square, found without reading them.
pub trait BySquare: Send + Sync {
    /// The side of a square, m.
    fn side(&self) -> f64;
    /// The squares that may hold a point, in steps of the side from the
    /// origin, in order.
    fn squares(&self) -> Vec<(i64, i64)>;
    /// A reader for one thread.
    fn reader(&self) -> Result<Box<dyn SquareReader + '_>, String>;
}

/// Reads a square.
pub trait SquareReader: Send {
    /// Calls `visit(x, y, z)` for each point of the square.
    fn points(
        &mut self,
        square: (i64, i64),
        visit: &mut dyn FnMut(f64, f64, f64),
    ) -> Result<(), String>;
    /// What tells the points of the square from others: the same, and they
    /// are the same, in the same order. (Without decoding them.)
    fn digest(&mut self, square: (i64, i64)) -> Result<[u8; 32], String>;
}

/// The squares of a stored cloud within an area, of some classes.
pub struct StoredSquares {
    file: PathBuf,
    /// Opened to read it only.
    read_only: bool,
    cloud: CloudInfo,
    area: Corridor,
    blocks: BTreeMap<(i64, i64), Vec<Selected>>,
}

impl StoredSquares {
    /// Those of `cloud` in the project file of `store`, inside `area`, of
    /// `classes`; none for a store in no file.
    ///
    /// Cost: one look over the index of the blocks within the area's
    /// extent.
    pub fn new(
        store: &Store,
        cloud: &CloudInfo,
        area: &Corridor,
        classes: &[u8],
    ) -> Result<Option<Self>, String> {
        let Some(file) = store.conn.path().filter(|p| !p.is_empty()) else {
            return Ok(None);
        };
        let mut wanted = [false; 256];
        for &c in classes {
            wanted[c as usize] = true;
        }
        let (selected, _) = store
            .blocks_in(cloud, Some(area), &wanted)
            .map_err(|e| e.to_string())?;
        let mut blocks: BTreeMap<(i64, i64), Vec<Selected>> = BTreeMap::new();
        for b in selected {
            blocks.entry((b.1, b.2)).or_default().push(b);
        }
        Ok(Some(Self {
            file: file.into(),
            read_only: store.is_read_only(),
            cloud: cloud.clone(),
            area: area.clone(),
            blocks,
        }))
    }
}

impl BySquare for StoredSquares {
    fn side(&self) -> f64 {
        self.cloud.chunk_size
    }

    fn squares(&self) -> Vec<(i64, i64)> {
        self.blocks.keys().copied().collect()
    }

    fn reader(&self) -> Result<Box<dyn SquareReader + '_>, String> {
        Ok(Box::new(Reader {
            of: self,
            store: if self.read_only {
                Store::open_read_only(&self.file)
            } else {
                Store::open(&self.file)
            }
            .map_err(|e| e.to_string())?,
            kept: None,
        }))
    }
}

/// What is said where a block listed is another one, or gone, as its points
/// are read (its height above the listed one would be wrong).
const CHANGED: &str = "the point cloud changed while its points were being read: run again";

/// The SHA-256 of a block's encoded points (`xyz`): its digest.
pub(crate) fn sha(xyz: &[u8]) -> [u8; 32] {
    Sha256::digest(xyz).into()
}

struct Reader<'a> {
    of: &'a StoredSquares,
    store: Store,
    /// Whether the file keeps the blocks' digests ([`BLOCK_DIGESTS`]);
    /// looked at once.
    kept: Option<bool>,
}

impl Reader<'_> {
    fn blocks(&self, square: (i64, i64)) -> &[Selected] {
        self.of.blocks.get(&square).map_or(&[], Vec::as_slice)
    }

    fn xyz(&self, block: &Selected) -> Result<Vec<u8>, String> {
        self.store
            .conn
            .prepare_cached(
                "SELECT xyz FROM pointcloud_block WHERE id = ?1 AND cloud = ?2 AND cx = ?3
                 AND cy = ?4 AND class = ?5 AND count = ?6 AND z0 = ?7",
            )
            .and_then(|mut s| {
                let (id, cx, cy, class, count, z0, _) = block;
                let of = rusqlite::params![id, self.of.cloud.id, cx, cy, class, *count as i64, z0];
                s.query_row(of, |r| r.get(0)).optional()
            })
            .map_err(|e| e.to_string())?
            .ok_or_else(|| CHANGED.to_owned())
    }

    /// The SHA-256 of the encoded points of each of `blocks`: those kept
    /// beside the blocks ([`BLOCK_DIGESTS`]), the others worked out from
    /// their points and kept.
    ///
    /// One worked out is kept only where the block still holds the points
    /// it was worked out from (SQLite compares them as it writes), in a
    /// write of its own that waits at most 0.2 s for another; not kept
    /// (the file being written, or one that cannot be), it is worked out
    /// again the next time.
    ///
    /// Cost: a row read per block kept; a block's points read and hashed
    /// otherwise (some 0.5 GB/s), and read again as they are kept.
    fn shas(&mut self, blocks: &[Selected]) -> Result<Vec<[u8; 32]>, String> {
        let table = *self.kept.get_or_insert_with(|| {
            self.store
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table'
                     AND name = 'pointcloud_digest'",
                    [],
                    |r| r.get::<_, i64>(0),
                )
                .is_ok_and(|n| n == 1)
        });
        let said = |e: rusqlite::Error| e.to_string();
        let mut shas = Vec::with_capacity(blocks.len());
        let mut new = Vec::new();
        for b in blocks {
            let kept = if table {
                self.store
                    .conn
                    .prepare_cached("SELECT sha FROM pointcloud_digest WHERE block = ?1")
                    .and_then(|mut s| s.query_row([b.0], |r| r.get::<_, Vec<u8>>(0)).optional())
                    .map_err(said)?
                    .and_then(|v| <[u8; 32]>::try_from(v).ok())
            } else {
                None
            };
            let sha = match kept {
                Some(s) => s,
                None => {
                    let xyz = self.xyz(b)?;
                    let s = sha(&xyz);
                    new.push((b.0, s, xyz));
                    s
                }
            };
            shas.push(sha);
        }
        self.store.unchanged().map_err(|e| e.to_string())?;
        if !new.is_empty() && !self.store.is_read_only() && self.keep(table, &new).is_ok() {
            self.kept = Some(true);
        }
        Ok(shas)
    }

    /// Keeps the digests `new` (block, SHA-256, the points it is of) of
    /// the blocks that still hold those points.
    fn keep(&mut self, table: bool, new: &[(i64, [u8; 32], Vec<u8>)]) -> rusqlite::Result<()> {
        let conn = &mut self.store.conn;
        conn.busy_timeout(std::time::Duration::from_millis(200))?;
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if !table {
            tx.execute_batch(BLOCK_DIGESTS)?;
        }
        {
            let mut put = tx.prepare_cached(
                "INSERT OR REPLACE INTO pointcloud_digest (block, sha)
                 SELECT ?1, ?2 WHERE (SELECT xyz FROM pointcloud_block WHERE id = ?1) = ?3",
            )?;
            for (id, sha, xyz) in new {
                put.execute(rusqlite::params![id, &sha[..], xyz])?;
            }
        }
        tx.commit()
    }
}

impl SquareReader for Reader<'_> {
    fn points(
        &mut self,
        square: (i64, i64),
        visit: &mut dyn FnMut(f64, f64, f64),
    ) -> Result<(), String> {
        let cloud = &self.of.cloud;
        let units = (cloud.chunk_size / cloud.scale).round() as i64;
        let (lo, hi) = chunk_box(square, cloud.chunk_size);
        let near = self.of.area.local(lo, hi);
        for b in self.blocks(square) {
            let (_, cx, cy, _, n, z0, _) = *b;
            let (x, y, z) = Columns::decode_xyz(&self.xyz(b)?, n)?;
            for i in 0..n {
                // (As [`Store::visit`] has them, to the last bit.)
                let p = [
                    (cx * units + i64::from(x[i])) as f64 * cloud.scale,
                    (cy * units + i64::from(y[i])) as f64 * cloud.scale,
                    (z0 + i64::from(z[i])) as f64 * cloud.scale,
                ];
                if near.contains(p[0], p[1]) {
                    visit(p[0], p[1], p[2]);
                }
            }
        }
        self.store.unchanged().map_err(|e| e.to_string())
    }

    fn digest(&mut self, square: (i64, i64)) -> Result<[u8; 32], String> {
        let cloud = &self.of.cloud;
        let mut h = Sha256::new();
        h.update(cloud.scale.to_bits().to_le_bytes());
        h.update(cloud.chunk_size.to_bits().to_le_bytes());
        for v in [square.0, square.1] {
            h.update(v.to_le_bytes());
        }
        let of = self.of;
        let blocks = of.blocks.get(&square).map_or(&[][..], Vec::as_slice);
        if blocks.is_empty() {
            return Ok(h.finalize().into());
        }
        let (lo, hi) = chunk_box(square, cloud.chunk_size);
        let near = self.of.area.local(lo, hi);
        let (half_width, segments) = near.parts();
        h.update(half_width.to_bits().to_le_bytes());
        for s in segments {
            for v in s.as_flattened() {
                h.update(v.to_bits().to_le_bytes());
            }
        }
        let shas = self.shas(blocks)?;
        for (b, sha) in blocks.iter().zip(shas) {
            for v in [i64::from(b.3), b.4 as i64, b.5] {
                h.update(v.to_le_bytes());
            }
            h.update(sha);
        }
        Ok(h.finalize().into())
    }
}
