// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **A plate's outline notched round a part standing in its thickness**
//! (O44 L34, decision 29's plate, question 41 (a); the decision of
//! 2026-12-04).
//!
//! A flat plate on a member's flange was laid out only where its outline
//! — convex, cut straight where it had to stop short — was clear of every
//! part of the joint in its thickness. Where a member of the joint stands
//! in that outline (a face diagonal passing a horizontal's level leg, the
//! other angle of a built-up member) no straight cut clears it without
//! taking the plate from under its own ends. A notch does: the outline
//! follows the part's footprint, clear of it by half the gap, and the
//! plate goes on on both sides of it.
//!
//! This module holds the geometry only: the footprint grown by the
//! clearance ([`grown`]) and the outline less it ([`bite`]), for the
//! planner ([`crate::joint_layout`]) and for the run that writes the
//! outline ([`crate::layout_run`]). A notched outline is a simple polygon
//! that is no longer convex; the file's `outline` carries it as it carries
//! any outline given by hand (no new file form), the plate's solid, its
//! clash pieces and its area read it as such, and the plate checks take
//! the nearest edge from each bolt — a notch's edge where that is nearer.

/// The signed area of `p` (2D; positive: counter-clockwise).
pub(crate) fn area2(p: &[[f64; 2]]) -> f64 {
    let n = p.len();
    (0..n)
        .map(|i| p[i][0] * p[(i + 1) % n][1] - p[(i + 1) % n][0] * p[i][1])
        .sum::<f64>()
        / 2.0
}

/// `p` turning counter-clockwise.
fn ccw(p: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut q = p.to_vec();
    if area2(&q) < 0.0 {
        q.reverse();
    }
    q
}

/// Whether `q` lies inside the simple polygon `p` (crossings of a ray to
/// +x; a point on the boundary: either).
pub(crate) fn inside(p: &[[f64; 2]], q: [f64; 2]) -> bool {
    let mut inside = false;
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        if (a[1] > q[1]) != (b[1] > q[1]) {
            let x = a[0] + (q[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            if x > q[0] {
                inside = !inside;
            }
        }
    }
    inside
}

/// The convex polygon `foot` grown by `by` all round, its corners kept
/// square (each edge moved out by `by`, the neighbours met again): the
/// notch that clears the part by `by`. *As cut*: no radius at its corners
/// (a re-entrant corner is drilled or rounded in the shop by the
/// fabricator's own rule; the notch's size is not changed by it).
pub(crate) fn grown(foot: &[[f64; 2]], by: f64) -> Vec<[f64; 2]> {
    let p = ccw(foot);
    // Corners closer than a hundredth of a millimetre are one.
    let mut q: Vec<[f64; 2]> = Vec::with_capacity(p.len());
    for c in p {
        if q.last()
            .is_none_or(|l: &[f64; 2]| (l[0] - c[0]).hypot(l[1] - c[1]) > 1e-5)
        {
            q.push(c);
        }
    }
    while q.len() > 1 && {
        let (f, l) = (q[0], q[q.len() - 1]);
        (f[0] - l[0]).hypot(f[1] - l[1]) <= 1e-5
    } {
        q.pop();
    }
    let n = q.len();
    if n < 3 {
        return Vec::new();
    }
    // Each edge's line moved out: a point of it and its direction.
    let lines: Vec<([f64; 2], [f64; 2])> = (0..n)
        .map(|i| {
            let (a, b) = (q[i], q[(i + 1) % n]);
            let e = [b[0] - a[0], b[1] - a[1]];
            let l = e[0].hypot(e[1]);
            let d = [e[0] / l, e[1] / l];
            // Outward of a counter-clockwise polygon: to the right.
            ([a[0] + d[1] * by, a[1] - d[0] * by], d)
        })
        .collect();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let (p0, d0) = lines[(i + n - 1) % n];
        let (p1, d1) = lines[i];
        let den = d0[0] * d1[1] - d0[1] * d1[0];
        if den.abs() < 1e-9 {
            // In line: the corner moved out alone.
            out.push([q[i][0] + d1[1] * by, q[i][1] - d1[0] * by]);
            continue;
        }
        let w = [p1[0] - p0[0], p1[1] - p0[1]];
        let t = (w[0] * d1[1] - w[1] * d1[0]) / den;
        out.push([p0[0] + d0[0] * t, p0[1] + d0[1] * t]);
    }
    out
}

/// What [`bite`] found.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Bite {
    /// The two do not meet: the outline as it was.
    Apart,
    /// The outline less the notch: one simple polygon, counter-clockwise.
    Notched(Vec<[f64; 2]>),
    /// No notch: `cut` lies inside the outline (a hole), covers it, cuts
    /// it in two, or meets its boundary in a corner (not decided).
    None,
}

/// The simple polygon `poly` (2D, either turning) less the convex `cut`,
/// where `cut` crosses its boundary exactly twice — it bites the outline
/// from one side: the outline's own corners outside `cut`, then `cut`'s
/// corners inside the outline, in order.
pub(crate) fn bite(poly: &[[f64; 2]], cut: &[[f64; 2]]) -> Bite {
    let p = ccw(poly);
    let c = ccw(cut);
    let (n, m) = (p.len(), c.len());
    if n < 3 || m < 3 {
        return Bite::None;
    }
    // Where an edge of the outline crosses an edge of the notch: the
    // outline's edge and how far along it, the notch's alike, the point.
    struct Cross {
        i: usize,
        t: f64,
        k: usize,
        s: f64,
        at: [f64; 2],
    }
    let mut xs: Vec<Cross> = Vec::new();
    for i in 0..n {
        let (a, b) = (p[i], p[(i + 1) % n]);
        let e = [b[0] - a[0], b[1] - a[1]];
        for k in 0..m {
            let (u, v) = (c[k], c[(k + 1) % m]);
            let f = [v[0] - u[0], v[1] - u[1]];
            let den = e[0] * f[1] - e[1] * f[0];
            if den.abs() < 1e-14 {
                continue;
            }
            let w = [u[0] - a[0], u[1] - a[1]];
            let t = (w[0] * f[1] - w[1] * f[0]) / den;
            let s = (w[0] * e[1] - w[1] * e[0]) / den;
            if (0.0..1.0).contains(&t) && (0.0..1.0).contains(&s) {
                xs.push(Cross {
                    i,
                    t,
                    k,
                    s,
                    at: [a[0] + e[0] * t, a[1] + e[1] * t],
                });
            }
        }
    }
    if xs.is_empty() {
        let any_in = c.iter().any(|q| inside(&p, *q));
        let covers = p.iter().any(|q| inside(&c, *q));
        return if any_in || covers {
            Bite::None
        } else {
            Bite::Apart
        };
    }
    if xs.len() != 2 {
        return Bite::None;
    }
    // Along the outline: which crossing goes into the notch.
    let goes_in = |x: &Cross| {
        let (a, b) = (p[x.i], p[(x.i + 1) % n]);
        let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-12);
        let t = x.t + 1e-7 / l;
        inside(&c, [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t])
    };
    let (g0, g1) = (goes_in(&xs[0]), goes_in(&xs[1]));
    if g0 == g1 {
        return Bite::None;
    }
    let (enter, exit) = if g0 {
        (&xs[0], &xs[1])
    } else {
        (&xs[1], &xs[0])
    };
    let mut out: Vec<[f64; 2]> = vec![exit.at];
    // The outline's corners from where it leaves the notch to where it
    // enters it.
    let mut i = exit.i;
    let same_edge = exit.i == enter.i && exit.t < enter.t;
    if !same_edge {
        loop {
            i = (i + 1) % n;
            out.push(p[i]);
            if i == enter.i {
                break;
            }
        }
    }
    out.push(enter.at);
    // The notch's corners inside the outline, against its own turning,
    // from where the outline enters it to where it leaves it.
    let direct = enter.k == exit.k && enter.s > exit.s;
    if !direct {
        let mut k = enter.k;
        loop {
            if !inside(&p, c[k]) {
                return Bite::None;
            }
            out.push(c[k]);
            k = (k + m - 1) % m;
            if k == exit.k {
                break;
            }
        }
    }
    // Corners twice over taken out.
    let mut clean: Vec<[f64; 2]> = Vec::with_capacity(out.len());
    for q in out {
        if clean
            .last()
            .is_none_or(|l: &[f64; 2]| (l[0] - q[0]).hypot(l[1] - q[1]) > 1e-9)
        {
            clean.push(q);
        }
    }
    if clean.len() > 1 {
        let (f, l) = (clean[0], clean[clean.len() - 1]);
        if (f[0] - l[0]).hypot(f[1] - l[1]) <= 1e-9 {
            clean.pop();
        }
    }
    let (a0, a1) = (area2(&p), area2(&clean));
    if clean.len() < 3 || a1 <= 1e-12 || a1 >= a0 {
        return Bite::None;
    }
    Bite::Notched(clean)
}

/// [`bite`] on a plate's outline in space: the planar `outline` (3D, its
/// corners in order) less the convex `cut` (3D, laid into the outline's
/// plane). The outline as it was where the two do not meet; none where
/// the notch cannot be made (see [`Bite::None`]).
pub(crate) fn bite3(outline: &[[f64; 3]], cut: &[[f64; 3]]) -> Option<Vec<[f64; 3]>> {
    use ohl_core::geometry::vec3::{add, cross, dot, norm, scale, sub};
    if outline.len() < 3 {
        return None;
    }
    let n = crate::welds::polygon_normal(outline)?;
    let u0 = sub(outline[1], outline[0]);
    let u = scale(u0, 1.0 / norm(u0).max(1e-12));
    let v = cross(n, u);
    let flat = |q: &[f64; 3]| {
        let d = sub(*q, outline[0]);
        [dot(d, u), dot(d, v)]
    };
    let p: Vec<[f64; 2]> = outline.iter().map(flat).collect();
    let c: Vec<[f64; 2]> = cut.iter().map(flat).collect();
    match bite(&p, &c) {
        Bite::Apart => Some(outline.to_vec()),
        Bite::Notched(q) => Some(
            q.iter()
                .map(|q| add(outline[0], add(scale(u, q[0]), scale(v, q[1]))))
                .collect(),
        ),
        Bite::None => None,
    }
}

/// A corner turns inwards where the sine of its turn is below minus this
/// (about 6°): outlines are written in rounded millimetres, and a corner
/// of a convex outline may then turn inwards by a rounding (measured on
/// written files: sines down to a few hundredths); a notch's corners turn
/// by far more. The program's value.
const INWARDS: f64 = 0.1;

/// Whether the simple polygon `p` has a corner turning inwards (it is
/// notched: not convex), by more than a rounding ([`INWARDS`]).
pub(crate) fn notched(p: &[[f64; 2]]) -> bool {
    let q = ccw(p);
    let n = q.len();
    n > 3
        && (0..n).any(|i| {
            let (a, b, c) = (q[(i + n - 1) % n], q[i], q[(i + 1) % n]);
            let (e, f) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
            let l = e[0].hypot(e[1]) * f[0].hypot(f[1]);
            l > 1e-18 && (e[0] * f[1] - e[1] * f[0]) / l < -INWARDS
        })
}

/// The corners of the simple polygon `p` turning inwards (a notch's inner
/// corners), in `p`'s own order.
pub(crate) fn inner_corners(p: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let sg = area2(p).signum();
    let n = p.len();
    (0..n)
        .filter(|&i| {
            let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
            let (e, f) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
            let l = e[0].hypot(e[1]) * f[0].hypot(f[1]);
            l > 1e-18 && sg * (e[0] * f[1] - e[1] * f[0]) / l < -INWARDS
        })
        .map(|i| p[i])
        .collect()
}

/// From `o` along `d` (unit) to the boundary of the simple polygon `p`:
/// the nearest crossing and the farthest (a notch in the way: the ray
/// leaves the steel at the first and the plate at the last). None where no
/// edge is crossed.
pub(crate) fn ray_span(p: &[[f64; 2]], o: [f64; 2], d: [f64; 2]) -> Option<(f64, f64)> {
    let mut out: Option<(f64, f64)> = None;
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        let e = [b[0] - a[0], b[1] - a[1]];
        let den = d[0] * e[1] - d[1] * e[0];
        if den.abs() < 1e-14 {
            continue;
        }
        let w = [a[0] - o[0], a[1] - o[1]];
        let t = (w[0] * e[1] - w[1] * e[0]) / den;
        let s = (w[0] * d[1] - w[1] * d[0]) / den;
        if t >= 0.0 && (-1e-12..=1.0 + 1e-12).contains(&s) {
            out = Some(out.map_or((t, t), |(lo, hi): (f64, f64)| (lo.min(t), hi.max(t))));
        }
    }
    out
}

/// The width of the plate `p` a section **symmetric about a force's
/// line** crosses at `o` on that line (`across`: unit, square to the
/// force): twice the smaller distance from `o` to the plate's boundary
/// either way — its edge or a notch, the nearer. 0 where `o` lies in a
/// notch or outside the plate. *On the safe side*: the steel beyond the
/// nearer boundary's mirror image carries nothing, so that the section
/// taken has its centre on the force's line (no bending in the plate's
/// plane from a notch on one side).
pub(crate) fn symmetric_width(p: &[[f64; 2]], o: [f64; 2], across: [f64; 2]) -> f64 {
    if !inside(p, o) {
        return 0.0;
    }
    let back = [-across[0], -across[1]];
    match (ray_span(p, o, across), ray_span(p, o, back)) {
        (Some(a), Some(b)) => 2.0 * a.0.min(b.0),
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::{Bite, area2, bite, grown, inner_corners, notched, ray_span, symmetric_width};

    /// By hand, on a plate 200 × 100 mm with a notch 30 mm wide and 25 mm
    /// deep in its lower edge from 85 to 115 mm: it has two inner corners,
    /// at the notch's top. A force along x at y = 60 mm: the section at
    /// the notch (x = 100 mm) reaches 40 mm up to the edge and 35 mm down
    /// to the notch — 2 · 35 = 70 mm symmetric about the force's line (50
    /// mm beside the notch, at x = 50 mm: 2 · 40 = 80 mm). At y = 10 mm
    /// the line passes through the notch: nothing. A ray along the plate
    /// at y = 10 mm from x = 20 mm leaves the steel after 65 mm (the
    /// notch) and the plate after 180 mm.
    #[test]
    fn a_section_at_a_notch_is_symmetric_about_the_forces_line() {
        let plate = rect(0.0, 0.0, 0.200, 0.100);
        let Bite::Notched(p) = bite(&plate, &rect(0.085, -0.015, 0.115, 0.025)) else {
            panic!("a notch");
        };
        let mut c = inner_corners(&p);
        c.sort_by(|a, b| a[0].total_cmp(&b[0]));
        assert_eq!(c.len(), 2);
        assert!((c[0][0] - 0.085).abs() < 1e-12 && (c[0][1] - 0.025).abs() < 1e-12);
        assert!((c[1][0] - 0.115).abs() < 1e-12 && (c[1][1] - 0.025).abs() < 1e-12);
        let up = [0.0, 1.0];
        assert!((symmetric_width(&p, [0.100, 0.060], up) - 0.070).abs() < 1e-12);
        assert!((symmetric_width(&p, [0.050, 0.060], up) - 0.080).abs() < 1e-12);
        assert_eq!(symmetric_width(&p, [0.100, 0.010], up), 0.0);
        let (near, far) = ray_span(&p, [0.020, 0.010], [1.0, 0.0]).unwrap();
        assert!((near - 0.065).abs() < 1e-12 && (far - 0.180).abs() < 1e-12);
        assert!(inner_corners(&plate).is_empty());
    }

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<[f64; 2]> {
        vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
    }

    /// By hand: a plate 200 × 100 mm, a part's footprint 20 × 30 mm
    /// standing over its lower edge from 90 to 110 mm (10 mm below the
    /// edge to 20 mm above it), grown by 5 mm: the notch 30 mm wide and
    /// 25 mm deep, so 200 · 100 − 30 · 25 = 19 250 mm² are left, with
    /// eight corners, two of them turning inwards.
    #[test]
    fn a_notch_from_one_edge_takes_its_rectangle() {
        let plate = rect(0.0, 0.0, 0.200, 0.100);
        let foot = rect(0.090, -0.010, 0.110, 0.020);
        let cut = grown(&foot, 0.005);
        assert!((area2(&cut) - 0.030 * 0.040).abs() < 1e-12, "{cut:?}");
        let Bite::Notched(p) = bite(&plate, &cut) else {
            panic!("a notch");
        };
        assert_eq!(p.len(), 8, "{p:?}");
        assert!((area2(&p) - 0.019_250).abs() < 1e-12, "{}", area2(&p));
        assert!(notched(&p) && !notched(&plate));
        // The same with the outline turning the other way.
        let mut back = plate.clone();
        back.reverse();
        let Bite::Notched(q) = bite(&back, &cut) else {
            panic!("a notch");
        };
        assert!((area2(&q) - 0.019_250).abs() < 1e-12);
    }

    /// A footprint over a corner takes the corner (by hand: 200 × 100
    /// less 25 × 25 = 19 375 mm²); one in the middle would be a hole, one
    /// across the whole plate would cut it in two, one beside it leaves
    /// it as it was.
    #[test]
    fn a_corner_is_taken_a_hole_or_two_pieces_are_not() {
        let plate = rect(0.0, 0.0, 0.200, 0.100);
        let Bite::Notched(p) = bite(&plate, &rect(-0.010, -0.010, 0.025, 0.025)) else {
            panic!("a notch");
        };
        assert!((area2(&p) - 0.019_375).abs() < 1e-12, "{}", area2(&p));
        assert_eq!(bite(&plate, &rect(0.090, 0.040, 0.110, 0.060)), Bite::None);
        assert_eq!(bite(&plate, &rect(0.090, -0.010, 0.110, 0.110)), Bite::None);
        assert_eq!(
            bite(&plate, &rect(-0.010, -0.010, 0.210, 0.110)),
            Bite::None
        );
        assert_eq!(bite(&plate, &rect(0.300, 0.0, 0.320, 0.020)), Bite::Apart);
    }

    /// A second notch from the same edge of a plate already notched (by
    /// hand: 19 250 − 30 · 25 = 18 500 mm²), and one whose two crossings
    /// lie on one edge of the notch (a part wider than the plate's edge is
    /// long there is not: it would take the edge's corners).
    #[test]
    fn a_plate_already_notched_takes_a_second_notch() {
        let plate = rect(0.0, 0.0, 0.200, 0.100);
        let Bite::Notched(p) = bite(&plate, &rect(0.085, -0.015, 0.115, 0.025)) else {
            panic!("a notch");
        };
        let Bite::Notched(q) = bite(&p, &rect(0.150, -0.015, 0.180, 0.025)) else {
            panic!("a second notch");
        };
        assert!((area2(&q) - 0.018_500).abs() < 1e-12, "{}", area2(&q));
        assert_eq!(q.len(), 12);
    }
}
