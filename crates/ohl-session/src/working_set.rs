// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The working set of a client of a country server (ADR-0013, phase 6):
//! what a user picks to work on, snapped out to whole tension sections,
//! and the **partial replica** that holds it on the user's computer, fed
//! by the server with the rows that change (never a copy of the whole
//! line). Nothing here changes what a project file holds or how the
//! desktop works alone: a replica is a project file holding a part of a
//! line ([`mod@crate::part`]) with a few meta keys more.
//!
//! **Picking** ([`Pick`], decided 2026-11-16): whole routes; a part of a
//! route by station range or from one structure to another; an area drawn
//! on the map (a polygon). [`Session::extent_of`] works out the
//! [`Extent`] on the session holding the whole model (the server):
//!
//! - a part (a station range, two structures, an area) takes **every
//!   section with a span in it, whole** — a section is solved whole — and
//!   the structures they hang on. Other sections on those structures with
//!   no span in it (circuits straining elsewhere) are not in it (taking
//!   them, again and again, grew a third of a route to the whole route on
//!   the synthetic country): they come as context, said in the notes;
//! - with them the jumpers at its structures or tapped on its sections,
//!   the spacers on its sections and the alignment points tied to its
//!   structures; a whole route takes every object of the route;
//! - the **context** (in the replica, read-only): what solving each of
//!   its sections alone reads (every section and jumper on its
//!   structures, its spacers' sections, the alignments within 500 m: so
//!   its sections solve as on the whole line, and each of its structures
//!   carries all its wires); what the working set refers to, all the way
//!   (another route's section ending at a jumper, a structure's routes);
//!   the routes it is on with their alignments and points (the stations
//!   need them: a point tied to a structure brings that structure too);
//!   the line's settings and library files;
//! - the **perimeter** (O17's C4, the one country-wide model's item 6;
//!   decided 2026-12-09: "in a perimeter of at least 100m (variable value)
//!   and minimum one full section"): every other section with a span
//!   within [`PERIMETER_M`] (a network's setting, never less) of a span or
//!   structure of the working set, **whole** (a section runs from tension
//!   structure to tension structure: the full section beyond a meeting
//!   point), with what solving it reads — a crossing's or a parallel's
//!   wires solved whole beside the working set — and what the sections of
//!   a route picked whole read beyond it (a jumper hanging on a jumper).
//!   Read-only in the replica,
//!   listed apart ([`Extent::near`]) so that a server may leave it out
//!   when its user may not see all of it; the routes the context meets are
//!   named ([`ExtentSummary::met`]), each with its own parameters (its
//!   route object).
//!
//! **The replica** is written by [`Session::write_working_set`]: the rows
//! of the extent as the server holds them (their JSON and their places,
//! so the replica's order is the server's), the working set noted
//! (`part`), the objects outside it using its structures noted
//! (`part_users`, the rules of shared towers), and the network's keys.
//! **Fed by rows** ([`Rows`]): after a change of the model the server
//! works the client's extent out again and sends the rows of what changed
//! in it, what came into it and what left it ([`Session::rows_for`]); a
//! replica joining again sends what it holds, each object with a hash of
//! its JSON ([`object_hash`]), and gets only what differs
//! ([`Session::rows_against`]). The replica takes them as they are
//! ([`Session::take_rows`]: the server has validated them; no cascade, the
//! part's own refusals do not apply).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

use ohl_line::index::Of;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::in_place::{kind_of, of_kind};
use crate::part::{PART_KEY, PartSummary};
pub use crate::places::Reach;
use crate::shared::{PART_USERS_KEY, User};
use crate::{Applied, Command, Kind, Role, Session, SessionError, refused};

/// The `ols_meta` key of a replica holding its picks and its name (JSON,
/// [`WorkingSetSpec`]).
pub const WORKING_SET_KEY: &str = "network.working_set";

/// The perimeter around a working set within which other routes' sections
/// are taken in read-only, m: the default and the least a network may set
/// (O17's C4; "at least 100m (variable value)" read as both, decided
/// 2026-12-09).
pub const PERIMETER_M: f64 = 100.0;

/// A pick of a working set (decided 2026-11-16).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "pick", rename_all = "snake_case")]
pub enum Pick {
    /// A whole route.
    Route {
        /// The route's id.
        route: String,
    },
    /// A part of a route by station range (m, along `alignment`, else the
    /// route's first alignment).
    Stations {
        /// The route's id.
        route: String,
        /// The alignment the stations are along (none: the route's first).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        alignment: Option<String>,
        /// From station, m.
        from: f64,
        /// To station, m.
        to: f64,
    },
    /// A part of a route from one structure to another (both on it).
    Structures {
        /// The route's id.
        route: String,
        /// The first structure.
        from: String,
        /// The last structure.
        to: String,
    },
    /// An area drawn on the map: a polygon in plan (x, y), three corners
    /// or more.
    Area {
        /// Its corners, in order.
        polygon: Vec<[f64; 2]>,
    },
}

/// The routes `picks` name by an id that is another now (`to`) named by
/// the new one; whether any was.
pub fn picks_follow(picks: &mut [Pick], to: &dyn Fn(&str) -> Option<String>) -> bool {
    let mut any = false;
    for p in picks {
        if let Pick::Route { route } | Pick::Stations { route, .. } | Pick::Structures { route, .. } =
            p
            && let Some(now) = to(route)
        {
            *route = now;
            any = true;
        }
    }
    any
}

impl Pick {
    /// In words.
    pub fn describe(&self) -> String {
        match self {
            Pick::Route { route } => format!("route {route}"),
            Pick::Stations {
                route, from, to, ..
            } => format!("route {route} from station {from:.0} m to {to:.0} m"),
            Pick::Structures { route, from, to } => {
                format!("route {route} from structure {from} to {to}")
            }
            Pick::Area { polygon } => format!("an area of {} corners", polygon.len()),
        }
    }
}

/// A working set as it is saved and asked for: its picks, on one model.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct WorkingSetSpec {
    /// Its name when saved (empty: not saved).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The model (line) it is on.
    pub model: String,
    /// What was picked.
    pub picks: Vec<Pick>,
}

/// What a working set holds of one route, snapped.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RouteExtent {
    /// The route.
    pub route: String,
    /// Picked whole.
    pub whole: bool,
    /// The alignment its stations are along (the route's first).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alignment: Option<String>,
    /// The first and last stations of the working set's structures on it,
    /// m.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<f64>,
    /// See `from`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<f64>,
    /// The structures at those stations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first: Option<String>,
    /// See `first`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<String>,
    /// The working set's structures on it.
    pub structures: usize,
    /// Their places in plan, in station order (to draw the extent).
    pub outline: Vec<[f64; 2]>,
}

/// A working set in numbers, to show before it is confirmed.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ExtentSummary {
    /// By route.
    pub routes: Vec<RouteExtent>,
    /// Structures of the working set.
    pub structures: usize,
    /// Sections.
    pub sections: usize,
    /// Jumpers.
    pub jumpers: usize,
    /// Spacers.
    pub spacers: usize,
    /// Objects of the context (read-only in the replica).
    pub context: usize,
    /// The perimeter the context was taken within, m (0: none).
    #[serde(default)]
    pub perimeter_m: f64,
    /// Sections taken in by the perimeter alone (whole, read-only).
    #[serde(default)]
    pub perimeter_sections: usize,
    /// The routes the context meets that were not picked (read-only, each
    /// on its own parameters).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub met: Vec<String>,
    /// The working set's structures' bounds in plan (x0, y0, x1, y1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounds: Option<[f64; 4]>,
    /// What the snapping did, in words.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

impl ExtentSummary {
    /// The elements of `wanted` counted.
    fn count(&mut self, wanted: &BTreeSet<(Kind, String)>) {
        for (k, _) in wanted {
            match k {
                Kind::Structure => self.structures += 1,
                Kind::Section => self.sections += 1,
                Kind::Jumper => self.jumpers += 1,
                Kind::Spacer => self.spacers += 1,
                _ => {}
            }
        }
    }
}

/// The routes' parts ([`Look::route_part`]) kept between changes: each
/// worked out when a set first needs it, and again after a change that may
/// reach it ([`RouteParts::follow`]).
#[derive(Debug, Clone, Default)]
pub struct RouteParts {
    of: BTreeMap<String, RoutePart>,
    /// Those they are worked out with (their bits).
    perimeters: BTreeSet<u64>,
    /// What solving the sections within a perimeter reads, with all that
    /// refers to: of the sets put together since the last change, the
    /// sections the same sets take in together.
    near: Vec<Near>,
}

/// Sections within a perimeter, and what solving them reads.
#[derive(Debug, Clone)]
struct Near {
    sections: Vec<String>,
    reads: Vec<(Kind, String)>,
}

/// What a change may reach of the routes' parts ([`Look::touched`]).
#[derive(Debug, Clone, Default)]
pub struct Touched {
    /// The objects changed, what they refer to, and what is on other
    /// routes with a structure that is.
    keys: BTreeSet<(Kind, String)>,
    /// The routes on which something changed.
    routes: BTreeSet<String>,
    /// The sections that lie elsewhere now, and their bounds in plan.
    sections: BTreeSet<String>,
    boxes: Vec<[f64; 4]>,
    /// The bounds of the alignments whose bounds changed, before and
    /// after.
    ways: Vec<[f64; 4]>,
}

/// Bounds in plan (x0, y0, x1, y1) around `points`.
fn box_of(points: impl Iterator<Item = [f64; 2]>) -> Option<[f64; 4]> {
    points.map(|p| [p[0], p[1], p[0], p[1]]).reduce(box_with)
}

/// The bounds around both.
fn box_with(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

/// Whether two bounds come within `d` m of each other in x and in y (with
/// a rounding).
fn boxes_near(a: [f64; 4], b: [f64; 4], d: f64) -> bool {
    let d = d + 1e-3;
    a[0] <= b[2] + d && b[0] <= a[2] + d && a[1] <= b[3] + d && b[1] <= a[3] + d
}

impl RouteParts {
    /// After a change: the parts it may reach forgotten (all: `touched`
    /// not known).
    pub fn follow(&mut self, touched: Option<&Touched>) {
        self.near.clear();
        match touched {
            Some(t) => {
                let widest = (self.perimeters.iter())
                    .map(|p| f64::from_bits(*p))
                    .fold(0.0, f64::max);
                self.of.retain(|r, p| !p.reached(r, t, widest));
            }
            None => self.of.clear(),
        }
    }

    /// Of `routes`, those to work out for sets of `perimeters`
    /// ([`Look::route_part`] with the perimeters given back).
    pub fn missing(
        &mut self,
        routes: &BTreeSet<String>,
        perimeters: &[f64],
    ) -> (Vec<String>, Vec<f64>) {
        let known = self.perimeters.len();
        self.perimeters
            .extend(perimeters.iter().map(|p| p.to_bits()));
        if self.perimeters.len() > known {
            self.of.clear();
        }
        (
            (routes.iter())
                .filter(|r| !self.of.contains_key(*r))
                .cloned()
                .collect(),
            self.perimeters.iter().map(|p| f64::from_bits(*p)).collect(),
        )
    }

    /// Keeps `part` of route `route`.
    pub fn keep(&mut self, route: String, part: RoutePart) {
        self.of.insert(route, part);
    }

    /// The sections within `perimeter` of one of the routes of `routes` that
    /// none of them brings.
    fn found(&self, routes: &[&RoutePart], perimeter: f64) -> Option<Vec<String>> {
        let mut found: BTreeSet<&String> = BTreeSet::new();
        for p in routes {
            let (_, w) = (p.within.iter()).find(|(b, _)| *b == perimeter.to_bits())?;
            found.extend(w);
        }
        Some(
            (found.into_iter())
                .filter(|id| {
                    let key = (Kind::Section, (*id).clone());
                    !(routes.iter()).any(|p| p.context.binary_search(&key).is_ok())
                })
                .cloned()
                .collect(),
        )
    }

    /// The parts kept, by route (tests).
    pub fn iter(&self) -> impl Iterator<Item = (&String, &RoutePart)> {
        self.of.iter()
    }
}

impl RoutePart {
    /// Whether a change of `t` may alter it (`widest`: the largest
    /// perimeter it is worked out with):
    ///
    /// - something on its route changed;
    /// - it holds an object changed, or one a changed object refers to
    ///   now (what a part holds is found from its route's objects by what
    ///   refers to them and what they refer to: a new object comes in
    ///   through one held already), or one that used a structure of it;
    /// - a section that lies elsewhere now was within a perimeter of it,
    ///   or may be (by the bounds);
    /// - an alignment's bounds changed that come within
    ///   [`crate::interest::SOLVE_NEAR`] of what it holds, or did.
    fn reached(&self, route: &str, t: &Touched, widest: f64) -> bool {
        let holds = |k: &(Kind, String)| {
            self.context.binary_search(k).is_ok() || self.reads.binary_search(k).is_ok()
        };
        t.routes.contains(route)
            || t.keys.iter().any(holds)
            || (self.users.iter())
                .any(|(_, u)| u.iter().any(|u| t.keys.contains(&(u.kind, u.id.clone()))))
            || widest > 0.0
                && ((self.within.iter()).any(|(_, w)| w.iter().any(|id| t.sections.contains(id)))
                    || self
                        .own_box
                        .is_some_and(|b| t.boxes.iter().any(|x| boxes_near(b, *x, widest)))
                    || self.all_box.is_some_and(|b| {
                        (t.ways.iter()).any(|x| boxes_near(b, *x, crate::interest::SOLVE_NEAR))
                    }))
    }
}

/// What one route brings to a working set holding it whole
/// ([`Look::route_part`]).
#[derive(Debug, Clone, PartialEq)]
pub struct RoutePart {
    /// The line objects on it.
    wanted: Vec<(Kind, String)>,
    /// They, and what they refer to, all the way.
    context: Vec<(Kind, String)>,
    /// What solving its sections reads besides (with a perimeter).
    reads: Vec<(Kind, String)>,
    /// The sections within each perimeter (its bits) that are not in
    /// `context`.
    within: Vec<(u64, Vec<String>)>,
    /// The users of its structures that are not in `context`.
    users: BTreeMap<String, Vec<User>>,
    extent: RouteExtent,
    bounds: Option<[f64; 4]>,
    /// Around its structures and those of its sections; and around every
    /// structure it holds.
    own_box: Option<[f64; 4]>,
    all_box: Option<[f64; 4]>,
}

/// A working set worked out on the whole model.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Extent {
    /// The line objects of the working set (editable).
    pub wanted: BTreeSet<(Kind, String)>,
    /// What the replica holds: the working set, its context, the line's
    /// settings and its library files.
    pub keep: BTreeSet<(Kind, String)>,
    /// The objects of `keep` that are there only by the perimeter (other
    /// routes' sections within it and what solving them reads).
    pub near: BTreeSet<(Kind, String)>,
    /// In numbers.
    pub summary: ExtentSummary,
}

/// An object as the server holds it, sent to a replica.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Row {
    /// Its kind.
    pub kind: Kind,
    /// Its id.
    pub id: String,
    /// Its place among its kind (the server's).
    pub ord: i64,
    /// Its JSON.
    pub value: Value,
}

/// What a replica takes to follow the server ([`Session::take_rows`]).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Rows {
    /// Objects new or changed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub puts: Vec<Row>,
    /// Objects gone, or out of the extent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deletes: Vec<(Kind, String)>,
    /// The working set, when it changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wanted: Option<Vec<(Kind, String)>>,
    /// The objects outside the replica using its structures, when they
    /// changed (`part_users`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub users: Option<BTreeMap<String, Vec<User>>>,
}

impl Rows {
    /// Nothing to take.
    pub fn is_empty(&self) -> bool {
        self.puts.is_empty()
            && self.deletes.is_empty()
            && self.wanted.is_none()
            && self.users.is_none()
    }
}

/// What a replica holds ([`Session::replica_of`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Replica {
    /// Its objects, as the server holds them.
    pub rows: Vec<Row>,
    /// Its working set.
    pub wanted: Vec<(Kind, String)>,
    /// The objects outside it using its structures (`part_users`).
    pub users: BTreeMap<String, Vec<User>>,
}

/// A route's alignments and structures, to pick a part of it
/// ([`Session::route_detail`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RouteDetail {
    /// The route.
    pub route: String,
    /// Its name.
    pub name: String,
    /// Its alignments, in the line's order (stations along the first).
    pub alignments: Vec<AlignmentLength>,
    /// Its structures, in station order (those without a station last).
    pub structures: Vec<StructureStation>,
}

/// An alignment and its length in plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlignmentLength {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its length in plan, m.
    pub length: f64,
}

/// A structure of a route and its station.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StructureStation {
    /// Its id.
    pub id: String,
    /// Its station along the route's first alignment, m (none: the route
    /// has no alignment of two points).
    pub station: Option<f64>,
    /// Its place in plan.
    pub position: [f64; 2],
}

/// [`object_hash`] of a value kept: of its text (the same text).
pub fn object_hash_of(value: &crate::Json) -> u64 {
    ohl_core::text::fnv1a(value.text().as_bytes())
}

/// A hash of an object's JSON (64-bit FNV-1a of its text as serde writes
/// it): what a replica joining again says it holds.
pub fn object_hash(value: &Value) -> u64 {
    let text = serde_json::to_string(value).unwrap_or_default();
    ohl_core::text::fnv1a(text.as_bytes())
}

// Whether plan point `p` is inside polygon `poly` (even-odd).
use ohl_core::geometry::point_in_polygon as inside;

/// Whether plan segments `a`–`b` and `c`–`d` cross or touch.
fn touch_or_cross(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    let o = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| {
        (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    };
    let (d1, d2, d3, d4) = (o(c, d, a), o(c, d, b), o(a, b, c), o(a, b, d));
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
        && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
    {
        return true;
    }
    let on = |p: [f64; 2], q: [f64; 2], r: [f64; 2], v: f64| {
        v == 0.0
            && r[0] >= p[0].min(q[0])
            && r[0] <= p[0].max(q[0])
            && r[1] >= p[1].min(q[1])
            && r[1] <= p[1].max(q[1])
    };
    on(c, d, a, d1) || on(c, d, b, d2) || on(a, b, c, d3) || on(a, b, d, d4)
}

/// A segment touching a polygon: an end inside, or crossing an edge.
fn segment_in(poly: &[[f64; 2]], a: [f64; 2], b: [f64; 2]) -> bool {
    if inside(poly, a) || inside(poly, b) {
        return true;
    }
    let n = poly.len();
    (0..n).any(|i| touch_or_cross(a, b, poly[i], poly[(i + 1) % n]))
}

/// The distance in plan from point `p` to segment `a`–`b`.
fn point_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}

/// The distance in plan between segments `a`–`b` and `c`–`d` (0 where
/// they cross or touch).
fn segment_distance(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> f64 {
    if touch_or_cross(a, b, c, d) {
        return 0.0;
    }
    point_segment(a, c, d)
        .min(point_segment(b, c, d))
        .min(point_segment(c, a, b))
        .min(point_segment(d, a, b))
}

/// An object the solving of a section reads.
type Read = (Of, String);

/// The sections with a span within `perimeter` m of a span of `sections`
/// or of a structure of `structures` (in plan), other than those and those
/// `held` already: whole sections, by id (O17's C4).
fn sections_within(
    cands: &crate::places::Candidates<'_>,
    index: &ohl_line::index::LineIndex,
    line: &ohl_line::Line,
    sections: &BTreeSet<String>,
    structures: &BTreeSet<String>,
    perimeter: f64,
    held: &dyn Fn(&str) -> bool,
) -> Vec<String> {
    let position = |id: &str| index.structure(line, id).map(|s| xy(&s.position));
    let spans_of = |id: &str| -> Vec<([f64; 2], [f64; 2])> {
        let Some(s) = index.section(line, id) else {
            return Vec::new();
        };
        let pts: Vec<Option<[f64; 2]>> = s.points.iter().map(|p| position(&p.structure)).collect();
        pts.windows(2)
            .filter_map(|w| Some((w[0]?, w[1]?)))
            .collect()
    };
    // The working set's segments (a lone structure: a point), one group
    // per section or structure: each group asks the place index once. The
    // wires over the same structures are one group, and a structure at the
    // end of a span of theirs is none (what is near it is near the span).
    let mut seen: HashSet<Vec<[[u64; 2]; 2]>> = HashSet::new();
    let mut ends: HashSet<[u64; 2]> = HashSet::new();
    let bits = |p: [f64; 2]| p.map(f64::to_bits);
    let mut groups: Vec<Vec<([f64; 2], [f64; 2])>> = Vec::new();
    for id in sections {
        let spans = spans_of(id);
        if spans.is_empty() {
            continue;
        }
        if seen.insert(spans.iter().map(|(a, b)| [bits(*a), bits(*b)]).collect()) {
            ends.extend(spans.iter().flat_map(|(a, b)| [bits(*a), bits(*b)]));
            groups.push(spans);
        }
    }
    groups.extend(
        (structures.iter())
            .filter_map(|id| position(id))
            .filter(|p| !ends.contains(&bits(*p)))
            .map(|p| vec![(p, p)]),
    );
    let mut found: BTreeSet<String> = BTreeSet::new();
    for group in &groups {
        let mut b = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        for (p, q) in group {
            b = [
                b[0].min(p[0]).min(q[0]),
                b[1].min(p[1]).min(q[1]),
                b[2].max(p[0]).max(q[0]),
                b[3].max(p[1]).max(q[1]),
            ];
        }
        for id in cands.sections_near(b, perimeter) {
            if sections.contains(&id) || found.contains(&id) || held(&id) {
                continue;
            }
            let near = spans_of(&id).iter().any(|(c, d)| {
                group.iter().any(|(a, b)| {
                    // Bounds first: boxes farther apart than the
                    // perimeter are not near.
                    let gap_x =
                        (a[0].min(b[0]) - c[0].max(d[0])).max(c[0].min(d[0]) - a[0].max(b[0]));
                    let gap_y =
                        (a[1].min(b[1]) - c[1].max(d[1])).max(c[1].min(d[1]) - a[1].max(b[1]));
                    gap_x <= perimeter
                        && gap_y <= perimeter
                        && segment_distance(*a, *b, *c, *d) <= perimeter
                })
            });
            if near {
                found.insert(id);
            }
        }
    }
    found.into_iter().collect()
}

fn xy(p: &[f64; 3]) -> [f64; 2] {
    [p[0], p[1]]
}

/// `work` on each of `items`, on as many threads as the computer has
/// cores (eight at most), all done when it returns.
pub fn side_by_side<T: Send>(items: &mut [T], work: impl Fn(&mut T) + Sync) {
    let threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(8)
        .min(items.len());
    if threads < 2 {
        items.iter_mut().for_each(work);
        return;
    }
    let left = std::sync::Mutex::new(items.iter_mut());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let next = left.lock().expect("not poisoned").next();
                    match next {
                        Some(x) => work(x),
                        None => break,
                    }
                }
            });
        }
    });
}

/// The kinds a replica keeps whole (not part of the line): the settings,
/// the library files and the settings kept as objects.
const KEPT_WHOLE: [Kind; 6] = [
    Kind::Meta,
    Kind::Library,
    Kind::System,
    Kind::Circuit,
    Kind::StructureGroup,
    Kind::CircuitStart,
];

/// Whether a replica keeps every object of `kind` (`KEPT_WHOLE`).
pub fn kept_whole(kind: Kind) -> bool {
    KEPT_WHOLE.contains(&kind)
}

/// The structures of `wanted`.
fn structures_of(wanted: &BTreeSet<(Kind, String)>) -> impl Iterator<Item = &(Kind, String)> {
    wanted
        .range((Kind::Structure, String::new())..)
        .take_while(|(k, _)| *k == Kind::Structure)
}

/// The line worked on of a session, to work out working sets from it
/// ([`Session::look`]): nothing of it changes meanwhile, so several may be
/// worked out side by side.
#[derive(Clone, Copy)]
pub struct Look<'a> {
    line: &'a ohl_line::Line,
    index: &'a ohl_line::index::LineIndex,
    /// None: the whole scan (every object looked at, the tests').
    places: Option<&'a crate::places::PlaceIndex>,
    objects: &'a BTreeMap<(Kind, String), crate::Object>,
}

impl Look<'_> {
    fn routes_of(&self) -> crate::shared::RouteOf<'_> {
        match self.places {
            Some(p) => crate::shared::RouteOf::new(self.line, self.index, p),
            None => crate::shared::RouteOf::fresh(self.line, self.index),
        }
    }

    /// The polyline of a route's alignment (given, else its first).
    fn polyline(
        &self,
        route: &str,
        alignment: Option<&str>,
    ) -> Result<(String, Vec<[f64; 3]>), SessionError> {
        let a = self
            .line
            .alignments
            .iter()
            .find(|a| a.route == route && alignment.is_none_or(|x| x == a.id))
            .ok_or_else(|| {
                refused(match alignment {
                    Some(a) => format!("route {route} has no alignment {a}"),
                    None => format!("route {route} has no alignment"),
                })
            })?;
        let points: Vec<[f64; 3]> = a
            .points
            .iter()
            .filter_map(|p| self.index.alignment_point(self.line, p).map(|p| p.position))
            .collect();
        if points.len() < 2 {
            return Err(refused(format!(
                "alignment {} has fewer than two points: no stations",
                a.id
            )));
        }
        Ok((a.id.clone(), points))
    }

    /// The station of structure `id` along a polyline.
    fn station(&self, poly: &[[f64; 3]], id: &str) -> Option<f64> {
        self.index
            .structure(self.line, id)
            .map(|s| ohl_line::route::project(poly, s.position).0)
    }

    /// `keep` with every object a replica keeps whole ([`kept_whole`]).
    fn keep_settings(&self, keep: &mut BTreeSet<(Kind, String)>) {
        for kind in KEPT_WHOLE {
            keep.extend(
                self.objects
                    .range((kind, String::new())..)
                    .take_while(|((k, _), _)| *k == kind)
                    .map(|(key, _)| key.clone()),
            );
        }
    }

    /// The bounds in plan of the structures of `wanted`.
    fn bounds(&self, wanted: &BTreeSet<(Kind, String)>) -> Option<[f64; 4]> {
        let mut bounds: Option<[f64; 4]> = None;
        for (_, id) in structures_of(wanted) {
            if let Some(p) = self.index.structure(self.line, id).map(|s| xy(&s.position)) {
                let b = bounds.get_or_insert([p[0], p[1], p[0], p[1]]);
                *b = [
                    b[0].min(p[0]),
                    b[1].min(p[1]),
                    b[2].max(p[0]),
                    b[3].max(p[1]),
                ];
            }
        }
        bounds
    }

    /// What working set `wanted` holds of route `r`.
    fn route_extent(
        &self,
        r: &str,
        whole: bool,
        wanted: &BTreeSet<(Kind, String)>,
        routes_of: &crate::shared::RouteOf<'_>,
    ) -> RouteExtent {
        let ours: Vec<&String> = match self.places {
            Some(p) => p
                .on_route(r)
                .filter(|id| wanted.contains(&(Kind::Structure, (*id).clone())))
                .collect(),
            None => structures_of(wanted)
                .map(|(_, id)| id)
                .filter(|id| routes_of.on(Kind::Structure, id, r))
                .collect(),
        };
        let mut e = RouteExtent {
            route: r.to_owned(),
            whole,
            alignment: None,
            from: None,
            to: None,
            first: None,
            last: None,
            structures: ours.len(),
            outline: Vec::new(),
        };
        if let Ok((a, poly)) = self.polyline(r, None) {
            let mut at: Vec<(f64, &String)> = ours
                .iter()
                .filter_map(|id| self.station(&poly, id).map(|s| (s, *id)))
                .collect();
            at.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(y.1)));
            e.alignment = Some(a);
            e.from = at.first().map(|x| x.0);
            e.to = at.last().map(|x| x.0);
            e.first = at.first().map(|x| x.1.clone());
            e.last = at.last().map(|x| x.1.clone());
            e.outline = at
                .iter()
                .filter_map(|(_, id)| self.index.structure(self.line, id))
                .map(|s| xy(&s.position))
                .collect();
        }
        e
    }

    /// [`Session::extent_within`].
    pub fn extent_within(&self, picks: &[Pick], perimeter: f64) -> Extent {
        self.extent(picks, false, perimeter).unwrap_or_default()
    }

    fn extent(&self, picks: &[Pick], strict: bool, perimeter: f64) -> Result<Extent, SessionError> {
        let perimeter = if perimeter.is_finite() {
            perimeter.max(0.0)
        } else {
            0.0
        };
        if picks.is_empty() && strict {
            return Err(refused(
                "pick at least one route, a part of a route or an area",
            ));
        }
        // The place index narrows the objects looked at; each is tested
        // as by the whole scan (see [`crate::places`]).
        let scan = self.places.is_none();
        let none = crate::places::PlaceIndex::default();
        let (line, index) = (self.line, self.index);
        let places = self.places.unwrap_or(&none);
        let routes_of = self.routes_of();
        let on = |kind: Kind, id: &str, route: &str| routes_of.on(kind, id, route);
        let cands = crate::places::Candidates {
            line,
            index,
            places,
            scan,
        };
        let position = |id: &str| index.structure(line, id).map(|s| xy(&s.position));
        let polyline = |route: &str, alignment: Option<&str>| self.polyline(route, alignment);
        let station = |poly: &[[f64; 3]], id: &str| self.station(poly, id);
        let mut whole: BTreeSet<String> = BTreeSet::new();
        let mut routes: BTreeSet<String> = BTreeSet::new();
        let mut seeds: BTreeSet<String> = BTreeSet::new();
        let mut lone: BTreeSet<String> = BTreeSet::new();
        let mut wanted: BTreeSet<(Kind, String)> = BTreeSet::new();
        let mut notes: Vec<String> = Vec::new();
        for pick in picks {
            // A pick that does not hold: refused (`strict`), else left out.
            macro_rules! check {
                ($e:expr) => {
                    match $e {
                        Ok(v) => v,
                        Err(e) => {
                            if strict {
                                return Err(e);
                            }
                            notes.push(format!("{} left out: {e}", pick.describe()));
                            continue;
                        }
                    }
                };
            }
            let route_known = |r: &str| -> Result<(), SessionError> {
                index
                    .position(Of::Route, r)
                    .map(|_| ())
                    .ok_or_else(|| refused(format!("no route {r}")))
            };
            // A station range of a route: the sections with a span in it,
            // its structures without one.
            let mut range = |route: &str, poly: &[[f64; 3]], from: f64, to: f64| {
                let (lo, hi) = (from.min(to), from.max(to));
                for id in cands.sections_on(route) {
                    if !on(Kind::Section, &id, route) {
                        continue;
                    }
                    let Some(s) = index.section(line, &id) else {
                        continue;
                    };
                    let st: Vec<Option<f64>> = s
                        .points
                        .iter()
                        .map(|p| station(poly, &p.structure))
                        .collect();
                    let hit = st.windows(2).any(|w| match (w[0], w[1]) {
                        (Some(a), Some(b)) => a.min(b) <= hi && a.max(b) >= lo,
                        _ => false,
                    }) || st.iter().flatten().any(|x| (lo..=hi).contains(x));
                    if hit {
                        seeds.insert(s.id.clone());
                    }
                }
                for id in cands.structures_on(route) {
                    if on(Kind::Structure, &id, route)
                        && station(poly, &id).is_some_and(|x| (lo..=hi).contains(&x))
                    {
                        lone.insert(id);
                    }
                }
            };
            match pick {
                Pick::Route { route } => {
                    check!(route_known(route));
                    whole.insert(route.clone());
                    routes.insert(route.clone());
                    for (kind, id) in cands.on_route(route) {
                        if on(kind, &id, route) {
                            wanted.insert((kind, id));
                        }
                    }
                }
                Pick::Stations {
                    route,
                    alignment,
                    from,
                    to,
                } => {
                    check!(route_known(route));
                    if !from.is_finite() || !to.is_finite() {
                        check!(Err(refused("give the stations as numbers")));
                    }
                    let (_, poly) = check!(polyline(route, alignment.as_deref()));
                    routes.insert(route.clone());
                    range(route, &poly, *from, *to);
                }
                Pick::Structures { route, from, to } => {
                    check!(route_known(route));
                    for s in [from, to] {
                        if index.position(Of::Structure, s).is_none() {
                            check!(Err(refused(format!("no structure {s}"))));
                        }
                        if !on(Kind::Structure, s, route) {
                            check!(Err(refused(format!(
                                "structure {s} is not on route {route}"
                            ))));
                        }
                    }
                    let (_, poly) = check!(polyline(route, None));
                    let (a, b) = (
                        station(&poly, from).unwrap_or(0.0),
                        station(&poly, to).unwrap_or(0.0),
                    );
                    routes.insert(route.clone());
                    range(route, &poly, a, b);
                    lone.insert(from.clone());
                    lone.insert(to.clone());
                }
                Pick::Area { polygon } => {
                    if polygon.len() < 3 || polygon.iter().flatten().any(|v| !v.is_finite()) {
                        check!(Err(refused("an area needs three corners or more")));
                    }
                    let (sections, structures) = cands.in_area(polygon);
                    for id in sections {
                        let Some(s) = index.section(line, &id) else {
                            continue;
                        };
                        let pts: Vec<Option<[f64; 2]>> =
                            s.points.iter().map(|p| position(&p.structure)).collect();
                        let hit = pts.windows(2).any(|w| match (w[0], w[1]) {
                            (Some(a), Some(b)) => segment_in(polygon, a, b),
                            _ => false,
                        }) || pts.iter().flatten().any(|p| inside(polygon, *p));
                        if hit {
                            routes.extend(routes_of.of(Kind::Section, &id));
                            seeds.insert(id);
                        }
                    }
                    for id in structures {
                        let Some(s) = index.structure(line, &id) else {
                            continue;
                        };
                        if inside(polygon, xy(&s.position)) {
                            routes.extend(routes_of.of(Kind::Structure, &id));
                            lone.insert(id);
                        }
                    }
                }
            }
        }
        // Snapped out: each section with a span in a pick whole, with the
        // structures it hangs on. Other sections on those structures with
        // no span in a pick (other circuits straining elsewhere) are not
        // taken: they would grow a part of a route to the whole route.
        let sections: BTreeSet<String> = seeds;
        let mut structures: BTreeSet<String> = lone;
        for id in &sections {
            if let Some(s) = index.section(line, id) {
                for p in &s.points {
                    structures.insert(p.structure.clone());
                }
            }
        }
        let beside: BTreeSet<&String> = structures
            .iter()
            .flat_map(|t| index.referrers_of(Of::Structure, t, Of::Section))
            .filter(|s| !sections.contains(*s))
            .collect();
        if !beside.is_empty() && whole.len() < routes.len() {
            notes.push(format!(
                "{} other section(s) hang on the working set's structures with no span in it \
                 (circuits straining elsewhere): they come as context, read-only",
                beside.len()
            ));
        }
        for s in &sections {
            wanted.insert((Kind::Section, s.clone()));
            for j in index.referrers_of(Of::Section, s, Of::Jumper) {
                wanted.insert((Kind::Jumper, j.clone()));
            }
            for x in index.referrers_of(Of::Section, s, Of::Spacer) {
                wanted.insert((Kind::Spacer, x.clone()));
            }
        }
        for t in &structures {
            wanted.insert((Kind::Structure, t.clone()));
            for j in index.referrers_of(Of::Structure, t, Of::Jumper) {
                wanted.insert((Kind::Jumper, j.clone()));
            }
            for p in index.referrers_of(Of::Structure, t, Of::AlignmentPoint) {
                wanted.insert((Kind::AlignmentPoint, p.clone()));
            }
        }
        if strict && !wanted.iter().any(|(k, _)| *k != Kind::Route) {
            return Err(refused(format!(
                "{} holds no structure or section",
                picks
                    .iter()
                    .map(Pick::describe)
                    .collect::<Vec<_>>()
                    .join(", ")
            )));
        }
        // The context: what solving each section of the working set alone
        // reads (the other sections and jumpers on its structures, its
        // spacers' sections, the alignments near it: its results are the
        // whole line's, and a structure of the working set carries all its
        // wires); what it refers to, all the way; the routes with their
        // alignments and points; then what those refer to.
        let mut queue: Vec<(Of, String)> = wanted
            .iter()
            .filter_map(|(k, id)| of_kind(*k).map(|of| (of, id.clone())))
            .collect();
        let ours: Vec<String> = sections.iter().cloned().collect();
        queue.extend(crate::interest::solve_reads(
            line,
            index,
            &[],
            &ours,
            &[],
            crate::interest::SOLVE_NEAR,
        ));
        for r in &routes {
            queue.push((Of::Route, r.clone()));
            for a in line.alignments.iter().filter(|a| a.route == *r) {
                queue.push((Of::Alignment, a.id.clone()));
            }
        }
        let mut keep_of: BTreeSet<(Of, String)> = BTreeSet::new();
        self.close(&mut queue, &mut keep_of, &|_| false);
        // The perimeter (C4): other sections with a span within it of the
        // working set's spans and structures, whole, with what solving
        // them reads — after the context, so that what they add is known.
        let mut perimeter_sections = 0usize;
        let mut near_of: BTreeSet<(Of, String)> = BTreeSet::new();
        if perimeter > 0.0 {
            // The working set's own sections and structures (a whole
            // route's are in `wanted` only).
            let of = |kind: Kind| -> BTreeSet<String> {
                wanted
                    .iter()
                    .filter(|(k, _)| *k == kind)
                    .map(|(_, id)| id.clone())
                    .collect()
            };
            let found = sections_within(
                &cands,
                index,
                line,
                &of(Kind::Section),
                &of(Kind::Structure),
                perimeter,
                &|id: &str| keep_of.contains(&(Of::Section, id.to_owned())),
            );
            perimeter_sections = found.len();
            // What a whole route's own sections read comes with it here
            // (a part's is in the context above): it may reach beyond the
            // perimeter (a jumper on a jumper), and a user who may not see
            // it all still opens their route, told what is left out.
            let mut reads = found.clone();
            reads.extend(of(Kind::Section).difference(&sections).cloned());
            if !reads.is_empty() {
                let before = keep_of.clone();
                let mut queue: Vec<(Of, String)> =
                    found.iter().map(|id| (Of::Section, id.clone())).collect();
                queue.extend(crate::interest::solve_reads(
                    line,
                    index,
                    &[],
                    &reads,
                    &[],
                    crate::interest::SOLVE_NEAR,
                ));
                self.close(&mut queue, &mut keep_of, &|_| false);
                near_of = keep_of.difference(&before).cloned().collect();
            }
        }
        let mut keep: BTreeSet<(Kind, String)> = keep_of
            .iter()
            .map(|(of, id)| (kind_of(*of), id.clone()))
            .collect();
        let near: BTreeSet<(Kind, String)> = near_of
            .iter()
            .map(|(of, id)| (kind_of(*of), id.clone()))
            .collect();
        wanted.retain(|k| keep.contains(k));
        self.keep_settings(&mut keep);
        // In numbers, by route.
        let mut summary = ExtentSummary::default();
        summary.count(&wanted);
        summary.bounds = self.bounds(&wanted);
        summary.context = keep.len() - wanted.len();
        summary.perimeter_m = perimeter;
        summary.perimeter_sections = perimeter_sections;
        summary.met = keep
            .iter()
            .filter(|(k, id)| *k == Kind::Route && !routes.contains(id))
            .map(|(_, id)| id.clone())
            .collect();
        for r in &routes {
            let e = self.route_extent(r, whole.contains(r), &wanted, &routes_of);
            if !e.whole
                && let (Some(a), Some(b)) = (e.from, e.to)
            {
                notes.push(format!(
                    "route {r}: snapped out to whole tension sections, stations {a:.0}–{b:.0} m"
                ));
            }
            summary.routes.push(e);
        }
        if perimeter_sections > 0 {
            notes.push(format!(
                "{perimeter_sections} section(s) of other routes within {perimeter:.0} m taken in \
                 whole, read-only, with what solving them reads"
            ));
        }
        summary.notes = notes;
        Ok(Extent {
            wanted,
            keep,
            near,
            summary,
        })
    }

    /// `queue` and everything it refers to, all the way, into `keep_of`
    /// (`known`: held already, with all it refers to).
    fn close(
        &self,
        queue: &mut Vec<(Of, String)>,
        keep_of: &mut BTreeSet<(Of, String)>,
        known: &dyn Fn(&(Of, String)) -> bool,
    ) {
        while let Some(key) = queue.pop() {
            if known(&key)
                || self.index.position(key.0, &key.1).is_none()
                || !keep_of.insert(key.clone())
            {
                continue;
            }
            let Some(item) = self.index.get(self.line, key.0, &key.1) else {
                continue;
            };
            for t in item.targets() {
                let next = match t {
                    ohl_line::index::Target::Object(of, id) => (of, id),
                    ohl_line::index::Target::Point(structure, _) => (Of::Structure, structure),
                };
                if !keep_of.contains(&next) {
                    queue.push(next);
                }
            }
        }
    }

    /// What route `route` brings to a working set holding it whole, with
    /// each of `perimeters` (m): sets of whole routes are put together of
    /// these ([`Look::of_parts`]), a route of several sets worked out once.
    /// `beside`: on several threads. None: no such route.
    pub fn route_part(&self, route: &str, perimeters: &[f64], beside: bool) -> Option<RoutePart> {
        let (line, index) = (self.line, self.index);
        index.position(Of::Route, route)?;
        let none = crate::places::PlaceIndex::default();
        let cands = crate::places::Candidates {
            line,
            index,
            places: self.places.unwrap_or(&none),
            scan: self.places.is_none(),
        };
        let routes_of = self.routes_of();
        let mut wanted: BTreeSet<(Kind, String)> = (cands.on_route(route).into_iter())
            .filter(|(k, id)| routes_of.on(*k, id, route))
            .collect();
        let mut queue: Vec<(Of, String)> = wanted
            .iter()
            .filter_map(|(k, id)| of_kind(*k).map(|of| (of, id.clone())))
            .collect();
        queue.push((Of::Route, route.to_owned()));
        queue.extend(
            (line.alignments.iter())
                .filter(|a| a.route == route)
                .map(|a| (Of::Alignment, a.id.clone())),
        );
        let mut context: BTreeSet<(Of, String)> = BTreeSet::new();
        self.close(&mut queue, &mut context, &|_| false);
        wanted.retain(|(k, _)| of_kind(*k).is_some());
        wanted.retain(|(k, id)| of_kind(*k).is_some_and(|of| index.position(of, id).is_some()));
        let mut reads: BTreeSet<(Of, String)> = BTreeSet::new();
        let mut within = Vec::new();
        if perimeters.iter().any(|p| *p > 0.0) {
            let of = |kind: Kind| -> BTreeSet<String> {
                (wanted.iter())
                    .filter(|(k, _)| *k == kind)
                    .map(|(_, id)| id.clone())
                    .collect()
            };
            let (sections, structures) = (of(Kind::Section), of(Kind::Structure));
            for p in perimeters.iter().filter(|p| **p > 0.0) {
                let found =
                    sections_within(&cands, index, line, &sections, &structures, *p, &|id| {
                        context.contains(&(Of::Section, id.to_owned()))
                    });
                within.push((p.to_bits(), found));
            }
            let own: Vec<String> = sections.into_iter().collect();
            // (Read section by section: the same in pieces.)
            let size = if beside {
                own.len().div_ceil(8).max(16)
            } else {
                own.len().max(1)
            };
            let mut pieces: Vec<(&[String], Vec<Read>)> =
                own.chunks(size).map(|c| (c, Vec::new())).collect();
            side_by_side(&mut pieces, |(c, out)| *out = self.reads(c));
            let mut queue: Vec<(Of, String)> = pieces.into_iter().flat_map(|(_, r)| r).collect();
            self.close(&mut queue, &mut reads, &|k| context.contains(k));
        }
        let users = structures_of(&wanted)
            .map(|(_, id)| {
                let mut u = routes_of.users_outside(id, &BTreeSet::new());
                u.retain(|u| {
                    of_kind(u.kind).is_none_or(|of| !context.contains(&(of, u.id.clone())))
                });
                (id.clone(), u)
            })
            .filter(|(_, u)| !u.is_empty())
            .collect();
        let kinds = |of: BTreeSet<(Of, String)>| -> Vec<(Kind, String)> {
            let mut v: Vec<(Kind, String)> =
                of.into_iter().map(|(of, id)| (kind_of(of), id)).collect();
            v.sort_unstable();
            v
        };
        let position = |id: &String| index.structure(line, id).map(|s| xy(&s.position));
        let own_box = box_of((wanted.iter()).flat_map(|(k, id)| {
            match k {
                Kind::Structure => position(id).into_iter().collect(),
                Kind::Section => (index.section(line, id).into_iter())
                    .flat_map(|s| s.points.iter().filter_map(|p| position(&p.structure)))
                    .collect::<Vec<_>>(),
                _ => Vec::new(),
            }
        }));
        let all_box = box_of(
            (context.iter().chain(&reads))
                .filter(|(of, _)| *of == Of::Structure)
                .filter_map(|(_, id)| position(id)),
        );
        Some(RoutePart {
            extent: self.route_extent(route, true, &wanted, &routes_of),
            bounds: self.bounds(&wanted),
            wanted: wanted.into_iter().collect(),
            context: kinds(context),
            reads: kinds(reads),
            within,
            users,
            own_box,
            all_box,
        })
    }

    /// [`Session::object_refs`], the session only read.
    pub fn object_refs(&self, kind: Kind, id: &str) -> Vec<(Kind, String, Option<u32>)> {
        crate::interest::refs_in(self.line, self.index, kind, id)
    }

    /// What solving each of `sections` alone reads.
    fn reads(&self, sections: &[String]) -> Vec<Read> {
        crate::interest::solve_reads(
            self.line,
            self.index,
            &[],
            sections,
            &[],
            crate::interest::SOLVE_NEAR,
        )
        .into_iter()
        .collect()
    }

    /// Works out for `parts`, once each, what the sections within the
    /// perimeters of `sets` (whole routes, a perimeter) read: the sets put
    /// together after ([`Look::of_parts`]) share them.
    pub fn near_reads(&self, parts: &mut RouteParts, sets: &[(&[Pick], f64)]) {
        // Each section with the sets that take it in: those of the same
        // sets read together (one by one, what is made anew for each
        // reading took most of the time).
        let mut by: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (n, (picks, perimeter)) in sets.iter().enumerate().filter(|(_, x)| x.1 > 0.0) {
            let routes: Vec<&RoutePart> = (picks.iter())
                .filter_map(|p| match p {
                    Pick::Route { route } => parts.of.get(route),
                    _ => None,
                })
                .collect();
            for id in parts.found(&routes, *perimeter).into_iter().flatten() {
                by.entry(id).or_default().push(n);
            }
        }
        let mut together: BTreeMap<Vec<usize>, Vec<String>> = BTreeMap::new();
        for (id, of) in by {
            together.entry(of).or_default().push(id);
        }
        parts.near = (together.values())
            .flat_map(|ids| ids.chunks(200))
            .map(|c| Near {
                sections: c.to_vec(),
                reads: Vec::new(),
            })
            .collect();
        side_by_side(&mut parts.near, |n| {
            let mut queue = self.reads(&n.sections);
            queue.extend(n.sections.iter().map(|id| (Of::Section, id.clone())));
            let mut of = BTreeSet::new();
            self.close(&mut queue, &mut of, &|_| false);
            n.reads = of.into_iter().map(|(of, id)| (kind_of(of), id)).collect();
        });
    }

    /// The working set of `picks`, whole routes all of them, with the users
    /// of its structures: as [`Look::extent_within`] and
    /// [`Look::extent_users`] give them, put together of its routes'
    /// `parts` (those missing: no such route). None: another pick, or a
    /// perimeter the parts were not worked out with.
    pub fn of_parts(
        &self,
        picks: &[Pick],
        perimeter: f64,
        parts: &RouteParts,
    ) -> Option<(Extent, BTreeMap<String, Vec<User>>)> {
        let mut notes: Vec<String> = Vec::new();
        let mut routes: BTreeMap<&String, &RoutePart> = BTreeMap::new();
        for pick in picks {
            let Pick::Route { route } = pick else {
                return None;
            };
            match parts.of.get(route) {
                Some(p) => {
                    routes.insert(route, p);
                }
                None => notes.push(format!(
                    "{} left out: {}",
                    pick.describe(),
                    refused(format!("no route {route}"))
                )),
            }
        }
        // Sorted, each once.
        let union = |of: &dyn Fn(&'_ RoutePart) -> &'_ [(Kind, String)]| {
            let mut v: Vec<&(Kind, String)> = Vec::new();
            for p in routes.values() {
                v.extend(of(p));
            }
            v.sort_unstable();
            v.dedup();
            v
        };
        let wanted: BTreeSet<(Kind, String)> = union(&|p| &p.wanted).into_iter().cloned().collect();
        let context = union(&|p| &p.context);
        let mut keep: BTreeSet<(Kind, String)> = context.into_iter().cloned().collect();
        let mut near: BTreeSet<(Kind, String)> = BTreeSet::new();
        let mut perimeter_sections = 0;
        if perimeter > 0.0 {
            let of: Vec<&RoutePart> = routes.values().copied().collect();
            let found = parts.found(&of, perimeter)?;
            perimeter_sections = found.len();
            near = (union(&|p| &p.reads).into_iter())
                .filter(|k| !keep.contains(*k))
                .cloned()
                .collect();
            let mut apart: BTreeSet<String> = found.into_iter().collect();
            for n in &parts.near {
                if n.sections.iter().all(|id| apart.contains(id)) {
                    for id in &n.sections {
                        apart.remove(id);
                    }
                    near.extend(n.reads.iter().filter(|k| !keep.contains(*k)).cloned());
                }
            }
            let apart: Vec<String> = apart.into_iter().collect();
            if !apart.is_empty() {
                let mut queue = self.reads(&apart);
                queue.extend(apart.into_iter().map(|id| (Of::Section, id)));
                let mut more = BTreeSet::new();
                self.close(&mut queue, &mut more, &|(of, id)| {
                    let k = (kind_of(*of), id.clone());
                    keep.contains(&k) || near.contains(&k)
                });
                near.extend(more.into_iter().map(|(of, id)| (kind_of(of), id)));
            }
            keep.extend(near.iter().cloned());
        }
        self.keep_settings(&mut keep);
        let mut users: BTreeMap<String, Vec<User>> = BTreeMap::new();
        for p in routes.values() {
            for (id, u) in &p.users {
                if users.contains_key(id) {
                    continue;
                }
                let left: Vec<User> = (u.iter())
                    .filter(|u| !keep.contains(&(u.kind, u.id.clone())))
                    .cloned()
                    .collect();
                if !left.is_empty() {
                    users.insert(id.clone(), left);
                }
            }
        }
        let mut summary = ExtentSummary {
            context: keep.len() - wanted.len(),
            perimeter_m: perimeter,
            perimeter_sections,
            met: (keep.iter())
                .filter(|(k, id)| *k == Kind::Route && !routes.contains_key(id))
                .map(|(_, id)| id.clone())
                .collect(),
            bounds: (routes.values()).filter_map(|p| p.bounds).reduce(box_with),
            routes: routes.values().map(|p| p.extent.clone()).collect(),
            notes,
            ..ExtentSummary::default()
        };
        summary.count(&wanted);
        Some((
            Extent {
                wanted,
                keep,
                near,
                summary,
            },
            users,
        ))
    }

    /// Whether what `reach` moved may have brought a section into a
    /// perimeter of `perimeter` m, or out of it, or an alignment into what
    /// solving a section reads, or out of it. Never no where one crossed
    /// (a working set's perimeter is then as it was); yes also where one
    /// only may have:
    ///
    /// - the distance in plan between two spans, or a structure and a
    ///   span, changes by at most the way the ends of the one and of the
    ///   other moved: only those now about `perimeter` apart, by twice the
    ///   longest way, may have crossed it;
    /// - the bounds around a section's structures change only between
    ///   where a structure was and where it is: only an alignment with a
    ///   side of its bounds there ([`crate::interest::SOLVE_NEAR`] away)
    ///   may have met them, or not any more; the same where its own bounds
    ///   moved.
    pub fn crossed(&self, reach: &Reach, perimeter: f64) -> bool {
        const ROUNDING: f64 = 1e-3;
        // (No perimeter: nothing is taken in by a distance.)
        if perimeter <= 0.0 || reach.still() {
            return false;
        }
        let Some(places) = self.places else {
            return true;
        };
        let (line, index) = (self.line, self.index);
        let position = |id: &str| index.structure(line, id).map(|s| xy(&s.position));
        let spans = |id: &str| -> Vec<(String, String, [f64; 2], [f64; 2])> {
            let Some(s) = index.section(line, id) else {
                return Vec::new();
            };
            s.points
                .windows(2)
                .filter_map(|w| {
                    let (a, b) = (&w[0].structure, &w[1].structure);
                    Some((a.clone(), b.clone(), position(a)?, position(b)?))
                })
                .collect()
        };
        let longest_way = reach
            .moved
            .iter()
            .filter_map(|(id, was)| position(id).map(|p| (p[0] - was[0]).hypot(p[1] - was[1])))
            .fold(0.0, f64::max);
        let band = 2.0 * longest_way + ROUNDING;
        let cands = crate::places::Candidates {
            line,
            index,
            places,
            scan: false,
        };
        for id in reach.moved.keys() {
            let Some(p) = position(id) else {
                return true;
            };
            // What moved: the spans at the structure, and itself.
            let mut own: Vec<([f64; 2], [f64; 2])> = vec![(p, p)];
            for s in index.referrers_of(Of::Structure, id, Of::Section) {
                own.extend(
                    spans(s)
                        .into_iter()
                        .filter(|(a, b, _, _)| a == id || b == id)
                        .map(|(_, _, a, b)| (a, b)),
                );
            }
            let mut b = [p[0], p[1], p[0], p[1]];
            for (a, z) in &own {
                for q in [a, z] {
                    b = [
                        b[0].min(q[0]),
                        b[1].min(q[1]),
                        b[2].max(q[0]),
                        b[3].max(q[1]),
                    ];
                }
            }
            let far = perimeter + band;
            let mut others: Vec<([f64; 2], [f64; 2])> = Vec::new();
            for s in cands.sections_near(b, far) {
                others.extend(spans(&s).into_iter().map(|(_, _, a, z)| (a, z)));
            }
            others.extend(
                places
                    .structures_near(b, far)
                    .into_iter()
                    .filter_map(|t| position(t))
                    .map(|q| (q, q)),
            );
            if own.iter().any(|(a, z)| {
                others
                    .iter()
                    .any(|(c, d)| (segment_distance(*a, *z, *c, *d) - perimeter).abs() <= band)
            }) {
                return true;
            }
        }
        // The alignments near a section's structures.
        let near = crate::interest::SOLVE_NEAR;
        let between = |x: f64, a: f64, b: f64| x >= a.min(b) - ROUNDING && x <= a.max(b) + ROUNDING;
        let passed = reach.moved.iter().any(|(id, was)| {
            let Some(p) = position(id) else {
                return true;
            };
            places.way_bounds().any(|(_, b)| {
                (0..2).any(|k| {
                    between(b[k + 2], was[k] - near, p[k] - near)
                        || between(b[k], was[k] + near, p[k] + near)
                })
            })
        });
        passed
            || reach.ways.iter().any(|(id, was)| {
                let Some(now) = places.way(id) else {
                    return true;
                };
                (0..2).any(|k| {
                    let (low, high) = (was[k] != now[k], was[k + 2] != now[k + 2]);
                    (low || high)
                        && (places.everywhere().map(|p| p[k]))
                            .chain(reach.moved.values().map(|p| p[k]))
                            .any(|x| {
                                high && between(x - near, was[k + 2], now[k + 2])
                                    || low && between(x + near, was[k], now[k])
                            })
                })
            })
    }

    /// Working set `extent` of `picks`, as it was worked out before the
    /// commands of `reach` changed `changed`, brought up to date **without
    /// working it out again**: where every object of the line is still
    /// there, refers to what it did and is on the routes it was on, and no
    /// distance that takes something in may have been crossed
    /// (`crossed`: [`Look::crossed`] with its perimeter), it holds the same
    /// objects; its settings, its bounds and its stations are renewed.
    /// Gives the rows its replica needs (its working set and its
    /// structures' users not said: [`Look::users_at`]). `Err`: why it is
    /// to be worked out whole, `extent` as it was.
    #[allow(clippy::too_many_arguments)]
    pub fn kept(
        &self,
        picks: &[Pick],
        reach: &Reach,
        crossed: bool,
        touched: Option<&Touched>,
        extent: &mut Extent,
        users: &BTreeMap<String, Vec<User>>,
        changed: &BTreeSet<(Kind, String)>,
    ) -> Result<Rows, &'static str> {
        if self.places.is_none() {
            return Err("no index by place");
        }
        if let Some(why) = reach.whole {
            return match touched {
                Some(t) if self.apart(picks, extent, users, t) => {
                    Ok(self.rows_of_kept(reach, extent, changed))
                }
                _ => Err(why),
            };
        }
        if !reach.still() && picks.iter().any(|p| !matches!(p, Pick::Route { .. })) {
            return Err("something moved, and it holds a part of a route or an area");
        }
        if crossed {
            return Err("something may have come into its perimeter, or left it");
        }
        Ok(self.rows_of_kept(reach, extent, changed))
    }

    /// Whether a change of `t` that added, deleted or connected objects
    /// leaves working set `extent` of `picks` as it is: whole routes, none
    /// of them changed; nothing it holds changed, or is referred to by
    /// what changed, nor used one of its structures (`users`); and, with a
    /// perimeter, no section lies elsewhere now
    /// that was in it or may be, and no alignment's bounds changed.
    fn apart(
        &self,
        picks: &[Pick],
        extent: &Extent,
        users: &BTreeMap<String, Vec<User>>,
        t: &Touched,
    ) -> bool {
        let perimeter = extent.summary.perimeter_m;
        picks
            .iter()
            .all(|p| matches!(p, Pick::Route { route } if !t.routes.contains(route)))
            && !(t.keys.iter()).any(|k| !kept_whole(k.0) && extent.keep.contains(k))
            && !(users.values().flatten()).any(|u| t.keys.contains(&(u.kind, u.id.clone())))
            && (perimeter <= 0.0
                || t.ways.is_empty()
                    && !(t.sections.iter())
                        .any(|s| extent.keep.contains(&(Kind::Section, s.clone())))
                    && !(t.boxes.iter()).any(|x| {
                        (self.box_around(&extent.wanted))
                            .is_some_and(|b| boxes_near(b, *x, perimeter))
                    }))
    }

    /// Around the structures of `wanted` and those of its sections.
    fn box_around(&self, wanted: &BTreeSet<(Kind, String)>) -> Option<[f64; 4]> {
        let position = |id: &str| (self.index.structure(self.line, id)).map(|s| xy(&s.position));
        let sections = (wanted.range((Kind::Section, String::new())..))
            .take_while(|(k, _)| *k == Kind::Section)
            .filter_map(|(_, id)| self.index.section(self.line, id))
            .flat_map(|s| s.points.iter().map(|p| p.structure.as_str()));
        box_of(
            structures_of(wanted)
                .map(|(_, id)| id.as_str())
                .chain(sections)
                .filter_map(position),
        )
    }

    /// What the commands of `reach` (and `changed`) may reach of the
    /// routes' parts. None: not known, all of them.
    pub fn touched(&self, reach: &Reach, changed: &BTreeSet<(Kind, String)>) -> Option<Touched> {
        if reach.unfollowed {
            return None;
        }
        let places = self.places?;
        let (line, index) = (self.line, self.index);
        let mut t = Touched {
            routes: reach.routes.clone(),
            ..Touched::default()
        };
        let targets = |of: Of, id: &str| -> Vec<(Of, String)> {
            let item = index.get(line, of, id);
            (item.iter().flat_map(|i| i.targets()))
                .map(|x| match x {
                    ohl_line::index::Target::Object(of, id) => (of, id),
                    ohl_line::index::Target::Point(s, _) => (Of::Structure, s),
                })
                .collect()
        };
        // (Nothing is found from a route or an alignment by what refers to
        // it: those a changed object is on are its routes, above.)
        let led_from = |of: Of| matches!(of, Of::Structure | Of::Section | Of::Jumper);
        for (k, id) in reach.changed.iter().chain(changed) {
            t.keys.insert((*k, id.clone()));
            let Some(of) = of_kind(*k) else { continue };
            t.keys.extend(
                (targets(of, id).into_iter())
                    .filter(|(of, _)| led_from(*of))
                    .map(|(of, id)| (kind_of(of), id)),
            );
            match of {
                Of::Section => {
                    t.sections.insert(id.clone());
                }
                Of::Structure => t
                    .sections
                    .extend(index.referrers_of(of, id, Of::Section).cloned()),
                _ => {}
            }
        }
        // (A structure's users name the routes of a point tied to it.)
        let points = reach.points.iter();
        (t.keys).extend(points.map(|id| (Kind::AlignmentPoint, id.clone())));
        // On other routes with a structure: its sections, what is at
        // their structures and refers to them, and the structures of all.
        let mut queue: Vec<(Of, String)> = Vec::new();
        for id in &reach.rerouted {
            t.keys.insert((Kind::Structure, id.clone()));
            for of in [Of::Section, Of::Jumper, Of::Spacer] {
                queue.extend((index.referrers_of(Of::Structure, id, of)).map(|x| (of, x.clone())));
            }
        }
        let mut done: BTreeSet<(Of, String)> = BTreeSet::new();
        while let Some((of, id)) = queue.pop() {
            if !done.insert((of, id.clone())) {
                continue;
            }
            t.keys.insert((kind_of(of), id.clone()));
            for (o, x) in targets(of, &id) {
                if of == Of::Section && o == Of::Structure {
                    queue.extend(
                        (index.referrers_of(o, &x, Of::Jumper)).map(|j| (Of::Jumper, j.clone())),
                    );
                }
                t.keys.insert((kind_of(o), x));
            }
            for o in [Of::Jumper, Of::Spacer] {
                queue.extend((index.referrers_of(of, &id, o)).map(|x| (o, x.clone())));
            }
        }
        let place = |id: &str| index.structure(line, id).map(|s| xy(&s.position));
        t.boxes = (t.sections.iter())
            .filter_map(|id| index.section(line, id))
            .filter_map(|s| box_of(s.points.iter().filter_map(|p| place(&p.structure))))
            .collect();
        for (id, was) in &reach.ways {
            t.ways.push(*was);
            t.ways.extend(places.way(id));
        }
        Some(t)
    }

    /// The rows of a set kept ([`Look::kept`]), its settings, bounds and
    /// stations renewed.
    fn rows_of_kept(
        &self,
        reach: &Reach,
        extent: &mut Extent,
        changed: &BTreeSet<(Kind, String)>,
    ) -> Rows {
        let mut rows = Rows::default();
        for k in changed {
            match self.row(k) {
                Some(r) => {
                    if kept_whole(k.0) {
                        extent.keep.insert(k.clone());
                    }
                    if extent.keep.contains(k) {
                        rows.puts.push(r);
                    }
                }
                None => {
                    if extent.keep.remove(k) {
                        rows.deletes.push(k.clone());
                    }
                }
            }
        }
        let summary = &mut extent.summary;
        summary.context = extent.keep.len() - extent.wanted.len();
        if (reach.moved.keys()).any(|id| extent.wanted.contains(&(Kind::Structure, id.clone()))) {
            summary.bounds = self.bounds(&extent.wanted);
        }
        let routes_of = self.routes_of();
        for e in &mut summary.routes {
            if reach.routes.contains(&e.route) {
                *e = self.route_extent(&e.route, e.whole, &extent.wanted, &routes_of);
            }
        }
        rows
    }

    /// The settings and library files `extent` keeps, as they are now.
    pub fn settings_renewed(&self, extent: &mut Extent) {
        extent.keep.retain(|(k, _)| !kept_whole(*k));
        self.keep_settings(&mut extent.keep);
        extent.summary.context = extent.keep.len() - extent.wanted.len();
    }

    /// The structures whose users ([`Look::users_at`]) a change of
    /// `changed` (and of the commands of `reach`) may show otherwise,
    /// where no structure's routes changed: those of the jumpers
    /// changed (their clamps) and, as a precaution, the structures
    /// changed, those of the sections changed, of what refers to a
    /// structure or an alignment point changed, and of what refers to
    /// these.
    pub fn users_touched(
        &self,
        reach: &Reach,
        changed: &BTreeSet<(Kind, String)>,
    ) -> BTreeSet<String> {
        let index = self.index;
        let referrers = |of: Of, id: &str| {
            index
                .referrers(&ohl_line::index::Target::Object(of, id.to_owned()))
                .cloned()
                .collect::<Vec<_>>()
        };
        let mut first: BTreeSet<(Of, String)> = BTreeSet::new();
        for (k, id) in reach.changed.iter().chain(changed) {
            let Some(of) = of_kind(*k) else { continue };
            first.insert((of, id.clone()));
            if matches!(of, Of::Structure | Of::AlignmentPoint) {
                first.extend(referrers(of, id));
            }
        }
        let points = reach.points.iter();
        first.extend(points.map(|id| (Of::AlignmentPoint, id.clone())));
        let mut all = first.clone();
        for (of, id) in &first {
            if matches!(of, Of::Section | Of::Jumper) {
                all.extend(referrers(*of, id));
            }
        }
        let mut out = BTreeSet::new();
        for (of, id) in all {
            if of == Of::Structure {
                out.insert(id);
                continue;
            }
            let Some(item) = index.get(self.line, of, &id) else {
                continue;
            };
            out.extend(item.targets().into_iter().filter_map(|t| match t {
                ohl_line::index::Target::Object(Of::Structure, s)
                | ohl_line::index::Target::Point(s, _) => Some(s),
                ohl_line::index::Target::Object(..) => None,
            }));
        }
        out
    }

    /// [`Session::extent_users`], of `structures` only.
    pub fn users_at(
        &self,
        extent: &Extent,
        structures: &BTreeSet<String>,
    ) -> BTreeMap<String, Vec<User>> {
        let routes_of = self.routes_of();
        structures
            .iter()
            .filter(|id| extent.wanted.contains(&(Kind::Structure, (*id).clone())))
            .map(|id| (id.clone(), routes_of.users_outside(id, &extent.keep)))
            .filter(|(_, u)| !u.is_empty())
            .collect()
    }

    /// [`Session::extent_users`].
    pub fn extent_users(&self, extent: &Extent) -> BTreeMap<String, Vec<User>> {
        let routes_of = self.routes_of();
        structures_of(&extent.wanted)
            .map(|(_, id)| (id.clone(), routes_of.users_outside(id, &extent.keep)))
            .filter(|(_, u)| !u.is_empty())
            .collect()
    }

    /// The row of object `key`, if the session holds it.
    fn row(&self, key: &(Kind, String)) -> Option<Row> {
        self.objects.get(key).map(|o| Row {
            kind: key.0,
            id: key.1.clone(),
            ord: o.ord,
            value: o.value.value(),
        })
    }

    /// The rows of `keys`, as far as the session holds them.
    pub fn rows_of<'k>(&self, keys: impl IntoIterator<Item = &'k (Kind, String)>) -> Vec<Row> {
        keys.into_iter().filter_map(|k| self.row(k)).collect()
    }

    /// `objects` with every line object drawn by one of them: what refers
    /// to it (the sections on a structure, the alignment through a point,
    /// the elements given a route), what refers to these, and so on — all
    /// that a user may see or not because of them.
    pub fn drawn_by(&self, objects: BTreeSet<(Kind, String)>) -> BTreeSet<(Kind, String)> {
        let mut next: Vec<(Kind, String)> = objects.iter().cloned().collect();
        let mut out = objects;
        while let Some((k, id)) = next.pop() {
            let Some(of) = of_kind(k) else { continue };
            for (of, id) in (self.index).referrers(&ohl_line::index::Target::Object(of, id)) {
                let key = (kind_of(*of), id.clone());
                if out.insert(key.clone()) {
                    next.push(key);
                }
            }
        }
        out
    }

    /// The rows a replica of extent `old` needs to become the replica of
    /// `new` after the objects `changed` (puts and deletes of this
    /// session's last command, or of a library) changed: what changed in
    /// it, what came into it, what left it; the working set and its
    /// structures' users when they differ (`old_users`).
    pub fn rows_for(
        &self,
        old: &Extent,
        old_users: &BTreeMap<String, Vec<User>>,
        new: &Extent,
        changed: &BTreeSet<(Kind, String)>,
    ) -> Rows {
        self.rows_between(old, old_users, new, self.extent_users(new), changed)
    }

    /// [`Look::rows_for`], the users of `new`'s structures given.
    pub fn rows_between(
        &self,
        old: &Extent,
        old_users: &BTreeMap<String, Vec<User>>,
        new: &Extent,
        users: BTreeMap<String, Vec<User>>,
        changed: &BTreeSet<(Kind, String)>,
    ) -> Rows {
        let mut rows = Rows::default();
        for k in &new.keep {
            if (!old.keep.contains(k) || changed.contains(k))
                && let Some(r) = self.row(k)
            {
                rows.puts.push(r);
            }
        }
        for k in &old.keep {
            if !new.keep.contains(k) || (changed.contains(k) && !self.objects.contains_key(k)) {
                rows.deletes.push(k.clone());
            }
        }
        if new.wanted != old.wanted {
            rows.wanted = Some(new.wanted.iter().cloned().collect());
        }
        if users != *old_users {
            rows.users = Some(users);
        }
        rows
    }

    /// The rows a replica holding `held` (each object with its
    /// [`object_hash`]) needs to become the replica of `new`: the objects
    /// it lacks or holds otherwise, those it holds and should not; the
    /// working set and its structures' users always.
    pub fn rows_against(&self, held: &BTreeMap<(Kind, String), u64>, new: &Extent) -> Rows {
        let hash = |k: &(Kind, String)| self.objects.get(k).map(|o| object_hash_of(&o.value));
        self.rows_held(held, new, self.extent_users(new), &hash)
    }

    /// [`Look::rows_against`], the users of `new`'s structures and the
    /// objects' hashes given ([`Look::hashes`]).
    pub fn rows_held(
        &self,
        held: &BTreeMap<(Kind, String), u64>,
        new: &Extent,
        users: BTreeMap<String, Vec<User>>,
        hash: &dyn Fn(&(Kind, String)) -> Option<u64>,
    ) -> Rows {
        let mut rows = Rows::default();
        for k in &new.keep {
            if let Some(now) = hash(k)
                && held.get(k) != Some(&now)
            {
                rows.puts.extend(self.row(k));
            }
        }
        for k in held.keys() {
            if !new.keep.contains(k) {
                rows.deletes.push(k.clone());
            }
        }
        rows.wanted = Some(new.wanted.iter().cloned().collect());
        rows.users = Some(users);
        rows
    }

    /// The hash of every object ([`object_hash`]): each worked out once
    /// for all the working sets asking ([`Look::rows_held`]).
    pub fn hashes(&self) -> HashMap<&(Kind, String), u64> {
        let all: Vec<(&(Kind, String), &crate::Object)> = self.objects.iter().collect();
        let mut parts: Vec<_> = (all.chunks(1000)).map(|c| (c, Vec::<u64>::new())).collect();
        side_by_side(&mut parts, |(c, out)| {
            *out = c.iter().map(|(_, o)| object_hash_of(&o.value)).collect();
        });
        parts
            .into_iter()
            .flat_map(|(c, h)| c.iter().map(|(k, _)| *k).zip(h).collect::<Vec<_>>())
            .collect()
    }

    /// After commands that do not name all they changed (a library file, a
    /// merge), for a set [`Look::kept`]: its settings and library files as
    /// they are now, and the rows a replica holding `held` needs: of those,
    /// and of the line objects the commands changed.
    pub fn renewed(
        &self,
        held: &BTreeMap<(Kind, String), u64>,
        extent: &mut Extent,
        reach: &Reach,
        changed: &BTreeSet<(Kind, String)>,
    ) -> Rows {
        let settings = |e: &Extent| -> Vec<(Kind, String)> {
            (e.keep.iter())
                .filter(|k| kept_whole(k.0))
                .cloned()
                .collect()
        };
        let mut keys: BTreeSet<(Kind, String)> = settings(extent).into_iter().collect();
        self.settings_renewed(extent);
        keys.extend(settings(extent));
        keys.extend(reach.changed.iter().chain(changed).cloned());
        let mut rows = Rows::default();
        for k in &keys {
            if !extent.keep.contains(k) {
                if held.contains_key(k) {
                    rows.deletes.push(k.clone());
                }
            } else if let Some(o) = self.objects.get(k)
                && held.get(k) != Some(&object_hash_of(&o.value))
            {
                rows.puts.extend(self.row(k));
            }
        }
        rows
    }
}

impl Session {
    /// The working set a user picks (`picks`) on the line worked on (the
    /// whole model), snapped out to whole tension sections (see the
    /// module's notes). Refused: no pick, an unknown route or structure, a
    /// structure not on its route, a route without an alignment of two
    /// points for a station range, a polygon of fewer than three corners,
    /// picks holding nothing.
    ///
    /// Expected cost: the routes of every line object once (the reference
    /// index and the alignments' grid), then what the picks touch; a few
    /// milliseconds for a line of a few hundred structures.
    pub fn pick_extent(&mut self, picks: &[Pick]) -> Result<Extent, SessionError> {
        self.extent(picks, true, PERIMETER_M)
    }

    /// [`Self::pick_extent`] with the perimeter `perimeter` m (a
    /// network's setting; 0: none — the context only).
    pub fn pick_extent_within(
        &mut self,
        picks: &[Pick],
        perimeter: f64,
    ) -> Result<Extent, SessionError> {
        self.extent(picks, true, perimeter)
    }

    /// The working set of `picks` worked out again after the model
    /// changed: as [`Self::pick_extent`], but a pick that no longer holds
    /// (its route or structure gone, moved off its route) is left out and
    /// said in the notes, and a working set left empty is empty (the
    /// replica then holds its context only) — never refused.
    pub fn extent_of(&mut self, picks: &[Pick]) -> Extent {
        self.extent(picks, false, PERIMETER_M).unwrap_or_default()
    }

    /// [`Self::extent_of`] with the perimeter `perimeter` m (0: none).
    pub fn extent_within(&mut self, picks: &[Pick], perimeter: f64) -> Extent {
        self.extent(picks, false, perimeter).unwrap_or_default()
    }

    /// The sections, jumpers and structures of `keep` (an extent's) that
    /// take a set of parameters or library releases on the whole line that
    /// they do not take in a copy holding `keep` alone: one of their routes,
    /// or the alignment that puts them on it, is not in it. Such a copy
    /// solves and checks them without that set.
    ///
    /// Expected cost: none where no route has parameters or releases of its
    /// own; else the routes of the objects kept; and where one of them is not
    /// held whole, what is kept copied and its routes worked out once.
    pub fn read_without(&mut self, keep: &BTreeSet<(Kind, String)>) -> Vec<(Kind, String)> {
        if !self.line.has_route_parameters() {
            return Vec::new();
        }
        let has = |kind: Kind, id: &str| keep.contains(&(kind, id.to_owned()));
        // The routes the copy holds with every alignment of theirs.
        let mut held: BTreeSet<&str> = (self.line.routes.iter())
            .map(|r| r.id.as_str())
            .filter(|id| has(Kind::Route, id))
            .collect();
        for a in &self.line.alignments {
            if held.contains(a.route.as_str()) && !has(Kind::Alignment, &a.id) {
                held.remove(a.route.as_str());
            }
        }
        let held: BTreeSet<String> = held.into_iter().map(str::to_owned).collect();
        let keys: Vec<(Kind, String)> = (keep.iter())
            .filter(|(k, _)| matches!(k, Kind::Section | Kind::Jumper | Kind::Structure))
            .cloned()
            .collect();
        let on = self.object_routes(&keys);
        let doubtful: Vec<_> = (keys.into_iter().zip(on))
            .filter(|(_, routes)| routes.iter().any(|r| !held.contains(r)))
            .collect();
        if doubtful.is_empty() {
            return Vec::new();
        }
        // What the copy makes of them.
        let line = &self.line;
        let mut copy = line.settings_only();
        let places = self.index.as_ref().expect("made for the routes");
        macro_rules! held {
            ($of:ident, $kind:expr) => {
                let mut at: Vec<usize> = (keep.iter())
                    .filter(|(k, _)| *k == $kind)
                    .filter_map(|(k, id)| places.position(of_kind(*k)?, id))
                    .collect();
                at.sort_unstable();
                copy.$of = at.into_iter().map(|k| line.$of[k].clone()).collect();
            };
        }
        held!(routes, Kind::Route);
        held!(alignments, Kind::Alignment);
        held!(alignment_points, Kind::AlignmentPoint);
        held!(structures, Kind::Structure);
        held!(sections, Kind::Section);
        held!(jumpers, Kind::Jumper);
        let index = ohl_line::index::LineIndex::of(&copy);
        let there = crate::shared::RouteOf::fresh(&copy, &index);
        // The sets, numbered; on no route: the line's own.
        let mut sets = vec![line.parameters()];
        let mut of_route: HashMap<String, usize> = HashMap::new();
        let mut taken = |routes: &BTreeSet<String>| -> BTreeSet<usize> {
            let mut out: BTreeSet<usize> = (routes.iter())
                .map(|r| {
                    *of_route.entry(r.clone()).or_insert_with(|| {
                        let p = line.route_parameters(r);
                        sets.iter().position(|q| *q == p).unwrap_or_else(|| {
                            sets.push(p);
                            sets.len() - 1
                        })
                    })
                })
                .collect();
            if out.is_empty() {
                out.insert(0);
            }
            out
        };
        (doubtful.into_iter())
            .filter(|((kind, id), routes)| {
                let whole = taken(routes);
                !whole.is_subset(&taken(&there.of(*kind, id)))
            })
            .map(|(key, _)| key)
            .collect()
    }

    fn extent(
        &mut self,
        picks: &[Pick],
        strict: bool,
        perimeter: f64,
    ) -> Result<Extent, SessionError> {
        self.look().extent(picks, strict, perimeter)
    }

    /// The line worked on, to work out working sets from it (its indexes
    /// made when they are not).
    pub fn look(&mut self) -> Look<'_> {
        self.line_index();
        if !self.whole_scan {
            self.ensure_places();
        }
        Look {
            line: &self.line,
            index: self.index.as_ref().expect("made above"),
            places: self.places.as_ref().filter(|_| !self.whole_scan),
            objects: &self.objects,
        }
    }

    /// The structures the commands since [`Session::reach_taken`] put on
    /// other routes than `was` says (whether it is on these), named by a
    /// command or not: an alignment moved takes the structures beside it
    /// along no more, and passes beside others.
    /// None: no object of the line may be on other routes than before.
    pub fn rerouted(
        &mut self,
        was: impl Fn(&str, &BTreeSet<String>) -> bool,
    ) -> Option<Vec<String>> {
        self.ensure_places();
        self.places.as_ref()?.rerouted(was)
    }

    /// The alignment points those commands may have put on other routes,
    /// named by them or not: every point where that is not known.
    pub fn points_rerouted(&mut self) -> Vec<String> {
        self.ensure_places();
        match self.places.as_ref().map(crate::places::PlaceIndex::reach) {
            Some(r) if r.known() => r.points.iter().cloned().collect(),
            _ => (self.line.alignment_points.iter())
                .map(|p| p.id.clone())
                .collect(),
        }
    }

    /// Whether what the commands since [`Session::reach_taken`] changed is
    /// known ([`Reach::known`]); it stays to be taken.
    pub fn reach_known(&mut self) -> bool {
        self.ensure_places();
        self.places.as_ref().is_some_and(|p| p.reach().known())
    }

    /// What the commands applied to the line worked on since this was
    /// last asked changed of what a working set is worked out from (all
    /// may have, where that was not followed).
    pub fn reach_taken(&mut self) -> Reach {
        self.line_index();
        self.ensure_places();
        (self.places.as_mut()).map_or_else(
            || Reach::unknown("no index by place"),
            crate::places::PlaceIndex::reach_taken,
        )
    }

    /// Whether a change of `changed` may bring an object into the
    /// perimeter `bounds` (x0, y0, x1, y1: a working set's bounds grown by
    /// its perimeter, [`ExtentSummary::perimeter_m`]): a structure changed
    /// now inside them, or a section changed with a structure within them
    /// grown by the longest span (O17's C4: a section of a route the
    /// working set did not meet yet, moved near it).
    pub fn changes_near(&mut self, changed: &BTreeSet<(Kind, String)>, bounds: [f64; 4]) -> bool {
        self.line_index();
        if !self.whole_scan {
            self.ensure_places();
        }
        let longest = match self.places.as_ref().filter(|_| !self.whole_scan) {
            Some(p) => p.longest(),
            None => f64::INFINITY,
        };
        let index = self.index.as_ref().expect("made above");
        let line = &self.line;
        let within = |id: &str, grow: f64| {
            index.structure(line, id).is_some_and(|s| {
                s.position[0] >= bounds[0] - grow
                    && s.position[0] <= bounds[2] + grow
                    && s.position[1] >= bounds[1] - grow
                    && s.position[1] <= bounds[3] + grow
            })
        };
        changed.iter().any(|(k, id)| match k {
            Kind::Structure => within(id, 0.0),
            Kind::Section => index
                .section(line, id)
                .is_some_and(|s| s.points.iter().any(|p| within(&p.structure, longest + 1.0))),
            _ => false,
        })
    }

    /// The `part_users` of `extent` on the line worked on: the structures'
    /// users outside its `keep` (the structures' routes from the place
    /// index, [`crate::places`]).
    pub fn extent_users(&mut self, extent: &Extent) -> BTreeMap<String, Vec<User>> {
        self.look().extent_users(extent)
    }

    /// What a replica of `extent` holds, taken from this session (the whole
    /// model): its rows as this session holds them (their JSON and places),
    /// its working set and its structures' users — a copy of the extent's
    /// objects only, cheap enough for the authority to take between two
    /// commands; [`Session::write_replica`] writes it (in another thread).
    pub fn replica_of(&mut self, extent: &Extent) -> Replica {
        Replica {
            users: self.extent_users(extent),
            rows: {
                let look = self.look();
                extent.keep.iter().filter_map(|k| look.row(k)).collect()
            },
            wanted: extent.wanted.iter().cloned().collect(),
        }
    }

    /// Writes the replica of `extent` (worked out on this session, the
    /// whole model) into a new project file at `path`
    /// ([`Session::replica_of`], then [`Session::write_replica`]).
    pub fn write_working_set(
        &mut self,
        extent: &Extent,
        path: &Path,
        user: &str,
        meta: &[(String, String)],
    ) -> Result<PartSummary, SessionError> {
        if path.exists() {
            return Err(refused(format!("{}: exists already", path.display())));
        }
        let replica = self.replica_of(extent);
        Session::write_replica(replica, path, user, meta)
    }

    /// Writes `replica` into a new project file at `path` (refused when it
    /// exists): its rows as one import by `user` (the replica's admin) —
    /// logged with an empty command ([`crate::EMPTY_COMMAND`], 2026-11-19:
    /// the objects once, in their rows) —, the working set and its
    /// structures' users noted, and `meta` (the network's keys) beside
    /// them.
    pub fn write_replica(
        replica: Replica,
        path: &Path,
        user: &str,
        meta: &[(String, String)],
    ) -> Result<PartSummary, SessionError> {
        if path.exists() {
            return Err(refused(format!("{}: exists already", path.display())));
        }
        let Replica {
            rows,
            wanted,
            users,
        } = replica;
        let total = rows.len();
        let commands: Vec<Command> = rows
            .into_iter()
            .map(|r| Command::Put {
                kind: r.kind,
                id: r.id,
                value: r.value,
                ord: Some(r.ord),
            })
            .collect();
        let mut part = Session::open(path)?;
        if part.users()?.is_empty() {
            part.set_user(user, user, Role::Admin)?;
        }
        // Logged with an empty command (2026-11-19, the decision on
        // phase 6): each object is in the object rows once, not again in
        // the import's log entry — as the network's import writes it.
        part.lean_import
            .store(true, std::sync::atomic::Ordering::SeqCst);
        part.apply_as(
            user,
            Command::Batch { commands },
            "import",
            None,
            true,
            false,
        )?;
        part.conn.set_meta(
            PART_KEY,
            &serde_json::to_string(&wanted).expect("serialises"),
        )?;
        let n = wanted.len();
        part.part = Some(wanted.into_iter().collect());
        if !users.is_empty() {
            part.conn.set_meta(
                PART_USERS_KEY,
                &serde_json::to_string(&users).expect("serialises"),
            )?;
        }
        part.part_users = users;
        for (k, v) in meta {
            part.conn.set_meta(k, v)?;
        }
        part.checkpoint()?;
        Ok(PartSummary {
            wanted: n,
            context: total.saturating_sub(n),
        })
    }

    /// The structures of route `route` with their stations along its first
    /// alignment, in station order, and its alignments with their lengths
    /// (to pick a part of it).
    pub fn route_detail(&mut self, route: &str) -> Result<RouteDetail, SessionError> {
        let r = self
            .line
            .routes
            .iter()
            .find(|r| r.id == route)
            .ok_or_else(|| refused(format!("no route {route}")))?;
        let name = r.name.clone();
        let ids: Vec<(Kind, String)> = self
            .line
            .structures
            .iter()
            .map(|s| (Kind::Structure, s.id.clone()))
            .collect();
        let routes = self.routes_of_objects(&ids);
        let line = &self.line;
        let point = |p: &String| line.alignment_point(p).map(|p| p.position);
        let mut alignments = Vec::new();
        let mut first: Option<Vec<[f64; 3]>> = None;
        for a in line.alignments.iter().filter(|a| a.route == route) {
            let poly: Vec<[f64; 3]> = a.points.iter().filter_map(point).collect();
            let length = poly
                .windows(2)
                .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
                .sum();
            alignments.push(AlignmentLength {
                id: a.id.clone(),
                name: a.name.clone(),
                length,
            });
            if first.is_none() && poly.len() >= 2 {
                first = Some(poly);
            }
        }
        let mut structures: Vec<StructureStation> = ids
            .iter()
            .zip(&routes)
            .filter(|(_, r)| r.contains(route))
            .filter_map(|((_, id), _)| {
                let s = line.structure(id)?;
                Some(StructureStation {
                    id: id.clone(),
                    station: first
                        .as_ref()
                        .map(|poly| ohl_line::route::project(poly, s.position).0),
                    position: xy(&s.position),
                })
            })
            .collect();
        structures.sort_by(|a, b| {
            a.station
                .unwrap_or(f64::INFINITY)
                .total_cmp(&b.station.unwrap_or(f64::INFINITY))
                .then(a.id.cmp(&b.id))
        });
        Ok(RouteDetail {
            route: route.to_owned(),
            name,
            alignments,
            structures,
        })
    }

    /// The rows a replica of extent `old` needs to become the replica of
    /// `new` after the objects `changed` (puts and deletes of this
    /// session's last command, or of a library) changed: what changed in
    /// it, what came into it, what left it; the working set and its
    /// structures' users when they differ (`old_users`).
    pub fn rows_for(
        &mut self,
        old: &Extent,
        old_users: &BTreeMap<String, Vec<User>>,
        new: &Extent,
        changed: &BTreeSet<(Kind, String)>,
    ) -> Rows {
        self.look().rows_for(old, old_users, new, changed)
    }

    /// The rows a replica holding `held` (each object with its
    /// [`object_hash`]) needs to become the replica of `new`: the objects
    /// it lacks or holds otherwise, those it holds and should not; the
    /// working set and its structures' users always.
    pub fn rows_against(&mut self, held: &BTreeMap<(Kind, String), u64>, new: &Extent) -> Rows {
        self.look().rows_against(held, new)
    }

    /// The objects `keys` of this session with their [`object_hash`] (what
    /// a replica of them holds; the server keeps it per replica).
    pub fn hashes_of(&self, keys: &BTreeSet<(Kind, String)>) -> BTreeMap<(Kind, String), u64> {
        keys.iter()
            .filter_map(|k| {
                self.objects
                    .get(k)
                    .map(|o| (k.clone(), object_hash_of(&o.value)))
            })
            .collect()
    }

    /// What this replica holds, each object with its [`object_hash`] (the
    /// line objects, the settings and the library files).
    pub fn held(&self) -> BTreeMap<(Kind, String), u64> {
        self.objects
            .iter()
            .filter(|((k, _), _)| kept_whole(*k) || of_kind(*k).is_some())
            .map(|(k, o)| (k.clone(), object_hash_of(&o.value)))
            .collect()
    }

    /// Takes the server's rows into this replica, as `user` (one log entry
    /// of kind `network`, applied in place where it can: the line kept
    /// beside the session follows [`Applied`]); the working set and its
    /// structures' users noted when given. The server validated them on
    /// the whole model: they are taken as they are (no cascade; the part's
    /// own refusals of context changes and deletions are the user's
    /// commands', not these). `None`: no object changed.
    pub fn take_rows(&mut self, user: &str, rows: Rows) -> Result<Option<Applied>, SessionError> {
        let mut commands = Vec::new();
        for r in rows.puts {
            let key = (r.kind, r.id.clone());
            if self
                .objects
                .get(&key)
                .is_some_and(|o| o.value == r.value && o.ord == r.ord)
            {
                continue;
            }
            commands.push(Command::Put {
                kind: r.kind,
                id: r.id,
                value: r.value,
                ord: Some(r.ord),
            });
        }
        for (kind, id) in rows.deletes {
            if self.objects.contains_key(&(kind, id.clone())) {
                commands.push(Command::Delete {
                    kind,
                    id,
                    confirm: false,
                });
            }
        }
        let applied = if commands.is_empty() {
            None
        } else {
            Some(self.apply_as(
                user,
                Command::Batch { commands },
                "network",
                None,
                false,
                false,
            )?)
        };
        if let Some(wanted) = rows.wanted {
            self.conn.set_meta(
                PART_KEY,
                &serde_json::to_string(&wanted).expect("serialises"),
            )?;
            self.part = Some(wanted.into_iter().collect());
        }
        if let Some(users) = rows.users {
            self.conn.set_meta(
                PART_USERS_KEY,
                &serde_json::to_string(&users).expect("serialises"),
            )?;
            self.part_users = users;
        }
        Ok(applied)
    }

    /// The working set a replica was made for ([`WORKING_SET_KEY`]), if it
    /// is one.
    pub fn working_set_spec(&self) -> Result<Option<WorkingSetSpec>, SessionError> {
        match self.conn.meta(WORKING_SET_KEY)? {
            Some(text) => serde_json::from_str(&text)
                .map(Some)
                .map_err(|e| SessionError::Store(format!("{WORKING_SET_KEY}: {e}"))),
            None => Ok(None),
        }
    }

    /// Notes the working set a replica follows from now on.
    pub fn set_working_set_spec(&self, spec: &WorkingSetSpec) -> Result<(), SessionError> {
        self.conn.set_meta(
            WORKING_SET_KEY,
            &serde_json::to_string(spec).expect("serialises"),
        )
    }

    /// A meta key of the project file (`ols_meta`), as the store keeps it.
    pub fn file_meta(&self, key: &str) -> Result<Option<String>, SessionError> {
        self.conn.meta(key)
    }

    /// Sets a meta key of the project file (the network's keys of a
    /// replica; never the session's own).
    pub fn set_file_meta(&self, key: &str, value: &str) -> Result<(), SessionError> {
        if !key.starts_with("network.") {
            return Err(refused(format!(
                "{key}: only the network's keys (network.…) are set this way"
            )));
        }
        self.conn.set_meta(key, value)
    }
}
