// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The vegetation check of a point cloud, a batch of points at a time: the
//! points are checked as they are read and let go, never all held
//! (2026-12-29: the same for `ohl lidar vegetation` and for the window of
//! OHL-Design, which held every vegetation point of the routes checked, 16
//! bytes each).
//!
//! The results are those of every point checked at once, to the last bit:
//! each point is checked once, whole, against every span it can count for
//! ([`VegetationCheck`]), and what is kept of several points does not
//! depend on how they are shared out.
//!
//! **By place** ([`Pieces::along`]): the strip along the spans is gone
//! through a piece of the line at a time, so that a check ended early says
//! which sections are done. A piece is the strip of the spans whose middle
//! lies in one square ([`PIECE`]); a point in the strips of several
//! belongs to the first of them. A section is done once the pieces of all
//! its spans are: every point as near to its spans as the check looks lies
//! in one of these pieces, or in one before them, and the pieces are checked
//! in their order.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use ohl_clearance::vegetation::VegetationCheck;
use ohl_core::budget::{Budget, CancelToken};
use ohl_lidar::Corridor;
use ohl_pointcloud::{PointSource, ReadProgress};
use ohl_terrain::Terrain;

/// A vegetation point: whole millimetres from an origin, and its class.
pub type Point = ([i32; 3], u8);

/// How long reading the points may take beside checking them: about a
/// minute per 10⁸ points from LAZ.
pub const READING: Duration = Duration::from_secs(1800);

/// `p` in whole millimetres from `origin`: what is checked, and so what
/// everything about the points goes by.
pub fn millimetres(p: [f64; 3], origin: [f64; 3]) -> [i32; 3] {
    [0, 1, 2].map(|k| ((p[k] - origin[k]) * 1000.0).round() as i32)
}

/// Where [`millimetres`] lie.
pub fn metres(p: [i32; 3], origin: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|k| f64::from(p[k]) / 1000.0 + origin[k])
}

/// The side of the squares the line is cut by into [`Pieces`], m.
pub const PIECE: f64 = 2000.0;

/// The strip along the spans, in the pieces it is checked in.
pub struct Pieces {
    areas: Vec<Corridor>,
    /// What each counts for where the points are not counted: the length of
    /// its chords, m.
    lengths: Vec<f64>,
    /// Per piece the ones before it that reach into it: their points are
    /// not its own.
    before: Vec<Vec<usize>>,
    /// Per section how many of the first pieces hold all its spans.
    sections: HashMap<String, usize>,
}

impl Pieces {
    /// The strip `width` m beside the chords of `line`'s spans in one
    /// piece: every section is done at the end.
    pub fn whole(line: &ohl_line::Line, width: f64) -> Self {
        Self {
            areas: vec![Corridor::along_spans(line, width)],
            lengths: vec![1.0],
            before: vec![Vec::new()],
            sections: HashMap::new(),
        }
    }

    /// The strip `width` m beside the chords of `line`'s spans, `width` as
    /// far as the check looks from a span's chord
    /// ([`ohl_clearance::vegetation::VegetationParams::read_width`]), a
    /// piece of the line at a time, in the order of its sections. `side`:
    /// of the squares ([`PIECE`]).
    pub fn along(line: &ohl_line::Line, width: f64, side: f64) -> Self {
        let mut number: HashMap<(i64, i64), usize> = HashMap::new();
        let mut spans: Vec<Vec<Vec<[f64; 2]>>> = Vec::new();
        let mut lengths: Vec<f64> = Vec::new();
        let mut sections: HashMap<String, usize> = HashMap::new();
        for (s, chords) in line.sections.iter().zip(Corridor::chords(line)) {
            for c in chords.windows(2) {
                let square = |k: usize| ((c[0][k] + c[1][k]) / 2.0 / side).floor() as i64;
                let piece = *number.entry((square(0), square(1))).or_insert_with(|| {
                    spans.push(Vec::new());
                    lengths.push(0.0);
                    spans.len() - 1
                });
                spans[piece].push(c.to_vec());
                lengths[piece] += (c[1][0] - c[0][0]).hypot(c[1][1] - c[0][1]);
                let last = sections.entry(s.id.clone()).or_default();
                *last = (*last).max(piece + 1);
            }
        }
        let areas: Vec<Corridor> = spans.iter().map(|s| Corridor::new(s, width)).collect();
        let bounds: Vec<_> = areas.iter().map(Corridor::bounds).collect();
        let before = (0..areas.len())
            .map(|k| {
                let Some((lo, hi)) = bounds[k] else {
                    return Vec::new();
                };
                let apart =
                    |(l, h): ([f64; 2], [f64; 2])| (0..2).any(|i| h[i] < lo[i] || l[i] > hi[i]);
                (0..k)
                    .filter(|&b| bounds[b].is_some_and(|b| !apart(b)))
                    .filter(|&b| areas[b].touches(lo, hi))
                    .collect()
            })
            .collect();
        Self {
            areas,
            lengths,
            before,
            sections,
        }
    }

    /// How many there are.
    pub fn count(&self) -> usize {
        self.areas.len()
    }

    /// Whether every point near section `id` is checked once the first
    /// `done` pieces are.
    pub fn finished(&self, id: &str, done: usize) -> bool {
        // (A section without a span, or not of the line: at the end.)
        done >= *self.sections.get(id).unwrap_or(&self.areas.len())
    }

    /// Whether a point of piece `k`'s strip is its own.
    fn owns(&self, k: usize, x: f64, y: f64) -> bool {
        !self.before[k].iter().any(|&b| self.areas[b].contains(x, y))
    }
}

/// How far a check has got, for the window that shows it.
#[derive(Debug, Default)]
pub struct Progress {
    /// The share done (as bits; 0: nothing yet), by the points in the
    /// stored squares of each piece, where the source counts them, else by
    /// the pieces.
    share: AtomicU64,
    /// The time it took for that, reading and checking, ns.
    took: AtomicU64,
    points: AtomicU64,
}

impl Progress {
    /// The share done, 0–1.
    pub fn share(&self) -> f64 {
        f64::from_bits(self.share.load(Ordering::Relaxed))
    }

    /// Points checked.
    pub fn points(&self) -> u64 {
        self.points.load(Ordering::Relaxed)
    }

    /// The time it takes from its first point to its last, reading and
    /// checking, as estimated from the share done (none: nothing yet).
    pub fn estimate(&self) -> Option<Duration> {
        let took = Duration::from_nanos(self.took.load(Ordering::Relaxed));
        estimate(self.share(), took)
    }
}

/// What is read and checked.
pub struct Batches<'a> {
    /// The points.
    pub source: &'a dyn PointSource,
    /// Where they are read.
    pub pieces: &'a Pieces,
    /// Their classes.
    pub classes: &'a [u8],
    /// What their millimetres are counted from.
    pub origin: [f64; 3],
    /// The ground, for falling trees.
    pub ground: Option<&'a Terrain>,
    /// The most points held (16 bytes each).
    pub size: usize,
    /// How long the checks may take together, by the share done and the
    /// time they took for it (asked before each batch); the reading of a
    /// piece [`READING`] beside it.
    pub limit: &'a dyn Fn(f64, Duration) -> Duration,
    /// Stops it; cancelled as well where a check fails, to end the reading.
    pub cancel: CancelToken,
    /// Told how far it has got.
    pub progress: Option<&'a Progress>,
}

/// Why a check ended before its last point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Early {
    /// [`Batches::cancel`].
    Stopped,
    /// The time limit it had.
    Limit(Duration),
}

/// How far a check came.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended {
    /// How many of the first pieces are checked whole.
    pub pieces: usize,
    /// Why not all (none: all are), and what the check or the reader said.
    pub early: Option<(Early, String)>,
}

/// The time estimated for all of a check whose share `share` took `spent`
/// (none: nothing done yet).
pub fn estimate(share: f64, spent: Duration) -> Option<Duration> {
    // (At most some 30 years: what a first point of a country could say.)
    let all = spent.as_secs_f64() / share.min(1.0);
    (share > 0.0).then(|| Duration::from_secs_f64(all.min(1e9)))
}

/// The batches checked.
struct Checking<'a, 'b> {
    check: &'a mut VegetationCheck,
    b: &'a Batches<'b>,
    batch: Vec<Point>,
    began: Instant,
    spent: Duration,
    share: f64,
    early: Option<(Early, String)>,
    /// Ended by neither of them.
    failed: Option<String>,
}

impl Checking<'_, '_> {
    /// Checks the points held, `share` of all once they are: whether they
    /// were.
    fn go(&mut self, share: f64) -> bool {
        let started = Instant::now();
        let limit = (self.b.limit)(self.share, self.spent);
        let budget = Budget::new()
            .time_limit(limit.saturating_sub(self.spent))
            .cancel_token(self.b.cancel.clone());
        let origin = self.b.origin;
        let point = |(p, c): &Point| {
            let [x, y, z] = metres(*p, origin);
            (x, y, z, *c)
        };
        // (Of a batch that ends early nothing is taken.)
        let done = (self.check).visit_parallel(self.b.ground, &self.batch, point, &budget);
        self.spent += started.elapsed();
        match done {
            Ok(()) => {
                self.share = share;
                if let Some(p) = self.b.progress {
                    let took = self.began.elapsed().as_nanos() as u64;
                    p.took.store(took, Ordering::Relaxed);
                    p.share.store(share.to_bits(), Ordering::Relaxed);
                    p.points
                        .fetch_add(self.batch.len() as u64, Ordering::Relaxed);
                }
            }
            Err(e) => self.ends(limit, self.spent, e),
        }
        self.batch.clear();
        self.going()
    }

    fn going(&self) -> bool {
        self.early.is_none() && self.failed.is_none()
    }

    /// Ended with `said` after `took` of `limit`.
    fn ends(&mut self, limit: Duration, took: Duration, said: String) {
        if self.b.cancel.is_cancelled() {
            self.early = Some((Early::Stopped, said));
        } else if took >= limit {
            self.early = Some((Early::Limit(limit), said));
        } else {
            self.failed = Some(said);
        }
        // (It ends the reading.)
        self.b.cancel.cancel();
    }
}

/// Reads the points of `b` and checks them with `check`, a piece after the
/// other. Ended early, `check` has seen every point of the first
/// [`Ended::pieces`] and some of those after them. An error: the points
/// could not be read, nothing is to be taken.
///
/// Expected cost: that of the points ([`VegetationCheck`]; up to some
/// 0.1 ms of processor a tree that could fall in), a batch on every core;
/// a piece some milliseconds more. Exit clause: [`Batches::limit`],
/// [`Batches::cancel`].
pub fn check(check: &mut VegetationCheck, b: &Batches<'_>) -> Result<Ended, String> {
    let pieces = b.pieces;
    let n = pieces.count();
    // What each piece counts for: its points, where they can be told.
    let mut weights = Vec::with_capacity(n);
    for a in &pieces.areas {
        match b.source.count_in(a, b.classes)? {
            Some(points) => weights.push(points as f64),
            None => break,
        }
    }
    if weights.len() < n {
        weights.clone_from(&pieces.lengths);
    }
    let all = weights.iter().sum::<f64>().max(f64::MIN_POSITIVE);
    let size = b.size.max(1);
    let mut run = Checking {
        check,
        b,
        batch: Vec::with_capacity(size.min(1 << 22)),
        began: Instant::now(),
        spent: Duration::ZERO,
        share: 0.0,
        early: None,
        failed: None,
    };
    let (mut whole, mut before) = (0, 0.0);
    for (k, area) in pieces.areas.iter().enumerate() {
        let read = ReadProgress::default();
        let share = || {
            let of = |a: &AtomicU64| a.load(Ordering::Relaxed) as f64;
            let there = of(&read.total);
            let part = if there > 0.0 {
                (of(&read.done) / there).min(1.0)
            } else {
                0.0
            };
            (before + part * weights[k]) / all
        };
        let started = Instant::now();
        let most = READING + (b.limit)(run.share, run.spent);
        let visited = b.source.visit_with(
            Some(area),
            Some(b.classes),
            // (The checks run between the points read.)
            &Budget::new()
                .time_limit(most)
                .cancel_token(b.cancel.clone()),
            Some(&read),
            &mut |x, y, z, c| {
                if !run.going() || !pieces.owns(k, x, y) {
                    return;
                }
                run.batch.push((millimetres([x, y, z], b.origin), c));
                // (The points of the pieces before this one are in it.)
                if run.batch.len() == size && run.go(share()) {
                    whole = k;
                }
            },
        );
        if let (true, Err(e)) = (run.going(), visited) {
            run.ends(most, started.elapsed(), e);
        }
        if !run.going() {
            break;
        }
        before += weights[k];
        if run.batch.is_empty() {
            whole = k + 1;
        }
    }
    if run.going() && run.go(1.0) {
        whole = n;
    }
    if let Some(e) = run.failed {
        return Err(e);
    }
    Ok(Ended {
        pieces: whole,
        early: run.early,
    })
}

#[cfg(test)]
#[path = "vegetation_batches_tests.rs"]
mod tests;
