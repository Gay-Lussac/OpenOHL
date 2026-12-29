// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Where a ground surface ends in plan: its rim, the outer edge and the
//! edges of its holes. A check that looks for ground within a distance of
//! a wire has seen all of it only where no rim lies nearer than that
//! ([`Terrain::rim_distance`]).
//!
//! The rim is found square by square, each when first asked about, and kept
//! with the surface: a line's wires lie over the same squares in every
//! weather case.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::Terrain;

type P2 = [f64; 2];

/// A straight piece of the rim.
type Piece = [P2; 2];

/// The side of a square, m.
const SIDE: f64 = 64.0;

/// How far outside an edge ground is looked for, m: a crack narrower than
/// this between two triangles is no end of the ground.
const CRACK: f64 = 0.01;

type Square = Arc<OnceLock<Vec<Piece>>>;

/// The squares looked at so far.
#[derive(Default)]
pub(crate) struct Rims(Mutex<HashMap<(i64, i64), Square>>);

impl Terrain {
    /// How near the ground's rim — its outer edge or the edge of a hole —
    /// comes to the segment `a`–`b` in plan, if within `radius`: the
    /// distance, m, and where along the segment (0–1). None: there is
    /// ground everywhere within `radius` of the segment, or nowhere (the
    /// segment lies outside; [`Terrain::profile`] tells).
    ///
    /// Cost: the triangles of each square of 64 m near the segment once
    /// for the surface, then the pieces of rim there.
    pub fn rim_distance(&self, a: P2, b: P2, radius: f64) -> Option<(f64, f64)> {
        let key = |v: f64| (v / SIDE).floor() as i64;
        let lo = |k: usize| key(a[k].min(b[k]) - radius);
        let hi = |k: usize| key(a[k].max(b[k]) + radius);
        let mut best: Option<(f64, f64)> = None;
        let mut from = [lo(0), lo(1)];
        let mut to = [hi(0), hi(1)];
        // Looking kilometres away: only where there is ground (2026-12-29: a
        // typed distance of 1 000 km kept 1 000 million squares).
        let steps = |k: usize| to[k] as f64 - from[k] as f64 + 1.0;
        if steps(0) * steps(1) > 4096.0 {
            let (low, high) = self.reaches()?;
            for k in 0..2 {
                from[k] = from[k].max(key(low[k]).saturating_sub(1));
                to[k] = to[k].min(key(high[k]).saturating_add(1));
            }
        }
        for i in from[0]..=to[0] {
            for j in from[1]..=to[1] {
                let square = {
                    let mut all = self.rims.0.lock().expect("not poisoned");
                    Arc::clone(all.entry((i, j)).or_default())
                };
                for r in square.get_or_init(|| self.rim_in(i, j)) {
                    let (d, t) = between([a, b], *r);
                    if d <= radius && best.is_none_or(|(most, _)| d < most) {
                        best = Some((d, t));
                    }
                }
            }
        }
        best
    }

    /// The pieces of the rim in square (`i`, `j`): the triangles' edges
    /// that are no other triangle's, where there is no ground beside them
    /// either (of a mesh whose triangles do not share all their corners).
    fn rim_in(&self, i: i64, j: i64) -> Vec<Piece> {
        /// An edge: its ends' bits in order, its triangle, its side there.
        type Edge = ([u64; 4], usize, u8);
        let lo = [i as f64 * SIDE, j as f64 * SIDE];
        let hi = [lo[0] + SIDE, lo[1] + SIDE];
        let half = SIDE / 2.0;
        let bits = |p: P2| [p[0].to_bits(), p[1].to_bits()];
        let mut edges: Vec<Edge> = Vec::new();
        let sides = |c: [[f64; 3]; 3], e: usize| {
            [e, (e + 1) % 3, (e + 2) % 3].map(|k| [c[k][0] + 0.0, c[k][1] + 0.0])
        };
        // A triangle with an edge in the square is among these, so an edge
        // in the square met once is no other triangle's.
        self.triangles_near_indexed(lo[0] + half, lo[1] + half, half, |k, corners| {
            for e in 0..3 {
                let [p, q, _] = sides(corners, e);
                let (u, v) = (bits(p).min(bits(q)), bits(p).max(bits(q)));
                edges.push(([u[0], u[1], v[0], v[1]], k, e as u8));
            }
        });
        // (A triangle can be visited more than once.)
        edges.sort_unstable();
        edges.dedup();
        let mut out = Vec::new();
        for same in edges.chunk_by(|a, b| a.0 == b.0) {
            let &[(_, k, e)] = same else {
                continue;
            };
            let [p, q, third] = sides(self.corners(k), usize::from(e));
            let Some([p, q]) = clipped(p, q, lo, hi) else {
                continue;
            };
            let d = [q[0] - p[0], q[1] - p[1]];
            let length = d[0].hypot(d[1]);
            let side = d[0] * (third[1] - p[1]) - d[1] * (third[0] - p[0]);
            if length < 1e-9 || side == 0.0 {
                continue;
            }
            // Just outside the edge: the parts without ground.
            let off = -side.signum() * CRACK / length;
            let out_of = |p: P2| [p[0] - d[1] * off, p[1] + d[0] * off];
            let mut piece = |from: f64, to: f64| {
                if (to - from) * length > CRACK {
                    let at = |t: f64| [p[0] + d[0] * t, p[1] + d[1] * t];
                    out.push([at(from), at(to)]);
                }
            };
            let mut reached = 0.0;
            for run in self.profile(out_of(p), out_of(q)) {
                let (Some(first), Some(last)) = (run.first(), run.last()) else {
                    continue;
                };
                piece(reached, first.t);
                reached = last.t.max(reached);
            }
            piece(reached, 1.0);
        }
        out
    }
}

/// The part of the segment `a`–`b` in the box `lo`–`hi`.
fn clipped(a: P2, b: P2, lo: P2, hi: P2) -> Option<Piece> {
    let d = [b[0] - a[0], b[1] - a[1]];
    let (mut from, mut to) = (0.0f64, 1.0f64);
    for k in 0..2 {
        if d[k] == 0.0 {
            if a[k] < lo[k] || a[k] > hi[k] {
                return None;
            }
            continue;
        }
        let (t, u) = ((lo[k] - a[k]) / d[k], (hi[k] - a[k]) / d[k]);
        from = from.max(t.min(u));
        to = to.min(t.max(u));
    }
    let at = |t: f64| [a[0] + d[0] * t, a[1] + d[1] * t];
    (from <= to).then(|| [at(from), at(to)])
}

/// The distance of two segments in plan, and where along the first (0–1).
pub(crate) fn between([a, b]: Piece, [p, q]: Piece) -> (f64, f64) {
    let sub = |a: P2, b: P2| [a[0] - b[0], a[1] - b[1]];
    let cross = |u: P2, v: P2| u[0] * v[1] - u[1] * v[0];
    let (d, e, w) = (sub(b, a), sub(q, p), sub(p, a));
    let den = cross(d, e);
    if den != 0.0 {
        let (t, u) = (cross(w, e) / den, cross(w, d) / den);
        if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
            return (0.0, t);
        }
    }
    // Else at an end of one of them.
    let nearest = |x: P2, [a, b]: Piece| {
        let d = sub(b, a);
        let n = d[0] * d[0] + d[1] * d[1];
        let v = sub(x, a);
        let t = if n > 0.0 {
            ((v[0] * d[0] + v[1] * d[1]) / n).clamp(0.0, 1.0)
        } else {
            0.0
        };
        ((v[0] - d[0] * t).hypot(v[1] - d[1] * t), t)
    };
    [
        nearest(p, [a, b]),
        nearest(q, [a, b]),
        (nearest(a, [p, q]).0, 0.0),
        (nearest(b, [p, q]).0, 1.0),
    ]
    .into_iter()
    .min_by(|x, y| x.0.total_cmp(&y.0))
    .expect("four")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Points every 10 m over 300 m × 200 m, a pond of 40 m × 40 m left out.
    fn with_a_pond() -> Vec<[f64; 3]> {
        (0..=30)
            .flat_map(|i| (0..=20).map(move |j| [10.0 * i as f64, 10.0 * j as f64, 5.0]))
            .filter(|p| !(p[0] > 100.0 && p[0] < 140.0 && p[1] > 80.0 && p[1] < 120.0))
            .collect()
    }

    /// The outer edge and a hole's, by hand; nothing within the radius;
    /// the same for the ground held in pieces.
    #[test]
    fn how_near_the_grounds_edge_comes() {
        let points = with_a_pond();
        let one = Terrain::from_xyz(&points, Some(15.0)).unwrap();
        let pieces = Terrain::of_pieces(crate::pieces::of_points(&points, 15.0).unwrap()).unwrap();
        for ground in [one, pieces] {
            // 30 m inside the lower edge.
            let near = |a, b, r| ground.rim_distance(a, b, r);
            assert_eq!(near([20.0, 30.0], [80.0, 30.0], 19.9), None);
            let (d, _) = near([30.0, 30.0], [80.0, 30.0], 40.0).unwrap();
            assert!((d - 30.0).abs() < 1e-9, "{d}");
            // Towards the right edge: at its end.
            let (d, t) = near([200.0, 100.0], [280.0, 100.0], 50.0).unwrap();
            assert!((d - 20.0).abs() < 1e-9 && (t - 1.0).abs() < 1e-9);
            // Past the pond, 12 m below it.
            let (d, t) = near([20.0, 68.0], [220.0, 68.0], 15.0).unwrap();
            assert!(
                (d - 12.0).abs() < 1e-9 && (0.4..=0.6).contains(&t),
                "{d} {t}"
            );
            assert_eq!(near([20.0, 68.0], [220.0, 68.0], 11.9), None);
            // Across it: 0; all outside, far from any edge: none.
            assert_eq!(near([20.0, 100.0], [220.0, 100.0], 5.0).unwrap().0, 0.0);
            assert_eq!(near([900.0, 0.0], [990.0, 0.0], 50.0), None);
            // However far is looked.
            let far = near([20.0, 68.0], [220.0, 68.0], 1000.0);
            assert!(far.is_some());
            for r in [3000.0, 1e6, 1e12, 1e300] {
                assert_eq!(near([20.0, 68.0], [220.0, 68.0], r), far, "{r}");
            }
        }
    }

    /// A mesh whose neighbours do not share their corners (one side in one
    /// piece, the other in two) has ground on both sides of it: no rim.
    #[test]
    fn a_side_split_on_one_side_is_no_end_of_the_ground() {
        let points = vec![
            [0.0, 0.0, 0.0],
            [100.0, 0.0, 0.0],
            [50.0, 40.0, 0.0],
            [50.0, 0.0, 0.0],
            [50.0, -40.0, 0.0],
        ];
        // Above the side 0–1 whole; below it split at point 3.
        let mesh = Terrain::from_mesh(points, vec![[0, 1, 2], [0, 4, 3], [3, 4, 1]]).unwrap();
        let (d, _) = mesh
            .rim_distance([50.0, 10.0], [50.0, -10.0], 60.0)
            .unwrap();
        // The nearest edges are the slanting outer ones: from (50, 10) to
        // the line through (0, 0) and (50, 40).
        assert!((d - (50.0f64 * 40.0 - 50.0 * 10.0) / 50.0f64.hypot(40.0)).abs() < 1e-6);
    }
}
