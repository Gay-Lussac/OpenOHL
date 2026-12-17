// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A centreline to project many points on ([`Centre`]; 2026-12-17):
//! [`ohl_line::route::project`] goes through every piece of it for every
//! point — two thirds of a profile's time on a route of hundreds of
//! pieces. Here the pieces far from the point are left out by the boxes
//! of their runs; the answer is that function's, bit for bit.

use ohl_line::Point;

/// Pieces in a run.
const RUN: usize = 16;

/// A piece is left out when its run's box is farther than the nearest
/// piece found by more than this, m (far above the rounding of either).
const MARGIN: f64 = 1e-3;

/// A piece of the centreline: its start, its direction, its length and
/// where it starts along the centreline.
#[derive(Debug, Clone, Copy)]
struct Piece {
    from: Point,
    u: [f64; 2],
    len: f64,
    start: f64,
}

/// A centreline to project many points on.
#[derive(Debug)]
pub(crate) struct Centre {
    pieces: Vec<Piece>,
    /// Lowest and highest x and y of each run of [`RUN`] pieces.
    boxes: Vec<[[f64; 2]; 2]>,
}

impl Centre {
    pub fn of(polyline: &[Point]) -> Self {
        let mut pieces = Vec::with_capacity(polyline.len());
        let mut ends = Vec::with_capacity(polyline.len());
        let mut start = 0.0;
        for w in polyline.windows(2) {
            let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            let len = dx.hypot(dy);
            if len == 0.0 {
                continue;
            }
            pieces.push(Piece {
                from: w[0],
                u: [dx / len, dy / len],
                len,
                start,
            });
            ends.push([w[0], w[1]]);
            start += len;
        }
        let boxes = ends
            .chunks(RUN)
            .map(|run| {
                let mut b = [[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]];
                for p in run.iter().flatten() {
                    for k in 0..2 {
                        b[0][k] = b[0][k].min(p[k]);
                        b[1][k] = b[1][k].max(p[k]);
                    }
                }
                b
            })
            .collect();
        Self { pieces, boxes }
    }

    /// Goes through the pieces `of`, as [`ohl_line::route::project`].
    fn nearest(&self, of: std::ops::Range<usize>, p: Point, best: &mut (f64, f64, f64)) {
        for s in &self.pieces[of] {
            let [ux, uy] = s.u;
            let (px, py) = (p[0] - s.from[0], p[1] - s.from[1]);
            let along = (px * ux + py * uy).clamp(0.0, s.len);
            let (cx, cy) = (px - along * ux, py - along * uy);
            let d2 = cx * cx + cy * cy;
            if d2 < best.0 {
                // Right of the direction (ux, uy) is (uy, -ux).
                *best = (d2, s.start + along, px * uy - py * ux);
            }
        }
    }

    /// [`ohl_line::route::project`]: (station, signed offset).
    pub fn project(&self, p: Point) -> (f64, f64) {
        let run = |k: usize| k * RUN..((k + 1) * RUN).min(self.pieces.len());
        let away = |b: &[[f64; 2]; 2]| {
            let d = |k: usize| (b[0][k] - p[k]).max(p[k] - b[1][k]).max(0.0);
            d(0).hypot(d(1))
        };
        let mut best = (f64::INFINITY, 0.0, 0.0);
        if self.boxes.len() > 2 {
            // How far the nearest piece is at most: that of the nearest
            // run.
            let near = self
                .boxes
                .iter()
                .enumerate()
                .map(|(k, b)| (away(b), k))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map_or(0, |(_, k)| k);
            let mut most = (f64::INFINITY, 0.0, 0.0);
            self.nearest(run(near), p, &mut most);
            let most = most.0.sqrt() + MARGIN;
            // In order: of pieces as near as each other, the first.
            for (k, b) in self.boxes.iter().enumerate() {
                if away(b) > most {
                    continue;
                }
                self.nearest(run(k), p, &mut best);
            }
        } else {
            self.nearest(0..self.pieces.len(), p, &mut best);
        }
        (best.1, best.2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same station and offset as going through every piece, bit for
    /// bit: points near, far, on the corners and as far from two pieces.
    #[test]
    fn a_point_is_projected_as_on_the_whole_centreline() {
        // A line of 200 bends in project coordinates, one point twice, and
        // a loop back over itself.
        let mut centre: Vec<Point> = (0..200)
            .map(|k| {
                let t = f64::from(k);
                [
                    2.6e6 + 310.0 * t * (0.02 * t).cos(),
                    1.2e6 + 170.0 * t * (0.05 * t).sin(),
                    0.0,
                ]
            })
            .collect();
        centre.insert(50, centre[50]);
        centre.extend(centre.clone().into_iter().rev().step_by(7));
        for centre in [&centre[..], &centre[..9], &centre[..1], &[]] {
            let fast = Centre::of(centre);
            let check = |p: Point| {
                let (a, b) = (fast.project(p), ohl_line::route::project(centre, p));
                assert_eq!(
                    (a.0.to_bits(), a.1.to_bits()),
                    (b.0.to_bits(), b.1.to_bits()),
                    "{p:?}"
                );
            };
            let mut seed = 1u64;
            let mut next = || {
                seed = seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                (seed >> 33) as f64 / f64::from(1u32 << 31)
            };
            for (k, c) in centre.iter().enumerate() {
                check(*c);
                let d = centre[(k + 1) % centre.len()];
                check([0.5 * (c[0] + d[0]), 0.5 * (c[1] + d[1]), 5.0]);
                for far in [3.0, 300.0, 30_000.0] {
                    check([
                        c[0] + far * (next() - 0.5),
                        c[1] + far * (next() - 0.5),
                        1.0,
                    ]);
                }
            }
            check([f64::NAN, 1.0, 0.0]);
        }
    }
}
