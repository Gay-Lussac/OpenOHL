// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Cross-sections at the findings of a zone check (roadmap O24 item 3, the
//! printable clearance report): what the check had at each finding's place,
//! kept while its wires are still solved — the wires crossing a vertical
//! plane square to the span through the wire point found, in the finding's
//! wind position; the ground along that plane (the surface the rule
//! checked); on a swing arc, the band there. Nothing is computed again and
//! no finding changes: the cuts only read the check's solved wires
//! ([`crate::zone_run::run_zone_check`] makes them after each check).
//!
//! At most [`MAX_CUTS`] findings below their requirement get one (the
//! worst first; the findings themselves are all kept), and every rule's
//! lowest clearance.

use std::collections::HashMap;

use ohl_line::jumper::JumperShape;
use ohl_line::solve::SectionShape;
use ohl_terrain::Terrain;

use crate::zone::{Measure, Zone, ZoneArc, ZoneFinding, ZoneRule};

/// The most findings below their requirement given a cross-section (the
/// worst first): a report of thousands of drawings is not read, and each
/// is about 5 kB of the printable page. The counts stay in the findings.
pub const MAX_CUTS: usize = 1000;

/// The least half width of a cross-section, m (each side of the wire).
pub const MIN_HALF_WIDTH: f64 = 15.0;

/// The largest half width of a cross-section, m.
pub const MAX_HALF_WIDTH: f64 = 100.0;

/// A wire crossing a cross-section.
#[derive(Debug, Clone, PartialEq)]
pub struct CutWire {
    /// Its section id (`jumper:<id>` for a jumper).
    pub section: String,
    /// Its span (0 for a jumper).
    pub span: usize,
    /// Where it crosses the plane (its centre line).
    pub at: [f64; 3],
}

/// The swing band at a cross-section: the wire's centre line anywhere
/// between its blowouts ([`crate::positions::SwingArc::place`]).
#[derive(Debug, Clone, PartialEq)]
pub struct CutBand {
    /// The span's attachment axis there.
    pub centre: [f64; 3],
    /// The band's outline: its outer arc from one end angle to the other,
    /// then its inner arc back.
    pub outline: Vec<[f64; 3]>,
    /// The margin it was widened by, m.
    pub margin: f64,
}

/// A cross-section at a finding.
#[derive(Debug, Clone, PartialEq)]
pub struct ZoneCut {
    /// The finding, as the check gave it.
    pub finding: ZoneFinding,
    /// Below its requirement (else a rule's lowest clearance).
    pub below: bool,
    /// The span's direction in plan (unit, x y), the plane's normal.
    pub along: [f64; 2],
    /// How far it reaches each side of the wire point, m.
    pub half_width: f64,
    /// The wires crossing it in the finding's wind position (the
    /// sections' spans and the jumpers solved), within the half width.
    pub wires: Vec<CutWire>,
    /// The ground along it (pieces where there is ground), from the
    /// surface the rule checks (else the check's ground).
    pub ground: Vec<Vec<[f64; 3]>>,
    /// The swing band there (a finding on a swing arc).
    pub band: Option<CutBand>,
    /// The vertical zone's half width across the line, m (a vertical
    /// rule's; a screen's band), none for a radial rule.
    pub zone_width: Option<f64>,
}

impl ZoneCut {
    /// Across, right looking along the span (unit, x y).
    pub fn across(&self) -> [f64; 2] {
        [self.along[1], -self.along[0]]
    }

    /// `p` in the plane: (across from the wire point, m; height, m).
    pub fn uz(&self, p: [f64; 3]) -> [f64; 2] {
        let o = self.finding.wire;
        let a = self.across();
        [(p[0] - o[0]) * a[0] + (p[1] - o[1]) * a[1], p[2]]
    }

    /// How far `p` lies off the plane along the span, m (ahead positive).
    pub fn off(&self, p: [f64; 3]) -> f64 {
        let o = self.finding.wire;
        (p[0] - o[0]) * self.along[0] + (p[1] - o[1]) * self.along[1]
    }
}

/// A wire polyline of one wind position: its box in plan and its points.
struct Indexed<'a> {
    bbox: [f64; 4],
    section: &'a str,
    jumper: bool,
    span: usize,
    points: &'a [[f64; 3]],
}

fn bbox(points: &[[f64; 3]]) -> [f64; 4] {
    points.iter().fold(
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
    )
}

/// The wires of one wind position, by their box's least x.
struct StateIndex<'a> {
    wires: Vec<Indexed<'a>>,
    /// The widest box in x, m.
    widest: f64,
}

impl<'a> StateIndex<'a> {
    fn new(shapes: &'a [SectionShape], jumpers: &'a [JumperShape]) -> Self {
        let mut wires: Vec<Indexed<'a>> = shapes
            .iter()
            .flat_map(|s| {
                s.spans.iter().enumerate().map(move |(k, sp)| Indexed {
                    bbox: bbox(&sp.points),
                    section: s.section.as_str(),
                    jumper: false,
                    span: k,
                    points: &sp.points,
                })
            })
            .chain(jumpers.iter().map(|j| Indexed {
                bbox: bbox(&j.points),
                section: j.jumper.as_str(),
                jumper: true,
                span: 0,
                points: &j.points,
            }))
            .filter(|w| w.points.len() >= 2)
            .collect();
        wires.sort_by(|a, b| a.bbox[0].total_cmp(&b.bbox[0]));
        let widest = wires
            .iter()
            .map(|w| w.bbox[2] - w.bbox[0])
            .fold(0.0, f64::max);
        Self { wires, widest }
    }

    /// The wires whose box meets `b` (x0, y0, x1, y1).
    fn meeting(&self, b: [f64; 4]) -> impl Iterator<Item = &Indexed<'a>> {
        let from = self
            .wires
            .partition_point(|w| w.bbox[0] < b[0] - self.widest);
        self.wires[from..]
            .iter()
            .take_while(move |w| w.bbox[0] <= b[2])
            .filter(move |w| w.bbox[2] >= b[0] && w.bbox[1] <= b[3] && w.bbox[3] >= b[1])
    }

    /// Holds the section (jumper) of `w`.
    fn holds(&self, w: &Indexed) -> bool {
        (self.wires.iter()).any(|x| x.jumper == w.jumper && x.section == w.section)
    }

    /// The finding's own wire.
    fn own(&self, f: &ZoneFinding) -> Option<&Indexed<'a>> {
        let (id, jumper) = match f.section.strip_prefix("jumper:") {
            Some(j) => (j, true),
            None => (f.section.as_str(), false),
        };
        self.wires
            .iter()
            .find(|w| w.jumper == jumper && w.section == id && w.span == f.span)
    }
}

/// Where `points` cross the vertical plane through `o` square to `along`
/// (in plan), within `half` of `o` across (the wire clearance report's
/// cross-sections take the same, [`crate::wire_cut`]).
pub(crate) fn crossings(
    points: &[[f64; 3]],
    o: [f64; 3],
    along: [f64; 2],
    half: f64,
) -> Vec<[f64; 3]> {
    let s = |p: &[f64; 3]| (p[0] - o[0]) * along[0] + (p[1] - o[1]) * along[1];
    let across = [along[1], -along[0]];
    let mut out = Vec::new();
    let last = points.len().saturating_sub(2);
    for (k, w) in points.windows(2).enumerate() {
        let (a, b) = (s(&w[0]), s(&w[1]));
        if (a > 0.0 && b > 0.0) || (a < 0.0 && b < 0.0) || (a == 0.0 && b == 0.0) {
            continue;
        }
        // A crossing at a shared point is taken once (with the piece it
        // starts); the wire's last point with its last piece (until
        // 2026-12-12 left out: a wire ending in the plane was not drawn).
        if b == 0.0 && a != 0.0 && k != last {
            continue;
        }
        let t = a / (a - b);
        let p = [
            w[0][0] + t * (w[1][0] - w[0][0]),
            w[0][1] + t * (w[1][1] - w[0][1]),
            w[0][2] + t * (w[1][2] - w[0][2]),
        ];
        let u = (p[0] - o[0]) * across[0] + (p[1] - o[1]) * across[1];
        if u.abs() <= half {
            out.push(p);
        }
    }
    out
}

/// The span's direction in plan from its points (first to last; none
/// when they stand over each other).
fn direction(points: &[[f64; 3]]) -> Option<[f64; 2]> {
    let (a, b) = (points.first()?, points.last()?);
    let d = [b[0] - a[0], b[1] - a[1]];
    let n = d[0].hypot(d[1]);
    (n > 1e-9).then(|| [d[0] / n, d[1] / n])
}

/// The cross-sections of `findings` (each with whether it is below its
/// requirement), from the check's solved wires: `shapes` and `jumpers`
/// per wind position (as [`crate::zone::solve_states`] gives them),
/// `arcs` its swing arcs, `ground` and `surfaces` the ground it checked;
/// `beside`: the wind position the line's other wires are taken from where a
/// finding's own holds some of the line's wires only (those under another route's
/// parameters; none: its own).
///
/// Expected cost: one box per wire and wind position used, then per
/// finding the wires whose box meets its plane — about 0.2 ms per finding
/// on a line of 100 000 spans (measured, docs/development/performance.md).
#[allow(clippy::too_many_arguments)]
pub fn cuts(
    zone: &Zone,
    rules: &[ZoneRule],
    shapes: &[Vec<SectionShape>],
    jumpers: &[Vec<JumperShape>],
    arcs: &[ZoneArc],
    ground: Option<&Terrain>,
    surfaces: &[(String, &Terrain)],
    findings: &[(ZoneFinding, bool)],
    beside: &dyn Fn(usize) -> Option<usize>,
) -> Vec<ZoneCut> {
    let mut index: HashMap<usize, StateIndex> = HashMap::new();
    let no_jumpers: Vec<JumperShape> = Vec::new();
    let mut out = Vec::with_capacity(findings.len());
    for (f, below) in findings {
        if f.state >= shapes.len() {
            continue;
        }
        let others = beside(f.state).filter(|k| *k < shapes.len());
        for k in std::iter::once(f.state).chain(others) {
            index.entry(k).or_insert_with(|| {
                StateIndex::new(&shapes[k], jumpers.get(k).unwrap_or(&no_jumpers))
            });
        }
        let state = &index[&f.state];
        let own = state.own(f);
        // The plane square to the span (the target's direction from the
        // wire when the span stands vertical).
        let along = own.and_then(|w| direction(w.points)).unwrap_or_else(|| {
            let d = [f.target[0] - f.wire[0], f.target[1] - f.wire[1]];
            let n = d[0].hypot(d[1]);
            if n > 1e-9 {
                [-d[1] / n, d[0] / n]
            } else {
                [1.0, 0.0]
            }
        });
        let rule = rules.get(f.rule);
        let zone_width = match (f.band, zone.measure) {
            (Some(b), _) => Some(b),
            (None, Measure::Vertical) => Some(rule.and_then(|r| r.width).unwrap_or(zone.width)),
            (None, Measure::Radial) => None,
        };
        let o = f.wire;
        let across = [along[1], -along[0]];
        let target_u = ((f.target[0] - o[0]) * across[0] + (f.target[1] - o[1]) * across[1]).abs();
        let half_width = (target_u.max(f.required).max(zone_width.unwrap_or(0.0)) + 10.0)
            .clamp(MIN_HALF_WIDTH, MAX_HALF_WIDTH);
        let a = [o[0] - half_width * across[0], o[1] - half_width * across[1]];
        let b = [o[0] + half_width * across[0], o[1] + half_width * across[1]];
        let plane = [
            a[0].min(b[0]) - 1e-6,
            a[1].min(b[1]) - 1e-6,
            a[0].max(b[0]) + 1e-6,
            a[1].max(b[1]) + 1e-6,
        ];
        let mut wires: Vec<CutWire> = Vec::new();
        let others = others.into_iter().flat_map(|k| index[&k].meeting(plane));
        let others = others.filter(|w| !state.holds(w));
        for w in state.meeting(plane).chain(others) {
            for at in crossings(w.points, o, along, half_width) {
                wires.push(CutWire {
                    section: if w.jumper {
                        format!("jumper:{}", w.section)
                    } else {
                        w.section.to_owned()
                    },
                    span: w.span,
                    at,
                });
            }
        }
        wires.sort_by(|x, y| {
            x.at[0]
                .total_cmp(&y.at[0])
                .then(x.at[1].total_cmp(&y.at[1]))
        });
        let terrain = rule
            .and_then(|r| r.surface.as_deref())
            .and_then(|name| surfaces.iter().find(|(n, _)| n == name).map(|(_, t)| *t))
            .or(ground);
        let ground_pieces = terrain.map_or_else(Vec::new, |t| {
            t.profile(a, b)
                .into_iter()
                .map(|piece| piece.into_iter().map(|g| g.point).collect::<Vec<_>>())
                .filter(|p| p.len() >= 2)
                .collect()
        });
        let band = f.arc.and_then(|_| {
            arcs.iter()
                .find(|z| {
                    z.state == f.state && z.wire.section == f.section && z.wire.span == f.span
                })
                .map(|z| band_at(z, f.wire))
        });
        out.push(ZoneCut {
            finding: f.clone(),
            below: *below,
            along,
            half_width,
            wires,
            ground: ground_pieces,
            band,
            zone_width,
        });
    }
    out
}

/// The swing band of `z` at the place of `p`.
fn band_at(z: &ZoneArc, p: [f64; 3]) -> CutBand {
    let arc = &z.arc;
    let place = arc.place(arc.axis.along(p));
    let n = 24;
    let at = |r: f64, k: usize| {
        let phi = place.from + (place.to - place.from) * k as f64 / n as f64;
        arc.point(place.centre, r, phi)
    };
    let outline = (0..=n)
        .map(|k| at(place.radius, k))
        .chain((0..=n).rev().map(|k| at(place.inner, k)))
        .collect();
    CutBand {
        centre: place.centre,
        outline,
        margin: arc.margin(),
    }
}

/// The findings a check gives cross-sections: the first [`MAX_CUTS`]
/// below their requirement (they come worst first), then every rule's
/// lowest clearance that keeps its requirement.
pub fn wanted(report: &crate::zone::ZoneReport) -> Vec<(ZoneFinding, bool)> {
    let below: Vec<(ZoneFinding, bool)> = report
        .findings
        .iter()
        .take(MAX_CUTS)
        .map(|f| (f.clone(), true))
        .collect();
    let lowest = report
        .lowest
        .iter()
        .flatten()
        // (As `ohl zones` lists them: a lowest below its requirement is
        // among the findings.)
        .filter(|l| l.distance >= l.required)
        .map(|l| (l.clone(), false));
    below.iter().cloned().chain(lowest).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_polyline_crosses_the_plane_once_per_piece() {
        let pts = [[0.0, 0.0, 10.0], [10.0, 0.0, 8.0], [20.0, 0.0, 10.0]];
        // The plane x = 5 (along +x), within 1 m across.
        let c = crossings(&pts, [5.0, 0.0, 0.0], [1.0, 0.0], 1.0);
        assert_eq!(c, vec![[5.0, 0.0, 9.0]]);
        // At a shared point: once.
        let c = crossings(&pts, [10.0, 0.0, 0.0], [1.0, 0.0], 1.0);
        assert_eq!(c, vec![[10.0, 0.0, 8.0]]);
        // At the first and at the last point: once each (the last was
        // left out until 2026-12-12).
        let c = crossings(&pts, [0.0, 0.0, 0.0], [1.0, 0.0], 1.0);
        assert_eq!(c, vec![[0.0, 0.0, 10.0]]);
        let c = crossings(&pts, [20.0, 0.0, 0.0], [1.0, 0.0], 1.0);
        assert_eq!(c, vec![[20.0, 0.0, 10.0]]);
        // A single piece ending in the plane, and one lying in it: once,
        // and none.
        let one = [[0.0, 0.0, 10.0], [10.0, 0.0, 8.0]];
        let c = crossings(&one, [10.0, 0.0, 0.0], [1.0, 0.0], 1.0);
        assert_eq!(c, vec![[10.0, 0.0, 8.0]]);
        let c = crossings(&one, [0.0, 0.0, 0.0], [0.0, 1.0], 20.0);
        assert!(c.is_empty());
        // Beyond the half width across: none.
        let c = crossings(&pts, [5.0, 3.0, 0.0], [1.0, 0.0], 1.0);
        assert!(c.is_empty());
    }

    #[test]
    fn the_plane_coordinates_are_across_to_the_right_and_height() {
        let cut = ZoneCut {
            finding: ZoneFinding {
                rule: 0,
                section: "S".into(),
                span: 0,
                distance: 5.0,
                required: 6.0,
                wire: [0.0, 0.0, 20.0],
                target: [0.0, -2.0, 15.0],
                class: None,
                count: 1,
                state: 0,
                arc: None,
                band: None,
                under: None,
            },
            below: true,
            along: [1.0, 0.0],
            half_width: 15.0,
            wires: Vec::new(),
            ground: Vec::new(),
            band: None,
            zone_width: Some(1.0),
        };
        // Looking along +x, right is −y.
        assert_eq!(cut.uz(cut.finding.target), [2.0, 15.0]);
        assert_eq!(cut.off([3.0, 0.0, 0.0]), 3.0);
    }
}
