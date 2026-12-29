// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Where a cloud has no points along a line ([`ohl_terrain::scan`],
//! 2026-12-26): looked for with few points first (the coarsest level of
//! detail, the shallow nodes of a COPC file), and with more only around the
//! places these leave empty, up to every point there: a gap told is one of
//! the whole cloud.
//!
//! A project's cloud is gone through in squares of 2 km, one held at a
//! time: the memory does not grow with the line. The points of the classes
//! `noise` do not count (nothing was measured where only they are), nor do
//! withheld ones.

use std::collections::{BTreeSet, HashSet};

use ohl_core::budget::{Budget, Run};
use ohl_lidar::Corridor;
use ohl_terrain::scan::{AROUND, BEYOND, Gaps, Key, Scanned, TILE, tile_at, tile_box};
use rusqlite::params;

use crate::{
    CloudInfo, LOD_LEVELS, Read, Selected, Stats, Store, StoreError, chunk_box, codec, count_at,
};

type P2 = [f64; 2];

/// The tiles of a side of a square gone through at a time.
const TILES: i64 = 32;

/// The side of such a square, m.
const SIDE: f64 = TILE * TILES as f64;

/// The points of a cloud's coarse nodes lie at most this far apart, m, in
/// the first look at a COPC file.
const COARSE: f64 = 1.0;

/// The squares gone through at most: an area of 1 100 km by 1 000 km, a
/// few MB. A corridor reaching further is one of a typing error.
const SQUARES: usize = 1 << 18;

/// The tiles with a gap told at most: 4 300 km² along the line without a
/// point, about 300 MB.
const GAPS: usize = 1 << 20;

/// The points of a stored cloud decoded at a time (a few MB): the look
/// needs none of them again.
const POINTS: usize = 100_000;

/// What is looked at: a corridor a little wider than the one asked for, and
/// the one its points are read in.
pub(crate) struct Look {
    /// How far beside the line, m, as asked for.
    beside: f64,
    /// At most this many squares, and tiles with a gap ([`SQUARES`],
    /// [`GAPS`]).
    pub(crate) most: [usize; 2],
    looked: Corridor,
    pub(crate) read: Corridor,
}

impl Look {
    /// Everything within `area`.
    pub(crate) fn at(area: &Corridor) -> Self {
        let wider = |by: f64| {
            let (half, segments) = area.parts();
            let lines: Vec<Vec<P2>> = segments.map(Vec::from).collect();
            Corridor::new(&lines, half + by)
        };
        Self {
            beside: area.parts().0,
            most: [SQUARES, GAPS],
            looked: wider(BEYOND),
            read: wider(BEYOND + AROUND),
        }
    }

    /// The squares it reaches. Counted at every place before they are
    /// listed, and refused with the size above [`SQUARES`] (2026-12-29: a
    /// wire strung with 1 N asked for thousands of millions of them, 90 GB).
    ///
    /// Cost: a few squares per km of line of an ordinary corridor; at most
    /// [`SQUARES`] held.
    pub(crate) fn squares(&self, run: &Run<'_>) -> Result<BTreeSet<Key>, String> {
        let (half, segments) = self.looked.parts();
        let near = half + SIDE / 4.0;
        let mut out = BTreeSet::new();
        let stopped = |stop| format!("stopped: {stop}");
        for [a, b] in segments {
            if ![a, b].iter().flatten().all(|v| v.is_finite()) {
                continue;
            }
            // Every place of it lies within a quarter of a side of one of
            // these.
            let steps = ((b[0] - a[0]).hypot(b[1] - a[1]) / (SIDE / 2.0)).ceil();
            let mut k = 0.0;
            while k <= steps {
                let t = if steps > 0.0 { k / steps } else { 0.0 };
                let p = [0, 1].map(|i| a[i] + (b[i] - a[i]) * t);
                let at = |i: usize, by: f64| ((p[i] + by) / SIDE).floor() as i64;
                let (x, y) = (at(0, -near)..=at(0, near), at(1, -near)..=at(1, near));
                let side = |r: &std::ops::RangeInclusive<i64>| *r.end() as f64 - *r.start() as f64;
                if (side(&x) + 1.0) * (side(&y) + 1.0) > self.most[0] as f64 {
                    return Err(self.too_far());
                }
                for x in x {
                    run.check().map_err(stopped)?;
                    out.extend(y.clone().map(|y| (x, y)));
                }
                if out.len() > self.most[0] {
                    return Err(self.too_far());
                }
                k += 1.0;
            }
        }
        Ok(out)
    }

    /// Why a corridor that reaches too many squares is not looked at.
    fn too_far(&self) -> String {
        let n = self.looked.parts().1.count();
        format!(
            "places without LiDAR points not looked for: the check looks {:.1} km beside the \
             line's {n} span(s), an area of more than {:.0} km² (the most searched). Look at the \
             distance asked for and at how far the wires hang and swing (their tension)",
            self.beside / 1e3,
            self.most[0] as f64 * (SIDE / 1e3).powi(2)
        )
    }

    /// Stops where `gaps` are too many to be held.
    fn within(&self, gaps: &Gaps) -> Result<(), String> {
        if gaps.len() <= self.most[1] {
            return Ok(());
        }
        Err(format!(
            "more than {:.0} km² beside the line without LiDAR points, looking {:.0} m beside it: \
             look at whether the point cloud lies along this line (its coordinate system), and at \
             the distance asked for",
            self.most[1] as f64 * (TILE / 1e3).powi(2),
            self.beside
        ))
    }

    /// The tiles of a square that are looked at.
    fn tiles(&self, square: Key) -> Vec<Key> {
        let from = |k: i64| k * TILES..(k + 1) * TILES;
        from(square.0)
            .flat_map(|i| from(square.1).map(move |j| (i, j)))
            .filter(|&key| {
                let (lo, hi) = tile_box(key);
                self.looked.touches(lo, hi)
            })
            .collect()
    }

    /// The gaps of `scanned` in the tiles `keys`, added to `gaps`; the
    /// tiles with some.
    fn gaps(&self, scanned: &Scanned, keys: &[Key], gaps: &mut Gaps) -> Vec<Key> {
        scanned.gaps(
            keys.iter().copied(),
            |key| {
                let (lo, hi) = tile_box(key);
                let near = self.looked.local(lo, hi);
                Box::new(move |p| near.contains(p[0], p[1]))
            },
            gaps,
        )
    }

    /// The gaps of points of every place read, `scanned`.
    pub(crate) fn all(&self, scanned: &Scanned, run: &Run<'_>) -> Result<Gaps, String> {
        let mut gaps = Gaps::default();
        for square in self.squares(run)? {
            run.check().map_err(|stop| format!("stopped: {stop}"))?;
            self.gaps(scanned, &self.tiles(square), &mut gaps);
            self.within(&gaps)?;
        }
        Ok(gaps)
    }
}

/// Whether the box `lo`–`hi` comes as near to one of the `tiles` as a gap
/// in it can reach.
fn near_one(tiles: &HashSet<Key>, lo: P2, hi: P2) -> bool {
    let (from, to) = (
        tile_at(lo.map(|v| v - AROUND)),
        tile_at(hi.map(|v| v + AROUND)),
    );
    if (to.0 - from.0).saturating_mul(to.1 - from.1) > tiles.len() as i64 {
        return tiles
            .iter()
            .any(|k| (from.0..=to.0).contains(&k.0) && (from.1..=to.1).contains(&k.1));
    }
    (from.0..=to.0).any(|i| (from.1..=to.1).any(|j| tiles.contains(&(i, j))))
}

/// Which classes count.
fn counted(noise: &[u8]) -> [bool; 256] {
    let mut counts = [true; 256];
    for &c in noise {
        counts[c as usize] = false;
    }
    counts
}

impl Store {
    /// The blocks of `cloud` in the box `lo`–`hi` that `take` takes, with
    /// how many points their level `level` has (none stored: read whole).
    fn blocks_at(
        &self,
        cloud: &CloudInfo,
        (lo, hi): (P2, P2),
        level: u8,
        take: impl Fn(i64, i64, u8) -> bool,
    ) -> Result<Vec<(Selected, Read)>, StoreError> {
        let c = cloud.chunk_size;
        let k = |v: f64| (v / c).floor() as i64;
        let mut stmt = self.conn.prepare_cached(
            "SELECT b.id, b.cy, b.class, b.count, b.z0, l.count
             FROM pointcloud_block b LEFT JOIN pointcloud_lod l ON l.block = b.id AND l.level = ?5
             WHERE b.cloud = ?1 AND b.cx = ?2 AND b.cy BETWEEN ?3 AND ?4",
        )?;
        let mut out = Vec::new();
        for cx in k(lo[0])..=k(hi[0]) {
            let rows = stmt.query_map(params![cloud.id, cx, k(lo[1]), k(hi[1]), level], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)? as u8,
                    count_at(r, 3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, Option<i64>>(5)?,
                ))
            })?;
            for row in rows {
                let (id, cy, class, count, z0, stored) = row?;
                if !take(cx, cy, class) {
                    continue;
                }
                let read = match stored {
                    Some(n) => Read::Stored(level, codec::block_count(n).map_err(StoreError)?),
                    None => Read::Whole,
                };
                out.push(((id, cx, cy, class, count, z0, None), read));
            }
        }
        Ok(out)
    }

    /// [`crate::PointSource::gaps`] of a stored cloud.
    ///
    /// Cost: a sixty-fourth of the points along the line, and all of them
    /// around the places they leave empty; [`POINTS`] and, of a square,
    /// 128 bytes per tile of 64 m held at a time.
    pub(crate) fn gaps(
        &self,
        cloud: &CloudInfo,
        area: &Corridor,
        noise: &[u8],
        budget: &Budget,
    ) -> Result<Gaps, String> {
        let _one = crate::importing::one_state(&self.conn).map_err(|e| e.to_string())?;
        let run = budget.start();
        let look = Look::at(area);
        let counts = counted(noise);
        let mut gaps = Gaps::default();
        for square in look.squares(&run)? {
            run.check().map_err(|stop| format!("stopped: {stop}"))?;
            look.within(&gaps)?;
            let tiles = look.tiles(square);
            if tiles.is_empty() {
                continue;
            }
            let lo = [square.0, square.1].map(|k| k as f64 * SIDE - AROUND);
            let bounds = (lo, lo.map(|v| v + SIDE + 2.0 * AROUND));
            let near = look.read.local(bounds.0, bounds.1);
            let mut scanned = Scanned::default();
            // The tiles to look closer at (none: the first look), and the
            // blocks every point of which was read.
            let mut closer: Option<HashSet<Key>> = None;
            let mut whole: HashSet<i64> = HashSet::new();
            for level in [LOD_LEVELS, 1, 0] {
                let blocks: Vec<(Selected, Read)> = self
                    .blocks_at(cloud, bounds, level, |cx, cy, class| {
                        let (lo, hi) = chunk_box((cx, cy), cloud.chunk_size);
                        counts[class as usize]
                            && match &closer {
                                Some(tiles) => near_one(tiles, lo, hi),
                                None => near.touches(lo, hi),
                            }
                    })
                    .map_err(|e| e.to_string())?
                    .into_iter()
                    .filter(|(block, read)| match read {
                        Read::Whole => whole.insert(block.0),
                        _ => !whole.contains(&block.0),
                    })
                    .collect();
                let mut left = blocks.as_slice();
                while !left.is_empty() {
                    let mut points = 0;
                    let most = left.iter().take_while(|(block, read)| {
                        let before = points;
                        points += read.decoded(block.4);
                        before < POINTS
                    });
                    let (now, next) = left.split_at(most.count());
                    left = next;
                    self.decode_levels(
                        cloud,
                        now,
                        &run,
                        &mut Stats::default(),
                        None,
                        None,
                        &mut |p, _, _| {
                            scanned.add(p[0], p[1]);
                            true
                        },
                    )
                    .map_err(|e| e.to_string())?;
                }
                let mut found = Gaps::default();
                let at = look.gaps(&scanned, &tiles, &mut found);
                if at.is_empty() {
                    break;
                }
                if level == 0 {
                    gaps.merge(found);
                } else {
                    closer = Some(at.into_iter().collect());
                }
            }
        }
        look.within(&gaps)?;
        Ok(gaps)
    }
}

impl crate::copc::CopcSource {
    /// [`crate::PointSource::gaps`] of a COPC file.
    ///
    /// Cost: the nodes along the line down to points a metre apart, and
    /// the deeper ones around the places they leave empty; 128 bytes per
    /// tile of 64 m along the line held.
    pub(crate) fn gaps_along(
        &self,
        area: &Corridor,
        noise: &[u8],
        budget: &Budget,
    ) -> Result<Gaps, String> {
        let run = budget.start();
        let look = Look::at(area);
        let counts = counted(noise);
        let coarse = (0..=self.file.depth())
            .find(|d| self.file.spacing(*d) <= COARSE)
            .unwrap_or(i32::MAX);
        let mut scanned = Scanned::default();
        let mut closer: Option<HashSet<Key>> = None;
        let mut gaps = Gaps::default();
        for deep in [false, true] {
            let ids: Vec<usize> = (0..self.file.nodes.len())
                .filter(|&i| {
                    let key = &self.file.nodes[i].key;
                    let [lo, hi] = self.file.node_bounds(key).map(|p| [p[0], p[1]]);
                    (key.depth > coarse) == deep
                        && match &closer {
                            Some(tiles) => near_one(tiles, lo, hi),
                            None => look.read.touches(lo, hi),
                        }
                })
                .collect();
            self.file
                .decode(&ids, &run, &mut Stats::default(), &mut |p| {
                    let take = counts[p.class as usize];
                    if take {
                        scanned.add(p.x, p.y);
                    }
                    take
                })?;
            gaps = look.all(&scanned, &run)?;
            if gaps.is_empty() {
                break;
            }
            closer = Some(gaps.keys().collect());
        }
        Ok(gaps)
    }
}
