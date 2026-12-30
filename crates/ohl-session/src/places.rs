// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The index by place of the line worked on (country server, ADR-0013,
//! O17's exports' thread, 2026-11-20).
//!
//! A working set's extent ([`crate::working_set`]) used to work out the
//! routes of every object of the model and to test every section and
//! structure against an area: on a model of a whole country that was
//! most of an offline export's decision on the authority (0.6 s of 0.7 s).
//! The place index keeps, for the line worked on:
//!
//! - **each structure's routes** (the same function as the rules of shared
//!   towers: its own routes, the alignment points tied to it, the
//!   alignments passing near it) and **the structures of each route**;
//! - **the structures by cell** of a [`CELL`] m grid in plan;
//! - **the longest span** between two points of a section in plan (an
//!   upper bound: it only grows with the edits and is worked out again
//!   when the index is made).
//!
//! The index only **narrows the candidates**: every object it gives is
//! tested exactly as before (its routes worked out, its place tested
//! against the area), so an extent is the same with it as by the whole
//! scan (tested on every route and on areas, before and after edits). A
//! candidate set can only be too large, never too small:
//!
//! - an object on a route has a structure on that route: a section's
//!   routes are those of its structures, a spacer's those of its
//!   sections, a jumper's those of its end sections or of its structures
//!   (an end, a span it taps, a support) or of the jumper it taps;
//! - a section touching an area has a point inside it, or a span crossing
//!   it — both ends of such a span lie within the area's bounds grown by
//!   the span's length, at most the longest.
//!
//! It is kept up to date by the commands applied in place (the structures
//! changed placed again, the spans of the sections changed or through a
//! structure changed measured; an alignment bent, added, deleted, put on
//! another route or led through other points: its geometry read again, and
//! the structures beside what differs placed again, those tied to its
//! points among them, which lie on it); a change of the line's settings, a
//! line made again whole, a unit of work put back or another project line
//! worked on drop it, and it is made again when next needed (one pass over
//! the structures and sections).
//!
//! It also notes **what the commands reached** ([`Reach`], 2026-12-28):
//! whether objects came, went or were connected otherwise, whether a
//! structure's routes changed, what moved and from where. A working set is
//! worked out again only as far as that ([`crate::working_set::Look`]).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, OnceLock};

use ohl_core::grid::Cells;
use ohl_line::Line;
use ohl_line::index::{LineIndex, Of};

use crate::Kind;

/// The place index's cell, m.
pub const CELL: f64 = 1000.0;

/// A cell of the grid.
type Cell = (i64, i64);

#[cfg(test)]
thread_local! {
    /// Tests: the cell of the indexes made on this thread (a line of a
    /// few hundred metres spread over many cells).
    pub(crate) static TEST_CELL: std::cell::Cell<f64> = const { std::cell::Cell::new(CELL) };
}

/// The cell of an index made now.
fn cell_size() -> f64 {
    #[cfg(test)]
    {
        TEST_CELL.with(std::cell::Cell::get)
    }
    #[cfg(not(test))]
    {
        CELL
    }
}

/// An alignment in plan: its route, its points, their bounds (x0, y0, x1,
/// y1; without a point: none, held as infinities), and the ids of its
/// points.
#[derive(Debug, Clone, PartialEq)]
struct Way {
    route: String,
    points: Vec<[f64; 2]>,
    bounds: [f64; 4],
    through: Vec<String>,
}

/// Bounds of no point.
const NOWHERE: [f64; 4] = [
    f64::INFINITY,
    f64::INFINITY,
    f64::NEG_INFINITY,
    f64::NEG_INFINITY,
];

/// The bounds of plan points.
fn bounds_of<'a>(points: impl IntoIterator<Item = &'a [f64; 2]>) -> [f64; 4] {
    points.into_iter().fold(NOWHERE, |b, p| {
        [
            b[0].min(p[0]),
            b[1].min(p[1]),
            b[2].max(p[0]),
            b[3].max(p[1]),
        ]
    })
}

impl Way {
    fn of(line: &Line, index: &LineIndex, a: &ohl_line::Alignment) -> Self {
        let through: Vec<&ohl_line::AlignmentPoint> = a
            .points
            .iter()
            .filter_map(|p| index.alignment_point(line, p))
            .collect();
        let points: Vec<[f64; 2]> = (through.iter())
            .map(|p| [p.position[0], p.position[1]])
            .collect();
        Self {
            route: a.route.clone(),
            bounds: bounds_of(&points),
            points,
            through: through.iter().map(|p| p.id.clone()).collect(),
        }
    }

    /// The points only one of it and `now` leads through: all of both on
    /// another route.
    fn led_otherwise<'a>(&'a self, now: &'a Way) -> Vec<&'a String> {
        let (a, b): (BTreeSet<_>, BTreeSet<_>) =
            (self.through.iter().collect(), now.through.iter().collect());
        if self.route == now.route {
            a.symmetric_difference(&b).copied().collect()
        } else {
            a.union(&b).copied().collect()
        }
    }

    /// The bounds of the segments that differ between it and `now` (before
    /// and after): all of both on another route.
    fn moved_to(&self, now: &Way) -> Vec<[f64; 4]> {
        if self.route != now.route {
            return vec![self.bounds, now.bounds];
        }
        let (a, b) = (&self.points, &now.points);
        if a.len() != b.len() {
            // Points put in or taken out: between those both begin with and
            // those both end with, and one of these on each side.
            let first = a.iter().zip(b).take_while(|(p, q)| p == q).count();
            let last = (a.iter().rev().zip(b.iter().rev()))
                .take(a.len().min(b.len()) - first)
                .take_while(|(p, q)| p == q)
                .count();
            let part = |x: &[[f64; 2]]| {
                bounds_of(&x[first.saturating_sub(1)..(x.len() - last + 1).min(x.len())])
            };
            return vec![part(a), part(b)];
        }
        (0..now.points.len())
            .filter(|&k| self.points[k] != now.points[k])
            .map(|k| {
                let beside = k.saturating_sub(1)..(k + 2).min(now.points.len());
                bounds_of(
                    self.points[beside.clone()]
                        .iter()
                        .chain(&now.points[beside]),
                )
            })
            .collect()
    }
}

/// How far from an alignment a structure without routes of its own is on
/// its route, m (with a rounding).
const REACH: f64 = ohl_line::route::NEAR_ALIGNMENT + 1e-3;

/// The line's alignments in plan, by id: for the structures whose routes
/// are those of the alignments passing near them.
#[derive(Debug, Clone, Default)]
pub(crate) struct Ways(HashMap<String, Way>);

impl Ways {
    pub(crate) fn of(line: &Line, index: &LineIndex) -> Self {
        Self(
            line.alignments
                .iter()
                .map(|a| (a.id.clone(), Way::of(line, index, a)))
                .collect(),
        )
    }

    /// The routes of the alignments passing within reach of `at` (plan).
    pub(crate) fn near(&self, at: ohl_line::Point) -> BTreeSet<String> {
        let p = [at[0], at[1]];
        let mut out = BTreeSet::new();
        for Way {
            route,
            points,
            bounds: b,
            ..
        } in self.0.values()
        {
            if p[0] < b[0] - REACH
                || p[1] < b[1] - REACH
                || p[0] > b[2] + REACH
                || p[1] > b[3] + REACH
                || out.contains(route)
            {
                continue;
            }
            let d = match points.as_slice() {
                [] => f64::INFINITY,
                [a] => (a[0] - p[0]).hypot(a[1] - p[1]),
                _ => points
                    .windows(2)
                    .map(|w| ohl_core::geometry::distance_to_segment(p, w[0], w[1]))
                    .fold(f64::INFINITY, f64::min),
            };
            if d <= REACH {
                out.insert(route.clone());
            }
        }
        out
    }
}

/// The sections' routes, each worked out when first asked and kept until
/// it, or the routes of a structure of it, change (read without a lock:
/// several working sets are worked out side by side).
type Sections = HashMap<String, OnceLock<Arc<BTreeSet<String>>>>;

/// More structures moved than this: every working set worked out whole.
const MANY: usize = 1000;

/// What the commands applied since it was last taken
/// ([`crate::Session::reach_taken`]) changed of what a working set is
/// worked out from.
#[derive(Debug, Clone, Default)]
pub struct Reach {
    /// Why a working set is to be worked out again whole (none: the
    /// objects of the line are those they were, each referring to what it
    /// did, each structure on the routes it was on).
    pub(crate) whole: Option<&'static str>,
    /// What changed is not known (the index was made again, or too much
    /// moved): nothing kept may stay.
    pub(crate) unfollowed: bool,
    /// Not kept only because more moved than is worth following
    /// (more than 1000 structures): what changed is known all the same.
    pub(crate) many: bool,
    /// The structures on other routes than before, added or gone.
    pub(crate) rerouted: BTreeSet<String>,
    /// The objects the commands changed.
    pub(crate) changed: BTreeSet<(Kind, String)>,
    /// The structures that moved, and where they were.
    pub(crate) moved: BTreeMap<String, [f64; 3]>,
    /// An alignment changed its course.
    pub(crate) bent: bool,
    /// The alignment points that may be on other routes than before, named
    /// by a command or not: an alignment came, went, is on another route or
    /// leads through others.
    pub(crate) points: BTreeSet<String>,
    /// The alignments whose bounds changed, and what they were.
    pub(crate) ways: BTreeMap<String, [f64; 4]>,
    /// The routes on which a station may differ.
    pub(crate) routes: BTreeSet<String>,
}

impl Reach {
    /// All may have changed.
    pub(crate) fn unknown(why: &'static str) -> Self {
        Self {
            whole: Some(why),
            unfollowed: true,
            ..Self::default()
        }
    }

    /// Whether it names every object the commands changed.
    pub fn names_all(&self) -> bool {
        !self.unfollowed
    }

    /// Whether every command was followed, however much it moved: false
    /// where the index was made again and what came before is not known.
    pub fn known(&self) -> bool {
        !self.unfollowed || self.many
    }

    /// The objects the commands changed.
    pub fn changed(&self) -> &BTreeSet<(Kind, String)> {
        &self.changed
    }

    /// Whether something may differ on one of `routes` (as far as it was
    /// followed).
    pub fn on_any(&self, routes: &BTreeSet<String>) -> bool {
        self.routes.iter().any(|r| routes.contains(r))
    }

    /// Nothing moved.
    pub(crate) fn still(&self) -> bool {
        self.moved.is_empty() && !self.bent
    }
}

/// A structure as the index holds it.
#[derive(Debug, Clone)]
struct Placed {
    cell: Cell,
    at: [f64; 3],
    routes: BTreeSet<String>,
}

/// The index by place of a line (see the module's notes).
#[derive(Debug, Clone, Default)]
pub(crate) struct PlaceIndex {
    /// The cell, m.
    cell: f64,
    /// The structures by cell.
    cells: HashMap<Cell, BTreeSet<String>>,
    /// Each structure's cell, place and routes.
    of: HashMap<String, Placed>,
    /// The alignments in plan.
    ways: Ways,
    /// The sections' routes worked out so far.
    sections: Sections,
    /// What the commands reached since it was last taken.
    reach: Reach,
    /// The structures of each route.
    on: BTreeMap<String, BTreeSet<String>>,
    /// The longest span in plan, m (an upper bound).
    longest: f64,
}

/// The longest span in plan of section `id` (its points' structures'
/// places; points without a structure skipped as the area's test does).
fn spans_of(line: &Line, index: &LineIndex, id: &str) -> f64 {
    let Some(s) = index.section(line, id) else {
        return 0.0;
    };
    let at: Vec<Option<[f64; 2]>> = s
        .points
        .iter()
        .map(|p| {
            index
                .structure(line, &p.structure)
                .map(|t| [t.position[0], t.position[1]])
        })
        .collect();
    at.windows(2)
        .filter_map(|w| match (w[0], w[1]) {
            (Some(a), Some(b)) => Some((a[0] - b[0]).hypot(a[1] - b[1])),
            _ => None,
        })
        .fold(0.0, f64::max)
}

impl PlaceIndex {
    /// The index of `line`, the routes of its structures given (`routes`)
    /// with its alignments (`ways`).
    pub(crate) fn of(
        line: &Line,
        index: &LineIndex,
        ways: Ways,
        routes: HashMap<String, BTreeSet<String>>,
    ) -> Self {
        let mut p = Self {
            cell: cell_size(),
            ways,
            reach: Reach::unknown("the index by place made again"),
            ..Self::default()
        };
        for s in &line.structures {
            if index.position(Of::Structure, &s.id).is_none() {
                continue;
            }
            let r = routes.get(&s.id).cloned().unwrap_or_default();
            p.put(&s.id, s.position, r);
        }
        for s in &line.sections {
            p.sections.insert(s.id.clone(), OnceLock::new());
            p.longest = p.longest.max(spans_of(line, index, &s.id));
        }
        p
    }

    fn cell_of(&self, p: [f64; 2]) -> Cell {
        (
            (p[0] / self.cell).floor() as i64,
            (p[1] / self.cell).floor() as i64,
        )
    }

    fn put(&mut self, id: &str, at: [f64; 3], routes: BTreeSet<String>) {
        self.take(id);
        let c = self.cell_of([at[0], at[1]]);
        self.cells.entry(c).or_default().insert(id.to_owned());
        for r in &routes {
            self.on.entry(r.clone()).or_default().insert(id.to_owned());
        }
        self.of.insert(
            id.to_owned(),
            Placed {
                cell: c,
                at,
                routes,
            },
        );
    }

    fn take(&mut self, id: &str) {
        if let Some(Placed {
            cell: c, routes, ..
        }) = self.of.remove(id)
        {
            if let Some(set) = self.cells.get_mut(&c) {
                set.remove(id);
                if set.is_empty() {
                    self.cells.remove(&c);
                }
            }
            for r in routes {
                if let Some(set) = self.on.get_mut(&r) {
                    set.remove(id);
                    if set.is_empty() {
                        self.on.remove(&r);
                    }
                }
            }
        }
    }

    /// The routes of structure `id`, if the line has it.
    pub(crate) fn routes(&self, id: &str) -> Option<&BTreeSet<String>> {
        self.of.get(id).map(|p| &p.routes)
    }

    /// The routes of section `id` as `work_out` gives them (kept).
    pub(crate) fn section_routes(
        &self,
        id: &str,
        work_out: impl FnOnce() -> BTreeSet<String>,
    ) -> Arc<BTreeSet<String>> {
        match self.sections.get(id) {
            Some(r) => r.get_or_init(|| Arc::new(work_out())).clone(),
            None => Arc::new(work_out()),
        }
    }

    /// What the commands reached so far ([`Self::reach_taken`]).
    pub(crate) fn reach(&self) -> &Reach {
        &self.reach
    }

    /// What the commands reached since this was last asked.
    pub(crate) fn reach_taken(&mut self) -> Reach {
        std::mem::take(&mut self.reach)
    }

    /// The alignments' bounds (x0, y0, x1, y1), by id.
    pub(crate) fn way_bounds(&self) -> impl Iterator<Item = (&String, [f64; 4])> {
        self.ways.0.iter().map(|(id, w)| (id, w.bounds))
    }

    /// The bounds of alignment `id`.
    pub(crate) fn way(&self, id: &str) -> Option<[f64; 4]> {
        self.ways.0.get(id).map(|w| w.bounds)
    }

    /// The places of every structure.
    pub(crate) fn everywhere(&self) -> impl Iterator<Item = &[f64; 3]> {
        self.of.values().map(|p| &p.at)
    }

    /// The structures of route `route`.
    pub(crate) fn on_route(&self, route: &str) -> impl Iterator<Item = &String> {
        self.on.get(route).into_iter().flatten()
    }

    /// The structures in the cells meeting bounds `b` (x0, y0, x1, y1)
    /// grown by `grow` m: candidates, each tested by the caller.
    pub(crate) fn structures_near(&self, b: [f64; 4], grow: f64) -> BTreeSet<&String> {
        let (lo, hi) = ([b[0] - grow, b[1] - grow], [b[2] + grow, b[3] + grow]);
        let mut out = BTreeSet::new();
        let Some(cells) = Cells::touched(lo, hi, self.cell, self.cells.len() as u64) else {
            let (lo, hi) = (self.cell_of(lo), self.cell_of(hi));
            // Fewer cells held than asked: every held cell looked at.
            for (c, ids) in &self.cells {
                if (lo.0..=hi.0).contains(&c.0) && (lo.1..=hi.1).contains(&c.1) {
                    out.extend(ids.iter());
                }
            }
            return out;
        };
        for ids in cells.iter().filter_map(|c| self.cells.get(&c)) {
            out.extend(ids.iter());
        }
        out
    }

    /// The longest span in plan, m (an upper bound).
    pub(crate) fn longest(&self) -> f64 {
        self.longest
    }

    /// Kept up to date after a command applied in place changed
    /// `changed` (the line and its `index` as they are now; `routes` the
    /// routes of a structure as it is now, with the alignments given).
    /// `linked`: every line object of `changed` was there before and
    /// refers to what it did. `false`: the index cannot follow (the line's
    /// settings changed) — drop it.
    pub(crate) fn changed(
        &mut self,
        line: &Line,
        index: &LineIndex,
        changed: &[(Kind, String)],
        linked: bool,
        routes: impl Fn(&Ways, &str) -> BTreeSet<String>,
    ) -> bool {
        self.reach.changed.extend(changed.iter().cloned());
        if changed.iter().any(|(k, _)| *k == Kind::Meta) {
            return false;
        }
        if !linked {
            self.reach
                .whole
                .get_or_insert("objects added, deleted or connected otherwise");
            // A route that came or went.
            let routes = changed.iter().filter(|(k, _)| *k == Kind::Route);
            (self.reach.routes).extend(routes.map(|(_, id)| id.clone()));
        }
        // The alignments changed and those through the points that changed;
        // the structures beside the segments that differ may be on other
        // routes. (Those tied to a point lie under it. A point that left an
        // alignment, or is gone, leaves an alignment changed.)
        let mut bent: BTreeSet<&String> = BTreeSet::new();
        for (k, id) in changed {
            match k {
                Kind::Alignment => {
                    bent.insert(id);
                }
                Kind::AlignmentPoint => {
                    bent.extend(index.referrers_of(Of::AlignmentPoint, id, Of::Alignment));
                }
                _ => {}
            }
        }
        let mut beside: BTreeSet<String> = BTreeSet::new();
        for a in bent {
            let now = (index.position(Of::Alignment, a))
                .map(|k| Way::of(line, index, &line.alignments[k]));
            let was = self.ways.0.get(a);
            let both = was.into_iter().chain(&now);
            (self.reach.routes).extend(both.map(|w| w.route.clone()));
            self.reach.bent = true;
            if was == now.as_ref() {
                continue;
            }
            let (boxes, points) = match (was, &now) {
                (Some(was), Some(now)) => (was.moved_to(now), was.led_otherwise(now)),
                (Some(w), None) | (None, Some(w)) => (vec![w.bounds], w.through.iter().collect()),
                (None, None) => unreachable!("the same, above"),
            };
            for b in boxes {
                if b.iter().all(|x| x.is_finite()) {
                    beside.extend(self.structures_near(b, REACH + 1.0).into_iter().cloned());
                }
            }
            self.reach.points.extend(points.into_iter().cloned());
            let bounds = was.map_or(NOWHERE, |w| w.bounds);
            if now.as_ref().map(|w| w.bounds) != Some(bounds) {
                self.reach.ways.entry(a.clone()).or_insert(bounds);
            }
            match now {
                Some(now) => self.ways.0.insert(a.clone(), now),
                None => self.ways.0.remove(a),
            };
        }
        let mut sections: BTreeSet<&String> = BTreeSet::new();
        for (k, id) in changed {
            match k {
                Kind::Structure => {
                    beside.remove(id);
                    self.placed_again(line, index, id, &routes);
                    if let Some(p) = self.of.get(id) {
                        self.reach.routes.extend(p.routes.iter().cloned());
                    }
                    sections.extend(index.referrers_of(Of::Structure, id, Of::Section));
                }
                Kind::Section => {
                    self.forget_section(id);
                    sections.insert(id);
                }
                _ => {}
            }
        }
        for id in &beside {
            self.placed_again(line, index, id, &routes);
        }
        for id in sections {
            self.longest = self.longest.max(spans_of(line, index, id));
        }
        if self.reach.moved.len() > MANY {
            self.reach.whole.get_or_insert("many structures moved");
            self.reach.many |= !self.reach.unfollowed;
            self.reach.unfollowed = true;
        }
        true
    }

    /// Whether it holds what `line` is: each structure's place and routes,
    /// the alignments, the sections' routes kept (`routes`: worked out
    /// afresh).
    pub(crate) fn same_as(
        &self,
        line: &Line,
        index: &LineIndex,
        routes: impl Fn(Kind, &str) -> BTreeSet<String>,
    ) -> Result<(), String> {
        if self.of.len() != line.structures.len() {
            return Err("the index by place holds other structures than the line".into());
        }
        for s in &line.structures {
            let Some(p) = self.of.get(&s.id) else {
                return Err(format!("structure {} is not in the index by place", s.id));
            };
            if p.at != s.position || p.routes != routes(Kind::Structure, &s.id) {
                return Err(format!(
                    "structure {}: its place or routes in the index by place are old",
                    s.id
                ));
            }
        }
        if self.ways.0 != Ways::of(line, index).0 {
            return Err("the alignments of the index by place are old".into());
        }
        for (id, r) in (self.sections.iter()).filter_map(|(id, r)| Some((id, r.get()?))) {
            if **r != routes(Kind::Section, id) {
                return Err(format!("section {id}: its routes kept are old"));
            }
        }
        Ok(())
    }

    /// The structures on other routes than `was` says, where the commands
    /// since the reach was last taken may have put one on others: also
    /// those no command names (an alignment moved off them, or to them).
    /// None: every object is on the routes it was on.
    pub(crate) fn rerouted(
        &self,
        was: impl Fn(&str, &BTreeSet<String>) -> bool,
    ) -> Option<Vec<String>> {
        self.reach.whole?;
        Some(
            (self.of.iter())
                .filter(|(id, p)| !was(id, &p.routes))
                .map(|(id, _)| id.clone())
                .collect(),
        )
    }

    fn forget_section(&mut self, id: &str) {
        self.sections.insert(id.to_owned(), OnceLock::new());
    }

    /// Structure `id` placed as it is now (or gone), noted in the reach.
    fn placed_again(
        &mut self,
        line: &Line,
        index: &LineIndex,
        id: &str,
        routes: &impl Fn(&Ways, &str) -> BTreeSet<String>,
    ) {
        let now = (index.structure(line, id)).map(|s| (s.position, routes(&self.ways, id)));
        let was = self.of.get(id);
        let same_routes = match (&was, &now) {
            (Some(w), Some((_, r))) => w.routes == *r,
            _ => false,
        };
        if let (true, Some(w), Some((at, _))) = (same_routes, was, &now) {
            if w.at == *at {
                return;
            }
            self.reach.moved.entry(id.to_owned()).or_insert(w.at);
        } else {
            self.reach
                .whole
                .get_or_insert("the routes of a structure changed");
            self.reach.rerouted.insert(id.to_owned());
            for r in (was.map(|w| &w.routes))
                .into_iter()
                .chain(now.as_ref().map(|(_, r)| r))
            {
                self.reach.routes.extend(r.iter().cloned());
            }
            for s in index.referrers_of(Of::Structure, id, Of::Section) {
                self.forget_section(s);
            }
        }
        match now {
            Some((at, r)) => self.put(id, at, r),
            None => self.take(id),
        }
    }
}

/// The candidates of an extent's picks (see the module's notes): every
/// one is tested by the caller.
pub(crate) struct Candidates<'a> {
    pub(crate) line: &'a Line,
    pub(crate) index: &'a LineIndex,
    pub(crate) places: &'a PlaceIndex,
    /// Every object a candidate (the whole scan).
    pub(crate) scan: bool,
}

impl Candidates<'_> {
    /// The structures that may be on `route`.
    pub(crate) fn structures_on(&self, route: &str) -> Vec<String> {
        if self.scan {
            return self.line.structures.iter().map(|s| s.id.clone()).collect();
        }
        self.places.on_route(route).cloned().collect()
    }

    /// The sections that may be on `route`: those through a structure on
    /// it.
    pub(crate) fn sections_on(&self, route: &str) -> BTreeSet<String> {
        if self.scan {
            return self.line.sections.iter().map(|s| s.id.clone()).collect();
        }
        self.places
            .on_route(route)
            .flat_map(|t| self.index.referrers_of(Of::Structure, t, Of::Section))
            .cloned()
            .collect()
    }

    /// The line objects that may be on `route`: the route, its
    /// alignments and their points, its structures, the sections through
    /// them, their spacers, and the jumpers at those structures and
    /// sections' structures, tapping those sections, or tapping such a
    /// jumper.
    pub(crate) fn on_route(&self, route: &str) -> Vec<(Kind, String)> {
        let l = self.line;
        let mut v = Vec::new();
        if self.scan {
            v.extend(l.routes.iter().map(|x| (Kind::Route, x.id.clone())));
            v.extend(l.alignments.iter().map(|x| (Kind::Alignment, x.id.clone())));
            v.extend(
                l.alignment_points
                    .iter()
                    .map(|x| (Kind::AlignmentPoint, x.id.clone())),
            );
            v.extend(l.structures.iter().map(|x| (Kind::Structure, x.id.clone())));
            v.extend(l.sections.iter().map(|x| (Kind::Section, x.id.clone())));
            v.extend(l.jumpers.iter().map(|x| (Kind::Jumper, x.id.clone())));
            v.extend(l.spacers.iter().map(|x| (Kind::Spacer, x.id.clone())));
            return v;
        }
        let index = self.index;
        v.push((Kind::Route, route.to_owned()));
        let mut points: BTreeSet<&String> = BTreeSet::new();
        for a in l.alignments.iter().filter(|a| a.route == route) {
            v.push((Kind::Alignment, a.id.clone()));
            points.extend(a.points.iter());
        }
        v.extend(
            points
                .into_iter()
                .map(|p| (Kind::AlignmentPoint, p.clone())),
        );
        let structures: BTreeSet<&String> = self.places.on_route(route).collect();
        let sections: BTreeSet<&String> = structures
            .iter()
            .flat_map(|t| index.referrers_of(Of::Structure, t, Of::Section))
            .collect();
        let mut at: BTreeSet<&String> = structures.clone();
        for id in &sections {
            if let Some(s) = index.section(l, id) {
                at.extend(s.points.iter().map(|p| &p.structure));
            }
        }
        let mut jumpers: BTreeSet<&String> = at
            .iter()
            .flat_map(|t| index.referrers_of(Of::Structure, t, Of::Jumper))
            .collect();
        jumpers.extend(
            sections
                .iter()
                .flat_map(|x| index.referrers_of(Of::Section, x, Of::Jumper)),
        );
        let mut todo: Vec<&String> = jumpers.iter().copied().collect();
        while let Some(j) = todo.pop() {
            for t in index.referrers_of(Of::Jumper, j, Of::Jumper) {
                if jumpers.insert(t) {
                    todo.push(t);
                }
            }
        }
        let spacers: BTreeSet<&String> = sections
            .iter()
            .flat_map(|x| index.referrers_of(Of::Section, x, Of::Spacer))
            .collect();
        v.extend(structures.into_iter().map(|x| (Kind::Structure, x.clone())));
        v.extend(sections.into_iter().map(|x| (Kind::Section, x.clone())));
        v.extend(jumpers.into_iter().map(|x| (Kind::Jumper, x.clone())));
        v.extend(spacers.into_iter().map(|x| (Kind::Spacer, x.clone())));
        v
    }

    /// The sections that may have a span within `grow` m of bounds `b`
    /// (x0, y0, x1, y1): those through a structure in the bounds grown by
    /// `grow` and the longest span (O17's C4: the perimeter of an export).
    pub(crate) fn sections_near(&self, b: [f64; 4], grow: f64) -> BTreeSet<String> {
        if self.scan {
            return self.line.sections.iter().map(|s| s.id.clone()).collect();
        }
        self.places
            .structures_near(b, grow + self.places.longest() + 1.0)
            .into_iter()
            .flat_map(|t| self.index.referrers_of(Of::Structure, t, Of::Section))
            .cloned()
            .collect()
    }

    /// The sections and the structures that may touch area `polygon`:
    /// the structures in its bounds, the sections through a structure in
    /// its bounds grown by the longest span.
    pub(crate) fn in_area(&self, polygon: &[[f64; 2]]) -> (BTreeSet<String>, BTreeSet<String>) {
        if self.scan {
            return (
                self.line.sections.iter().map(|s| s.id.clone()).collect(),
                self.line.structures.iter().map(|s| s.id.clone()).collect(),
            );
        }
        let mut b = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        for p in polygon {
            b = [
                b[0].min(p[0]),
                b[1].min(p[1]),
                b[2].max(p[0]),
                b[3].max(p[1]),
            ];
        }
        let sections = self
            .places
            .structures_near(b, self.places.longest() + 1.0)
            .into_iter()
            .flat_map(|t| self.index.referrers_of(Of::Structure, t, Of::Section))
            .cloned()
            .collect();
        let structures = self
            .places
            .structures_near(b, 1.0)
            .into_iter()
            .cloned()
            .collect();
        (sections, structures)
    }
}
