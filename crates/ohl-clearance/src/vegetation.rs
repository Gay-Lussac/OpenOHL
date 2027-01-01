// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Vegetation and danger trees: points near the wires of weather cases,
//! now and after they have grown (**grow-in**), and trees that could
//! reach a wire when they fall (**fall-in**), against every position of
//! every span checked ([`crate::positions`]: a case as it is, blown left
//! and right, the swing arc between, unbalanced ice).
//!
//! Distances are to the conductor's surface (iced in a case with ice),
//! as every clearance ([`crate::checks`]).
//!
//! - **Grow-in**: a vegetation point closer to a wire position (radially,
//!   to the nearest subconductor) than the required clearance plus the
//!   growth until the next cut (`growth_per_year × years`, grown in every
//!   direction) plus a buffer: d − r < c_req + g + b. Instead of the one
//!   radial distance a **rectangle** round the wire may be asked
//!   ([`VegetationParams::rectangle`]): nearer than the horizontal
//!   distance plus g + b **and** nearer than the vertical distance plus
//!   g + b ([`crate::positions::rectangle`]).
//! - **Fall-in**: a vegetation point of height h above the ground (the
//!   TIN below it) is taken as a tree top on a trunk straight below it,
//!   grown to h' = h + g; falling towards a wire point it turns about the
//!   edge of its root ball, a hinge at b_r = k·h' from the trunk, and
//!   sweeps the sector of radius L = √(h'² + b_r²) about the hinge down to
//!   where it rests on the ground ([`crate::fall::Tree`]). The margin is
//!   d_fall − r − A (A: the clearance allowance); negative: a danger
//!   tree. With k = 0 the hinge is the base and the margin the distance
//!   from the base to the wire's surface less h', as before.
//!
//! Results are per span (a span of a section): counts, the nearest point,
//! the worst fall-in, and the worst points by margin, each with the case
//! and position it was found in.
//!
//! How it is made fast (theory: How it is made fast): spans are indexed on
//! a plan grid with their reach; a point meets the spans of its cell, is
//! rejected by each span's capsule (every position within it), and is
//! compared with each position whose own bound can still beat the best
//! found; the root-ball search, the ground's resting angle and the
//! ground's shelter are worked out only for trees whose bound can count or
//! be reported. Points are checked in parallel blocks
//! ([`VegetationCheck::visit_parallel`]); results are merged per span.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use ohl_core::budget::Budget;
use ohl_core::grid::Cells;
use ohl_terrain::{Fan, Terrain};

use crate::checks::Wire;
use crate::fall::{CIRCLE_TOLERANCE, Tree};
use crate::found::{FoundBySpan, Met, Steps};
use crate::geometry::{P3, closest_on_segment, distance};
use crate::positions::{Positions, Shape, rectangle::RectangleGap};

/// Search margin beyond the clearance, m: the nearest point is reported
/// when within clearance + growth + buffer + this.
pub const SEARCH_MARGIN: f64 = 5.0;

/// Points per block of [`VegetationCheck::visit_parallel`] (about one
/// stored chunk of a point cloud).
pub const BLOCK: usize = 65_536;

/// Room for the conductor's own size in the search round a rectangle, m
/// ([`VegetationParams::near_reach`]).
const OUTER_ROOM: f64 = 1.0;

/// The grow-in zone as a rectangle round the wire (2026-12-25): a
/// horizontal and a vertical distance from the conductor's surface instead
/// of the radial one, each one value or by the voltage of the wire's
/// system. A point grows in when it is nearer than both, each with the
/// growth and the buffer added — the growth sideways as much as upward,
/// and below the wire as above it (**Conservative**: a tree gains most of
/// its height upward, and one standing higher than the wire grows away
/// from it).
#[derive(Debug, Clone, PartialEq)]
pub struct Rectangle {
    /// The horizontal distance, m.
    pub across: crate::rules::Requirement,
    /// The vertical distance, m.
    pub up: crate::rules::Requirement,
}

/// What the vegetation check looks for.
#[derive(Debug, Clone, PartialEq)]
pub struct VegetationParams {
    /// Required radial clearance from the wire c_req, m.
    pub clearance: f64,
    /// Growth per year, m.
    pub growth_per_year: f64,
    /// Years until the next cut.
    pub years: f64,
    /// Buffer b added to the clearance for grow-in (e.g. the survey's
    /// accuracy), m.
    pub buffer: f64,
    /// Look for trees that could fall onto the wires (needs the ground).
    pub fall_in: bool,
    /// Root-ball radius as a fraction k of the grown tree's height (0:
    /// the tree pivots at its base, as before 2026-10-20; default
    /// [`DEFAULT_ROOT_BALL`]).
    pub root_ball: f64,
    /// Clearance allowance A of a falling tree (flashover clearance,
    /// buffers), m (default [`DEFAULT_FALL_ALLOWANCE`]).
    pub fall_allowance: f64,
    /// A falling trunk goes on turning through the ground (down to
    /// straight below its hinge) instead of resting on it — as some
    /// programs do (decided 2026-11-05: "a toggle in the model to ignore the
    /// ground and continue the rotation … switched off by default"). On:
    /// a larger sector, more trees found below a steep slope; off (the
    /// default): the trunk rests on the ground.
    pub fall_through_ground: bool,
    /// Points lower than this above the ground are not trees, m.
    pub min_tree_height: f64,
    /// The tallest tree looked for, m (how far from the wires bases are
    /// searched).
    pub max_tree_height: f64,
    /// Largest horizontal distance from a vegetation point to the nearest
    /// ground point the ground surface is built from (a TIN vertex: a
    /// LiDAR ground point or a survey point) for its ground height — its
    /// tree base — to be taken, m (none: no limit). Beyond it the point
    /// has no base and no fall-in check (default
    /// [`DEFAULT_MAX_BASE_GROUND_DISTANCE`]).
    pub max_base_ground_distance: Option<f64>,
    /// Worst points kept per span.
    pub keep: usize,
    /// The required clearance by the voltage of each wire's system (its
    /// nominal voltage; an earthed wire: 0 kV), instead of `clearance`
    /// (the largest over the wires is then kept there for the search).
    pub clearance_by_voltage: Option<crate::rules::Requirement>,
    /// The fall-in clearance allowance A by voltage, instead of
    /// `fall_allowance`.
    pub allowance_by_voltage: Option<crate::rules::Requirement>,
    /// Grow-in by a horizontal and a vertical distance instead of the
    /// radial `clearance` (none, the default: radially).
    pub rectangle: Option<Rectangle>,
    /// Keep every grow-in and every fall-in point found
    /// ([`VegetationCheck::finish_found`]), not only the worst.
    pub keep_all: bool,
    /// The line's calculation level, for the rigid-structures note
    /// ([`crate::rigid_structures_at`]; 2026-11-24): the check itself
    /// solves rigid at every level.
    pub structures: ohl_line::StructuresInSolve,
}

// The danger-tree defaults (the decided 2026-10-20): the utility
// practice, the same in the application and the command line; a
// design-code plugin's preset may give others, and a user may set any
// (k = 0, A = 0 and no limit give the check as before 2026-10-20).

/// Default root-ball fraction k: a hinge at 5 % of the tree's height from
/// the trunk.
pub const DEFAULT_ROOT_BALL: f64 = 0.05;

/// Default clearance allowance A of a falling tree, m.
pub const DEFAULT_FALL_ALLOWANCE: f64 = 2.0;

/// Default largest distance from a tree base to a ground point, m
/// ([`VegetationParams::max_base_ground_distance`]).
pub const DEFAULT_MAX_BASE_GROUND_DISTANCE: f64 = 5.0;

/// Default search distance, m: the half width of the corridor around the
/// spans' chords in which vegetation points are read (and isoclearance
/// lines drawn).
pub const DEFAULT_SEARCH_DISTANCE: f64 = 50.0;

impl Default for VegetationParams {
    fn default() -> Self {
        Self {
            clearance: 5.0,
            growth_per_year: 0.0,
            years: 0.0,
            buffer: 0.0,
            fall_in: false,
            root_ball: DEFAULT_ROOT_BALL,
            fall_allowance: DEFAULT_FALL_ALLOWANCE,
            fall_through_ground: false,
            min_tree_height: 2.0,
            max_tree_height: 40.0,
            max_base_ground_distance: Some(DEFAULT_MAX_BASE_GROUND_DISTANCE),
            keep: 10,
            clearance_by_voltage: None,
            allowance_by_voltage: None,
            rectangle: None,
            keep_all: false,
            structures: ohl_line::StructuresInSolve::default(),
        }
    }
}

impl VegetationParams {
    /// Growth until the next cut, m.
    pub fn growth(&self) -> f64 {
        (self.growth_per_year * self.years).max(0.0)
    }

    /// How far from a wire's surface points are looked at for grow-in, m:
    /// the largest clearance required at the voltages `kvs` of the wires
    /// checked ([`Positions::voltages`]; an earthed wire: 0 kV) with the
    /// growth, the buffer and the search margin. With a rectangle: its
    /// corner's distance, the search margin and the conductor's size
    /// taken in both ways.
    ///
    /// The voltages are asked for because a distance by voltage has no
    /// reach without them: `clearance` alone is then only its base or a
    /// default (2026-12-25: points were read, and the spans for the
    /// unbalanced ice chosen, as far as that).
    pub fn near_reach(&self, kvs: &[f64]) -> f64 {
        let more = self.growth() + self.buffer + SEARCH_MARGIN;
        if let Some(r) = &self.rectangle {
            let to = |q: &crate::rules::Requirement| (q.largest(kvs) + more).max(0.0);
            return to(&r.across).hypot(to(&r.up)) + OUTER_ROOM;
        }
        let clearance = self
            .clearance_by_voltage
            .as_ref()
            .map_or(self.clearance, |r| r.largest(kvs));
        clearance + more
    }

    /// How far from a wire's surface tree bases are looked at for
    /// fall-in, m: the tallest tree grown, its root ball and the largest
    /// allowance at the voltages `kvs` of the wires checked (as
    /// [`VegetationParams::near_reach`]).
    pub fn fall_reach(&self, kvs: &[f64]) -> f64 {
        let h = self.max_tree_height + self.growth();
        let root = self.root_ball.max(0.0) * h;
        let allowance = self
            .allowance_by_voltage
            .as_ref()
            .map_or(self.fall_allowance, |r| r.largest(kvs));
        root + h.hypot(root) + allowance.max(0.0)
    }

    /// How far from a wire's surface the check looks, m: for grow-in and,
    /// when asked for, for fall-in.
    pub fn reach(&self, kvs: &[f64]) -> f64 {
        let near = self.near_reach(kvs);
        if self.fall_in {
            near.max(self.fall_reach(kvs))
        } else {
            near
        }
    }

    /// How far beside a wire of `kv`, in plan, a tree can count, m: what
    /// [`VegetationParams::reach`] looks at without its search margin (a
    /// rectangle: its distance across).
    fn needed(&self, kv: f64) -> f64 {
        let near = match &self.rectangle {
            Some(r) => r.across.largest(&[kv]) + self.growth() + self.buffer + OUTER_ROOM,
            None => self.near_reach(&[kv]) - SEARCH_MARGIN,
        };
        if self.fall_in {
            near.max(self.fall_reach(&[kv]))
        } else {
            near
        }
    }

    /// The note of the spans of `positions` beside which the point cloud
    /// has places without points (`gaps`) nearer than a tree can count
    /// (none: scanned as far as needed): each from its chord, the swing of
    /// its wire in every position added to what is needed.
    ///
    /// Cost: a look at the gaps near each span; stops with an error when
    /// `budget` runs out.
    pub fn scan_ends_note(
        &self,
        positions: &Positions,
        line: &ohl_line::Line,
        gaps: &ohl_terrain::scan::Gaps,
        budget: &Budget,
    ) -> Result<Option<String>, String> {
        let chords = crate::reach::Chords::of(line);
        let spans: Vec<(crate::checks::Wire, f64)> = positions
            .spans
            .iter()
            .enumerate()
            .map(|(k, s)| {
                let kv = s.wire.kv().unwrap_or(0.0);
                let chord = crate::checks::Wire {
                    points: vec![s.axis.a1, s.axis.a2],
                    ..s.wire.clone()
                };
                (chord, self.needed(kv) + positions.spread_of(k, &chords))
            })
            .collect();
        let wires: Vec<_> = spans.iter().map(|(w, needed)| (w, *needed)).collect();
        let ends = crate::not_checked::scan_ends_beside(&wires, gaps, budget)?;
        let mut not = crate::NotChecked::default();
        not.scan_ends("", &ends);
        Ok(not.notes().pop())
    }

    /// How far from the chords of `line`'s spans, in plan, points have to
    /// be read for the check of `positions` to see all it looks at, m: its
    /// reach, and how far the wires hang or swing from their chords
    /// ([`Positions::plan_spread`]).
    pub fn read_width(&self, positions: &Positions, line: &ohl_line::Line) -> f64 {
        self.reach(&positions.voltages()) + positions.plan_spread(line)
    }
}

/// One vegetation point near a span.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VegPoint {
    /// The point.
    pub point: P3,
    /// Its class.
    pub class: u8,
    /// Radial distance to the nearest position's surface, m (`INFINITY`:
    /// beyond the search).
    pub distance: f64,
    /// Nearest point of that position (its axis).
    pub wire_point: P3,
    /// The position it is nearest to ([`Positions::positions`]).
    pub position: Option<usize>,
    /// Height above the ground, m (none: no ground below it).
    pub height: Option<f64>,
    /// Fall-in margin d_fall − r − A, m (negative: it can reach a wire).
    pub fall_margin: Option<f64>,
    /// The position the tree comes nearest to when it falls.
    pub fall_position: Option<usize>,
    /// The wire point (axis) it falls towards.
    pub fall_point: Option<P3>,
    /// The required clearance applied (its span's wire's), m; with a
    /// rectangle its horizontal distance.
    pub required: f64,
    /// With a rectangle ([`VegetationParams::rectangle`]): the horizontal
    /// and vertical distances to the wire where the point is deepest in it
    /// (or nearest to it), and its margin, growth and buffer included;
    /// `distance` is then the straight one to that wire point.
    pub rectangle: Option<RectangleGap>,
    /// Its fall was found without the ground's resting angle: the margin
    /// is a lower bound (the tree's whole circle of radius L), worked out
    /// fully only for trees that count or are reported.
    bound_only: bool,
}

/// Why a vegetation point has no tree base ([`Questionable::why`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoBase {
    /// The ground surface has no height at its place (a hole, outside it).
    NoGroundBelow,
    /// No ground point within
    /// [`VegetationParams::max_base_ground_distance`] of it in plan.
    GroundPointTooFar,
}

impl NoBase {
    /// The reason in words (`limit`: the search distance, m).
    pub fn words(self, limit: Option<f64>) -> String {
        match (self, limit) {
            (Self::NoGroundBelow, _) => "no ground below it".to_owned(),
            (Self::GroundPointTooFar, Some(l)) => format!("no ground point within {l} m"),
            (Self::GroundPointTooFar, None) => "no ground point near it".to_owned(),
        }
    }

    /// `no_ground_below` or `ground_point_too_far` (files).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NoGroundBelow => "no_ground_below",
            Self::GroundPointTooFar => "ground_point_too_far",
        }
    }

    /// Reads [`NoBase::as_str`].
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "no_ground_below" => Some(Self::NoGroundBelow),
            "ground_point_too_far" => Some(Self::GroundPointTooFar),
            _ => None,
        }
    }
}

/// A **questionable** vegetation point (decided 2026-11-11): one without a
/// tree base — so its fall cannot be worked out — standing where a tree
/// of the tallest height checked could reach a span. Not a finding and
/// not cleared: it is listed so that it is looked at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Questionable {
    /// The point.
    pub point: P3,
    /// Its class.
    pub class: u8,
    /// The nearest span in plan ([`Positions::spans`]).
    pub span: usize,
    /// Its distance in plan from that span's swept volume (the capsule of
    /// its positions), m; 0 inside it.
    pub distance: f64,
    /// Why it has no base.
    pub why: NoBase,
}

impl Questionable {
    /// Nearest to the wires first, then by place ([`by_place`]).
    fn order(&self, other: &Self) -> std::cmp::Ordering {
        self.distance
            .total_cmp(&other.distance)
            .then_with(|| by_place((self.point, self.class), (other.point, other.class)))
    }
}

/// The most questionable points kept in a check's list
/// ([`VegetationCheck::questionable`]): the nearest to the wires; the
/// count ([`VegetationCheck::questionable_points`]) is of all of them.
pub const QUESTIONABLE_KEPT: usize = 10_000;

/// A grow-in or fall-in point found
/// ([`VegetationCheck::finish_found`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Found {
    /// The point.
    pub point: P3,
    /// Its class.
    pub class: u8,
    /// Its grow-in margin (negative), m: grow-in.
    pub grow_margin: Option<f64>,
    /// Its fall-in margin (negative), m: fall-in.
    pub fall_margin: Option<f64>,
    /// It grows in: within the required clearance plus growth and buffer
    /// of a position.
    pub grows: bool,
    /// It can fall onto a wire (a danger tree).
    pub falls: bool,
    /// The position it is nearest to (grow-in).
    pub position: Option<usize>,
    /// The position its fall comes nearest to (fall-in).
    pub fall_position: Option<usize>,
    /// The tree's base (its top straight above it), fall-in.
    pub base: Option<P3>,
}

impl VegPoint {
    /// The grow-in margin (distance − growth − buffer − required; with a
    /// rectangle the larger of its two), m: negative, it grows in.
    pub fn grow_margin(&self, p: &VegetationParams) -> f64 {
        match self.rectangle {
            Some(r) => r.margin,
            None => self.distance - p.growth() - p.buffer - self.required,
        }
    }

    /// The smaller of the grow-in margin and the fall-in margin, m.
    pub fn margin(&self, p: &VegetationParams) -> f64 {
        let near = self.grow_margin(p);
        self.fall_margin.map_or(near, |f| near.min(f))
    }

    /// What the nearest point is chosen by: the distance, with a rectangle
    /// the margin.
    fn nearness(&self) -> f64 {
        self.rectangle.map_or(self.distance, |r| r.margin)
    }

    /// Order of the worst list: by margin, then by place ([`by_place`]).
    fn order(&self, other: &Self, p: &VegetationParams) -> std::cmp::Ordering {
        self.margin(p)
            .total_cmp(&other.margin(p))
            .then_with(|| by_place((self.point, self.class), (other.point, other.class)))
    }

    /// Whether it is named before `other`, equally near: the first by its
    /// place ([`by_place`]).
    fn before(&self, other: &Self) -> bool {
        by_place((self.point, self.class), (other.point, other.class)).is_lt()
    }
}

/// Which of two points equally near is named first: by x, then y, then z,
/// then the class (2026-12-28). So the same point is named in whatever
/// order the points come and however they are shared between the cores.
fn by_place(a: (P3, u8), b: (P3, u8)) -> std::cmp::Ordering {
    (0..3)
        .map(|k| a.0[k].total_cmp(&b.0[k]))
        .find(|o| o.is_ne())
        .unwrap_or_else(|| a.1.cmp(&b.1))
}

/// The vegetation found near one span.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WireVegetation {
    /// Points closer than the clearance plus growth and buffer (grow-in).
    pub encroaching: u64,
    /// Points of trees that could fall onto the span (fall-in).
    pub fall_in: u64,
    /// The nearest point within the search (the worst grow-in; with a
    /// rectangle the one of the smallest margin); of several equally near
    /// the first by x, y, z.
    pub nearest: Option<VegPoint>,
    /// The tree with the smallest fall-in margin; of several the first by
    /// x, y, z.
    pub worst_fall: Option<VegPoint>,
    /// The worst points by margin (grow-in or fall-in), worst first.
    pub worst: Vec<VegPoint>,
}

impl WireVegetation {
    fn merge(&mut self, other: WireVegetation, p: &VegetationParams) {
        self.encroaching += other.encroaching;
        self.fall_in += other.fall_in;
        if let Some(n) = other.nearest
            && self.nearest.is_none_or(|m| {
                n.nearness() < m.nearness() || (n.nearness() == m.nearness() && n.before(&m))
            })
        {
            self.nearest = Some(n);
        }
        if let Some(f) = other.worst_fall {
            let fm = f.fall_margin.unwrap_or(f64::INFINITY);
            if self.worst_fall.is_none_or(|m| {
                let mm = m.fall_margin.unwrap_or(f64::INFINITY);
                fm < mm || (fm == mm && f.before(&m))
            }) {
                self.worst_fall = Some(f);
            }
        }
        self.worst.extend(other.worst);
        if self.worst.len() >= 4 * p.keep.max(1) {
            self.worst.sort_by(|a, b| a.order(b, p));
            self.worst.truncate(p.keep);
        }
    }
}

/// Spans on a plan grid: each in the cells its capsule and the reach
/// cover.
#[derive(Debug, Clone)]
pub struct SpanIndex {
    cell: f64,
    cells: HashMap<(i64, i64), Vec<u32>>,
    /// The spans of more than [`SpanIndex::MOST`] cells, in none of them:
    /// near every place.
    long: Vec<u32>,
}

impl SpanIndex {
    /// The most cells looked through for one span (cells of 10 m: 10 km
    /// slantwise).
    const MOST: u64 = 1 << 20;

    /// Indexes the spans of `positions` for points up to `reach` (m) from
    /// their capsules, on cells of `cell` m.
    pub fn new(positions: &Positions, reach: f64, cell: f64) -> Self {
        let mut cells: HashMap<(i64, i64), Vec<u32>> = HashMap::new();
        let mut long = Vec::new();
        for (k, s) in positions.spans.iter().enumerate() {
            let r = s.capsule + reach;
            let (a, b) = (s.axis.a1, s.axis.a2);
            let (x0, x1) = (a[0].min(b[0]) - r, a[0].max(b[0]) + r);
            let (y0, y1) = (a[1].min(b[1]) - r, a[1].max(b[1]) + r);
            // Cells within r of the axis in plan.
            let Some(around) = Cells::touched([x0, y0], [x1, y1], cell, Self::MOST) else {
                long.push(k as u32);
                continue;
            };
            for (i, j) in around.iter() {
                let (cx, cy) = ((i as f64 + 0.5) * cell, (j as f64 + 0.5) * cell);
                let (q, _) =
                    closest_on_segment([cx, cy, 0.0], [a[0], a[1], 0.0], [b[0], b[1], 0.0]);
                if (q[0] - cx).hypot(q[1] - cy) <= r + cell * std::f64::consts::FRAC_1_SQRT_2 {
                    cells.entry((i, j)).or_default().push(k as u32);
                }
            }
        }
        Self { cell, cells, long }
    }

    /// The spans that may be within reach of plan position (x, y).
    pub fn near(&self, x: f64, y: f64) -> impl Iterator<Item = u32> {
        let at = |v: f64| (v / self.cell).floor() as i64;
        let cell = self.cells.get(&(at(x), at(y)));
        cell.into_iter().flatten().chain(&self.long).copied()
    }
}

/// The spans with one of `points` (plan) within `reach` (m) of their
/// capsule in plan: the spans with vegetation within reach, where the
/// unbalanced ice is solved (most spans over fields have none).
pub fn spans_near(
    positions: &Positions,
    reach: f64,
    points: impl IntoIterator<Item = [f64; 2]>,
) -> Vec<usize> {
    let mut near = SpansNear::new(positions, reach);
    points.into_iter().for_each(|p| near.add(p));
    near.spans()
}

/// [`spans_near`] of points given one after the other, not held.
pub struct SpansNear<'a> {
    positions: &'a Positions,
    reach: f64,
    index: SpanIndex,
    near: Vec<bool>,
}

impl<'a> SpansNear<'a> {
    /// None of them near yet.
    pub fn new(positions: &'a Positions, reach: f64) -> Self {
        Self {
            positions,
            reach,
            index: SpanIndex::new(positions, reach, 10f64.max(reach / 4.0)),
            near: vec![false; positions.spans.len()],
        }
    }

    /// Takes a point (plan) into account.
    pub fn add(&mut self, p: [f64; 2]) {
        for s in self.index.near(p[0], p[1]) {
            let s = s as usize;
            if self.near[s] {
                continue;
            }
            let sp = &self.positions.spans[s];
            let (a, b) = (sp.axis.a1, sp.axis.a2);
            let (q, _) =
                closest_on_segment([p[0], p[1], 0.0], [a[0], a[1], 0.0], [b[0], b[1], 0.0]);
            if (q[0] - p[0]).hypot(q[1] - p[1]) - sp.capsule <= self.reach {
                self.near[s] = true;
            }
        }
    }

    /// The spans with a point near, in order.
    pub fn spans(&self) -> Vec<usize> {
        (0..self.near.len()).filter(|&s| self.near[s]).collect()
    }
}

/// The span nearest to (x, y) in plan among those of the point's cell:
/// its index and the distance in plan from its swept volume (its axis
/// less its capsule radius; 0 inside), m.
fn nearest_span_in_plan(
    positions: &Positions,
    index: &SpanIndex,
    x: f64,
    y: f64,
) -> Option<(usize, f64)> {
    index
        .near(x, y)
        .map(|s| {
            let sp = &positions.spans[s as usize];
            let (a, b) = (sp.axis.a1, sp.axis.a2);
            let (q, _) = closest_on_segment([x, y, 0.0], [a[0], a[1], 0.0], [b[0], b[1], 0.0]);
            let d = ((q[0] - x).hypot(q[1] - y) - sp.capsule).max(0.0);
            (s as usize, d)
        })
        .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)))
}

/// Whether a point of `ground` (a vertex of its triangles: a ground point
/// it is built from) lies within `limit` m of (x, y) in plan.
pub fn ground_point_within(ground: &Terrain, x: f64, y: f64, limit: f64) -> bool {
    let mut found = false;
    ground.triangles_near(x, y, limit, |corners| {
        found |= corners.iter().any(|c| (c[0] - x).hypot(c[1] - y) <= limit);
    });
    found
}

/// A fall found for a tree and a span.
#[derive(Debug, Clone, Copy)]
struct Fall {
    margin: f64,
    position: usize,
    point: P3,
    /// A lower bound only (the circle of radius L; not refined beyond
    /// the cutoff).
    bound_only: bool,
}

/// What a point's grow-in came to for a span: the distance (infinite:
/// beyond the search), the wire point, the position, and with a rectangle
/// the distances and margin in it.
type Grow = (f64, P3, Option<usize>, Option<RectangleGap>);

/// A span met by a point: its index, the grow-in found and the fall.
type Touched = (usize, Grow, Option<Fall>);

/// Counts of the work done (for the speed report).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Work {
    /// Point–span pairs met in the index.
    pub pairs: u64,
    /// Exact distances to positions worked out.
    pub distances: u64,
    /// Trees whose fall was worked out with the ground's resting angle.
    pub sectors: u64,
    /// Trees found sheltered by the ground (their nearest wire point
    /// below the resting trunk).
    pub sheltered: u64,
}

/// The vegetation check of the positions of a set of spans; feed points
/// with [`VegetationCheck::visit`] (or [`VegetationCheck::visit_parallel`]),
/// then take the results with [`VegetationCheck::finish`].
///
/// Cost: per point, the spans of its plan cell (a few), a capsule test
/// each, then the closest pieces of the positions that can still beat the
/// best: about 1 µs a point for one case; see the speed test
/// (`cargo test -p ohl-clearance --release -- --ignored speed`).
#[derive(Debug, Clone)]
pub struct VegetationCheck {
    params: VegetationParams,
    classes: [bool; 256],
    geometry: Arc<Positions>,
    index: Arc<SpanIndex>,
    results: Vec<WireVegetation>,
    /// Points looked at.
    pub points: u64,
    /// Points with no ground below them (no fall-in check).
    pub without_ground: u64,
    /// Of those, the points with a ground surface below them but no ground
    /// point within [`VegetationParams::max_base_ground_distance`].
    pub ground_too_far: u64,
    /// Of the points without ground, those within the fall reach
    /// ([`VegetationParams::fall_reach`]) of a span in plan, where a
    /// ground surface was given: the **questionable** points — a tree
    /// there could reach a wire and is not checked.
    pub questionable_points: u64,
    /// The questionable points kept ([`QUESTIONABLE_KEPT`] at most: the
    /// nearest to the wires); read them with
    /// [`VegetationCheck::questionable`].
    questionable: Vec<Questionable>,
    /// Points higher above the ground than the tallest tree
    /// ([`VegetationParams::max_tree_height`]) that a tree of their height
    /// could reach a span from: no tree is made of them, said
    /// ([`VegetationCheck::too_tall_note`]).
    pub too_tall: u64,
    /// The highest of them above the ground, m.
    pub tallest: f64,
    /// The work done.
    pub work: Work,
    touched: Vec<Touched>,
    scratch: Vec<(f64, usize)>,
    /// Per span: the required clearance and the fall-in allowance, m.
    required: Arc<Vec<f64>>,
    allowance: Arc<Vec<f64>>,
    /// Per span: the rectangle's vertical distance, m (none: radially).
    required_up: Option<Arc<Vec<f64>>>,
    /// How far from a wire's surface points are looked at for grow-in, and
    /// tree bases for fall-in, m: by the largest distances required of any
    /// wire checked.
    near_reach: f64,
    fall_reach: f64,
    /// Spans whose voltage is above a table's last row, in words.
    beyond: Vec<String>,
    /// Every grow-in and fall-in point (with
    /// [`VegetationParams::keep_all`]): those met here, those of the other
    /// cores' checks taken in; and which points are being checked: the
    /// call and the block.
    met: Met,
    others: Vec<Met>,
    now: (u32, u64),
    /// Tests: the findings as they were held before 2026-12-27.
    #[cfg(test)]
    wide: Vec<Vec<Found>>,
}

impl VegetationCheck {
    /// A check of `wires` (one case, each as it is) against points of
    /// `classes`.
    pub fn new(wires: Vec<Wire>, classes: &[u8], params: VegetationParams) -> Self {
        Self::with_positions(Arc::new(Positions::of_wires("", wires)), classes, params)
    }

    /// A check of every position of `positions` against points of
    /// `classes`.
    pub fn with_positions(
        positions: Arc<Positions>,
        classes: &[u8],
        params: VegetationParams,
    ) -> Self {
        let mut mask = [false; 256];
        for &c in classes {
            mask[c as usize] = true;
        }
        // Per span by its wire's voltage; the largest kept for the search.
        let mut params = params;
        let by = |rule: Option<&crate::rules::Requirement>, fixed: f64| -> Vec<f64> {
            positions
                .spans
                .iter()
                .map(|s| rule.map_or(fixed, |r| r.at_or_last(s.wire.kv().unwrap_or(0.0))))
                .collect()
        };
        let (across, up) = params
            .rectangle
            .as_ref()
            .map_or((None, None), |r| (Some(&r.across), Some(&r.up)));
        let required = by(
            across.or(params.clearance_by_voltage.as_ref()),
            params.clearance,
        );
        let required_up = up.map(|r| Arc::new(by(Some(r), 0.0)));
        let allowance = by(params.allowance_by_voltage.as_ref(), params.fall_allowance);
        // A voltage above a table's last row takes the last row's distance
        // (decided 2026-10-27: checked, with a warning in the report — on the
        // unsafe side, the table does not reach the voltage).
        let mut beyond = Vec::new();
        let radial = params
            .clearance_by_voltage
            .as_ref()
            .filter(|_| params.rectangle.is_none());
        for (what, rule) in [
            ("required clearance", radial),
            ("required horizontal distance", across),
            ("required vertical distance", up),
            ("fall-in allowance", params.allowance_by_voltage.as_ref()),
        ] {
            let Some(rule) = rule else { continue };
            let mut by_kv: std::collections::BTreeMap<String, Vec<String>> = Default::default();
            for sp in &positions.spans {
                let kv = sp.wire.kv().unwrap_or(0.0);
                if let Err(e) = rule.at(kv) {
                    by_kv.entry(e).or_default().push(format!(
                        "{} span {}",
                        sp.wire.section,
                        sp.wire.span + 1
                    ));
                }
            }
            for (e, spans) in by_kv {
                beyond.push(format!(
                    "{what}: {e}; the last row's distance is used — on the unsafe side, extend \
                     the table ({} span{}: {})",
                    spans.len(),
                    if spans.len() == 1 { "" } else { "s" },
                    spans.join(", ")
                ));
            }
        }
        beyond.push(crate::rigid_structures_at(params.structures));
        // Fall-in: a straight trunk under each point, no crown — said, not
        // on the safe side (2026-11-08).
        if params.fall_in {
            beyond.push(
                "NOT ON THE SAFE SIDE: fall-in with a straight trunk under each point and no \
                 crown — a leaning tree falls further one way and a crown reaches beyond its \
                 trunk, so a tree can reach a wire where the check says it cannot; no input \
                 for leaning trees or crowns yet: check them on site"
                    .to_owned(),
            );
        }
        if params.clearance_by_voltage.is_some() {
            params.clearance = required.iter().copied().fold(0.0, f64::max);
        }
        if params.allowance_by_voltage.is_some() {
            params.fall_allowance = allowance.iter().copied().fold(0.0, f64::max);
        }
        let kvs = positions.voltages();
        let (near_reach, fall_reach) = (params.near_reach(&kvs), params.fall_reach(&kvs));
        let reach = params.reach(&kvs);
        let n = positions.spans.len();
        let index = SpanIndex::new(&positions, reach, 10f64.max(reach / 4.0));
        Self {
            params,
            classes: mask,
            geometry: positions,
            index: Arc::new(index),
            results: vec![WireVegetation::default(); n],
            points: 0,
            without_ground: 0,
            ground_too_far: 0,
            questionable_points: 0,
            questionable: Vec::new(),
            too_tall: 0,
            tallest: 0.0,
            work: Work::default(),
            touched: Vec::new(),
            scratch: Vec::new(),
            required: Arc::new(required),
            allowance: Arc::new(allowance),
            required_up,
            near_reach,
            fall_reach,
            beyond,
            met: Met::default(),
            others: Vec::new(),
            now: (0, 0),
            #[cfg(test)]
            wide: vec![Vec::new(); n],
        }
    }

    /// The points' coordinates are thought to lie on `steps` (whole
    /// millimetres without it): the points found are held smaller where
    /// they do ([`crate::found`]). To be said before the first point.
    pub fn on_steps(mut self, steps: Steps) -> Self {
        self.met = Met::new(steps);
        self
    }

    /// How far from a wire's surface tree bases are looked at for fall-in,
    /// m ([`VegetationParams::fall_reach`] at the wires' voltages).
    pub fn fall_reach(&self) -> f64 {
        self.fall_reach
    }

    /// The questionable points, nearest to the wires first: every one
    /// when there are at most [`QUESTIONABLE_KEPT`], else the nearest
    /// that many ([`VegetationCheck::questionable_points`] counts all).
    pub fn questionable(&mut self) -> &[Questionable] {
        self.trim_questionable(0);
        &self.questionable
    }

    /// Sorts the questionable points and keeps the nearest
    /// [`QUESTIONABLE_KEPT`], once the list holds `from` or more.
    fn trim_questionable(&mut self, from: usize) {
        if self.questionable.len() >= from {
            self.questionable.sort_by(Questionable::order);
            self.questionable.truncate(QUESTIONABLE_KEPT);
        }
    }

    /// Warnings for the report: the spans whose voltage is above the last
    /// row of a distance table (checked with the last row's distance, on
    /// the unsafe side).
    pub fn warnings(&self) -> &[String] {
        &self.beyond
    }

    /// The note of the points higher than the tallest tree (none: no
    /// such point).
    pub fn too_tall_note(&self) -> Option<String> {
        (self.too_tall > 0).then(|| {
            format!(
                "NOT ON THE SAFE SIDE: {} point(s) near the wires stand higher above the ground \
                 than the tallest tree set ({} m), the highest {:.1} m: they are checked for \
                 growing in, not for falling in, and a tree that tall can reach the wires from \
                 farther away. Safe: a tallest tree of more than {:.1} m, if they are trees",
                self.too_tall, self.params.max_tree_height, self.tallest, self.tallest
            )
        })
    }

    /// The required clearance applied to each span, m (by its wire's
    /// voltage, or the one given); with a rectangle its horizontal
    /// distance.
    pub fn required(&self) -> &[f64] {
        &self.required
    }

    /// The rectangle's vertical distance applied to each span, m (none:
    /// the check is radial).
    pub fn required_up(&self) -> Option<&[f64]> {
        self.required_up.as_deref().map(Vec::as_slice)
    }

    /// The positions checked.
    pub fn positions(&self) -> &Arc<Positions> {
        &self.geometry
    }

    /// The span wires checked (one per span, as first solved).
    pub fn wires(&self) -> Vec<Wire> {
        self.geometry.spans.iter().map(|s| s.wire.clone()).collect()
    }

    /// The parameters.
    pub fn params(&self) -> &VegetationParams {
        &self.params
    }

    /// The same check with no point seen yet (for another thread).
    fn fresh(&self) -> Self {
        Self {
            results: vec![WireVegetation::default(); self.results.len()],
            points: 0,
            without_ground: 0,
            ground_too_far: 0,
            questionable_points: 0,
            questionable: Vec::new(),
            too_tall: 0,
            tallest: 0.0,
            work: Work::default(),
            touched: Vec::new(),
            scratch: Vec::new(),
            met: Met::new(self.met.steps()),
            others: Vec::new(),
            #[cfg(test)]
            wide: vec![Vec::new(); self.wide.len()],
            // What stays the same: not copied with all that was found.
            params: self.params.clone(),
            classes: self.classes,
            geometry: self.geometry.clone(),
            index: self.index.clone(),
            required: self.required.clone(),
            allowance: self.allowance.clone(),
            required_up: self.required_up.clone(),
            near_reach: self.near_reach,
            fall_reach: self.fall_reach,
            beyond: self.beyond.clone(),
            now: self.now,
        }
    }

    /// Takes in what `other` (the same check) found.
    pub fn merge(&mut self, other: VegetationCheck) {
        self.points += other.points;
        self.without_ground += other.without_ground;
        self.ground_too_far += other.ground_too_far;
        self.questionable_points += other.questionable_points;
        self.questionable.extend(other.questionable);
        self.trim_questionable(2 * QUESTIONABLE_KEPT);
        self.too_tall += other.too_tall;
        self.tallest = self.tallest.max(other.tallest);
        self.work.pairs += other.work.pairs;
        self.work.distances += other.work.distances;
        self.work.sectors += other.work.sectors;
        self.work.sheltered += other.work.sheltered;
        for (r, o) in self.results.iter_mut().zip(other.results) {
            r.merge(o, &self.params);
        }
        self.others.push(other.met);
        self.others.extend(other.others);
        #[cfg(test)]
        for (w, o) in self.wide.iter_mut().zip(other.wide) {
            w.extend(o);
        }
    }
}

/// What the fall-in search reads: the positions, the parameters and the
/// allowance of each span.
#[derive(Clone, Copy)]
struct Fixed<'a> {
    geo: &'a Positions,
    params: &'a VegetationParams,
    allowance: &'a [f64],
}

impl Fixed<'_> {
    /// The fall-in allowance A of position `k`'s span, m.
    fn allowance_of(&self, k: usize) -> f64 {
        self.allowance[self.geo.positions[k].span]
    }

    /// The fall-in margin of `tree` against position `k` from the
    /// smallest centre-line distance `d` of its hinge circle.
    fn margin_from(&self, tree: &Tree, h: f64, k: usize, d: f64) -> f64 {
        let p = self.params;
        let db = self.geo.positions[k].shape.off_surface(d);
        let a = self.allowance_of(k);
        if tree.root == 0.0 {
            (db - h) - p.growth() - a
        } else {
            (db - tree.length) - a
        }
    }

    /// The fall of `tree` (top height `h` above the ground) onto span
    /// `span`: the smallest margin over its positions. A margin from
    /// `cutoff` up is a lower bound (not refined). With `ground`, the
    /// resting angle is applied to a margin below `cutoff`.
    #[allow(clippy::too_many_arguments)]
    fn fall(
        &self,
        work: &mut Work,
        scratch: &mut Vec<(f64, usize)>,
        ground: Option<&Terrain>,
        tree: &Tree,
        h: f64,
        span: usize,
        cutoff: f64,
    ) -> Option<Fall> {
        let geo = self.geo;
        let s = &geo.spans[span];
        let pb = s.axis.polar(tree.base);
        let tb = pb.along;
        // The span's bound first (all its positions' bands together): the
        // hinge circle is within b_r of the base.
        if s.positions.is_empty() {
            return None;
        }
        let near = s.bands.lower(&pb, f64::INFINITY) - tree.root - s.outer;
        let span_bound = if tree.root == 0.0 {
            (near - h) - self.params.growth() - self.allowance[span]
        } else {
            (near - tree.length) - self.allowance[span]
        };
        if span_bound >= cutoff {
            return Some(Fall {
                margin: span_bound,
                position: s.positions[0],
                point: tree.base,
                bound_only: true,
            });
        }
        // Each position's bound. Only those below the cutoff are looked at.
        scratch.clear();
        let mut lowest = (f64::INFINITY, usize::MAX);
        let mut outside = f64::INFINITY;
        for &k in &s.positions {
            let pos = &geo.positions[k];
            let lb = self.margin_from(tree, h, k, pos.bands.lower(&pb, f64::INFINITY) - tree.root);
            if lb < lowest.0 {
                lowest = (lb, k);
            }
            if lb < cutoff {
                scratch.push((lb, k));
            } else {
                outside = outside.min(lb);
            }
        }
        if lowest.1 == usize::MAX {
            return None;
        }
        let bound = Fall {
            margin: lowest.0,
            position: lowest.1,
            point: tree.base,
            bound_only: true,
        };
        if scratch.is_empty() {
            return Some(bound);
        }
        scratch.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Pass 1: the circle of radius L (no ground), smallest margin.
        // Entries: (margin or its lower bound, position, wire point,
        // centre-line distance, worked out: found rather than stopped at
        // the limit).
        let mut best: Option<Fall> = None;
        let mut entries: Vec<(f64, usize, P3, f64, bool)> = Vec::new();
        let order = std::mem::take(scratch);
        for (n, &(lb, k)) in order.iter().enumerate() {
            let limit = best.map_or(cutoff, |b| b.margin.min(cutoff));
            if lb >= limit {
                // The rest: their bounds only.
                entries.extend(
                    order[n..]
                        .iter()
                        .map(|&(lb, k)| (lb, k, tree.base, f64::NAN, false)),
                );
                break;
            }
            let shape = &geo.positions[k].shape;
            // The limit in centre-line distance.
            let to_d = limit - self.margin_from(tree, h, k, 0.0);
            if tree.root > 0.0 {
                // A tighter bound first: the hinge circle is within b_r of
                // the base.
                let (d0, _) = shape.nearest_axis(tree.base, tb);
                if d0 - tree.root >= to_d {
                    let m = self.margin_from(tree, h, k, d0 - tree.root);
                    entries.push((m, k, tree.base, f64::NAN, false));
                    continue;
                }
            }
            work.distances += 1;
            let (d, q) = shape.nearest_circle(tree.base, tree.root, tb, to_d);
            let m = self.margin_from(tree, h, k, d);
            let found = tree.root == 0.0 || m < limit;
            entries.push((m, k, q, d, found));
            if best.is_none_or(|b| m < b.margin) {
                best = Some(Fall {
                    margin: m,
                    position: k,
                    point: q,
                    bound_only: true,
                });
            }
        }
        *scratch = order;
        let floor = entries.iter().map(|e| e.0).fold(outside, f64::min);
        let Some(mut best) = best else {
            return Some(Fall {
                margin: floor,
                ..bound
            });
        };
        if best.margin >= cutoff {
            best.margin = best.margin.min(floor);
            return Some(best);
        }
        let Some(ground) = ground else {
            best.bound_only = false;
            return Some(best);
        };
        // Pass 2: the sector, resting on the ground. The circle's margin
        // bounds it from below; positions in that order until the bound
        // passes the best found (those only bounded in pass 1 as well: a
        // sheltered position can leave another one the nearest).
        entries.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut exact: Option<Fall> = None;
        let mut around = tree.around(ground);
        for (m, k, q, d, found) in entries {
            if exact.is_some_and(|e| m >= e.margin) {
                break;
            }
            let shape = &geo.positions[k].shape;
            let (d, q) = if found {
                (d, q)
            } else {
                work.distances += 1;
                let (d, q) = shape.nearest_circle(tree.base, tree.root, tb, f64::INFINITY);
                if exact.is_some_and(|e| self.margin_from(tree, h, k, d) >= e.margin) {
                    continue;
                }
                (d, q)
            };
            work.sectors += 1;
            let (rho, zeta, dir) = tree.plane(q);
            // (Above the standing trunk: outside, whatever the ground.)
            let inside = zeta.atan2(rho - tree.root) <= tree.theta0
                && self
                    .resting(tree, &mut around, (rho, zeta, dir))
                    .is_none_or(|theta| tree.in_sector(rho, zeta, theta));
            let value = if inside {
                Fall {
                    margin: self.margin_from(tree, h, k, d),
                    position: k,
                    point: q,
                    bound_only: false,
                }
            } else {
                work.sheltered += 1;
                self.sheltered_fall(&mut around, tree, k)
            };
            if exact.is_none_or(|e| value.margin < e.margin) {
                exact = Some(value);
            }
        }
        exact
    }

    /// The angle a falling tree's trunk rests at along `dir`: on the
    /// ground ([`Tree::theta_min`]), or — the ground ignored
    /// ([`VegetationParams::fall_through_ground`]) — straight below its
    /// hinge, as where there is no ground. None where the trunk is certain
    /// to pass the wire point (ρ, ζ) before it rests
    /// ([`Tree::rests_above`]): the point is then within the sector's
    /// angles, and the angle itself is not needed.
    fn resting(
        &self,
        tree: &Tree,
        around: &mut Fan<'_, Tree>,
        (rho, zeta, dir): (f64, f64, [f64; 2]),
    ) -> Option<f64> {
        if self.params.fall_through_ground {
            return Some(-std::f64::consts::FRAC_PI_2);
        }
        let seen = zeta.atan2(rho - tree.root);
        if (-std::f64::consts::FRAC_PI_2..=tree.theta0).contains(&seen) {
            tree.rests_above(around, dir, seen)
        } else {
            let down = -std::f64::consts::FRAC_PI_2;
            Some(tree.rests_above(around, dir, down).unwrap_or(down))
        }
    }

    /// The fall of `tree` onto position `k` whose nearest point lies
    /// outside the sector's angles: the smallest of the sector distance
    /// along its wire, by the bound of a distance (it changes no faster
    /// than the wire point moves), each piece cut until its bound is
    /// within [`CIRCLE_TOLERANCE`] of the best (the bound reported). A
    /// swing arc is taken by its circle value (**Conservative**: the
    /// ground's shelter is not credited on an arc).
    fn sheltered_fall(&self, around: &mut Fan<'_, Tree>, tree: &Tree, k: usize) -> Fall {
        let shape = &self.geo.positions[k].shape;
        let a = self.allowance_of(k);
        let margin = |d: f64| shape.off_surface(d) - a;
        let Shape::Wire(w) = shape else {
            let span = &self.geo.spans[self.geo.positions[k].span];
            let (d, q) = shape.nearest_circle(
                tree.base,
                tree.root,
                span.axis.along(tree.base),
                f64::INFINITY,
            );
            return Fall {
                margin: margin(d - tree.length),
                position: k,
                point: q,
                bound_only: false,
            };
        };
        let mut f = |q: P3| {
            let (rho, zeta, dir) = tree.plane(q);
            match self.resting(tree, around, (rho, zeta, dir)) {
                // As [`Tree::fall_distance`] within the sector.
                None => (rho - tree.root).hypot(zeta) - tree.length,
                Some(theta) => tree.fall_distance(rho, zeta, theta),
            }
        };
        let pts = &w.wire.points;
        // Pieces by their bound: base distance less the root and L.
        let mut pieces: Vec<(f64, usize)> = pts
            .windows(2)
            .enumerate()
            .map(|(i, s)| {
                let (q, _) = closest_on_segment(tree.base, s[0], s[1]);
                (distance(tree.base, q) - tree.root - tree.length, i)
            })
            .collect();
        pieces.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut best = (f64::INFINITY, pts[0]);
        let mut bound = f64::INFINITY;
        let mut evaluations = 0usize;
        for (lb, i) in pieces {
            if lb >= best.0 {
                break;
            }
            let (a, b) = (pts[i], pts[i + 1]);
            let len = distance(a, b);
            let at = |t: f64| {
                [
                    a[0] + t * (b[0] - a[0]),
                    a[1] + t * (b[1] - a[1]),
                    a[2] + t * (b[2] - a[2]),
                ]
            };
            let (fa, fb) = (f(a), f(b));
            for (v, q) in [(fa, a), (fb, b)] {
                if v < best.0 {
                    best = (v, q);
                }
            }
            let mut open = vec![(0.0, 1.0, fa, fb)];
            while let Some((t0, t1, f0, f1)) = open.pop() {
                let w = (t1 - t0) * len;
                let low = (0.5 * (f0 + f1) - 0.5 * w).max(lb);
                if low >= best.0 - CIRCLE_TOLERANCE || evaluations > 20_000 {
                    bound = bound.min(low);
                    continue;
                }
                let tm = 0.5 * (t0 + t1);
                let qm = at(tm);
                let fm = f(qm);
                evaluations += 1;
                if fm < best.0 {
                    best = (fm, qm);
                }
                open.push((t0, tm, f0, fm));
                open.push((tm, t1, fm, f1));
            }
        }
        let d = best.0.min(bound);
        Fall {
            margin: margin(d),
            position: k,
            point: best.1,
            bound_only: false,
        }
    }
}

impl VegetationCheck {
    /// Takes one point into account, with the ground below it for the
    /// fall-in check.
    pub fn visit(&mut self, ground: Option<&Terrain>, x: f64, y: f64, z: f64, class: u8) {
        if !self.classes[class as usize] {
            return;
        }
        self.points += 1;
        let p = [x, y, z];
        let geo: &Positions = &self.geometry;
        let index: &SpanIndex = &self.index;
        let params = &self.params;
        let fixed = Fixed {
            geo,
            params,
            allowance: &self.allowance,
        };
        let required: &[f64] = &self.required;
        let growth = params.growth();
        let (near_reach, fall_reach) = (self.near_reach, self.fall_reach);
        let mut g = ground.and_then(|t| t.height(x, y));
        let mut why = NoBase::NoGroundBelow;
        if params.fall_in
            && let (Some(t), Some(_), Some(limit)) = (ground, g, params.max_base_ground_distance)
            && !ground_point_within(t, x, y, limit)
        {
            g = None;
            why = NoBase::GroundPointTooFar;
            self.ground_too_far += 1;
        }
        if params.fall_in && g.is_none() {
            self.without_ground += 1;
            // Questionable (2026-11-11): where a tree of the tallest height
            // checked could reach a span. Without any ground surface no
            // point has a base: the caller says that once.
            if ground.is_some()
                && let Some((span, distance)) = nearest_span_in_plan(geo, index, x, y)
                && distance <= fall_reach
            {
                self.questionable_points += 1;
                self.questionable.push(Questionable {
                    point: p,
                    class,
                    span,
                    distance,
                    why,
                });
                if self.questionable.len() >= 2 * QUESTIONABLE_KEPT {
                    self.questionable.sort_by(Questionable::order);
                    self.questionable.truncate(QUESTIONABLE_KEPT);
                }
            }
        }
        let height = g.map(|g| z - g);
        let is_tree = params.fall_in
            && height.is_some_and(|h| h >= params.min_tree_height && h <= params.max_tree_height);
        if params.fall_in
            && let Some(h) = height.filter(|h| *h > params.max_tree_height)
            && nearest_span_in_plan(geo, index, x, y)
                .is_some_and(|n| n.1 <= fall_reach + h - params.max_tree_height)
        {
            self.too_tall += 1;
            self.tallest = self.tallest.max(h);
        }
        let base = [x, y, g.unwrap_or(z)];
        let tree =
            is_tree.then(|| Tree::new(base, height.unwrap_or(0.0) + growth, params.root_ball));
        let mut touched = std::mem::take(&mut self.touched);
        touched.clear();
        for sp in index.near(x, y) {
            let sp = sp as usize;
            self.work.pairs += 1;
            let s = &geo.spans[sp];
            // Grow-in: the capsule, then each position whose bound can
            // still beat the best.
            let ad = s.axis.distance(p);
            let mut grow: Grow = (f64::INFINITY, p, None, None);
            let pp = s.axis.polar(p);
            if let Some(up) = &self.required_up {
                // The rectangle: the smallest margin over the positions
                // that can still beat the best. Farther from a centre line
                // than the corner of the rectangle widened by a margin m,
                // the margin is above m.
                let more = growth + params.buffer;
                let (h, v) = (required[sp] + more, up[sp] + more);
                let mut best = SEARCH_MARGIN;
                let reach = |outer: f64, m: f64| {
                    let side = |x: f64| (x + outer + m).max(0.0);
                    side(h).hypot(side(v))
                };
                let far = reach(s.outer, best);
                if ad - s.capsule <= far && s.bands.lower(&pp, far) <= far {
                    for &k in &s.positions {
                        let pos = &geo.positions[k];
                        let far = reach(pos.shape.outer(), best);
                        if pos.bands.lower(&pp, far) >= far {
                            continue;
                        }
                        self.work.distances += 1;
                        if let Some(r) = pos.shape.in_rectangle(p, pp.along, h, v, best) {
                            best = r.margin;
                            let d = distance(p, r.at) - pos.shape.outer();
                            grow = (d, r.at, Some(k), Some(r));
                        }
                    }
                }
            } else if ad - s.capsule <= near_reach
                && s.bands.lower(&pp, near_reach + s.outer) - s.outer <= near_reach
            {
                let t = pp.along;
                for &k in &s.positions {
                    let pos = &geo.positions[k];
                    let outer = pos.shape.outer();
                    let lower = pos.bands.lower(&pp, near_reach.min(grow.0) + outer) - outer;
                    if lower > near_reach || lower >= grow.0 {
                        continue;
                    }
                    self.work.distances += 1;
                    let (d, q) = pos.shape.nearest_surface(p, t, near_reach);
                    if d < grow.0 {
                        grow = (d, q, Some(k), None);
                    }
                }
            }
            // Fall-in: up to the fall reach of the capsule.
            let mut fall = None;
            if let Some(tree) = &tree
                && s.axis.distance(base) - s.capsule <= fall_reach
            {
                let worst = self.results[sp]
                    .worst_fall
                    .and_then(|v| v.fall_margin)
                    .unwrap_or(f64::INFINITY);
                // Exactly worked out when it may count (< 0) or be the
                // worst fall, or as bad as it (named by its place); the
                // nearest and the worst list are made exact below.
                let cutoff = if worst < 0.0 { 0.0 } else { worst.next_up() };
                fall = fixed.fall(
                    &mut self.work,
                    &mut self.scratch,
                    ground,
                    tree,
                    height.unwrap_or(0.0),
                    sp,
                    cutoff,
                );
            }
            if grow.0.is_finite() || fall.is_some() {
                touched.push((sp, grow, fall));
            }
        }
        for &mut (sp, (d, q, position, rectangle), ref mut fall) in &mut touched {
            let grow_margin = match rectangle {
                Some(r) => r.margin,
                None => d - growth - params.buffer - required[sp],
            };
            let encroaching = match rectangle {
                Some(r) => r.margin < 0.0,
                None => d - growth - params.buffer < required[sp],
            };
            let nearness = rectangle.map_or(d, |r| r.margin);
            let r = &self.results[sp];
            let sooner = |v: &VegPoint| by_place((p, class), (v.point, v.class)).is_lt();
            let becomes_nearest = d.is_finite()
                && r.nearest.is_none_or(|n| {
                    nearness < n.nearness() || (nearness == n.nearness() && sooner(&n))
                });
            let reported = becomes_nearest || (encroaching && params.keep > 0);
            if reported
                && let (Some(f), Some(tree)) = (*fall, &tree)
                && f.bound_only
            {
                *fall = fixed.fall(
                    &mut self.work,
                    &mut self.scratch,
                    ground,
                    tree,
                    height.unwrap_or(0.0),
                    sp,
                    f64::INFINITY,
                );
            }
            let fall_margin = fall.map(|f| f.margin);
            let vp = VegPoint {
                point: p,
                class,
                distance: d,
                wire_point: q,
                position,
                height,
                fall_margin,
                fall_position: fall.map(|f| f.position),
                fall_point: fall.map(|f| f.point),
                required: required[sp],
                rectangle,
                bound_only: fall.is_some_and(|f| f.bound_only),
            };
            let r = &mut self.results[sp];
            let falls = fall_margin.is_some_and(|f| f < 0.0);
            r.encroaching += u64::from(encroaching);
            r.fall_in += u64::from(falls);
            if params.keep_all && (encroaching || falls) {
                let found = Found {
                    point: p,
                    class,
                    grow_margin: encroaching.then_some(grow_margin),
                    fall_margin: fall_margin.filter(|_| falls),
                    grows: encroaching,
                    falls,
                    position: encroaching.then_some(position).flatten(),
                    fall_position: falls.then(|| fall.map(|f| f.position)).flatten(),
                    base: falls.then_some(base),
                };
                self.met.push(self.now, sp as u32, found);
                #[cfg(test)]
                self.wide[sp].push(found);
            }
            if becomes_nearest {
                r.nearest = Some(vp);
            }
            if let Some(f) = fall_margin
                && !vp.bound_only
                && r.worst_fall.is_none_or(|n| {
                    n.fall_margin
                        .is_none_or(|m| f < m || (f == m && vp.before(&n)))
                })
            {
                r.worst_fall = Some(vp);
            }
            if (encroaching || falls) && params.keep > 0 {
                r.worst.push(vp);
                if r.worst.len() >= 4 * params.keep {
                    r.worst.sort_by(|a, b| a.order(b, params));
                    r.worst.truncate(params.keep);
                }
            }
        }
        self.touched = touched;
    }

    /// Takes `items` into account in parallel blocks of [`BLOCK`] points
    /// (each item a point by `point`), on every core; results merged per
    /// span. Exit clause: `budget` (its time limit and cancel token,
    /// checked between blocks): an error, never a partial result.
    pub fn visit_parallel<T: Sync>(
        &mut self,
        ground: Option<&Terrain>,
        items: &[T],
        point: impl Fn(&T) -> (f64, f64, f64, u8) + Sync,
        budget: &Budget,
    ) -> Result<(), String> {
        self.visit_parallel_on(ohl_core::parallel::count(), ground, items, point, budget)
    }

    /// [`VegetationCheck::visit_parallel`] on at most `threads` threads.
    fn visit_parallel_on<T: Sync>(
        &mut self,
        threads: usize,
        ground: Option<&Terrain>,
        items: &[T],
        point: impl Fn(&T) -> (f64, f64, f64, u8) + Sync,
        budget: &Budget,
    ) -> Result<(), String> {
        let blocks = items.len().div_ceil(BLOCK);
        if blocks == 0 {
            return Ok(());
        }
        let threads = threads.min(blocks).max(1);
        let next = AtomicUsize::new(0);
        let stop = AtomicBool::new(false);
        let clock = budget.start();
        let template = self.fresh();
        // The points checked in this call, after those before it.
        let call = self.now.0 + 1;
        let mut parts: Vec<Result<VegetationCheck, String>> = Vec::new();
        std::thread::scope(|scope| {
            let handles: Vec<_> = (0..threads)
                .map(|_| {
                    let mut check = template.fresh();
                    let (next, stop, clock, point) = (&next, &stop, &clock, &point);
                    scope.spawn(move || {
                        loop {
                            if stop.load(Ordering::Relaxed) {
                                return Ok(check);
                            }
                            if let Err(e) = clock.check() {
                                stop.store(true, Ordering::Relaxed);
                                return Err(format!("vegetation check stopped: {e}"));
                            }
                            let b = next.fetch_add(1, Ordering::Relaxed);
                            if b >= blocks {
                                return Ok(check);
                            }
                            check.now = (call, b as u64);
                            for item in &items[b * BLOCK..((b + 1) * BLOCK).min(items.len())] {
                                let (x, y, z, c) = point(item);
                                check.visit(ground, x, y, z, c);
                            }
                        }
                    })
                })
                .collect();
            for h in handles {
                parts.push(h.join().unwrap_or_else(|_| Err("a thread failed".into())));
            }
        });
        let mut merged = Vec::new();
        for p in parts {
            merged.push(p?);
        }
        for p in merged {
            self.merge(p);
        }
        self.now = (call + 1, 0);
        Ok(())
    }

    /// The results, one per span (in the order of the positions' spans).
    pub fn finish(mut self) -> Vec<WireVegetation> {
        let p = &self.params;
        for r in &mut self.results {
            r.worst.sort_by(|a, b| a.order(b, p));
            r.worst.truncate(p.keep);
        }
        self.results
    }

    /// [`VegetationCheck::finish`], with every grow-in and fall-in point
    /// ([`VegetationParams::keep_all`]; none without it), span by span in
    /// the order of their places ([`FoundBySpan`]).
    pub fn finish_found(mut self) -> (Vec<WireVegetation>, FoundBySpan) {
        let mut met = vec![std::mem::take(&mut self.met)];
        met.append(&mut self.others);
        let spans = self.results.len();
        (self.finish(), FoundBySpan::of(met, spans))
    }
}

/// Header of [`to_csv`].
pub const CSV_HEADER: &str = "case,section,span,kind,encroaching,fall_in,class,x,y,z,distance_m,height_m,fall_margin_m,growth_m,margin_m\n";

/// One row per span with vegetation within the search, and its worst
/// points, as CSV (the form before the danger-tree positions: one case).
pub fn to_csv(
    case: &str,
    wires: &[Wire],
    results: &[WireVegetation],
    p: &VegetationParams,
) -> String {
    use std::fmt::Write as _;
    let mut out = String::from(CSV_HEADER);
    let f = |v: Option<f64>| v.map_or(String::new(), |v| format!("{v:.3}"));
    for (w, r) in wires.iter().zip(results) {
        for (kind, v) in rows(r) {
            let d = digits(v, p);
            let long = |v: Option<f64>| v.map_or(String::new(), |v| format!("{v:.d$}"));
            let _ = writeln!(
                out,
                "{},{},{},{kind},{},{},{},{:.3},{:.3},{:.3},{},{},{},{},{:.d$}",
                ohl_core::text::csv_field(case),
                ohl_core::text::csv_field(&w.section),
                w.span,
                r.encroaching,
                r.fall_in,
                v.class,
                v.point[0],
                v.point[1],
                v.point[2],
                long(v.distance.is_finite().then_some(v.distance)),
                f(v.height),
                long(v.fall_margin),
                f(Some(p.growth())),
                v.margin(p),
            );
        }
    }
    out
}

/// The digits of `v`'s distances and margins in a CSV: one that grows or
/// falls in shows it ([`crate::written::margin_digits`]).
fn digits(v: &VegPoint, p: &VegetationParams) -> usize {
    crate::written::margin_digits([v.margin(p)].into_iter().chain(v.fall_margin))
}

fn rows(r: &WireVegetation) -> Vec<(&'static str, &VegPoint)> {
    r.nearest
        .iter()
        .map(|v| ("nearest", v))
        .chain(r.worst_fall.iter().map(|v| ("worst_fall", v)))
        .chain(r.worst.iter().map(|v| ("worst", v)))
        .collect()
}

/// A span's structures in `line` as two CSV fields (2026-12-02; none:
/// two empty fields).
fn structure_fields(line: &ohl_line::Line, section: &str, span: usize) -> String {
    line.span_structures(section, span)
        .map(|s| ohl_core::text::csv_field(&s))
        .join(",")
}

/// The questionable points as rows of [`danger_csv`] (appended to it):
/// the kind says why — `questionable: no ground below it` —, the place
/// is the nearest span's (with its structures in `line`), the point's
/// class and coordinates given; no distance, height or margin (none
/// could be worked out).
pub fn questionable_csv(
    positions: &Positions,
    list: &[Questionable],
    p: &VegetationParams,
    line: &ohl_line::Line,
) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    for q in list {
        let w = &positions.spans[q.span].wire;
        let _ = writeln!(
            out,
            "{},{},{},{},{},{},,,{},{:.3},{:.3},{:.3},,,,,,,,{}",
            ohl_core::text::csv_field(&w.section),
            w.span,
            structure_fields(line, &w.section, w.span),
            ohl_core::text::csv_field(&w.circuit),
            ohl_core::text::csv_field(&w.phase),
            ohl_core::text::csv_field(&format!(
                "questionable: {}",
                q.why.words(p.max_base_ground_distance)
            )),
            q.class,
            q.point[0],
            q.point[1],
            q.point[2],
            if p.rectangle.is_some() { ",," } else { "" },
        );
    }
    out
}

/// What a report says of the questionable points: `listed` of `count`
/// (none: nothing to say), looked for within `reach` m of a span
/// ([`VegetationCheck::fall_reach`]). Starts with "NOT CHECKED".
pub fn questionable_note(count: u64, listed: usize, reach: f64) -> Option<String> {
    if count == 0 {
        return None;
    }
    let all = if listed as u64 >= count {
        "every one listed as questionable".to_owned()
    } else {
        format!("the {listed} nearest to the wires listed as questionable")
    };
    Some(format!(
        "NOT CHECKED, NOT ON THE SAFE SIDE: {count} vegetation point{} within {reach:.1} m of a span \
         in plan (the reach of the tallest tree checked) with no tree base — no ground below \
         {} or no ground point within the search distance: their fall-in is not worked out, \
         so such a tree could reach a wire unseen; {all} — give the ground there (terrain) or \
         check them on site",
        if count == 1 { "" } else { "s" },
        if count == 1 { "it" } else { "them" },
    ))
}

/// The columns [`danger_csv`] adds at its end with a rectangle
/// ([`VegetationParams::rectangle`]): the distances in plan and in height
/// to the wire point (their `distance_m` is the straight one).
pub const RECTANGLE_COLUMNS: &str = ",across_m,up_m";

/// Header of [`danger_csv`].
pub const DANGER_CSV_HEADER: &str = "section,span,from_structure,to_structure,circuit,phase,kind,grow_in,fall_in,class,x,y,z,distance_m,grow_case,grow_position,height_m,fall_margin_m,fall_case,fall_position,margin_m\n";

/// The danger-tree results as CSV: per span its counts (and its
/// structures in `line`), and its nearest point (the worst grow-in), its
/// worst fall-in and its worst points, each with the case and position
/// it was found in.
pub fn danger_csv(
    positions: &Positions,
    results: &[WireVegetation],
    p: &VegetationParams,
    line: &ohl_line::Line,
) -> String {
    use std::fmt::Write as _;
    let mut out = String::from(DANGER_CSV_HEADER.trim_end());
    if p.rectangle.is_some() {
        out.push_str(RECTANGLE_COLUMNS);
    }
    out.push('\n');
    let f = |v: Option<f64>| v.map_or(String::new(), |v| format!("{v:.3}"));
    let place = |k: Option<usize>| {
        k.map_or((String::new(), String::new()), |k| {
            let pos = &positions.positions[k];
            (
                ohl_core::text::csv_field(&positions.cases[pos.case]),
                ohl_core::text::csv_field(&pos.with_parameters(pos.kind.name().to_owned())),
            )
        })
    };
    for (s, r) in positions.spans.iter().zip(results) {
        for (kind, v) in rows(r) {
            let (gc, gp) = place(v.position.filter(|_| v.distance.is_finite()));
            let (fc, fp) = place(v.fall_position);
            let d = digits(v, p);
            let long = |v: Option<f64>| v.map_or(String::new(), |v| format!("{v:.d$}"));
            // Two more cells with a rectangle.
            let gap = match (&p.rectangle, v.rectangle) {
                (None, _) => String::new(),
                (_, None) => ",,".to_owned(),
                (_, Some(g)) => format!(",{:.d$},{:.d$}", g.across, g.up),
            };
            let _ = writeln!(
                out,
                "{},{},{},{},{},{kind},{},{},{},{:.3},{:.3},{:.3},{},{gc},{gp},{},{},{fc},{fp},{:.d$}{gap}",
                ohl_core::text::csv_field(&s.wire.section),
                s.wire.span,
                structure_fields(line, &s.wire.section, s.wire.span),
                ohl_core::text::csv_field(&s.wire.circuit),
                ohl_core::text::csv_field(&s.wire.phase),
                r.encroaching,
                r.fall_in,
                v.class,
                v.point[0],
                v.point[1],
                v.point[2],
                long(v.distance.is_finite().then_some(v.distance)),
                f(v.height),
                long(v.fall_margin),
                v.margin(p),
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ohl_terrain::SurveyPoint;

    /// The check as before the danger trees' defaults (2026-10-20): no
    /// root ball, no allowance, no limit to a base's ground point — what
    /// the tests below were written for.
    fn plain() -> VegetationParams {
        VegetationParams {
            root_ball: 0.0,
            fall_allowance: 0.0,
            max_base_ground_distance: None,
            ..VegetationParams::default()
        }
    }

    /// The defaults are the utility practice: k = 0.05, A = 2 m, a ground
    /// point within 5 m of a tree base, a 50 m search distance.
    #[test]
    fn the_defaults_are_the_utility_practice() {
        let p = VegetationParams::default();
        assert_eq!(p.root_ball, 0.05);
        assert_eq!(p.fall_allowance, 2.0);
        assert_eq!(p.max_base_ground_distance, Some(5.0));
        assert_eq!(DEFAULT_SEARCH_DISTANCE, 50.0);
    }

    /// The required clearance by voltage: two level wires 20 m up, of
    /// 220 kV and 380 kV systems, each with a point 8 m below its middle;
    /// a table 7 m up to 220 kV, 9 m up to 380 kV (a utility's practice)
    /// — the 380 kV wire's point grows in (8 < 9), the 220 kV one's not
    /// (8 > 7); every grow-in point kept in the full list. One value (5
    /// m) as before: none.
    #[test]
    fn the_clearance_by_the_voltage_of_each_wire() {
        use ohl_line::electrical::{Potential, SystemKind};
        let at = |kv: f64, y: f64| {
            let mut w = level_wire();
            w.section = format!("{kv} kV");
            w.points.iter_mut().for_each(|p| p[1] = y);
            w.potential = Some(Potential {
                nominal_kv: kv,
                kind: SystemKind::Ac,
                frequency_hz: None,
                to_earth: [kv / 3f64.sqrt(), 0.0],
            });
            w
        };
        let wires = vec![at(220.0, 0.0), at(380.0, 100.0)];
        let params = VegetationParams {
            clearance_by_voltage: Some(crate::rules::Requirement::ByVoltage(vec![
                (220.0, 7.0),
                (380.0, 9.0),
            ])),
            keep_all: true,
            ..plain()
        };
        let mut c = VegetationCheck::new(wires.clone(), &[5], params.clone());
        assert_eq!(c.required(), &[7.0, 9.0]);
        // Only the rigid structures, said with every check.
        assert_eq!(c.warnings(), &[crate::RIGID_STRUCTURES.to_owned()]);
        // Fall-in: its straight trunk and no crown said (2026-11-08).
        let falling = VegetationCheck::new(
            wires.clone(),
            &[5],
            VegetationParams {
                fall_in: true,
                ..params.clone()
            },
        );
        assert!(
            falling
                .warnings()
                .iter()
                .any(|w| w.starts_with("NOT ON THE SAFE SIDE: fall-in with a straight trunk")),
            "{:?}",
            falling.warnings()
        );
        // A table ending at 220 kV (decided 2026-10-27): the 380 kV span
        // takes the last row's 7 m, with a warning in the report.
        let short = VegetationParams {
            clearance_by_voltage: Some(crate::rules::Requirement::ByVoltage(vec![(220.0, 7.0)])),
            ..params
        };
        let s = VegetationCheck::new(wires.clone(), &[5], short);
        assert_eq!(s.required(), &[7.0, 7.0]);
        assert_eq!(s.warnings().len(), 2, "{:?}", s.warnings());
        assert!(
            s.warnings()[0].contains("380 kV span 1") && s.warnings()[0].contains("unsafe side"),
            "{:?}",
            s.warnings()
        );
        for y in [0.0, 100.0] {
            c.visit(None, 150.0, y, 12.0, 5);
        }
        let (r, found) = c.finish_found();
        assert_eq!((r[0].encroaching, r[1].encroaching), (0, 1));
        assert_eq!(found.of_span(0).len(), 0);
        assert_eq!(found.of_span(1).len(), 1);
        let f = found.of_span(1).next().unwrap();
        assert!(f.grows && !f.falls);
        assert_eq!(f.point, [150.0, 100.0, 12.0]);
        assert_eq!(r[1].worst[0].required, 9.0);
        // One value: as before (and no list without keep_all).
        let mut c = VegetationCheck::new(wires, &[5], plain());
        for y in [0.0, 100.0] {
            c.visit(None, 150.0, y, 12.0, 5);
        }
        let (r, found) = c.finish_found();
        assert_eq!((r[0].encroaching, r[1].encroaching), (0, 0));
        assert!(found.is_empty());
        // The rule file's forms read back.
        assert_eq!(
            crate::rules::Requirement::parse("{ by_voltage = [[220, \"7 m\"], [380, 9]] }"),
            Ok(crate::rules::Requirement::ByVoltage(vec![
                (220.0, 7.0),
                (380.0, 9.0)
            ]))
        );
        assert_eq!(
            crate::rules::Requirement::parse("6.5"),
            Ok(crate::rules::Requirement::Fixed(6.5))
        );
    }

    fn level_wire() -> Wire {
        Wire {
            section: "S".into(),
            span: 0,
            circuit: "c".into(),
            phase: "L1".into(),
            potential: None,
            bundle: vec![],
            points: (0..=50).map(|k| [k as f64 * 6.0, 0.0, 20.0]).collect(),
            ends: vec![],
            surface_radius: 0.0,
            polyline_error: 0.0,
            other_shape: false,
            under: None,
        }
    }

    fn flat(z: f64) -> Terrain {
        let p = |x: f64, y: f64| SurveyPoint {
            x,
            y,
            z,
            code: String::new(),
            line: String::new(),
        };
        Terrain::from_points(
            &[
                p(-100.0, -100.0),
                p(400.0, -100.0),
                p(400.0, 100.0),
                p(-100.0, 100.0),
            ],
            None,
        )
        .unwrap()
    }

    /// Whether the trunk passes a wire before it rests, found without the
    /// ground's profile where the ground lies low (2026-12-27): every
    /// result of an invented line over rough ground — wires sheltered by a
    /// terrace, trees above and below it, with and without a root ball —
    /// as with every resting angle worked out, bit for bit, in the same
    /// order.
    #[test]
    fn the_ground_asked_only_where_it_decides_gives_the_same() {
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut rnd = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        // Ground with a terrace 14 m high beside the line, and waves.
        let z = |x: f64, y: f64| {
            let step = 14.0 / (1.0 + (-(y - 12.0) / 1.5).exp());
            500.0 + step + 1.5 * (x / 11.0).sin() + 0.05 * x
        };
        let o = [2_600_000.0, 1_200_000.0];
        let ground: Vec<[f64; 3]> = (0..30_000)
            .map(|_| {
                let (x, y) = (rnd() * 340.0 - 20.0, rnd() * 100.0 - 50.0);
                [o[0] + x, o[1] + y, z(x, y) + 0.2 * rnd()]
            })
            .collect();
        let ground = Terrain::from_xyz(&ground, Some(20.0)).unwrap();
        let wires: Vec<Wire> = (0..6)
            .map(|k| {
                let mut w = level_wire();
                let (span, side) = (k % 2, k / 2);
                w.span = span;
                w.section = format!("S{side}");
                w.points = (0..=25)
                    .map(|i| {
                        let t = f64::from(i) / 25.0;
                        let x = 150.0 * (span as f64 + t);
                        let y = 4.0 * side as f64 - 4.0;
                        let up = 9.0 + 5.0 * side as f64 - 16.0 * t * (1.0 - t);
                        [o[0] + x, o[1] + y, z(x, 0.0).max(500.0) + up]
                    })
                    .collect();
                w
            })
            .collect();
        let trees: Vec<[f64; 3]> = (0..12_000)
            .map(|_| {
                let (x, y) = (rnd() * 300.0, rnd() * 80.0 - 40.0);
                [o[0] + x, o[1] + y, z(x, y) + 3.0 + rnd() * 25.0]
            })
            .collect();
        for root_ball in [0.0, 0.1] {
            let params = VegetationParams {
                clearance: 3.0,
                fall_in: true,
                root_ball,
                keep_all: true,
                ..plain()
            };
            let run = |old: bool| {
                crate::fall::ASK_THE_PROFILE.set(old);
                let mut c = VegetationCheck::new(wires.clone(), &[5], params.clone());
                for p in &trees {
                    c.visit(Some(&ground), p[0], p[1], p[2], 5);
                }
                crate::fall::ASK_THE_PROFILE.set(false);
                (c.work, c.points, c.finish_found())
            };
            let (old, new) = (run(true), run(false));
            assert_eq!(new, old);
            let (work, _, (results, found)) = new;
            assert!(work.sheltered > 200, "{work:?}");
            assert!(work.sectors > 2 * work.sheltered, "{work:?}");
            assert!(results.iter().all(|r| r.fall_in > 0));
            assert!((0..results.len()).all(|k| found.of_span(k).len() > 0));
            // On every core: the same.
            let mut c = VegetationCheck::new(wires.clone(), &[5], params.clone());
            let point = |p: &[f64; 3]| (p[0], p[1], p[2], 5);
            c.visit_parallel(Some(&ground), &trees, point, &Budget::new())
                .unwrap();
            assert_eq!(c.finish_found(), old.2);
        }
    }

    #[test]
    fn encroaching_growing_and_falling_trees() {
        let ground = flat(0.0);
        let params = VegetationParams {
            clearance: 4.0,
            growth_per_year: 0.5,
            years: 2.0,
            fall_in: true,
            ..plain()
        };
        let mut check = VegetationCheck::new(vec![level_wire()], &[5], params.clone());
        // A tree top 3 m below the wire: encroaching (3 < 4 + 1).
        check.visit(Some(&ground), 50.0, 0.0, 17.0, 5);
        // 4.5 m to the side at wire height: encroaching only after growth;
        // a 20 m tree whose base is √(4.5² + 20²) = 20.5 m from the wire
        // falls in once grown (margin −0.5).
        check.visit(Some(&ground), 100.0, 4.5, 20.0, 5);
        // 7 m to the side: clear (7 − 1 > 4); 7 m from the wire's foot
        // line but a 15 m tree whose base is √(7² + 20²) = 21.2 m from
        // the wire: no fall-in.
        check.visit(Some(&ground), 150.0, 7.0, 15.0, 5);
        // A 25 m tree 12 m to the side: base √(12² + 20²) = 23.3 m from
        // the wire, < 25 + 1: falls in, margin −2.68.
        check.visit(Some(&ground), 200.0, 12.0, 25.0, 5);
        // Another class: ignored.
        check.visit(Some(&ground), 50.0, 0.0, 19.0, 2);
        assert_eq!(check.points, 4);
        let r = &check.finish()[0];
        assert_eq!((r.encroaching, r.fall_in), (2, 2));
        assert!((r.nearest.unwrap().distance - 3.0).abs() < 1e-9);
        let f = r.worst_fall.unwrap();
        assert!((f.fall_margin.unwrap() - (12f64.hypot(20.0) - 26.0)).abs() < 1e-9);
        assert_eq!(f.height, Some(25.0));
        // Worst first: the falling tree (−2.68), then the tree below the
        // wire (3 − 1 − 4 = −2), then the 20 m tree (−0.5).
        let margins: Vec<f64> = r.worst.iter().map(|v| v.margin(&params)).collect();
        assert_eq!(margins.len(), 3);
        assert!(margins.windows(2).all(|w| w[0] <= w[1]), "{margins:?}");
        assert!((margins[0] - (12f64.hypot(20.0) - 26.0)).abs() < 1e-9);
        let csv = to_csv("hot", &[level_wire()], std::slice::from_ref(r), &params);
        assert_eq!(csv.lines().count(), 1 + 2 + 3);
    }

    /// The CSV files: a tree 0.4 mm within the clearance shows it in its
    /// distance and its margin, exactly at it and 0.8 m within it the row is
    /// as it always was; with a rectangle its two distances too; a fall-in
    /// by 0.4 mm below a grow-in far larger shows itself.
    #[test]
    fn a_csv_never_writes_a_tree_too_near_as_the_limit() {
        let none = r#"{"name": "none", "structures": [], "sections": []}"#;
        let line = ohl_line::Line::from_json(none).unwrap();
        let fixed = crate::rules::Requirement::Fixed;
        let round = VegetationParams {
            clearance: 4.0,
            growth_per_year: 0.0,
            ..plain()
        };
        let wide = VegetationParams {
            rectangle: Some(Rectangle {
                across: fixed(3.0),
                up: fixed(4.0),
            }),
            ..round.clone()
        };
        for (z, distance, margin) in [
            (16.0004, "3.9996", "-0.0004"),
            (16.0, "4.000", "0.000"),
            (16.8, "3.200", "-0.800"),
        ] {
            for p in [&round, &wide] {
                let mut check = VegetationCheck::new(vec![level_wire()], &[5], p.clone());
                check.visit(None, 50.0, 0.0, z, 5);
                let positions = Arc::clone(check.positions());
                let mut found = check.finish();
                let cells = |found: &[WireVegetation]| -> Vec<String> {
                    let text = danger_csv(&positions, found, p, &line);
                    let row = text.lines().nth(1).unwrap();
                    row.split(',').map(str::to_owned).collect()
                };
                let row = cells(&found);
                assert_eq!((&*row[13], &*row[17], &*row[20]), (distance, "", margin));
                if p.rectangle.is_some() {
                    let across = format!("{:.*}", distance.len() - 2, 0.0);
                    assert_eq!(row[21..], [across, distance.to_owned()]);
                }
                let old = to_csv("c", &[level_wire()], &found, p);
                let end = format!(",{distance},,,0.000,{margin}");
                assert!(old.lines().nth(1).unwrap().ends_with(&end), "{old}");
                found[0].nearest.as_mut().unwrap().fall_margin = Some(-0.0004);
                assert_eq!(cells(&found)[17], "-0.0004");
            }
        }
    }

    /// The same trees with a root ball k = 0.1: the 25 m tree (grown 26,
    /// b_r = 2.6, L = √(26² + 2.6²) = 26.1297) turns about a hinge 2.6 m
    /// nearer the wire: the hinge circle comes within √((12 − 2.6)² +
    /// 20²) = 22.0989 of the wire, margin 22.0989 − 26.1297 = −4.0308
    /// (the hinge on the wire's side, the wire point straight across).
    /// The 15 m tree 7 m out (grown 16, b_r 1.6, L 16.0798):
    /// √(5.4² + 20²) − 16.0798 = 4.6364, still clear.
    #[test]
    fn a_root_ball_brings_trees_nearer() {
        let ground = flat(0.0);
        let params = VegetationParams {
            clearance: 4.0,
            growth_per_year: 0.5,
            years: 2.0,
            fall_in: true,
            root_ball: 0.1,
            ..plain()
        };
        let mut check = VegetationCheck::new(vec![level_wire()], &[5], params.clone());
        check.visit(Some(&ground), 150.0, 7.0, 15.0, 5);
        check.visit(Some(&ground), 200.0, 12.0, 25.0, 5);
        let r = &check.finish()[0];
        assert_eq!(r.fall_in, 1);
        let f = r.worst_fall.unwrap();
        let expect = 9.4f64.hypot(20.0) - 26f64.hypot(2.6);
        let got = f.fall_margin.unwrap();
        assert!(
            got <= expect + 1e-9 && expect - got <= CIRCLE_TOLERANCE,
            "{got} {expect}"
        );
        assert!((expect + 4.0308).abs() < 1e-4);
    }

    /// A falling trunk on the ground or through it (2026-11-05): a 20 m
    /// tree on a level plateau 30 m high, 12 m from the wire (at 20 m,
    /// beyond the plateau's edge, which drops to 0 m 5 m from the wire).
    /// Resting on the plateau, the trunk stays level at 30 m: 10 m above
    /// the wire, clear. Turning on through the ground, it sweeps down to
    /// the wire: from the base, √(12² + 10²) = 15.62 m < 20 m, it falls
    /// in.
    #[test]
    fn a_trunk_through_the_ground_reaches_a_wire_below_a_plateau() {
        let p = |x: f64, y: f64, z: f64| SurveyPoint {
            x,
            y,
            z,
            code: String::new(),
            line: String::new(),
        };
        let ground = Terrain::from_points(
            &[
                p(-100.0, -100.0, 0.0),
                p(400.0, -100.0, 0.0),
                p(400.0, 0.0, 0.0),
                p(-100.0, 0.0, 0.0),
                p(-100.0, 5.0, 30.0),
                p(400.0, 5.0, 30.0),
                p(400.0, 100.0, 30.0),
                p(-100.0, 100.0, 30.0),
            ],
            None,
        )
        .unwrap();
        let run = |through: bool| {
            let params = VegetationParams {
                clearance: 4.0,
                fall_in: true,
                root_ball: 0.0,
                fall_allowance: 0.0,
                fall_through_ground: through,
                ..plain()
            };
            let mut c = VegetationCheck::new(vec![level_wire()], &[5], params);
            c.visit(Some(&ground), 150.0, 12.0, 50.0, 5);
            c.finish().remove(0)
        };
        let rests = run(false);
        assert_eq!(rests.fall_in, 0, "the plateau stops the trunk");
        let through = run(true);
        assert_eq!(through.fall_in, 1, "through the ground it reaches the wire");
        let m = through.worst_fall.unwrap().fall_margin.unwrap();
        let expect = 12f64.hypot(10.0) - 20.0;
        assert!(
            m <= expect + 1e-9 && expect - m <= CIRCLE_TOLERANCE,
            "{m} {expect}"
        );
        assert!(
            !VegetationParams::default().fall_through_ground,
            "off by default"
        );
    }

    /// The fall allowance A and the buffer b move the margins by their
    /// size: the falling tree's margin by −A, the nearest's by −b.
    #[test]
    fn allowance_and_buffer() {
        let ground = flat(0.0);
        let base = VegetationParams {
            clearance: 4.0,
            fall_in: true,
            ..plain()
        };
        let run = |p: &VegetationParams| {
            let mut c = VegetationCheck::new(vec![level_wire()], &[5], p.clone());
            c.visit(Some(&ground), 200.0, 12.0, 25.0, 5);
            c.visit(Some(&ground), 50.0, 0.0, 15.5, 5);
            c.finish().remove(0)
        };
        let a = run(&base);
        let b = run(&VegetationParams {
            fall_allowance: 1.5,
            buffer: 0.7,
            ..base.clone()
        });
        let fa = a.worst_fall.unwrap().fall_margin.unwrap();
        let fb = b.worst_fall.unwrap().fall_margin.unwrap();
        assert!((fa - fb - 1.5).abs() < 1e-12);
        // 4.5 m below the wire: clear of 4 m, encroaching on 4 + 0.7.
        assert_eq!((a.encroaching, b.encroaching), (0, 1));
    }

    /// With k = 0, no allowance and no buffer the results are bit for bit
    /// those of the check before the danger trees (2026-10-20), written
    /// out here as it was (every piece of the wire looked at): a forest
    /// beside a bundle span on level ground and on a gentle slope.
    #[test]
    fn root_ball_zero_keeps_the_results_bit_for_bit() {
        let mut wire = level_wire();
        wire.bundle = vec![[-0.2, 0.0], [0.2, 0.0]];
        wire.surface_radius = 0.0141;
        wire.polyline_error = 0.003;
        let params = VegetationParams {
            clearance: 4.0,
            growth_per_year: 0.4,
            years: 3.0,
            fall_in: true,
            keep: 25,
            ..plain()
        };
        let sloped = {
            let p = |x: f64, y: f64| SurveyPoint {
                x,
                y,
                z: 0.05 * x,
                code: String::new(),
                line: String::new(),
            };
            Terrain::from_points(
                &[
                    p(-100.0, -100.0),
                    p(400.0, -100.0),
                    p(400.0, 100.0),
                    p(-100.0, 100.0),
                ],
                None,
            )
            .unwrap()
        };
        for ground in [flat(0.0), sloped] {
            let mut s = 99u64;
            let mut rnd = || {
                s = s
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                (s >> 11) as f64 / (1u64 << 53) as f64
            };
            let pts: Vec<P3> = (0..20_000)
                .map(|_| {
                    let (x, y) = (rnd() * 300.0, rnd() * 70.0 - 35.0);
                    [x, y, ground.height(x, y).unwrap() + rnd() * 24.0]
                })
                .collect();
            let mut check = VegetationCheck::new(vec![wire.clone()], &[5], params.clone());
            for p in &pts {
                check.visit(Some(&ground), p[0], p[1], p[2], 5);
            }
            let new = check.finish().remove(0);
            let old = before(&wire, &ground, &pts, &params);
            assert_eq!(
                (new.encroaching, new.fall_in),
                (old.encroaching, old.fall_in)
            );
            let key = |v: &VegPoint| (v.point, v.distance, v.wire_point, v.height, v.fall_margin);
            assert_eq!(new.nearest.map(|v| key(&v)), old.nearest.map(|v| key(&v)));
            assert_eq!(
                new.worst_fall.map(|v| key(&v)),
                old.worst_fall.map(|v| key(&v))
            );
            let list = |r: &WireVegetation| -> Vec<_> { r.worst.iter().map(key).collect() };
            assert_eq!(list(&new), list(&old));
            assert!(
                new.fall_in > 100 && new.encroaching > 10,
                "{} {}",
                new.fall_in,
                new.encroaching
            );
        }
    }

    /// The vegetation check of one wire as it was before 2026-10-20.
    fn before(
        wire: &Wire,
        ground: &Terrain,
        pts: &[P3],
        params: &VegetationParams,
    ) -> WireVegetation {
        let growth = params.growth();
        let near_reach = params.clearance + growth + SEARCH_MARGIN;
        let (radius, off) = (wire.bundle_radius(), wire.allowance());
        let mut r = WireVegetation::default();
        for &p in pts {
            let g = ground.height(p[0], p[1]);
            let height = g.map(|g| p[2] - g);
            let tree = params.fall_in
                && height
                    .is_some_and(|h| h >= params.min_tree_height && h <= params.max_tree_height);
            let base = [p[0], p[1], g.unwrap_or(p[2])];
            let (mut d, mut q, mut db) = (f64::INFINITY, p, f64::INFINITY);
            for s in wire.points.windows(2) {
                let (a, b) = (s[0], s[1]);
                let (qq, _) = closest_on_segment(p, a, b);
                let mut e = (f64::INFINITY, qq);
                if distance(p, qq) - radius - off <= near_reach {
                    e = if radius > 0.0 {
                        wire.nearest(p, a, b)
                    } else {
                        (distance(p, qq), qq)
                    };
                    e.0 -= off;
                }
                if e.0 < d {
                    (d, q) = e;
                }
                if tree {
                    let (qb, _) = closest_on_segment(base, a, b);
                    db = db.min(distance(base, qb) - radius - off);
                }
            }
            let fall_margin = (tree && db.is_finite()).then(|| db - height.unwrap() - growth);
            let vp = VegPoint {
                point: p,
                class: 5,
                distance: d,
                wire_point: q,
                position: None,
                height,
                fall_margin,
                fall_position: None,
                fall_point: None,
                required: params.clearance,
                rectangle: None,
                bound_only: false,
            };
            let encroaching = d - growth < params.clearance;
            let falls = fall_margin.is_some_and(|f| f < 0.0);
            r.encroaching += u64::from(encroaching);
            r.fall_in += u64::from(falls);
            if d.is_finite() && r.nearest.is_none_or(|n| d < n.distance) {
                r.nearest = Some(vp);
            }
            if let Some(f) = fall_margin
                && r.worst_fall
                    .is_none_or(|n| n.fall_margin.is_none_or(|m| f < m))
            {
                r.worst_fall = Some(vp);
            }
            if encroaching || falls {
                r.worst.push(vp);
            }
        }
        r.worst.sort_by(|a, b| a.order(b, params));
        r.worst.truncate(params.keep);
        r
    }

    /// A point higher than the tallest tree makes no tree and is said
    /// (2026-12-24: at 42 m, 32 m beside the wire, it was left out without a
    /// word, where one of 39 m is a danger tree); one no tree of its height
    /// could reach a wire from is not.
    #[test]
    fn a_point_higher_than_the_tallest_tree_is_said() {
        let ground = Terrain::from_xyz(
            &[
                [-100.0, -200.0, 0.0],
                [400.0, -200.0, 0.0],
                [400.0, 200.0, 0.0],
                [-100.0, 200.0, 0.0],
            ],
            None,
        )
        .unwrap();
        let params = VegetationParams {
            clearance: 4.0,
            fall_in: true,
            max_base_ground_distance: None,
            max_tree_height: 40.0,
            ..plain()
        };
        let run = |points: &[P3]| {
            let mut c = VegetationCheck::new(vec![level_wire()], &[5], params.clone());
            for p in points {
                c.visit(Some(&ground), p[0], p[1], p[2], 5);
            }
            c
        };
        let low = run(&[[150.0, 32.0, 39.0]]);
        assert_eq!(low.too_tall_note(), None);
        assert!(low.results[0].worst_fall.is_some());
        let mut high = run(&[[150.0, 32.0, 42.0]]);
        assert!(high.results[0].worst_fall.is_none());
        high.merge(run(&[[150.0, 100.0, 45.0]]));
        assert_eq!((high.too_tall, high.tallest), (1, 42.0));
        let note = high.too_tall_note().unwrap();
        assert!(
            note.starts_with("NOT ON THE SAFE SIDE: 1 point(s)"),
            "{note}"
        );
    }

    /// How far the check looks goes by the largest distance any wire needs
    /// (2026-12-25), by hand: 5 m + 0.02 m/kV at 380 kV is 12.6 m, far
    /// above the base of 5 m. Grow-in is looked for within 12.6 + 5 m of a
    /// wire; a fall-in allowance of 1 m + 0.02 m/kV is 8.6 m, so a tree of
    /// 40 m without a root ball reaches 48.6 m. A point 12 m below the
    /// wire grows in by 0.6 m, and a tree of 38 m whose base is 46 m from
    /// the wire falls in by 0.6 m. The single distances beside the rules
    /// (5 m and 2 m, which nothing uses) change nothing.
    #[test]
    fn the_reach_is_by_the_largest_distance_of_any_wire() {
        use crate::rules::Requirement;
        use ohl_line::electrical::{Potential, SystemKind};
        let mut wire = level_wire();
        wire.potential = Some(Potential {
            nominal_kv: 380.0,
            kind: SystemKind::Ac,
            frequency_hz: None,
            to_earth: [380.0 / 3f64.sqrt(), 0.0],
        });
        let formula = |base: f64| Requirement::Formula {
            base,
            per_kv: 0.02,
            above_kv: 0.0,
        };
        let params = VegetationParams {
            clearance_by_voltage: Some(formula(5.0)),
            allowance_by_voltage: Some(formula(1.0)),
            fall_in: true,
            ..plain()
        };
        let positions = Positions::of_wires("w", vec![wire.clone()]);
        let kvs = positions.voltages();
        assert_eq!(kvs, [380.0]);
        assert!((params.near_reach(&kvs) - 17.6).abs() < 1e-9);
        assert!((params.fall_reach(&kvs) - 48.6).abs() < 1e-9);
        assert_eq!(params.reach(&kvs), params.fall_reach(&kvs));
        let near_only = VegetationParams {
            fall_in: false,
            ..params.clone()
        };
        assert_eq!(near_only.reach(&kvs), params.near_reach(&kvs));
        // An earthed wire: the bases.
        assert!((params.near_reach(&[0.0]) - 10.0).abs() < 1e-9);
        // A rectangle of both: its corner.
        let rectangle = VegetationParams {
            rectangle: Some(Rectangle {
                across: formula(5.0),
                up: Requirement::Fixed(3.0),
            }),
            ..near_only.clone()
        };
        let corner = 17.6f64.hypot(8.0) + OUTER_ROOM;
        assert!((rectangle.near_reach(&kvs) - corner).abs() < 1e-9);
        // The check finds as far.
        let mut c = VegetationCheck::new(vec![wire], &[5], params);
        assert!((c.fall_reach() - 48.6).abs() < 1e-9);
        let beside = (46.0f64.powi(2) - 10.0f64.powi(2)).sqrt();
        c.visit(Some(&flat(0.0)), 150.0, 0.0, 8.0, 5);
        c.visit(Some(&flat(10.0)), 150.0, beside, 48.0, 5);
        let r = &c.results[0];
        assert_eq!((r.encroaching, r.fall_in), (1, 1));
        let near = r.nearest.unwrap();
        assert!((near.grow_margin(c.params()) + 0.6).abs() < 1e-9);
        let falls = r.worst_fall.unwrap();
        assert_eq!(falls.point[1], beside);
        assert!((falls.fall_margin.unwrap() + 0.6).abs() < 1e-9);
    }

    /// Questionable points (decided 2026-11-11): a vegetation point without
    /// a tree base is listed — where, near which span, why — when a tree
    /// of the tallest height checked could reach a span from there, and
    /// only counted beyond that; with a base it is checked and not listed;
    /// the list is the same however the points are shared between
    /// threads, nearest to the wires first, and written to the CSV.
    #[test]
    fn points_without_a_tree_base_are_listed_as_questionable() {
        let p = |x: f64, y: f64| SurveyPoint {
            x,
            y,
            z: 0.0,
            code: String::new(),
            line: String::new(),
        };
        // Ground: the corners, and one ground point at (150, 4). The
        // wire runs along y = 0 from x = 0 to 300, 20 m up.
        let ground = Terrain::from_points(
            &[
                p(-100.0, -100.0),
                p(400.0, -100.0),
                p(400.0, 100.0),
                p(-100.0, 100.0),
                p(150.0, 4.0),
            ],
            None,
        )
        .unwrap();
        let params = VegetationParams {
            clearance: 4.0,
            fall_in: true,
            max_base_ground_distance: Some(5.0),
            max_tree_height: 40.0,
            ..plain()
        };
        // The reach of the tallest tree checked: 40 m (no root ball, no
        // allowance, no growth here).
        assert!((params.fall_reach(&[]) - 40.0).abs() < 1e-9);
        let points = [
            // With a ground point 4 m away: a base, checked, not listed.
            (150.0, 0.0, 25.0),
            // No ground point within 5 m, 10 m beside the wire: listed.
            (100.0, -10.0, 18.0),
            // The same, 30 m beside it: listed, farther.
            (200.0, 30.0, 12.0),
            // 60 m beside it: beyond the tallest tree's reach, only counted.
            (120.0, 60.0, 12.0),
            // Outside the ground surface, 20 m beside the wire: listed.
            (150.0, -20.0, 15.0),
        ];
        let run = |order: &[usize]| {
            let mut c = VegetationCheck::new(vec![level_wire()], &[5], params.clone());
            for &k in order {
                let (x, y, z) = points[k];
                c.visit(Some(&ground), x, y, z, 5);
            }
            c
        };
        let mut check = run(&[0, 1, 2, 3, 4]);
        assert_eq!(check.without_ground, 4);
        assert_eq!(check.questionable_points, 3);
        let list = check.questionable().to_vec();
        let expected = [
            ([100.0, -10.0, 18.0], 10.0),
            ([150.0, -20.0, 15.0], 20.0),
            ([200.0, 30.0, 12.0], 30.0),
        ];
        assert_eq!(list.len(), expected.len());
        for (q, (point, d)) in list.iter().zip(expected) {
            assert_eq!(q.point, point);
            assert!((q.distance - d).abs() < 1e-9, "{q:?}");
        }
        assert!(list.iter().all(|q| q.span == 0 && q.class == 5));
        assert!(list.iter().all(|q| q.why == NoBase::GroundPointTooFar));
        assert_eq!(list[0].why.words(Some(5.0)), "no ground point within 5 m");
        // In another order, and merged from two parts: the same list.
        assert_eq!(run(&[4, 3, 2, 1, 0]).questionable(), &list[..]);
        let mut merged = run(&[2, 0]);
        merged.merge(run(&[4, 1, 3]));
        assert_eq!(merged.questionable_points, 3);
        assert_eq!(merged.questionable(), &list[..]);
        // What the report says, and the CSV's rows.
        let note = questionable_note(3, list.len(), check.fall_reach()).unwrap();
        assert!(
            note.starts_with(
                "NOT CHECKED, NOT ON THE SAFE SIDE: 3 vegetation points within 40.0 m"
            ),
            "{note}"
        );
        assert!(
            note.contains("every one listed as questionable — give the ground there"),
            "{note}"
        );
        assert!(questionable_note(0, 0, 40.0).is_none());
        let some = questionable_note(25_000, QUESTIONABLE_KEPT, 40.0).unwrap();
        assert!(some.contains("the 10000 nearest to the wires listed as questionable — "));
        let positions = Arc::clone(check.positions());
        // Section S's first span runs from structure A to B.
        let line = ohl_line::Line::from_json(
            r#"{
  "format": "ohl-line", "version": 17, "name": "two", "crs": "local",
  "structures": [
    {"id": "A", "position": [0, 0, 0], "wires": [{"label": "W1", "position": [0, 0, 20], "set": 1}]},
    {"id": "B", "position": [300, 0, 0], "wires": [{"label": "W1", "position": [300, 0, 20], "set": 1}]}
  ],
  "sections": [{"id": "S", "cable": "acsr-drake-26-7", "bundle": 1,
    "points": [{"structure": "A", "set": 1}, {"structure": "B", "set": 1}],
    "stringing": {"kind": "tension", "horizontal_tension": 20000.0, "temperature": 15.0}}]
}"#,
        )
        .unwrap();
        let csv = questionable_csv(&positions, &list, &params, &line);
        let rows: Vec<&str> = csv.lines().collect();
        assert_eq!(rows.len(), 3);
        assert_eq!(
            rows[0],
            "S,0,A,B,c,L1,questionable: no ground point within 5 m,,,5,100.000,-10.000,18.000,,,,,,,,"
        );
        // As many cells as the danger trees' header.
        assert_eq!(
            rows[0].split(',').count(),
            DANGER_CSV_HEADER.trim().split(',').count()
        );
        // With a rectangle too (two more).
        let wide = VegetationParams {
            rectangle: Some(Rectangle {
                across: crate::rules::Requirement::Fixed(3.0),
                up: crate::rules::Requirement::Fixed(4.0),
            }),
            ..params.clone()
        };
        let csv = questionable_csv(&positions, &list, &wide, &line)
            + &danger_csv(&positions, &[], &wide, &line);
        let cells: Vec<usize> = csv.lines().map(|l| l.split(',').count()).collect();
        assert_eq!(cells, [23, 23, 23, 23]);
        // The point with a base is a danger tree, as before.
        assert_eq!(check.finish()[0].fall_in, 1);
        // No ground surface at all: no point has a base, said once by the
        // caller — nothing listed.
        let mut none = VegetationCheck::new(vec![level_wire()], &[5], params.clone());
        none.visit(None, 100.0, -10.0, 18.0, 5);
        assert_eq!((none.without_ground, none.questionable_points), (1, 0));
        // A hole in the ground: "no ground below it". (The surface's
        // outline is its points' hull: a point outside it.)
        let mut outside = VegetationCheck::new(vec![level_wire()], &[5], params.clone());
        outside.visit(Some(&ground), -105.0, 0.0, 18.0, 5);
        // 105 m before the wire's start: beyond the reach, only counted.
        assert_eq!(
            (outside.without_ground, outside.questionable_points),
            (1, 0)
        );
        let far = Terrain::from_points(
            &[p(0.0, 50.0), p(300.0, 50.0), p(300.0, 90.0), p(0.0, 90.0)],
            None,
        )
        .unwrap();
        let mut hole = VegetationCheck::new(vec![level_wire()], &[5], params.clone());
        hole.visit(Some(&far), 100.0, 10.0, 18.0, 5);
        assert_eq!(hole.questionable_points, 1);
        assert_eq!(hole.questionable()[0].why, NoBase::NoGroundBelow);
        assert_eq!(
            NoBase::parse(NoBase::NoGroundBelow.as_str()),
            Some(NoBase::NoGroundBelow)
        );
        // Fall-in off: nothing is questionable (no fall is asked for).
        let mut off = VegetationCheck::new(
            vec![level_wire()],
            &[5],
            VegetationParams {
                fall_in: false,
                ..params.clone()
            },
        );
        off.visit(Some(&ground), 100.0, -10.0, 18.0, 5);
        assert_eq!((off.without_ground, off.questionable_points), (0, 0));
    }

    /// The list keeps the nearest [`QUESTIONABLE_KEPT`] points; the count
    /// is of all.
    #[test]
    fn the_questionable_list_keeps_the_nearest() {
        let far = Terrain::from_points(
            &[
                SurveyPoint {
                    x: 0.0,
                    y: 500.0,
                    z: 0.0,
                    code: String::new(),
                    line: String::new(),
                },
                SurveyPoint {
                    x: 300.0,
                    y: 500.0,
                    z: 0.0,
                    code: String::new(),
                    line: String::new(),
                },
                SurveyPoint {
                    x: 300.0,
                    y: 590.0,
                    z: 0.0,
                    code: String::new(),
                    line: String::new(),
                },
            ],
            None,
        )
        .unwrap();
        let params = VegetationParams {
            fall_in: true,
            max_tree_height: 40.0,
            ..plain()
        };
        let mut c = VegetationCheck::new(vec![level_wire()], &[5], params);
        let n = 2 * QUESTIONABLE_KEPT + 500;
        for k in 0..n {
            // Farther first: 30 m down to nearly 0 m beside the wire.
            let y = 30.0 * (n - k) as f64 / n as f64;
            c.visit(Some(&far), 150.0, y, 18.0, 5);
        }
        assert_eq!(c.questionable_points, n as u64);
        let list = c.questionable();
        assert_eq!(list.len(), QUESTIONABLE_KEPT);
        assert!(list.windows(2).all(|w| w[0].distance <= w[1].distance));
        let last = 30.0 * QUESTIONABLE_KEPT as f64 / n as f64;
        assert!((list[QUESTIONABLE_KEPT - 1].distance - last).abs() < 1e-9);
    }

    /// The ground under a tree is taken only with a ground point within
    /// the distance: the ground's points are the corners at ±100 m and one
    /// at (150, 4); a 25 m tree at (150, 0) has it 4 m away (base found
    /// with a 5 m limit), at (150, −2) 6 m away (no base, counted).
    #[test]
    fn a_tree_base_needs_a_ground_point_near() {
        let p = |x: f64, y: f64| SurveyPoint {
            x,
            y,
            z: 0.0,
            code: String::new(),
            line: String::new(),
        };
        let ground = Terrain::from_points(
            &[
                p(-100.0, -100.0),
                p(400.0, -100.0),
                p(400.0, 100.0),
                p(-100.0, 100.0),
                p(150.0, 4.0),
            ],
            None,
        )
        .unwrap();
        let params = VegetationParams {
            clearance: 4.0,
            fall_in: true,
            max_base_ground_distance: Some(5.0),
            ..plain()
        };
        let mut found = VegetationCheck::new(vec![level_wire()], &[5], params.clone());
        found.visit(Some(&ground), 150.0, 0.0, 25.0, 5);
        assert_eq!((found.without_ground, found.ground_too_far), (0, 0));
        let r = found.finish().remove(0);
        assert_eq!(r.fall_in, 1);
        let mut far = VegetationCheck::new(vec![level_wire()], &[5], params.clone());
        far.visit(Some(&ground), 150.0, -2.0, 25.0, 5);
        assert_eq!((far.without_ground, far.ground_too_far), (1, 1));
        let r = far.finish().remove(0);
        assert_eq!(r.fall_in, 0);
        assert!(r.nearest.is_some_and(|v| v.height.is_none()));
        // No limit (the default): the base is found.
        let mut any = VegetationCheck::new(
            vec![level_wire()],
            &[5],
            VegetationParams {
                max_base_ground_distance: None,
                ..params
            },
        );
        any.visit(Some(&ground), 150.0, -2.0, 25.0, 5);
        assert_eq!(any.finish().remove(0).fall_in, 1);
    }

    /// The points found held small and put in order at the end (2026-12-27):
    /// every one with its margins, positions and base as held and sorted
    /// before, bit for bit, in the same order — of many points on a coarse
    /// grid, so that many lie in one place, some of them twice, of two
    /// classes there, and found by the wires of two routes. However the
    /// points are shared out between the cores and the calls, one after
    /// another or not on the grid said.
    #[test]
    fn the_points_found_are_those_found_before() {
        let mut other = level_wire();
        other.section = "other route".into();
        other.points.iter_mut().for_each(|p| p[1] = 9.0);
        let mut far = level_wire();
        far.section = "far".into();
        far.points.iter_mut().for_each(|p| p[1] = 5000.0);
        let mut across = level_wire();
        across.section = "across".into();
        across.points = (0..=20)
            .map(|k| [150.0, k as f64 * 6.0 - 60.0, 26.0])
            .collect();
        let wires = vec![level_wire(), other, far, across];
        let params = VegetationParams {
            clearance: 5.0,
            fall_in: true,
            keep_all: true,
            ..plain()
        };
        let ground = flat(2.0);
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut rnd = |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        };
        // Half metres: 600 × 61 × 41 places for some 200 000 points.
        let half = |n: u64| n as f64 / 2.0;
        let points: Vec<(P3, u8)> = (0..3 * BLOCK as u64 + 777)
            .map(|_| {
                let p = [half(rnd(600)), half(rnd(61)) - 10.0, 5.0 + half(rnd(41))];
                (p, 3 + rnd(3) as u8)
            })
            .collect();
        let new = |steps: Steps| {
            VegetationCheck::new(wires.clone(), &[3, 4, 5], params.clone()).on_steps(steps)
        };
        let visit = |c: &mut VegetationCheck, points: &[(P3, u8)]| {
            for (p, class) in points {
                c.visit(Some(&ground), p[0], p[1], p[2], *class);
            }
        };
        // One after another: held and sorted as before.
        let mut one = new(Steps::MILLIMETRES);
        visit(&mut one, &points);
        let mut before = std::mem::take(&mut one.wide);
        for all in &mut before {
            all.sort_by(|a, b| {
                (0..3)
                    .map(|k| a.point[k].total_cmp(&b.point[k]))
                    .find(|o| o.is_ne())
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
        }
        let ties = |all: &[Found], same_class: bool| {
            all.windows(2)
                .filter(|w| w[0].point == w[1].point && (w[0].class == w[1].class) == same_class)
                .count()
        };
        assert!(ties(&before[0], true) > 100 && ties(&before[0], false) > 100);
        assert_eq!(before[2].len(), 0);
        assert!(before[3].len() > 100, "{}", before[3].len());
        assert!(before[0].iter().any(|f| f.grows && f.falls));
        let same = |c: VegetationCheck, what: &str| {
            let (results, found) = c.finish_found();
            for (k, all) in before.iter().enumerate() {
                assert_eq!(found.of_span(k).len(), all.len(), "{what}");
                assert!(found.of_span(k).eq(all.iter().copied()), "{what}: span {k}");
            }
            // (With the points named: the first by x, y, z.)
            results
        };
        let results = same(one, "one after another");
        // On every core, in one call and in several with some alone
        // between them; off the grid said.
        let odd = Steps {
            per: 7.0,
            origin: [0.1; 3],
        };
        for (steps, cuts) in [
            (Steps::MILLIMETRES, vec![]),
            (Steps::MILLIMETRES, vec![10, 90_000, 90_500]),
            (odd, vec![70_000]),
        ] {
            let mut c = new(steps);
            let mut at = 0;
            for (i, cut) in cuts.iter().chain([&points.len()]).enumerate() {
                let some = &points[at..*cut];
                if i % 2 == 0 {
                    let point = |(p, class): &(P3, u8)| (p[0], p[1], p[2], *class);
                    c.visit_parallel(Some(&ground), some, point, &Budget::new())
                        .unwrap();
                } else {
                    visit(&mut c, some);
                }
                at = *cut;
            }
            assert_eq!(same(c, &format!("{steps:?} {cuts:?}")), results);
        }
    }

    /// The rectangle by hand: a wire along x (0 to 300 m) at z = 20, 4 m
    /// across and 6 m up, growth 0.5 m a year for 2 years, buffer 0.5 m:
    /// 5.5 m across and 7.5 m up. 5 m beside it and 7 m below: −0.5 m both
    /// ways, found (8.60 m away: radially 6 m + 1.5 m does not find it);
    /// 5.6 m beside it: 0.1 m outside, whatever its height; 7.6 m
    /// straight below: 0.1 m outside; 2 m beside and 6 m above: −1.5 m; 4 m
    /// beyond the end and 3 m beside: 5 m in plan, −0.5 m.
    #[test]
    fn the_rectangle_by_hand() {
        use crate::rules::Requirement;
        let radial = VegetationParams {
            clearance: 6.0,
            growth_per_year: 0.5,
            years: 2.0,
            buffer: 0.5,
            keep_all: true,
            ..plain()
        };
        let params = VegetationParams {
            rectangle: Some(Rectangle {
                across: Requirement::Fixed(4.0),
                up: Requirement::Fixed(6.0),
            }),
            ..radial.clone()
        };
        let points = [
            ([150.0, 5.0, 13.0], Some(-0.5)),
            ([150.0, 5.6, 19.0], None),
            ([150.0, 0.0, 12.4], None),
            ([150.0, 2.0, 26.0], Some(-1.5)),
            ([304.0, 3.0, 20.0], Some(-0.5)),
            ([304.0, 4.0, 20.0], None),
        ];
        let mut c = VegetationCheck::new(vec![level_wire()], &[5], params.clone());
        assert_eq!(c.required(), [4.0]);
        assert_eq!(c.required_up(), Some(&[6.0][..]));
        for (p, _) in points {
            c.visit(None, p[0], p[1], p[2], 5);
        }
        let (mut r, all) = c.finish_found();
        let r = r.remove(0);
        assert_eq!(r.encroaching, 3);
        for (p, m) in points {
            let found = all.of_span(0).find(|f| f.point == p);
            match m {
                Some(m) => {
                    let f = found.expect("found");
                    assert!((f.grow_margin.unwrap() - m).abs() < 1e-9, "{f:?}");
                    assert!(f.grows && !f.falls && f.class == 5);
                }
                None => assert!(found.is_none(), "{found:?}"),
            }
        }
        // The nearest: the deepest in the rectangle, its two distances and
        // the straight one kept.
        let n = r.nearest.unwrap();
        assert_eq!(n.point, [150.0, 2.0, 26.0]);
        let g = n.rectangle.unwrap();
        assert!((g.across - 2.0).abs() < 1e-9 && (g.up - 6.0).abs() < 1e-9);
        assert!((n.distance - 40f64.sqrt()).abs() < 1e-9);
        assert!((n.margin(&params) + 1.5).abs() < 1e-9);
        assert_eq!(r.worst.len(), 3);
        // Radially, 6 m + 1.5 m: 5.69, 6.32, 5 and 5.66 m away.
        let mut c = VegetationCheck::new(vec![level_wire()], &[5], radial);
        assert_eq!(c.required_up(), None);
        for (p, _) in points {
            c.visit(None, p[0], p[1], p[2], 5);
        }
        let found: Vec<P3> = (c.finish_found().1.of_span(0)).map(|f| f.point).collect();
        assert_eq!(
            found,
            [
                [150.0, 2.0, 26.0],
                [150.0, 5.6, 19.0],
                [304.0, 3.0, 20.0],
                [304.0, 4.0, 20.0]
            ]
        );
    }

    /// Both distances the radial one's: every point found radially is
    /// found in the rectangle (it holds the circle), and its corners find
    /// more. By voltage: each wire by its own.
    #[test]
    fn the_rectangle_holds_the_circle() {
        use crate::rules::Requirement;
        use ohl_line::electrical::{Potential, SystemKind};
        let radial = VegetationParams {
            clearance: 5.0,
            growth_per_year: 0.4,
            years: 2.0,
            buffer: 0.3,
            keep_all: true,
            ..plain()
        };
        let both = |r: Requirement| {
            Some(Rectangle {
                across: r.clone(),
                up: r,
            })
        };
        let params = VegetationParams {
            rectangle: both(Requirement::Fixed(5.0)),
            ..radial.clone()
        };
        let mut c = VegetationCheck::new(vec![level_wire()], &[5], radial);
        let mut b = VegetationCheck::new(vec![level_wire()], &[5], params.clone());
        for i in 0..40 {
            for j in 0..40 {
                let p = [
                    -10.0 + 8.0 * f64::from(i),
                    f64::from(j) * 0.5 - 10.0,
                    9.0 + 0.55 * f64::from((7 * i + 3 * j) % 40),
                ];
                c.visit(None, p[0], p[1], p[2], 5);
                b.visit(None, p[0], p[1], p[2], 5);
            }
        }
        let ((c, c_found), (b, b_found)) = (c.finish_found(), b.finish_found());
        assert!(b[0].encroaching > c[0].encroaching && c[0].encroaching > 50);
        for f in c_found.of_span(0) {
            let g = (b_found.of_span(0))
                .find(|g| g.point == f.point)
                .expect("both");
            assert!(g.grow_margin <= f.grow_margin.map(|m| m + 1e-9));
        }
        // By voltage: 4 m beside wires of 220 and 380 kV, 3 m and 5 m
        // asked: the second only; a voltage above the table said.
        let at = |kv: f64, y: f64| {
            let mut w = level_wire();
            w.section = format!("{kv} kV");
            w.points.iter_mut().for_each(|p| p[1] = y);
            w.potential = Some(Potential {
                nominal_kv: kv,
                kind: SystemKind::Ac,
                frequency_hz: None,
                to_earth: [kv / 3f64.sqrt(), 0.0],
            });
            w
        };
        let table = Requirement::ByVoltage(vec![(220.0, 3.0), (300.0, 5.0)]);
        let mut c = VegetationCheck::new(
            vec![at(220.0, 0.0), at(380.0, 100.0)],
            &[5],
            VegetationParams {
                rectangle: both(table),
                growth_per_year: 0.0,
                buffer: 0.0,
                ..params
            },
        );
        assert_eq!(c.required(), [3.0, 5.0]);
        assert!(
            c.warnings()
                .iter()
                .any(|w| w.starts_with("required horizontal distance: "))
        );
        c.visit(None, 150.0, 4.0, 20.0, 5);
        c.visit(None, 150.0, 104.0, 20.0, 5);
        let r = c.finish();
        assert_eq!((r[0].encroaching, r[1].encroaching), (0, 1));
    }

    /// The rectangle against a swing arc: found as the wire blown to that
    /// side is, and between the solved positions too.
    #[test]
    fn the_rectangle_and_the_swing_arc() {
        use crate::positions::{Axis, SwingArc, WireShape};
        let ax = Axis::new([0.0, 0.0, 20.0], [100.0, 0.0, 20.0]).unwrap();
        let blown = |deg: f64, sag: f64| {
            let (s, c) = deg.to_radians().sin_cos();
            let mut w = level_wire();
            w.points = (0..=20)
                .map(|k| {
                    let t = f64::from(k) / 20.0;
                    let r = 4.0 * sag * t * (1.0 - t);
                    [100.0 * t, -r * s, 20.0 - r * c]
                })
                .collect();
            WireShape::new(w, &ax)
        };
        let (l, s, r) = (blown(-40.0, 5.0), blown(0.0, 4.0), blown(40.0, 5.0));
        let arc = Shape::Arc(SwingArc::with_margin(ax, &l, &s, &r, 0.0).unwrap());
        let p = [50.0, -6.0, 20.0 - 5.0 * 40f64.to_radians().cos()];
        let of = |w: WireShape| Shape::Wire(w).in_rectangle(p, 50.0, 3.0, 1.0, 5.0);
        let exact = of(r).unwrap().margin;
        let m = arc.in_rectangle(p, 50.0, 3.0, 1.0, 5.0).unwrap().margin;
        assert!((exact + 0.2139).abs() < 1e-3, "{exact}");
        assert!(m <= exact + 1e-9 && m > exact - 0.011, "{m} {exact}");
        // Beside the wire swung half way: no solved position is so near.
        let q = [50.0, -4.2, 20.0 - 4.5 * 20f64.to_radians().cos()];
        let near = |s: &Shape| {
            s.in_rectangle(q, 50.0, 2.0, 0.3, 9.0)
                .map_or(f64::INFINITY, |g| g.margin)
        };
        let solved = [blown(-40.0, 5.0), blown(0.0, 4.0), blown(40.0, 5.0)]
            .map(|w| near(&Shape::Wire(w)))
            .into_iter()
            .fold(f64::INFINITY, f64::min);
        assert!(near(&arc) < 0.0 && solved > near(&arc) + 0.05, "{solved}");
    }

    /// Of several points equally near the first by x, y, z is named (of
    /// two in one place the lower class), as the nearest and as the worst
    /// fall (2026-12-28): with one, three and all cores, and with the
    /// points in another order. By hand as well: the points looked at one
    /// by one in the order of their places, the first as near as the
    /// nearest. On a coarse grid, so that many are equally near, each
    /// block with some of them; with a rectangle too, and with trees too
    /// low to reach the wires (a worst fall that is none).
    #[test]
    fn the_first_by_place_is_named_however_the_points_are_shared() {
        let d = crate::rules::Requirement::Fixed;
        let rectangle = Rectangle {
            across: d(3.0),
            up: d(5.0),
        };
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut rnd = |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        };
        let mut other = level_wire();
        other.section = "other route".into();
        other.points.iter_mut().for_each(|p| p[1] = 9.0);
        let wires = vec![level_wire(), other];
        let ground = flat(0.0);
        // (Heights in metres above the ground, the wires at 20 m.)
        for (rectangle, low, high) in [(None, 8, 24), (Some(rectangle), 8, 24), (None, 3, 6)] {
            let params = VegetationParams {
                clearance: 4.0,
                fall_in: true,
                rectangle: rectangle.clone(),
                ..plain()
            };
            let mut points: Vec<(P3, u8)> = (0..3 * BLOCK as u64 + 777)
                .map(|_| {
                    let p = [
                        100.0 + rnd(100) as f64,
                        rnd(31) as f64 - 11.0,
                        (low + rnd(high - low + 1)) as f64,
                    ];
                    (p, 3 + rnd(3) as u8)
                })
                .collect();
            let new = || VegetationCheck::new(wires.clone(), &[3, 4, 5], params.clone());
            let at = |(p, class): &(P3, u8)| (p[0], p[1], p[2], *class);
            let mut results: Vec<(String, Vec<WireVegetation>)> = Vec::new();
            for threads in [1, 3, ohl_core::parallel::count()] {
                let mut c = new();
                c.visit_parallel_on(threads, Some(&ground), &points, at, &Budget::new())
                    .unwrap();
                results.push((format!("{threads} threads"), c.finish()));
            }
            // One after another, the other way round.
            let mut c = new();
            for (p, class) in points.iter().rev() {
                c.visit(Some(&ground), p[0], p[1], p[2], *class);
            }
            results.push(("the other way round".into(), c.finish()));
            for (what, r) in &results {
                assert_eq!(r, &results[0].1, "{what}, {rectangle:?}, from {low} m");
            }
            // By hand.
            points.sort_by(|a, b| by_place(*a, *b));
            points.dedup();
            let empty = new();
            let alone: Vec<Vec<WireVegetation>> = points
                .iter()
                .map(|(p, class)| {
                    let mut c = empty.fresh();
                    c.visit(Some(&ground), p[0], p[1], p[2], *class);
                    c.finish()
                })
                .collect();
            for (k, r) in results[0].1.iter().enumerate() {
                let least = |of: fn(&WireVegetation) -> f64| {
                    alone
                        .iter()
                        .map(|a| of(&a[k]))
                        .fold(f64::INFINITY, f64::min)
                };
                // (Low trees are beyond the search for the nearest.)
                assert_eq!(r.nearest.is_some(), low == 8);
                if let Some(near) = r.nearest {
                    let as_near: Vec<_> = (alone.iter())
                        .filter_map(|a| a[k].nearest)
                        .filter(|v| v.nearness() == near.nearness())
                        .collect();
                    assert!(as_near.len() > 10, "{}", as_near.len());
                    assert_eq!(
                        (near.point, near.class),
                        (as_near[0].point, as_near[0].class)
                    );
                    assert_eq!(
                        near.nearness(),
                        least(|r| r.nearest.map_or(f64::INFINITY, |v| v.nearness()))
                    );
                }
                let fall = r.worst_fall.unwrap();
                assert_eq!(fall.fall_margin.unwrap() < 0.0, low == 8);
                let as_bad: Vec<_> = (alone.iter())
                    .filter_map(|a| a[k].worst_fall)
                    .filter(|v| v.fall_margin == fall.fall_margin)
                    .collect();
                assert!(as_bad.len() > 10, "{}", as_bad.len());
                assert_eq!((fall.point, fall.class), (as_bad[0].point, as_bad[0].class));
                assert_eq!(
                    fall.fall_margin.unwrap(),
                    least(|r| r
                        .worst_fall
                        .and_then(|v| v.fall_margin)
                        .unwrap_or(f64::INFINITY))
                );
            }
        }
    }

    /// Parallel blocks find what one pass finds.
    #[test]
    fn parallel_blocks_find_the_same() {
        parallel_blocks(None);
        // With a rectangle too.
        let d = crate::rules::Requirement::Fixed;
        parallel_blocks(Some(Rectangle {
            across: d(3.0),
            up: d(5.0),
        }));
    }

    fn parallel_blocks(rectangle: Option<Rectangle>) {
        let ground = flat(0.0);
        let params = VegetationParams {
            clearance: 4.0,
            growth_per_year: 0.3,
            years: 3.0,
            fall_in: true,
            root_ball: 0.1,
            rectangle,
            ..plain()
        };
        // A pseudo-random forest beside the span.
        let mut pts = Vec::new();
        let mut s = 12345u64;
        let mut rnd = || {
            s = s
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (s >> 11) as f64 / (1u64 << 53) as f64
        };
        for _ in 0..(BLOCK + 5000) {
            pts.push([rnd() * 300.0, rnd() * 80.0 - 40.0, rnd() * 30.0]);
        }
        let mut one = VegetationCheck::new(vec![level_wire()], &[5], params.clone());
        for p in &pts {
            one.visit(Some(&ground), p[0], p[1], p[2], 5);
        }
        let mut par = VegetationCheck::new(vec![level_wire()], &[5], params.clone());
        par.visit_parallel(
            Some(&ground),
            &pts,
            |p| (p[0], p[1], p[2], 5),
            &Budget::new(),
        )
        .unwrap();
        assert_eq!(one.points, par.points);
        let (a, b) = (one.finish().remove(0), par.finish().remove(0));
        assert_eq!(a, b);
    }
}
