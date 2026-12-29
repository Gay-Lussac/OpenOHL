// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Where a point cloud has points in plan, and where it has none
//! (2026-12-26): a check of the wires against points can only tell "nothing
//! there" from "not measured there" by the points of every class around
//! them ([`Scanned`]), of which the places without any are kept ([`Gaps`]).
//!
//! The plan is divided into cells of 2 m. A gap is a square of 4 by 4 cells
//! without a point, at any place of the grid: wherever a square of 10 m
//! fits in what was not scanned one lies in it, and a few points missing on
//! a roof or in a tree are none. What was not scanned begins at most
//! 2 √2 m nearer than the gap (the cell with its last points): the distance
//! given is less by that, never more than the true one of an edge longer
//! than a gap.
//!
//! Water returns no points either and is a gap too: said too often there,
//! never too seldom.

use std::collections::HashMap;

use crate::rim::between;

type P2 = [f64; 2];

/// The side of a cell, m.
pub const CELL: f64 = 2.0;

/// The cells of a side of a tile.
const CELLS: usize = 32;

/// The side of a tile, m.
pub const TILE: f64 = CELL * CELLS as f64;

/// The cells of a side of a gap.
const GAP: usize = 4;

/// The side of the least gap, m.
pub const LEAST: f64 = CELL * GAP as f64;

/// How much nearer than a gap what was not scanned can begin, m.
const EDGE: f64 = CELL * std::f64::consts::SQRT_2;

/// How far beyond a distance looked at gaps have to be known, m: a gap
/// whose edge can lie nearer begins there (and half a cell more: cells are
/// taken by their middles).
pub const BEYOND: f64 = EDGE + CELL;

/// How far beyond a place points have to be known to tell whether it lies
/// in a gap, m.
pub const AROUND: f64 = LEAST * std::f64::consts::SQRT_2;

/// The cells of a tile, a row each (bit k: the k-th cell along x).
type Tile = [u32; CELLS];

/// A tile's number along x and y.
pub type Key = (i64, i64);

/// The tile (x, y) lies in.
pub fn tile_at(p: P2) -> Key {
    let k = |v: f64| (v / TILE).floor() as i64;
    (k(p[0]), k(p[1]))
}

/// The plan box of a tile.
pub fn tile_box((i, j): Key) -> (P2, P2) {
    let lo = [i as f64 * TILE, j as f64 * TILE];
    (lo, [lo[0] + TILE, lo[1] + TILE])
}

/// The cells with points.
#[derive(Debug, Default, Clone)]
pub struct Scanned {
    at: HashMap<Key, usize>,
    tiles: Vec<Tile>,
    /// The tile of the point before.
    last: Option<(Key, usize)>,
}

impl Scanned {
    /// A point measured at (x, y).
    ///
    /// Cost: a few ns; 128 bytes for each tile of 64 m with points.
    pub fn add(&mut self, x: f64, y: f64) {
        if !(x.is_finite() && y.is_finite()) {
            return;
        }
        let (i, j) = ((x / CELL).floor() as i64, (y / CELL).floor() as i64);
        let n = CELLS as i64;
        let key = (i.div_euclid(n), j.div_euclid(n));
        let k = match self.last {
            Some((last, k)) if last == key => k,
            _ => {
                let next = self.tiles.len();
                let k = *self.at.entry(key).or_insert(next);
                if k == next {
                    self.tiles.push([0; CELLS]);
                }
                self.last = Some((key, k));
                k
            }
        };
        self.tiles[k][j.rem_euclid(n) as usize] |= 1 << i.rem_euclid(n);
    }

    fn tile(&self, key: Key) -> Tile {
        self.at.get(&key).map_or([0; CELLS], |&k| self.tiles[k])
    }

    /// The cells of tile `key` in a gap.
    fn gaps_in(&self, key: Key) -> Tile {
        const M: usize = GAP - 1;
        const ROWS: usize = CELLS + 2 * M;
        // The empty cells of the tile and M cells around it, from the
        // lower left.
        let mut empty = [0u64; ROWS];
        for (dj, rows) in [(-1, 0..M), (0, M..M + CELLS), (1, M + CELLS..ROWS)] {
            let near = [-1, 0, 1].map(|di| self.tile((key.0 + di, key.1 + dj)));
            for r in rows {
                let own = (r + CELLS - M) % CELLS;
                let [left, mid, right] = near.map(|t| u64::from(t[own]));
                let wide = (left >> (CELLS - M)) | (mid << M) | (right << (M + CELLS));
                empty[r] = !wide & ((1u64 << ROWS) - 1);
            }
        }
        // The lower left cells of the squares without a point, then every
        // cell of those squares.
        let run = |row: u64| (1..GAP).fold(row, |b, k| b & (row >> k));
        let across = empty.map(run);
        let mut in_gap = [0u64; ROWS];
        for r in 0..=ROWS - GAP {
            let corner = (0..GAP).fold(u64::MAX, |b, k| b & across[r + k]);
            let square = (0..GAP).fold(0, |b, k| b | (corner << k));
            for row in &mut in_gap[r..r + GAP] {
                *row |= square;
            }
        }
        std::array::from_fn(|r| (in_gap[r + M] >> M) as u32)
    }

    /// The gaps in the tiles `keys` where `looked` (a place's), added to
    /// `gaps`; which tiles have some. The points must be known [`AROUND`]
    /// farther than what is looked at.
    pub fn gaps(
        &self,
        keys: impl IntoIterator<Item = Key>,
        looked: impl Fn(Key) -> Box<dyn Fn(P2) -> bool>,
        gaps: &mut Gaps,
    ) -> Vec<Key> {
        let mut found = Vec::new();
        for key in keys {
            let mut cells = self.gaps_in(key);
            if cells == [0; CELLS] {
                continue;
            }
            let looked = looked(key);
            for (j, row) in cells.iter_mut().enumerate() {
                for i in 0..CELLS {
                    if *row >> i & 1 == 1 && !looked(middle(key, i, j)) {
                        *row &= !(1 << i);
                    }
                }
            }
            if cells != [0; CELLS] {
                gaps.0.insert(key, cells);
                found.push(key);
            }
        }
        found
    }
}

/// The middle of cell (i, j) of a tile.
fn middle(key: Key, i: usize, j: usize) -> P2 {
    let (lo, _) = tile_box(key);
    [
        lo[0] + (i as f64 + 0.5) * CELL,
        lo[1] + (j as f64 + 0.5) * CELL,
    ]
}

/// The places without points in what was looked at.
///
/// Memory: 128 bytes for each tile of 64 m with a gap; nothing for those
/// scanned all over.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Gaps(HashMap<Key, Tile>);

impl Gaps {
    /// Whether there is none.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// How many tiles have some.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// The tiles with some.
    pub fn keys(&self) -> impl Iterator<Item = Key> {
        self.0.keys().copied()
    }

    /// Those of other tiles added.
    pub fn merge(&mut self, other: Self) {
        self.0.extend(other.0);
    }

    /// How far around the segment `a`–`b` in plan everything was scanned,
    /// where that is less than `radius`: the distance, m (at most the true
    /// one), and where along the segment (0–1) the gap is nearest. None:
    /// scanned as far as `radius`.
    ///
    /// Cost: a look at the tiles near the segment, at most at those with
    /// gaps (2026-12-29: a radius of a million km looked at every tile
    /// within it).
    pub fn distance(&self, a: P2, b: P2, radius: f64) -> Option<(f64, f64)> {
        if self.0.is_empty() || !radius.is_finite() {
            return None;
        }
        // (To the middle of a gap's cell; to the cell: up to half its
        // diagonal less.)
        let mut most = radius + EDGE;
        let half = CELL / 2.0;
        let reach = |k: usize, up: bool| {
            let v = if up {
                a[k].max(b[k]) + most
            } else {
                a[k].min(b[k]) - most
            };
            (v / TILE).floor() as i64
        };
        let (x, y) = (
            reach(0, false)..=reach(0, true),
            reach(1, false)..=reach(1, true),
        );
        let mut best = None;
        let side = |r: &std::ops::RangeInclusive<i64>| *r.end() as f64 - *r.start() as f64 + 1.0;
        // (In the same order either way: of two as near the first counts.)
        let keys: Box<dyn Iterator<Item = Key>> = if side(&x) * side(&y) > self.0.len() as f64 {
            let near = |k: &Key| x.contains(&k.0) && y.contains(&k.1);
            let mut keys: Vec<Key> = self.keys().filter(near).collect();
            keys.sort_unstable();
            Box::new(keys.into_iter())
        } else {
            Box::new(x.flat_map(|i| y.clone().map(move |j| (i, j))))
        };
        for key in keys {
            let Some(cells) = self.0.get(&key) else {
                continue;
            };
            for (j, row) in cells.iter().enumerate() {
                let mut left = *row;
                while left != 0 {
                    let i = left.trailing_zeros() as usize;
                    left &= left - 1;
                    let c = middle(key, i, j);
                    if ohl_core::geometry::distance_to_segment(c, a, b) - half * 1.5 >= most {
                        continue;
                    }
                    let corners = [[-half, -half], [half, -half], [half, half], [-half, half]]
                        .map(|d| [c[0] + d[0], c[1] + d[1]]);
                    let within = |p: P2| (0..2).all(|k| (p[k] - c[k]).abs() <= half);
                    let sides = (0..4).map(|k| between([a, b], [corners[k], corners[(k + 1) % 4]]));
                    let (d, t) = if within(a) {
                        (0.0, 0.0)
                    } else {
                        sides
                            .min_by(|x, y| x.0.total_cmp(&y.0))
                            .expect("four sides")
                    };
                    if d < most {
                        most = d;
                        best = Some((d, t));
                    }
                }
            }
        }
        best.map(|(d, t)| ((d - EDGE).max(0.0), t))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Points every metre where `there`, from −100 to 300 m along x and
    /// −100 to 100 m along y; the gaps within them.
    fn scan(there: impl Fn(P2) -> bool) -> Gaps {
        let mut s = Scanned::default();
        for i in -100..=300 {
            for j in -100..=100 {
                let p = [f64::from(i) + 0.3, f64::from(j) + 0.4];
                if there(p) {
                    s.add(p[0], p[1]);
                }
            }
        }
        let mut gaps = Gaps::default();
        let keys = (-1..4).flat_map(|i| (-1..1).map(move |j| (i, j)));
        let inside = |p: P2| p[0] > -60.0 && p[0] < 260.0 && p[1].abs() < 60.0;
        s.gaps(keys, |_| Box::new(inside), &mut gaps);
        gaps
    }

    const A: P2 = [0.0, 0.0];
    const B: P2 = [200.0, 0.0];

    /// Scanned all over: no gap; a square of 6 m without points: none.
    #[test]
    fn a_few_points_missing_are_no_gap() {
        assert!(scan(|_| true).is_empty());
        let roof = |p: P2| (p[0] - 100.0).abs() < 3.0 && (p[1] - 10.0).abs() < 3.0;
        assert!(scan(|p| !roof(p)).is_empty());
    }

    /// However far is looked, the gap nearest is the one found by looking
    /// near: few tiles have a gap, and only those are looked at (2026-12-29:
    /// a million km away never ended).
    #[test]
    fn a_radius_without_end_looks_at_the_gaps_alone() {
        for gap in [[60.0, 25.0], [100.0, -30.0], [180.0, 40.0]] {
            let gaps = scan(|p| (0..2).any(|k| (p[k] - gap[k]).abs() > 7.0));
            assert!(!gaps.is_empty() && gaps.len() < 6);
            let near = gaps.distance(A, B, 60.0);
            assert!(near.is_some());
            for radius in [200.0, 1e4, 1e9, 1e300] {
                assert_eq!(gaps.distance(A, B, radius), near, "{radius}");
            }
        }
    }

    /// A scan ending beside a line, along the grid and slantwise, at every
    /// place on the grid: found, at most as far as it is and at most a
    /// cell's diagonal and a cell (and the metre between points) less.
    #[test]
    fn the_end_of_a_scan_is_never_said_farther_than_it_is() {
        for slope in [0.0, 0.1, 0.577, 1.0, -0.3] {
            for k in 0..12 {
                let out = 20.0 + 0.37 * f64::from(k);
                // The edge passes `out` from the end of the line nearest.
                let n = f64::hypot(1.0, slope);
                let off = |p: P2| (p[1] - slope * p[0]) / n;
                let nearest = off(A).max(off(B)) + out;
                let gaps = scan(|p| off(p) < nearest);
                let (d, _) = gaps.distance(A, B, 40.0).unwrap();
                assert!(d <= out, "{slope} {out}: {d}");
                assert!(d > out - EDGE - 1.0, "{slope} {out}: {d}");
                // Not asked for that far: nothing.
                assert_eq!(gaps.distance(A, B, out - EDGE - 1.0), None);
            }
        }
    }

    /// A square of 10 m without points (a pond) at any place of the grid is
    /// a gap, where along the line it lies told; a line over it: 0.
    #[test]
    fn a_square_of_10_m_is_found_wherever_it_lies() {
        for k in 0..8 {
            let (x, y) = (90.0 + 0.27 * f64::from(k), 15.0 + 0.31 * f64::from(k));
            let pond = |p: P2| p[0] > x && p[0] < x + 10.0 && p[1] > y && p[1] < y + 10.0;
            let gaps = scan(|p| !pond(p));
            assert!(!gaps.is_empty() && gaps.keys().count() <= 4);
            let (d, t) = gaps.distance(A, B, 30.0).unwrap();
            assert!(d <= y && d > y - EDGE - CELL, "{y}: {d}");
            assert!((t * 200.0 - x - 5.0).abs() < 6.0, "{t}");
            let over = gaps.distance([x + 5.0, -20.0], [x + 5.0, 40.0], 5.0);
            assert_eq!(over.unwrap().0, 0.0);
            // From inside it.
            let inside = [x + 5.0, y + 5.0];
            assert_eq!(gaps.distance(inside, inside, 5.0).unwrap().0, 0.0);
        }
    }

    /// Nothing scanned at all: 0 everywhere.
    #[test]
    fn nothing_scanned_is_a_gap_everywhere() {
        assert_eq!(scan(|_| false).distance(A, B, 10.0), Some((0.0, 0.0)));
    }
}
