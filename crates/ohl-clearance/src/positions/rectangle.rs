// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A point against a **rectangle** round a position: a horizontal distance
//! H and a vertical distance V instead of one radial distance (the danger
//! trees' grow-in, 2026-12-25; [`crate::vegetation`]).
//!
//! A point p lies in the rectangle of a wire point q when it is nearer
//! than H in plan **and** nearer than V in height; the zone round the
//! wire is that of all its points together. The margin of p is
//!
//! \\( m = \min_q \max\big(d_h(p, q) - H,\; |z_p - z_q| - V\big) \\)
//!
//! negative inside the zone. H and V hold the conductor's outer size
//! ([`Shape::outer`]) both ways, so that the margin is to its surface
//! (**Conservative** for a bundle: the box round its circle).
//!
//! - A **solved wire**: exact on each straight piece. Along a piece both
//!   terms are convex, so the larger of them is, and its smallest value
//!   is at the piece's nearest place in plan, at the place at p's height,
//!   or where the two terms are equal between them.
//! - A **swing arc**: the band's region (every radius and angle of the
//!   band at every place along the axis) is cut into cells, each with a
//!   lower bound of the margin over it, the lowest cut further until its
//!   bound is within [`TOLERANCE`] of a margin found: the bound is
//!   returned (**Conservative** by at most the tolerance).

use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::f64::consts::PI;

use super::{ON_AXIS, Shape, SwingArc, WireShape};
use ohl_core::geometry::vec3::lerp;

use crate::geometry::{P3, closest_on_segment, dot, sub};

/// The margin to a swing arc is found to this, below its true value, m.
pub const TOLERANCE: f64 = 0.01;

/// The most cells looked at for one point and arc; the bound reached is
/// returned then (a lower bound all the same).
const MOST_CELLS: usize = 20_000;

/// A point's place in or near the rectangle round a position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectangleGap {
    /// max(across − H, up − V), m: negative inside the zone.
    pub margin: f64,
    /// The horizontal distance to the wire's surface where the margin is
    /// found, m (0: straight above or below it).
    pub across: f64,
    /// The vertical distance to its surface there, m.
    pub up: f64,
    /// The wire point (its centre line).
    pub at: P3,
}

/// The smallest distance of `v` from the interval `lo`–`hi` (0 inside).
fn outside(v: f64, lo: f64, hi: f64) -> f64 {
    (lo - v).max(v - hi).max(0.0)
}

/// The least of max(A(t) − h, B(t) − v) on the piece `a`–`b`, A and B the
/// horizontal and the vertical distance from `p`: (margin, place); from
/// `cut` up only a lower bound.
fn on_piece(p: P3, a: P3, b: P3, h: f64, v: f64, cut: f64) -> (f64, P3) {
    let d = sub(b, a);
    let at = |t: f64| lerp(a, b, t);
    let across = |t: f64| {
        let q = at(t);
        (p[0] - q[0]).hypot(p[1] - q[1]) - h
    };
    let up = |t: f64| (p[2] - at(t)[2]).abs() - v;
    let plan = d[0] * d[0] + d[1] * d[1];
    let level = (d[2] != 0.0).then(|| ((p[2] - a[2]) / d[2]).clamp(0.0, 1.0));
    // The nearest place in plan (a vertical piece: any, so p's height's)
    // and the place at p's height (a level piece: any, so plan's).
    let th = if plan > 0.0 {
        (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / plan).clamp(0.0, 1.0)
    } else {
        level.unwrap_or(0.0)
    };
    let tv = level.unwrap_or(th);
    let (ah, bh) = (across(th), up(th));
    if ah >= bh {
        return (ah, at(th));
    }
    let (av, bv) = (across(tv), up(tv));
    if bv >= av {
        return (bv, at(tv));
    }
    if ah.max(bv) >= cut {
        return (ah.max(bv), at(th));
    }
    // From th to tv A grows and B falls: they are equal once between.
    let (mut lo, mut hi) = (th, tv);
    for _ in 0..40 {
        let t = 0.5 * (lo + hi);
        if across(t) < up(t) {
            lo = t;
        } else {
            hi = t;
        }
    }
    // A before the crossing and B after it: neither above the true value.
    (across(lo).max(up(hi)), at(hi))
}

impl WireShape {
    /// The margin of `p` (its place `t` along the axis) to the rectangle
    /// of half sizes `h` across and `v` up round the centre line, when it
    /// is below `cut` (none: it is not).
    fn in_rectangle(&self, p: P3, t: f64, h: f64, v: f64, cut: f64) -> Option<(f64, P3)> {
        let mut best = (cut, None);
        let start = self.pieces(t).next().map_or(0, |x| x.0);
        let (mut up_done, mut down_done) = (false, false);
        // Farther than this from the centre line the margin is above m.
        let reach = |m: f64| (h + m).max(0.0).hypot((v + m).max(0.0));
        for (k, gap) in self.pieces(t) {
            if self.monotone {
                let side_up = k >= start;
                if (side_up && up_done) || (!side_up && down_done) {
                    continue;
                }
                if gap >= reach(best.0) {
                    if side_up {
                        up_done = true;
                    } else {
                        down_done = true;
                    }
                    if up_done && down_done {
                        break;
                    }
                    continue;
                }
            }
            let (a, b) = (self.wire.points[k], self.wire.points[k + 1]);
            let (m, q) = on_piece(p, a, b, h, v, best.0);
            if m < best.0 {
                best = (m, Some(q));
            }
        }
        best.1.map(|q| (best.0, q))
    }
}

/// A part of a swing arc's region: a stretch of the axis between two
/// stations, the angles and the radii within it.
#[derive(Debug, Clone, Copy)]
struct Cell {
    /// A lower bound of the margin over it.
    low: f64,
    /// The stretch: after station `k`, from fraction `t0` to `t1` of the
    /// way to the next.
    k: usize,
    t: [f64; 2],
    /// The angles, rad.
    phi: [f64; 2],
    /// The radii, m.
    rho: [f64; 2],
    /// Which way to cut it: 0 along, 1 the angles, 2 the radii.
    cut: u8,
}

impl PartialEq for Cell {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Cell {}

impl PartialOrd for Cell {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// The lowest bound first; then by place, so that the same point gives the
/// same cells in the same order always.
impl Ord for Cell {
    fn cmp(&self, other: &Self) -> Ordering {
        let key = |c: &Self| [c.low, c.t[0], c.phi[0], c.rho[0]];
        other.low.total_cmp(&self.low).then_with(|| {
            other.k.cmp(&self.k).then_with(|| {
                key(other)
                    .iter()
                    .zip(&key(self))
                    .map(|(a, b)| a.total_cmp(b))
                    .find(|o| o.is_ne())
                    .unwrap_or(Ordering::Equal)
            })
        })
    }
}

/// The smallest and largest cosine and sine over the angles `a`–`b`
/// (within ±π).
fn cos_sin(a: f64, b: f64) -> ([f64; 2], [f64; 2]) {
    let (ca, cb) = (a.cos(), b.cos());
    let (sa, sb) = (a.sin(), b.sin());
    let has = |x: f64| a <= x && x <= b;
    let cos = [ca.min(cb), if has(0.0) { 1.0 } else { ca.max(cb) }];
    let sin = [
        if has(-PI / 2.0) { -1.0 } else { sa.min(sb) },
        if has(PI / 2.0) { 1.0 } else { sa.max(sb) },
    ];
    (cos, sin)
}

/// The products of radii `r` (≥ 0) and factors `f`: smallest, largest.
fn times(r: [f64; 2], f: [f64; 2]) -> [f64; 2] {
    [
        if f[0] >= 0.0 {
            r[0] * f[0]
        } else {
            r[1] * f[0]
        },
        if f[1] >= 0.0 {
            r[1] * f[1]
        } else {
            r[0] * f[1]
        },
    ]
}

/// The point asked about, in an arc's own directions.
struct Asked {
    /// Along the axis's plan direction from A₁, to its right, height.
    h: f64,
    y: f64,
    z: f64,
    /// The rectangle's half sizes about the centre line.
    half: [f64; 2],
}

impl SwingArc {
    /// The three positions' points at the fraction `t` after station `k`,
    /// in the plane square to the axis: (down, right).
    fn section(&self, k: usize, t: f64) -> [[f64; 2]; 3] {
        let s = self.stations[k] + t * (self.stations[k + 1] - self.stations[k]);
        let centre = self.centre(s);
        std::array::from_fn(|i| {
            let v = sub(lerp(self.points[k][i], self.points[k + 1][i], t), centre);
            [dot(v, self.down), dot(v, self.right)]
        })
    }

    /// The angles and radii that hold the band everywhere on the stretch
    /// `t` after station `k`, and how far a position's point moves in the
    /// section over it.
    fn enclosing(&self, k: usize, t: [f64; 2]) -> ([f64; 2], [f64; 2], f64) {
        let (p, q) = (self.section(k, t[0]), self.section(k, t[1]));
        let mut phi = [f64::INFINITY, f64::NEG_INFINITY];
        let mut rho = [f64::INFINITY, 0.0f64];
        let mut drift = 0.0f64;
        for (a, b) in p.iter().zip(&q) {
            let (ra, rb) = (a[0].hypot(a[1]), b[0].hypot(b[1]));
            // The straight line from one to the other: nearest the axis at
            // its foot, farthest at an end.
            let flat = |v: &[f64; 2]| [v[0], v[1], 0.0];
            let (foot, _) = closest_on_segment([0.0; 3], flat(a), flat(b));
            rho = [rho[0].min(foot[0].hypot(foot[1])), rho[1].max(ra).max(rb)];
            drift = drift.max((a[0] - b[0]).hypot(a[1] - b[1]));
            let (fa, fb) = (a[1].atan2(a[0]), b[1].atan2(b[0]));
            for (r, f) in [(ra, fa), (rb, fb)] {
                if r > ON_AXIS {
                    phi = [phi[0].min(f), phi[1].max(f)];
                }
            }
            // Round the other way than through the bottom, or through the
            // axis: every angle.
            if (fa - fb).abs() >= PI && ra > ON_AXIS && rb > ON_AXIS {
                phi = [-PI, PI];
            }
        }
        if let (Some(a), Some(b)) = (self.levels.get(k), self.levels.get(k + 1)) {
            for f in t {
                let at = |i: usize| a[i] + f * (b[i] - a[i]);
                rho = [rho[0].min(at(0)), rho[1].max(at(1))];
                for e in [a, b] {
                    if e[2] <= e[3] && (a[2] > a[3] || b[2] > b[3]) {
                        phi = [phi[0].min(e[2]), phi[1].max(e[3])];
                    }
                }
                if a[2] <= a[3] && b[2] <= b[3] {
                    phi = [phi[0].min(at(2)), phi[1].max(at(3))];
                }
            }
        }
        if phi[0] > phi[1] {
            // On the axis: no angle.
            phi = [0.0, 0.0];
        }
        (phi, rho, drift)
    }

    /// The cell of the stretch `t` after station `k` within the angles
    /// `phi` and the radii `rho` (none: the band is not there), with its
    /// bound and the way to cut it.
    fn cell(&self, q: &Asked, k: usize, t: [f64; 2], phi: [f64; 2], rho: [f64; 2]) -> Option<Cell> {
        let (p, r, drift) = self.enclosing(k, t);
        let phi = [phi[0].max(p[0]), phi[1].min(p[1])];
        let rho = [rho[0].max(r[0]), rho[1].min(r[1])];
        if phi[0] > phi[1] || rho[0] > rho[1] {
            return None;
        }
        let u = self.axis.u;
        let uh = u[0].hypot(u[1]);
        let at = |f: f64| self.stations[k] + f * (self.stations[k + 1] - self.stations[k]);
        let s = [at(t[0]), at(t[1])];
        let (cos, sin) = cos_sin(phi[0], phi[1]);
        // Below the axis square to it, and to its right.
        let x = times(rho, cos);
        let y = times(rho, sin);
        let tilt = if u[2] >= 0.0 {
            [x[0] * u[2], x[1] * u[2]]
        } else {
            [x[1] * u[2], x[0] * u[2]]
        };
        let along = outside(q.h, s[0] * uh + tilt[0], s[1] * uh + tilt[1]);
        let beside = outside(q.y, y[0], y[1]);
        let rise = [s[0] * u[2], s[1] * u[2]];
        let height = outside(
            q.z,
            self.axis.a1[2] + rise[0].min(rise[1]) - x[1] * uh,
            self.axis.a1[2] + rise[0].max(rise[1]) - x[0] * uh,
        );
        let (a, b) = (along.hypot(beside) - q.half[0], height - q.half[1]);
        // What each way of cutting it can gain, by the term that counts
        // (both when that one is nearly exact).
        let ds = s[1] - s[0];
        let turn = rho[1] * (cos[1] - cos[0]);
        let swing = rho[1] * (sin[1] - sin[0]);
        let thick = rho[1] - rho[0];
        let across = [ds * uh + drift, swing + turn * u[2].abs(), thick];
        let up = [ds * u[2].abs() + drift, turn * uh, thick];
        let counts = |g: &[f64; 3]| g.iter().sum::<f64>() > 0.5 * TOLERANCE;
        let gain = if a >= b && counts(&across) {
            across
        } else if b > a && counts(&up) {
            up
        } else {
            [across[0] + up[0], across[1] + up[1], across[2] + up[2]]
        };
        let cut = if gain[0] >= gain[1] && gain[0] >= gain[2] {
            0
        } else if gain[1] >= gain[2] {
            1
        } else {
            2
        };
        Some(Cell {
            low: a.max(b),
            k,
            t,
            phi,
            rho,
            cut,
        })
    }

    /// The margin of `p` to the rectangle of half sizes `half` (across,
    /// up) round every point of the band, when it is below `cut` (none: it
    /// is not): a lower bound within [`TOLERANCE`] (positive margins,
    /// which only say how far a point is, within a tenth of them), with
    /// the band's point nearest to it that was looked at.
    fn in_rectangle(&self, p: P3, half: [f64; 2], cut: f64) -> Option<(f64, P3)> {
        let u = self.axis.u;
        let uh = u[0].hypot(u[1]);
        let v = sub(p, self.axis.a1);
        // A vertical axis has no direction in plan of its own: the plan
        // directions of `down` and `right`.
        let along = if uh > 1e-9 {
            [u[0] / uh, u[1] / uh]
        } else {
            [self.down[0], self.down[1]]
        };
        if uh <= 1e-9 {
            return self.beside_a_vertical_axis(p, half, cut);
        }
        let q = Asked {
            h: v[0] * along[0] + v[1] * along[1],
            y: dot(v, self.right),
            z: p[2],
            half,
        };
        let whole = ([-PI, PI], [0.0, f64::INFINITY]);
        let mut open: BinaryHeap<Cell> = (0..self.stations.len() - 1)
            .filter_map(|k| self.cell(&q, k, [0.0, 1.0], whole.0, whole.1))
            .filter(|c| c.low < cut)
            .collect();
        let mut best = (f64::INFINITY, p);
        let mut looked = 0usize;
        while let Some(c) = open.pop() {
            looked += 1;
            let near = TOLERANCE.max(0.1 * c.low);
            if c.low >= best.0 - near || looked > MOST_CELLS {
                return Some((c.low, best.1));
            }
            // The band's own point nearest to the cell's middle.
            let mid = |x: [f64; 2]| 0.5 * (x[0] + x[1]);
            let s = self.stations[c.k] + mid(c.t) * (self.stations[c.k + 1] - self.stations[c.k]);
            let place = self.place(s);
            let w = self.point(
                place.centre,
                mid(c.rho).clamp(place.inner, place.radius),
                mid(c.phi).clamp(place.from, place.to),
            );
            let m = ((p[0] - w[0]).hypot(p[1] - w[1]) - half[0]).max((p[2] - w[2]).abs() - half[1]);
            if m < best.0 {
                best = (m, w);
            }
            let halves = |x: [f64; 2]| [[x[0], mid(x)], [mid(x), x[1]]];
            for i in 0..2 {
                let child = match c.cut {
                    0 => self.cell(&q, c.k, halves(c.t)[i], c.phi, c.rho),
                    1 => self.cell(&q, c.k, c.t, halves(c.phi)[i], c.rho),
                    _ => self.cell(&q, c.k, c.t, c.phi, halves(c.rho)[i]),
                };
                if let Some(mut child) = child.filter(|x| x.low < cut) {
                    // Never below its parent's.
                    child.low = child.low.max(c.low);
                    open.push(child);
                }
            }
        }
        None
    }

    /// The margin to an arc about a vertical axis (no span has one): the
    /// whole band's extent as one box (**Conservative**).
    fn beside_a_vertical_axis(&self, p: P3, half: [f64; 2], cut: f64) -> Option<(f64, P3)> {
        let r = self.spread();
        let ends =
            [self.stations[0], self.stations[self.stations.len() - 1]].map(|s| self.centre(s)[2]);
        let c = self.centre(self.stations[0]);
        let across = ((p[0] - c[0]).hypot(p[1] - c[1]) - r).max(0.0);
        let up = outside(p[2], ends[0].min(ends[1]), ends[0].max(ends[1]));
        let m = (across - half[0]).max(up - half[1]);
        (m < cut).then_some((m, c))
    }
}

impl Shape {
    /// The margin of `p` (its place `t` along the span's axis) to the
    /// rectangle of `across` and `up` (m, from the conductor's surface)
    /// round this position, when it is below `cut`; none: it is not.
    pub fn in_rectangle(
        &self,
        p: P3,
        t: f64,
        across: f64,
        up: f64,
        cut: f64,
    ) -> Option<RectangleGap> {
        let outer = self.outer();
        let (h, v) = (across + outer, up + outer);
        let (margin, at) = match self {
            Shape::Wire(w) => w.in_rectangle(p, t, h, v, cut)?,
            Shape::Arc(a) => a.in_rectangle(p, [h, v], cut)?,
        };
        Some(RectangleGap {
            margin,
            across: ((p[0] - at[0]).hypot(p[1] - at[1]) - outer).max(0.0),
            up: ((p[2] - at[2]).abs() - outer).max(0.0),
            at,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::Axis;
    use super::*;
    use crate::checks::Wire;

    fn wire(points: Vec<P3>) -> Wire {
        Wire {
            section: "S".into(),
            span: 0,
            circuit: "c".into(),
            phase: "L1".into(),
            potential: None,
            bundle: vec![],
            points,
            ends: vec![],
            surface_radius: 0.0,
            polyline_error: 0.0,
            other_shape: false,
            under: None,
        }
    }

    /// A 100 m span from (0, 0, 20) rising by `rise`, its sag `sag` turned
    /// by `phi` about the axis (positive to the right).
    fn hanging(ax: &Axis, phi: f64, sag: f64) -> WireShape {
        let points = (0..=20)
            .map(|k| {
                let t = f64::from(k) / 20.0;
                let r = 4.0 * sag * t * (1.0 - t);
                std::array::from_fn(|i| {
                    ax.a1[i]
                        + t * ax.length * ax.u[i]
                        + r * (phi.cos() * ax.down[i] + phi.sin() * ax.right[i])
                })
            })
            .collect();
        WireShape::new(wire(points), ax)
    }

    fn arc(rise: f64, level: bool) -> SwingArc {
        let ax = Axis::new([0.0, 0.0, 20.0], [100.0, 0.0, 20.0 + rise]).unwrap();
        let phi = 40f64.to_radians();
        let (l, s, r) = (
            hanging(&ax, -phi, 5.0),
            hanging(&ax, 0.0, 4.0),
            hanging(&ax, phi, 5.0),
        );
        if level {
            let half = hanging(&ax, 0.6 * phi, 4.6);
            SwingArc::with_levels(ax, &l, &s, &r, &[&half], 0.0).unwrap()
        } else {
            SwingArc::with_margin(ax, &l, &s, &r, 0.0).unwrap()
        }
    }

    /// The numbers 0 to 1 of a fixed sequence.
    fn numbers() -> impl FnMut() -> f64 {
        let mut s = 2025_u64;
        move || {
            s = s
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (s >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    fn margin(p: P3, q: P3, h: f64, v: f64) -> f64 {
        ((p[0] - q[0]).hypot(p[1] - q[1]) - h).max((p[2] - q[2]).abs() - v)
    }

    /// One straight piece from (0, 0, 10) to (10, 0, 20), H = 2, V = 3, by
    /// hand. Straight below its middle, 4 m down, (5, 0, 11): going back
    /// along the piece by t metres the height gap falls from 4 to 4 − t,
    /// the distance in plan grows to t: t − 2 = 4 − t − 3 at t = 1.5,
    /// margin −0.5. 3 m beside the middle, at its height: 3 − 2 = 1. 4 m
    /// above its upper end: the plan distance grows as the gap grows, so
    /// at the end itself: 4 − 3 = 1.
    #[test]
    fn a_piece_by_hand() {
        let (a, b) = ([0.0, 0.0, 10.0], [10.0, 0.0, 20.0]);
        let at = |p: P3| on_piece(p, a, b, 2.0, 3.0, f64::INFINITY);
        let (m, q) = at([5.0, 0.0, 11.0]);
        assert!((m + 0.5).abs() < 1e-9, "{m}");
        assert!((q[0] - 3.5).abs() < 1e-9, "{q:?}");
        assert!((at([5.0, 3.0, 15.0]).0 - 1.0).abs() < 1e-12);
        assert!((at([10.0, 0.0, 24.0]).0 - 1.0).abs() < 1e-12);
        // A vertical piece (a wire going straight down): beside it 2.5 m
        // at a height it has: 0.5.
        let (m, _) = on_piece(
            [2.5, 0.0, 15.0],
            [0.0, 0.0, 10.0],
            [0.0, 0.0, 20.0],
            2.0,
            3.0,
            f64::INFINITY,
        );
        assert!((m - 0.5).abs() < 1e-12);
    }

    /// A solved wire: the margin is the least over 40 000 of its points,
    /// never above it and less than their spacing below it.
    #[test]
    fn a_wire_is_exact() {
        let ax = Axis::new([0.0, 0.0, 20.0], [100.0, 0.0, 35.0]).unwrap();
        let w = hanging(&ax, 0.7, 5.0);
        let n = 2000;
        let points: Vec<P3> = w
            .wire
            .points
            .windows(2)
            .flat_map(|s| (0..=n).map(|k| lerp(s[0], s[1], f64::from(k) / f64::from(n))))
            .collect();
        let mut r = numbers();
        let mut inside = 0;
        for _ in 0..600 {
            let p = [r() * 130.0 - 15.0, r() * 24.0 - 12.0, r() * 40.0 + 5.0];
            let least = points
                .iter()
                .map(|q| margin(p, *q, 3.0, 5.0))
                .fold(f64::INFINITY, f64::min);
            let found = w.in_rectangle(p, ax.along(p), 3.0, 5.0, 8.0);
            match found {
                Some((m, q)) => {
                    assert!(m <= least + 1e-9 && m >= least - 0.003, "{m} {least}");
                    assert!(margin(p, q, 3.0, 5.0) <= m + 1e-6);
                    inside += usize::from(m < 0.0);
                }
                None => assert!(least >= 8.0, "{least}"),
            }
        }
        assert!(inside > 20, "{inside} inside");
    }

    /// The swing arc by hand (still air: sag 4 m; blown ±40° with sag
    /// 5 m), H = 3, V = 1 about the centre line. The point 6 m to the
    /// right of the axis at the height of the blown wire's lowest point:
    /// that point lies 5 sin 40° = 3.214 m to the right, 2.786 m from it
    /// in plan, no other point of the band is nearer: 2.786 − 3 = −0.214.
    /// Straight below mid-span, 7 m under the axis: the band's lowest
    /// point is 5 m under it: 2 − 1 = 1.
    #[test]
    fn the_swing_arc_by_hand() {
        let a = arc(0.0, false);
        let phi = 40f64.to_radians();
        let z = 20.0 - 5.0 * phi.cos();
        let (m, _) = a
            .in_rectangle([50.0, -6.0, z], [3.0, 1.0], 5.0)
            .expect("near");
        let by_hand = 6.0 - 5.0 * phi.sin() - 3.0;
        assert!((by_hand + 0.214).abs() < 1e-3);
        assert!(m <= by_hand + 1e-9 && m >= by_hand - TOLERANCE, "{m}");
        let (m, _) = a
            .in_rectangle([50.0, 0.0, 13.0], [3.0, 1.0], 5.0)
            .expect("near");
        assert!((0.9..=1.0 + 1e-9).contains(&m), "{m}");
        // Farther than asked: none.
        assert!(
            a.in_rectangle([50.0, 0.0, 13.0], [3.0, 1.0], 0.9)
                .is_none_or(|x| x.0 < 0.9)
        );
        assert!(
            a.in_rectangle([50.0, 30.0, 13.0], [3.0, 1.0], 5.0)
                .is_none()
        );
    }

    /// The swing arc against a fine sampling of its band, level and
    /// rising, with and without a level between: never above the least
    /// margin of a sampled point (safe side), and the point it names lies
    /// on the band with a margin within the tolerance of it.
    #[test]
    fn the_swing_arc_is_never_above_the_true_margin() {
        for (rise, level) in [(0.0, false), (25.0, false), (25.0, true)] {
            let a = arc(rise, level);
            let mut samples = Vec::new();
            for i in 0..=200 {
                let place = a.place(a.stations[0] + f64::from(i) / 200.0 * a.axis.length);
                for j in 0..=24 {
                    for t in [0.0, 0.5, 1.0] {
                        let phi = place.from + f64::from(j) / 24.0 * (place.to - place.from);
                        let r = place.inner + t * (place.radius - place.inner);
                        samples.push(a.point(place.centre, r, phi));
                    }
                }
            }
            let mut r = numbers();
            let mut inside = 0;
            for _ in 0..600 {
                let p = [r() * 130.0 - 15.0, r() * 24.0 - 12.0, r() * 45.0 + 5.0];
                let least = samples
                    .iter()
                    .map(|q| margin(p, *q, 3.0, 4.0))
                    .fold(f64::INFINITY, f64::min);
                match a.in_rectangle(p, [3.0, 4.0], 5.0) {
                    Some((m, q)) => {
                        assert!(m <= least + 1e-9, "{m} {least} {p:?}");
                        let there = margin(p, q, 3.0, 4.0);
                        assert!(
                            there <= m + TOLERANCE.max(0.12 * m.abs()) + 1e-9,
                            "{there} {m} {p:?}"
                        );
                        assert!(a.nearest(q).0 < 1e-6, "on the band");
                        inside += usize::from(m < 0.0);
                    }
                    None => assert!(least >= 5.0, "{least} {p:?}"),
                }
            }
            assert!(inside > 15, "{inside} inside");
        }
    }
}
