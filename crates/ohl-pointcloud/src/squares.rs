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
use sha2::{Digest, Sha256};

use crate::codec::Columns;
use crate::{CloudInfo, Selected, Store, chunk_box};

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
            store: Store::open(&self.file).map_err(|e| e.to_string())?,
        }))
    }
}

struct Reader<'a> {
    of: &'a StoredSquares,
    store: Store,
}

impl Reader<'_> {
    fn blocks(&self, square: (i64, i64)) -> &[Selected] {
        self.of.blocks.get(&square).map_or(&[], Vec::as_slice)
    }

    fn xyz(&self, block: &Selected) -> Result<Vec<u8>, String> {
        self.store
            .conn
            .prepare_cached("SELECT xyz FROM pointcloud_block WHERE id = ?1")
            .and_then(|mut s| s.query_row([block.0], |r| r.get(0)))
            .map_err(|e| e.to_string())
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
        Ok(())
    }

    fn digest(&mut self, square: (i64, i64)) -> Result<[u8; 32], String> {
        let cloud = &self.of.cloud;
        let mut h = Sha256::new();
        h.update(cloud.scale.to_bits().to_le_bytes());
        h.update(cloud.chunk_size.to_bits().to_le_bytes());
        for v in [square.0, square.1] {
            h.update(v.to_le_bytes());
        }
        let blocks = self.blocks(square);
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
        for b in blocks {
            for v in [i64::from(b.3), b.4 as i64, b.5] {
                h.update(v.to_le_bytes());
            }
            h.update(Sha256::digest(self.xyz(b)?));
        }
        Ok(h.finalize().into())
    }
}
