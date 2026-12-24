// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Routes, alignments, alignment points, stationing, offsets and line
//! angles.
//!
//! A line is laid out in three steps: a [`Route`] (a path of the line),
//! its [`Alignment`]s (each on exactly one route, in their order along
//! it), and the [`AlignmentPoint`]s (PIs) of each alignment, in order. A
//! point is an object of its own: it may be on no alignment yet (placed,
//! then picked one after another to make an alignment), on one, or on
//! several, with its own place in each; where alignments of different
//! routes meet they share the point, so the point (and a structure tied
//! to it) is on all their routes.
//!
//! Everything else is put on routes from the alignments
//! ([`Line::structure_routes`]): a structure tied to an alignment point,
//! or within [`NEAR_ALIGNMENT`] of an alignment, is on it (and on its
//! route); a structure away from every alignment gives its routes itself
//! ([`crate::Structure::routes`]). Sections, jumpers and what hangs on a
//! structure follow their structures.
//!
//! Stations and offsets are horizontal: a structure's position is
//! projected onto its alignment (the closest segment); the offset is
//! positive to the right looking ahead. [`Line::alignment_views`] gives
//! each alignment with its structures in station order.
//!
//! Older files are read into this form by [`Line::upgrade_routes`]:
//! version 2 and before held routes that were their own alignment
//! (listing their structures, or following them, without points) and the
//! line's own alignment; version 3 held alignments on one or more routes
//! with their points inside them.

use serde::{Deserialize, Serialize};

use crate::{Line, LineError, Point};

/// A structure within this plan distance of an alignment (beside it, not
/// beyond its ends) is on it, m.
pub const NEAR_ALIGNMENT: f64 = 5.0;

/// Points of older alignments this close in plan are one point, m.
const SAME_POINT: f64 = 1e-3;

/// An alignment point (PI): an object of its own, on any number of
/// alignments (each gives it its place in its own order).
///
/// A point tied to a structure must lie under it (in plan, within 1 mm)
/// and follows it when it moves.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlignmentPoint {
    /// Unique id, e.g. `"P12"`.
    pub id: String,
    /// Position.
    pub position: Point,
    /// Structure it is tied to (it follows the structure when it moves).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structure: Option<String>,
    /// What it is, in words (free text).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
}

impl AlignmentPoint {
    /// A free point `id` at `position`.
    pub fn free(id: &str, position: Point) -> Self {
        Self {
            id: id.to_owned(),
            position,
            structure: None,
            description: String::new(),
        }
    }
}

/// A point of an older file (version 3 and before), inside its alignment
/// or route, without an id: `[x, y, z]`, or `{"position": [x, y, z],
/// "structure": "T12", "routes": [...], "description": ...}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "OldPointRepr", into = "OldPointRepr")]
pub struct OldPoint {
    /// Position.
    pub position: Point,
    /// Structure it was tied to.
    pub structure: Option<String>,
    /// What it is, in words.
    pub description: String,
    /// Its own routes (version 3; given to a structure tied to it).
    pub routes: Option<Vec<String>>,
}

impl OldPoint {
    /// A free point.
    pub fn free(position: Point) -> Self {
        Self {
            position,
            structure: None,
            description: String::new(),
            routes: None,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum OldPointRepr {
    Free(Point),
    Tied {
        position: Point,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        structure: Option<String>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        description: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        routes: Option<Vec<String>>,
    },
}

impl From<OldPointRepr> for OldPoint {
    fn from(r: OldPointRepr) -> Self {
        match r {
            OldPointRepr::Free(position) => Self::free(position),
            OldPointRepr::Tied {
                position,
                structure,
                description,
                routes,
            } => Self {
                position,
                structure,
                description,
                routes,
            },
        }
    }
}

impl From<OldPoint> for OldPointRepr {
    fn from(a: OldPoint) -> Self {
        if a.structure.is_none() && a.description.is_empty() && a.routes.is_none() {
            return Self::Free(a.position);
        }
        Self::Tied {
            position: a.position,
            structure: a.structure,
            description: a.description,
            routes: a.routes,
        }
    }
}

/// Positions of alignment points.
pub fn positions(alignment: &[AlignmentPoint]) -> Vec<Point> {
    alignment.iter().map(|a| a.position).collect()
}

/// A route: a path of the line, made of the alignments that belong to it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    /// Unique id, e.g. `"route 1"`, `"north"`.
    pub id: String,
    /// Display name.
    #[serde(default)]
    pub name: String,
    /// What it is, in words (free text).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Files of version 2: the route was its own alignment (these points)…
    #[serde(default, rename = "alignment", skip_serializing)]
    pub legacy_alignment: Vec<OldPoint>,
    /// …with its structures in order ([`Line::upgrade_routes`]).
    #[serde(default, rename = "structures", skip_serializing)]
    pub legacy_structures: Option<Vec<String>>,
    /// Values of columns added by plugins, by `plugin.column`
    /// ([`crate::Fields`]).
    #[serde(default, skip_serializing_if = "crate::Fields::is_empty")]
    pub fields: crate::Fields,
    /// Its own parameters (line file version 28; roadmap O17, the one
    /// country-wide model's C3): the criteria its sections are solved and
    /// checked under ([`crate::parameters`]). None: the line's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameters: Option<crate::parameters::Parameters>,
}

impl Route {
    /// A route `id` named `name`.
    pub fn new(id: &str, name: &str) -> Self {
        Self {
            id: id.to_owned(),
            name: name.to_owned(),
            description: String::new(),
            legacy_alignment: Vec::new(),
            legacy_structures: None,
            fields: crate::Fields::new(),
            parameters: None,
        }
    }

    /// Read from a file of version 2 (not upgraded yet).
    pub fn is_legacy(&self) -> bool {
        self.legacy_structures.is_some() || !self.legacy_alignment.is_empty()
    }
}

/// An alignment: a polyline through alignment points, on one route.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "AlignmentRepr")]
pub struct Alignment {
    /// Unique id, e.g. `"alignment 2"`.
    pub id: String,
    /// Display name.
    #[serde(default)]
    pub name: String,
    /// What it is, in words (free text).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// The route it belongs to.
    pub route: String,
    /// The ids of its points, in order (a profile needs two; none while
    /// it is being laid out).
    pub points: Vec<String>,
    /// The station of its first point, m (roadmap O35; line file version
    /// 25 when given): every station shown and typed along it is the
    /// distance from its first point plus this ([`crate::Stationing`]).
    /// Default 0.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub start_station: f64,
    /// Its station equations, in order along it (roadmap O35; line file
    /// version 25 when given): breaks in the stationing shown
    /// ([`crate::StationEquation`]). Empty: none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub station_equations: Vec<crate::StationEquation>,
    /// Read from a file of version 3 (not upgraded yet): its routes and
    /// its own points ([`Line::upgrade_routes`]).
    #[serde(skip)]
    pub legacy: Option<(Vec<String>, Vec<OldPoint>)>,
    /// Values of columns added by plugins, by `plugin.column`
    /// ([`crate::Fields`]).
    #[serde(default, skip_serializing_if = "crate::Fields::is_empty")]
    pub fields: crate::Fields,
}

impl Alignment {
    /// Alignment `id` on `route`, through the points `points`.
    pub fn new(id: &str, route: &str, points: Vec<String>) -> Self {
        Self {
            id: id.to_owned(),
            name: String::new(),
            description: String::new(),
            route: route.to_owned(),
            points,
            start_station: 0.0,
            station_equations: Vec::new(),
            legacy: None,
            fields: Default::default(),
        }
    }

    /// How its stations are shown: its start station and equations.
    pub fn stationing(&self) -> crate::Stationing {
        crate::Stationing {
            start: self.start_station,
            equations: self.station_equations.clone(),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AlignmentRepr {
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    route: Option<String>,
    /// Version 3.
    #[serde(default)]
    routes: Option<Vec<String>>,
    points: Vec<PointRef>,
    #[serde(default)]
    start_station: f64,
    #[serde(default)]
    station_equations: Vec<crate::StationEquation>,
    #[serde(default)]
    fields: crate::Fields,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum PointRef {
    Id(String),
    Old(OldPoint),
}

impl From<AlignmentRepr> for Alignment {
    fn from(r: AlignmentRepr) -> Self {
        let (mut ids, mut old) = (Vec::new(), Vec::new());
        for p in r.points {
            match p {
                PointRef::Id(id) => ids.push(id),
                PointRef::Old(p) => old.push(p),
            }
        }
        let legacy =
            (r.routes.is_some() || !old.is_empty()).then(|| (r.routes.unwrap_or_default(), old));
        Self {
            id: r.id,
            name: r.name,
            description: r.description,
            route: r.route.unwrap_or_default(),
            points: ids,
            start_station: r.start_station,
            station_equations: r.station_equations,
            legacy,
            fields: r.fields,
        }
    }
}

/// An alignment with the structures on it, in station order: what the
/// profile, the drawings and the stationing work on.
#[derive(Debug, Clone, PartialEq)]
pub struct AlignmentView {
    /// The alignment's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The route it belongs to.
    pub route: String,
    /// Its points, in order.
    pub alignment: Vec<AlignmentPoint>,
    /// The structures on it, in station order.
    pub structures: Vec<String>,
    /// Those of [`Self::structures`] away from it: neither tied to one of
    /// its points nor within [`NEAR_ALIGNMENT`] of it, on its route because
    /// they give it themselves (a connection or a termination beside the
    /// line). They have a station (projected) but are not in the run of
    /// the line along the alignment: [`Self::run`] leaves them out.
    pub away: Vec<String>,
    /// How its stations are shown (its start station and equations):
    /// [`Self::stations`] gives distances from its first point,
    /// [`crate::Stationing::shown`] the stations shown.
    pub stationing: crate::Stationing,
}

/// Stationing of one structure on one route.
#[derive(Debug, Clone, PartialEq)]
pub struct Station {
    /// Structure id.
    pub structure: String,
    /// Horizontal distance along the alignment, m.
    pub station: f64,
    /// Horizontal distance from the alignment, m (positive to the right).
    pub offset: f64,
    /// Line angle at the structure, degrees (positive = turning right;
    /// 0 at the ends of the route).
    pub line_angle_deg: f64,
    /// Horizontal distance to the next structure on the route, m (0 at the end).
    pub ahead_span: f64,
}

fn horizontal(a: Point, b: Point) -> (f64, f64) {
    (b[0] - a[0], b[1] - a[1])
}

/// Projects `p` onto a polyline in plan: (station, signed offset, right
/// of the direction positive), to the closest segment.
pub fn project(polyline: &[Point], p: Point) -> (f64, f64) {
    let mut best = (f64::INFINITY, 0.0, 0.0); // (distance², station, offset)
    let mut start = 0.0;
    for w in polyline.windows(2) {
        let (dx, dy) = horizontal(w[0], w[1]);
        let len = dx.hypot(dy);
        if len == 0.0 {
            continue;
        }
        let (ux, uy) = (dx / len, dy / len);
        let (px, py) = horizontal(w[0], p);
        let along = (px * ux + py * uy).clamp(0.0, len);
        let (cx, cy) = (px - along * ux, py - along * uy);
        let d2 = cx * cx + cy * cy;
        if d2 < best.0 {
            // Right of the direction (ux, uy) is (uy, -ux).
            best = (d2, start + along, px * uy - py * ux);
        }
        start += len;
    }
    (best.1, best.2)
}

/// The plan point at `station` along a polyline, `offset` to its right.
pub fn point_at(polyline: &[Point], station: f64, offset: f64) -> [f64; 2] {
    let mut start = 0.0;
    let n = polyline.len();
    for (k, w) in polyline.windows(2).enumerate() {
        let (dx, dy) = horizontal(w[0], w[1]);
        let len = dx.hypot(dy);
        if len == 0.0 {
            continue;
        }
        if station <= start + len || k + 2 == n {
            let (ux, uy) = (dx / len, dy / len);
            let t = station - start;
            return [
                w[0][0] + ux * t + uy * offset,
                w[0][1] + uy * t - ux * offset,
            ];
        }
        start += len;
    }
    polyline.first().map_or([0.0, 0.0], |p| [p[0], p[1]])
}

/// A station this close to an alignment point (m) is cut along the
/// bisector of the angle there, as structures stand.
pub const AT_VERTEX: f64 = 0.01;

/// A vertical plane across an alignment: a point of it and the direction
/// looked in (ahead, a unit vector in plan). One implementation for the
/// cross-section panels and the fields' cuts (decided 2026-10-31: "cuts
/// are made on the alignment not the circuits or span"): see
/// [`plane_at`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plane {
    /// A point of the plane (on the axis), plan.
    pub origin: [f64; 2],
    /// The direction looked in: ahead along the alignment.
    pub ahead: [f64; 2],
}

impl Plane {
    /// The direction to the right of the line, looking ahead.
    pub fn right(&self) -> [f64; 2] {
        [self.ahead[1], -self.ahead[0]]
    }

    /// How far `p` lies ahead of the plane, m.
    pub fn along(&self, p: [f64; 3]) -> f64 {
        (p[0] - self.origin[0]) * self.ahead[0] + (p[1] - self.origin[1]) * self.ahead[1]
    }

    /// How far `p` lies right of the axis, m (left negative).
    pub fn offset(&self, p: [f64; 3]) -> f64 {
        let r = self.right();
        (p[0] - self.origin[0]) * r[0] + (p[1] - self.origin[1]) * r[1]
    }

    /// The plan point of the plane `offset` right of the axis.
    pub fn at(&self, offset: f64) -> [f64; 2] {
        let r = self.right();
        [
            self.origin[0] + offset * r[0],
            self.origin[1] + offset * r[1],
        ]
    }

    /// The direction looked in as a bearing: degrees clockwise from
    /// north (grid north).
    pub fn bearing_deg(&self) -> f64 {
        self.ahead[0]
            .atan2(self.ahead[1])
            .to_degrees()
            .rem_euclid(360.0)
    }
}

/// The plane across an alignment at a station ([`plane_at`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StationPlane {
    /// The plane.
    pub plane: Plane,
    /// The station, m (kept within the alignment).
    pub station: f64,
    /// The alignment's length, m.
    pub length: f64,
    /// At an angle point of the alignment: the plane along the bisector.
    pub angle_point: bool,
}

/// The length of a polyline in plan, m.
pub fn plan_length(pts: &[Point]) -> f64 {
    pts.windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum()
}

/// The direction ahead at `station` along `centre` (unit, plan), and
/// whether the station is at an angle point: there (within
/// [`AT_VERTEX`]), the bisector of the two segments' directions (the
/// plane across the line is then the bisector of the line angle, as a
/// structure stands there).
pub fn direction_at(centre: &[Point], station: f64) -> Option<([f64; 2], bool)> {
    let mut segs: Vec<(f64, f64, [f64; 2])> = Vec::new();
    let mut start = 0.0;
    for w in centre.windows(2) {
        let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
        let len = dx.hypot(dy);
        if len <= 0.0 {
            continue;
        }
        segs.push((start, start + len, [dx / len, dy / len]));
        start += len;
    }
    let k = segs
        .iter()
        .position(|s| station <= s.1)
        .unwrap_or(segs.len().checked_sub(1)?);
    let s = segs[k];
    let bisector = |a: [f64; 2], b: [f64; 2]| {
        let v = [a[0] + b[0], a[1] + b[1]];
        let n = v[0].hypot(v[1]);
        if n < 1e-9 { b } else { [v[0] / n, v[1] / n] }
    };
    let turns = |a: [f64; 2], b: [f64; 2]| (a[0] * b[1] - a[1] * b[0]).abs() > 1e-9;
    if station - s.0 < AT_VERTEX && k > 0 {
        let a = segs[k - 1].2;
        return Some((bisector(a, s.2), turns(a, s.2)));
    }
    if s.1 - station < AT_VERTEX && k + 1 < segs.len() {
        let b = segs[k + 1].2;
        return Some((bisector(s.2, b), turns(s.2, b)));
    }
    Some((s.2, false))
}

/// The vertical plane across the centreline `centre` at `station`:
/// perpendicular to it, at an angle point along the bisector; the station
/// kept within the centreline. `None`: a centreline without length.
pub fn plane_at(centre: &[Point], station: f64) -> Option<StationPlane> {
    let length = plan_length(centre);
    if centre.len() < 2 || length <= 0.0 {
        return None;
    }
    let station = station.clamp(0.0, length);
    let origin = point_at(centre, station, 0.0);
    let (ahead, angle_point) = direction_at(centre, station)?;
    Some(StationPlane {
        plane: Plane { origin, ahead },
        station,
        length,
        angle_point,
    })
}

impl AlignmentView {
    /// The plane across the alignment at `station` ([`plane_at`]); an
    /// error naming it when it has no length.
    pub fn plane_at(&self, station: f64) -> Result<StationPlane, String> {
        plane_at(&positions(&self.alignment), station)
            .ok_or_else(|| format!("alignment {} has no length", self.id))
    }

    /// The alignment's centreline: its points (`line` is not needed any
    /// more; kept for the callers).
    pub fn centreline(&self, _line: &Line) -> Vec<Point> {
        positions(&self.alignment)
    }

    /// Whether structure `id` is one of those away from the alignment
    /// ([`Self::away`]).
    pub fn is_away(&self, id: &str) -> bool {
        self.away.iter().any(|s| s == id)
    }

    /// The run of the line along the alignment: its structures in station
    /// order without those away from it.
    pub fn run(&self) -> impl Iterator<Item = &String> {
        self.structures.iter().filter(|s| !self.is_away(s))
    }

    /// Whether structures `a` and `b` follow each other in the run of the
    /// line along the alignment ([`Self::run`]), either way.
    pub fn consecutive(&self, a: &str, b: &str) -> bool {
        let mut last: Option<&String> = None;
        for s in self.run() {
            if let Some(l) = last
                && ((l == a && s == b) || (l == b && s == a))
            {
                return true;
            }
            last = Some(s);
        }
        false
    }

    /// Whether a span between structures `a` and `b` runs along the
    /// alignment: they follow each other in its run
    /// ([`Self::consecutive`]), or both are in the run and the span stays
    /// within [`NEAR_ALIGNMENT`] of the alignment over its whole length
    /// (another line's structure standing under it, in the run because it
    /// stands near the alignment, does not take the span off the route).
    pub fn along(&self, line: &Line, a: &str, b: &str) -> bool {
        if self.consecutive(a, b) {
            return true;
        }
        if a == b || !self.run().any(|s| s == a) || !self.run().any(|s| s == b) {
            return false;
        }
        let (Some(pa), Some(pb)) = (line.structure(a), line.structure(b)) else {
            return false;
        };
        chord_along(&positions(&self.alignment), pa.position, pb.position)
    }

    /// Stationing of every structure of the route. Line angles and spans
    /// ahead are those of the run along the alignment ([`Self::run`]); a
    /// structure away from it has a station and an offset only (0 for
    /// both others).
    pub fn stations(&self, line: &Line) -> Result<Vec<Station>, LineError> {
        let positions: Vec<Point> = self
            .structures
            .iter()
            .map(|id| {
                line.structure(id).map(|s| s.position).ok_or_else(|| {
                    LineError::Invalid(format!("alignment {}: unknown structure {id}", self.id))
                })
            })
            .collect::<Result<_, _>>()?;
        let pis = self::positions(&self.alignment);
        let alignment = &pis;
        let n = positions.len();
        // The run: indices of the structures on the alignment itself.
        let run: Vec<usize> = (0..n)
            .filter(|&k| !self.is_away(&self.structures[k]))
            .collect();
        Ok((0..n)
            .map(|k| {
                let (station, offset) = project(alignment, positions[k]);
                let at = run.iter().position(|&j| j == k);
                let back = at.and_then(|i| i.checked_sub(1)).map(|i| run[i]);
                let ahead = at.and_then(|i| run.get(i + 1)).copied();
                let line_angle_deg = match (back, ahead) {
                    (Some(b), Some(a)) => {
                        let (ax, ay) = horizontal(positions[b], positions[k]);
                        let (bx, by) = horizontal(positions[k], positions[a]);
                        // Signed angle from back to ahead direction; right turn positive.
                        -(ax * by - ay * bx).atan2(ax * bx + ay * by).to_degrees()
                    }
                    _ => 0.0,
                };
                let ahead_span = ahead.map_or(0.0, |a| {
                    let (dx, dy) = horizontal(positions[k], positions[a]);
                    dx.hypot(dy)
                });
                Station {
                    structure: self.structures[k].clone(),
                    station,
                    offset,
                    line_angle_deg,
                    ahead_span,
                }
            })
            .collect())
    }
}

/// A place on a route: its index, the distance along it, its unit
/// direction there.
pub(crate) type OnRoute = (usize, f64, [f64; 2]);

impl Line {
    /// Alignment point `id`.
    pub fn alignment_point(&self, id: &str) -> Option<&AlignmentPoint> {
        self.alignment_points.iter().find(|p| p.id == id)
    }

    /// Alignment `id`.
    pub fn alignment_by_id(&self, id: &str) -> Option<&Alignment> {
        self.alignments.iter().find(|a| a.id == id)
    }

    /// The points of `alignment`, in order (unknown ids left out).
    pub fn points_of(&self, alignment: &Alignment) -> Vec<AlignmentPoint> {
        alignment
            .points
            .iter()
            .filter_map(|id| self.alignment_point(id).cloned())
            .collect()
    }

    /// The alignment points by id (the first of an id, as
    /// [`Self::alignment_point`] finds it): for many lookups at once.
    fn point_index(&self) -> std::collections::HashMap<&str, &AlignmentPoint> {
        let mut index = std::collections::HashMap::with_capacity(self.alignment_points.len());
        for p in &self.alignment_points {
            index.entry(p.id.as_str()).or_insert(p);
        }
        index
    }

    /// [`Self::points_of`] with the points looked up in `index`
    /// ([`Self::point_index`]).
    fn points_of_in(
        alignment: &Alignment,
        index: &std::collections::HashMap<&str, &AlignmentPoint>,
    ) -> Vec<AlignmentPoint> {
        alignment
            .points
            .iter()
            .filter_map(|id| index.get(id.as_str()).map(|p| (*p).clone()))
            .collect()
    }

    /// The alignments point `id` is on, in the line's order.
    pub fn point_alignments(&self, id: &str) -> Vec<String> {
        self.alignments
            .iter()
            .filter(|a| a.points.iter().any(|p| p == id))
            .map(|a| a.id.clone())
            .collect()
    }

    /// The routes of point `id`: those of its alignments.
    pub fn point_routes(&self, id: &str) -> Vec<String> {
        let mut out: Vec<String> = self
            .alignments
            .iter()
            .filter(|a| a.points.iter().any(|p| p == id))
            .map(|a| a.route.clone())
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// A free id for a new alignment point: `P1`, `P2`… past the highest.
    pub fn new_point_id(&self) -> String {
        let n = self
            .alignment_points
            .iter()
            .filter_map(|p| p.id.strip_prefix('P')?.parse::<u64>().ok())
            .max()
            .unwrap_or(0);
        format!("P{}", n + 1)
    }

    /// New alignment points at `points` (position, structure tied to),
    /// with fresh ids: their ids, in order.
    pub fn add_points(
        &mut self,
        points: impl IntoIterator<Item = (Point, Option<String>)>,
    ) -> Vec<String> {
        let first = self
            .new_point_id()
            .trim_start_matches('P')
            .parse::<u64>()
            .unwrap_or(1);
        let mut out = Vec::new();
        for (n, (position, structure)) in (first..).zip(points) {
            let id = format!("P{n}");
            self.alignment_points.push(AlignmentPoint {
                structure,
                ..AlignmentPoint::free(&id, position)
            });
            out.push(id);
        }
        out
    }

    /// Alignment `id` made to go through new points at `points` (position,
    /// structure tied to); its old points on no other alignment deleted
    /// (replaced). Whether there is such an alignment.
    pub fn set_alignment_points(
        &mut self,
        id: &str,
        points: impl IntoIterator<Item = (Point, Option<String>)>,
    ) -> bool {
        if self.alignment_by_id(id).is_none() {
            return false;
        }
        let ids = self.add_points(points);
        let old = match self.alignments.iter_mut().find(|a| a.id == id) {
            Some(a) => std::mem::replace(&mut a.points, ids),
            None => Vec::new(),
        };
        for p in old {
            if self.point_alignments(&p).is_empty() {
                self.alignment_points.retain(|q| q.id != p);
            }
        }
        true
    }

    /// Deletes alignment point `id`: off every alignment it is on (the
    /// others keep their order) and out of the line. Whether it was there.
    pub fn delete_alignment_point(&mut self, id: &str) -> bool {
        let before = self.alignment_points.len();
        self.alignment_points.retain(|p| p.id != id);
        for a in &mut self.alignments {
            a.points.retain(|p| p != id);
        }
        self.alignment_points.len() != before
    }

    /// The stations of structures `a` and `b` (a span's ends), along the
    /// first alignment both stand on; none when no alignment has both.
    pub fn span_stations(&self, a: &str, b: &str) -> Option<(f64, f64)> {
        let (pa, pb) = (self.structure(a)?.position, self.structure(b)?.position);
        self.views()
            .iter()
            .find(|v| v.structures.iter().any(|s| s == a) && v.structures.iter().any(|s| s == b))
            .map(|v| {
                let pis = positions(&v.alignment);
                (project(&pis, pa).0, project(&pis, pb).0)
            })
    }

    /// The alignment a span between structures `a` and `b` runs along
    /// (of `views`, [`Self::alignment_views`]): the first whose run has
    /// them following each other, else the first it runs along
    /// ([`AlignmentView::along`]), else the first holding both; with the
    /// stations of `a` and `b` on it. An error saying so when none holds
    /// both.
    pub fn span_alignment<'v>(
        &self,
        views: &'v [AlignmentView],
        a: &str,
        b: &str,
    ) -> Result<(&'v AlignmentView, f64, f64), String> {
        let holds = |v: &&AlignmentView| {
            v.structures.iter().any(|s| s == a) && v.structures.iter().any(|s| s == b)
        };
        let view = views
            .iter()
            .find(|v| v.consecutive(a, b))
            .or_else(|| views.iter().find(|v| v.along(self, a, b)))
            .or_else(|| views.iter().find(holds))
            .ok_or_else(|| {
                format!(
                    "the span {a}–{b} is on no alignment: a cut is placed at a station of an \
                     alignment"
                )
            })?;
        let pis = positions(&view.alignment);
        let at = |id: &str| {
            self.structure(id)
                .map(|s| project(&pis, s.position).0)
                .ok_or_else(|| format!("structure {id} is not in the line"))
        };
        Ok((view, at(a)?, at(b)?))
    }

    /// The alignment station of the place `fraction` (0–1) of the span
    /// from structure `a` to `b`: on its alignment ([`Self::span_alignment`]),
    /// between the stations of its structures.
    pub fn span_station(
        &self,
        views: &[AlignmentView],
        a: &str,
        b: &str,
        fraction: f64,
    ) -> Result<(String, f64), String> {
        let (view, sa, sb) = self.span_alignment(views, a, b)?;
        Ok((view.id.clone(), sa + fraction.clamp(0.0, 1.0) * (sb - sa)))
    }

    /// Whether span point `p` of `section` lies within its span: a
    /// distance short of the span's horizontal length, a station between
    /// its ends' stations. Places that cannot be measured yet (wire
    /// points of a type not resolved, no alignment through both ends)
    /// pass.
    pub fn inside_span(&self, section: &crate::Section, p: &crate::SpanPoint) -> bool {
        let Some(w) = section.points.get(p.span..=p.span + 1) else {
            return false;
        };
        match p.at {
            crate::SpanPlace::Station(st) => self
                .span_stations(&w[0].structure, &w[1].structure)
                .is_none_or(|(a, b)| a.min(b) < st && st < a.max(b)),
            crate::SpanPlace::Distance(d) => match (self.wire_point(&w[0]), self.wire_point(&w[1]))
            {
                (Some(a), Some(b)) => {
                    let (a, b) = (a.position, b.position);
                    d < (b[0] - a[0]).hypot(b[1] - a[1])
                }
                _ => true,
            },
            crate::SpanPlace::Fraction(_) => true,
        }
    }

    /// Section `section` with its places given by station turned into
    /// fractions of their spans ([`Line::span_stations`]); unchanged when
    /// it has none. A station whose span has no stations stays as given
    /// (its fraction).
    pub fn section_with_fractions<'s>(
        &self,
        section: &'s crate::Section,
    ) -> std::borrow::Cow<'s, crate::Section> {
        let any = section.span_points.iter().any(|p| p.at.station().is_some());
        if !any {
            return std::borrow::Cow::Borrowed(section);
        }
        let mut s = section.clone();
        let stations = |span: usize| {
            let w = s.points.get(span..=span + 1)?;
            self.span_stations(&w[0].structure, &w[1].structure)
        };
        let resolve = |span: usize, p: &mut crate::SpanPlace| {
            if let (Some(st), Some((a, b))) = (p.station(), stations(span))
                && (b - a).abs() > 1e-9
            {
                *p = crate::SpanPlace::at_fraction(((st - a) / (b - a)).clamp(0.0, 1.0));
            }
        };
        let mut points = s.span_points.clone();
        for p in &mut points {
            resolve(p.span, &mut p.at);
        }
        s.span_points = points;
        std::borrow::Cow::Owned(s)
    }

    /// Every alignment with the structures on it, in the line's order.
    pub fn alignment_views(&self) -> Vec<AlignmentView> {
        match crate::lookups::with(self, |l| l.views(self)) {
            Some(v) => (*v).clone(),
            None => self.alignment_views_searched(),
        }
    }

    /// [`Self::alignment_views`] shared: worked out once while a solve's
    /// lookups are open ([`crate::lookups`]), else now.
    pub(crate) fn views(&self) -> std::sync::Arc<Vec<AlignmentView>> {
        crate::lookups::with(self, |l| l.views(self))
            .unwrap_or_else(|| std::sync::Arc::new(self.alignment_views_searched()))
    }

    /// [`Self::alignment_views`] worked out from the line: each structure
    /// put on its alignments ([`Self::near_alignments`]) once, the spans
    /// and structures near an alignment found through their places (O42,
    /// 2026-11-19: before, every structure and span was tried against
    /// every alignment — 2.6 s on a synthetic country of 12 000 pylons).
    /// The same views as [`Self::alignment_views_reference`].
    pub(crate) fn alignment_views_searched(&self) -> Vec<AlignmentView> {
        let near = self.near_alignments();
        let index = self.point_index();
        let first = self.first_structures();
        let spans = Spans::of(self);
        // The structures on each alignment, in the line's order.
        let mut on_each: Vec<Vec<&crate::Structure>> = vec![Vec::new(); self.alignments.len()];
        for s in &self.structures {
            let Some(ks) = near.get(&s.id) else {
                continue;
            };
            for (n, &k) in ks.iter().enumerate() {
                if !ks[..n].contains(&k)
                    && let Some(v) = on_each.get_mut(k)
                {
                    v.push(s);
                }
            }
        }
        let structure = |id: &str| first.get(id).copied();
        let spans_at = |ids: &[&str]| -> Vec<(&str, &str)> {
            spans
                .at(ids.iter().copied())
                .into_iter()
                .map(|k| spans.all[k])
                .collect()
        };
        self.alignments
            .iter()
            .zip(on_each)
            .map(|(a, on_it)| {
                Self::view_of(
                    a,
                    Self::points_of_in(a, &index),
                    on_it,
                    &structure,
                    &spans_at,
                )
            })
            .collect()
    }

    /// The view of alignment `a` (its points `points`) holding the
    /// structures `on_it` (in the line's order): them in station order,
    /// those away from it, its stationing. `structure` finds a structure by
    /// id (the first of an id), `spans_at` the line's spans at any of the
    /// structures given (in the line's order). What
    /// [`Self::alignment_views_searched`] makes of every alignment and
    /// [`Self::alignment_views_at`] of some: the same code.
    fn view_of<'l>(
        a: &Alignment,
        points: Vec<AlignmentPoint>,
        on_it: Vec<&'l crate::Structure>,
        structure: &dyn Fn(&str) -> Option<&'l crate::Structure>,
        spans_at: &SpansAt<'l, '_>,
    ) -> AlignmentView {
        let pts = positions(&points);
        let mut on: Vec<(f64, String)> = on_it
            .into_iter()
            .map(|s| (project_or_point(&pts, s.position), s.id.clone()))
            .collect();
        on.sort_by(|x, y| x.0.total_cmp(&y.0));
        // Away: neither tied to one of its points nor beside it (on it
        // only because it gives the route itself).
        let mut away: Vec<String> = on
            .iter()
            .filter(|(_, id)| {
                !points.iter().any(|p| p.structure.as_deref() == Some(id))
                    && structure(id).is_some_and(|s| beside(&pts, s.position) > NEAR_ALIGNMENT)
            })
            .map(|x| x.1.clone())
            .collect();
        let under = Self::under_spans_in(structure, spans_at, &points, &on, &away);
        away.extend(under);
        AlignmentView {
            id: a.id.clone(),
            name: a.name.clone(),
            route: a.route.clone(),
            alignment: points,
            structures: on.into_iter().map(|x| x.1).collect(),
            away,
            stationing: a.stationing(),
        }
    }

    /// The views of the alignments `ks` (indices in [`Line::alignments`]),
    /// each worked out on its own (O17, C1's question 1, decided
    /// 2026-12-10): the same views as [`Self::alignment_views_searched`]
    /// makes of them, bit for bit, from the structures near each
    /// alignment, those tied to its points and those giving its route
    /// only — found through the line's index `index` and the structures'
    /// places `places` (kept up to date by the caller) instead of the whole
    /// line. A structure is on the alignment as [`Self::near_alignments`]
    /// puts it (each part of it is a question of one alignment, but for a
    /// structure giving its routes: the nearest alignment of each of them,
    /// so every alignment of the route is compared). The line's ids must
    /// be unique (as the session's lines are).
    pub(crate) fn alignment_views_at(
        &self,
        ks: &[usize],
        index: &crate::index::LineIndex,
        places: &StructurePlaces,
    ) -> Vec<AlignmentView> {
        use crate::index::Of;
        let structure = |id: &str| index.structure(self, id);
        let points_of = |a: &Alignment| -> Vec<AlignmentPoint> {
            a.points
                .iter()
                .filter_map(|id| index.alignment_point(self, id).cloned())
                .collect()
        };
        // The spans at the structures given, each once, in the line's
        // order (as `Spans::at` gives them).
        let spans_at = |ids: &[&str]| -> Vec<(&str, &str)> {
            let mut at: Vec<(usize, usize)> = Vec::new();
            for &id in ids {
                for sid in index.referrers_of(Of::Structure, id, Of::Section) {
                    let Some(n) = index.position(Of::Section, sid) else {
                        continue;
                    };
                    for (w, pair) in self.sections[n].points.windows(2).enumerate() {
                        if pair[0].structure == id || pair[1].structure == id {
                            at.push((n, w));
                        }
                    }
                }
            }
            at.sort_unstable();
            at.dedup();
            at.into_iter()
                .map(|(n, w)| {
                    let p = &self.sections[n].points;
                    (p[w].structure.as_str(), p[w + 1].structure.as_str())
                })
                .collect()
        };
        let mut lines: std::collections::HashMap<usize, Vec<Point>> = Default::default();
        let mut out = Vec::with_capacity(ks.len());
        for &k in ks {
            let a = &self.alignments[k];
            let points = points_of(a);
            let l = positions(&points);
            let mut on: std::collections::HashSet<&str> = Default::default();
            // Tied to one of its points.
            for p in &points {
                if let Some(s) = p.structure.as_deref().and_then(structure) {
                    on.insert(s.id.as_str());
                }
            }
            // Giving its route, and nearer to it than to the route's other
            // alignments (of as near, the first in the line's order).
            let routed: Vec<&crate::Structure> = index
                .referrers_of(Of::Route, &a.route, Of::Structure)
                .filter_map(|id| structure(id))
                .filter(|s| s.routes.contains(&a.route))
                .collect();
            if !routed.is_empty() {
                let mut of_route: Vec<usize> = index
                    .referrers_of(Of::Route, &a.route, Of::Alignment)
                    .filter_map(|id| index.position(Of::Alignment, id))
                    .collect();
                of_route.sort_unstable();
                for &j in &of_route {
                    lines
                        .entry(j)
                        .or_insert_with(|| positions(&points_of(&self.alignments[j])));
                }
                for s in routed {
                    let nearest = of_route.iter().copied().min_by(|&x, &y| {
                        distance_to(&lines[&x], s.position)
                            .total_cmp(&distance_to(&lines[&y], s.position))
                    });
                    if nearest == Some(k) {
                        on.insert(s.id.as_str());
                    }
                }
            }
            // Not giving routes, within NEAR_ALIGNMENT of a point no
            // structure is tied to.
            let reach = NEAR_ALIGNMENT + 1.0;
            for q in points.iter().filter(|p| p.structure.is_none()) {
                let q = q.position;
                if !(q[0].is_finite() && q[1].is_finite()) {
                    continue;
                }
                for id in places.within([q[0] - reach, q[1] - reach], [q[0] + reach, q[1] + reach])
                {
                    if let Some(s) = structure(id)
                        && s.routes.is_empty()
                        && (q[0] - s.position[0]).hypot(q[1] - s.position[1]) <= NEAR_ALIGNMENT
                    {
                        on.insert(s.id.as_str());
                    }
                }
            }
            // Between the points: reached along it by a span from a
            // structure on it, again until none is added.
            let candidates: Vec<&crate::Structure> = match places.near_line(&l, reach) {
                Some(ids) => ids.into_iter().filter_map(structure).collect(),
                None => self.structures.iter().collect(),
            };
            let near: std::collections::HashSet<&str> = candidates
                .into_iter()
                .filter(|s| {
                    s.routes.is_empty()
                        && !on.contains(s.id.as_str())
                        && beside(&l, s.position) <= NEAR_ALIGNMENT
                })
                .map(|s| s.id.as_str())
                .collect();
            if !near.is_empty() {
                let ids: Vec<&str> = near.iter().copied().collect();
                let reached: Vec<(&str, &str)> =
                    spans_at(&ids).into_iter().filter(|(a, b)| a != b).collect();
                let mut added = true;
                while added {
                    added = false;
                    for &(a, b) in &reached {
                        for (from, x) in [(a, b), (b, a)] {
                            if near.contains(x)
                                && !on.contains(x)
                                && on.contains(from)
                                && let (Some(pa), Some(pb)) = (structure(from), structure(x))
                                && chord_along(&l, pa.position, pb.position)
                            {
                                on.insert(pb.id.as_str());
                                added = true;
                            }
                        }
                    }
                }
            }
            let mut on_it: Vec<(usize, &crate::Structure)> = on
                .into_iter()
                .filter_map(|id| Some((index.position(Of::Structure, id)?, structure(id)?)))
                .collect();
            on_it.sort_unstable_by_key(|x| x.0);
            out.push(Self::view_of(
                a,
                points,
                on_it.into_iter().map(|x| x.1).collect(),
                &structure,
                &spans_at,
            ));
        }
        out
    }

    /// The structures by id (the first of an id, as [`Line::structure`]
    /// finds it).
    fn first_structures(&self) -> std::collections::HashMap<&str, &crate::Structure> {
        let mut out = std::collections::HashMap::with_capacity(self.structures.len());
        for s in &self.structures {
            out.entry(s.id.as_str()).or_insert(s);
        }
        out
    }

    /// [`Self::under_spans_reference`] with the structures found by id
    /// (`structure`: the first of an id) and the line's spans at the
    /// structures of the run (`spans_at`): only the spans of the run looked
    /// at, in the line's order. The same structures.
    fn under_spans_in<'l>(
        structure: &dyn Fn(&str) -> Option<&'l crate::Structure>,
        spans_at: &SpansAt<'l, '_>,
        points: &[AlignmentPoint],
        on: &[(f64, String)],
        away: &[String],
    ) -> Vec<String> {
        let pts = positions(points);
        let run: std::collections::HashMap<&str, f64> = on
            .iter()
            .filter(|(_, id)| !away.contains(id))
            .map(|(st, id)| (id.as_str(), *st))
            .collect();
        let candidates: Vec<(f64, &str)> = on
            .iter()
            .filter(|(_, id)| {
                !away.contains(id) && !points.iter().any(|p| p.structure.as_deref() == Some(id))
            })
            .map(|(st, id)| (*st, id.as_str()))
            .collect();
        if candidates.is_empty() {
            return Vec::new();
        }
        let along = |a: &str, b: &str| {
            let (Some(pa), Some(pb)) = (structure(a), structure(b)) else {
                return false;
            };
            chord_along(&pts, pa.position, pb.position)
        };
        // (A span with both ends in the run is one of a run's structure.)
        // Each with the stations it spans, and whether it runs along the
        // alignment worked out once when first asked (a question of the
        // span alone: the same answers in any order).
        let ids: Vec<&str> = run.keys().copied().collect();
        let spans: Vec<(&str, &str, f64, f64)> = spans_at(&ids)
            .into_iter()
            .filter(|(a, b)| a != b && run.contains_key(a) && run.contains_key(b))
            .map(|(a, b)| {
                let (sa, sb) = (run[a], run[b]);
                (a, b, sa.min(sb), sa.max(sb))
            })
            .collect();
        let runs_along: Vec<std::cell::OnceCell<bool>> =
            vec![std::cell::OnceCell::new(); spans.len()];
        let along_of = |k: usize| *runs_along[k].get_or_init(|| along(spans[k].0, spans[k].1));
        // The spans at each structure (the same answers as looking through
        // every span; the stations compared before the ids: the same).
        let mut own: std::collections::HashMap<&str, Vec<usize>> = Default::default();
        for (k, &(a, b, ..)) in spans.iter().enumerate() {
            own.entry(a).or_default().push(k);
            own.entry(b).or_default().push(k);
        }
        candidates
            .into_iter()
            .filter(|&(st, x)| {
                let over = spans.iter().enumerate().any(|(k, &(a, b, lo, hi))| {
                    lo < st && st < hi && a != x && b != x && along_of(k)
                });
                over && !own.get(x).is_some_and(|ks| ks.iter().any(|&k| along_of(k)))
            })
            .map(|(_, x)| x.to_owned())
            .collect()
    }

    /// The route views as they were worked out before 2026-11-19 (every
    /// structure and span tried against every alignment): the tests'
    /// reference for [`Self::alignment_views`].
    #[doc(hidden)]
    pub fn alignment_views_reference(&self) -> Vec<AlignmentView> {
        let near = self.near_alignments_reference();
        let index = self.point_index();
        self.alignments
            .iter()
            .enumerate()
            .map(|(k, a)| {
                let points = Self::points_of_in(a, &index);
                let pts = positions(&points);
                let mut on: Vec<(f64, String)> = self
                    .structures
                    .iter()
                    .filter(|s| near.get(&s.id).is_some_and(|ks| ks.contains(&k)))
                    .map(|s| (project_or_point(&pts, s.position), s.id.clone()))
                    .collect();
                on.sort_by(|x, y| x.0.total_cmp(&y.0));
                // Away: neither tied to one of its points nor beside it
                // (on it only because it gives the route itself).
                let mut away: Vec<String> = on
                    .iter()
                    .filter(|(_, id)| {
                        !points.iter().any(|p| p.structure.as_deref() == Some(id))
                            && self
                                .structure(id)
                                .is_some_and(|s| beside(&pts, s.position) > NEAR_ALIGNMENT)
                    })
                    .map(|x| x.1.clone())
                    .collect();
                let under = self.under_spans_reference(&points, &on, &away);
                away.extend(under);
                AlignmentView {
                    id: a.id.clone(),
                    name: a.name.clone(),
                    route: a.route.clone(),
                    alignment: points,
                    structures: on.into_iter().map(|x| x.1).collect(),
                    away,
                    stationing: a.stationing(),
                }
            })
            .collect()
    }

    /// The structures of `on` (station, id; in station order) that stand
    /// near the alignment `points` without being tied to one of its points
    /// and are not of the line's run there: a span of the line along the
    /// alignment passes over them (between two structures of the run on
    /// either side) and none of their own spans runs along it, such as
    /// another line's tower under a span. `away` (those away already) are
    /// left out of the run.
    fn under_spans_reference(
        &self,
        points: &[AlignmentPoint],
        on: &[(f64, String)],
        away: &[String],
    ) -> Vec<String> {
        let pts = positions(points);
        let run: std::collections::HashMap<&str, f64> = on
            .iter()
            .filter(|(_, id)| !away.contains(id))
            .map(|(st, id)| (id.as_str(), *st))
            .collect();
        let candidates: Vec<(f64, &str)> = on
            .iter()
            .filter(|(_, id)| {
                !away.contains(id) && !points.iter().any(|p| p.structure.as_deref() == Some(id))
            })
            .map(|(st, id)| (*st, id.as_str()))
            .collect();
        if candidates.is_empty() {
            return Vec::new();
        }
        let along = |a: &str, b: &str| {
            let (Some(pa), Some(pb)) = (self.structure(a), self.structure(b)) else {
                return false;
            };
            chord_along(&pts, pa.position, pb.position)
        };
        let spans: Vec<(&str, &str)> = self
            .sections
            .iter()
            .flat_map(|s| s.points.windows(2))
            .map(|w| (w[0].structure.as_str(), w[1].structure.as_str()))
            .filter(|(a, b)| a != b && run.contains_key(a) && run.contains_key(b))
            .collect();
        candidates
            .into_iter()
            .filter(|&(st, x)| {
                let over = spans.iter().any(|&(a, b)| {
                    let (sa, sb) = (run[a], run[b]);
                    a != x && b != x && sa.min(sb) < st && st < sa.max(sb) && along(a, b)
                });
                over && !spans
                    .iter()
                    .any(|&(a, b)| (a == x || b == x) && along(a, b))
            })
            .map(|(_, x)| x.to_owned())
            .collect()
    }

    /// The alignments each structure is on (indices in `alignments`): those
    /// with a point tied to it; for a structure giving its routes, the
    /// nearest alignment of each of them; else (decided 2026-10-31: "it
    /// should just be pylons less than a few meters from an alignment
    /// point without a pylon already on the alignment point") those with
    /// a point no structure is tied to within [`NEAR_ALIGNMENT`] of it,
    /// and those it stands within [`NEAR_ALIGNMENT`] of between their
    /// points when a span of the line runs along the alignment from it to
    /// a structure on it (a suspension tower on the straight; another
    /// line's towers beside or under it are not, their spans not running
    /// along it from the line's).
    ///
    /// Each structure tried only against the alignments tied to it, of its
    /// routes or with a free point near it, and each alignment's chain only
    /// with the structures and spans near it (O42, 2026-11-19): the same
    /// answer as [`Self::near_alignments_reference`] (every structure and
    /// span against every alignment).
    fn near_alignments(&self) -> std::collections::BTreeMap<String, Vec<usize>> {
        let mut out = std::collections::BTreeMap::new();
        let tied: std::collections::BTreeMap<&str, &str> = self
            .alignment_points
            .iter()
            .filter_map(|p| Some((p.id.as_str(), p.structure.as_deref()?)))
            .collect();
        let index = self.point_index();
        let lines: Vec<Vec<Point>> = self
            .alignments
            .iter()
            .map(|a| positions(&Self::points_of_in(a, &index)))
            .collect();
        // Each alignment's points no structure is tied to, and where they
        // are.
        let free_points: Vec<Vec<Point>> = self
            .alignments
            .iter()
            .map(|a| {
                Self::points_of_in(a, &index)
                    .iter()
                    .filter(|p| p.structure.is_none())
                    .map(|p| p.position)
                    .collect()
            })
            .collect();
        let free_cells = Cells::of(
            free_points
                .iter()
                .enumerate()
                .flat_map(|(k, ps)| ps.iter().map(move |p| (k, *p))),
        );
        // The alignments with a point tied to each structure, and those of
        // each route (each in the line's order).
        let mut tied_at: std::collections::HashMap<&str, Vec<usize>> = Default::default();
        for (k, a) in self.alignments.iter().enumerate() {
            let on: std::collections::HashSet<&str> = a
                .points
                .iter()
                .filter_map(|p| tied.get(p.as_str()).copied())
                .collect();
            for id in on {
                tied_at.entry(id).or_default().push(k);
            }
        }
        let mut of_route: std::collections::HashMap<&str, Vec<usize>> = Default::default();
        for (k, a) in self.alignments.iter().enumerate() {
            of_route.entry(a.route.as_str()).or_default().push(k);
        }
        for s in &self.structures {
            let mut ks: Vec<usize> = tied_at.get(s.id.as_str()).cloned().unwrap_or_default();
            if !s.routes.is_empty() {
                for r in &s.routes {
                    let nearest = of_route
                        .get(r.as_str())
                        .into_iter()
                        .flatten()
                        .copied()
                        .min_by(|&a, &b| {
                            distance_to(&lines[a], s.position)
                                .total_cmp(&distance_to(&lines[b], s.position))
                        });
                    if let Some(k) = nearest
                        && !ks.contains(&k)
                    {
                        ks.push(k);
                    }
                }
            } else {
                let p = s.position;
                let reach = NEAR_ALIGNMENT + 1.0;
                let mut near =
                    free_cells.within([p[0] - reach, p[1] - reach], [p[0] + reach, p[1] + reach]);
                near.sort_unstable();
                near.dedup();
                for k in near {
                    if !ks.contains(&k)
                        && free_points[k]
                            .iter()
                            .any(|q| (q[0] - p[0]).hypot(q[1] - p[1]) <= NEAR_ALIGNMENT)
                    {
                        ks.push(k);
                    }
                }
            }
            if !ks.is_empty() {
                out.insert(s.id.clone(), ks);
            }
        }
        // Between the points: reached along the alignment by a span from a
        // structure on it, again until none is added (a run of towers on
        // the straight). Only the structures near the alignment, and the
        // spans at them, can be reached.
        let spans = Spans::of(self);
        let at: std::collections::HashMap<&str, &crate::Structure> =
            self.structures.iter().map(|s| (s.id.as_str(), s)).collect();
        let places = Cells::of(
            self.structures
                .iter()
                .enumerate()
                .map(|(k, s)| (k, s.position)),
        );
        for (k, l) in lines.iter().enumerate() {
            let near: std::collections::HashSet<&str> = places
                .near_line(l, NEAR_ALIGNMENT + 1.0)
                .into_iter()
                .map(|n| &self.structures[n])
                .filter(|s| {
                    s.routes.is_empty()
                        && !out.get(&s.id).is_some_and(|ks| ks.contains(&k))
                        && beside(l, s.position) <= NEAR_ALIGNMENT
                })
                .map(|s| s.id.as_str())
                .collect();
            if near.is_empty() {
                continue;
            }
            let reached: Vec<(&str, &str)> = spans
                .at(near.iter().copied())
                .into_iter()
                .map(|n| spans.all[n])
                .filter(|(a, b)| a != b)
                .collect();
            let mut added = true;
            while added {
                added = false;
                for &(a, b) in &reached {
                    for (on, x) in [(a, b), (b, a)] {
                        if near.contains(x)
                            && !out.get(x).is_some_and(|ks| ks.contains(&k))
                            && out.get(on).is_some_and(|ks| ks.contains(&k))
                            && let (Some(pa), Some(pb)) = (at.get(on), at.get(x))
                            && chord_along(l, pa.position, pb.position)
                        {
                            out.entry(x.to_owned()).or_default().push(k);
                            added = true;
                        }
                    }
                }
            }
        }
        for ks in out.values_mut() {
            ks.sort_unstable();
        }
        out
    }

    /// [`Self::near_alignments`] as it was worked out before 2026-11-19:
    /// the tests' reference.
    fn near_alignments_reference(&self) -> std::collections::BTreeMap<String, Vec<usize>> {
        let mut out = std::collections::BTreeMap::new();
        let tied: std::collections::BTreeMap<&str, &str> = self
            .alignment_points
            .iter()
            .filter_map(|p| Some((p.id.as_str(), p.structure.as_deref()?)))
            .collect();
        let index = self.point_index();
        let lines: Vec<Vec<Point>> = self
            .alignments
            .iter()
            .map(|a| positions(&Self::points_of_in(a, &index)))
            .collect();
        // Each alignment's points no structure is tied to.
        let free_points: Vec<Vec<Point>> = self
            .alignments
            .iter()
            .map(|a| {
                Self::points_of_in(a, &index)
                    .iter()
                    .filter(|p| p.structure.is_none())
                    .map(|p| p.position)
                    .collect()
            })
            .collect();
        // The structures tied to a point of each alignment.
        let tied_on: Vec<std::collections::HashSet<&str>> = self
            .alignments
            .iter()
            .map(|a| {
                a.points
                    .iter()
                    .filter_map(|p| tied.get(p.as_str()).copied())
                    .collect()
            })
            .collect();
        for s in &self.structures {
            let mut ks: Vec<usize> = (0..self.alignments.len())
                .filter(|&k| tied_on[k].contains(s.id.as_str()))
                .collect();
            if !s.routes.is_empty() {
                for r in &s.routes {
                    let nearest = (0..self.alignments.len())
                        .filter(|&k| self.alignments[k].route == *r)
                        .min_by(|&a, &b| {
                            distance_to(&lines[a], s.position)
                                .total_cmp(&distance_to(&lines[b], s.position))
                        });
                    if let Some(k) = nearest
                        && !ks.contains(&k)
                    {
                        ks.push(k);
                    }
                }
            } else {
                for (k, free) in free_points.iter().enumerate() {
                    if !ks.contains(&k)
                        && free.iter().any(|p| {
                            (p[0] - s.position[0]).hypot(p[1] - s.position[1]) <= NEAR_ALIGNMENT
                        })
                    {
                        ks.push(k);
                    }
                }
            }
            if !ks.is_empty() {
                out.insert(s.id.clone(), ks);
            }
        }
        // Between the points: reached along the alignment by a span from a
        // structure on it, again until none is added (a run of towers on
        // the straight).
        let spans: Vec<(&str, &str)> = self
            .sections
            .iter()
            .flat_map(|s| s.points.windows(2))
            .map(|w| (w[0].structure.as_str(), w[1].structure.as_str()))
            .filter(|(a, b)| a != b)
            .collect();
        let at: std::collections::HashMap<&str, &crate::Structure> =
            self.structures.iter().map(|s| (s.id.as_str(), s)).collect();
        for (k, l) in lines.iter().enumerate() {
            let near: std::collections::HashSet<&str> = self
                .structures
                .iter()
                .filter(|s| {
                    s.routes.is_empty()
                        && !out.get(&s.id).is_some_and(|ks| ks.contains(&k))
                        && beside(l, s.position) <= NEAR_ALIGNMENT
                })
                .map(|s| s.id.as_str())
                .collect();
            let mut added = true;
            while added {
                added = false;
                for &(a, b) in &spans {
                    for (on, x) in [(a, b), (b, a)] {
                        if near.contains(x)
                            && !out.get(x).is_some_and(|ks| ks.contains(&k))
                            && out.get(on).is_some_and(|ks| ks.contains(&k))
                            && let (Some(pa), Some(pb)) = (at.get(on), at.get(x))
                            && chord_along(l, pa.position, pb.position)
                        {
                            out.entry(x.to_owned()).or_default().push(k);
                            added = true;
                        }
                    }
                }
            }
        }
        for ks in out.values_mut() {
            ks.sort_unstable();
        }
        out
    }

    /// The routes of every structure: those it gives itself, else those of
    /// the alignments it is on. A structure on no alignment has none.
    pub fn structure_routes(&self) -> std::collections::BTreeMap<String, Vec<String>> {
        // The alignments near only when a structure has no routes of its
        // own (O17, C3's question 19: the same answer, without a pass over
        // every alignment when each structure names its routes).
        let near = if self.structures.iter().any(|s| s.routes.is_empty()) {
            self.near_alignments()
        } else {
            std::collections::BTreeMap::new()
        };
        let mut out = std::collections::BTreeMap::new();
        for s in &self.structures {
            let mut routes: Vec<String> = if !s.routes.is_empty() {
                s.routes.clone()
            } else {
                near.get(&s.id)
                    .into_iter()
                    .flatten()
                    .map(|&k| self.alignments[k].route.clone())
                    .collect()
            };
            routes.sort();
            routes.dedup();
            out.insert(s.id.clone(), routes);
        }
        out
    }

    /// The routes of structure `id` (see [`Line::structure_routes`]).
    pub fn routes_of(&self, id: &str) -> Vec<String> {
        self.structure_routes().remove(id).unwrap_or_default()
    }

    /// The routes of every section and jumper: those of their structures
    /// (a section from one route into another is on both).
    pub fn wire_routes(
        &self,
    ) -> (
        std::collections::BTreeMap<String, Vec<String>>,
        std::collections::BTreeMap<String, Vec<String>>,
    ) {
        let of = self.structure_routes();
        let union = |ids: &mut dyn Iterator<Item = &str>| {
            let mut r: Vec<String> = ids
                .flat_map(|id| of.get(id).cloned().unwrap_or_default())
                .collect();
            r.sort();
            r.dedup();
            r
        };
        let sections = self
            .sections
            .iter()
            .map(|s| {
                (
                    s.id.clone(),
                    union(&mut s.points.iter().map(|p| p.structure.as_str())),
                )
            })
            .collect();
        let jumpers = self
            .jumpers
            .iter()
            .map(|j| {
                let mut at = self.end_structures(&j.from);
                at.extend(self.end_structures(&j.to));
                (j.id.clone(), union(&mut at.iter().map(String::as_str)))
            })
            .collect();
        (sections, jumpers)
    }

    /// The sections and jumpers on the routes `routes` or the alignments
    /// `alignments` (ids; a check of a part of the line, decided
    /// 2026-10-27): those with a structure on one of them — a structure on
    /// a route as [`Line::structure_routes`] gives it, on an alignment as
    /// [`Line::alignment_views`] places it (tied to one of its points, the
    /// nearest of its route's, or beside it). A section reaching from a
    /// route chosen into another is taken whole (it is solved as one).
    pub fn wires_on(
        &self,
        routes: &[String],
        alignments: &[String],
    ) -> (
        std::collections::BTreeSet<String>,
        std::collections::BTreeSet<String>,
    ) {
        let on_route = self.structure_routes();
        let near = self.near_alignments();
        let chosen = |id: &str| -> bool {
            on_route
                .get(id)
                .is_some_and(|rs| rs.iter().any(|r| routes.contains(r)))
                || near.get(id).is_some_and(|ks| {
                    ks.iter()
                        .any(|&k| alignments.contains(&self.alignments[k].id))
                })
        };
        let sections = self
            .sections
            .iter()
            .filter(|s| s.points.iter().any(|p| chosen(&p.structure)))
            .map(|s| s.id.clone())
            .collect();
        let jumpers = self
            .jumpers
            .iter()
            .filter(|j| {
                let mut at = self.end_structures(&j.from);
                at.extend(self.end_structures(&j.to));
                at.iter().any(|s| chosen(s))
            })
            .map(|j| j.id.clone())
            .collect();
        (sections, jumpers)
    }

    /// Reads older files into the current form.
    ///
    /// Version 2 and before: their routes (each its own alignment, with
    /// its structures, or following them) and the line's own alignment
    /// become routes and alignments of the same ids. A route without
    /// points gets points tied to its structures. A line of version 2 or
    /// before with no routes (`version` < 3) gets the route and alignment
    /// `main` through its own alignment, or all its structures; a line of
    /// a later version never does.
    ///
    /// Version 3 (alignments holding their points, on one or more
    /// routes): the points become alignment points of their own; points
    /// of different alignments at the same place (within 1 mm, tied to
    /// the same structure or one of them free) become one point, shared;
    /// an alignment on several routes becomes one alignment per route
    /// (`"a"`, `"a (route)"`…) through the same points. A point's own
    /// routes go to the structure tied to it.
    ///
    /// Every structure keeps the routes it was on: one no longer found on
    /// them from the alignments gets them as its own
    /// [`crate::Structure::routes`].
    pub fn upgrade_routes(&mut self) {
        let legacy = self.routes.iter().any(Route::is_legacy);
        let own = self.version < 3
            && self.routes.is_empty()
            && self.alignments.is_empty()
            && (!self.alignment.is_empty() || !self.structures.is_empty());
        let old_alignments = self.alignments.iter().any(|a| a.legacy.is_some());
        if !legacy && !own && !old_alignments {
            self.alignment.clear();
            return;
        }
        // Before: each structure's routes (version 3 meaning).
        let mut wanted: std::collections::BTreeMap<String, Vec<String>> = Default::default();
        // Version 2 and before, into version-3 alignments.
        if legacy || own {
            let old: Vec<(String, String, Vec<OldPoint>, Vec<String>)> = if legacy {
                let (old, keep): (Vec<Route>, Vec<Route>) = std::mem::take(&mut self.routes)
                    .into_iter()
                    .partition(Route::is_legacy);
                self.routes = keep;
                old.into_iter()
                    .map(|r| {
                        let name = r.name.clone();
                        (
                            r.id,
                            name,
                            r.legacy_alignment,
                            r.legacy_structures.unwrap_or_default(),
                        )
                    })
                    .collect()
            } else {
                vec![(
                    "main".to_owned(),
                    self.name.clone(),
                    std::mem::take(&mut self.alignment),
                    self.structures.iter().map(|s| s.id.clone()).collect(),
                )]
            };
            for (id, name, points, structures) in old {
                let points = if points.len() >= 2 {
                    points
                } else {
                    structures
                        .iter()
                        .filter_map(|s| self.structure(s))
                        .map(|s| OldPoint {
                            structure: Some(s.id.clone()),
                            ..OldPoint::free(s.position)
                        })
                        .collect()
                };
                for s in &structures {
                    wanted.entry(s.clone()).or_default().push(id.clone());
                }
                if !self.routes.iter().any(|r| r.id == id) {
                    self.routes.push(Route::new(&id, &name));
                }
                if !points.is_empty() && !self.alignments.iter().any(|a| a.id == id) {
                    let mut a = Alignment::new(&id, "", Vec::new());
                    a.name = name;
                    a.legacy = Some((vec![id], points));
                    self.alignments.push(a);
                }
            }
        } else {
            // Version 3: the routes structures were on then.
            for (s, r) in self.structure_routes_v3() {
                wanted.insert(s, r);
            }
        }
        self.alignment.clear();
        // Version 3 alignments: points of their own, one alignment per route.
        let mut out: Vec<Alignment> = Vec::new();
        for a in std::mem::take(&mut self.alignments) {
            let Some((routes, points)) = a.legacy.clone() else {
                out.push(a);
                continue;
            };
            let mut ids: Vec<String> = Vec::new();
            for p in points {
                let id = self.old_point_id(&p, &ids);
                if let (Some(s), Some(own)) = (&p.structure, &p.routes) {
                    let w = wanted.entry(s.clone()).or_default();
                    w.extend(own.iter().cloned());
                }
                ids.push(id);
            }
            let routes = if routes.is_empty() {
                vec![a.route.clone()]
            } else {
                routes
            };
            for (k, r) in routes.iter().enumerate() {
                let mut b = a.clone();
                b.legacy = None;
                b.route = r.clone();
                b.points = ids.clone();
                if k > 0 {
                    b.id = format!("{} ({r})", a.id);
                    if !b.name.is_empty() {
                        b.name = format!("{} ({r})", a.name);
                    }
                }
                out.push(b);
            }
        }
        self.alignments = out;
        // Each structure stays on the routes it was on.
        let found = self.structure_routes();
        for s in &mut self.structures {
            let Some(mut want) = wanted.remove(&s.id) else {
                continue;
            };
            want.sort();
            want.dedup();
            if !s.routes.is_empty() {
                continue;
            }
            if found.get(&s.id) != Some(&want) {
                s.routes = want;
            }
        }
    }

    /// The id of the alignment point for old point `p`: a point already
    /// made at the same place (not one of `own`, the alignment's points so
    /// far) and compatible structure, its structure filled in; else a new
    /// point.
    fn old_point_id(&mut self, p: &OldPoint, own: &[String]) -> String {
        let same = self.alignment_points.iter_mut().find(|q| {
            !own.contains(&q.id)
                && (q.position[0] - p.position[0]).hypot(q.position[1] - p.position[1])
                    <= SAME_POINT
                && (q.structure.is_none() || p.structure.is_none() || q.structure == p.structure)
        });
        if let Some(q) = same {
            if q.structure.is_none() {
                q.structure = p.structure.clone();
            }
            if q.description.is_empty() {
                q.description = p.description.clone();
            }
            return q.id.clone();
        }
        let id = self.new_point_id();
        self.alignment_points.push(AlignmentPoint {
            id: id.clone(),
            position: p.position,
            structure: p.structure.clone(),
            description: p.description.clone(),
        });
        id
    }

    /// Version 3: the routes of each structure, from the alignments as
    /// read (several routes each, points with routes of their own).
    fn structure_routes_v3(&self) -> std::collections::BTreeMap<String, Vec<String>> {
        let mut out = std::collections::BTreeMap::new();
        let lines: Vec<(Vec<String>, Vec<OldPoint>)> = self
            .alignments
            .iter()
            .map(|a| {
                a.legacy
                    .clone()
                    .unwrap_or_else(|| (vec![a.route.clone()], Vec::new()))
            })
            .collect();
        for s in &self.structures {
            if !s.routes.is_empty() {
                continue;
            }
            let mut routes: Vec<String> = Vec::new();
            for (rs, pts) in &lines {
                let polyline: Vec<Point> = pts.iter().map(|p| p.position).collect();
                if let Some(p) = pts
                    .iter()
                    .find(|p| p.structure.as_deref() == Some(s.id.as_str()))
                {
                    routes.extend(p.routes.clone().unwrap_or_else(|| rs.clone()));
                } else if beside(&polyline, s.position) <= NEAR_ALIGNMENT {
                    routes.extend(rs.iter().cloned());
                }
            }
            routes.sort();
            routes.dedup();
            if !routes.is_empty() {
                out.insert(s.id.clone(), routes);
            }
        }
        out
    }
    /// The line's direction near `at` (plan): the unit direction, ahead
    /// along its route, of the nearest segment of its routes' centrelines;
    /// `None` for a line without two distinct points. What the wind's
    /// side ("from the right of the line") is taken against.
    pub fn direction_at(&self, at: [f64; 2]) -> Option<[f64; 2]> {
        self.nearest_on_routes(at).map(|n| n.2)
    }

    /// [`Self::direction_at`] on the routes `views` ([`Self::alignment_views`]
    /// made once for many points).
    pub fn direction_at_in(&self, views: &[AlignmentView], at: [f64; 2]) -> Option<[f64; 2]> {
        self.nearest_on(views, at).map(|n| n.2)
    }

    /// The line's direction at `at` (plan) for a wind at an angle (decided
    /// 2026-11-15): as [`Self::direction_at`], but at an angle point of the
    /// route (within [`AT_VERTEX`] of it along the route) the **bisector**
    /// of its two segments ([`direction_at`]) — a structure standing there.
    pub fn bisected_direction_at(&self, at: [f64; 2]) -> Option<[f64; 2]> {
        self.bisected_direction_at_in(&self.views(), at)
    }

    /// [`Self::bisected_direction_at`] on the routes `views`.
    pub fn bisected_direction_at_in(
        &self,
        views: &[AlignmentView],
        at: [f64; 2],
    ) -> Option<[f64; 2]> {
        let (k, station, d) = self.nearest_on(views, at)?;
        let centre = views.get(k)?.centreline(self);
        Some(direction_at(&centre, station).map_or(d, |x| x.0))
    }

    /// Where `at` (plan) is along the line: the route nearest to it (its
    /// index in [`Line::alignment_views`]) and the distance along that
    /// route's centreline (from its start) of the point nearest to it.
    pub fn place_along(&self, at: [f64; 2]) -> Option<(usize, f64)> {
        self.nearest_on_routes(at).map(|n| (n.0, n.1))
    }

    /// [`Self::place_along`] on the routes `views` ([`Self::alignment_views`]
    /// made once for many points).
    pub fn place_along_in(&self, views: &[AlignmentView], at: [f64; 2]) -> Option<(usize, f64)> {
        self.nearest_on(views, at).map(|n| (n.0, n.1))
    }

    /// The nearest segment of the routes' centrelines: route index,
    /// distance along it, unit direction.
    fn nearest_on_routes(&self, at: [f64; 2]) -> Option<OnRoute> {
        self.nearest_on(&self.views(), at)
    }

    /// [`Self::nearest_on_routes`] on the routes `views`: found through the
    /// routes' segments by place when `views` are those of a solve's
    /// lookups ([`crate::lookups`], [`RouteGrid`]: the same answer), else
    /// searched.
    fn nearest_on(&self, views: &[AlignmentView], at: [f64; 2]) -> Option<OnRoute> {
        if let Some(Some(found)) = crate::lookups::with(self, |l| l.nearest_on(views, at)) {
            return found;
        }
        Self::nearest_on_searched(views, at)
    }

    /// [`Self::nearest_on`] searched through every segment.
    pub(crate) fn nearest_on_searched(views: &[AlignmentView], at: [f64; 2]) -> Option<OnRoute> {
        let mut best: Option<(f64, OnRoute)> = None;
        for (k, r) in views.iter().enumerate() {
            let mut run = 0.0;
            // (Its centreline: [`AlignmentView::centreline`].)
            for w in positions(&r.alignment).windows(2) {
                let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
                let len2 = dx * dx + dy * dy;
                if len2 <= 0.0 {
                    continue;
                }
                let len = len2.sqrt();
                let t = (((at[0] - w[0][0]) * dx + (at[1] - w[0][1]) * dy) / len2).clamp(0.0, 1.0);
                let dist = (at[0] - w[0][0] - t * dx).hypot(at[1] - w[0][1] - t * dy);
                if best.is_none_or(|b| dist < b.0) {
                    best = Some((dist, (k, run + t * len, [dx / len, dy / len])));
                }
                run += len;
            }
        }
        best.map(|b| b.1)
    }

    /// Points tied under each structure of `view`, in order: the point
    /// already tied to it when there is one, else a new point (a free id,
    /// not in the line yet).
    pub fn alignment_under_structures(&self, view: &AlignmentView) -> Vec<AlignmentPoint> {
        let mut out: Vec<AlignmentPoint> = Vec::new();
        let mut n = self
            .new_point_id()
            .trim_start_matches('P')
            .parse::<u64>()
            .unwrap_or(1);
        for s in view.structures.iter().filter_map(|id| self.structure(id)) {
            let p = match self
                .alignment_points
                .iter()
                .find(|p| p.structure.as_deref() == Some(s.id.as_str()))
            {
                Some(p) => AlignmentPoint {
                    position: s.position,
                    ..p.clone()
                },
                None => {
                    let id = format!("P{n}");
                    n += 1;
                    AlignmentPoint {
                        structure: Some(s.id.clone()),
                        ..AlignmentPoint::free(&id, s.position)
                    }
                }
            };
            out.push(p);
        }
        out
    }
}

/// What gives the line's spans at any of the structures given (both
/// structures of each, in the line's order, each once).
type SpansAt<'l, 'c> = dyn Fn(&[&str]) -> Vec<(&'l str, &'l str)> + 'c;

/// The line's spans (a section's two structures following each other),
/// in the line's order, and those at each structure: for the route views'
/// searches near an alignment.
struct Spans<'a> {
    /// Every span (both structures), in the line's order.
    all: Vec<(&'a str, &'a str)>,
    /// The spans at each structure (positions in `all`).
    by_structure: std::collections::HashMap<&'a str, Vec<usize>>,
}

impl<'a> Spans<'a> {
    fn of(line: &'a Line) -> Self {
        let all: Vec<(&str, &str)> = line
            .sections
            .iter()
            .flat_map(|s| s.points.windows(2))
            .map(|w| (w[0].structure.as_str(), w[1].structure.as_str()))
            .collect();
        let mut by_structure: std::collections::HashMap<&str, Vec<usize>> = Default::default();
        for (k, (a, b)) in all.iter().enumerate() {
            by_structure.entry(a).or_default().push(k);
            if b != a {
                by_structure.entry(b).or_default().push(k);
            }
        }
        Self { all, by_structure }
    }

    /// The spans at any of the structures `ids` (positions in
    /// [`Self::all`], in the line's order, each once).
    fn at<'b>(&self, ids: impl Iterator<Item = &'b str>) -> Vec<usize> {
        let mut out: Vec<usize> = ids
            .filter_map(|id| self.by_structure.get(id))
            .flatten()
            .copied()
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// Places (plan) in square cells: what lies within a distance of a place
/// or of a line is in the cells around it (the route views' searches near
/// an alignment; each candidate then tested as before).
struct Cells {
    cells: std::collections::HashMap<(i64, i64), Vec<usize>>,
    /// Every item (for a search the cells cannot answer: a place not a
    /// finite number).
    every: Vec<usize>,
}

impl Cells {
    /// Cell size, m.
    const SIZE: f64 = 100.0;

    /// Of items (their number, their place).
    fn of(items: impl Iterator<Item = (usize, Point)>) -> Self {
        let mut cells: std::collections::HashMap<(i64, i64), Vec<usize>> = Default::default();
        let mut every = Vec::new();
        for (k, p) in items {
            cells.entry(Self::cell(p[0], p[1])).or_default().push(k);
            every.push(k);
        }
        Self { cells, every }
    }

    fn cell(x: f64, y: f64) -> (i64, i64) {
        // (Not a finite number: some cell; such a place is found through
        // `every` only when asked for one.)
        (
            (x / Self::SIZE).floor() as i64,
            (y / Self::SIZE).floor() as i64,
        )
    }

    /// The items in the cells overlapping the box `lo`–`hi` (some more
    /// than once); every item when the box is not finite.
    fn within(&self, lo: [f64; 2], hi: [f64; 2]) -> Vec<usize> {
        if !(lo.iter().chain(&hi).all(|v| v.is_finite())) {
            return self.every.clone();
        }
        let (a, b) = (Self::cell(lo[0], lo[1]), Self::cell(hi[0], hi[1]));
        let count =
            (i128::from(b.0) - i128::from(a.0) + 1) * (i128::from(b.1) - i128::from(a.1) + 1);
        if count > self.cells.len() as i128 {
            // A box larger than the places: the cells holding some looked at.
            return self
                .cells
                .iter()
                .filter(|(c, _)| (a.0..=b.0).contains(&c.0) && (a.1..=b.1).contains(&c.1))
                .flat_map(|(_, v)| v.iter().copied())
                .collect();
        }
        let mut out = Vec::new();
        for i in a.0..=b.0 {
            for j in a.1..=b.1 {
                if let Some(v) = self.cells.get(&(i, j)) {
                    out.extend_from_slice(v);
                }
            }
        }
        out
    }

    /// The items within `reach` of the line through `points` (plan; one
    /// point: of it) or near it, in their order, each once; every item
    /// when a point is not a finite number.
    fn near_line(&self, points: &[Point], reach: f64) -> Vec<usize> {
        let mut out = Vec::new();
        if points
            .iter()
            .any(|p| !(p[0].is_finite() && p[1].is_finite()))
        {
            out = self.every.clone();
        } else if let [p] = points {
            out = self.within([p[0] - reach, p[1] - reach], [p[0] + reach, p[1] + reach]);
        } else {
            for w in points.windows(2) {
                let lo = [w[0][0].min(w[1][0]) - reach, w[0][1].min(w[1][1]) - reach];
                let hi = [w[0][0].max(w[1][0]) + reach, w[0][1].max(w[1][1]) + reach];
                out.extend(self.within(lo, hi));
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// The structures' places (plan) by id in square cells, kept up to date
/// through edits (O17, C1's question 1): what is near an alignment found
/// for the alignment's view alone ([`Line::alignment_views_at`]) without
/// going through the whole line. A search gives a superset (the cells
/// around); each candidate is then tested as the whole search tests it.
#[derive(Debug, Clone, Default)]
pub(crate) struct StructurePlaces {
    cells: std::collections::HashMap<(i64, i64), Vec<String>>,
    /// Each structure's cell (none: its place is not a finite number).
    at: std::collections::HashMap<String, Option<(i64, i64)>>,
    /// The structures whose place is not a finite number: in every search.
    odd: std::collections::BTreeSet<String>,
}

impl StructurePlaces {
    /// The places of `line`'s structures.
    pub(crate) fn of(line: &Line) -> Self {
        let mut out = Self::default();
        for s in &line.structures {
            out.put(&s.id, s.position);
        }
        out
    }

    /// Structure `id` at `position` (where it was before taken out).
    pub(crate) fn put(&mut self, id: &str, position: Point) {
        self.remove(id);
        let cell = (position[0].is_finite() && position[1].is_finite())
            .then(|| Cells::cell(position[0], position[1]));
        match cell {
            Some(c) => self.cells.entry(c).or_default().push(id.to_owned()),
            None => {
                self.odd.insert(id.to_owned());
            }
        }
        self.at.insert(id.to_owned(), cell);
    }

    /// Structure `id` taken out (if there).
    pub(crate) fn remove(&mut self, id: &str) {
        match self.at.remove(id) {
            Some(Some(c)) => {
                if let Some(v) = self.cells.get_mut(&c) {
                    v.retain(|x| x != id);
                    if v.is_empty() {
                        self.cells.remove(&c);
                    }
                }
            }
            Some(None) => {
                self.odd.remove(id);
            }
            None => {}
        }
    }

    /// The structures in the cells overlapping the box `lo`–`hi` and those
    /// whose place is not a finite number (some more than once); the box
    /// finite.
    fn within(&self, lo: [f64; 2], hi: [f64; 2]) -> Vec<&str> {
        let (a, b) = (Cells::cell(lo[0], lo[1]), Cells::cell(hi[0], hi[1]));
        let count =
            (i128::from(b.0) - i128::from(a.0) + 1) * (i128::from(b.1) - i128::from(a.1) + 1);
        let mut out: Vec<&str> = self.odd.iter().map(String::as_str).collect();
        if count > self.cells.len() as i128 {
            for (c, v) in &self.cells {
                if (a.0..=b.0).contains(&c.0) && (a.1..=b.1).contains(&c.1) {
                    out.extend(v.iter().map(String::as_str));
                }
            }
            return out;
        }
        for i in a.0..=b.0 {
            for j in a.1..=b.1 {
                if let Some(v) = self.cells.get(&(i, j)) {
                    out.extend(v.iter().map(String::as_str));
                }
            }
        }
        out
    }

    /// Spacing of the places looked around along a segment
    /// ([`Self::near_line`]), m.
    const STEP: f64 = 50.0;

    /// The structures within `reach` of the line through `points` (plan;
    /// one point: of it) and some near it, each once; none (every
    /// structure to be looked at) when a point is not a finite number.
    ///
    /// Each segment is followed in steps of at most [`Self::STEP`], the
    /// cells looked at within `reach` and half a step (and a metre) of
    /// each place: a place within `reach` of the segment is within `reach`
    /// of its nearest point on it, and that point within half a step of
    /// one of the places. A segment's bounding box (as the whole line's
    /// search looks) would hold thousands of cells for a long diagonal
    /// segment of a country's route.
    fn near_line(&self, points: &[Point], reach: f64) -> Option<Vec<&str>> {
        if points
            .iter()
            .any(|p| !(p[0].is_finite() && p[1].is_finite()))
        {
            return None;
        }
        let mut out = Vec::new();
        if let [p] = points {
            out = self.within([p[0] - reach, p[1] - reach], [p[0] + reach, p[1] + reach]);
        } else {
            let half = reach + 0.5 * Self::STEP + 1.0;
            for w in points.windows(2) {
                let (d0, d1) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
                let n = (d0.hypot(d1) / Self::STEP).ceil().max(1.0) as usize;
                for k in 0..=n {
                    let t = k as f64 / n as f64;
                    let at = [w[0][0] + t * d0, w[0][1] + t * d1];
                    out.extend(
                        self.within([at[0] - half, at[1] - half], [at[0] + half, at[1] + half]),
                    );
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        Some(out)
    }
}

/// The routes' segments by place (O42, 2026-11-19): the nearest segment
/// to a point ([`Line::nearest_on`]) found by looking at the cells around
/// it, ring after ring, instead of at every segment of every route — the
/// same segment (the nearest; of equally near ones the first in the
/// routes' order) and the same numbers, each computed as the search
/// computes it.
#[derive(Debug)]
pub(crate) struct RouteGrid {
    /// Every segment with a length, in the routes' order.
    segments: Vec<Segment>,
    cells: std::collections::HashMap<(i64, i64), Vec<usize>>,
    /// The segments longer than [`RouteGrid::LONG`], in no cell: every
    /// search looks at them.
    long: Vec<usize>,
    /// The cells holding segments: lowest and highest.
    lo: (i64, i64),
    hi: (i64, i64),
    /// A point of the routes is not a finite number: searched instead.
    searched: bool,
}

/// A segment of a route's centreline.
#[derive(Debug, Clone, Copy)]
struct Segment {
    /// The route (its place in the views).
    k: usize,
    a: [f64; 2],
    dx: f64,
    dy: f64,
    len2: f64,
    len: f64,
    /// The route's length before it.
    run: f64,
}

impl RouteGrid {
    /// Cell size, m.
    const SIZE: f64 = 200.0;
    /// A segment longer than this, m (one point of a route left in another
    /// country), is always looked at instead of being entered in the
    /// thousands of cells it passes through (2026-12-24).
    const LONG: f64 = 1e5;

    pub(crate) fn of(views: &[AlignmentView]) -> Self {
        let mut grid = Self {
            segments: Vec::new(),
            cells: Default::default(),
            long: Vec::new(),
            lo: (i64::MAX, i64::MAX),
            hi: (i64::MIN, i64::MIN),
            searched: false,
        };
        for (k, r) in views.iter().enumerate() {
            let points = positions(&r.alignment);
            if points
                .iter()
                .any(|p| !(p[0].is_finite() && p[1].is_finite()))
            {
                grid.searched = true;
                return grid;
            }
            let mut run = 0.0;
            for w in points.windows(2) {
                // (As the search works them out.)
                let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
                let len2 = dx * dx + dy * dy;
                if len2 <= 0.0 {
                    continue;
                }
                let len = len2.sqrt();
                grid.segments.push(Segment {
                    k,
                    a: [w[0][0], w[0][1]],
                    dx,
                    dy,
                    len2,
                    len,
                    run,
                });
                run += len;
            }
        }
        for (n, s) in grid.segments.iter().enumerate() {
            if s.len > Self::LONG {
                grid.long.push(n);
                continue;
            }
            // The cells it passes through: those of points along it at
            // most half a cell apart, and their neighbours.
            let steps = (s.len / (Self::SIZE / 2.0)).ceil().max(1.0) as usize;
            let mut seen: std::collections::HashSet<(i64, i64)> = Default::default();
            for i in 0..=steps {
                let f = i as f64 / steps as f64;
                let c = Self::cell(s.a[0] + f * s.dx, s.a[1] + f * s.dy);
                for di in -1..=1 {
                    for dj in -1..=1 {
                        seen.insert((c.0 + di, c.1 + dj));
                    }
                }
            }
            for c in seen {
                grid.cells.entry(c).or_default().push(n);
                grid.lo = (grid.lo.0.min(c.0), grid.lo.1.min(c.1));
                grid.hi = (grid.hi.0.max(c.0), grid.hi.1.max(c.1));
            }
        }
        grid
    }

    fn cell(x: f64, y: f64) -> (i64, i64) {
        (
            (x / Self::SIZE).floor() as i64,
            (y / Self::SIZE).floor() as i64,
        )
    }

    /// The nearest segment to `at`, as [`Line::nearest_on_searched`] finds
    /// it; none when it cannot tell (not finite numbers): search then.
    pub(crate) fn nearest(&self, at: [f64; 2]) -> Option<Option<OnRoute>> {
        if self.searched || !(at[0].is_finite() && at[1].is_finite()) {
            return None;
        }
        if self.segments.is_empty() {
            return Some(None);
        }
        let c = Self::cell(at[0], at[1]);
        // Beyond this many rings every cell holding segments was seen.
        let rings = [
            c.0.saturating_sub(self.lo.0).saturating_abs(),
            self.hi.0.saturating_sub(c.0).saturating_abs(),
            c.1.saturating_sub(self.lo.1).saturating_abs(),
            self.hi.1.saturating_sub(c.1).saturating_abs(),
        ]
        .into_iter()
        .max()
        .unwrap_or(0);
        let mut best: Option<(f64, usize)> = None;
        let look = |n: usize, best: &mut Option<(f64, usize)>| {
            let s = &self.segments[n];
            let t = (((at[0] - s.a[0]) * s.dx + (at[1] - s.a[1]) * s.dy) / s.len2).clamp(0.0, 1.0);
            let dist = (at[0] - s.a[0] - t * s.dx).hypot(at[1] - s.a[1] - t * s.dy);
            // The nearest; of equally near ones the first in the routes'
            // order (as the search keeps the first).
            if best.is_none_or(|(d, m)| dist < d || (dist == d && n < m)) {
                *best = Some((dist, n));
            }
        };
        for &n in &self.long {
            look(n, &mut best);
        }
        let mut looked = 0;
        for r in 0..=rings {
            // More cells looked at than there are segments (a place far
            // from every route): every segment looked at instead.
            if looked > self.segments.len() {
                (0..self.segments.len()).for_each(|n| look(n, &mut best));
                break;
            }
            looked += 1 + 8 * r as usize;
            for c in ohl_core::grid::ring(c, r) {
                for &n in self.cells.get(&c).into_iter().flatten() {
                    look(n, &mut best);
                }
            }
            // A segment not seen yet lies outside the rings looked at: at
            // least `r` cells away (a metre kept for rounding).
            if let Some((d, _)) = best
                && d < r as f64 * Self::SIZE - 1.0
            {
                break;
            }
        }
        let (d, n) = best?;
        if !d.is_finite() {
            return None;
        }
        let s = &self.segments[n];
        let t = (((at[0] - s.a[0]) * s.dx + (at[1] - s.a[1]) * s.dy) / s.len2).clamp(0.0, 1.0);
        Some(Some((s.k, s.run + t * s.len, [s.dx / s.len, s.dy / s.len])))
    }
}

/// The station of `p` along `line`, or 0 for an alignment of one point.
fn project_or_point(line: &[Point], p: Point) -> f64 {
    if line.len() < 2 {
        0.0
    } else {
        project(line, p).0
    }
}

/// Plan distance from `p` to the nearest point of `line` (one point:
/// to it).
fn distance_to(line: &[Point], p: Point) -> f64 {
    if let [a] = line {
        return (a[0] - p[0]).hypot(a[1] - p[1]);
    }
    line.windows(2)
        .map(|w| {
            ohl_core::geometry::distance_to_segment(
                [p[0], p[1]],
                [w[0][0], w[0][1]],
                [w[1][0], w[1][1]],
            )
        })
        .fold(f64::INFINITY, f64::min)
}

/// Whether the straight line from `a` to `b` stays within
/// [`NEAR_ALIGNMENT`] of the alignment `centre` over its whole length
/// (in plan, sampled every 10 m or closer: between samples it strays
/// less than the samples do from a straight alignment).
fn chord_along(centre: &[Point], a: Point, b: Point) -> bool {
    let n = ((a[0] - b[0]).hypot(a[1] - b[1]) / 10.0).ceil().max(1.0) as usize;
    (0..=n).all(|k| {
        let t = k as f64 / n as f64;
        let p = [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1]), 0.0];
        beside(centre, p) <= NEAR_ALIGNMENT
    })
}

/// Plan distance from `p` to `line` when `p` lies beside it (its
/// projection falls on it, not beyond its ends); infinite otherwise.
fn beside(line: &[Point], p: Point) -> f64 {
    match line {
        [] => f64::INFINITY,
        [a] => (a[0] - p[0]).hypot(a[1] - p[1]),
        _ => {
            let (st, off) = project(line, p);
            let back = point_at(line, st, off);
            if (back[0] - p[0]).hypot(back[1] - p[1]) > 1e-6 {
                // Beyond an end: the end itself counts, as a junction.
                let ends = [line[0], line[line.len() - 1]];
                ends.iter()
                    .map(|e| (e[0] - p[0]).hypot(e[1] - p[1]))
                    .fold(f64::INFINITY, f64::min)
            } else {
                off.abs()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The route views worked out through the structures' and spans'
    /// places equal those of every structure and span tried against every
    /// alignment (as before 2026-11-19), on the example lines, with their
    /// structures moved beside and off their alignments (towers beside,
    /// under and away from the line).
    #[test]
    fn the_route_views_are_those_worked_out_before() {
        let ex =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/synthetic-line");
        for name in [
            "synthetic-line.ohl.json",
            "synthetic-line-typed.ohl.json",
            "crossing-line.ohl.json",
        ] {
            let base = Line::load(&ex.join(name)).unwrap();
            for (k, off) in [(0, 0.0), (1, 3.0), (2, 4.9), (3, 5.1), (1, 20.0), (4, -7.0)] {
                let mut line = base.clone();
                let n = line.structures.len();
                if off != 0.0 {
                    let s = &mut line.structures[k % n];
                    *s = s.moved_to([s.position[0] + off, s.position[1] - off, s.position[2]]);
                }
                assert_eq!(
                    line.near_alignments(),
                    line.near_alignments_reference(),
                    "{name} {k} {off}"
                );
                assert_eq!(
                    line.alignment_views_searched(),
                    line.alignment_views_reference(),
                    "{name} {k} {off}"
                );
            }
        }
    }

    /// The nearest route segment found through the routes' grid is the one
    /// the search finds, with the same numbers bit for bit: points near and
    /// far, on the routes' points (equally near segments: the first), on a
    /// route given twice, beside segments longer than a cell.
    #[test]
    fn the_route_grid_finds_the_nearest_segment_as_the_search() {
        let ex = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/synthetic-line/synthetic-line.ohl.json");
        let line = Line::load(&ex).unwrap();
        let mut views = line.alignment_views();
        // A route given twice (every segment as near as its twin), one
        // stretched long.
        let mut twin = views[0].clone();
        views.push(twin.clone());
        for p in &mut twin.alignment {
            p.position[0] *= 7.0;
        }
        // One with its last point in another country (2026-12-24): in no
        // cell, looked at every time.
        let mut far = twin.clone();
        let p = far.alignment.last_mut().unwrap();
        p.position = [2.6e7, 1.2e7, p.position[2]];
        views.push(twin);
        views.push(far);
        let grid = RouteGrid::of(&views);
        assert_eq!(grid.long.len(), 1);
        assert!(grid.cells.len() < 10_000, "{}", grid.cells.len());
        let mut at: Vec<[f64; 2]> = views
            .iter()
            .flat_map(|v| v.alignment.iter().map(|p| [p.position[0], p.position[1]]))
            .collect();
        let mut seed = 12345_u64;
        let mut next = || {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        let (x0, y0) = (at[0][0], at[0][1]);
        for _ in 0..3000 {
            let r = [10.0, 300.0, 5_000.0, 80_000.0][(next() * 4.0) as usize % 4];
            at.push([x0 + (next() - 0.5) * r, y0 + (next() - 0.5) * r]);
        }
        // Places far from every route: no search ring by ring to there.
        at.extend([[-3e7, 5e6], [2.6e7, -1.2e7], [1e15, 1e15], [-1e300, 1e300]]);
        for p in at {
            assert_eq!(
                format!("{:?}", grid.nearest(p)),
                format!("{:?}", Some(Line::nearest_on_searched(&views, p))),
                "{p:?}"
            );
        }
        assert_eq!(grid.nearest([f64::NAN, 0.0]), None, "searched instead");
        assert_eq!(RouteGrid::of(&[]).nearest([0.0, 0.0]), Some(None));
    }

    #[test]
    fn point_at_inverts_project() {
        let poly = [[0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [100.0, 50.0, 0.0]];
        for (station, offset) in [(30.0, 5.0), (30.0, -4.0), (120.0, 3.0), (150.0, -2.0)] {
            let q = point_at(&poly, station, offset);
            let (s, o) = project(&poly, [q[0], q[1], 0.0]);
            assert!(
                (s - station).abs() < 1e-9 && (o - offset).abs() < 1e-9,
                "{station} {offset}: {s} {o}"
            );
        }
        // Right of the direction is positive: heading east, right is south.
        assert_eq!(point_at(&poly, 10.0, 2.0), [10.0, -2.0]);
    }

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} vs {b}");
    }

    /// A check of a part of the line (decided 2026-10-27): the sections
    /// and jumpers with a structure on a route or an alignment chosen;
    /// a route as all of its alignments; none chosen: nothing.
    #[test]
    fn wires_on_routes_and_alignments() {
        let line = crate::tests::example();
        let (all, jumpers) = line.wires_on(&["main".into(), "branch".into()], &[]);
        assert_eq!(all.len(), line.sections.len());
        assert_eq!(jumpers.len(), line.jumpers.len());
        // The branch section S3 from T3 (on both routes) is on both;
        // started at T6 it is on the branch only.
        let mut line = line;
        let s3 = line.sections.iter_mut().find(|s| s.id == "S3").unwrap();
        s3.points.retain(|p| p.structure != "T3");
        let ids = |v: &[&str]| -> std::collections::BTreeSet<String> {
            v.iter().map(|s| (*s).to_owned()).collect()
        };
        let (main, _) = line.wires_on(&["main".into()], &[]);
        assert_eq!(main, ids(&["S1", "S2"]));
        let (branch, _) = line.wires_on(&["branch".into()], &[]);
        assert_eq!(branch, ids(&["S1", "S2", "S3"]));
        // The alignment of the route alone: the same.
        assert_eq!(line.wires_on(&[], &["main".into()]).0, main);
        assert!(line.wires_on(&[], &[]).0.is_empty());
    }

    #[test]
    fn stationing_offsets_and_angles() {
        let line = crate::tests::example();
        let routes = line.alignment_views();
        let main = routes.iter().find(|r| r.id == "main").unwrap();
        let st = main.stations(&line).unwrap();
        close(st[0].station, 0.0);
        close(st[1].station, 310.0);
        // T3 is the 10° angle point (turning left: y grows after T3). The
        // example's coordinates are rounded to 1 mm: angle within 0.001°.
        assert!(
            (st[2].line_angle_deg + 10.0).abs() < 1e-3,
            "{}",
            st[2].line_angle_deg
        );
        close(st[0].line_angle_deg, 0.0);
        for s in &st {
            assert!(s.offset.abs() < 1e-3, "{}", s.offset); // mm-rounded example
        }
    }

    #[test]
    fn a_connection_away_from_the_alignment_does_not_break_its_run() {
        let mut line = crate::tests::example();
        let before = line
            .alignment_views()
            .into_iter()
            .find(|v| v.id == "main")
            .unwrap();
        let st0 = before.stations(&line).unwrap();
        assert!(before.away.is_empty());
        // A connection 80 m beside main's alignment between its first two
        // structures, on the route because it gives it.
        let (a, b) = (&before.structures[0], &before.structures[1]);
        let (pa, pb) = (
            line.structure(a).unwrap().position,
            line.structure(b).unwrap().position,
        );
        let mut c = line.structures[0].clone();
        c.id = "C".into();
        let mid = [0.5 * (pa[0] + pb[0]), 0.5 * (pa[1] + pb[1])];
        let n = (pb[0] - pa[0]).hypot(pb[1] - pa[1]);
        c.position = [
            mid[0] + 80.0 * (pb[1] - pa[1]) / n,
            mid[1] - 80.0 * (pb[0] - pa[0]) / n,
            pa[2] - 10.0,
        ];
        c.routes = vec![before.route.clone()];
        line.structures.push(c);
        let view = line
            .alignment_views()
            .into_iter()
            .find(|v| v.id == "main")
            .unwrap();
        assert_eq!(view.structures[1], "C");
        assert_eq!(view.away, ["C"]);
        assert!(view.consecutive(a, b) && !view.consecutive(a, "C"));
        assert_eq!(view.run().count(), before.structures.len());
        // Its station and offset (80 m right); the run's angles and spans
        // ahead as without it.
        let st = view.stations(&line).unwrap();
        close(st[1].offset, 80.0);
        close(st[1].line_angle_deg, 0.0);
        close(st[1].ahead_span, 0.0);
        let run: Vec<&Station> = st.iter().filter(|s| s.structure != "C").collect();
        assert_eq!(run.len(), st0.len());
        for (x, y) in run.iter().zip(&st0) {
            close(x.line_angle_deg, y.line_angle_deg);
            close(x.ahead_span, y.ahead_span);
        }
    }

    #[test]
    fn y_pylon_belongs_to_both_routes() {
        let line = crate::tests::example();
        let mut routes = line.routes_of("T3");
        routes.sort();
        assert_eq!(routes, ["branch", "main"]);
        let views = line.alignment_views();
        let branch = views.iter().find(|r| r.id == "branch").unwrap();
        let st = branch.stations(&line).unwrap();
        // The branch starts at the Y pylon.
        assert_eq!(st[0].structure, "T3");
        close(st[0].station, 0.0);
    }

    #[test]
    fn offset_sign_is_right_positive() {
        // Alignment along +x; a point at y = -5 is to the right.
        let (station, offset) = project(&[[0.0, 0.0, 0.0], [100.0, 0.0, 0.0]], [40.0, -5.0, 0.0]);
        close(station, 40.0);
        close(offset, 5.0);
    }

    #[test]
    fn a_line_of_version_2_becomes_routes_and_alignments() {
        // Its own alignment, no routes: route and alignment "main" through
        // every structure (tied under them when it had no points).
        let mut line = crate::tests::example();
        let ids: Vec<String> = line.structures.iter().map(|s| s.id.clone()).collect();
        line.routes.clear();
        line.alignments.clear();
        // A line of the current version is left as it is…
        line.upgrade_routes();
        assert!(line.routes.is_empty() && line.alignments.is_empty());
        // …one of version 2 gets "main".
        line.version = 2;
        line.upgrade_routes();
        assert_eq!(line.routes.len(), 1);
        assert_eq!(line.alignments[0].id, "main");
        assert_eq!(line.alignment_views()[0].structures, ids);
        assert!(line.structures.iter().all(|s| s.routes.is_empty()));
        line.validate().unwrap();
    }

    #[test]
    fn structures_go_on_the_routes_of_their_alignments() {
        let mut line = crate::tests::example();
        // A structure 4 m beside main's alignment between two of its points
        // is on it when a span of the line runs along it from one on it
        // (decided 2026-10-31), not alone (another line's tower); 6 m away
        // it is on no route, until it gives one.
        let main = line.points_of(line.alignment_by_id("main").unwrap());
        let view = line
            .alignment_views()
            .into_iter()
            .find(|v| v.id == "main")
            .unwrap();
        let from = view.structures[0].clone();
        let [a, b] = [main[0].position, main[1].position];
        let n = (b[0] - a[0]).hypot(b[1] - a[1]);
        let side = [-(b[1] - a[1]) / n, (b[0] - a[0]) / n];
        let at = |d: f64| {
            [
                0.5 * (a[0] + b[0]) + side[0] * d,
                0.5 * (a[1] + b[1]) + side[1] * d,
                a[2],
            ]
        };
        let mut s = line.structures[0].clone();
        s.id = "X".into();
        s.position = at(4.0);
        s.routes.clear();
        line.structures.push(s);
        assert!(line.routes_of("X").is_empty());
        let mut span = line.sections[0].clone();
        span.id = "to-X".into();
        span.points = vec![
            crate::SectionPoint {
                structure: from,
                set: span.points[0].set,
            },
            crate::SectionPoint {
                structure: "X".into(),
                set: span.points[0].set,
            },
        ];
        line.sections.push(span);
        assert_eq!(line.routes_of("X"), ["main"]);
        line.structures.last_mut().unwrap().position = at(6.0);
        assert!(line.routes_of("X").is_empty());
        line.structures.last_mut().unwrap().routes = vec!["branch".into()];
        assert_eq!(line.routes_of("X"), ["branch"]);
        assert!(
            line.alignment_views()
                .iter()
                .any(|v| v.id == "branch" && v.structures.iter().any(|s| s == "X"))
        );
        // Sections follow their structures: one from main into the branch
        // is on both.
        let (sections, _) = line.wire_routes();
        assert!(sections.values().any(|r| r == &["branch", "main"]));
    }

    #[test]
    fn a_line_of_version_3_gets_points_of_their_own() {
        // Two alignments meeting at T3 (each with its own copy of the
        // point), the second on two routes; a point with its own route.
        let mut line = crate::tests::example();
        let t3 = line.structure("T3").unwrap().position;
        let t7 = line.structure("T7").unwrap().position;
        let old = |p: Point, s: Option<&str>| OldPoint {
            structure: s.map(str::to_owned),
            ..OldPoint::free(p)
        };
        let main_pts = line.points_of(line.alignment_by_id("main").unwrap());
        line.routes.push(Route::new("other", "Other"));
        line.routes.push(Route::new("third", "Third"));
        line.alignment_points.clear();
        let mut main = Alignment::new("main", "", Vec::new());
        main.legacy = Some((
            vec!["main".into()],
            main_pts.iter().map(|p| old(p.position, None)).collect(),
        ));
        let mut branch = Alignment::new("branch", "", Vec::new());
        let mut end = old(t7, Some("T7"));
        end.routes = Some(vec!["branch".into(), "third".into()]);
        branch.legacy = Some((
            vec!["branch".into(), "other".into()],
            vec![old(t3, Some("T3")), end],
        ));
        line.alignments = vec![main, branch];
        line.version = 3;
        line.upgrade_routes();
        line.validate().unwrap();
        let ids: Vec<&str> = line.alignments.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, ["main", "branch", "branch (other)"]);
        assert_eq!(line.alignments[2].route, "other");
        // T3's point is shared: one point, on all three alignments.
        let p3 = line
            .alignment_points
            .iter()
            .find(|p| p.structure.as_deref() == Some("T3"))
            .unwrap();
        assert_eq!(line.point_alignments(&p3.id).len(), 3);
        assert_eq!(line.point_routes(&p3.id), ["branch", "main", "other"]);
        assert_eq!(line.routes_of("T3"), ["branch", "main", "other"]);
        // T7's own routes went to the structure.
        assert_eq!(line.routes_of("T7"), ["branch", "third"]);
    }

    #[test]
    fn deleting_a_point_takes_it_off_every_alignment() {
        let mut line = crate::tests::example();
        let shared = line
            .alignment_points
            .iter()
            .find(|p| line.point_alignments(&p.id).len() > 1)
            .unwrap()
            .id
            .clone();
        let before: Vec<Vec<String>> = line.alignments.iter().map(|a| a.points.clone()).collect();
        assert!(line.delete_alignment_point(&shared));
        for (a, b) in line.alignments.iter().zip(&before) {
            let kept: Vec<String> = b.iter().filter(|p| **p != shared).cloned().collect();
            assert_eq!(a.points, kept);
        }
        assert!(line.alignment_point(&shared).is_none());
        line.validate().unwrap();
    }

    #[test]
    fn an_alignment_needs_its_route_and_a_point_may_wait_alone() {
        let mut line = crate::tests::example();
        line.alignments
            .push(Alignment::new("alone", "main", Vec::new()));
        line.validate().unwrap();
        // A point may wait on no alignment.
        line.alignment_points
            .push(AlignmentPoint::free("Q", [0.0, 0.0, 0.0]));
        line.validate().unwrap();
        line.alignments.last_mut().unwrap().points.push("Q".into());
        line.validate().unwrap();
        let v = line.alignment_views();
        let alone = v.iter().find(|a| a.id == "alone").unwrap();
        assert_eq!(alone.centreline(&line).len(), 1);
        line.alignments.last_mut().unwrap().route = "nowhere".into();
        assert!(
            line.validate()
                .unwrap_err()
                .to_string()
                .contains("unknown route")
        );
    }

    /// The plane across an alignment (2026-10-31, shared by the
    /// cross-section panels and the fields' cuts): perpendicular to it,
    /// along the bisector at an angle point, the station held within it.
    #[test]
    fn the_plane_at_a_station() {
        let a = 30f64.to_radians();
        let c = [
            [0.0, 0.0, 0.0],
            [100.0, 0.0, 0.0],
            [100.0 + 100.0 * a.cos(), 100.0 * a.sin(), 0.0],
        ];
        let p = plane_at(&c, 50.0).unwrap();
        assert!(!p.angle_point);
        assert_eq!(p.plane.origin, [50.0, 0.0]);
        assert_eq!(p.plane.ahead, [1.0, 0.0]);
        assert_eq!(p.plane.right(), [0.0, -1.0]);
        let p = plane_at(&c, 100.0).unwrap();
        assert!(p.angle_point);
        let h = 15f64.to_radians();
        assert!((p.plane.ahead[0] - h.cos()).abs() < 1e-12);
        assert!((p.plane.ahead[1] - h.sin()).abs() < 1e-12);
        let p = plane_at(&c, 500.0).unwrap();
        assert!((p.station - 200.0).abs() < 1e-9 && (p.length - 200.0).abs() < 1e-9);
        assert!(plane_at(&c[..1], 0.0).is_none());
    }
}
