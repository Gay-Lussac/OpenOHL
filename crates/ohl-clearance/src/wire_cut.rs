// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Cross-sections at the findings of the wire clearance check (roadmap O34
//! part 3, the printable wire clearance report): what the check had at a
//! finding's place, kept while its wires are at hand — the vertical plane
//! square to the wire (in plan) through the wire point found; the other
//! wire of a pair near that plane (its piece within [`NEAR`] of it and
//! where it crosses it), in its own case and wind; the other wires
//! crossing the plane in the finding's wind position; the ground along it.
//! Nothing is computed again and no finding changes: a cut only reads the
//! wires the check measured.
//!
//! [`cut`] is cheap (the two wires' points once) and is made when a
//! finding is recorded; [`WireIndex::add_wires`] and [`add_ground`] add
//! the surroundings afterwards to the findings drawn only (at most
//! [`crate::zone_cut::MAX_CUTS`]).

use ohl_terrain::Terrain;

use crate::checks::Wire;
use crate::geometry::P3;
// Where a wire crosses a plane: as the zone check's cross-sections take it.
use crate::zone_cut::{CutWire, MAX_HALF_WIDTH, MIN_HALF_WIDTH, crossings};

/// How far along the wire a pair's other wire is kept each side of the
/// plane, m: a crossing wire shows as a line across, a wire beside as a
/// short piece.
pub const NEAR: f64 = 10.0;

/// A cross-section at a wire clearance finding.
#[derive(Debug, Clone, PartialEq)]
pub struct WireCut {
    /// The wire point found (on the wire's axis): the plane's origin.
    pub origin: P3,
    /// The wire's direction in plan there (unit, x y), the plane's normal.
    pub along: [f64; 2],
    /// How far it reaches each side of the wire point, m.
    pub half_width: f64,
    /// The target point found (on the other wire's axis for a pair).
    pub target: P3,
    /// The other wire of a pair: its piece within [`NEAR`] of the plane
    /// (as measured, in its own case and wind).
    pub other: Option<OtherWire>,
    /// The wires crossing the plane in the finding's wind position (its
    /// own and the other among them when they cross), within the half
    /// width; empty until added ([`WireIndex::add_wires`]).
    pub wires: Vec<CutWire>,
    /// The surroundings were added (the wires crossing the plane).
    pub surroundings: bool,
    /// Some wires of the line were not at hand to add ([`WireIndex::of_line`]:
    /// of routes not checked, or not solved).
    pub part: bool,
    /// Found on the swing arc between the blowouts: the two wires at that
    /// swing only (the other wires' positions there are not kept).
    pub swing: bool,
    /// The ground along the plane (pieces where there is ground).
    pub ground: Vec<Vec<P3>>,
    /// The vertical zone's half width across, m (a vertical rule's band in
    /// plan; a screen's band), none for a radial rule.
    pub zone_width: Option<f64>,
}

/// A pair's other wire at a cross-section.
#[derive(Debug, Clone, PartialEq)]
pub struct OtherWire {
    /// Its section id (`jumper:<id>`, or `<line>:<section>` of another
    /// line), a jumper's other shape said ([`Wire::named_section`]).
    pub section: String,
    /// Its span (0 for a jumper).
    pub span: usize,
    /// Its points within [`NEAR`] of the plane along the wire, the ends
    /// cut at that distance.
    pub near: Vec<P3>,
    /// Where it crosses the plane, if it does within the half width.
    pub at: Option<P3>,
}

impl WireCut {
    /// Across, right looking along the wire (unit, x y).
    pub fn across(&self) -> [f64; 2] {
        [self.along[1], -self.along[0]]
    }

    /// `p` in the plane: (across from the wire point, m; height, m).
    pub fn uz(&self, p: P3) -> [f64; 2] {
        let o = self.origin;
        let a = self.across();
        [(p[0] - o[0]) * a[0] + (p[1] - o[1]) * a[1], p[2]]
    }

    /// How far `p` lies off the plane along the wire, m (ahead positive).
    pub fn off(&self, p: P3) -> f64 {
        let o = self.origin;
        (p[0] - o[0]) * self.along[0] + (p[1] - o[1]) * self.along[1]
    }

    /// The plane's ends in plan (x y), each `half_width` from the origin.
    pub fn ends(&self) -> ([f64; 2], [f64; 2]) {
        let (o, a, h) = (self.origin, self.across(), self.half_width);
        (
            [o[0] - h * a[0], o[1] - h * a[1]],
            [o[0] + h * a[0], o[1] + h * a[1]],
        )
    }
}

/// The direction in plan (unit) of the piece of `points` nearest `p`; none
/// when it stands vertical or there is no piece.
fn direction_at(points: &[P3], p: P3) -> Option<[f64; 2]> {
    let mut best: Option<(f64, [f64; 2])> = None;
    for w in points.windows(2) {
        let (q, _) = crate::geometry::closest_on_segment(p, w[0], w[1]);
        let d = crate::geometry::distance(p, q);
        let dir = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
        let n = dir[0].hypot(dir[1]);
        if n > 1e-9 && best.is_none_or(|(b, _)| d < b) {
            best = Some((d, [dir[0] / n, dir[1] / n]));
        }
    }
    best.map(|(_, d)| d)
}

/// The signed distance of `p` from the plane through `o` square to
/// `along`.
fn signed(p: &P3, o: P3, along: [f64; 2]) -> f64 {
    (p[0] - o[0]) * along[0] + (p[1] - o[1]) * along[1]
}

fn lerp(a: P3, b: P3, t: f64) -> P3 {
    [
        a[0] + t * (b[0] - a[0]),
        a[1] + t * (b[1] - a[1]),
        a[2] + t * (b[2] - a[2]),
    ]
}

/// The piece of `points` within `near` of the plane (through `o`, square
/// to `along`), its ends cut there: the run of points around the closest
/// approach to `target` (a wire crossing the plane twice keeps the run at
/// the finding).
fn near_piece(points: &[P3], o: P3, along: [f64; 2], near: f64, target: P3) -> Vec<P3> {
    if points.len() < 2 {
        return points.to_vec();
    }
    // The piece nearest the target.
    let mut k = 0;
    let mut best = f64::INFINITY;
    for (i, w) in points.windows(2).enumerate() {
        let (q, _) = crate::geometry::closest_on_segment(target, w[0], w[1]);
        let d = crate::geometry::distance(target, q);
        if d < best {
            best = d;
            k = i;
        }
    }
    let s = |p: &P3| signed(p, o, along);
    let inside = |p: &P3| s(p).abs() <= near;
    // Out from piece k both ways while inside, each end cut at ±near.
    let mut out: Vec<P3> = Vec::new();
    let mut lo = k;
    while lo > 0 && inside(&points[lo]) {
        lo -= 1;
    }
    let mut hi = k + 1;
    while hi + 1 < points.len() && inside(&points[hi]) {
        hi += 1;
    }
    let clip = |a: P3, b: P3| -> Option<(P3, P3)> {
        // The part of a–b with |s| <= near.
        let (sa, sb) = (s(&a), s(&b));
        let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
        let ds = sb - sa;
        for bound in [-near, near] {
            if ds.abs() < 1e-12 {
                if (bound < 0.0 && sa < bound) || (bound > 0.0 && sa > bound) {
                    return None;
                }
                continue;
            }
            let t = (bound - sa) / ds;
            if (bound < 0.0) == (ds > 0.0) {
                t0 = t0.max(t);
            } else {
                t1 = t1.min(t);
            }
        }
        (t0 <= t1).then(|| (lerp(a, b, t0), lerp(a, b, t1)))
    };
    for i in lo..hi {
        if let Some((a, b)) = clip(points[i], points[i + 1]) {
            if out.last() != Some(&a) {
                out.push(a);
            }
            out.push(b);
        }
    }
    out
}

/// The pieces of `points` within `half` of `o` across (the first run
/// meeting the band; the ends cut at its edges).
fn within_across(points: &[P3], o: P3, across: [f64; 2], half: f64) -> Vec<P3> {
    let u = |p: &P3| (p[0] - o[0]) * across[0] + (p[1] - o[1]) * across[1];
    let mut out: Vec<P3> = Vec::new();
    for w in points.windows(2) {
        let (ua, ub) = (u(&w[0]), u(&w[1]));
        let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
        let du = ub - ua;
        if du.abs() < 1e-12 {
            if ua.abs() > half {
                continue;
            }
        } else {
            let (ta, tb) = ((-half - ua) / du, (half - ua) / du);
            t0 = t0.max(ta.min(tb));
            t1 = t1.min(ta.max(tb));
            if t0 > t1 {
                if !out.is_empty() {
                    break;
                }
                continue;
            }
        }
        let (a, b) = (lerp(w[0], w[1], t0), lerp(w[0], w[1], t1));
        if out.last() != Some(&a) {
            if !out.is_empty() {
                break;
            }
            out.push(a);
        }
        out.push(b);
    }
    out
}

/// The cross-section of a finding between wire `a` (its point found
/// `wire_point`) and `target` — on wire `b` for a pair, else the ground or
/// a point; `required` the distance required (for its width),
/// `zone_width` the vertical zone's half width across (none: radial).
/// The surroundings are added later ([`WireIndex::add_wires`],
/// [`add_ground`]).
///
/// Expected cost: linear in the two wires' points (a few microseconds).
pub fn cut(
    a: &Wire,
    b: Option<&Wire>,
    wire_point: P3,
    target: P3,
    required: f64,
    zone_width: Option<f64>,
) -> WireCut {
    // Square to the wire (in plan) where the point was found; a wire
    // standing vertical there: square to the target's direction.
    let along = direction_at(&a.points, wire_point).unwrap_or_else(|| {
        let d = [target[0] - wire_point[0], target[1] - wire_point[1]];
        let n = d[0].hypot(d[1]);
        if n > 1e-9 {
            [-d[1] / n, d[0] / n]
        } else {
            [1.0, 0.0]
        }
    });
    let o = wire_point;
    let across = [along[1], -along[0]];
    let target_u = ((target[0] - o[0]) * across[0] + (target[1] - o[1]) * across[1]).abs();
    let half_width = (target_u.max(required).max(zone_width.unwrap_or(0.0)) + 10.0)
        .clamp(MIN_HALF_WIDTH, MAX_HALF_WIDTH);
    let other = b.map(|b| OtherWire {
        section: b.named_section(),
        span: b.span,
        at: crossings(&b.points, o, along, half_width)
            .into_iter()
            .min_by(|x, y| {
                crate::geometry::distance(*x, target)
                    .total_cmp(&crate::geometry::distance(*y, target))
            }),
        // Its piece near the plane, within the half width across.
        near: within_across(
            &near_piece(&b.points, o, along, NEAR, target),
            o,
            across,
            half_width,
        ),
    });
    WireCut {
        origin: o,
        along,
        half_width,
        target,
        other,
        wires: Vec::new(),
        surroundings: false,
        part: false,
        swing: false,
        ground: Vec::new(),
        zone_width,
    }
}

/// The ground along the cut's plane from `terrain`.
pub fn add_ground(cut: &mut WireCut, terrain: &Terrain) {
    let (a, b) = cut.ends();
    cut.ground = terrain
        .profile(a, b)
        .into_iter()
        .map(|piece| piece.into_iter().map(|g| g.point).collect::<Vec<_>>())
        .filter(|p| p.len() >= 2)
        .collect();
}

/// The wires of one wind position, by their box's least x (to find those
/// meeting a plane).
pub struct WireIndex<'a> {
    wires: Vec<([f64; 4], &'a Wire)>,
    /// The widest box in x, m.
    widest: f64,
    /// Not every wire of the line is among them.
    part: bool,
}

impl<'a> WireIndex<'a> {
    /// The index of `wires` (one box each).
    ///
    /// Expected cost: linear in the wires' points.
    pub fn new(wires: impl IntoIterator<Item = &'a Wire>) -> Self {
        let mut out: Vec<([f64; 4], &'a Wire)> = wires
            .into_iter()
            .filter(|w| w.points.len() >= 2)
            .map(|w| {
                let b = w.points.iter().fold(
                    [
                        f64::INFINITY,
                        f64::INFINITY,
                        f64::NEG_INFINITY,
                        f64::NEG_INFINITY,
                    ],
                    |b, p| {
                        [
                            b[0].min(p[0]),
                            b[1].min(p[1]),
                            b[2].max(p[0]),
                            b[3].max(p[1]),
                        ]
                    },
                );
                (b, w)
            })
            .collect();
        out.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
        let widest = out.iter().map(|(b, _)| b[2] - b[0]).fold(0.0, f64::max);
        Self {
            wires: out,
            widest,
            part: false,
        }
    }

    /// Looks whether every section and jumper of `line` is among the wires:
    /// if not, the cross-sections say that some are left out
    /// ([`WireCut::part`]).
    ///
    /// Expected cost: linear in the wires and the line's sections.
    pub fn of_line(mut self, line: &ohl_line::Line) -> Self {
        let there: std::collections::HashSet<&str> =
            self.wires.iter().map(|(_, w)| w.section.as_str()).collect();
        self.part = (line.sections.iter()).any(|s| !there.contains(s.id.as_str()))
            || (line.jumpers.iter()).any(|j| !there.contains(format!("jumper:{}", j.id).as_str()));
        self
    }

    /// The wires crossing `cut`'s plane within its half width, added to
    /// it (sorted across).
    ///
    /// Expected cost: the wires whose box meets the plane (a binary
    /// search, then those few).
    pub fn add_wires(&self, cut: &mut WireCut) {
        let (a, b) = cut.ends();
        let plane = [
            a[0].min(b[0]) - 1e-6,
            a[1].min(b[1]) - 1e-6,
            a[0].max(b[0]) + 1e-6,
            a[1].max(b[1]) + 1e-6,
        ];
        let from = self
            .wires
            .partition_point(|(bb, _)| bb[0] < plane[0] - self.widest);
        let mut out = Vec::new();
        for (bb, w) in self.wires[from..]
            .iter()
            .take_while(|(bb, _)| bb[0] <= plane[2])
        {
            if bb[2] < plane[0] || bb[1] > plane[3] || bb[3] < plane[1] {
                continue;
            }
            for at in crossings(&w.points, cut.origin, cut.along, cut.half_width) {
                out.push(CutWire {
                    section: w.named_section(),
                    span: w.span,
                    at,
                });
            }
        }
        out.sort_by(|x, y| {
            cut.uz(x.at)[0]
                .total_cmp(&cut.uz(y.at)[0])
                .then(x.at[2].total_cmp(&y.at[2]))
        });
        cut.wires = out;
        cut.surroundings = true;
        cut.part = self.part;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wire(section: &str, points: Vec<P3>) -> Wire {
        Wire {
            section: section.into(),
            span: 0,
            circuit: String::new(),
            phase: String::new(),
            potential: None,
            bundle: Vec::new(),
            points,
            ends: Vec::new(),
            surface_radius: 0.0,
            polyline_error: 0.0,
            other_shape: false,
            under: None,
        }
    }

    /// A wire crossing over another at right angles: the plane is square
    /// to the first, the second lies in it (a line across through the
    /// target), its crossing is the target.
    #[test]
    fn a_crossing_wire_lies_across_the_plane() {
        let a = wire("A", vec![[0.0, 0.0, 20.0], [100.0, 0.0, 20.0]]);
        let b = wire("B", vec![[50.0, -60.0, 12.0], [50.0, 60.0, 12.0]]);
        let c = cut(
            &a,
            Some(&b),
            [50.0, 0.0, 20.0],
            [50.0, 0.0, 12.0],
            4.0,
            None,
        );
        assert_eq!(c.along, [1.0, 0.0]);
        let o = c.other.as_ref().unwrap();
        // In the plane: no crossing found piecewise (it lies in it), its
        // piece kept whole (every point within NEAR of the plane).
        assert_eq!(o.near.len(), 2);
        assert!(o.near.iter().all(|p| (p[0] - 50.0).abs() < 1e-9));
        assert_eq!(c.uz(c.target), [0.0, 12.0]);
        assert!(c.half_width >= MIN_HALF_WIDTH);
    }

    /// Two parallel wires: the other crosses the plane once, beside, at
    /// the target; its piece is cut at NEAR each side.
    #[test]
    fn a_parallel_wire_crosses_beside_and_is_cut_short() {
        let a = wire(
            "A",
            vec![[0.0, 0.0, 20.0], [50.0, 0.0, 18.0], [100.0, 0.0, 20.0]],
        );
        let b = wire(
            "B",
            vec![[0.0, 5.0, 20.0], [50.0, 5.0, 18.0], [100.0, 5.0, 20.0]],
        );
        let c = cut(
            &a,
            Some(&b),
            [50.0, 0.0, 18.0],
            [50.0, 5.0, 18.0],
            3.0,
            None,
        );
        let o = c.other.as_ref().unwrap();
        let at = o.at.unwrap();
        assert!((at[1] - 5.0).abs() < 1e-9 && (at[2] - 18.0).abs() < 1e-9);
        // Looking along +x, right is −y: the other wire 5 m to the left.
        assert!((c.uz(at)[0] + 5.0).abs() < 1e-9);
        let xs: Vec<f64> = o.near.iter().map(|p| p[0]).collect();
        assert_eq!(xs, vec![40.0, 50.0, 60.0]);
        // At the wire's last point: it crosses there too.
        assert_eq!(
            crossings(&a.points, [100.0, 0.0, 0.0], [1.0, 0.0], 1.0),
            vec![[100.0, 0.0, 20.0]]
        );
        // The surroundings: both wires cross the plane.
        let wires = [a.clone(), b.clone()];
        let index = WireIndex::new(&wires);
        let mut c = c;
        index.add_wires(&mut c);
        assert!(c.surroundings);
        assert_eq!(c.wires.len(), 2);
        assert_eq!(c.wires[0].section, "B");
        assert!(!c.part);
        // Every section and jumper of the line among the wires, then one
        // less: said in the cut.
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/synthetic-line/synthetic-line.ohl.json");
        let line = ohl_line::Line::load(&path).unwrap();
        let ids = (line.sections.iter().map(|s| s.id.clone()))
            .chain(line.jumpers.iter().map(|j| format!("jumper:{}", j.id)));
        let mut wires: Vec<Wire> = ids
            .map(|section| Wire {
                section,
                ..a.clone()
            })
            .collect();
        for part in [false, true] {
            WireIndex::new(&wires).of_line(&line).add_wires(&mut c);
            assert_eq!(c.part, part);
            wires.pop();
        }
    }
}
