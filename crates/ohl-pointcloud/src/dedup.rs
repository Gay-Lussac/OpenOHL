// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Duplicate points** of a stored cloud (O41 phase 3, C1; decided
//! 2026-12-08: "duplicates within 5 mm, the first imported kept,
//! same-place points of another class reported only").
//!
//! Three kinds, each decided from the points' stored integer coordinates
//! (the cloud's scale, 1 mm by default) and stored class:
//! - **Exact**: points of the same class at the same stored coordinates.
//!   Of each such place one point is kept — the one first in its block,
//!   which is the first imported ([`crate::codec::Columns::sort`] keeps
//!   points of the same plan position in the order they were imported;
//!   blocks written before that rule keep an order fixed but not the
//!   import's: there the first in the block is kept all the same) — and
//!   the others are the *copies* an action may withhold ([`Picked`]).
//! - **Same place, another class**: points at the same stored coordinates
//!   as a point of another class. Reported only: which class is right is
//!   not for a rule to decide.
//! - **Near**: points of the same class within the tolerance (5 mm,
//!   [`NEAR`]; in 3D) of another, not at the same place. Reported only:
//!   overlapping flight strips are real data.
//!
//! Each point is counted once per kind, in its class: an exact copy is
//! counted as a copy (its kept point not), a point at a place shared with
//! another class counts there whatever its class, a point near another
//! counts as near however many it is near.
//!
//! **Over the whole cloud, chunk by chunk.** The points of one chunk (all
//! its classes' blocks) are decoded together, given a cell of the plan
//! (side the tolerance + 1 unit: two points within the tolerance lie in
//! the same or neighbouring cells) and sorted by cell, height, position,
//! class and index; points at the same place are then next to each
//! other, and near points are found by comparing each cell with itself
//! and its neighbours within the tolerance in height. Points within the
//! tolerance of a chunk's edge are also kept aside (about 4 × tolerance /
//! chunk size of them: 0.03 % for 5 mm in 64 m chunks) and compared with
//! those of the neighbouring chunks at the end, so a pair across a chunk
//! border is found as one inside a chunk is. Chunks are decided in
//! parallel, in batches of about 10⁶ points; the result is the same
//! every time (merged in chunk order).
//!
//! Withheld points ([`crate::edit`]) are not looked at: they are already
//! gone for every view and check.

use std::collections::BTreeMap;
use std::sync::atomic::Ordering;

use rusqlite::{Connection, params};

use crate::codec::{self, Columns};
use crate::edit::{StoredPoint, Watch, cloud_named};
use crate::select::Picked;
use crate::{CloudInfo, StoreError, err};

/// The tolerance of *near* duplicates, m (decided 2026-12-08: 5 mm).
pub const NEAR: f64 = 0.005;

/// Examples kept per kind and class (to look at by hand).
pub const EXAMPLES: usize = 10;

/// Points read in one batch before their chunks are decided in parallel
/// (a chunk is never split: one larger than this is a batch of its own).
const BATCH: u64 = 1_000_000;

/// A kind of duplicate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// Same class, same stored coordinates: the copies may be withheld.
    Exact,
    /// Same stored coordinates as a point of another class (reported
    /// only).
    OtherClass,
    /// Same class within the tolerance, not at the same place (reported
    /// only).
    Near,
}

impl Kind {
    /// The kind in words.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Exact => "exact duplicates",
            Kind::OtherClass => "same place, another class",
            Kind::Near => "near (same class)",
        }
    }
}

/// A pair to look at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Example {
    /// Its kind.
    pub kind: Kind,
    /// The first point (exact: the one kept), as stored.
    pub a: StoredPoint,
    /// The other (exact: a copy withheld by the action), as stored.
    pub b: StoredPoint,
}

impl Example {
    /// The distance between its points, m.
    pub fn distance(&self, cloud: &CloudInfo) -> f64 {
        let d2: i64 = (0..3).map(|k| (self.a.xyz[k] - self.b.xyz[k]).pow(2)).sum();
        (d2 as f64).sqrt() * cloud.scale
    }
}

/// What a search found.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    /// Exact copies per class (one point of each place not counted: the
    /// one kept).
    pub exact: BTreeMap<u8, u64>,
    /// Places holding exact copies (the points kept).
    pub exact_places: u64,
    /// Points at the same place as a point of another class, per class.
    pub other_class: BTreeMap<u8, u64>,
    /// Points within the tolerance of another of their class (not at the
    /// same place), per class.
    pub near: BTreeMap<u8, u64>,
    /// Pairs to look at: up to [`EXAMPLES`] per kind and class, in chunk
    /// order.
    pub examples: Vec<Example>,
    /// Points looked at (the cloud's, withheld ones not).
    pub points: u64,
    /// Chunks looked at.
    pub chunks: usize,
    /// Points within the tolerance of a chunk's edge, compared across it.
    pub border: u64,
    /// The tolerance of *near*, m.
    pub tolerance: f64,
}

impl Report {
    /// The points of a kind, all classes.
    pub fn total(&self, kind: Kind) -> u64 {
        self.of(kind).values().sum()
    }

    /// The points of a kind per class.
    pub fn of(&self, kind: Kind) -> &BTreeMap<u8, u64> {
        match kind {
            Kind::Exact => &self.exact,
            Kind::OtherClass => &self.other_class,
            Kind::Near => &self.near,
        }
    }

    fn of_mut(&mut self, kind: Kind) -> &mut BTreeMap<u8, u64> {
        match kind {
            Kind::Exact => &mut self.exact,
            Kind::OtherClass => &mut self.other_class,
            Kind::Near => &mut self.near,
        }
    }

    /// Keeps `e` when its kind and class have fewer than [`EXAMPLES`].
    fn example(&mut self, e: Example) {
        let n = self
            .examples
            .iter()
            .filter(|x| x.kind == e.kind && x.a.class == e.a.class)
            .count();
        if n < EXAMPLES {
            self.examples.push(e);
        }
    }

    /// `other`'s counts and examples added (chunk order kept).
    fn add(&mut self, other: Report) {
        for kind in [Kind::Exact, Kind::OtherClass, Kind::Near] {
            for (c, n) in other.of(kind) {
                *self.of_mut(kind).entry(*c).or_default() += n;
            }
        }
        self.exact_places += other.exact_places;
        self.points += other.points;
        self.chunks += other.chunks;
        self.border += other.border;
        for e in other.examples {
            self.example(e);
        }
    }
}

/// A point being compared: its plan cell, absolute integer coordinates,
/// class, and where it is kept (`slot`: its block in its chunk and index
/// there, or its place among the points of the chunks' edges).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Entry {
    gx: i64,
    gy: i64,
    z: i64,
    x: i64,
    y: i64,
    class: u8,
    slot: u64,
}

impl Entry {
    fn same_place(&self, o: &Entry) -> bool {
        self.x == o.x && self.y == o.y && self.z == o.z
    }
}

/// The tolerance in scale units: the plan window `t` and the squared
/// distance `t2` (whole units: exact integer comparisons).
#[derive(Debug, Clone, Copy)]
struct Tol {
    t: i64,
    t2: i64,
}

impl Tol {
    fn of(tolerance: f64, scale: f64) -> Self {
        let r = tolerance.max(0.0) / scale;
        Self {
            t: (r + 1e-9).floor() as i64,
            t2: (r * r + 1e-9).floor() as i64,
        }
    }

    /// The side of a plan cell: two points within the tolerance lie in
    /// the same or neighbouring cells.
    fn cell(self) -> i64 {
        self.t + 1
    }

    fn near(self, a: &Entry, b: &Entry) -> bool {
        let (dx, dy, dz) = (a.x - b.x, a.y - b.y, a.z - b.z);
        a.class == b.class && !a.same_place(b) && dx * dx + dy * dy + dz * dz <= self.t2
    }
}

/// Calls `pair(i, j)` (i before j) for every pair of `e` (sorted) within
/// the tolerance, of one class, not at the same place.
fn near_pairs(e: &[Entry], tol: Tol, mut pair: impl FnMut(usize, usize)) {
    // The cells: (gx, gy, first, end).
    let mut cells: Vec<(i64, i64, usize, usize)> = Vec::new();
    for (i, p) in e.iter().enumerate() {
        match cells.last_mut() {
            Some(c) if c.0 == p.gx && c.1 == p.gy => c.3 = i + 1,
            _ => cells.push((p.gx, p.gy, i, i + 1)),
        }
    }
    let find = |gx: i64, gy: i64| {
        cells
            .binary_search_by(|c| (c.0, c.1).cmp(&(gx, gy)))
            .ok()
            .map(|k| (cells[k].2, cells[k].3))
    };
    for &(gx, gy, s, end) in &cells {
        // The cell with itself (sorted by height within it).
        for i in s..end {
            for j in i + 1..end {
                if e[j].z - e[i].z > tol.t {
                    break;
                }
                if tol.near(&e[i], &e[j]) {
                    pair(i, j);
                }
            }
        }
        // With the neighbours after it (each pair of cells once).
        for (ox, oy) in [(0, 1), (1, -1), (1, 0), (1, 1)] {
            let Some((s2, end2)) = find(gx + ox, gy + oy) else {
                continue;
            };
            let mut lo = s2;
            for i in s..end {
                while lo < end2 && e[lo].z < e[i].z - tol.t {
                    lo += 1;
                }
                for j in lo..end2 {
                    if e[j].z > e[i].z + tol.t {
                        break;
                    }
                    if tol.near(&e[i], &e[j]) {
                        // The neighbour comes after the cell: i < j.
                        pair(i, j);
                    }
                }
            }
        }
    }
}

/// A block listed: id, chunk x, chunk y, class, count.
type Listed = (i64, i64, i64, u8, u64);
/// A block as stored: z0, xyz, intensity, returns.
type Raw = (i64, Vec<u8>, Option<Vec<u8>>, Option<Vec<u8>>);

/// A point near a chunk's edge, kept for the comparison across it.
#[derive(Debug, Clone, Copy)]
struct Edge {
    chunk: (i64, i64),
    point: StoredPoint,
    /// Already near a point of its own chunk (counted there).
    near: bool,
}

/// What one chunk gives.
struct ChunkOut {
    report: Report,
    picked: Vec<Picked>,
    edges: Vec<Edge>,
}

/// Decides one chunk: its blocks (`blocks`, with their stored data).
fn chunk(
    units: i64,
    tol: Tol,
    blocks: &[(&Listed, &Raw)],
    collect: bool,
) -> Result<ChunkOut, String> {
    let w = tol.cell();
    let mut points: Vec<Vec<StoredPoint>> = Vec::with_capacity(blocks.len());
    let mut entries: Vec<Entry> = Vec::new();
    let mut edges = Vec::new();
    let (cx, cy) = (blocks[0].0.1, blocks[0].0.2);
    for (k, ((_, _, _, class, n), (z0, xyz, intensity, returns))) in blocks.iter().enumerate() {
        let n = codec::block_count(*n as i64)?;
        let (x, y, z) = Columns::decode_xyz(xyz, n)?;
        let int = match intensity {
            Some(b) => Columns::decode_intensity(b, n)?,
            None => vec![0; n],
        };
        let ret = match returns {
            Some(b) => Columns::decode_returns(b, n)?,
            None => vec![0; n],
        };
        let mut ps = Vec::with_capacity(n);
        for i in 0..n {
            let p = StoredPoint {
                xyz: [
                    cx * units + i64::from(x[i]),
                    cy * units + i64::from(y[i]),
                    z0 + i64::from(z[i]),
                ],
                class: *class,
                intensity: int[i],
                returns: ret[i],
                withheld: false,
            };
            entries.push(Entry {
                gx: p.xyz[0].div_euclid(w),
                gy: p.xyz[1].div_euclid(w),
                z: p.xyz[2],
                x: p.xyz[0],
                y: p.xyz[1],
                class: *class,
                slot: ((k as u64) << 32) | i as u64,
            });
            ps.push(p);
        }
        points.push(ps);
    }
    entries.sort_unstable();
    let point = |e: &Entry| points[(e.slot >> 32) as usize][(e.slot & 0xFFFF_FFFF) as usize];
    let mut report = Report {
        points: entries.len() as u64,
        chunks: 1,
        ..Report::default()
    };
    // Copies per block (by its place in `blocks`): their indices.
    let mut copies: Vec<Vec<u64>> = vec![Vec::new(); blocks.len()];
    // Places: runs of the same coordinates (next to each other: same
    // cell and height, then sorted by position).
    let mut s = 0;
    while s < entries.len() {
        let mut end = s + 1;
        while end < entries.len() && entries[end].same_place(&entries[s]) {
            end += 1;
        }
        if end - s > 1 {
            let run = &entries[s..end];
            // Same class: sorted by class, then index (the first kept).
            let mut a = 0;
            while a < run.len() {
                let mut b = a + 1;
                while b < run.len() && run[b].class == run[a].class {
                    b += 1;
                }
                if b - a > 1 {
                    *report.exact.entry(run[a].class).or_default() += (b - a - 1) as u64;
                    report.exact_places += 1;
                    report.example(Example {
                        kind: Kind::Exact,
                        a: point(&run[a]),
                        b: point(&run[a + 1]),
                    });
                    if collect {
                        for e in &run[a + 1..b] {
                            copies[(e.slot >> 32) as usize].push(e.slot & 0xFFFF_FFFF);
                        }
                    }
                }
                a = b;
            }
            if run[0].class != run[run.len() - 1].class {
                for e in run {
                    *report.other_class.entry(e.class).or_default() += 1;
                }
                let other = run
                    .iter()
                    .find(|e| e.class != run[0].class)
                    .expect("two classes");
                report.example(Example {
                    kind: Kind::OtherClass,
                    a: point(&run[0]),
                    b: point(other),
                });
            }
        }
        s = end;
    }
    // Near points within the chunk.
    let mut near = vec![false; entries.len()];
    let mut found: Vec<(usize, usize)> = Vec::new();
    near_pairs(&entries, tol, |i, j| {
        if !near[i] || !near[j] {
            found.push((i, j));
        }
        near[i] = true;
        near[j] = true;
    });
    for (i, j) in found {
        report.example(Example {
            kind: Kind::Near,
            a: point(&entries[i]),
            b: point(&entries[j]),
        });
    }
    for (e, n) in entries.iter().zip(&near) {
        if *n {
            *report.near.entry(e.class).or_default() += 1;
        }
        // Within the tolerance of the chunk's edge: compared across it.
        let (rx, ry) = (e.x - cx * units, e.y - cy * units);
        if rx <= tol.t || ry <= tol.t || rx >= units - 1 - tol.t || ry >= units - 1 - tol.t {
            edges.push(Edge {
                chunk: (cx, cy),
                point: point(e),
                near: *n,
            });
        }
    }
    report.border = edges.len() as u64;
    let picked = copies
        .into_iter()
        .enumerate()
        .filter(|(_, c)| !c.is_empty())
        .map(|(k, mut c)| {
            c.sort_unstable();
            let l = blocks[k].0;
            Picked {
                block: (l.1, l.2, l.3),
                points: c.into_iter().map(|i| (i, points[k][i as usize])).collect(),
            }
        })
        .collect();
    Ok(ChunkOut {
        report,
        picked,
        edges,
    })
}

/// The points near a chunk's edge compared with those of the
/// neighbouring chunks: those not yet near one of their own chunk and
/// near one across the edge counted (and examples kept).
fn across_edges(edges: &[Edge], tol: Tol, report: &mut Report) {
    let w = tol.cell();
    let mut entries: Vec<Entry> = edges
        .iter()
        .enumerate()
        .map(|(k, e)| Entry {
            gx: e.point.xyz[0].div_euclid(w),
            gy: e.point.xyz[1].div_euclid(w),
            z: e.point.xyz[2],
            x: e.point.xyz[0],
            y: e.point.xyz[1],
            class: e.point.class,
            slot: k as u64,
        })
        .collect();
    entries.sort_unstable();
    let mut near: Vec<bool> = entries
        .iter()
        .map(|e| edges[e.slot as usize].near)
        .collect();
    let mut found = Vec::new();
    near_pairs(&entries, tol, |i, j| {
        let (a, b) = (
            &edges[entries[i].slot as usize],
            &edges[entries[j].slot as usize],
        );
        if a.chunk == b.chunk {
            return;
        }
        if !near[i] || !near[j] {
            found.push((i, j));
        }
        for k in [i, j] {
            if !near[k] {
                near[k] = true;
                *report.near.entry(entries[k].class).or_default() += 1;
            }
        }
    });
    for (i, j) in found {
        report.example(Example {
            kind: Kind::Near,
            a: edges[entries[i].slot as usize].point,
            b: edges[entries[j].slot as usize].point,
        });
    }
}

/// Finds the duplicate points of `cloud` (its points, not the withheld):
/// the counts per kind and class with examples, and when `collect` the
/// exact copies block by block (by index going up: what an action
/// withholds, the first point of each place kept). `near`: the tolerance
/// of near duplicates, m ([`NEAR`]). `watch` counts the points looked at
/// and stops it (refused, [`Watch::STOPPED`]).
///
/// Cost: decoding every block once and sorting each chunk's points (~1 s
/// per 10⁷ points per core, on up to 8 cores). Memory: about 100 bytes a
/// point of a batch (about 10⁶ points, or one chunk when larger), the
/// copies collected (some 40 bytes each) and the points near the chunks'
/// edges.
pub fn find(
    conn: &Connection,
    cloud: &CloudInfo,
    near: f64,
    collect: bool,
    watch: Option<&Watch>,
) -> Result<(Report, Vec<Picked>), StoreError> {
    if !(near.is_finite() && near >= 0.0) {
        return Err(err(format!("tolerance {near} m: not a length")));
    }
    let tol = Tol::of(near, cloud.scale);
    let units = (cloud.chunk_size / cloud.scale).round() as i64;
    let listed: Vec<Listed> = conn
        .prepare(
            "SELECT id, cx, cy, class, count FROM pointcloud_block WHERE cloud = ?1
             ORDER BY cx, cy, class",
        )?
        .query_map(params![cloud.id], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get::<_, i64>(3)? as u8,
                r.get::<_, i64>(4)?.max(0) as u64,
            ))
        })?
        .collect::<Result<_, _>>()?;
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(8);
    let mut report = Report {
        tolerance: near,
        ..Report::default()
    };
    let mut picked = Vec::new();
    let mut edges = Vec::new();
    let mut stmt =
        conn.prepare("SELECT z0, xyz, intensity, returns FROM pointcloud_block WHERE id = ?1")?;
    // The chunks: runs of blocks of the same (cx, cy).
    let mut s = 0;
    while s < listed.len() {
        // A batch of whole chunks of about BATCH points.
        let mut end = s;
        let mut held = 0u64;
        while end < listed.len() && (held < BATCH || end == s) {
            let (cx, cy) = (listed[end].1, listed[end].2);
            while end < listed.len() && (listed[end].1, listed[end].2) == (cx, cy) {
                held += listed[end].4;
                end += 1;
            }
        }
        let batch = &listed[s..end];
        let raws: Vec<Raw> = batch
            .iter()
            .map(|l| {
                stmt.query_row(params![l.0], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
                })
            })
            .collect::<Result<_, _>>()?;
        // Its chunks: (first, end) in the batch.
        let mut chunks: Vec<(usize, usize)> = Vec::new();
        for (i, l) in batch.iter().enumerate() {
            match chunks.last_mut() {
                Some(c) if (batch[c.0].1, batch[c.0].2) == (l.1, l.2) => c.1 = i + 1,
                _ => chunks.push((i, i + 1)),
            }
        }
        let jobs: Vec<Vec<(&Listed, &Raw)>> = chunks
            .iter()
            .map(|&(a, b)| batch[a..b].iter().zip(&raws[a..b]).collect())
            .collect();
        let per = jobs.len().div_ceil(threads.max(1)).max(1);
        let parts: Vec<Result<Vec<ChunkOut>, String>> = std::thread::scope(|sc| {
            let handles: Vec<_> = jobs
                .chunks(per)
                .map(|part| {
                    sc.spawn(move || part.iter().map(|j| chunk(units, tol, j, collect)).collect())
                })
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().expect("a duplicates thread"))
                .collect()
        });
        for p in parts {
            for out in p.map_err(err)? {
                report.add(out.report);
                picked.extend(out.picked);
                edges.extend(out.edges);
            }
        }
        if let Some(w) = watch {
            w.done.fetch_add(held, Ordering::Relaxed);
            if w.stop.is_cancelled() {
                return Err(err(Watch::STOPPED));
            }
        }
        s = end;
    }
    across_edges(&edges, tol, &mut report);
    Ok((report, picked))
}

impl crate::Store {
    /// [`find`] on cloud `name`.
    pub fn duplicates(
        &self,
        name: &str,
        near: f64,
        collect: bool,
        watch: Option<&Watch>,
    ) -> Result<(Report, Vec<Picked>), StoreError> {
        let _one = crate::importing::one_state(&self.conn)?;
        let cloud = cloud_named(&self.conn, name)?;
        find(&self.conn, &cloud, near, collect, watch)
    }
}
