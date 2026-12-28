// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A background's grid of heights kept below the project's own ground
//! ([`crate::server_ground`]): lowered at the corners of every cell the
//! ground reaches, by as much as the grid's surface rises above the ground
//! anywhere in that cell, and no more. Along a slope both share, that is
//! next to nothing.

use std::collections::HashMap;

use ohl_terrain::Terrain;

/// Cells from this size on are held against the lowest place of every
/// [`SQUARE`] of the ground instead of its triangles, m.
pub const LARGE: f64 = 128.0;

/// Side of these squares, m.
const SQUARE: f64 = 16.0;

/// The lowest place of the ground in each square of [`SQUARE`] m it
/// reaches, by the square's column and row.
pub type Lowest = HashMap<(i32, i32), f32>;

/// [`Lowest`] of part `part` of `ground`.
pub fn lowest(ground: &Terrain, part: usize) -> Lowest {
    let mut out = Lowest::new();
    let at = |v: f64| (v / SQUARE).floor() as i32;
    for t in ground.part_triangles(part).1 {
        let z = t.iter().fold(f64::INFINITY, |a, p| a.min(p[2])) as f32;
        if !z.is_finite() {
            continue;
        }
        let (lo, hi) = around(&t);
        for y in at(lo[1])..=at(hi[1]) {
            for x in at(lo[0])..=at(hi[0]) {
                let low = out.entry((x, y)).or_insert(z);
                *low = low.min(z);
            }
        }
    }
    out
}

fn around(t: &[[f64; 3]; 3]) -> ([f64; 2], [f64; 2]) {
    let of = |k: usize, f: fn(f64, f64) -> f64| f(f(t[0][k], t[1][k]), t[2][k]);
    (
        [of(0, f64::min), of(1, f64::min)],
        [of(0, f64::max), of(1, f64::max)],
    )
}

/// A square grid of heights: `side` points along, `cell` m apart, row by
/// row from its north-west corner `at`; NaN: none.
#[derive(Debug)]
pub struct Grid {
    /// Its north-west corner.
    pub at: [f64; 2],
    /// Between two points, m.
    pub cell: f64,
    /// Points along it.
    pub side: usize,
    /// Its heights, m.
    pub z: Vec<f64>,
    /// How far each point is to go down, m.
    down: Vec<f64>,
}

impl Grid {
    /// Of `z`.
    pub fn new(at: [f64; 2], cell: f64, side: usize, z: Vec<f64>) -> Self {
        debug_assert_eq!(z.len(), side * side);
        Self {
            at,
            cell,
            side,
            down: vec![0.0; z.len()],
            z,
        }
    }

    /// Lowest and highest (x, y).
    pub fn area(&self) -> ([f64; 2], [f64; 2]) {
        let wide = self.cell * (self.side - 1) as f64;
        (
            [self.at[0], self.at[1] - wide],
            [self.at[0] + wide, self.at[1]],
        )
    }

    /// The columns and rows of cells between `lo` and `hi`, in cells.
    fn cells(&self, lo: [f64; 2], hi: [f64; 2]) -> [std::ops::Range<usize>; 2] {
        [0, 1].map(|k| {
            let last = (self.side - 1) as f64;
            let from = lo[k].floor().clamp(0.0, last) as usize;
            let to = (hi[k].floor() + 1.0).clamp(0.0, last) as usize;
            from..to.max(from)
        })
    }

    /// The corners of half `half` of cell (i, j): north-west (0) or
    /// south-east (1) of its diagonal.
    fn corners(&self, i: usize, j: usize, half: usize) -> [usize; 3] {
        let a = j * self.side + i;
        let (b, c) = (a + 1, a + self.side);
        if half == 0 { [a, b, c] } else { [c + 1, c, b] }
    }

    /// The half's height at (u, v), from its corner along its two sides.
    fn height(&self, [a, b, c]: [usize; 3], [u, v]: [f64; 2]) -> f64 {
        let z = &self.z;
        z[a] + u * (z[b] - z[a]) + v * (z[c] - z[a])
    }

    fn lower(&mut self, corners: [usize; 3], by: f64) {
        // (NaN: no surface there.)
        if by > 0.0 {
            for k in corners {
                self.down[k] = self.down[k].max(by);
            }
        }
    }

    /// Holds the grid `under` m below triangle `t` of the ground.
    pub fn below(&mut self, t: &[[f64; 3]; 3], under: f64) {
        // In cells, rows to the south.
        let p = t.map(|p| {
            [
                (p[0] - self.at[0]) / self.cell,
                (self.at[1] - p[1]) / self.cell,
                p[2],
            ]
        });
        if p.iter().flatten().any(|v| !v.is_finite()) {
            return;
        }
        let (lo, hi) = around(&p);
        let [columns, rows] = self.cells(lo, hi);
        for j in rows {
            for i in columns.clone() {
                for half in 0..2 {
                    // From the half's own corner: u, v ≥ 0, u + v ≤ 1.
                    let q = p.map(|p| {
                        let (u, v) = (p[0] - i as f64, p[1] - j as f64);
                        if half == 0 {
                            [u, v, p[2]]
                        } else {
                            [1.0 - u, 1.0 - v, p[2]]
                        }
                    });
                    let corners = self.corners(i, j, half);
                    let mut by = f64::NEG_INFINITY;
                    // (Both are planes here: farthest apart at a corner of
                    // what they share.)
                    each_corner_shared(&q, |[u, v, z]| {
                        by = by.max(self.height(corners, [u, v]) - (z - under));
                    });
                    self.lower(corners, by);
                }
            }
        }
    }

    /// Holds the grid `under` m below `low`, the lowest place of square
    /// (x, y).
    fn below_square(&mut self, (x, y): (i32, i32), low: f64, under: f64) {
        let (x, y) = (f64::from(x) * SQUARE, f64::from(y) * SQUARE);
        let lo = [
            (x - self.at[0]) / self.cell,
            (self.at[1] - y - SQUARE) / self.cell,
        ];
        let wide = SQUARE / self.cell;
        let [columns, rows] = self.cells(lo, [lo[0] + wide, lo[1] + wide]);
        for j in rows {
            for i in columns.clone() {
                for half in 0..2 {
                    let corners = self.corners(i, j, half);
                    let mut by = f64::NEG_INFINITY;
                    for k in 0..4 {
                        // The square's corners, on the half's plane.
                        let u = lo[0] + wide * f64::from(k & 1) - i as f64;
                        let v = lo[1] + wide * f64::from(k >> 1) - j as f64;
                        let at = if half == 0 {
                            [u, v]
                        } else {
                            [1.0 - u, 1.0 - v]
                        };
                        by = by.max(self.height(corners, at) - (low - under));
                    }
                    self.lower(corners, by);
                }
            }
        }
    }

    /// Holds the grid `under` m below `ground`; `lowest` gives [`Lowest`]
    /// of a part.
    pub fn below_ground<L: std::ops::Deref<Target = Lowest>>(
        &mut self,
        ground: &Terrain,
        under: f64,
        lowest: impl Fn(usize) -> L,
    ) {
        let (lo, hi) = self.area();
        let meets = |a: [f64; 2], b: [f64; 2]| (0..2).all(|k| a[k] <= hi[k] && b[k] >= lo[k]);
        for part in ground.parts_at(lo, hi) {
            if self.cell < LARGE {
                for t in ground.part_triangles(part).1 {
                    let (a, b) = around(&t);
                    if meets(a, b) {
                        self.below(&t, under);
                    }
                }
            } else {
                for (at, low) in lowest(part).iter() {
                    let a = [f64::from(at.0) * SQUARE, f64::from(at.1) * SQUARE];
                    if meets(a, a.map(|v| v + SQUARE)) {
                        self.below_square(*at, f64::from(*low), under);
                    }
                }
            }
        }
    }

    /// The heights lowered, and by how much at most.
    pub fn lowered(self) -> (Vec<f64>, f64) {
        let most = self.down.iter().copied().fold(0.0, f64::max);
        let z = self.z.iter().zip(&self.down).map(|(z, d)| z - d);
        (z.collect(), most)
    }
}

/// The corners of what triangle `t` shares with the triangle u ≥ 0, v ≥ 0,
/// u + v ≤ 1.
fn each_corner_shared(t: &[[f64; 3]; 3], mut visit: impl FnMut([f64; 3])) {
    // How far inside each of the three sides.
    let sides: [fn(&[f64; 3]) -> f64; 3] = [|p| p[0], |p| p[1], |p| 1.0 - p[0] - p[1]];
    let within = |p: &[f64; 3]| sides.iter().all(|s| s(p) >= 0.0);
    if t.iter().all(within) {
        t.iter().for_each(|p| visit(*p));
        return;
    }
    if sides.iter().any(|s| t.iter().all(|p| s(p) < 0.0)) {
        return;
    }
    // (Three corners, one more at most for each side.)
    let mut now: Vec<[f64; 3]> = t.to_vec();
    let mut next = Vec::with_capacity(6);
    for side in sides {
        next.clear();
        for k in 0..now.len() {
            let (a, b) = (now[k], now[(k + 1) % now.len()]);
            let (p, q) = (side(&a), side(&b));
            if p >= 0.0 {
                next.push(a);
            }
            if (p >= 0.0) != (q >= 0.0) {
                let f = p / (p - q);
                next.push([0, 1, 2].map(|c| a[c] + f * (b[c] - a[c])));
            }
        }
        std::mem::swap(&mut now, &mut next);
    }
    now.into_iter().for_each(visit);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numbers from 0 to 1, the same each time.
    fn numbers(seed: u64) -> impl FnMut() -> f64 {
        let mut x = seed;
        move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x % 1_000_003) as f64 / 1_000_003.0
        }
    }

    /// A ground strip along a slope, rough, and a coarse grid of the same
    /// slope with errors of its own.
    fn both(cell: f64, rough: f64) -> (Terrain, Grid) {
        let mut r = numbers(77);
        let slope = |x: f64, y: f64| 500.0 + 0.6 * x - 0.3 * y;
        let mut points = Vec::new();
        for i in 0..160 {
            for j in 0..14 {
                let (x, y) = (3.0 * f64::from(i) + r(), 210.0 + 3.0 * f64::from(j) + r());
                points.push([x, y, slope(x, y) + rough * (r() - 0.5)]);
            }
        }
        let ground = Terrain::from_xyz(&points, Some(20.0)).unwrap();
        let side = 2 + (560.0 / cell).ceil() as usize;
        let at = [-31.0, 517.0];
        let mut z = Vec::new();
        for j in 0..side {
            for i in 0..side {
                let (x, y) = (at[0] + i as f64 * cell, at[1] - j as f64 * cell);
                z.push(slope(x, y) + 4.0 * (r() - 0.5));
            }
        }
        (ground, Grid::new(at, cell, side, z))
    }

    #[test]
    fn the_grid_lies_below_the_ground_everywhere() {
        for cell in [1.7, 8.0, 40.0, 130.0, 260.0] {
            let (ground, mut g) = both(cell, 1.5);
            let all: HashMap<usize, Lowest> = (0..ground.num_parts())
                .map(|k| (k, lowest(&ground, k)))
                .collect();
            let before = g.z.clone();
            g.below_ground(&ground, 1.0, |k| &all[&k]);
            let (at, side) = (g.at, g.side);
            let (z, most) = g.lowered();
            // (Along a shared slope: hardly lowered, no trench.)
            // (By squares: as much more as the slope falls across one.)
            let steep = if cell < LARGE { 0.0 } else { 1.2 * SQUARE };
            assert!(most > 1.0 && most < 6.5 + steep, "cell {cell}: {most}");
            let g = Grid::new(at, cell, side, z);
            let mut r = numbers(5);
            let mut met = 0;
            for _ in 0..20_000 {
                let (x, y) = (500.0 * r(), 200.0 + 60.0 * r());
                let Some(h) = ground.height(x, y) else {
                    continue;
                };
                met += 1;
                let (u, v) = ((x - at[0]) / cell, (at[1] - y) / cell);
                let (i, j) = (u.floor(), v.floor());
                let (a, b) = (u - i, v - j);
                let (half, p) = if a + b <= 1.0 {
                    (0, [a, b])
                } else {
                    (1, [1.0 - a, 1.0 - b])
                };
                let s = g.height(g.corners(i as usize, j as usize, half), p);
                assert!(s <= h - 1.0 + 1e-6, "cell {cell}: {s} above {h}");
            }
            assert!(met > 5000);
            // Away from the ground nothing changes.
            let far = g.z.iter().zip(&before).enumerate();
            for (k, (now, was)) in far {
                let y = at[1] - (k / side) as f64 * cell;
                if (y - 230.0).abs() > 25.0 + 1.5 * cell + SQUARE {
                    assert_eq!(now, was);
                }
            }
        }
    }

    #[test]
    fn where_there_is_no_height_nothing_is_lowered() {
        let (ground, g) = both(8.0, 0.0);
        let mut g = Grid::new(g.at, 8.0, g.side, vec![f64::NAN; g.z.len()]);
        let none = Lowest::new();
        g.below_ground(&ground, 1.0, |_| &none);
        assert_eq!(g.lowered().1, 0.0);
    }
}
