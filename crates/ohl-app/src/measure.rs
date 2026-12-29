// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The measuring tools, phase 1 of the measuring tools and annotations
//! spec (docs/development/measuring-tools-spec.md, decided 2026-10-25):
//! **Distance** (two picks), **Height above ground** (one pick) and
//! **Stations** (two picks: along the route), with the station and offset
//! of the point under the cursor in the status bar while one is held.
//! The tools' main goal: responsive, fast, intuitive — the value
//! follows the cursor before the click, nothing is solved again to
//! measure, and computed values are never coarsened (full precision in
//! copy and CSV, 0.01 m shown).
//!
//! A pick is what the tool button clicks ([`crate::selection::Use`]): a
//! point on a wire where it was clicked (in the weather case shown), a
//! structure's base, an attachment point, a LiDAR or survey point, an
//! alignment point, else the ground under the cursor (a free point). A
//! wire is measured to its **surface** (decided 2026-10-25): the
//! subconductor nearest to the other end, less its radius.

use std::sync::Arc;

use eframe::egui;

use crate::model::Model;
use crate::selection::{Selection, Use};
use ohl_core::geometry::vec3::dist;
use ohl_session::annotations::Anchor;

/// A measuring tool's kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Between two points.
    Distance,
    /// A point's height above the ground under it.
    Height,
    /// Two points' stations and offsets along the route.
    Stations,
    /// The shortest distance between two wires (their spans or jumpers
    /// picked), exact on the wires as solved.
    WireToWire,
    /// A wire's clearance to the ground at the point picked (vertical and
    /// shortest) and the smallest along its span.
    Clearance,
    /// The shortest distance from a wire (its span or jumper picked) to
    /// an object: a structure's members, a point.
    WireToObject,
    /// The angle at the second of three points between the lines to the
    /// first and the third (decided 2026-11-04: "a new tool where i can
    /// click 3 points and get the angle between them").
    Angle,
}

impl Kind {
    /// The picks it takes.
    pub fn picks(self) -> usize {
        match self {
            Kind::Height | Kind::Clearance => 1,
            Kind::Distance | Kind::Stations | Kind::WireToWire | Kind::WireToObject => 2,
            Kind::Angle => 3,
        }
    }

    /// Its key in a kept annotation (`tool`).
    pub fn key(self) -> &'static str {
        match self {
            Kind::Distance => "distance",
            Kind::Height => "height",
            Kind::Stations => "stations",
            Kind::WireToWire => "wire_to_wire",
            Kind::Clearance => "clearance",
            Kind::WireToObject => "wire_to_object",
            Kind::Angle => "angle",
        }
    }

    /// From its key.
    pub fn of_key(key: &str) -> Option<Kind> {
        [
            Kind::Distance,
            Kind::Height,
            Kind::Stations,
            Kind::WireToWire,
            Kind::Clearance,
            Kind::WireToObject,
            Kind::Angle,
        ]
        .into_iter()
        .find(|k| k.key() == key)
    }

    /// Its name.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Distance => "Distance",
            Kind::Height => "Height above ground",
            Kind::Stations => "Stations",
            Kind::WireToWire => "Wire to wire",
            Kind::Clearance => "Clearance at a point",
            Kind::WireToObject => "Wire to object",
            Kind::Angle => "Angle between points",
        }
    }

    /// Whether pick `k` (from 0) must be on a wire.
    pub fn wants_wire(self, k: usize) -> bool {
        match self {
            Kind::WireToWire => true,
            Kind::Clearance | Kind::WireToObject => k == 0,
            _ => false,
        }
    }
}

type P3 = [f64; 3];

/// The direction from `p` to `q`: its bearing in plan (degrees from grid
/// north, clockwise, 0–360; none when `q` is straight above or below `p`)
/// and its elevation angle (degrees from the horizontal, up positive);
/// none for one point.
pub fn direction(p: P3, q: P3) -> Option<(Option<f64>, f64)> {
    let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
    let h = d[0].hypot(d[1]);
    if h.hypot(d[2]) <= 1e-12 {
        return None;
    }
    let bearing = (h > 1e-9).then(|| d[0].atan2(d[1]).to_degrees().rem_euclid(360.0));
    Some((bearing, d[2].atan2(h).to_degrees()))
}

/// The angle between the directions `a` and `b`, degrees (0–180); none
/// for a direction of no length.
fn angle_between(a: P3, b: P3) -> Option<f64> {
    let (la, lb) = (dist(a, [0.0; 3]), dist(b, [0.0; 3]));
    if la <= 1e-12 || lb <= 1e-12 {
        return None;
    }
    // atan2 of |a × b| and a · b: exact near 0° and 180° too.
    let c = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    Some(dist(c, [0.0; 3]).atan2(dot).to_degrees())
}

/// The wire an anchor is on, as solved in case `case`: its span's or
/// jumper's axis.
fn wire_line(model: &Model, case: usize, anchor: &Anchor) -> Option<Vec<P3>> {
    match anchor {
        Anchor::Wire { section, span, .. } => {
            Some(model.shape(section, case)?.spans.get(*span)?.points.clone())
        }
        Anchor::Jumper { jumper, .. } => Some(model.jumper_shape(jumper, case)?.points.clone()),
        _ => None,
    }
}

/// The closest points of two polylines (exact: every pair of
/// segments) and their distance.
fn closest_lines(a: &[P3], b: &[P3]) -> Option<(P3, P3, f64)> {
    let mut best: Option<(P3, P3, f64)> = None;
    for u in a.windows(2) {
        for v in b.windows(2) {
            let (p, q) = ohl_clearance::geometry::closest_between_segments(u[0], u[1], v[0], v[1]);
            let d = dist(p, q);
            if best.is_none_or(|x| d < x.2) {
                best = Some((p, q, d));
            }
        }
    }
    best
}

/// The point of a polyline closest to `p`, and its distance.
fn closest_on_line(a: &[P3], p: P3) -> Option<(P3, f64)> {
    a.windows(2)
        .map(|w| ohl_clearance::geometry::closest_on_segment(p, w[0], w[1]))
        .min_by(|x, y| x.1.total_cmp(&y.1))
}

/// The ground surface's point closest to `p` within `radius` (in plan)
/// and its distance: every triangle near, exactly.
fn closest_ground(model: &Model, p: P3, radius: f64) -> Option<(P3, f64)> {
    let ground = model.ground_for_checks()?;
    let watch = crate::job::GroundWatch::begin();
    let mut best: Option<(P3, f64)> = None;
    ground.triangles_near(p[0], p[1], radius, |t| {
        let q = ohl_clearance::geometry::closest_on_triangle(p, t[0], t[1], t[2]);
        let d = dist(p, q);
        if best.is_none_or(|b| d < b.1) {
            best = Some((q, d));
        }
    });
    // (None where a piece of the ground could not be made: a farther
    // point is not the closest.)
    best.filter(|_| watch.failed().is_none())
}

/// How far around point `p` (in plan) the ground's closest point can
/// be: no farther than the ground straight under it (so its height above
/// that, and a metre), else 100 m.
fn ground_radius(model: &Model, p: P3) -> f64 {
    ground_here(model, p[0], p[1]).map_or(100.0, |g| (p[2] - g).abs() + 1.0)
}

/// What of the ground a click of a measuring tool measures to: under a
/// point (its height), or around a wire and along its span (its
/// clearance).
pub struct GroundAsked {
    ground: Arc<ohl_terrain::Terrain>,
    /// The points it is asked about, m; how much farther than their
    /// heights above the ground.
    points: Vec<P3>,
    round: bool,
    beyond: f64,
}

impl GroundAsked {
    /// Of `tool` clicked on `used` in weather case `case`: none where it
    /// asks for no ground.
    pub fn of(model: &Model, case: usize, tool: crate::tools::Tool, used: &Use) -> Option<Self> {
        let kind = tool.measure()?;
        if !matches!(kind, Kind::Height | Kind::Clearance) {
            return None;
        }
        let pick = resolve(model, case, used)?;
        Self::of_pick(model, case, kind, &pick, true)
    }

    /// Of `pick` measured by `kind`, along the `whole` span or here only.
    fn of_pick(model: &Model, case: usize, kind: Kind, pick: &Pick, whole: bool) -> Option<Self> {
        if !matches!(kind, Kind::Height | Kind::Clearance) {
            return None;
        }
        let mut points = vec![pick.at];
        points.extend(pick.wire.iter().flat_map(|w| w.axes.iter().copied()));
        let mut beyond = 1.0;
        if kind == Kind::Clearance
            && whole
            && let Some(w) = span_wire(model, case, &pick.anchor)
        {
            beyond += w.outer_radius();
            points.extend(w.points);
        }
        Some(Self {
            ground: model.ground_for_checks()?,
            points,
            round: kind == Kind::Clearance,
            beyond,
        })
    }

    /// Whether all of it is there: measured without a piece made.
    fn there(&self) -> bool {
        self.points.iter().all(|p| {
            let (z, certain) = self.ground.height_there(p[0], p[1]);
            let (lo, hi) = self.around(p, z);
            certain && (!self.round || self.ground.there_within(lo, hi))
        })
    }

    /// The pieces it asks for made.
    pub fn make(&self) {
        for p in &self.points {
            let z = self.ground.height(p[0], p[1]);
            if self.round {
                let (lo, hi) = self.around(p, z);
                self.ground.make_within(lo, hi);
            }
        }
    }

    /// The box about `p`, the ground under it at `z`, as far as its
    /// closest point is looked for ([`ground_radius`]).
    fn around(&self, p: &P3, z: Option<f64>) -> ([f64; 2], [f64; 2]) {
        let r = z.map_or(100.0, |z| (p[2] - z).abs()) + self.beyond;
        ([p[0] - r, p[1] - r], [p[0] + r, p[1] + r])
    }
}

/// The ground shown, where a click of `tool` on `used` measures to ground
/// not made yet ([`GroundAsked`]).
pub fn ground_missing(
    model: &Model,
    case: usize,
    tool: crate::tools::Tool,
    used: &Use,
) -> Option<Arc<ohl_terrain::Terrain>> {
    let asked = GroundAsked::of(model, case, tool, used)?;
    (!asked.there())
        .then(|| model.ground.clone().or(Some(asked.ground)))
        .flatten()
}

/// The note where no ground is found: that it is still being made, or
/// could not be ([`Model::ground_waits`]), else `none`.
fn no_ground(model: &Model, none: &str) -> String {
    model.ground_waits().unwrap_or_else(|| none.to_owned())
}

/// The ground the checks use ([`Model::ground_for_checks`]) at `x`, `y`:
/// the measuring tools measure to it (decided 2026-12-07: the values
/// "here" as the clearance checks, not on the ground shown).
fn ground_here(model: &Model, x: f64, y: f64) -> Option<f64> {
    model.ground_for_checks()?.height(x, y)
}

/// The notes naming the measuring tools' ground ([`ground_here`]) as the
/// clearance checks name theirs ([`crate::check_ground`]): the ground in
/// words and, for a ground built from LiDAR, its NOT ON THE SAFE SIDE
/// note.
fn ground_notes(model: &Model) -> Vec<String> {
    let g = crate::check_ground::of_checks(model);
    let mut out = vec![format!(
        "{}: {} (the ground the clearance checks use)",
        crate::check_ground::PREFIX,
        g.words
    )];
    if let Some(c) = g.lidar_cell {
        out.push(crate::check_ground::lidar_note(c));
    }
    out.extend(crate::check_ground::missing_notes(model, [None], false));
    out
}

/// The wire's radius as the checks take it at a pick — as solved in case
/// `case` (iced in a case with ice), else the pick's bare one — and the
/// most the wire lies off its solved points there, m.
fn solved_radius(model: &Model, case: usize, pick: &Pick) -> (f64, f64) {
    let bare = pick.wire.as_ref().map_or(0.0, |w| w.radius);
    match span_wire(model, case, &pick.anchor) {
        Some(w) if pick.wire.is_some() => (w.surface_radius.max(bare), w.polyline_error),
        _ => (bare, 0.0),
    }
}

/// The wire an anchor is on, as the clearance checks take it in case
/// `case` ([`ohl_clearance::checks::wires_of`]): its solved polyline, its
/// subconductors, its radius as solved (iced in a case with ice) and the
/// most it lies off its polyline.
fn span_wire(model: &Model, case: usize, anchor: &Anchor) -> Option<ohl_clearance::checks::Wire> {
    match anchor {
        Anchor::Wire { section, span, .. } => {
            let shape = model.shape(section, case)?;
            ohl_clearance::checks::wires_of(&model.line, std::slice::from_ref(shape), &[])
                .into_iter()
                .nth(*span)
        }
        Anchor::Jumper { jumper, .. } => {
            let j = model.jumper_shape(jumper, case)?;
            ohl_clearance::checks::wires_of(&model.line, &[], std::slice::from_ref(j))
                .into_iter()
                .next()
        }
        _ => None,
    }
}

/// The checks' raster of the highest ground of `terrain`
/// ([`ohl_clearance::checks::GroundMax`]), made once per surface: a
/// clearance along a span asks it on each click and each kept
/// measurement computed again.
fn ground_max(terrain: &Arc<ohl_terrain::Terrain>) -> Arc<ohl_clearance::checks::GroundMax> {
    type Made = Option<(
        std::sync::Weak<ohl_terrain::Terrain>,
        Arc<ohl_clearance::checks::GroundMax>,
    )>;
    static MADE: std::sync::Mutex<Made> = std::sync::Mutex::new(None);
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((t, g)) = made.as_ref()
        && t.upgrade().is_some_and(|t| Arc::ptr_eq(&t, terrain))
    {
        return g.clone();
    }
    let g = Arc::new(ohl_clearance::checks::GroundMax::new(terrain));
    *made = Some((Arc::downgrade(terrain), g.clone()));
    g
}

/// The smallest vertical and shortest clearances of `wire` to `terrain`
/// along its whole span, m, as the vertical and radial clearance checks
/// measure them (decided 2026-12-06; [`ohl_clearance::checks::ground_check`]
/// with a requirement of 0): every subconductor; the vertical at every
/// edge of the ground's triangles under each piece of the solved wire,
/// the shortest every [`ohl_clearance::checks::GROUND_STEP`] with the
/// sampling bound; less the wire's radius as solved and the most it lies
/// off its polyline.
fn along_span(
    wire: &ohl_clearance::checks::Wire,
    terrain: &Arc<ohl_terrain::Terrain>,
) -> (Option<f64>, Option<f64>) {
    // Far enough to reach the ground from the wire's highest point above
    // it (the ground straight under bounds the shortest).
    let reach = wire
        .points
        .iter()
        .map(|p| {
            terrain
                .height(p[0], p[1])
                .map_or(100.0, |g| (p[2] - g).abs() + 1.0)
        })
        .fold(1.0, f64::max)
        + wire.outer_radius();
    let mut set = ohl_clearance::rules::RuleSet::ground(0.0);
    let mut rule = set.rules.remove(0);
    rule.radial = Some(ohl_clearance::rules::Requirement::Fixed(0.0));
    rule.search_margin = reach;
    let top = ground_max(terrain);
    let Some(r) =
        ohl_clearance::checks::ground_check_with(&rule, std::slice::from_ref(wire), terrain, &top)
            .into_iter()
            .next()
    else {
        return (None, None);
    };
    (r.vertical.map(|h| h.distance), r.radial.map(|h| h.distance))
}

/// Said with a distance to a structure (Wire to object, Follow and snap;
/// decided 2026-12-06).
pub const CENTRE_LINES_NOTE: &str = "NOT ON THE SAFE SIDE — to the centre lines: the structure \
    is taken as its members' and strings' centre lines, so the distance to their surfaces is \
    smaller by half their width (some centimetres for a lattice member, up to about 0.15 m for an \
    insulator's sheds). For a design value use the internal clearance checks, which measure to \
    the members' and fittings' outlines.";

/// Said with Wire to wire (decided 2026-12-06).
pub const WIRE_TO_WIRE_NOTE: &str = "NOT ON THE SAFE SIDE (small): the closest place is found on \
    the bundles' axes, the wire straight between its solved points; the subconductors are taken \
    apart only there, so the true smallest distance can be a little less. For a design value use \
    the radial clearance checks, which take every subconductor along the whole span.";

/// A wire picked: what its surface needs.
#[derive(Debug, Clone, PartialEq)]
pub struct OnWire {
    /// Its subconductors' axes at the point picked (one for a single
    /// wire).
    pub axes: Vec<[f64; 3]>,
    /// The conductor's radius, m (0: its cable not in the library — the
    /// axis, said so).
    pub radius: f64,
}

/// A point picked.
#[derive(Debug, Clone, PartialEq)]
pub struct Pick {
    /// Where (project coordinates, m).
    pub at: [f64; 3],
    /// What it is, in words ("wire S4 span 2", "structure T12 base", …).
    pub what: String,
    /// On a wire: its subconductors and radius.
    pub wire: Option<OnWire>,
    /// What it is attached to (kept with a measurement).
    pub anchor: Anchor,
}

/// One line of a result: its name, value and unit (empty: a text).
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// What it is.
    pub name: String,
    /// The value, as computed.
    pub value: f64,
    /// Its unit ("m", "°"; "" for a count or a text in `name`).
    pub unit: &'static str,
}

/// A measurement made.
#[derive(Debug, Clone, PartialEq)]
pub struct Measurement {
    /// The tool.
    pub kind: Kind,
    /// The points picked.
    pub picks: Vec<Pick>,
    /// The weather case the wires were in.
    pub case: String,
    /// The main value (the first row) and the others.
    pub rows: Vec<Row>,
    /// Notes: how the ends were taken (a wire's surface, the ground
    /// surface missing…).
    pub notes: Vec<String>,
    /// The line drawn in the views (none: a single point's height —
    /// from the point down to the ground).
    pub line: Option<([f64; 3], [f64; 3])>,
    /// A second line drawn, without a label (an angle's second arm).
    pub arm: Option<([f64; 3], [f64; 3])>,
    /// From the first point to the second (two points): the bearing in
    /// plan (from grid north, clockwise; none straight up or down) and
    /// the elevation angle (from the horizontal, up positive), degrees —
    /// written beside the value in the views (decided 2026-11-04: "for all
    /// the tools that measure the difference between 2 points you should
    /// write 2 angles (one on the flat ground like a compass and the
    /// elevation angle)").
    pub angles: Option<(Option<f64>, f64)>,
}

impl Measurement {
    /// The value in the views and the panel's heading (0.01 m).
    pub fn label(&self) -> String {
        let mut out = match self.rows.first() {
            Some(r) => format!("{} {}", fmt(r.value, r.unit), r.unit)
                .trim()
                .to_owned(),
            None => return self.notes.first().cloned().unwrap_or_default(),
        };
        if let Some((bearing, elevation)) = self.angles {
            if let Some(b) = bearing {
                out.push_str(&format!(" · az {b:.1}°"));
            }
            out.push_str(&format!(" · el {elevation:+.1}°"));
        }
        out
    }

    /// As a click leaves it: with what the estimate of the jumpers' loads
    /// leaves out where the wires and jumpers picked hang (2026-12-28,
    /// [`ohl_loads::jumper_notes::measured_note`]). Not while the pointer
    /// moves: the clamps are looked for in the whole line.
    #[must_use]
    pub fn clicked(mut self, model: &Model) -> Self {
        let (mut spans, mut jumpers) = (Vec::new(), Vec::new());
        // (The structures at the ends of `span` of `section`.)
        let ends = |section: &str, span: usize| {
            let points = &model.line.section_by_id(section)?.points;
            let ends = points.get(span..)?.get(..2)?;
            Some([&*ends[0].structure, &*ends[1].structure])
        };
        for pick in &self.picks {
            let span = match &pick.anchor {
                Anchor::Wire { section, span, .. } => Some((section, Some(*span))),
                Anchor::SpanPoint { section, label } => {
                    let points = model.line.section_by_id(section).map(|s| &s.span_points);
                    let point = points.and_then(|p| p.iter().find(|p| p.label == *label));
                    Some((section, point.map(|p| p.span)))
                }
                Anchor::Jumper { jumper, .. } => {
                    jumpers.push(jumper.as_str());
                    None
                }
                _ => None,
            };
            if let Some((section, Some(span))) = span
                && let Some(ends) = ends(section, span)
            {
                spans.push((section.as_str(), ends));
            }
        }
        if !self.rows.is_empty() {
            self.notes.extend(ohl_loads::jumper_notes::measured_note(
                &model.line,
                &spans,
                &jumpers,
            ));
        }
        self
    }

    /// As tab-separated text with every value in full: a heading line
    /// (tool, case, the picks) and one line per row.
    pub fn text(&self) -> String {
        let mut out = format!("{}\t{}", self.kind.name(), self.case);
        for p in &self.picks {
            out.push_str(&format!(
                "\t{} ({}, {}, {})",
                p.what, p.at[0], p.at[1], p.at[2]
            ));
        }
        out.push('\n');
        for r in &self.rows {
            out.push_str(&format!("{}\t{}\t{}\n", r.name, r.value, r.unit));
        }
        for n in &self.notes {
            out.push_str(&format!("{n}\n"));
        }
        out
    }
}

/// A value shown: 0.01 (m, °), the full value kept.
pub fn fmt(v: f64, unit: &str) -> String {
    if unit.is_empty() {
        format!("{v}")
    } else {
        format!("{v:.2}")
    }
}

/// The point clicked as a pick, in weather case `case` of `model`: what
/// it is attached to ([`anchor_of`]), then its point from that
/// ([`pick_of`]) — the same way a kept measurement is computed again.
pub fn resolve(model: &Model, case: usize, u: &Use) -> Option<Pick> {
    pick_of(model, case, &anchor_of(model, case, u)?)
}

/// Why nothing is measured or placed on the wire `target`: it is drawn, but
/// not calculated (its routes not worked on); none: another reason.
pub fn not_calculated(model: &Model, case: usize, target: &Selection) -> Option<String> {
    match target {
        Selection::Span { section: id, .. } | Selection::Jumper(id) => {
            crate::worked_part::why_no_value(model, id, case).map(|why| format!("{id}: {why}"))
        }
        _ => None,
    }
}

/// What a click is attached to: on a span or a jumper the point of its
/// wire clicked (by its share of the wire's length); an object by id; a
/// LiDAR point by its coordinates and class; else the point under the
/// cursor (the ground; in the profile, the point of its plane).
pub fn anchor_of(model: &Model, case: usize, u: &Use) -> Option<Anchor> {
    Some(match (&u.target, u.on) {
        (Selection::Span { section, span }, Some(on)) => {
            let points = &model.shape(section, case)?.spans.get(*span)?.points;
            Anchor::Wire {
                section: section.clone(),
                span: *span,
                fraction: fraction_along(points, on),
            }
        }
        (Selection::Jumper(id), Some(on)) => Anchor::Jumper {
            jumper: id.clone(),
            fraction: fraction_along(&model.jumper_shape(id, case)?.points, on),
        },
        (Selection::Structure(id), _) => Anchor::Structure {
            structure: id.clone(),
        },
        (Selection::Attachment { structure, set }, _) => Anchor::Attachment {
            structure: structure.clone(),
            set: *set,
        },
        (Selection::SpanPoint { section, label }, _) => Anchor::SpanPoint {
            section: section.clone(),
            label: label.clone(),
        },
        (Selection::AlignmentPoint { id }, _) => Anchor::AlignmentPoint { id: id.clone() },
        (Selection::LidarPoint((_, class)), _) => Anchor::Lidar {
            at: u.target.focus(model, case)?,
            class: *class,
        },
        (Selection::None, _) => Anchor::Point {
            at: u.at?,
            what: String::new(),
        },
        (t, _) => Anchor::Point {
            at: t.focus(model, case)?,
            what: match t {
                Selection::SurveyPoint(k) => format!("survey point {}", k + 1),
                other => other.describe(),
            },
        },
    })
}

/// The share of `points`' length (a polyline) from its start to the
/// point of it nearest to `p`, 0 to 1.
pub fn fraction_along(points: &[[f64; 3]], p: [f64; 3]) -> f64 {
    let d = |a: [f64; 3], b: [f64; 3]| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
    let total: f64 = points.windows(2).map(|w| d(w[0], w[1])).sum();
    if total <= 0.0 {
        return 0.0;
    }
    let (mut best, mut at, mut start) = (f64::INFINITY, 0.0, 0.0);
    for w in points.windows(2) {
        let l = d(w[0], w[1]);
        let u = if l > 0.0 {
            ((0..3)
                .map(|k| (p[k] - w[0][k]) * (w[1][k] - w[0][k]))
                .sum::<f64>()
                / (l * l))
                .clamp(0.0, 1.0)
        } else {
            0.0
        };
        let q = [0, 1, 2].map(|k| w[0][k] + u * (w[1][k] - w[0][k]));
        let e = d(q, p);
        if e < best {
            best = e;
            at = start + u * l;
        }
        start += l;
    }
    (at / total).clamp(0.0, 1.0)
}

/// The point at share `f` of `points`' length.
pub fn point_along(points: &[[f64; 3]], f: f64) -> Option<[f64; 3]> {
    let d = |a: [f64; 3], b: [f64; 3]| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
    let total: f64 = points.windows(2).map(|w| d(w[0], w[1])).sum();
    let mut left = f.clamp(0.0, 1.0) * total;
    for w in points.windows(2) {
        let l = d(w[0], w[1]);
        if left <= l && l > 0.0 {
            let u = left / l;
            return Some([0, 1, 2].map(|k| w[0][k] + u * (w[1][k] - w[0][k])));
        }
        left -= l;
    }
    points.last().copied()
}

/// The point `anchor` is at in weather case `case` (a wire: with its
/// subconductors and radius, for its surface); none when its object is
/// not there (deleted, not solved in that case).
pub fn pick_of(model: &Model, case: usize, anchor: &Anchor) -> Option<Pick> {
    let wire = |section: &str, points: &[[f64; 3]], at: [f64; 3]| {
        let sec = model.line.sections.iter().find(|s| s.id == section)?;
        let mut axes = crate::scene::subconductors_at(sec, points, at);
        if axes.is_empty() {
            axes = vec![at];
        }
        // C3's question 24: the wire as its route's library set reads it.
        // (Kept per version of the line: asked for at every frame.)
        let id = model.panel_facts().section_wire(&model.line, &sec.id)?;
        let radius = model
            .library
            .get(&id)
            .map_or(0.0, |c| 0.5 * c.diameter.si());
        Some(OnWire { axes, radius })
    };
    let plain = |at: [f64; 3], what: String| Pick {
        at,
        what,
        wire: None,
        anchor: anchor.clone(),
    };
    Some(match anchor {
        Anchor::Wire {
            section,
            span,
            fraction,
        } => {
            let points = &model.shape(section, case)?.spans.get(*span)?.points;
            let at = point_along(points, *fraction)?;
            Pick {
                at,
                what: format!("wire {section} span {}", span + 1),
                wire: wire(section, points, at),
                anchor: anchor.clone(),
            }
        }
        Anchor::Jumper { jumper, fraction } => {
            let j = model.line.jumpers.iter().find(|j| &j.id == jumper)?;
            let section = model
                .line
                .sections
                .iter()
                .find(|s| match &j.from {
                    ohl_line::JumperEnd::Wire(p) => s.points.contains(p),
                    _ => false,
                })
                .map(|s| s.id.clone());
            let points = &model.jumper_shape(jumper, case)?.points;
            let at = point_along(points, *fraction)?;
            Pick {
                at,
                what: format!("jumper {jumper}"),
                wire: section.and_then(|s| wire(&s, points, at)),
                anchor: anchor.clone(),
            }
        }
        Anchor::Structure { structure } => plain(
            model.line.structure(structure)?.position,
            format!("structure {structure} (base)"),
        ),
        Anchor::OnStructure { structure, offset } => {
            let base = model.line.structure(structure)?.position;
            plain(
                [0, 1, 2].map(|k| base[k] + offset[k]),
                format!("structure {structure}"),
            )
        }
        Anchor::Attachment { structure, set } => plain(
            model
                .line
                .wire_point(&ohl_line::SectionPoint::new(structure.clone(), *set))?
                .position,
            format!("wire point {structure} set {set} (as placed)"),
        ),
        Anchor::SpanPoint { section, label } => plain(
            Selection::SpanPoint {
                section: section.clone(),
                label: label.clone(),
            }
            .focus(model, case)?,
            format!("span point {label} of {section}"),
        ),
        Anchor::AlignmentPoint { id } => plain(
            crate::selection::alignment_point(model, id)?,
            format!("alignment point {id}"),
        ),
        Anchor::Lidar { at, class } => plain(*at, format!("LiDAR point (class {class})")),
        // A sheet annotation's point: on a drawing, not in the views.
        Anchor::Plan { .. } | Anchor::Profile { .. } | Anchor::Paper { .. } => return None,
        Anchor::Point { at, what } => plain(
            *at,
            if what.is_empty() {
                "point".to_owned()
            } else {
                what.clone()
            },
        ),
    })
}

/// The point of `p` measured towards `to`: on a wire the surface of the
/// subconductor nearest to `to` (its axis when the radius is unknown).
fn surface_towards(p: &Pick, to: [f64; 3]) -> [f64; 3] {
    let Some(w) = &p.wire else {
        return p.at;
    };
    let d = |a: [f64; 3]| (0..3).map(|k| (a[k] - to[k]).powi(2)).sum::<f64>().sqrt();
    let axis = w
        .axes
        .iter()
        .copied()
        .min_by(|a, b| d(*a).total_cmp(&d(*b)))
        .unwrap_or(p.at);
    let l = d(axis);
    if l <= w.radius || l == 0.0 {
        return axis;
    }
    [0, 1, 2].map(|k| axis[k] + (to[k] - axis[k]) * w.radius / l)
}

/// The line's alignments: name, centreline and stationing (made once per
/// line version: the readout and the live value ask every frame).
#[derive(Debug, Clone, Default)]
pub struct Centrelines {
    /// The line version they are of.
    version: Option<u64>,
    /// Name, centreline and stationing of each alignment.
    lines: Vec<(String, Vec<[f64; 3]>, ohl_line::Stationing)>,
}

/// Where a point is along an alignment ([`Centrelines::station_of`]).
#[derive(Debug, Clone, PartialEq)]
pub struct OnAlignment {
    /// The alignment's name (its id when it has none).
    pub name: String,
    /// The station shown (its start station and station equations), m.
    pub station: f64,
    /// The distance along it from its first point, m: differences along
    /// it are taken of these (a station equation between two points makes
    /// their stations' difference another number).
    pub along: f64,
    /// The offset, right of the direction of stationing positive, m.
    pub offset: f64,
}

impl Centrelines {
    /// The alignments of `model`'s line.
    pub fn of(model: &Model) -> Self {
        // (Those kept for the line's version: 2026-12-17.)
        let lines = model
            .alignment_views()
            .iter()
            .map(|v| {
                let name = if v.name.is_empty() {
                    v.id.clone()
                } else {
                    v.name.clone()
                };
                (name, v.centreline(&model.line), v.stationing.clone())
            })
            .filter(|(_, c, _)| c.len() >= 2)
            .collect();
        Self {
            version: Some(model.line_version),
            lines,
        }
    }

    /// Made again if the line changed.
    pub fn update(&mut self, model: &Model) {
        if self.version != Some(model.line_version) {
            *self = Self::of(model);
        }
    }

    /// The station and offset of `p` on the nearest alignment (by its
    /// offset).
    pub fn station_of(&self, p: [f64; 3]) -> Option<OnAlignment> {
        let mut best: Option<OnAlignment> = None;
        for (name, c, st) in &self.lines {
            let (s, o) = ohl_line::route::project(c, p);
            if best.as_ref().is_none_or(|b| o.abs() < b.offset.abs()) {
                best = Some(OnAlignment {
                    name: name.clone(),
                    station: st.shown(s),
                    along: s,
                    offset: o,
                });
            }
        }
        best
    }
}

/// The measurement `kind` of `picks` (as many as it takes), wires in
/// weather case `case_name`; stations on `lines`.
pub fn measure(
    model: &Model,
    lines: &Centrelines,
    kind: Kind,
    picks: &[Pick],
    case_name: &str,
) -> Measurement {
    measure_with(model, lines, kind, picks, case_name, true)
}

/// [`measure`]; without `whole`, what follows the cursor: the clearance's
/// sweep along the span left for the click.
pub fn measure_with(
    model: &Model,
    lines: &Centrelines,
    kind: Kind,
    picks: &[Pick],
    case_name: &str,
    whole: bool,
) -> Measurement {
    let mut rows = Vec::new();
    let mut notes = Vec::new();
    let mut line = None;
    let mut arm = None;
    let row = |name: &str, value: f64, unit: &'static str| Row {
        name: name.into(),
        value,
        unit,
    };
    match kind {
        Kind::Distance => {
            let (a, b) = (&picks[0], &picks[1]);
            // Each end towards the other (a wire: its surface).
            let p = surface_towards(a, b.at);
            let q = surface_towards(b, p);
            let p = surface_towards(a, q);
            let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
            let h = d[0].hypot(d[1]);
            rows.push(row("distance", h.hypot(d[2]), "m"));
            rows.push(row("horizontal", h, "m"));
            rows.push(row("vertical (second − first)", d[2], "m"));
            if let (Some(sa), Some(sb)) = (lines.station_of(p), lines.station_of(q))
                && sa.name == sb.name
            {
                rows.push(row(&format!("along {}", sa.name), sb.along - sa.along, "m"));
                rows.push(row("across (offset change)", sb.offset - sa.offset, "m"));
            }
            // A point of a structure's drawn lines (Follow and snap on a
            // structure; decided 2026-12-06): its centre lines.
            if [a, b]
                .iter()
                .any(|x| matches!(x.anchor, Anchor::OnStructure { .. }))
            {
                notes.push(CENTRE_LINES_NOTE.into());
            }
            for (x, end) in [(a, "first"), (b, "second")] {
                if let Some(w) = &x.wire {
                    notes.push(if w.radius > 0.0 {
                        format!(
                            "{end}: the wire's surface (radius {:.1} mm)",
                            w.radius * 1e3
                        )
                    } else {
                        format!("{end}: the wire's axis (its cable is not in the library)")
                    });
                }
            }
            line = Some((p, q));
        }
        Kind::Angle => {
            // The vertex is the second pick; a wire picked: the point of
            // its axis clicked (an angle between directions, not a
            // distance to a surface).
            let (a, o, c) = (picks[0].at, picks[1].at, picks[2].at);
            let (u, v) = (
                [a[0] - o[0], a[1] - o[1], a[2] - o[2]],
                [c[0] - o[0], c[1] - o[1], c[2] - o[2]],
            );
            match angle_between(u, v) {
                Some(t) => {
                    rows.push(row("angle at the second point", t, "°"));
                    let flat = |x: P3| [x[0], x[1], 0.0];
                    match angle_between(flat(u), flat(v)) {
                        Some(t) => rows.push(row("angle in plan", t, "°")),
                        None => notes
                            .push("in plan: an arm straight up or down, no angle in plan".into()),
                    }
                    rows.push(row("first arm (second to first)", dist(o, a), "m"));
                    rows.push(row("second arm (second to third)", dist(o, c), "m"));
                    for (x, name) in [(a, "first arm"), (c, "second arm")] {
                        if let Some((bearing, elevation)) = direction(o, x) {
                            if let Some(b) = bearing {
                                rows.push(row(&format!("{name}: bearing in plan"), b, "°"));
                            }
                            rows.push(row(&format!("{name}: elevation angle"), elevation, "°"));
                        }
                    }
                }
                None => notes.push("two of the points are the same: no angle".into()),
            }
            notes.push(
                "the angle at the second point clicked, between the lines to the first and the \
                 third; a wire: the point of its axis clicked"
                    .into(),
            );
            line = Some((o, a));
            arm = Some((o, c));
        }
        Kind::Height => {
            let a = &picks[0];
            let case = model
                .cases
                .iter()
                .position(|c| c.case.name == case_name)
                .unwrap_or(0);
            // A wire: the bottom of its lowest subconductor, its radius as
            // solved (decided 2026-12-07: as the checks).
            let radius = solved_radius(model, case, a).0;
            let low = match &a.wire {
                Some(w) => w
                    .axes
                    .iter()
                    .copied()
                    .min_by(|x, y| x[2].total_cmp(&y[2]))
                    .unwrap_or(a.at),
                None => a.at,
            };
            let bottom = [low[0], low[1], low[2] - radius];
            match ground_here(model, bottom[0], bottom[1]) {
                Some(g) => {
                    rows.push(row("height above ground", bottom[2] - g, "m"));
                    rows.push(row("point height", bottom[2], "m"));
                    rows.push(row("ground height", g, "m"));
                    line = Some((bottom, [bottom[0], bottom[1], g]));
                }
                None => notes.push(no_ground(model, "no ground surface under this point")),
            }
            if let Some(w) = &a.wire {
                notes.push(if radius > 0.0 {
                    format!(
                        "the bottom of the wire's lowest subconductor (radius as solved {:.1} mm{})",
                        radius * 1e3,
                        if radius > w.radius + 1e-6 {
                            ", iced"
                        } else {
                            ""
                        }
                    )
                } else {
                    "the wire's axis (its cable is not in the library)".into()
                });
            }
            // Named on the click (not with every move of the cursor).
            if whole {
                notes.extend(ground_notes(model));
            }
            notes.push("ground height: the ground straight under the point".into());
        }
        Kind::Stations => {
            let ends: Vec<Option<OnAlignment>> =
                picks.iter().map(|p| lines.station_of(p.at)).collect();
            for (k, e) in ends.iter().enumerate() {
                let which = if k == 0 { "first" } else { "second" };
                match e {
                    Some(e) => {
                        rows.push(row(
                            &format!("{which}: station on {}", e.name),
                            e.station,
                            "m",
                        ));
                        rows.push(row(&format!("{which}: offset"), e.offset, "m"));
                    }
                    None => notes.push(format!("{which}: no alignment")),
                }
            }
            if let [Some(a), Some(b)] = &ends[..] {
                if a.name == b.name {
                    rows.insert(0, row(&format!("along {}", a.name), b.along - a.along, "m"));
                    if ((b.station - a.station) - (b.along - a.along)).abs() > 1e-6 {
                        notes.push(
                            "a station equation lies between them: the distance along the \
                             alignment is not their stations' difference"
                                .into(),
                        );
                    }
                } else {
                    notes.push(format!(
                        "on two alignments ({} and {}): no station difference",
                        a.name, b.name
                    ));
                }
            }
            notes.push(
                "stations as shown along the alignment: its start station and station \
                 equations (Alignments table)"
                    .into(),
            );
            let (p, q) = (picks[0].at, picks[1].at);
            rows.push(row(
                "straight, in plan",
                (q[0] - p[0]).hypot(q[1] - p[1]),
                "m",
            ));
            line = Some((p, q));
        }
        Kind::WireToWire | Kind::WireToObject => {
            let case = model
                .cases
                .iter()
                .position(|c| c.case.name == case_name)
                .unwrap_or(0);
            let a_line = wire_line(model, case, &picks[0].anchor);
            // The other end: a wire, a structure's lines, else a point.
            let b_lines: Vec<Vec<P3>> = match (&picks[1].anchor, kind) {
                (a, Kind::WireToWire) => wire_line(model, case, a).into_iter().collect(),
                (Anchor::Structure { structure } | Anchor::OnStructure { structure, .. }, _) => {
                    model
                        .line
                        .structure(structure)
                        .map(|st| crate::scene::structure_and_equipment(model, st))
                        .unwrap_or_default()
                }
                _ => vec![vec![picks[1].at]],
            };
            let found = a_line.as_ref().and_then(|a| {
                b_lines
                    .iter()
                    .filter_map(|b| match b.len() {
                        1 => closest_on_line(a, b[0]).map(|(p, d)| (p, b[0], d)),
                        _ => closest_lines(a, b),
                    })
                    .min_by(|x, y| x.2.total_cmp(&y.2))
            });
            match found {
                None => notes.push(if a_line.is_none() {
                    "the first pick is not on a wire (a span or a jumper)".into()
                } else {
                    "nothing to measure to".into()
                }),
                Some((pa, pb, axis)) => {
                    // Each wire's surface at the points found.
                    let on_wire = |pick: &Pick, at: P3| -> Option<Pick> {
                        let line = wire_line(model, case, &pick.anchor)?;
                        let anchor = match &pick.anchor {
                            Anchor::Wire { section, span, .. } => Anchor::Wire {
                                section: section.clone(),
                                span: *span,
                                fraction: fraction_along(&line, at),
                            },
                            Anchor::Jumper { jumper, .. } => Anchor::Jumper {
                                jumper: jumper.clone(),
                                fraction: fraction_along(&line, at),
                            },
                            _ => return None,
                        };
                        pick_of(model, case, &anchor)
                    };
                    let a = on_wire(&picks[0], pa);
                    let b = (kind == Kind::WireToWire)
                        .then(|| on_wire(&picks[1], pb))
                        .flatten();
                    let p = a.as_ref().map_or(pa, |x| surface_towards(x, pb));
                    let q = b.as_ref().map_or(pb, |x| surface_towards(x, p));
                    let p = a.as_ref().map_or(p, |x| surface_towards(x, q));
                    let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
                    let h = d[0].hypot(d[1]);
                    // A structure is taken as its members' and strings'
                    // centre lines (decided 2026-12-06: said in the row).
                    let to_lines = kind == Kind::WireToObject
                        && matches!(
                            picks[1].anchor,
                            Anchor::Structure { .. } | Anchor::OnStructure { .. }
                        );
                    rows.push(row(
                        if to_lines {
                            "shortest distance to the centre lines"
                        } else {
                            "shortest distance"
                        },
                        h.hypot(d[2]),
                        "m",
                    ));
                    rows.push(row("between the axes", axis, "m"));
                    rows.push(row("horizontal", h, "m"));
                    rows.push(row("vertical (second − first)", d[2], "m"));
                    if h.hypot(d[2]) > 0.0 {
                        rows.push(row(
                            "angle from the vertical",
                            h.atan2(d[2].abs()).to_degrees(),
                            "°",
                        ));
                    }
                    notes.push(
                        "the closest points of the whole span(s) as solved in this case, every \
                         segment against every segment (exact on the solved wire); to the \
                         wires' surfaces"
                            .into(),
                    );
                    if to_lines {
                        notes.push(CENTRE_LINES_NOTE.into());
                    }
                    if kind == Kind::WireToWire {
                        notes.push(WIRE_TO_WIRE_NOTE.into());
                    }
                    line = Some((p, q));
                }
            }
        }
        Kind::Clearance => {
            let case = model
                .cases
                .iter()
                .position(|c| c.case.name == case_name)
                .unwrap_or(0);
            let a = &picks[0];
            // As the clearance checks take the wire (decided 2026-12-07):
            // its radius as solved (iced in a case with ice), less the most
            // it lies off its solved points; vertically, the radius on the
            // sloping piece.
            let bare = a.wire.as_ref().map_or(0.0, |w| w.radius);
            let (radius, off) = solved_radius(model, case, a);
            let slope = wire_line(model, case, &a.anchor)
                .and_then(|l| {
                    l.windows(2)
                        .map(|w| {
                            (
                                w[0],
                                w[1],
                                ohl_clearance::geometry::closest_on_segment(a.at, w[0], w[1]).1,
                            )
                        })
                        .min_by(|x, y| x.2.total_cmp(&y.2))
                })
                .map_or(1.0, |(p, q, _)| {
                    let h = (q[0] - p[0]).hypot(q[1] - p[1]);
                    let rise = (q[2] - p[2]).abs();
                    if h > 0.0 { h.hypot(rise) / h } else { 1.0 }
                });
            let lowest = a
                .wire
                .as_ref()
                .and_then(|w| w.axes.iter().copied().min_by(|x, y| x[2].total_cmp(&y[2])))
                .unwrap_or(a.at);
            let bottom = [lowest[0], lowest[1], lowest[2] - radius * slope];
            if let Some(g) = ground_here(model, bottom[0], bottom[1]) {
                rows.push(row("vertical clearance here", bottom[2] - g - off, "m"));
            }
            // Shortest: from each subconductor's surface.
            let axes = a.wire.as_ref().map_or(vec![a.at], |w| w.axes.clone());
            let shortest = axes
                .iter()
                .filter_map(|x| {
                    closest_ground(model, *x, ground_radius(model, *x)).map(|(q, d)| (*x, q, d))
                })
                .min_by(|x, y| x.2.total_cmp(&y.2));
            match shortest {
                Some((from, q, d)) => {
                    let p = surface_towards(
                        &Pick {
                            at: from,
                            what: String::new(),
                            wire: Some(OnWire {
                                axes: vec![from],
                                radius,
                            }),
                            anchor: a.anchor.clone(),
                        },
                        q,
                    );
                    rows.insert(0, row("shortest to the ground here", d - radius - off, "m"));
                    line = Some((p, q));
                }
                None => notes.push(no_ground(model, "no ground surface near this point")),
            }
            if a.wire.is_some() {
                notes.push(format!(
                    "here: as the clearance checks take the wire — less its radius as solved \
                     ({:.1} mm{}) and the most it lies off its solved points ({:.1} mm)",
                    radius * 1e3,
                    if radius > bare + 1e-6 { ", iced" } else { "" },
                    off * 1e3
                ));
            }
            // Along the whole span (on the click): as the vertical and
            // radial clearance checks measure it (decided 2026-12-06:
            // every subconductor, between the solved points too).
            if let Some(w) = span_wire(model, case, &a.anchor).filter(|_| whole) {
                match model.ground_for_checks() {
                    Some(terrain) => {
                        // (Refused where a piece of the ground could not
                        // be made: no value without it.)
                        let watch = crate::job::GroundWatch::begin();
                        let (mut v, mut s) = along_span(&w, &terrain);
                        if let Some(why) = watch.failed() {
                            (v, s) = (None, None);
                            notes.push(format!("along the span: not measured: {why}"));
                        }
                        if let Some(v) = v {
                            rows.push(row("smallest vertical along the span", v, "m"));
                        }
                        if let Some(s) = s {
                            rows.push(row("smallest shortest along the span", s, "m"));
                        }
                        notes.push(format!(
                            "along the span: as the vertical and radial clearance checks measure \
                             it — every subconductor over the whole solved span, the vertical at \
                             every edge of the ground's triangles under each piece, the shortest \
                             every {} m with its sampling bound; less the wire's radius as solved \
                             ({:.1} mm) and the most it lies off its solved points ({:.1} mm)",
                            ohl_clearance::checks::GROUND_STEP,
                            w.surface_radius * 1e3,
                            w.polyline_error * 1e3
                        ));
                    }
                    None => notes.push(no_ground(model, "along the span: no ground surface")),
                }
            }
            // Named on the click (not with every move of the cursor).
            if whole {
                notes.extend(ground_notes(model));
            }
            notes.push(
                "the shortest distance over every triangle that can be nearer than the ground \
                 straight under the point, exact; a measurement, not a check (no rule, no limit)"
                    .into(),
            );
        }
    }
    // Two points measured between: the direction's two angles, as rows
    // and beside the value.
    let angles = match kind {
        Kind::Distance | Kind::Stations | Kind::WireToWire | Kind::WireToObject => {
            line.and_then(|(p, q)| direction(p, q))
        }
        Kind::Height | Kind::Clearance | Kind::Angle => None,
    };
    if let Some((bearing, elevation)) = angles {
        if let Some(b) = bearing {
            rows.push(row("bearing in plan (from grid north, clockwise)", b, "°"));
        }
        rows.push(row(
            "elevation angle (from the horizontal, up +)",
            elevation,
            "°",
        ));
    }
    Measurement {
        kind,
        picks: picks.to_vec(),
        case: case_name.to_owned(),
        rows,
        notes,
        line,
        arm,
        angles,
    }
}

/// The measuring tools' state: the picks so far, the point under the
/// cursor, the measurements made (the panel's).
#[derive(Debug, Default)]
pub struct Measuring {
    /// The tool the picks are for.
    pub kind: Option<Kind>,
    /// The picks so far.
    pub picks: Vec<Pick>,
    /// The point under the cursor (a measuring tool held).
    pub hover: Option<Pick>,
    /// The measurement to the point under the cursor, before the click.
    pub live: Option<Measurement>,
    /// The measurements made, newest last.
    pub done: Vec<Measurement>,
    /// The panel shown.
    pub open: bool,
    /// The line's alignments, for the stations.
    pub lines: Centrelines,
    /// The annotations kept in the project, with what each gives now.
    pub kept: Vec<Kept>,
    /// What `kept` was computed from: the annotations' stamp, the line
    /// version, the case, its solution (none: not solved) and others' shown.
    kept_key: Option<(u64, u64, usize, Option<u64>, Others)>,
    /// The kept ones as the views draw them, for others' shown as given
    /// (made with `kept`, not every frame).
    drawn: Option<(Others, KeptLines, KeptNotes)>,
    /// A note being written (the Note tool clicked an object).
    pub note: Option<NoteDraft>,
    /// A note's window just opened (the mouse is freed).
    pub note_opened: bool,
    /// A kept measurement or note being edited (the Edit tool clicked
    /// it): as kept, its text as typed.
    pub editing: Option<(ohl_session::annotations::Annotation, String)>,
    /// Commands to perform (keep, delete), taken by the app each frame.
    pub actions: Vec<(String, ohl_session::Command)>,
    /// The follow-and-snap tool ([`crate::follow`]).
    pub follow: crate::follow::Follow,
    /// The panel was open in the last frame (opened since: the mouse is
    /// freed).
    pub was_open: bool,
}

/// An annotation kept in the project and what it gives now.
#[derive(Debug, Clone)]
pub struct Kept {
    /// As kept.
    pub ann: ohl_session::annotations::Annotation,
    /// A dimension computed again (or why it cannot be: its object not
    /// drawn in the case shown).
    pub now: Result<Measurement, String>,
    /// A note's point.
    pub at: Option<[f64; 3]>,
    /// Made by the user (else by another: hidden on a tick).
    pub mine: bool,
}

/// A note being written.
#[derive(Debug, Clone, PartialEq)]
pub struct NoteDraft {
    /// What it is attached to.
    pub anchor: Anchor,
    /// What that is.
    pub what: String,
    /// Its text so far.
    pub text: String,
}

/// Others' kept measurements and notes shown (the Display options' ticks,
/// [`crate::annotations::SectionDisplay`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Others {
    /// Others' measurements.
    pub measurements: bool,
    /// Others' notes.
    pub notes: bool,
}

impl Others {
    /// As the Display options tick them.
    pub fn of(display: &crate::annotations::SectionDisplay) -> Self {
        Self {
            measurements: !display.hide_others_measurements,
            notes: !display.hide_others_notes,
        }
    }
}

impl Measuring {
    /// A pick of tool `kind`: kept, and once there are enough the
    /// measurement made (the panel opened).
    pub fn click(
        &mut self,
        model: &Model,
        kind: Kind,
        case_name: &str,
        pick: Pick,
    ) -> Result<(), String> {
        if self.kind != Some(kind) {
            self.picks.clear();
            self.kind = Some(kind);
        }
        if kind.wants_wire(self.picks.len())
            && !matches!(pick.anchor, Anchor::Wire { .. } | Anchor::Jumper { .. })
        {
            return Err(format!(
                "{}: pick a wire (a span or a jumper), not {}",
                kind.name(),
                pick.what
            ));
        }
        self.picks.push(pick);
        if self.picks.len() >= kind.picks() {
            let picks = std::mem::take(&mut self.picks);
            self.lines.update(model);
            self.done
                .push(measure(model, &self.lines, kind, &picks, case_name).clicked(model));
            self.open = true;
        }
        self.live = None;
        Ok(())
    }

    /// The point under the cursor with tool `kind` held: the live
    /// measurement from the picks so far (the last pick missing: this
    /// point).
    pub fn hover(&mut self, model: &Model, kind: Kind, case_name: &str, pick: Option<Pick>) {
        if self.kind != Some(kind) {
            self.picks.clear();
            self.kind = Some(kind);
        }
        self.lines.update(model);
        let lines = &self.lines;
        self.live = pick.as_ref().and_then(|p| {
            (self.picks.len() + 1 == kind.picks()
                && (!kind.wants_wire(self.picks.len())
                    || matches!(p.anchor, Anchor::Wire { .. } | Anchor::Jumper { .. })))
            .then(|| {
                // (Not where it measures to ground not made yet: none is
                // made for a move of the pointer; a click makes it.)
                let case = model
                    .cases
                    .iter()
                    .position(|c| c.case.name == case_name)
                    .unwrap_or(0);
                if GroundAsked::of_pick(model, case, kind, p, false).is_some_and(|g| !g.there()) {
                    return None;
                }
                let mut all = self.picks.clone();
                all.push(p.clone());
                Some(measure_with(model, lines, kind, &all, case_name, false))
            })
            .flatten()
        });
        self.hover = pick;
    }

    /// The picks given up (Escape, another tool).
    pub fn cancel(&mut self) {
        self.picks.clear();
        self.hover = None;
        self.live = None;
    }

    /// What the views draw on top: lines with their labels, and points
    /// (the picks so far and the point under the cursor).
    pub fn overlay(&self, others: Others) -> Overlay {
        let mut lines = Vec::new();
        if let Some(m) = self.live.as_ref().or(self.done.last()) {
            if let Some((a, b)) = m.line {
                lines.push((a, b, m.label()));
            }
            // An angle's second arm: its line only.
            if let Some((a, b)) = m.arm {
                lines.push((a, b, String::new()));
            }
        }
        let (kept, notes) = match &self.drawn {
            Some((o, kept, notes)) if *o == others => (kept.clone(), notes.clone()),
            _ => self.kept_drawn(others),
        };
        let mut points: Vec<[f64; 3]> = self.picks.iter().map(|p| p.at).collect();
        if let Some(h) = &self.hover {
            points.push(h.at);
        }
        Overlay {
            lines,
            points,
            hover: self.hover.as_ref().map(|h| (h.at, h.what.clone())),
            kept,
            notes,
        }
    }

    /// The kept measurements' lines and the notes drawn, with their
    /// labels (others' on their ticks).
    fn kept_drawn(&self, others: Others) -> (KeptLines, KeptNotes) {
        let mut kept = Vec::new();
        let mut notes = Vec::new();
        for k in &self.kept {
            let by = if k.mine {
                String::new()
            } else {
                format!(" ({})", k.ann.author)
            };
            match (&k.now, k.at) {
                (Ok(m), _) if k.mine || others.measurements => {
                    if let Some((a, b)) = m.line {
                        let text = if k.ann.text.is_empty() {
                            m.label()
                        } else {
                            format!("{} {}", k.ann.text, m.label())
                        };
                        kept.push((k.ann.id.clone(), a, b, format!("{text}{by}")));
                    }
                    if let Some((a, b)) = m.arm {
                        kept.push((k.ann.id.clone(), a, b, String::new()));
                    }
                }
                (_, Some(at)) if k.mine || others.notes => {
                    notes.push((k.ann.id.clone(), at, format!("{}{by}", k.ann.text)));
                }
                _ => {}
            }
        }
        (Arc::new(kept), Arc::new(notes))
    }

    /// The kept annotations computed again when they, the line, the case
    /// shown, its solution or others' shown changed. Others' measurements
    /// hidden are not computed (a clearance sweeps its span).
    pub fn refresh_kept(&mut self, model: &Model, case: usize, others: Others) {
        let Some(session) = model.session() else {
            self.kept.clear();
            self.drawn = None;
            return;
        };
        // (Which solution: the routes worked on may change it.)
        let ready = model
            .cases
            .get(case)
            .filter(|c| c.answered())
            .map(|c| c.serial);
        let key = (
            session.annotations_stamp(),
            model.line_version,
            case,
            ready,
            others,
        );
        if self.kept_key == Some(key) {
            return;
        }
        self.kept_key = Some(key);
        self.lines.update(model);
        let user = model.user_name();
        let case_name = model
            .cases
            .get(case)
            .map_or(String::new(), |c| c.case.name.clone());
        self.kept = session
            .annotations()
            .into_iter()
            .map(|ann| {
                let mine = ann.author == user;
                if !mine && !others.measurements && Kind::of_key(&ann.tool).is_some() {
                    return Kept {
                        mine,
                        ann,
                        now: Err("hidden".into()),
                        at: None,
                    };
                }
                let picks: Option<Vec<Pick>> = ann
                    .anchors
                    .iter()
                    .map(|a| pick_of(model, case, a))
                    .collect();
                let (now, at) = match (Kind::of_key(&ann.tool), picks) {
                    (Some(kind), Some(p)) if p.len() == kind.picks() => {
                        (Ok(measure(model, &self.lines, kind, &p, &case_name)), None)
                    }
                    (None, Some(p)) => (Err(String::new()), p.first().map(|x| x.at)),
                    // (On a wire not worked on: why, and what helps.)
                    _ => (
                        Err(ann
                            .anchors
                            .iter()
                            .find_map(|a| match a {
                                Anchor::Wire { section: id, .. }
                                | Anchor::Jumper { jumper: id, .. } => {
                                    crate::worked_part::why_no_value(model, id, case)
                                }
                                _ => None,
                            })
                            .unwrap_or_else(|| format!("not drawn in weather case {case_name}"))),
                        None,
                    ),
                };
                Kept { mine, ann, now, at }
            })
            .collect();
        let (kept, notes) = self.kept_drawn(others);
        self.drawn = Some((others, kept, notes));
    }

    /// Measurement `k` of the panel kept in the project (a command to
    /// perform), by `user` at `time`.
    pub fn keep(&mut self, k: usize, user: &str, time: String) {
        let Some(m) = self.done.get(k) else {
            return;
        };
        let id = self.next_id(user);
        let ann = ohl_session::annotations::Annotation {
            id: id.clone(),
            kind: ohl_session::annotations::AnnotationKind::Dimension,
            tool: m.kind.key().to_owned(),
            anchors: m.picks.iter().map(|p| p.anchor.clone()).collect(),
            text: String::new(),
            author: user.to_owned(),
            time,
            last: m.rows.first().map(|r| ohl_session::annotations::LastValue {
                value: r.value,
                unit: r.unit.to_owned(),
                case: m.case.clone(),
            }),
            size: None,
        };
        self.actions.push((
            format!("kept {} {}", m.kind.name().to_lowercase(), m.label()),
            ann.put(),
        ));
        self.done.remove(k);
    }

    /// The note written kept (a command to perform).
    pub fn keep_note(&mut self, user: &str, time: String) {
        let Some(n) = self.note.take() else {
            return;
        };
        if n.text.trim().is_empty() {
            return;
        }
        let ann = ohl_session::annotations::Annotation {
            id: self.next_id(user),
            kind: ohl_session::annotations::AnnotationKind::Note,
            tool: String::new(),
            anchors: vec![n.anchor],
            text: n.text.trim().to_owned(),
            author: user.to_owned(),
            time,
            last: None,
            size: None,
        };
        self.actions
            .push((format!("note on {}", n.what), ann.put()));
    }

    /// A free id for `user`'s next annotation: `user-n`.
    fn next_id(&self, user: &str) -> String {
        let prefix = format!("{user}-");
        let taken = self
            .kept
            .iter()
            .filter_map(|k| k.ann.id.strip_prefix(&prefix)?.parse::<u64>().ok())
            .chain(self.actions.iter().filter_map(|(_, c)| match c {
                ohl_session::Command::Put { id, .. } => id.strip_prefix(&prefix)?.parse().ok(),
                _ => None,
            }))
            .max()
            .unwrap_or(0);
        format!("{prefix}{}", taken + 1)
    }

    /// The status bar's readout while a measuring tool is held: the
    /// point under the cursor (its station and offset, its height) and
    /// the live value.
    pub fn readout(&self) -> Option<String> {
        let h = self.hover.as_ref()?;
        let mut out = match self.lines.station_of(h.at) {
            Some(e) => format!(
                "{}: station {:.2} m, offset {:.2} m",
                e.name, e.station, e.offset
            ),
            None => "no alignment".to_owned(),
        };
        out.push_str(&format!(", height {:.2} m — {}", h.at[2], h.what));
        if let Some(m) = &self.live {
            out.push_str(&format!(" — {}: {}", m.kind.name(), m.label()));
        }
        Some(out)
    }

    /// All the measurements as tab-separated text (Copy all, Save CSV).
    pub fn text(&self) -> String {
        self.done
            .iter()
            .map(Measurement::text)
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The Measurements panel: the measurements made, newest first, each
    /// with its rows; copy, CSV, delete, clear.
    pub fn window(
        &mut self,
        ctx: &egui::Context,
        display: &mut crate::annotations::SectionDisplay,
        user: &str,
        now: &dyn Fn() -> String,
    ) {
        self.note_window(ctx, user, now);
        self.edit_window(ctx);
        if !self.open {
            return;
        }
        let mut open = true;
        let mut delete = None;
        let mut keep = None;
        let mut unkeep = None;
        let window = egui::Window::new("Measurements").default_width(380.0);
        let shown = crate::dockable::show(
            ctx,
            crate::dockable::Panel::Measurements,
            "Measurements",
            window,
            Some(&mut open),
            |ui| {
                crate::tool_ui::intro(
                    ui,
                    "Your measurements, the latest first. Keep one to save it in the \
                     project; Copy puts it on the clipboard.",
                    "Hold a measuring tool (the hotbar, or Edit › Tools) and click the \
                     points. Values are shown to 0.01 and copied in full. A measurement \
                     kept is shared with the others working on the project, computed again \
                     when the line changes, and deleted with what it is attached to.",
                    ("user-guide/tools-measure", "the-measurements-panel"),
                );
                ui.horizontal(|ui| {
                    if ui.button("Copy all").clicked() {
                        ui.ctx().copy_text(self.text());
                    }
                    if ui.button("Save CSV…").clicked() {
                        crate::job::save_csv("measurements.csv", &self.text().replace('\t', ","));
                    }
                    if ui.button("Clear").clicked() {
                        self.done.clear();
                    }
                });
                others_ticks(ui, display);
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height(420.0)
                    .show(ui, |ui| {
                        // Kept in the project: every user's (others' on
                        // their ticks), each computed again in the case
                        // shown.
                        let shown: Vec<&Kept> = self
                            .kept
                            .iter()
                            .filter(|k| {
                                k.mine
                                    || if k.ann.tool.is_empty() {
                                        !display.hide_others_notes
                                    } else {
                                        !display.hide_others_measurements
                                    }
                            })
                            .collect();
                        if !shown.is_empty() {
                            ui.label(egui::RichText::new("Kept in the project").strong());
                            for k in shown {
                                ui.horizontal(|ui| {
                                    let value = match &k.now {
                                        Ok(m) => m.label(),
                                        Err(e) if e.is_empty() => k.ann.text.clone(),
                                        Err(e) => match &k.ann.last {
                                            Some(l) => format!(
                                                "{} {} (last, {}; {e})",
                                                fmt(l.value, &l.unit),
                                                l.unit,
                                                l.case
                                            ),
                                            None => e.clone(),
                                        },
                                    };
                                    ui.label(egui::RichText::new(value).strong());
                                    let what = Kind::of_key(&k.ann.tool).map_or("Note", Kind::name);
                                    ui.label(
                                        egui::RichText::new(format!("{what} — {}", k.ann.author))
                                            .small()
                                            .weak(),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui
                                                .small_button("Delete")
                                                .on_hover_text("Delete it from the project (undo brings it back)")
                                                .clicked()
                                            {
                                                unkeep = Some(k.ann.id.clone());
                                            }
                                        },
                                    );
                                });
                            }
                            ui.separator();
                        }
                        if self.done.is_empty() {
                            ui.label(egui::RichText::new("No measurement yet.").weak());
                        }
                        for (k, m) in self.done.iter().enumerate().rev() {
                            ui.push_id(k, |ui| {
                                // The kind above, the value and its buttons below
                                // (the buttons covered a long kind's name).
                                ui.label(egui::RichText::new(m.kind.name()).weak());
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(m.label()).strong().size(16.0));
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.small_button("Delete").clicked() {
                                                delete = Some(k);
                                            }
                                            if ui.small_button("Copy").clicked() {
                                                ui.ctx().copy_text(m.text());
                                            }
                                            if ui
                                                .small_button("Keep")
                                                .on_hover_text(
                                                    "Keep it in the project: shared, computed \
                                                     again when the line changes, deleted with \
                                                     what it is attached to",
                                                )
                                                .clicked()
                                            {
                                                keep = Some(k);
                                            }
                                        },
                                    );
                                });
                                egui::CollapsingHeader::new("details")
                                    .default_open(k + 1 == self.done.len())
                                    .show(ui, |ui| {
                                        egui::Grid::new("rows").striped(true).show(ui, |ui| {
                                            for r in &m.rows {
                                                ui.label(&r.name);
                                                ui.label(
                                                    format!("{} {}", fmt(r.value, r.unit), r.unit)
                                                        .trim()
                                                        .to_owned(),
                                                );
                                                ui.end_row();
                                            }
                                        });
                                        for p in &m.picks {
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "{}: {:.2}, {:.2}, {:.2}",
                                                    p.what, p.at[0], p.at[1], p.at[2]
                                                ))
                                                .small(),
                                            );
                                        }
                                        ui.label(
                                            egui::RichText::new(format!("weather case {}", m.case))
                                                .small()
                                                .weak(),
                                        );
                                        for n in &m.notes {
                                            ui.label(egui::RichText::new(n).small().weak());
                                        }
                                    });
                                ui.separator();
                            });
                        }
                    });
            },
        );
        if shown == crate::dockable::Shown::Closed {
            open = false;
        }
        if let Some(k) = delete {
            self.done.remove(k);
        }
        if let Some(k) = keep {
            self.keep(k, user, now());
        }
        if let Some(id) = unkeep {
            self.actions.push((
                format!("deleted annotation {id}"),
                ohl_session::annotations::delete(&id),
            ));
        }
        self.open = open;
    }

    /// Opens kept annotation `id` for editing (the Edit tool clicked it).
    pub fn edit(&mut self, id: &str) {
        if let Some(k) = self.kept.iter().find(|k| k.ann.id == id) {
            self.editing = Some((k.ann.clone(), k.ann.text.clone()));
            self.note_opened = true;
        }
    }

    /// The window of a kept measurement or note being edited: its text
    /// (a note's, a measurement's label before its value), Save, Delete,
    /// Cancel.
    fn edit_window(&mut self, ctx: &egui::Context) {
        let Some((ann, text)) = &mut self.editing else {
            return;
        };
        let (mut save, mut delete, mut cancel) = (false, false, false);
        let what = Kind::of_key(&ann.tool).map_or("Note", Kind::name);
        let value = self
            .kept
            .iter()
            .find(|k| k.ann.id == ann.id)
            .and_then(|k| k.now.as_ref().ok())
            .map(Measurement::label);
        egui::Window::new(format!("{what} {}", ann.id))
            .collapsible(false)
            .resizable(false)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .show(ctx, |ui| {
                crate::tool_ui::intro(
                    ui,
                    if ann.tool.is_empty() {
                        "This note, kept in the project: change its text, or delete it."
                    } else {
                        "This measurement, kept in the project: change its label, or delete it."
                    },
                    "Kept measurements and notes are shared with the others working on the \
                     project and deleted with what they are attached to. Save and Delete are \
                     each one change: Edit › Undo (⌘Z) takes it back.",
                    (
                        "user-guide/tools-general",
                        "edit-on-a-kept-measurement-or-a-note",
                    ),
                );
                if let Some(v) = &value {
                    ui.label(egui::RichText::new(v).strong().size(16.0));
                }
                ui.label(
                    egui::RichText::new(format!(
                        "by {}{}",
                        ann.author,
                        if ann.time.is_empty() {
                            String::new()
                        } else {
                            format!(", {}", ann.time)
                        }
                    ))
                    .small()
                    .weak(),
                );
                ui.horizontal(|ui| {
                    ui.label(if ann.tool.is_empty() { "Text" } else { "Label" });
                    let r = ui.text_edit_singleline(text);
                    save |= r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                });
                cancel |= ui.input(|i| i.key_pressed(egui::Key::Escape));
                ui.horizontal(|ui| {
                    save |= ui.button("Save").clicked();
                    delete |= ui
                        .button("Delete")
                        .on_hover_text("Delete it from the project (undo brings it back)")
                        .clicked();
                    cancel |= ui.button("Cancel").clicked();
                });
            });
        if save {
            let (mut ann, text) = self.editing.take().expect("editing");
            if !(ann.tool.is_empty() && text.trim().is_empty()) && ann.text != text.trim() {
                ann.text = text.trim().to_owned();
                self.actions
                    .push((format!("changed annotation {}", ann.id), ann.put()));
            }
        } else if delete {
            let (ann, _) = self.editing.take().expect("editing");
            self.actions.push((
                format!("deleted annotation {}", ann.id),
                ohl_session::annotations::delete(&ann.id),
            ));
        } else if cancel {
            self.editing = None;
        }
    }

    /// The window of a note being written: its text, Keep (Enter) or
    /// Cancel (Escape).
    fn note_window(&mut self, ctx: &egui::Context, user: &str, now: &dyn Fn() -> String) {
        let Some(n) = &mut self.note else {
            return;
        };
        let (mut keep, mut cancel) = (false, false);
        // In the middle of the screen, ready to type.
        egui::Window::new("Note")
            .collapsible(false)
            .resizable(false)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .show(ctx, |ui| {
                crate::tool_ui::intro_of(
                    ui,
                    &format!("A note on {}: type it, then Keep.", n.what),
                    "Kept in the project and shared with the others working on it; drawn \
                     where it is attached in the views; deleted with what it is attached \
                     to. The Edit tool on a note changes or deletes it.",
                    crate::tools::Tool::Note,
                );
                let r = ui.text_edit_singleline(&mut n.text);
                r.request_focus();
                keep |= r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                cancel |= ui.input(|i| i.key_pressed(egui::Key::Escape));
                match crate::tool_ui::buttons(
                    ui,
                    "Keep",
                    !n.text.trim().is_empty(),
                    Some("Type the note first"),
                    crate::tool_ui::Keys::Both,
                ) {
                    Some(crate::tool_ui::Pressed::Action) => keep = true,
                    Some(crate::tool_ui::Pressed::Cancel) => cancel = true,
                    None => {}
                }
            });
        if keep {
            self.keep_note(user, now());
            self.open = true;
        } else if cancel {
            self.note = None;
        }
    }
}

/// The kept measurements drawn: their annotation's id, the line's ends,
/// the label.
pub type KeptLines = Arc<Vec<(String, [f64; 3], [f64; 3], String)>>;

/// The kept notes drawn: their annotation's id, the point, the text.
pub type KeptNotes = Arc<Vec<(String, [f64; 3], String)>>;

/// The eye and the label distance of a 3D view: labels farther are not
/// written (`None`: the plan and the profile, every label).
pub type Near = Option<([f64; 3], f64)>;

/// What the views draw for the measuring tools.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Overlay {
    /// Measured lines and their labels.
    pub lines: Vec<([f64; 3], [f64; 3], String)>,
    /// The picks so far and the point under the cursor.
    pub points: Vec<[f64; 3]>,
    /// The point under the cursor and what it is.
    pub hover: Option<([f64; 3], String)>,
    /// The kept measurements' lines and labels (made when they change,
    /// shared by the views).
    pub kept: KeptLines,
    /// The kept notes: their point and text.
    pub notes: KeptNotes,
}

/// The kept measurements' and notes' colour.
const KEPT: egui::Color32 = egui::Color32::from_rgb(255, 190, 90);

/// The overlay's colour (apart from the checks' yellow).
const COLOUR: egui::Color32 = egui::Color32::from_rgb(90, 230, 255);

impl Overlay {
    /// Whether there is nothing to draw.
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
            && self.points.is_empty()
            && self.kept.is_empty()
            && self.notes.is_empty()
    }

    /// The kept measurement or note drawn under `pos` (screen, within 8
    /// pixels of its line or its point, or of a note's text where it is
    /// written: within `near`), by its annotation's id.
    pub fn hit(
        &self,
        screen: &dyn Fn([f64; 3]) -> Option<egui::Pos2>,
        pos: egui::Pos2,
        near: Near,
    ) -> Option<String> {
        let mut best: Option<(f32, String)> = None;
        let mut consider = |d: f32, id: &String| {
            if d <= 8.0 && best.as_ref().is_none_or(|b| d < b.0) {
                best = Some((d, id.clone()));
            }
        };
        for (id, a, b, _) in self.kept.iter() {
            if let (Some(p), Some(q)) = (screen(*a), screen(*b)) {
                let pq = q - p;
                let l2 = pq.length_sq();
                let u = if l2 > 0.0 {
                    ((pos - p).dot(pq) / l2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                consider((p + pq * u).distance(pos), id);
            }
        }
        for (id, at, _) in self.notes.iter() {
            if let Some(p) = screen(*at) {
                // The point, or its text up the leader.
                let d = if written(near, *at) {
                    let text = p + egui::vec2(30.0, -20.0);
                    p.distance(pos).min(text.distance(pos) - 12.0).max(0.0)
                } else {
                    p.distance(pos)
                };
                consider(d, id);
            }
        }
        best.map(|b| b.1)
    }

    /// Draws it with `painter`, points to the screen by `screen`; in 3D
    /// the kept ones' labels only within `near`. No label over another:
    /// what is being measured and the point under the cursor are written
    /// first, then the kept ones (in 3D the nearest first); a kept label
    /// that would overlap one written is left out, its line or point
    /// drawn (display only).
    pub fn paint(
        &self,
        painter: &egui::Painter,
        screen: &dyn Fn([f64; 3]) -> Option<egui::Pos2>,
        near: Near,
    ) {
        let mut placer = crate::annotations::Placer::default();
        let lines: Vec<(egui::Pos2, egui::Pos2, Option<Label>)> = self
            .lines
            .iter()
            .filter_map(|(a, b, label)| {
                let (p, q) = (screen(*a)?, screen(*b)?);
                let mid = p + (q - p) * 0.5;
                // (An angle's second arm: no label.)
                let l = (!label.is_empty()).then(|| {
                    let l = Label::new(
                        painter,
                        mid + egui::vec2(8.0, -8.0),
                        label,
                        egui::Color32::WHITE,
                    );
                    placer.force(l.rect());
                    l
                });
                Some((p, q, l))
            })
            .collect();
        // What the cursor is on, named before the click.
        let hover = self.hover.as_ref().and_then(|(at, what)| {
            let l = Label::new(painter, screen(*at)? + egui::vec2(10.0, 8.0), what, COLOUR);
            placer.force(l.rect());
            Some(l)
        });
        // The kept ones under what is being measured: lines (`Some` end)
        // and notes, by their label's distance from the eye.
        let from_eye = |at: [f64; 3]| near.map_or(0.0, |(eye, _)| dist(at, eye));
        let mut kept: Vec<(f64, Option<egui::Pos2>, egui::Pos2, &str)> = self
            .kept
            .iter()
            .filter_map(|(_, a, b, label)| {
                let (p, q) = (screen(*a)?, screen(*b)?);
                let mid = [0, 1, 2].map(|i| 0.5 * (a[i] + b[i]));
                Some((from_eye(mid), Some(p), q, label.as_str()))
            })
            .chain(self.notes.iter().filter_map(|(_, at, text)| {
                Some((from_eye(*at), None, screen(*at)?, text.as_str()))
            }))
            .collect();
        if near.is_some() {
            kept.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        }
        let range = near.map_or(f64::INFINITY, |(_, r)| r);
        for (d, from, p, text) in kept {
            let label = match from {
                Some(from) => {
                    for (w, c) in [(3.5, egui::Color32::from_black_alpha(160)), (1.5, KEPT)] {
                        painter.line_segment([from, p], egui::Stroke::new(w, c));
                    }
                    for x in [from, p] {
                        painter.circle_filled(x, 2.5, KEPT);
                    }
                    from + (p - from) * 0.5 + egui::vec2(8.0, -8.0)
                }
                // A note: a short leader up to its text.
                None => {
                    let to = p + egui::vec2(18.0, -22.0);
                    painter.line_segment([p, to], egui::Stroke::new(1.5, KEPT));
                    painter.circle_filled(p, 3.0, KEPT);
                    to + egui::vec2(2.0, 4.0)
                }
            };
            // (Off the view: not placed.)
            if d <= range && !text.is_empty() {
                let l = Label::new(painter, label, text, KEPT);
                if painter.clip_rect().intersects(l.rect()) && placer.reserve(l.rect()) {
                    l.paint(painter);
                }
            }
        }
        for (p, q, label) in lines {
            for (w, c) in [(4.5, egui::Color32::from_black_alpha(180)), (2.0, COLOUR)] {
                painter.line_segment([p, q], egui::Stroke::new(w, c));
            }
            if let Some(l) = label {
                l.paint(painter);
            }
        }
        for x in self.points.iter().filter_map(|p| screen(*p)) {
            painter.circle_stroke(x, 5.0, egui::Stroke::new(2.0, COLOUR));
            painter.circle_filled(x, 2.0, COLOUR);
        }
        if let Some(l) = hover {
            l.paint(painter);
        }
    }
}

/// The ticks hiding others' kept measurements and notes (the user's view
/// preference).
pub fn others_ticks(ui: &mut egui::Ui, display: &mut crate::annotations::SectionDisplay) {
    let mut m = !display.hide_others_measurements;
    let mut n = !display.hide_others_notes;
    ui.horizontal(|ui| {
        if ui
            .checkbox(&mut m, "Others' measurements")
            .on_hover_text("Measurements other users kept in the project")
            .changed()
        {
            display.hide_others_measurements = !m;
        }
        if ui
            .checkbox(&mut n, "Others' notes")
            .on_hover_text("Notes other users kept in the project")
            .changed()
        {
            display.hide_others_notes = !n;
        }
    });
}

/// Whether a kept one's label at `at` is written: within the label
/// distance of the eye in 3D, always in the plan and the profile.
fn written(near: Near, at: [f64; 3]) -> bool {
    near.is_none_or(|(eye, range)| dist(at, eye) <= range)
}

/// A label on its dark box, its bottom left at the point given.
struct Label {
    galley: Arc<egui::Galley>,
    at: egui::Pos2,
    colour: egui::Color32,
}

impl Label {
    fn new(painter: &egui::Painter, at: egui::Pos2, text: &str, colour: egui::Color32) -> Self {
        let galley =
            painter.layout_no_wrap(text.to_owned(), egui::FontId::proportional(13.0), colour);
        let at = egui::pos2(at.x, at.y - galley.size().y);
        Self { galley, at, colour }
    }

    /// Where it is written, with its box.
    fn rect(&self) -> egui::Rect {
        egui::Rect::from_min_size(self.at, self.galley.size()).expand(3.0)
    }

    fn paint(self, painter: &egui::Painter) {
        painter.rect_filled(self.rect(), 3.0, egui::Color32::from_black_alpha(170));
        painter.galley(self.at, self.galley, self.colour);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn free(at: [f64; 3]) -> Anchor {
        Anchor::Point {
            at,
            what: String::new(),
        }
    }

    fn point(at: [f64; 3]) -> Pick {
        Pick {
            at,
            what: "p".into(),
            wire: None,
            anchor: free(at),
        }
    }

    /// Distance: the slant, horizontal and vertical parts of a 3-4-12
    /// box diagonal (13 m), the bearing of a pick due east (90°).
    #[test]
    fn distance_components() {
        let m = crate::tests::synthetic();
        let r = measure(
            &m,
            &Centrelines::of(&m),
            Kind::Distance,
            &[point([0.0, 0.0, 0.0]), point([3.0, 4.0, 12.0])],
            "c",
        );
        assert!((r.rows[0].value - 13.0).abs() < 1e-12);
        assert!((r.rows[1].value - 5.0).abs() < 1e-12);
        assert!((r.rows[2].value - 12.0).abs() < 1e-12);
        let east = measure(
            &m,
            &Centrelines::of(&m),
            Kind::Distance,
            &[point([0.0, 0.0, 0.0]), point([10.0, 0.0, 0.0])],
            "c",
        );
        let bearing = east
            .rows
            .iter()
            .find(|r| r.name.starts_with("bearing"))
            .unwrap();
        assert!((bearing.value - 90.0).abs() < 1e-9);
        assert_eq!(east.label(), "10.00 m · az 90.0° · el +0.0°");
    }

    /// Two points: the bearing in plan (compass, from grid north,
    /// clockwise) and the elevation angle, as rows and beside the value —
    /// a pick 10 m south-west in plan and 10 m down: 225°, −45°; straight
    /// up: no bearing, +90°. Stations give them too.
    #[test]
    fn two_points_give_bearing_and_elevation() {
        let m = crate::tests::synthetic();
        let s = 10.0 / 2f64.sqrt();
        let r = measure(
            &m,
            &Centrelines::of(&m),
            Kind::Distance,
            &[point([0.0, 0.0, 0.0]), point([-s, -s, -10.0])],
            "c",
        );
        let (b, e) = r.angles.unwrap();
        assert!((b.unwrap() - 225.0).abs() < 1e-9);
        assert!((e + 45.0).abs() < 1e-9, "{e}");
        assert!(r.rows.iter().any(|x| x.name.starts_with("elevation angle")));
        assert_eq!(r.label(), "14.14 m · az 225.0° · el -45.0°");
        let up = measure(
            &m,
            &Centrelines::of(&m),
            Kind::Distance,
            &[point([0.0, 0.0, 0.0]), point([0.0, 0.0, 5.0])],
            "c",
        );
        assert_eq!(up.angles, Some((None, 90.0)));
        assert!(!up.rows.iter().any(|x| x.name.starts_with("bearing")));
        let st = measure(
            &m,
            &Centrelines::of(&m),
            Kind::Stations,
            &[point([0.0, 0.0, 0.0]), point([0.0, 10.0, 0.0])],
            "c",
        );
        assert_eq!(st.angles, Some((Some(0.0), 0.0)));
    }

    /// Angle: three points, the vertex second — a right angle in plan; a
    /// 30° slope against the horizontal; straight back: 180°. The panel
    /// state takes three picks, the third live before the click; the
    /// second arm drawn without a label.
    #[test]
    fn angle_between_three_points() {
        let m = crate::tests::synthetic();
        let lines = Centrelines::of(&m);
        let o = [100.0, 200.0, 10.0];
        let r = measure(
            &m,
            &lines,
            Kind::Angle,
            &[
                point([110.0, 200.0, 10.0]),
                point(o),
                point([100.0, 205.0, 10.0]),
            ],
            "c",
        );
        assert!((r.rows[0].value - 90.0).abs() < 1e-9);
        assert!((r.rows[1].value - 90.0).abs() < 1e-9);
        assert_eq!(r.label(), "90.00 °");
        let up = [
            100.0 + 30f64.to_radians().cos(),
            200.0,
            10.0 + 30f64.to_radians().sin(),
        ];
        let r = measure(
            &m,
            &lines,
            Kind::Angle,
            &[point([105.0, 200.0, 10.0]), point(o), point(up)],
            "c",
        );
        assert!((r.rows[0].value - 30.0).abs() < 1e-9, "{}", r.rows[0].value);
        assert!(r.rows[1].value.abs() < 1e-6, "in plan both arms run east");
        let r = measure(
            &m,
            &lines,
            Kind::Angle,
            &[
                point([90.0, 200.0, 10.0]),
                point(o),
                point([120.0, 200.0, 10.0]),
            ],
            "c",
        );
        assert!((r.rows[0].value - 180.0).abs() < 1e-9);
        let mut state = Measuring::default();
        for p in [[110.0, 200.0, 10.0], o] {
            state.click(&m, Kind::Angle, "c", point(p)).unwrap();
        }
        assert!(state.done.is_empty());
        state.hover(&m, Kind::Angle, "c", Some(point([100.0, 210.0, 10.0])));
        assert!(state.live.is_some(), "the angle before the third click");
        let overlay = state.overlay(Others {
            measurements: true,
            notes: true,
        });
        assert_eq!(overlay.lines.len(), 2);
        assert!(overlay.lines[1].2.is_empty());
        state
            .click(&m, Kind::Angle, "c", point([100.0, 210.0, 10.0]))
            .unwrap();
        assert!((state.done[0].rows[0].value - 90.0).abs() < 1e-9);
    }

    /// A wire measured to its surface: a single conductor of radius r,
    /// 10 m above a point: 10 − r; two subconductors 0.4 m apart side by
    /// side: the nearer one.
    #[test]
    fn wires_to_their_surface() {
        let m = crate::tests::synthetic();
        let wire = |axes: Vec<[f64; 3]>| Pick {
            at: [0.0, 0.0, 10.0],
            what: "wire".into(),
            wire: Some(OnWire {
                axes,
                radius: 0.015,
            }),
            anchor: free([0.0, 0.0, 10.0]),
        };
        let r = measure(
            &m,
            &Centrelines::of(&m),
            Kind::Distance,
            &[wire(vec![[0.0, 0.0, 10.0]]), point([0.0, 0.0, 0.0])],
            "c",
        );
        assert!(
            (r.rows[0].value - 9.985).abs() < 1e-12,
            "{}",
            r.rows[0].value
        );
        let r = measure(
            &m,
            &Centrelines::of(&m),
            Kind::Distance,
            &[
                wire(vec![[-0.2, 0.0, 10.0], [0.2, 0.0, 10.0]]),
                point([5.0, 0.0, 10.0]),
            ],
            "c",
        );
        assert!(
            (r.rows[0].value - (4.8 - 0.015)).abs() < 1e-12,
            "{}",
            r.rows[0].value
        );
    }

    /// Height above ground: the example line's ground under a structure
    /// is where its surface says; a point 20 m above it is 20 m up; the
    /// bottom of a wire's lowest subconductor counts.
    #[test]
    fn height_above_ground() {
        let m = crate::tests::synthetic();
        let s = &m.line.structures[0];
        let Some(g) = m.ground_at(s.position[0], s.position[1]) else {
            return;
        };
        let r = measure(
            &m,
            &Centrelines::of(&m),
            Kind::Height,
            &[point([s.position[0], s.position[1], g + 20.0])],
            "c",
        );
        assert!((r.rows[0].value - 20.0).abs() < 1e-9);
        let w = Pick {
            at: [s.position[0], s.position[1], g + 20.0],
            what: "wire".into(),
            wire: Some(OnWire {
                axes: vec![
                    [s.position[0], s.position[1], g + 20.2],
                    [s.position[0], s.position[1], g + 19.8],
                ],
                radius: 0.01,
            }),
            anchor: free(s.position),
        };
        let r = measure(&m, &Centrelines::of(&m), Kind::Height, &[w], "c");
        assert!(
            (r.rows[0].value - 19.79).abs() < 1e-9,
            "{}",
            r.rows[0].value
        );
    }

    /// Stations: two structures of the example line on its alignment: the
    /// difference along it is their stations' difference, and the panel
    /// state takes two picks before measuring.
    #[test]
    fn stations_along_the_route() {
        let m = crate::tests::synthetic();
        let (a, b) = (&m.line.structures[0], &m.line.structures[1]);
        let lines = Centrelines::of(&m);
        let (sa, sb) = (
            lines.station_of(a.position).unwrap(),
            lines.station_of(b.position).unwrap(),
        );
        let mut state = Measuring::default();
        state
            .click(&m, Kind::Stations, "c", point(a.position))
            .unwrap();
        assert!(state.done.is_empty());
        state.hover(&m, Kind::Stations, "c", Some(point(b.position)));
        assert!(state.live.is_some(), "the value before the click");
        state
            .click(&m, Kind::Stations, "c", point(b.position))
            .unwrap();
        let r = &state.done[0];
        if sa.name == sb.name {
            assert!((r.rows[0].value - (sb.along - sa.along)).abs() < 1e-9);
        }
        assert!(state.open && state.picks.is_empty() && state.live.is_none());
        assert!(r.text().contains('\t'));
    }

    /// Stations as shown (roadmap O35): with a start station and an
    /// equation between two structures, each one's station is the one
    /// shown; the difference along is the distance, and a note says that
    /// it is not the stations' difference.
    #[test]
    fn stations_are_shown_with_the_start_station_and_equations() {
        let mut m = crate::tests::synthetic();
        let (a, b) = (m.line.structures[0].position, m.line.structures[1].position);
        let plain = Centrelines::of(&m).station_of(a).unwrap();
        let k = m
            .line
            .alignments
            .iter()
            .position(|x| x.name == plain.name || x.id == plain.name)
            .unwrap();
        let mid = 0.5
            * (plain.along
                + Centrelines::of(&m)
                    .station_of(b)
                    .filter(|e| e.name == plain.name)
                    .unwrap()
                    .along);
        m.line.alignments[k].start_station = 10_000.0;
        m.line.alignments[k].station_equations = vec![ohl_line::StationEquation {
            back: 10_000.0 + mid,
            ahead: 10_000.0 + mid + 100.0,
        }];
        // (As every edit does: what is kept is of the line before.)
        m.line_version += 1;
        let lines = Centrelines::of(&m);
        let (sa, sb) = (lines.station_of(a).unwrap(), lines.station_of(b).unwrap());
        assert!((sa.station - (sa.along + 10_000.0)).abs() < 1e-9, "{sa:?}");
        assert!((sb.station - (sb.along + 10_100.0)).abs() < 1e-9, "{sb:?}");
        let r = measure(&m, &lines, Kind::Stations, &[point(a), point(b)], "c");
        assert!((r.rows[0].value - (sb.along - sa.along)).abs() < 1e-9);
        assert!(
            r.rows
                .iter()
                .any(|x| x.name.starts_with("first: station") && x.value == sa.station),
            "{:?}",
            r.rows
        );
        assert!(r.notes.iter().any(|n| n.contains("station equation")));
    }
}

/// The tools in the app: held, two clicks (a structure, a wire at
/// mid-span) make a distance in the Measurements panel; the height tool
/// on the same wire point gives a positive height; Escape gives a first
/// pick up; read-only is no obstacle.
#[cfg(test)]
mod app_tests {
    use eframe::egui;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    use crate::selection::{Selection, Use};
    use crate::tools::Tool;

    #[test]
    fn measuring_in_the_app() {
        let mut h = Harness::builder()
            .with_size(egui::vec2(1400.0, 900.0))
            .build_eframe(|_| crate::app::App::with_model(crate::tests::synthetic(), None));
        h.run();
        let (t1, section, mid) = {
            let r = h.state_mut().ready().unwrap();
            let s = r.model.line.sections[0].clone();
            let mid = r.model.shape(&s.id, r.case).unwrap().spans[0].mid_point;
            (r.model.line.structures[0].clone(), s.id, mid)
        };
        let click = |h: &mut Harness<'_, crate::app::App>, tool: Tool, u: Use| {
            let r = h.state_mut().ready().unwrap();
            r.hotbar.hold(tool);
            r.use_tool(u);
            h.run();
        };
        let span = Use {
            target: Selection::Span {
                section: section.clone(),
                span: 0,
            },
            at: None,
            on: Some(mid),
        };
        click(
            &mut h,
            Tool::MeasureDistance,
            Use {
                target: Selection::Structure(t1.id.clone()),
                at: None,
                on: None,
            },
        );
        assert!(h.state_mut().ready().unwrap().measuring.done.is_empty());
        click(&mut h, Tool::MeasureDistance, span.clone());
        {
            let r = h.state_mut().ready().unwrap();
            let m = &r.measuring.done[0];
            let d: f64 = (0..3)
                .map(|k| (mid[k] - t1.position[k]).powi(2))
                .sum::<f64>()
                .sqrt();
            // To the wire's surface: a little less than to its axis.
            assert!(
                m.rows[0].value < d && m.rows[0].value > d - 0.3,
                "{m:?} {d}"
            );
            assert!(r.measuring.open);
        }
        h.get_by_label("Copy all");
        click(&mut h, Tool::MeasureHeight, span);
        {
            let r = h.state_mut().ready().unwrap();
            let m = r.measuring.done.last().unwrap();
            if !m.rows.is_empty() {
                assert!(m.rows[0].value > 0.0, "{m:?}");
            }
        }
        // A first pick, then Escape: given up.
        click(
            &mut h,
            Tool::MeasureDistance,
            Use {
                target: Selection::Structure(t1.id),
                at: None,
                on: None,
            },
        );
        assert_eq!(h.state_mut().ready().unwrap().measuring.picks.len(), 1);
        h.key_press(egui::Key::Escape);
        h.run();
        assert!(h.state_mut().ready().unwrap().measuring.picks.is_empty());
    }
}

/// Phase 2 in the app: a distance kept goes into the project (computed
/// again from its anchors), a note is written with the Note tool, and
/// deleting the structure a measurement is attached to deletes it in the
/// same command — undo brings both back; others' are hidden on a tick.
#[cfg(test)]
mod keep_tests {
    use eframe::egui;
    use egui_kittest::Harness;

    use crate::selection::{Selection, Use};
    use crate::tools::Tool;

    /// A viewer writes notes (decided 2026-11-14): the Note tool works in
    /// a project they only view, the note is kept, ⌘Z takes it back; the
    /// line stays closed to them.
    #[test]
    fn a_viewer_keeps_a_note() {
        let mut model = crate::tests::synthetic_project("viewer-note");
        let e = std::mem::replace(&mut model.editing, Err(String::new())).unwrap();
        e.session
            .set_user(&e.user, "vic", ohl_session::Role::Viewer)
            .unwrap();
        model.editing = Err("user vic is a viewer of this project".into());
        model.viewer_session = Some(e.session);
        model.sources.user = Some("vic".into());
        let mut h = Harness::builder()
            .with_size(egui::vec2(1400.0, 900.0))
            .build_eframe(|_| crate::app::App::with_model(model, None));
        h.run();
        let kept = |h: &mut Harness<'_, crate::app::App>| {
            let r = h.state_mut().ready().unwrap();
            r.model.session().unwrap().annotations().len()
        };
        {
            let r = h.state_mut().ready().unwrap();
            assert!(r.model.can_edit().is_err());
            let t1 = r.model.line.structures[0].id.clone();
            r.hotbar.hold(Tool::Note);
            r.use_tool(Use {
                target: Selection::Structure(t1),
                at: None,
                on: None,
            });
            let note = r
                .measuring
                .note
                .as_mut()
                .expect("the note window, read-only too");
            note.text = "access road".into();
            let user = r.model.user_name();
            r.measuring.keep_note(&user, String::new());
        }
        h.run();
        assert_eq!(kept(&mut h), 1);
        {
            let r = h.state_mut().ready().unwrap();
            assert_eq!(r.model.session().unwrap().annotations()[0].author, "vic");
            r.perform(crate::edit::Action::Undo);
        }
        h.run();
        assert_eq!(kept(&mut h), 0);
        // The line: still read-only.
        let r = h.state_mut().ready().unwrap();
        let t1 = r.model.line.structures[0].id.clone();
        assert!(!r.perform(crate::edit::Action::Delete {
            kind: ohl_session::Kind::Structure,
            id: t1,
            confirm: true,
        }));
    }

    #[test]
    fn kept_measurements_and_notes() {
        let mut h = Harness::builder()
            .with_size(egui::vec2(1400.0, 900.0))
            .build_eframe(|_| {
                crate::app::App::with_model(crate::tests::synthetic_project("keep"), None)
            });
        h.run();
        let (t1, t2, mid) = {
            let r = h.state_mut().ready().unwrap();
            let s = &r.model.line.sections[0];
            let mid = r.model.shape(&s.id, r.case).unwrap().spans[0].mid_point;
            let st = &r.model.line.structures;
            (st[0].id.clone(), st[st.len() - 1].id.clone(), mid)
        };
        let structure = |id: &str| Use {
            target: Selection::Structure(id.to_owned()),
            at: None,
            on: None,
        };
        let click = |h: &mut Harness<'_, crate::app::App>, tool: Tool, u: Use| {
            let r = h.state_mut().ready().unwrap();
            r.hotbar.hold(tool);
            r.use_tool(u);
            h.run();
        };
        click(&mut h, Tool::MeasureDistance, structure(&t1));
        click(
            &mut h,
            Tool::MeasureDistance,
            Use {
                target: Selection::None,
                at: Some(mid),
                on: None,
            },
        );
        {
            let r = h.state_mut().ready().unwrap();
            let user = r.model.user_name();
            r.measuring.keep(0, &user, String::new());
        }
        h.run();
        click(&mut h, Tool::Note, structure(&t2));
        {
            let r = h.state_mut().ready().unwrap();
            r.measuring.note.as_mut().unwrap().text = "access road".into();
            let user = r.model.user_name();
            r.measuring.keep_note(&user, String::new());
        }
        h.run();
        let kept = |h: &mut Harness<'_, crate::app::App>| {
            let r = h.state_mut().ready().unwrap();
            r.model.session().unwrap().annotations().len()
        };
        assert_eq!(kept(&mut h), 2);
        {
            let r = h.state_mut().ready().unwrap();
            assert!(r.measuring.kept.iter().all(|k| k.mine));
            let m = r.measuring.kept[0].now.as_ref().unwrap();
            assert!(m.rows[0].value > 0.0);
            // Others' hidden: one's own still drawn.
            let o = r.measuring.overlay(super::Others {
                measurements: false,
                notes: false,
            });
            assert_eq!((o.kept.len(), o.notes.len()), (1, 1));
        }
        // The Edit tool on the kept measurement (the views give its id):
        // its window; a label saved changes it in the project.
        let id = {
            let r = h.state_mut().ready().unwrap();
            let id = r.measuring.kept[0].ann.id.clone();
            r.clicked_annotation = Some(id.clone());
            r.hotbar.hold(Tool::Edit);
            r.use_tool(structure(&t2));
            let (_, text) = r.measuring.editing.as_mut().expect("its window");
            *text = "to the road".into();
            id
        };
        h.run();
        {
            // Save: as Enter or the button does.
            let r = h.state_mut().ready().unwrap();
            let (mut ann, text) = r.measuring.editing.take().unwrap();
            ann.text = text;
            r.measuring.actions.push(("changed".into(), ann.put()));
        }
        h.run();
        {
            let r = h.state_mut().ready().unwrap();
            let ann = r
                .model
                .session()
                .unwrap()
                .annotations()
                .into_iter()
                .find(|a| a.id == id)
                .unwrap();
            assert_eq!(ann.text, "to the road");
        }
        // T1 deleted: its measurement goes with it, the note stays.
        {
            let r = h.state_mut().ready().unwrap();
            r.perform(crate::edit::Action::Command {
                what: "delete".into(),
                command: ohl_session::Command::DeleteStructure {
                    id: t1.clone(),
                    confirm: true,
                },
            });
        }
        h.run();
        assert_eq!(kept(&mut h), 1);
        h.state_mut().ready().unwrap().model.undo().unwrap();
        h.run();
        assert_eq!(kept(&mut h), 2);
        // Follow and snap: the first click picks the object (selected);
        // with a measurement found, the next click keeps it.
        let span = Selection::Span {
            section: h.state_mut().ready().unwrap().model.line.sections[0]
                .id
                .clone(),
            span: 0,
        };
        click(
            &mut h,
            Tool::Follow,
            Use {
                target: span.clone(),
                at: None,
                on: Some(mid),
            },
        );
        {
            let r = h.state_mut().ready().unwrap();
            assert_eq!(r.selection, span);
            assert!(r.measuring.follow.subject.is_some());
            let lines = super::Centrelines::of(&r.model);
            let wire = super::resolve(
                &r.model,
                r.case,
                &Use {
                    target: span.clone(),
                    at: None,
                    on: Some(mid),
                },
            )
            .unwrap();
            let ground = super::Pick {
                at: [mid[0], mid[1], mid[2] - 12.0],
                what: "LiDAR point".into(),
                wire: None,
                anchor: ohl_session::annotations::Anchor::Lidar {
                    at: [mid[0], mid[1], mid[2] - 12.0],
                    class: 5,
                },
            };
            r.measuring.follow.live = Some(super::measure(
                &r.model,
                &lines,
                super::Kind::Distance,
                &[wire, ground],
                "c",
            ));
            r.use_tool(Use {
                target: Selection::None,
                at: None,
                on: None,
            });
        }
        h.run();
        assert_eq!(kept(&mut h), 3);
    }

    /// Many kept annotations, most of them another user's: how long they
    /// take to be computed again (others' shown and hidden), to be made
    /// into the views' overlay and to be drawn. A benchmark: run with
    /// `--ignored --nocapture`.
    #[test]
    #[ignore = "benchmark: run with --ignored --nocapture"]
    fn kept_annotations_benchmark() {
        use std::time::Instant;
        let mut h = Harness::builder()
            .with_size(egui::vec2(1400.0, 900.0))
            .build_eframe(|_| {
                crate::app::App::with_model(crate::tests::synthetic_project("keep-bench"), None)
            });
        h.run();
        let n = {
            let r = h.state_mut().ready().unwrap();
            let user = r.model.user_name();
            let sections: Vec<(String, usize)> = r
                .model
                .line
                .sections
                .iter()
                .filter_map(|s| Some((s.id.clone(), r.model.shape(&s.id, r.case)?.spans.len())))
                .collect();
            let structure = r.model.line.structures[0].id.clone();
            let mut k = 0;
            for (section, spans) in &sections {
                for span in 0..*spans {
                    for f in (0..10).map(|i| 0.05 + 0.1 * f64::from(i)) {
                        k += 1;
                        // Every fourth one the user's own.
                        let author = if k % 4 == 0 {
                            user.clone()
                        } else {
                            "other".into()
                        };
                        let wire = ohl_session::annotations::Anchor::Wire {
                            section: section.clone(),
                            span,
                            fraction: f,
                        };
                        for (kind, tool, anchors, text) in [
                            (
                                ohl_session::annotations::AnnotationKind::Dimension,
                                "clearance",
                                vec![wire.clone()],
                                String::new(),
                            ),
                            (
                                ohl_session::annotations::AnnotationKind::Dimension,
                                "distance",
                                vec![
                                    wire.clone(),
                                    ohl_session::annotations::Anchor::Structure {
                                        structure: structure.clone(),
                                    },
                                ],
                                String::new(),
                            ),
                            (
                                ohl_session::annotations::AnnotationKind::Note,
                                "",
                                vec![wire.clone()],
                                format!("note {k}"),
                            ),
                        ] {
                            let ann = ohl_session::annotations::Annotation {
                                id: format!("{author}-{}{k}", tool.len()),
                                kind,
                                tool: tool.into(),
                                anchors,
                                text,
                                author: author.clone(),
                                time: String::new(),
                                last: None,
                                size: None,
                            };
                            r.measuring.actions.push(("bench".into(), ann.put()));
                        }
                    }
                }
            }
            3 * k
        };
        h.run();
        let r = h.state_mut().ready().unwrap();
        assert_eq!(r.model.session().unwrap().annotations().len(), n);
        let time = |f: &mut dyn FnMut()| {
            let t = Instant::now();
            for _ in 0..5 {
                f();
            }
            t.elapsed() / 5
        };
        let shown = super::Others {
            measurements: true,
            notes: true,
        };
        let hidden = super::Others {
            measurements: false,
            notes: false,
        };
        let refresh = |r: &mut crate::app::Ready, others: super::Others| {
            r.measuring.kept_key = None;
            r.measuring.refresh_kept(&r.model, r.case, others);
        };
        let refresh_shown = time(&mut || refresh(r, shown));
        let refresh_hidden = time(&mut || refresh(r, hidden));
        refresh(r, shown);
        let overlay = time(&mut || {
            // Once for each of the three views, as a frame does.
            for _ in 0..3 {
                std::hint::black_box(r.measuring.overlay(shown));
            }
        });
        let o = r.measuring.overlay(shown);
        // Drawn in 3D seen from above the line's middle, 300 m up and
        // 2 km up: every label (no label distance) or those near.
        let ctx = egui::Context::default();
        let mid = {
            let st = &r.model.line.structures;
            st[st.len() / 2].position
        };
        let paint = |o: &super::Overlay, height: f64| {
            let screen = |p: [f64; 3]| {
                let s = 600.0 / height;
                Some(egui::pos2(
                    (700.0 + (p[0] - mid[0]) * s) as f32,
                    (450.0 - (p[1] - mid[1]) * s) as f32,
                ))
            };
            let mut shapes = 0;
            let t = Instant::now();
            for _ in 0..5 {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1400.0, 900.0),
                    )),
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| {
                    let painter = ui.painter();
                    let eye = [mid[0], mid[1], mid[2] + height];
                    o.paint(painter, &screen, Some((eye, 1500.0)));
                });
                shapes = out.shapes.len();
                out.textures_delta.clear();
            }
            (t.elapsed() / 5, shapes)
        };
        // (The empty one first: the labels' layouts are kept from the
        // frame before.)
        let (empty, _) = paint(&super::Overlay::default(), 300.0);
        paint(&o, 300.0);
        let (near, near_shapes) = paint(&o, 300.0);
        let (far, far_shapes) = paint(&o, 2000.0);
        println!(
            "{n} kept annotations ({} drawn): computed again {refresh_shown:.1?} (others' \
             hidden: {refresh_hidden:.1?}); overlay for three views {overlay:.1?}; drawn \
             from 300 m {near:.1?} ({near_shapes} shapes), from 2 km {far:.1?} ({far_shapes} \
             shapes; an empty frame {empty:.1?})",
            o.kept.len() + o.notes.len()
        );
    }
}

/// Phase 3's wire tools on the example line: wire to wire is the closest
/// approach of the two spans (to the surfaces: less than between the
/// axes), the clearance's shortest distance is no more than its vertical
/// one, a wire to a structure is measured to its lines.
#[cfg(test)]
mod wire_tests {
    use super::*;

    fn wire(m: &Model, section: usize, f: f64) -> Pick {
        let s = &m.line.sections[section];
        pick_of(
            m,
            0,
            &Anchor::Wire {
                section: s.id.clone(),
                span: 0,
                fraction: f,
            },
        )
        .unwrap()
    }

    /// A click on a wire or a jumper at a clamp whose jumper's load is only
    /// estimated says so, with every tool; the span beyond and the pointer
    /// moving do not.
    #[test]
    fn a_measurement_says_the_clamps_with_an_estimated_jumper() {
        let m = crate::tests::synthetic();
        let case = m.cases[0].case.name.clone();
        let on = |section: &str, span: usize| {
            let anchor = Anchor::Wire {
                section: section.into(),
                span,
                fraction: 0.4,
            };
            pick_of(&m, 0, &anchor).unwrap()
        };
        let jumper = Anchor::Jumper {
            jumper: "J-T3-branch".into(),
            fraction: 0.5,
        };
        let jumper = pick_of(&m, 0, &jumper).unwrap();
        let mut w = Measuring::default();
        let mut said = |kind: Kind, picks: &[&Pick]| {
            for p in picks {
                w.hover(&m, kind, &case, Some((*p).clone()));
                let live = w.live.iter().flat_map(|l| &l.notes);
                assert!(!live.clone().any(|n| n.contains("estimated")), "{kind:?}");
                w.click(&m, kind, &case, (*p).clone()).unwrap();
            }
            let notes = &w.done.last().unwrap().notes;
            let of = |n: &&String| {
                n.starts_with("NOT ON THE SAFE SIDE for what is measured") && n.contains("T3 set")
            };
            notes.iter().filter(of).count()
        };
        // (S3 leaves T3, where the jumper hangs, by T6 to T7.)
        let (near, beyond) = (on("S3", 0), on("S3", 1));
        for kind in [Kind::Height, Kind::Clearance] {
            assert_eq!(said(kind, &[&near]), 1, "{kind:?}");
            assert_eq!(said(kind, &[&jumper]), 1, "{kind:?}");
            assert_eq!(said(kind, &[&beyond]), 0, "{kind:?}");
        }
        for kind in [Kind::Distance, Kind::WireToWire, Kind::Stations] {
            assert_eq!(said(kind, &[&beyond, &jumper]), 1, "{kind:?}");
        }
        assert_eq!(said(Kind::Angle, &[&beyond, &near, &beyond]), 1);
    }

    #[test]
    fn wire_tools() {
        let m = crate::tests::synthetic();
        let lines = Centrelines::of(&m);
        let case = m.cases[0].case.name.clone();
        let (a, b) = (wire(&m, 0, 0.5), wire(&m, 1, 0.5));
        let r = measure(&m, &lines, Kind::WireToWire, &[a.clone(), b.clone()], &case);
        let (d, axes) = (r.rows[0].value, r.rows[1].value);
        assert!(d > 0.0 && d < axes, "{r:?}");
        // No closer than the brute force on the axes.
        let la = wire_line(&m, 0, &a.anchor).unwrap();
        let lb = wire_line(&m, 0, &b.anchor).unwrap();
        let brute = la
            .iter()
            .flat_map(|p| lb.iter().map(move |q| dist(*p, *q)))
            .fold(f64::INFINITY, f64::min);
        assert!(axes <= brute + 1e-9, "{axes} {brute}");
        // Clearance: shortest no more than vertical.
        let c = measure(&m, &lines, Kind::Clearance, std::slice::from_ref(&a), &case);
        let get = |name: &str| c.rows.iter().find(|r| r.name == name).map(|r| r.value);
        if let (Some(s), Some(v)) = (
            get("shortest to the ground here"),
            get("vertical clearance here"),
        ) {
            assert!(s <= v + 1e-9 && s > 0.0, "{c:?}");
        }
        assert!(get("smallest vertical along the span").is_some(), "{c:?}");
        // A wire to a structure.
        let t = pick_of(
            &m,
            0,
            &Anchor::Structure {
                structure: m.line.structures[2].id.clone(),
            },
        )
        .unwrap();
        let o = measure(&m, &lines, Kind::WireToObject, &[a.clone(), t], &case);
        assert!(
            o.rows[0].value.is_finite() && o.rows[0].value >= 0.0,
            "{o:?}"
        );
        // To a structure: to its centre lines, said in the row and the
        // notes (decided 2026-12-06); wire to wire: its note.
        assert_eq!(o.rows[0].name, "shortest distance to the centre lines");
        assert!(o.notes.iter().any(|n| n == CENTRE_LINES_NOTE), "{o:?}");
        assert!(r.notes.iter().any(|n| n == WIRE_TO_WIRE_NOTE), "{r:?}");
        assert!(!o.notes.iter().any(|n| n == WIRE_TO_WIRE_NOTE));
        // A point of a structure's lines (Follow and snap): the note.
        let on = pick_of(
            &m,
            0,
            &Anchor::OnStructure {
                structure: m.line.structures[2].id.clone(),
                offset: [0.0, 0.0, 10.0],
            },
        )
        .unwrap();
        let d = measure(&m, &lines, Kind::Distance, &[a, on], &case);
        assert!(d.notes.iter().any(|n| n == CENTRE_LINES_NOTE), "{d:?}");
        // Not a wire first: refused, said why.
        let mut st = Measuring::default();
        let free = Pick {
            at: [0.0, 0.0, 0.0],
            what: "point".into(),
            wire: None,
            anchor: Anchor::Point {
                at: [0.0, 0.0, 0.0],
                what: String::new(),
            },
        };
        assert!(st.click(&m, Kind::WireToWire, &case, free).is_err());
    }

    /// Clearance along the span (decided 2026-12-06): a four-wire bundle
    /// of 0.4 m spacing (INVENTED on the example line) — the values along
    /// the span take the lowest subconductor between the solved points
    /// too: below the old way (each solved point's axis less the radius)
    /// by at least the bundle's half height less a millimetre, never above
    /// the values at a point clicked, the shortest never above the
    /// vertical; a single wire: never above the old way.
    #[test]
    fn clearance_along_the_span_takes_every_subconductor() {
        let mut m = crate::tests::synthetic();
        let lines = Centrelines::of(&m);
        let case = m.cases[0].case.name.clone();
        let ground = m.ground_for_checks().unwrap();
        // The old way: the axis at the solved points less the radius.
        let old = |m: &Model| {
            let w = span_wire(m, 0, &wire(m, 0, 0.5).anchor).unwrap();
            w.points
                .iter()
                .filter_map(|p| ground.height(p[0], p[1]).map(|g| p[2] - g))
                .fold(f64::INFINITY, f64::min)
                - w.surface_radius
        };
        let get = |c: &Measurement, name: &str| {
            c.rows
                .iter()
                .find(|r| r.name == name)
                .map(|r| r.value)
                .unwrap()
        };
        let single = measure(&m, &lines, Kind::Clearance, &[wire(&m, 0, 0.5)], &case);
        let v1 = get(&single, "smallest vertical along the span");
        assert!(v1 <= old(&m) + 1e-9, "{v1} {}", old(&m));
        m.line.sections[0].bundle = 4;
        m.line.sections[0].bundle_spacing = Some(0.4);
        let low = m.line.sections[0]
            .bundle_offsets()
            .iter()
            .map(|o| o[1])
            .fold(0.0, f64::min);
        assert!(low < -0.19, "{low}");
        let c = measure(&m, &lines, Kind::Clearance, &[wire(&m, 0, 0.5)], &case);
        let (v, s) = (
            get(&c, "smallest vertical along the span"),
            get(&c, "smallest shortest along the span"),
        );
        assert!(v <= old(&m) + low + 1e-3, "{v} {} {low}", old(&m));
        assert!(s <= v + 1e-9, "{s} {v}");
        for f in [0.1, 0.3, 0.5, 0.7, 0.9] {
            let here = measure_with(&m, &lines, Kind::Clearance, &[wire(&m, 0, f)], &case, false);
            let at = get(&here, "shortest to the ground here");
            assert!(s <= at + 1e-6, "{f}: {s} {at}");
        }
        assert!(
            c.notes
                .iter()
                .any(|n| n.starts_with("along the span: as the vertical and radial")),
            "{c:?}"
        );
    }

    /// The values here as the clearance checks take the wire (decided
    /// 2026-12-07): its radius as solved (the example line's glaze ice
    /// case: 12.7 mm of ice), less the most it lies off its solved points,
    /// on the checks' ground — not the ground shown. Lower than the old
    /// way (the bare radius, the ground shown) by exactly the ice, the
    /// sloping piece's share and the polyline's bound; never below the
    /// smallest along the span (the boundary: along ≤ here); a ground for
    /// the checks 1 m above the one shown lowers them by 1 m and is named.
    #[test]
    fn clearance_here_as_the_checks() {
        let mut m = crate::tests::synthetic();
        let lines = Centrelines::of(&m);
        let get = |c: &Measurement, name: &str| {
            c.rows
                .iter()
                .find(|r| r.name == name)
                .map(|r| r.value)
                .unwrap_or_else(|| panic!("{name}: {c:?}"))
        };
        let shown = m.ground.clone().unwrap();
        for case_name in ["everyday", "glaze ice"] {
            let k = m
                .cases
                .iter()
                .position(|c| c.case.name == case_name)
                .unwrap();
            // The case shown: the wires drawn (and picked) are its.
            m.shown_cases = vec![k];
            m.ensure_solved(k);
            let mut smallest_change = f64::INFINITY;
            for section in 0..2 {
                let anchor = |f: f64| Anchor::Wire {
                    section: m.line.sections[section].id.clone(),
                    span: 0,
                    fraction: f,
                };
                let all = measure(
                    &m,
                    &lines,
                    Kind::Clearance,
                    &[pick_of(&m, k, &anchor(0.5)).unwrap()],
                    case_name,
                );
                let w = span_wire(&m, k, &anchor(0.5)).unwrap();
                for f in [0.05, 0.25, 0.5, 0.75, 0.95] {
                    let p = pick_of(&m, k, &anchor(f)).unwrap();
                    let bare = p.wire.as_ref().unwrap().radius;
                    if case_name == "glaze ice" {
                        assert!(
                            w.surface_radius > bare + 0.0127 - 1e-9,
                            "{} {bare}",
                            w.surface_radius
                        );
                    } else {
                        assert!((w.surface_radius - bare).abs() < 1e-9);
                    }
                    let c = measure_with(
                        &m,
                        &lines,
                        Kind::Clearance,
                        std::slice::from_ref(&p),
                        case_name,
                        false,
                    );
                    let (v, s) = (
                        get(&c, "vertical clearance here"),
                        get(&c, "shortest to the ground here"),
                    );
                    // The old way: the bare radius on the ground shown.
                    let low = p.wire.as_ref().unwrap().axes[0];
                    let old = low[2] - bare - shown.height(low[0], low[1]).unwrap();
                    let change = old - v;
                    assert!(
                        change >= w.surface_radius - bare + w.polyline_error - 1e-9,
                        "{case_name} {f}: {old} {v}"
                    );
                    smallest_change = smallest_change.min(change);
                    // The boundary: the smallest along the span is never
                    // above the values here.
                    assert!(
                        get(&all, "smallest vertical along the span") <= v + 1e-9,
                        "{f}"
                    );
                    assert!(
                        get(&all, "smallest shortest along the span") <= s + 1e-9,
                        "{f}"
                    );
                    assert!(s <= v + 1e-9);
                }
            }
            eprintln!(
                "{case_name}: here lower by at least {:.1} mm",
                smallest_change * 1e3
            );
        }
        // A ground for the checks 1 m above the one shown: 1 m less, named.
        let (points, triangles) = shown.mesh();
        let raised = ohl_terrain::Terrain::from_mesh(
            points.iter().map(|p| [p[0], p[1], p[2] + 1.0]).collect(),
            triangles
                .iter()
                .map(|t| [t[0] as u32, t[1] as u32, t[2] as u32])
                .collect(),
        )
        .unwrap();
        m.shown_cases = vec![0];
        let case = m.cases[0].case.name.clone();
        let p = pick_of(
            &m,
            0,
            &Anchor::Wire {
                section: m.line.sections[0].id.clone(),
                span: 0,
                fraction: 0.5,
            },
        )
        .unwrap();
        let before = measure(&m, &lines, Kind::Clearance, std::slice::from_ref(&p), &case);
        let height = measure(&m, &lines, Kind::Height, std::slice::from_ref(&p), &case);
        assert_ne!(m.surface_settings.active.as_deref(), Some("raised"));
        m.check_surface = Some("raised".into());
        m.check_ground = Some(Arc::new(raised));
        let after = measure(&m, &lines, Kind::Clearance, std::slice::from_ref(&p), &case);
        let height_after = measure(&m, &lines, Kind::Height, &[p], &case);
        for (b, a, name) in [
            (&before, &after, "vertical clearance here"),
            (&before, &after, "smallest vertical along the span"),
            (&height, &height_after, "height above ground"),
        ] {
            assert!((get(b, name) - get(a, name) - 1.0).abs() < 1e-6, "{name}");
        }
        assert!(
            get(&after, "shortest to the ground here")
                < get(&before, "shortest to the ground here") - 0.5
        );
        for n in [&after.notes, &height_after.notes] {
            assert!(
                n.iter()
                    .any(|n| n.starts_with("Ground: terrain surface \"raised\"")),
                "{n:?}"
            );
        }
    }
}

#[cfg(test)]
mod hit_tests {
    use super::*;

    /// A kept measurement is hit within 8 pixels of its line, a note at
    /// its point; elsewhere nothing.
    #[test]
    fn kept_ones_are_hit_on_screen() {
        let o = Overlay {
            kept: Arc::new(vec![(
                "m1".into(),
                [0.0, 0.0, 0.0],
                [100.0, 0.0, 0.0],
                "1 m".into(),
            )]),
            notes: Arc::new(vec![("n1".into(), [50.0, 50.0, 0.0], "road".into())]),
            ..Overlay::default()
        };
        let screen = |p: [f64; 3]| Some(egui::pos2(p[0] as f32, p[1] as f32));
        assert_eq!(
            o.hit(&screen, egui::pos2(40.0, 5.0), None).as_deref(),
            Some("m1")
        );
        assert_eq!(
            o.hit(&screen, egui::pos2(51.0, 49.0), None).as_deref(),
            Some("n1")
        );
        assert_eq!(o.hit(&screen, egui::pos2(40.0, 30.0), None), None);
        // The note's text (up its leader) where it is written; beyond the
        // label distance only its point, the line at any distance.
        let text = egui::pos2(80.0, 30.0);
        assert_eq!(o.hit(&screen, text, None).as_deref(), Some("n1"));
        let far = Some(([1e4, 0.0, 0.0], 1500.0));
        assert_eq!(o.hit(&screen, text, far), None);
        assert_eq!(
            o.hit(&screen, egui::pos2(51.0, 49.0), far).as_deref(),
            Some("n1")
        );
        assert_eq!(
            o.hit(&screen, egui::pos2(40.0, 5.0), far).as_deref(),
            Some("m1")
        );
    }
}
