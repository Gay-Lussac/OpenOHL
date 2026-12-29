// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The **swing arc** in the vertical and radial clearance checks
//! ([`crate::zone`]; theory: LiDAR analyses › Danger trees › Wire
//! positions checked, and Terrain › Vertical and radial clearances on the
//! swing arc): each span of a windy case swung as one about its
//! attachment axis between still air and the full blowouts of the sides
//! chosen, at every radius from the smallest to the largest of theirs (a
//! band, since 2026-10-21) — the danger-tree check's arc ([`SwingArc`]),
//! shared, not copied. The band is widened by its margin, the user's
//! since 2026-10-21 ([`crate::rules::WindSteps::band_margin`]); the
//! jumpers a rule checks have bands of their own since 2026-10-21, about
//! the line through their end clamps, widened by the jumpers' own margin
//! ([`crate::rules::WindSteps::jumper_band_margin`], 0 by default: a
//! Simplification on the user's responsibility).
//!
//! - **LiDAR points**: one closed form per point and span — radially
//!   [`SwingArc::nearest`], vertically [`SwingArc::vertical`] (the band's
//!   lowest point over the point's plan position within the zone's
//!   width; its highest for a point above).
//! - **The ground** (a TIN): the band's boundary — the wire swung to
//!   angles every Δφ at the outer and at the inner radius, and the two
//!   end edges at radii every Δr — each line checked as a solved wire
//!   ([`crate::checks::ground_check`]'s check, exact for its polyline),
//!   Δφ and Δr such that every point of the boundary lies within
//!   [`ARC_TOLERANCE`] of one of them at its station (a ground that
//!   reaches into the band crosses its boundary).
//!   **Conservative:** each is taken [`ARC_TOLERANCE`] thicker (its
//!   clearance that much smaller), vertically each piece also that times
//!   its slope lower, and the zone that much wider and deeper on each
//!   side.

use std::collections::{HashMap, HashSet};

use ohl_line::Line;
use ohl_line::jumper::JumperShape;
use ohl_line::solve::SectionShape;
use ohl_terrain::Terrain;
use ohl_weather::WindSide;

use crate::checks::{
    GroundMax, Hit, PointCheck, PointEvent, Tally, Wire, WireResult, cell_for, cell_of,
    checked_parts, ground_wire, wires_of,
};
use crate::geometry::P3;
use crate::positions::{SwingArc, WireShape, jumper_band_levels, span_axis};
use crate::rules::Rule;
use crate::zone::WindState;

/// How close the wires swung to angles every Δφ come to every point of
/// a swing arc, for the ground check, m (taken off their clearances).
pub const ARC_TOLERANCE: f64 = 0.02;

/// The swing arc of a windy case: the wind positions it is built from.
#[derive(Debug, Clone, PartialEq)]
pub struct ArcCase {
    /// The weather case's name.
    pub name: String,
    /// Its still-air position (index in the states).
    pub still: usize,
    /// Blown to the left (the wind from the right) at the case's full
    /// pressure.
    pub left: Option<usize>,
    /// Blown to the right (the wind from the left).
    pub right: Option<usize>,
    /// Its intermediate pressures from either side (2026-11-16): the
    /// band's levels and the wind steps (indices in the states), each
    /// held by the band ([`SwingArc::with_levels`]); still air reached as
    /// the wind falls from a side (2026-11-17, the jumpers' other shapes).
    pub levels: Vec<usize>,
    /// Its wind is stepped (some of its levels are steps, checked).
    pub stepped: bool,
}

/// The swing arcs of `states` ([`crate::zone::wind_states`] with the arc
/// on): of every windy case with a still-air position and a full blowout
/// from at least one side.
pub fn arc_cases(states: &[WindState]) -> Vec<ArcCase> {
    let mut out = Vec::new();
    for (k, s) in states.iter().enumerate() {
        if !(s.full > 0.0 && s.side.is_none() && s.pressure == 0.0 && !s.other_shapes) {
            continue;
        }
        let find = |side: WindSide| {
            states.iter().position(|t| {
                t.name == s.name && t.side == Some(side) && (t.pressure - t.full).abs() < 1e-9
            })
        };
        let (left, right) = (find(WindSide::Right), find(WindSide::Left));
        let levels = (0..states.len())
            .filter(|&j| {
                let t = &states[j];
                // (Still air reached falling from a side too: the
                // jumpers' other shapes, 2026-11-17.)
                t.name == s.name && t.side.is_some() && t.pressure < t.full - 1e-9
            })
            .collect::<Vec<usize>>();
        let stepped = levels
            .iter()
            .any(|&j| !states[j].band_only && !states[j].fallen_only());
        if left.is_some() || right.is_some() {
            out.push(ArcCase {
                name: s.name.clone(),
                still: k,
                left,
                right,
                levels,
                stepped,
            });
        }
    }
    out
}

/// A span's swing arc in a check.
#[derive(Debug, Clone)]
pub struct ZoneArc {
    /// Its case ([`ArcCase`], index).
    pub case: usize,
    /// The case's still-air position (index in the states).
    pub state: usize,
    /// The span's wire in still air (section, span, voltage, bundle…).
    pub wire: Wire,
    /// The arc.
    pub arc: SwingArc,
    /// Its largest radius, m.
    pub radius: f64,
}

/// The swing arcs (bands) of every span of the sections solved
/// (`shapes`, per state, as [`crate::zone::solve_states`] gives them) and,
/// since 2026-10-21, of every jumper solved (`jumpers`, per state; may
/// be empty: none) for `cases`, each widened by its margin in `margins`
/// (m; a span's [`crate::positions::BAND_MARGIN`] by default, a jumper's
/// [`crate::positions::JUMPER_BAND_MARGIN`]), and what
/// could not be made. A jumper's band is about the line through its two
/// end clamps in still air; a jumper without one (not solved blown to a
/// side asked for, or not running steadily along that line) is checked
/// at its solved positions only (noted).
pub fn zone_arcs(
    line: &Line,
    shapes: &[Vec<SectionShape>],
    jumpers: &[Vec<JumperShape>],
    cases: &[ArcCase],
    margins: crate::positions::BandMargins,
) -> (Vec<ZoneArc>, Vec<String>) {
    let (arcs, notes, _) = zone_arcs_with(
        line,
        shapes,
        jumpers,
        cases,
        margins,
        false,
        &ohl_core::budget::Budget::new(),
        &|| {},
    )
    .expect("no limit");
    (arcs, notes)
}

/// A span the swing band does not hold in a case (2026-12-14): its case
/// ([`ArcCase`], index), section and span.
pub type Unheld = (usize, String, usize);

/// The swing arcs made, what could not be made, and the spans the band
/// does not hold ([`zone_arcs_with`]).
pub type ZoneArcs = (Vec<ZoneArc>, Vec<String>, Vec<Unheld>);

/// [`zone_arcs`] within `budget` (looked at for each span), calling
/// `tick()` after each case; also the spans the band does not hold in a
/// case whose wind is not stepped — the wind lifts them to or above their
/// chord ([`SwingArc::above_axis`]), or they have no band — for a second
/// solve pass at their wind steps (2026-12-14). With `steps_after` the
/// notes say they are checked there (else, those the wind lifts, not on
/// the safe side).
#[allow(clippy::too_many_arguments)]
pub fn zone_arcs_with(
    line: &Line,
    shapes: &[Vec<SectionShape>],
    jumpers: &[Vec<JumperShape>],
    cases: &[ArcCase],
    margins: crate::positions::BandMargins,
    steps_after: bool,
    budget: &ohl_core::budget::Budget,
    tick: &dyn Fn(),
) -> Result<ZoneArcs, String> {
    let run = budget.start();
    let mut out = Vec::new();
    let mut notes = Vec::new();
    let mut unheld: Vec<Unheld> = Vec::new();
    for (c, case) in cases.iter().enumerate() {
        let wires = |k: Option<usize>| {
            k.map(|k| {
                wires_of(
                    line,
                    &shapes[k],
                    jumpers.get(k).map_or(&[][..], Vec::as_slice),
                )
            })
        };
        let still = wires(Some(case.still)).unwrap_or_default();
        let (left, right) = (wires(case.left), wires(case.right));
        // The levels' wires by (section, span).
        let mut levels: HashMap<(String, usize), Vec<Wire>> = HashMap::new();
        for &k in &case.levels {
            for w in wires(Some(k)).unwrap_or_default() {
                levels
                    .entry((w.section.clone(), w.span))
                    .or_default()
                    .push(w);
            }
        }
        let (mut left_out, mut jumpers_out, mut lifted) = (0, 0, 0);
        for w in &still {
            run.check()
                .map_err(|e| format!("making the swing arcs {e}"))?;
            let jumper = w.section.starts_with("jumper:");
            let mut missed = || {
                if jumper {
                    jumpers_out += 1;
                } else {
                    left_out += 1;
                    if !case.stepped {
                        unheld.push((c, w.section.clone(), w.span));
                    }
                }
            };
            let pick = |list: &Option<Vec<Wire>>| -> Option<Option<Wire>> {
                match list {
                    None => Some(None),
                    Some(l) => l
                        .iter()
                        .find(|x| x.section == w.section && x.span == w.span)
                        .cloned()
                        .map(Some),
                }
            };
            let (Some(l), Some(r)) = (pick(&left), pick(&right)) else {
                missed();
                continue;
            };
            // A span: about its attachments; a jumper: about the line
            // through its end clamps blown to the left (else in still
            // air), as the safety volumes take it ([`jumper_band`]).
            let own: &[Wire] = levels
                .get(&(w.section.clone(), w.span))
                .map_or(&[], Vec::as_slice);
            let arc = if jumper {
                let own: Vec<&Wire> = own.iter().collect();
                jumper_band_levels(l.as_ref(), w, r.as_ref(), &own, margins.jumper)
            } else {
                shapes[case.still]
                    .iter()
                    .find(|s| s.section == w.section)
                    .and_then(|s| span_axis(s, w.span))
                    .and_then(|axis| {
                        let shape = |x: &Wire| WireShape::new(x.clone(), &axis);
                        let mid = shape(w);
                        let l = l.as_ref().map_or_else(|| mid.clone(), shape);
                        let r = r.as_ref().map_or_else(|| mid.clone(), shape);
                        let own: Vec<WireShape> = own.iter().map(shape).collect();
                        let own: Vec<&WireShape> = own.iter().collect();
                        SwingArc::with_levels(axis, &l, &mid, &r, &own, margins.span)
                    })
            };
            match arc {
                Some(arc) => {
                    if !jumper && arc.above_axis() {
                        lifted += 1;
                        if !case.stepped {
                            unheld.push((c, w.section.clone(), w.span));
                        }
                    }
                    let radius = arc.extent().0;
                    out.push(ZoneArc {
                        case: c,
                        state: case.still,
                        wire: w.clone(),
                        arc,
                        radius,
                    });
                }
                None => missed(),
            }
        }
        if left_out > 0 {
            notes.push(format!(
                "\"{}\": {left_out} spans without a swing arc (a wire not solved, or not running \
                 steadily along its span){}",
                case.name,
                if steps_after && !case.stepped {
                    ": checked at their wind steps (every 10 Pa) instead"
                } else {
                    ""
                }
            ));
        }
        if lifted > 0 {
            notes.push(if steps_after && !case.stepped {
                format!(
                    "\"{}\": {lifted} spans whose wire the wind pulls to or above the line between \
                     its clamps: the swing band does not hold such a wire between its levels; \
                     checked at their wind steps too (every 10 Pa, solved for them alone)",
                    case.name
                )
            } else if case.stepped {
                format!(
                    "\"{}\": {lifted} spans whose wire the wind pulls to or above the line between \
                     its clamps: the swing band does not hold such a wire between its \
                     pressures; checked at the wind steps",
                    case.name
                )
            } else {
                format!(
                    "NOT ON THE SAFE SIDE: \"{}\": {lifted} spans whose wire the wind pulls to or \
                     above the line between its clamps: the swing band does not hold such a wire \
                     between its levels, so a clearance there can be smaller than shown. Tick \
                     the wind steps (every 10 Pa) for them.",
                    case.name
                )
            });
        }
        if jumpers_out > 0 {
            notes.push(format!(
                "\"{}\": {jumpers_out} jumpers without a swing band (not solved blown to a side, \
                 or not running steadily along the line through their ends): checked at their \
                 solved positions",
                case.name
            ));
        }
        tick();
    }
    Ok((out, notes, unheld))
}

/// The wires of a rule's check among `arcs`: (arc index) of those the rule
/// checks (its voltages and wires).
pub(crate) fn arcs_of_rule(def: &Rule, arcs: &[ZoneArc], used: &[usize]) -> Vec<usize> {
    arcs.iter()
        .enumerate()
        .filter(|(_, a)| used.contains(&a.state))
        // A wire the rule leaves out comes back without points (until
        // 2026-10-21 every arc was taken: the rule's voltages and wires
        // were not applied to the arcs).
        .filter(|(_, a)| {
            checked_parts(def, std::slice::from_ref(&a.wire))
                .first()
                .is_some_and(|w| w.points.len() >= 2)
        })
        .map(|(k, _)| k)
        .collect()
}

/// The polylines in plan of the arcs, for reading the points around them:
/// the wire swung to angles whose plan positions are at most 1 m apart,
/// at the band's outer and inner radius.
pub fn arc_polylines(arcs: &[ZoneArc]) -> Vec<Vec<[f64; 2]>> {
    let mut out = Vec::new();
    for a in arcs {
        let (r, from, to) = a.arc.extent();
        let n = (((to - from) * r).ceil().max(1.0) as usize).min(1000);
        for k in 0..=n {
            let phi = from + (to - from) * k as f64 / n as f64;
            for t in [1.0, 0.0] {
                out.push(
                    a.arc
                        .line_at_radius(phi, t)
                        .iter()
                        .map(|p| [p[0], p[1]])
                        .collect(),
                );
            }
        }
    }
    out
}

/// A rule's check of LiDAR points against swing arcs: one result per arc
/// (with its span's group), the arcs indexed in plan.
#[derive(Debug, Clone)]
pub(crate) struct ArcPointCheck {
    /// The arcs checked (index in the arcs).
    pub items: Vec<usize>,
    /// The group (span) of each.
    pub groups: Vec<usize>,
    /// One result per arc.
    pub results: Vec<WireResult>,
    /// The cells' side, m ([`cell_for`]).
    cell: f64,
    cells: HashMap<(i64, i64), Vec<u32>>,
    reach: f64,
    band: f64,
    depth: f64,
    margin: f64,
    /// The rule's "down to the ground" ([`Rule::to_ground`]): a point
    /// above the band's highest counts as inside it, clearance 0.
    to_ground: bool,
    /// The smallest clearance of each arc so far (vertical, radial).
    pub best: Vec<[f64; 2]>,
    /// The measures worked out (vertical, radial).
    measures: [bool; 2],
}

impl ArcPointCheck {
    /// The check of rule `def` on `items` of `arcs` (groups `groups`), up
    /// to `reach` m.
    pub fn new(
        def: &Rule,
        arcs: &[ZoneArc],
        items: Vec<usize>,
        groups: Vec<usize>,
        reach: f64,
    ) -> Self {
        let mut cells: HashMap<(i64, i64), Vec<u32>> = HashMap::new();
        let mut results = Vec::new();
        let grow_of = |a: &ZoneArc| {
            // In plan the band lies within its radius of the attachment
            // axis: a vertical clearance counts within the zone's width
            // (and half a slice) of it, a radial one within the reach —
            // only that one widens the cells (2026-10-27: a screen's
            // 1000 m vertical requirement did).
            #[cfg(not(test))]
            let full = false;
            #[cfg(test)]
            let full = crate::checks::FULL_CELLS.load(std::sync::atomic::Ordering::Relaxed);
            let radial = if def.radial.is_some() || full {
                reach
            } else {
                0.0
            };
            a.radius + a.arc.vertical_outer() + radial + def.vertical_band + def.vertical_depth
        };
        let grows: Vec<f64> = items.iter().map(|&k| grow_of(&arcs[k])).collect();
        let cell = cell_for(grows.iter().copied().fold(0.0, f64::max));
        let cell_of = |v: f64| cell_of(v, cell);
        for (i, &k) in items.iter().enumerate() {
            let a = &arcs[k];
            results.push(WireResult::with(a.wire.required(def)));
            let grow = grows[i];
            let mut mine: HashSet<(i64, i64)> = HashSet::new();
            let centres: Vec<P3> = a
                .arc
                .stations
                .iter()
                .map(|&s| a.arc.place(s).centre)
                .collect();
            for w in centres.windows(2) {
                let (x0, x1) = (w[0][0].min(w[1][0]) - grow, w[0][0].max(w[1][0]) + grow);
                let (y0, y1) = (w[0][1].min(w[1][1]) - grow, w[0][1].max(w[1][1]) + grow);
                for i in cell_of(x0)..=cell_of(x1) {
                    for j in cell_of(y0)..=cell_of(y1) {
                        mine.insert((i, j));
                    }
                }
            }
            for c in mine {
                cells.entry(c).or_default().push(i as u32);
            }
        }
        Self {
            best: vec![[f64::INFINITY; 2]; items.len()],
            items,
            groups,
            results,
            cell,
            cells,
            reach,
            band: def.vertical_band,
            depth: def.vertical_depth,
            margin: def.search_margin,
            to_ground: def.to_ground.on(),
            measures: [def.vertical.is_some(), def.radial.is_some()],
        }
    }

    /// What the point (x, y, z) of `class` does to the arcs' results,
    /// given the smallest clearances found before it (`best`, updated),
    /// pushed on `out` ([`PointCheck::eval`]: the same events; with a
    /// `tally`, a span below the requirement counted there, once per
    /// point `stamp`). The class is the caller's to check.
    #[allow(clippy::too_many_arguments)]
    pub fn eval(
        &self,
        arcs: &[ZoneArc],
        best: &mut [[f64; 2]],
        mut tally: Option<&mut Tally>,
        stamp: u64,
        q: [f64; 3],
        class: u8,
        out: &mut Vec<PointEvent>,
    ) {
        let [x, y, _] = q;
        let at = |v: f64| cell_of(v, self.cell);
        let Some(list) = self.cells.get(&(at(x), at(y))) else {
            return;
        };
        for &i in list {
            let i = i as usize;
            let a = &arcs[self.items[i]];
            let required = self.results[i].required;
            let reach = (required.largest() + self.margin).min(self.reach);
            // The capsule: nothing of the arc nearer than this.
            // (The radius measured vertically is the larger: it bounds both.)
            if a.arc.axis.distance(q) - a.radius - a.arc.vertical_outer() - self.band - self.depth
                > reach
            {
                continue;
            }
            let mut record = |m: usize, hit: Hit| {
                let improved = hit.distance < best[i][m];
                if improved {
                    best[i][m] = hit.distance;
                }
                let req = if m == 0 {
                    required.vertical
                } else {
                    required.radial
                };
                let mut bad = req.is_some_and(|r| hit.distance < r);
                if bad && let Some(t) = tally.as_deref_mut() {
                    // Counted in the stretch's tally, once per point.
                    t.group_bad(self.groups[i], m, stamp);
                    bad = false;
                }
                if improved || bad {
                    out.push(PointEvent {
                        item: i as u32,
                        measure: m as u8,
                        bad,
                        hit: improved.then_some(hit),
                    });
                }
            };
            if self.measures[1] {
                let (d, p) = a.arc.nearest(q);
                let d = d - a.arc.outer;
                if d <= reach {
                    record(
                        1,
                        Hit {
                            distance: d,
                            wire: p,
                            target: q,
                            class: Some(class),
                        },
                    );
                }
            }
            if self.measures[0]
                && let Some(v) = a.arc.vertical(q, self.band, self.depth)
            {
                // Down to the ground: the point's column reaches up to it,
                // so a band at or below it is inside.
                let gap = if self.to_ground && v.above {
                    0.0
                } else {
                    v.gap
                };
                let hit = Hit {
                    // The bundle radius and allowance measured
                    // vertically, r / cos β (2026-11-08; before radially,
                    // not on the safe side on a sloping span).
                    distance: (gap - a.arc.vertical_outer()).max(0.0),
                    wire: v.point,
                    target: q,
                    class: Some(class),
                };
                if hit.distance <= reach {
                    record(0, hit);
                }
            }
        }
    }

    /// Applies one point's events (after `points` applied its own): the
    /// smaller clearances kept, the point counted once per span below a
    /// requirement.
    pub fn apply(&mut self, events: &[PointEvent], points: &mut PointCheck) {
        for e in events {
            let (i, m) = (e.item as usize, e.measure as usize);
            if let Some(h) = e.hit {
                let r = &mut self.results[i];
                let kept = if m == 0 {
                    &mut r.vertical
                } else {
                    &mut r.radial
                };
                if kept.is_none_or(|k| h.distance < k.distance) {
                    *kept = Some(h);
                    self.best[i][m] = h.distance;
                }
            }
            if e.bad {
                points.count_in_group(self.groups[i], m);
            }
        }
    }
}

/// The lines of arc `a`'s boundary [`arc_ground`] checks: (angle,
/// fraction from the inner to the outer radius), the outer surface
/// nearest the hanging position first ([`arc_ground_lines`] counts
/// them).
fn arc_lines(a: &ZoneArc) -> Vec<(f64, f64)> {
    let e = ARC_TOLERANCE;
    let (r, from, to) = a.arc.extent();
    let n = if to > from && r > 0.0 {
        (((to - from) * r / (2.0 * e)).ceil() as usize).clamp(1, 20_000)
    } else {
        0
    };
    let angles: Vec<f64> = (0..=n)
        .map(|k| {
            if n == 0 {
                from
            } else {
                from + (to - from) * k as f64 / n as f64
            }
        })
        .collect();
    // (angle, fraction from the inner to the outer radius): the outer
    // surface, then (where the band has a thickness) the inner one at
    // angles every 2e / r (r its largest inner radius) and the end edges
    // between.
    let mut lines: Vec<(f64, f64)> = angles.iter().map(|&phi| (phi, 1.0)).collect();
    let thick = a.arc.thickness();
    if thick > 1e-9 {
        let inner = a
            .arc
            .stations
            .iter()
            .map(|&s| a.arc.place(s).inner)
            .fold(0.0, f64::max);
        let n = if to > from && inner > 0.0 {
            (((to - from) * inner / (2.0 * e)).ceil() as usize).clamp(1, 20_000)
        } else {
            0
        };
        lines.extend((0..=n).map(|k| {
            if n == 0 {
                (from, 0.0)
            } else {
                (from + (to - from) * k as f64 / n as f64, 0.0)
            }
        }));
        let m = ((thick / (2.0 * e)).ceil() as usize).clamp(1, 20_000);
        for k in 1..m {
            let t = k as f64 / m as f64;
            lines.push((from, t));
            lines.push((to, t));
        }
    }
    // The outer surface nearest the hanging position first.
    lines.sort_by(|x, y| (y.1).total_cmp(&x.1).then(x.0.abs().total_cmp(&y.0.abs())));
    lines
}

/// The lines [`arc_ground`] checks for arc `a` (the ground's step counts
/// them: an arc is some hundreds of wires).
pub(crate) fn arc_ground_lines(a: &ZoneArc) -> usize {
    arc_lines(a).len()
}

/// Rule `def`'s clearances of arc `a` (a band) to the ground: its
/// boundary — the wire swung to angles every Δφ ≤ 2e / R (e =
/// [`ARC_TOLERANCE`], R the band's largest radius) at its outer and its
/// inner radius, and its two end edges at fractions of the thickness
/// every Δr ≤ 2e — each line checked as a solved wire ([`ground_wire`],
/// exact for its polyline): every point of the boundary lies within e of
/// one of them at its station (and a ground reaching into the band
/// crosses its boundary). Each is taken e thicker, in a zone e wider (and 2e deeper);
/// vertically each piece also e·s lower (s its rise per plan length: an
/// arc point e away from the wire's point lies over ground the piece
/// passes over up to e·s higher or lower; s the steeper of the piece and
/// its neighbours). The lowest is kept (the counts:
/// of the worst angle). The angles nearest the hanging position first; a
/// piece that cannot come below the lowest found so far nor below the
/// requirement is passed over (its bound from the highest ground near
/// it).
/// `stop` is looked at before each line (none when it says stop),
/// `tick(1)` called after each.
pub(crate) fn arc_ground(
    def: &Rule,
    a: &ZoneArc,
    terrain: &Terrain,
    top: &GroundMax,
    stop: &dyn Fn() -> bool,
    tick: &dyn Fn(usize),
) -> Option<WireResult> {
    let e = ARC_TOLERANCE;
    let wide = Rule {
        vertical_band: def.vertical_band + e,
        vertical_depth: if def.vertical_depth > 0.0 {
            def.vertical_depth + 2.0 * e
        } else {
            0.0
        },
        ..def.clone()
    };
    let lines = arc_lines(a);
    let mut best = WireResult::with(a.wire.required(def));
    for (phi, t) in lines {
        // Stop and the time limit, line by line (an arc has up to some
        // thousands).
        if stop() {
            return None;
        }
        let line = Wire {
            points: a.arc.line_at_radius(phi, t),
            polyline_error: a.arc.allowance() - a.wire.surface_radius + e,
            other_shape: false,
            under: None,
            ..a.wire.clone()
        };
        // Per piece: e times its rise per plan length.
        let slope: Vec<f64> = line
            .points
            .windows(2)
            .map(|w| {
                let plan = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
                if plan > 1e-12 {
                    e * (w[1][2] - w[0][2]).abs() / plan
                } else {
                    // A vertical piece (on the axis at an end): its
                    // whole rise.
                    (w[1][2] - w[0][2]).abs()
                }
            })
            .collect();
        // A point near a station may lie over the next piece: the larger
        // of the neighbours'.
        let slope: Vec<f64> = (0..slope.len())
            .map(|k| {
                let lo = k.saturating_sub(1);
                let hi = (k + 1).min(slope.len() - 1);
                slope[lo].max(slope[k]).max(slope[hi])
            })
            .collect();
        let bound = [
            best.vertical.map_or(f64::INFINITY, |h| h.distance),
            best.radial.map_or(f64::INFINITY, |h| h.distance),
        ];
        let r = ground_wire(&wide, &line, terrain, top, bound, Some(&slope));
        tick(1);
        if let Some(h) = r.vertical
            && best.vertical.is_none_or(|b| h.distance < b.distance)
        {
            best.vertical = Some(h);
        }
        if let Some(h) = r.radial
            && best.radial.is_none_or(|b| h.distance < b.distance)
        {
            best.radial = Some(h);
        }
        best.vertical_violations = best.vertical_violations.max(r.vertical_violations);
        best.radial_violations = best.radial_violations.max(r.radial_violations);
    }
    Some(best)
}
