// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Many points held small** (2026-12-27: the points a check of the wires
//! reads took 32 bytes each, and twice that while their list grew — 10 GB
//! for five routes of a survey). A survey's coordinates are whole steps of
//! its grid ([`Grid`], 1 mm mostly): held as those steps from the first
//! point of a block, 13 bytes a point. Every coordinate given back is the
//! one taken, to the last bit: that is looked at when a block is full, and
//! a block with one coordinate that is not on the grid is held as it came.
//! The same for points taken as whole millimetres from a place
//! ([`Lattice::Millimetres`]).

use ohl_pointcloud::Grid;

use crate::rule_points::{Point, feed};

/// Points in a block.
const BLOCK: usize = 1 << 16;

/// What the coordinates are thought to be whole steps of.
#[derive(Debug, Clone, Copy)]
pub enum Lattice {
    /// The source's own grid.
    Grid(Grid),
    /// Millimetres from a place, as
    /// [`metres`](crate::vegetation_batches::metres) works them out.
    Millimetres([f64; 3]),
}

/// Points, in the order they came.
#[derive(Debug, Default)]
pub struct PackedPoints {
    grid: Option<Lattice>,
    full: Vec<Block>,
    /// The block begun, as the points came.
    open: Vec<Point>,
}

#[derive(Debug)]
enum Block {
    /// Steps of the grid from `first`, and the classes.
    Steps {
        first: [i64; 3],
        steps: Box<[[i32; 3]]>,
        classes: Box<[u8]>,
    },
    /// As they came.
    Plain(Box<[Point]>),
}

/// The coordinate `n` steps along axis `k`: as the sources work it out.
fn at(grid: &Lattice, k: usize, n: i64) -> f64 {
    match grid {
        Lattice::Grid(g) => n as f64 * g.scale[k] + g.offset[k],
        Lattice::Millimetres(from) => n as f64 / 1000.0 + from[k],
    }
}

/// The steps of `v` along axis `k`, where that gives `v` back bit for bit.
fn steps(grid: &Lattice, k: usize, v: f64) -> Option<i64> {
    let n = match grid {
        Lattice::Grid(g) => (v - g.offset[k]) / g.scale[k],
        Lattice::Millimetres(from) => (v - from[k]) * 1000.0,
    }
    .round();
    // (Beyond 2⁵³ a step is no longer whole; not a number: neither.)
    if n.is_nan() || n.abs() > 9e15 {
        return None;
    }
    let n = n as i64;
    (at(grid, k, n).to_bits() == v.to_bits()).then_some(n)
}

/// `points` as steps of `grid`; none where one of them is not on it, or
/// too far from the first.
fn pack(grid: &Lattice, points: &[Point]) -> Option<Block> {
    let of = |p: &[f64; 3]| -> Option<[i64; 3]> {
        Some([
            steps(grid, 0, p[0])?,
            steps(grid, 1, p[1])?,
            steps(grid, 2, p[2])?,
        ])
    };
    let first = of(&points.first()?.0)?;
    let mut out = Vec::with_capacity(points.len());
    for (p, _) in points {
        let n = of(p)?;
        let d = |k: usize| i32::try_from(n[k] - first[k]).ok();
        out.push([d(0)?, d(1)?, d(2)?]);
    }
    Some(Block::Steps {
        first,
        steps: out.into(),
        classes: points.iter().map(|p| p.1).collect(),
    })
}

impl PackedPoints {
    /// None yet; their coordinates are thought to lie on `grid`.
    pub fn new(grid: Option<Lattice>) -> Self {
        Self {
            grid,
            ..Self::default()
        }
    }

    /// Takes a point.
    pub fn push(&mut self, p: Point) {
        self.open.push(p);
        if self.open.len() == BLOCK {
            let block = (self.grid.as_ref())
                .and_then(|g| pack(g, &self.open))
                .unwrap_or_else(|| Block::Plain(self.open.as_slice().into()));
            self.full.push(block);
            self.open.clear();
        }
    }

    /// How many.
    pub fn len(&self) -> usize {
        self.full.len() * BLOCK + self.open.len()
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Gives `visit` the points of the classes asked for, in the order they
    /// came.
    pub fn feed(&self, classes: &[u8], visit: &mut dyn FnMut(f64, f64, f64, u8)) {
        let all = self.feed_while(classes, &|| Ok(()), visit);
        debug_assert!(all.is_ok());
    }

    /// [`PackedPoints::feed`], asking `go` before each block of points
    /// whether to go on.
    pub fn feed_while(
        &self,
        classes: &[u8],
        go: &dyn Fn() -> Result<(), String>,
        visit: &mut dyn FnMut(f64, f64, f64, u8),
    ) -> Result<(), String> {
        let mut wanted = [false; 256];
        for &c in classes {
            wanted[c as usize] = true;
        }
        for block in &self.full {
            go()?;
            match (block, &self.grid) {
                (
                    Block::Steps {
                        first,
                        steps,
                        classes,
                    },
                    Some(g),
                ) => {
                    for (d, &c) in steps.iter().zip(classes) {
                        if wanted[c as usize] {
                            let v = |k: usize| at(g, k, first[k] + i64::from(d[k]));
                            visit(v(0), v(1), v(2), c);
                        }
                    }
                }
                (Block::Plain(points), _) => feed(points, classes, visit),
                (Block::Steps { .. }, None) => unreachable!("packed on a grid"),
            }
        }
        go()?;
        feed(&self.open, classes, visit);
        Ok(())
    }

    /// The bytes the points take.
    #[cfg(test)]
    pub fn bytes(&self) -> usize {
        let of = |b: &Block| match b {
            Block::Steps { steps, classes, .. } => steps.len() * 12 + classes.len(),
            Block::Plain(p) => std::mem::size_of_val(&p[..]),
        };
        self.full.iter().map(of).sum::<usize>()
            + self.open.capacity() * std::mem::size_of::<Point>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The points come back in their order, every coordinate to the bit:
    /// on a stored cloud's grid, on a COPC file's with an offset, off any
    /// grid, and with a block that has one point off the grid or far away;
    /// those on a grid take 13 bytes each.
    #[test]
    fn the_points_come_back_to_the_last_bit() {
        let scale = [0.001, 0.01, 0.000_25];
        let plain = Lattice::Grid(Grid {
            scale: [0.001; 3],
            offset: [0.0; 3],
        });
        let moved = Lattice::Grid(Grid {
            scale,
            offset: [2_600_000.0, 1_200_000.37, -12.5],
        });
        let from = Lattice::Millimetres([2_600_000.4, 1_200_000.37, 512.347]);
        let n = 3 * BLOCK + 17;
        for (grid, small) in [(plain, true), (moved, true), (from, true), (plain, false)] {
            let made: Vec<Point> = (0..n as i64)
                .map(|i| {
                    let q = [
                        i * 7919 % 9_000_000 - 40_000,
                        i * 104_729 % 5_000_000,
                        i % 300_001 - 9,
                    ];
                    let mut p = [0, 1, 2].map(|k| at(&grid, k, q[k]));
                    if !small && i == 5 {
                        p[1] += 1e-7;
                    }
                    if !small && i == BLOCK as i64 + 5 {
                        p[0] = 1e9;
                    }
                    if !small && i == 2 * BLOCK as i64 + 5 {
                        p[2] = f64::NAN;
                    }
                    (p, (i % 9) as u8)
                })
                .collect();
            for told in [Some(grid), None] {
                let mut packed = PackedPoints::new(told);
                made.iter().for_each(|p| packed.push(*p));
                for classes in [&[0u8, 1, 2, 3, 4, 5, 6, 7, 8][..], &[2, 7]] {
                    let mut back = Vec::new();
                    packed.feed(classes, &mut |x, y, z, c| {
                        back.push(([x, y, z].map(f64::to_bits), c));
                    });
                    let want: Vec<_> = (made.iter())
                        .filter(|p| classes.contains(&p.1))
                        .map(|(p, c)| (p.map(f64::to_bits), *c))
                        .collect();
                    assert!(back == want);
                }
                let steps = |b: &&Block| matches!(b, Block::Steps { .. });
                let on = packed.full.iter().filter(steps).count();
                assert_eq!(on, if small && told.is_some() { 3 } else { 0 });
                if on == 3 {
                    assert!(packed.bytes() < 13 * n + 32 * BLOCK + 1000);
                }
            }
        }
    }
}
