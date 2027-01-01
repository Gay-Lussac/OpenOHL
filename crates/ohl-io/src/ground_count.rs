// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! How many ground points each piece of the ground ([`ohl_terrain::pieces`])
//! is made from, counted while the points are read and held by nobody
//! (2027-01-01): what a piece takes while it is made and while it is held is
//! known before it is asked for ([`crate::ground_pieces::Maker::within`]).

use std::collections::HashMap;

use ohl_terrain::pieces::{self, Key};

/// Cells per side of a tile of the cells seen.
const TILE: i64 = 256;

type Tile = Box<[u64; (TILE * TILE / 64) as usize]>;

/// The ground points by piece: every one, or one per cell that has any.
pub struct PerPiece {
    cell: Option<f64>,
    border: f64,
    /// The cells that had a point.
    seen: HashMap<(i64, i64), Tile>,
    points: u64,
    /// Per piece its own, and those within its border too.
    own: HashMap<Key, u32>,
    near: HashMap<Key, u32>,
    /// The piece the last points lay well inside of, and how many of them:
    /// not in the two lists yet.
    last: (Key, u32),
}

impl PerPiece {
    /// For a ground of the lowest point per `cell` m (none: every point),
    /// without sides above `max_edge` m.
    pub fn new(cell: Option<f64>, max_edge: f64) -> Self {
        Self {
            cell,
            border: pieces::border(max_edge),
            seen: HashMap::new(),
            points: 0,
            own: HashMap::new(),
            near: HashMap::new(),
            last: ((0, 0), 0),
        }
    }

    /// Takes one point into account; one at no height
    /// ([`ohl_terrain::is_height`]) is not of the ground.
    pub fn add(&mut self, x: f64, y: f64, z: f64) {
        if !ohl_terrain::is_height(z) || self.cell.is_some_and(|c| !self.first_of(x, y, c)) {
            return;
        }
        self.points += 1;
        let b = self.border;
        let (from, to) = (pieces::key_of(x - b, y - b), pieces::key_of(x + b, y + b));
        if from == to {
            if self.last.0 != from {
                self.settle();
                self.last.0 = from;
            }
            self.last.1 += 1;
            return;
        }
        *self.own.entry(pieces::key_of(x, y)).or_default() += 1;
        for i in from.0..=to.0 {
            for j in from.1..=to.1 {
                *self.near.entry((i, j)).or_default() += 1;
            }
        }
    }

    /// Whether its cell had no point before.
    fn first_of(&mut self, x: f64, y: f64, cell: f64) -> bool {
        let (i, j) = ((x / cell).floor() as i64, (y / cell).floor() as i64);
        let tile = self
            .seen
            .entry((i.div_euclid(TILE), j.div_euclid(TILE)))
            .or_insert_with(|| Box::new([0; (TILE * TILE / 64) as usize]));
        let at = (i.rem_euclid(TILE) * TILE + j.rem_euclid(TILE)) as usize;
        let (word, bit) = (&mut tile[at / 64], 1u64 << (at % 64));
        let first = *word & bit == 0;
        *word |= bit;
        first
    }

    fn settle(&mut self) {
        let (key, n) = self.last;
        if n > 0 {
            *self.own.entry(key).or_default() += n;
            *self.near.entry(key).or_default() += n;
            self.last.1 = 0;
        }
    }

    /// What was counted.
    pub fn counts(mut self) -> Counts {
        self.settle();
        Counts {
            points: self.points,
            pieces: self.own.len(),
            near: self.near,
        }
    }
}

/// The ground points of a ground in pieces, counted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Counts {
    /// All of them.
    pub points: u64,
    /// The pieces that hold some.
    pub pieces: usize,
    near: HashMap<Key, u32>,
}

/// What a piece takes in memory while it is held, bytes for each point it is
/// made from (measured 2026-12-31 on 24 million ground points, up to 200 per
/// m²: 68).
const HELD_BYTES: usize = 70;

impl Counts {
    /// The points piece `key` is made from, those within its border too.
    pub fn near(&self, key: Key) -> u32 {
        self.near.get(&key).copied().unwrap_or(0)
    }

    /// About what piece `key` takes while it is held, bytes.
    pub fn bytes(&self, key: Key) -> usize {
        self.near(key) as usize * HELD_BYTES
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Points over four pieces, some at a corner of them, two in one cell.
    fn points() -> Vec<[f64; 3]> {
        let mut out: Vec<[f64; 3]> = (0..40)
            .flat_map(|i| (0..40).map(move |j| [f64::from(i) * 50.0, f64::from(j) * 50.0, 4.0]))
            .collect();
        out.push([1000.25, 1000.25, 3.0]);
        out.push([10.0, 10.0, f64::NAN]);
        out.push([-3.5, 1023.5, 1.0]);
        out
    }

    #[test]
    fn each_piece_counts_the_points_it_is_made_from() {
        for cell in [None, Some(1.0)] {
            let mut by = PerPiece::new(cell, 50.0);
            for p in points() {
                by.add(p[0], p[1], p[2]);
            }
            let kept: Vec<[f64; 3]> = {
                let mut cells = ohl_lidar::LowestPerCell::new(cell);
                points().iter().for_each(|p| cells.add(p[0], p[1], p[2]));
                cells.into_points()
            };
            let counts = by.counts();
            assert_eq!(counts.points, kept.len() as u64, "{cell:?}");
            let own: std::collections::BTreeSet<Key> =
                kept.iter().map(|p| pieces::key_of(p[0], p[1])).collect();
            assert_eq!(counts.pieces, own.len());
            for key in (-2..4).flat_map(|i| (-2..4).map(move |j| (i, j))) {
                let (lo, hi) = pieces::reach(key, 50.0);
                let within = |p: &&[f64; 3]| (0..2).all(|k| p[k] >= lo[k] && p[k] < hi[k]);
                let n = kept.iter().filter(within).count();
                // (A point on the very edge of the border may count.)
                let edge = |p: &&[f64; 3]| (0..2).all(|k| p[k] >= lo[k] && p[k] <= hi[k]);
                let most = kept.iter().filter(edge).count();
                let counted = counts.near(key) as usize;
                assert!(
                    (n..=most).contains(&counted),
                    "{key:?}: {counted} of {n}–{most}"
                );
            }
        }
    }
}
