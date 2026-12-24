// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Overlapping tiles at import** (O41 phase 3, C5): LAS/LAZ files added
//! to a cloud where it already holds points.
//!
//! A file's **footprint** is the rectangle of its header's bounds (the
//! LAS header gives the lowest and highest x and y of its points), its
//! corners moved into the project's coordinate system with the points
//! when the files are converted (the edges straight between them). Before
//! the import the stored points inside the footprints are counted per
//! class ([`crate::Store::overlap`]) and, reading only the files that
//! overlap, the new points already stored exactly
//! ([`crate::Store::tile_duplicates`]). The import then does one of
//! ([`Overlap`]):
//! - **add all** (the default): every point added, the overlap said;
//! - **skip duplicates**: a new point at the same stored coordinates as a
//!   point of its class already in the cloud (stored before, or from an
//!   earlier file of the same import) is not added — the stored one, the
//!   first imported, kept (as [`crate::dedup`] keeps it); duplicates
//!   within one file are added (they are found by [`crate::dedup`]
//!   afterwards);
//! - **replace the area**: the stored points inside the files' footprints
//!   are withheld first ([`crate::edit`]: kept in the project, gone for
//!   every view and check, restorable with the LiDAR editing window's
//!   *restore withheld*), then every new point is added. A point on a
//!   footprint's edge is inside.
//!
//! An import is not an undo step of the project's log (it never was): the
//! points an import withheld are restored by selecting them, not by Undo.

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

use ohl_core::budget::Budget;
use rusqlite::params;

use crate::codec::{self, Columns};
use crate::edit::{self, PointChange, StoredPoint};
use crate::select::{self, Area, Counts, Filter, Of, Op, Selection, Step};
use crate::{CloudInfo, Move, Store, StoreError, err};

/// What an import does where its files overlap the stored points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Overlap {
    /// Every point added (the overlap said).
    #[default]
    AddAll,
    /// A point already stored exactly (coordinates and class) not added.
    SkipDuplicates,
    /// The stored points in the files' footprints withheld first.
    Replace,
}

impl Overlap {
    /// All, in the order offered.
    pub const ALL: [Overlap; 3] = [Overlap::AddAll, Overlap::SkipDuplicates, Overlap::Replace];

    /// In words, as offered.
    pub fn name(self) -> &'static str {
        match self {
            Overlap::AddAll => "add all",
            Overlap::SkipDuplicates => "skip duplicates",
            Overlap::Replace => "replace the area",
        }
    }

    /// As the command line names it: `add`, `skip-duplicates`, `replace`.
    pub fn key(self) -> &'static str {
        match self {
            Overlap::AddAll => "add",
            Overlap::SkipDuplicates => "skip-duplicates",
            Overlap::Replace => "replace",
        }
    }

    /// From its [`Overlap::key`].
    pub fn parse(s: &str) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|o| o.key() == s)
            .ok_or_else(|| format!("overlap \"{s}\": add, skip-duplicates or replace"))
    }
}

/// What an import did where its files overlap.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Overlapped {
    /// New points not added (already stored exactly), per class.
    pub skipped: BTreeMap<u8, u64>,
    /// Stored points withheld (inside the footprints), per class.
    pub withheld: BTreeMap<u8, u64>,
}

/// A file's footprint: the corners of its bounds in plan (project
/// coordinates), in order.
pub type Footprint = Vec<[f64; 2]>;

/// The footprints of `tiles` from their headers, the corners moved by
/// `moved` (the files' points converted on import). A file whose points
/// lie on a line gets a footprint a millimetre wide; a file of no points
/// none (no corners: it covers nothing, 2026-12-18).
///
/// Cost: reading each header (a few ms per file).
pub fn footprints(
    tiles: &[PathBuf],
    moved: Option<Move<'_>>,
) -> Result<Vec<Footprint>, StoreError> {
    tiles
        .iter()
        .map(|t| {
            let info = ohl_lidar::tile_info(t).map_err(|e| err(e.to_string()))?;
            let [lo, hi] = info.bounds;
            if info.points == 0 || lo.iter().chain(&hi).any(|v| !v.is_finite()) {
                return Ok(Vec::new());
            }
            let grow = |a: f64, b: f64| {
                if b - a < 0.002 {
                    (a - 0.001, b + 0.001)
                } else {
                    (a, b)
                }
            };
            let (x0, x1) = grow(lo[0], hi[0]);
            let (y0, y1) = grow(lo[1], hi[1]);
            let mut c = vec![
                [x0, y0, lo[2]],
                [x1, y0, lo[2]],
                [x1, y1, lo[2]],
                [x0, y1, lo[2]],
            ];
            if let Some(m) = moved {
                m(&mut c).map_err(|e| err(format!("{}: {e}", t.display())))?;
            }
            Ok(c.into_iter().map(|p| [p[0], p[1]]).collect())
        })
        .collect()
}

/// The selection of the points inside any of `feet`.
fn inside(feet: &[Footprint]) -> Selection {
    Selection {
        steps: feet
            .iter()
            .filter(|f| !f.is_empty())
            .map(|f| Step {
                op: Op::Add,
                filter: Filter {
                    area: Some(Area {
                        corners: f.clone(),
                        inside: true,
                    }),
                    ..Filter::default()
                },
            })
            .collect(),
        invert: false,
    }
}

/// Stored points listed per band of chunk columns at most.
const BAND: u64 = 1_000_000;

impl Store {
    /// The stored points of `cloud` inside the footprints `feet`, per
    /// class (blocks wholly inside counted from their stored counts).
    ///
    /// Cost: listing the blocks, reading those on the footprints' edges.
    pub fn overlap(&self, cloud: &CloudInfo, feet: &[Footprint]) -> Result<Counts, StoreError> {
        if feet.is_empty() {
            return Ok(Counts::default());
        }
        let (counts, _) = select::evaluate(
            &self.conn,
            cloud,
            &inside(feet),
            &[],
            Of::Points,
            false,
            None,
        )?;
        Ok(counts)
    }

    /// The points of `tiles` (moved by `moved`) already stored exactly in
    /// `cloud` (same coordinates on the cloud's scale, same class), per
    /// class: what *skip duplicates* would not add (points repeated in
    /// the files themselves not counted).
    ///
    /// Cost: reading the files as an import does (~1 min per 10⁸ points)
    /// and decoding the stored blocks they fall in. Memory: one file's
    /// points at a time. Exit clause: `budget`.
    pub fn tile_duplicates(
        &self,
        cloud: &CloudInfo,
        tiles: &[PathBuf],
        moved: Option<Move<'_>>,
        budget: &Budget,
    ) -> Result<BTreeMap<u8, u64>, StoreError> {
        let units = (cloud.chunk_size / cloud.scale).round() as i64;
        let mut out: BTreeMap<u8, u64> = BTreeMap::new();
        let mut stmt = self.conn.prepare(
            "SELECT count, z0, xyz FROM pointcloud_block
             WHERE cloud = ?1 AND cx = ?2 AND cy = ?3 AND class = ?4",
        )?;
        for tile in tiles {
            let (binned, _) = crate::read_tile(cloud, tile, moved, budget)?;
            for ((cx, cy, class), b) in binned {
                let row: Option<(i64, i64, Vec<u8>)> = stmt
                    .query_row(params![cloud.id, cx, cy, class], |r| {
                        Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                    })
                    .map(Some)
                    .or_else(|e| match e {
                        rusqlite::Error::QueryReturnedNoRows => Ok(None),
                        e => Err(e),
                    })?;
                let Some((count, z0, xyz)) = row else {
                    continue;
                };
                let n = codec::block_count(count).map_err(err)?;
                let (x, y, z) = Columns::decode_xyz(&xyz, n).map_err(err)?;
                let stored: HashSet<(i64, i64, i64)> = (0..n)
                    .map(|i| {
                        (
                            cx * units + i64::from(x[i]),
                            cy * units + i64::from(y[i]),
                            z0 + i64::from(z[i]),
                        )
                    })
                    .collect();
                let found = (0..b.x.len())
                    .filter(|&i| stored.contains(&(b.x[i], b.y[i], b.z[i])))
                    .count() as u64;
                if found > 0 {
                    *out.entry(class).or_default() += found;
                }
            }
        }
        Ok(out)
    }

    /// Withholds the stored points of `cloud` inside the footprints `feet`
    /// (*replace the area*): footprint by footprint, in bands of chunk
    /// columns of about 10⁶ points, each band selected and withheld
    /// in a transaction of its own. Returns the points withheld per class.
    ///
    /// Cost: selecting the bands (blocks wholly inside taken whole) and
    /// moving their points into the withheld blocks (~0.6 s per 10⁶
    /// points). Memory: one band's points. Exit clause: `budget`, checked
    /// per band (the bands done stay withheld: said by the error).
    pub fn withhold_footprints(
        &mut self,
        cloud: &CloudInfo,
        feet: &[Footprint],
        budget: &Budget,
    ) -> Result<BTreeMap<u8, u64>, StoreError> {
        let run = budget.start();
        let c = cloud.chunk_size;
        let mut out: BTreeMap<u8, u64> = BTreeMap::new();
        for f in feet.iter().filter(|f| !f.is_empty()) {
            let lo = [0, 1].map(|k| f.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min));
            let hi = [0, 1].map(|k| f.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max));
            let columns: Vec<(i64, u64)> = self
                .conn
                .prepare(
                    "SELECT cx, SUM(count) FROM pointcloud_block WHERE cloud = ?1
                     AND cx BETWEEN ?2 AND ?3 AND cy BETWEEN ?4 AND ?5 GROUP BY cx ORDER BY cx",
                )?
                .query_map(
                    params![
                        cloud.id,
                        (lo[0] / c).floor() as i64,
                        (hi[0] / c).floor() as i64,
                        (lo[1] / c).floor() as i64,
                        (hi[1] / c).floor() as i64
                    ],
                    |r| Ok((r.get(0)?, r.get::<_, i64>(1)?.max(0) as u64)),
                )?
                .collect::<Result<_, _>>()?;
            let mut s = 0;
            while s < columns.len() {
                let mut end = s;
                let mut held = 0;
                while end < columns.len() && (held < BAND || end == s) {
                    held += columns[end].1;
                    end += 1;
                }
                let (x0, x1) = (columns[s].0 as f64 * c, (columns[end - 1].0 + 1) as f64 * c);
                let (y0, y1) = (lo[1] - c, hi[1] + c);
                let mut sel = inside(std::slice::from_ref(f));
                sel.steps.push(Step {
                    op: Op::Intersect,
                    filter: Filter {
                        area: Some(Area {
                            corners: vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
                            inside: true,
                        }),
                        ..Filter::default()
                    },
                });
                let (counts, picked) =
                    select::evaluate(&self.conn, cloud, &sel, &[], Of::Points, true, None)?;
                let changes: Vec<PointChange> = picked
                    .iter()
                    .flat_map(|p| {
                        p.points.iter().rev().map(|(i, sp)| PointChange {
                            from: *sp,
                            from_index: Some(*i),
                            to: StoredPoint {
                                withheld: true,
                                ..*sp
                            },
                            to_index: None,
                        })
                    })
                    .collect();
                if !changes.is_empty() {
                    let tx = crate::writing(&mut self.conn)?;
                    edit::change_points(&tx, cloud, &changes, None)?;
                    tx.commit()?;
                    for (k, n) in counts.per_class {
                        *out.entry(k).or_default() += n;
                    }
                }
                run.check().map_err(|stop| {
                    err(format!(
                        "stopped: {stop} ({} stored points already withheld: restore them \
                         with Edit LiDAR points › restore withheld)",
                        out.values().sum::<u64>()
                    ))
                })?;
                s = end;
            }
        }
        Ok(out)
    }
}
