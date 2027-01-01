// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Optimum structure spotting (Phase 5): the structures along a route that
//! cost least, with every span keeping its ground clearance and every
//! structure within its allowable spans.
//!
//! A [`Problem`] is a ground profile along the route (station, elevation),
//! the points where a structure must stand (start, end, angle points),
//! zones where none may stand, and the **candidates**: structure types and
//! extensions, each with its price, the height of its lowest wire, whether
//! it is a dead-end, and its allowable spans by line angle
//! ([`ohl_structures::Capacity::spans_at`]).
//!
//! Structures may stand at **candidate stations**: every `step` metres from
//! the start, plus the required points. A span from station *i* to *j* is
//! feasible when it is no longer than `max_span` and the wire — a catenary
//! of the given horizontal tension and weight per metre between the lowest
//! wire points of the two structures (the design, maximum-sag condition)
//! — keeps `clearance` above the ground everywhere between them. Each
//! structure's wind span (half the sum of its spans) and its weight span
//! in **every condition** of the run (the wire's vertical load at it over
//! its vertical load per metre, [`spans`]) must be within the allowable
//! spans of its type at its line angle, and its suspension strings' swing
//! across the line within their limits.
//!
//! [`spot`] solves it by **dynamic programming** over the stations, the
//! classical method of optimum spotting (Mitra & Wolfenden, *A computer
//! technique for optimizing the sites and heights of transmission line
//! towers — a dynamic programming approach*, The Computer Journal 10(4),
//! 1968; see `docs/theory/spotting.md`). The state is (station *j*, candidate at
//! *j*, previous station *i*): the cheapest chain of structures from the
//! start ending with the span *i*→*j*. Keeping the previous station makes
//! the wind span of every structure exact. The weight span needs the back
//! span's part of it, which depends on the candidate at *i* too; the state
//! keeps that part in every condition for its cheapest way in, so a chain
//! that is only feasible through a dearer structure at *i* can be missed
//! (rare: the extensions of one type shift the low point by little).
//!
//! **Cost**: with *N* stations, *K* candidates and *R* stations within
//! `max_span` of each other, there are *N·K·R* states, each reached from
//! *K·R* states: *O(N·K²·R²)* time, of which *N·K²·R* span checks (each
//! walks the ground points of the span), and *O(N·K·R·M)* memory with *M*
//! conditions (one weight-span part each). A 10 km
//! route at 10 m steps with spans up to 500 m and 6 candidates is about
//! 10⁸ steps: seconds in a release build. Every state is one step of the
//! [`Budget`]: the run stops at its iteration or time limit, or when
//! cancelled, and says why.

pub mod governed;
pub mod obstacles;
pub mod route;
pub mod spans;
pub mod targets;

pub use obstacles::{ObstacleHit, Obstacles};
pub use spans::{StringSwing, Swing};

use spans::Load;

use std::time::Duration;

use ohl_core::budget::{Budget, Stop};
use ohl_core::units::{Force, ForcePerLength, Length};
use ohl_document::limit::{pair, pair_least, shown};
use ohl_sagtension::{Catenary, SpanGeometry};
use ohl_structures::{AllowedSpans, Capacity};

/// A structure type (with an extension) that may be placed.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    /// Structure type id.
    pub structure_type: String,
    /// Extension (none: the type as it is).
    pub extension: Option<String>,
    /// Height of the lowest wire point above the ground, m (the clamp of
    /// a suspension string, the attachment of a strain string).
    pub height: f64,
    /// What one costs, placed (supply, foundation, erection).
    pub cost: f64,
    /// A dead-end (every attachment a strain point): only dead-ends may
    /// stand at the start and the end.
    pub dead_end: bool,
    /// Allowable spans by line angle (none: no limits).
    pub capacity: Option<Capacity>,
    /// Its suspension strings whose swing across the line is checked, in
    /// every condition (roadmap O33 part 2; empty: none checked).
    pub swings: Vec<StringSwing>,
}

/// What a candidate may carry at a line angle: `None` if it may not stand
/// there, `Some(None)` without limits.
fn allowed(c: &Candidate, angle_deg: f64) -> Option<Option<AllowedSpans>> {
    match &c.capacity {
        Some(cap) if !cap.spans.is_empty() => cap.spans_at(angle_deg).map(Some),
        // Without Method 1 a dead-end may turn any angle, others none.
        _ => (angle_deg.abs() < 1e-6 || c.dead_end).then_some(None),
    }
}

/// A limit a structure breaks ([`Problem::fits`]).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Broken {
    /// Its wind span over the allowable one.
    Wind(f64, f64),
    /// Its weight span in a condition over the allowable one.
    Weight(Condition, f64, f64),
    /// Below the smallest allowable one.
    MinWeight(Condition, f64, f64),
    /// Below 0 with a suspension string (uplift checked).
    Uplift(Condition, f64),
    /// A string's swing over its limit: the swing and the limit, degrees.
    Swing(Condition, f64, f64),
}

/// A point where a structure must stand.
#[derive(Debug, Clone, PartialEq)]
pub struct RequiredPoint {
    /// Station, m.
    pub station: f64,
    /// Line angle there, degrees.
    pub angle_deg: f64,
    /// Only these candidates may stand there (indices in
    /// [`Problem::candidates`]; empty: any that may turn its angle).
    pub only: Vec<usize>,
    /// Pinned by the user (not only an angle point of the alignment).
    pub pinned: bool,
}

/// A weather case checked besides the design condition: the wire's
/// catenary in it, by its parameter \\( C = H/w \\) (m). The shape of a
/// catenary between two given points depends only on \\( C \\), and a
/// smaller \\( C \\) hangs lower everywhere between them: the case of the
/// smallest parameter governs every span's clearance. Its weight spans
/// and swings are taken from its horizontal tension and its loads
/// ([`spans`]).
#[derive(Debug, Clone, PartialEq)]
pub struct CheckCase {
    /// Its name, for the report.
    pub name: String,
    /// \\( H/w \\) with \\( w \\) the resultant load per metre (the
    /// weight, the ice and the wind; the whole sag taken as vertical,
    /// conservative), m: its clearance.
    pub parameter: f64,
    /// \\( H/w_v \\) with \\( w_v \\) the vertical load per metre only
    /// (the weight and the ice), m: at or above `parameter`; their ratio is
    /// the wire's swing (\\( \cos\varphi = w_v/w \\)).
    pub vertical_parameter: f64,
    /// \\( w_v \\), N/m (the strings' swing: their own weight and wind
    /// against the wire's).
    pub vertical_load: f64,
    /// The wind pressure, Pa (the strings' own wind; 0: still air).
    pub wind_pressure: f64,
}

/// A condition of a run: the design condition or one of
/// [`Problem::cases`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Condition {
    /// The design condition (`horizontal_tension`, `weight`).
    Design,
    /// [`Problem::cases`]`[k]`.
    Case(usize),
}

/// A spotting problem along one route.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    /// Ground profile: (station, elevation), m, stations rising; the
    /// ground is linear between the points. The route runs from the first
    /// to the last station.
    pub ground: Vec<[f64; 2]>,
    /// Points where a structure must stand besides the start and the end
    /// (angle points of the alignment, points the user pins), one per
    /// station.
    pub required: Vec<RequiredPoint>,
    /// Station ranges where no structure may stand, m.
    pub forbidden: Vec<[f64; 2]>,
    /// Candidates.
    pub candidates: Vec<Candidate>,
    /// Distance between candidate stations, m.
    pub step: f64,
    /// Longest span, m.
    pub max_span: f64,
    /// Shortest span, m.
    pub min_span: f64,
    /// Smallest vertical distance from the wire to the ground, m.
    pub clearance: f64,
    /// Horizontal tension of the wire in the design condition, N.
    pub horizontal_tension: f64,
    /// Weight of the wire per metre in that condition, N/m (with wind:
    /// the resultant of its weight, ice and wind).
    pub weight: f64,
    /// The design condition's vertical share of that load
    /// (\\( w_v / w \\), above 0 up to 1: 1 without wind), for the
    /// wire's swing and the weight spans.
    pub design_cos: f64,
    /// The design condition's wind pressure, Pa (the strings' own wind; 0:
    /// still air).
    pub wind_pressure: f64,
    /// Further weather cases whose ground clearance is kept too (the
    /// design condition's always is), each by its catenary parameters
    /// (decided 2026-12-06, roadmap O33: several weather cases in one
    /// run). Empty: the design condition only, as before.
    pub cases: Vec<CheckCase>,
    /// Whether **uplift** is checked: no structure with a suspension
    /// string (not a [`Candidate::dead_end`]) may have a weight span below
    /// 0 in any condition ([`spans`]).
    pub uplift: bool,
    /// Obstacles in plan: the targets of the clearance rules' point rules
    /// kept by every span (roadmap O33 part 2; [`obstacles`]). Empty: the
    /// ground only, as before.
    pub obstacles: Obstacles,
    /// Cost of each span (stringing labour).
    pub span_cost: f64,
    /// Cost per metre of wire length of a span (all its wires).
    pub wire_cost_per_m: f64,
}

/// A structure placed.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    /// Station, m.
    pub station: f64,
    /// Ground elevation there, m.
    pub ground: f64,
    /// Candidate (index in [`Problem::candidates`]).
    pub candidate: usize,
    /// Line angle, degrees.
    pub angle_deg: f64,
    /// Wind span, m.
    pub wind_span: f64,
    /// Weight span in the design condition, m ([`spans`]).
    pub weight_span: f64,
    /// The largest weight span over the conditions of the run, m, and its
    /// condition.
    pub weight_largest: (f64, Condition),
    /// The smallest, m, and its condition (below 0: pulled up).
    pub weight_smallest: (f64, Condition),
    /// The largest swing across the line of its strings whose swing is
    /// checked (none: none checked).
    pub swing: Option<Swing>,
    /// Its type's allowable spans at its line angle (none: no limits).
    pub limits: Option<AllowedSpans>,
}

/// A span of the result.
#[derive(Debug, Clone, PartialEq)]
pub struct SpanResult {
    /// Horizontal length, m.
    pub length: f64,
    /// Length of the wire, m.
    pub wire_length: f64,
    /// Smallest vertical distance from the wire to the ground, m, in the
    /// condition of the largest sag ([`Spotting::clearance_condition`]).
    pub clearance: f64,
    /// Station where it is, m.
    pub clearance_at: f64,
    /// The least margin over the obstacles' requirements (none: no
    /// obstacle within reach that the ground clearance does not keep
    /// already).
    pub obstacle: Option<ObstacleHit>,
}

/// A spotting result.
#[derive(Debug, Clone, PartialEq)]
pub struct Spotting {
    /// Structures in station order.
    pub structures: Vec<Placed>,
    /// Spans between them.
    pub spans: Vec<SpanResult>,
    /// Cost of the structures.
    pub structure_cost: f64,
    /// Cost of the spans (labour).
    pub span_cost: f64,
    /// Cost of the wire.
    pub wire_cost: f64,
    /// Everything.
    pub total: f64,
    /// The condition whose clearance governed every span (the smallest
    /// catenary parameter: the largest sag).
    pub clearance_condition: Condition,
    /// Whether uplift was checked (in every condition).
    pub uplift: bool,
    /// Candidate stations looked at.
    pub stations: usize,
    /// States of the dynamic programme.
    pub states: u64,
    /// Obstacle requirements checked span by span, and those the ground
    /// clearance keeps already (left out: a true bound).
    pub obstacle_requirements: (usize, usize),
    /// The widest reach from the centreline in plan the obstacles'
    /// requirements need, m (the line's half width, the wire's swing, the
    /// rules' distances): targets must be read that far.
    pub obstacle_reach: f64,
    /// Time taken.
    pub elapsed: Duration,
}

/// Why spotting found nothing.
#[derive(Debug, Clone, PartialEq)]
pub enum SpotError {
    /// The problem is not well posed.
    Invalid(String),
    /// No placement keeps every limit.
    Infeasible(String),
    /// An exit clause stopped it.
    Stopped(Stop),
}

impl std::fmt::Display for SpotError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(m) => write!(f, "spotting: {m}"),
            Self::Infeasible(m) => write!(f, "spotting found no placement: {m}"),
            Self::Stopped(s) => write!(f, "spotting {s}"),
        }
    }
}

impl std::error::Error for SpotError {}

/// How much one spotting round computes ([`Problem::size`]): the same in
/// every round of a run (the rounds change the cases' tensions, not the
/// stations or the candidates).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Size {
    /// Candidate stations.
    pub stations: usize,
    /// States of the dynamic programme ([`Spotting::states`] of one
    /// round).
    pub states: u64,
    /// Spans checked: each state's span from every candidate allowed at
    /// its previous station.
    pub span_checks: u64,
}

/// A spotting run under way, shared with whoever shows it (the counters
/// only count: the run is the same with or without them).
#[derive(Debug, Default)]
pub struct Progress {
    /// States of the round under way done (updated once per station).
    pub done: std::sync::atomic::AtomicU64,
    /// Its states in all (0: not known yet).
    pub total: std::sync::atomic::AtomicU64,
    /// The round under way (1: the first; 0: none started).
    pub round: std::sync::atomic::AtomicUsize,
    /// Obstacle points read so far (before the rounds).
    pub read: std::sync::atomic::AtomicU64,
}

/// Exit clauses of a spotting run: 500 million states or 5 minutes.
pub fn default_budget() -> Budget {
    Budget::new()
        .max_iterations(500_000_000)
        .time_limit(Duration::from_secs(300))
}

/// One span checked (its weight-span parts apart, [`Problem::span`]).
#[derive(Debug, Clone, Copy)]
struct SpanCheck {
    /// In the design condition.
    wire_length: f64,
    /// In the condition of the largest sag.
    clearance: f64,
    clearance_at: f64,
    /// The least margin over the obstacles.
    obstacle: Option<ObstacleHit>,
}

/// A span of a placement checked: its length, the check and its
/// weight-span parts in each condition ([`Params::loads`]).
type Checked = (f64, SpanCheck, Vec<[f64; 2]>);

/// The catenary parameters of a run, m: the design condition's and the
/// largest sag's; the loads of every condition (distinct, the design
/// condition first) and whether uplift is checked.
#[derive(Debug, Clone)]
pub(crate) struct Params {
    design: f64,
    sag: (f64, Condition),
    loads: Vec<Load>,
    uplift: bool,
}

/// A candidate station.
#[derive(Debug, Clone)]
struct Station {
    s: f64,
    z: f64,
    angle: f64,
    /// A structure must stand here.
    required: bool,
    /// Candidates allowed here and their limits.
    allowed: Vec<(usize, Option<AllowedSpans>)>,
}

impl Problem {
    fn check(&self) -> Result<(), SpotError> {
        let bad = |m: &str| Err(SpotError::Invalid(m.into()));
        let positive = |x: f64| x.is_finite() && x > 0.0;
        if self.ground.len() < 2 || self.ground.windows(2).any(|w| !positive(w[1][0] - w[0][0])) {
            return bad("the ground profile needs two points or more, stations rising");
        }
        if !positive(self.step) {
            return bad("the step must be above 0 m");
        }
        // A tiny step would make (and allocate) more stations than any
        // route needs: refused before the stations are made (code review
        // 2026-10-26).
        let length = self.ground[self.ground.len() - 1][0] - self.ground[0][0];
        let stations = length / self.step;
        if stations.is_nan() || stations > MAX_STATIONS as f64 {
            return Err(SpotError::Invalid(format!(
                "the step {} m gives {stations:.0} stations on the route's {length:.0} m; at \
                 most {MAX_STATIONS}: give a larger step",
                self.step
            )));
        }
        if !positive(self.max_span) || self.min_span < 0.0 || self.min_span >= self.max_span {
            return bad("the spans must be 0 ≤ min < max");
        }
        if !(positive(self.horizontal_tension) && positive(self.weight)) {
            return bad("tension and weight must be above 0");
        }
        if !(positive(self.design_cos) && self.design_cos <= 1.0 + 1e-12)
            || !(self.wind_pressure >= 0.0 && self.wind_pressure.is_finite())
        {
            return bad(
                "the design condition's vertical share must be above 0 up to 1, its wind \
                        pressure 0 or more",
            );
        }
        if let Some(c) = self.cases.iter().find(|c| {
            !(positive(c.parameter)
                && positive(c.vertical_parameter)
                && c.vertical_parameter >= c.parameter * (1.0 - 1e-12)
                && positive(c.vertical_load)
                && c.wind_pressure >= 0.0
                && c.wind_pressure.is_finite())
        }) {
            return Err(SpotError::Invalid(format!(
                "weather case {}: its catenary parameters and vertical load must be above 0 (the \
                 vertical one at or above the other), its wind pressure 0 or more",
                c.name
            )));
        }
        if self.candidates.is_empty() {
            return bad("no candidate structures");
        }
        if !self.candidates.iter().any(|c| c.dead_end) {
            return bad("no dead-end among the candidates (needed at the start and the end)");
        }
        Ok(())
    }

    /// Ground elevation at a station (linear; the ends held beyond).
    pub fn ground_at(&self, s: f64) -> f64 {
        let g = &self.ground;
        let k = g.partition_point(|p| p[0] <= s);
        if k == 0 {
            return g[0][1];
        }
        if k >= g.len() {
            return g[g.len() - 1][1];
        }
        let (a, b) = (g[k - 1], g[k]);
        a[1] + (b[1] - a[1]) * (s - a[0]) / (b[0] - a[0])
    }

    /// The catenary parameters: the design condition's and the smallest of
    /// it and the cases' (the largest sag; the first condition wins a
    /// tie); the loads of the design condition and of every case not the
    /// same as one before (the route's first case is the design
    /// condition).
    fn params(&self) -> Params {
        let design = self.horizontal_tension / self.weight;
        let mut sag = (design, Condition::Design);
        for (k, c) in self.cases.iter().enumerate() {
            if c.parameter < sag.0 {
                sag = (c.parameter, Condition::Case(k));
            }
        }
        let mut loads = vec![Load {
            cond: Condition::Design,
            c: design,
            c_v: design / self.design_cos,
            vertical: self.weight * self.design_cos,
            pressure: self.wind_pressure,
        }];
        let near = |a: f64, b: f64| (a - b).abs() <= 1e-12 * a.abs().max(b.abs());
        for (k, c) in self.cases.iter().enumerate() {
            let l = Load {
                cond: Condition::Case(k),
                c: c.parameter,
                c_v: c.vertical_parameter,
                vertical: c.vertical_load,
                pressure: c.wind_pressure,
            };
            if !loads.iter().any(|x| {
                near(x.c, l.c)
                    && near(x.c_v, l.c_v)
                    && near(x.vertical, l.vertical)
                    && near(x.pressure, l.pressure)
            }) {
                loads.push(l);
            }
        }
        Params {
            design,
            sag,
            loads,
            uplift: self.uplift,
        }
    }

    /// The catenary of parameter `c` (m) over a span of `length` and
    /// `rise`: its solution (the shape depends on `c` only).
    fn catenary(c: f64, length: f64, rise: f64) -> Option<ohl_sagtension::SpanSolution> {
        Catenary::new(Force::from_si(c), ForcePerLength::from_si(1.0))
            .and_then(|cat| {
                cat.solve(SpanGeometry::inclined(
                    Length::from_si(length),
                    Length::from_si(rise),
                ))
            })
            .ok()
    }

    /// The span from station `si` (wire at `zi`) to `sj` (wire at `zj`)
    /// in every condition of `p`, its weight-span parts in each condition
    /// into `parts` ([`Params::loads`], [`spans::Load::parts`]); `None` if
    /// the clearance falls below `stop_below` on the way (when given) or a
    /// catenary cannot be solved.
    #[allow(clippy::too_many_arguments)]
    fn span(
        &self,
        p: &Params,
        ix: &obstacles::Index,
        si: f64,
        zi: f64,
        sj: f64,
        zj: f64,
        stop_below: Option<f64>,
        parts: &mut Vec<[f64; 2]>,
    ) -> Option<SpanCheck> {
        let length = sj - si;
        let c = p.sag.0;
        let sol = Self::catenary(c, length, zj - zi)?;
        let low_x = sol.low_point_x().si();
        let wire = |x: f64| zi + sol.elevation(Length::from_si(x)).si();
        let mut best = (f64::INFINITY, si);
        let g = &self.ground;
        let mut k = g.partition_point(|p| p[0] <= si).saturating_sub(1);
        while k + 1 < g.len() && g[k][0] < sj {
            let (a, b) = (g[k], g[k + 1]);
            let (x0, x1) = (a[0].max(si) - si, b[0].min(sj) - si);
            if x1 >= x0 {
                let m = (b[1] - a[1]) / (b[0] - a[0]);
                // Wire minus ground is convex on a linear piece of ground:
                // least where the wire's slope is the ground's.
                let x = (low_x + c * m.asinh()).clamp(x0, x1);
                let d = wire(x) - (a[1] + m * (x + si - a[0]));
                if d < best.0 {
                    best = (d, si + x);
                    if stop_below.is_some_and(|need| d < need) {
                        return None;
                    }
                }
            }
            k += 1;
        }
        let obstacle = self
            .obstacle_margin(ix, si, zi, sj, zj, (&sol, c), stop_below.is_some())
            .ok()?;
        if stop_below.is_some() && obstacle.is_some() {
            return None;
        }
        // The design condition's length: the same catenary when the
        // parameter is.
        let wire_length = if p.design == c {
            sol.length().si()
        } else {
            Self::catenary(p.design, length, zj - zi)?.length().si()
        };
        parts.clear();
        for l in &p.loads {
            parts.push(l.parts(length, zj - zi)?);
        }
        Some(SpanCheck {
            wire_length,
            clearance: best.0,
            clearance_at: best.1,
            obstacle,
        })
    }

    /// Checks structure `c` with `limits` at line angle `angle_deg`: its
    /// wind span `wind`, and in each condition of `p` its weight span
    /// (`weight(q)` for [`Params::loads`]`[q]`) against its type's
    /// allowable spans, against 0 with a suspension string when uplift is
    /// checked, and its strings' swing against their limits.
    #[allow(clippy::too_many_arguments)]
    fn fits(
        &self,
        p: &Params,
        c: usize,
        limits: Option<AllowedSpans>,
        angle_deg: f64,
        wind: f64,
        weight: impl Fn(usize) -> f64,
    ) -> Result<(), Broken> {
        if let Some(l) = limits.filter(|l| wind > l.wind_span + 1e-9) {
            return Err(Broken::Wind(wind, l.wind_span));
        }
        let cand = &self.candidates[c];
        for (q, load) in p.loads.iter().enumerate() {
            let w = weight(q);
            if let Some(l) = limits {
                if w > l.weight_span + 1e-9 {
                    return Err(Broken::Weight(load.cond, w, l.weight_span));
                }
                if let Some(m) = l.min_weight_span.filter(|m| w < m - 1e-9) {
                    return Err(Broken::MinWeight(load.cond, w, m));
                }
            }
            if p.uplift && !cand.dead_end && w < -1e-9 {
                return Err(Broken::Uplift(load.cond, w));
            }
            for s in &cand.swings {
                if !load.swing_kept(wind, w, angle_deg, s) {
                    return Err(Broken::Swing(
                        load.cond,
                        load.swing_deg(wind, w, angle_deg, s),
                        s.max_deg,
                    ));
                }
            }
        }
        Ok(())
    }

    fn stations(&self) -> Result<Vec<Station>, SpotError> {
        let (start, end) = (self.ground[0][0], self.ground[self.ground.len() - 1][0]);
        // (station, angle, required, the required point).
        let mut points: Vec<(f64, f64, bool, Option<usize>)> =
            vec![(start, 0.0, true, None), (end, 0.0, true, None)];
        for (k, r) in self.required.iter().enumerate() {
            if !(r.station > start && r.station < end) {
                return Err(SpotError::Invalid(format!(
                    "required point at {:.1} m is not inside the route",
                    r.station
                )));
            }
            points.push((r.station, r.angle_deg, true, Some(k)));
        }
        let n = ((end - start) / self.step).floor() as usize;
        for k in 1..=n {
            points.push((start + k as f64 * self.step, 0.0, false, None));
        }
        // Required points first among equal stations, then one per station.
        points.sort_by(|a, b| {
            a.0.total_cmp(&b.0)
                .then(b.2.cmp(&a.2))
                .then(b.3.is_some().cmp(&a.3.is_some()))
        });
        if let Some(w) = points
            .windows(2)
            .find(|w| w[0].3.is_some() && w[1].3.is_some() && (w[1].0 - w[0].0).abs() < 1e-6)
        {
            return Err(SpotError::Invalid(format!(
                "two points where a structure must stand at {:.1} m: give one",
                w[0].0
            )));
        }
        points.dedup_by(|b, a| (b.0 - a.0).abs() < 1e-6);
        let forbidden = |s: f64| self.forbidden.iter().any(|f| s > f[0] && s < f[1]);
        let last = points.len() - 1;
        let mut out = Vec::new();
        for (k, (s, angle, required, point)) in points.into_iter().enumerate() {
            let only = point.map_or(&[][..], |i| self.required[i].only.as_slice());
            if forbidden(s) {
                if required {
                    return Err(SpotError::Invalid(format!(
                        "a structure must stand at {s:.1} m, in a forbidden zone"
                    )));
                }
                continue;
            }
            let end_point = k == 0 || k == last;
            let allowed: Vec<_> = self
                .candidates
                .iter()
                .enumerate()
                .filter(|(i, c)| {
                    (!end_point || c.dead_end) && (only.is_empty() || only.contains(i))
                })
                .filter_map(|(i, c)| allowed(c, angle).map(|l| (i, l)))
                .collect();
            if allowed.is_empty() && required {
                return Err(SpotError::Infeasible(format!(
                    "no candidate{} may stand at {s:.1} m (line angle {angle:.1}°)",
                    if only.is_empty() {
                        ""
                    } else {
                        " of the type pinned there"
                    }
                )));
            }
            out.push(Station {
                s,
                z: self.ground_at(s),
                angle,
                required,
                allowed,
            });
        }
        Ok(out)
    }

    /// The words for what structure `s` (m), of type `t`, breaks.
    fn broken_words(
        &self,
        s: f64,
        t: &str,
        b: Broken,
        names: impl Fn(Condition) -> String,
    ) -> String {
        match b {
            Broken::Wind(w, l) => {
                let [w, l] = pair(w, l, 1);
                format!("{s:.1} m: wind span {w} m over the {l} m of {t}")
            }
            Broken::Weight(c, w, l) => {
                let ([w, l], c) = (pair(w, l, 1), names(c));
                format!("{s:.1} m: weight span {w} m in {c} over the {l} m of {t}")
            }
            Broken::MinWeight(c, w, l) => {
                let ([w, l], c) = (pair_least(w, l, 1), names(c));
                format!("{s:.1} m: weight span {w} m in {c} below the {l} m of {t}")
            }
            Broken::Uplift(c, w) => {
                let ([w, _], c) = (pair_least(w, 0.0, 1), names(c));
                format!("{s:.1} m: weight span {w} m in {c}: {t} pulled up")
            }
            Broken::Swing(c, a, l) => {
                let ([a, l], c) = (pair(a, l, 1), names(c));
                format!(
                    "{s:.1} m: a string of {t} swings {a}° across the line in {c}, over its {l}°"
                )
            }
        }
    }

    /// Checks a placement — (station, candidate) in station order, from
    /// the start to the end, angles from [`Problem::required`] — and gives
    /// its cost, or the first limit it breaks.
    pub fn evaluate(&self, placement: &[(f64, usize)]) -> Result<Spotting, String> {
        self.check().map_err(|e| e.to_string())?;
        let angle = |s: f64| {
            self.required
                .iter()
                .find(|r| (r.station - s).abs() < 1e-6)
                .map_or(0.0, |r| r.angle_deg)
        };
        let n = placement.len();
        let (start, end) = (self.ground[0][0], self.ground[self.ground.len() - 1][0]);
        if n < 2 || (placement[0].0 - start).abs() > 1e-6 || (placement[n - 1].0 - end).abs() > 1e-6
        {
            return Err("a placement runs from the start to the end".into());
        }
        for r in &self.required {
            let Some(p) = placement.iter().find(|p| (p.0 - r.station).abs() < 1e-6) else {
                return Err(format!(
                    "no structure at the required point {:.1} m",
                    r.station
                ));
            };
            if !r.only.is_empty() && !r.only.contains(&p.1) {
                return Err(format!(
                    "{:.1} m: {} is not the type pinned there",
                    r.station, self.candidates[p.1].structure_type
                ));
            }
        }
        if let Some(p) = placement
            .iter()
            .find(|p| self.forbidden.iter().any(|f| p.0 > f[0] && p.0 < f[1]))
        {
            return Err(format!("{:.1} m is in a forbidden zone", p.0));
        }
        let params = self.params();
        let ix = self.obstacle_index(&params);
        let mut checks: Vec<Checked> = Vec::new();
        for w in placement.windows(2) {
            let ((si, ki), (sj, kj)) = (w[0], w[1]);
            let (ci, cj) = (&self.candidates[ki], &self.candidates[kj]);
            let length = sj - si;
            if length > self.max_span + 1e-9 || length < self.min_span - 1e-9 {
                return Err(format!(
                    "span {si:.1}–{sj:.1} m: {length:.1} m is out of range"
                ));
            }
            let mut parts = Vec::new();
            let span = self
                .span(
                    &params,
                    &ix,
                    si,
                    self.ground_at(si) + ci.height,
                    sj,
                    self.ground_at(sj) + cj.height,
                    None,
                    &mut parts,
                )
                .ok_or_else(|| format!("span {si:.1}–{sj:.1} m: no catenary"))?;
            if span.clearance < self.clearance - 1e-9 {
                let [found, least] = pair_least(span.clearance, self.clearance, 2);
                return Err(format!(
                    "span {si:.1}–{sj:.1} m: clearance {found} m of {least} m at {:.1} m",
                    span.clearance_at
                ));
            }
            if let Some(h) = span.obstacle.filter(|h| h.margin < -1e-9) {
                let t = &self.obstacles.targets[h.target];
                return Err(format!(
                    "span {si:.1}–{sj:.1} m: {} m short of rule {}'s {:.2} m to a class {} \
                     target at {:.1} m (wire at {:.1} m)",
                    shown(-h.margin, Some(0.0), 2),
                    self.obstacles.rules[t.rule as usize].name,
                    t.distance,
                    t.class,
                    t.station,
                    h.at
                ));
            }
            checks.push((length, span, parts));
        }
        let names = |c: Condition| match c {
            Condition::Design => "the design condition".to_owned(),
            Condition::Case(k) => self.cases.get(k).map_or("?".into(), |x| x.name.clone()),
        };
        for (k, &(s, c)) in placement.iter().enumerate() {
            let cand = &self.candidates[c];
            if (k == 0 || k == n - 1) && !cand.dead_end {
                return Err(format!("{s:.1} m: the ends need dead-ends"));
            }
            let limits = allowed(cand, angle(s)).ok_or_else(|| {
                format!("{s:.1} m: {} may not turn this angle", cand.structure_type)
            })?;
            self.fits(
                &params,
                c,
                limits,
                angle(s),
                wind_span_at(&checks, k),
                |q| weight_at(&checks, k, q),
            )
            .map_err(|b| self.broken_words(s, &cand.structure_type, b, names))?;
        }
        let mut out = self.assemble(placement, &checks, angle, &params);
        out.obstacle_requirements = (ix.kept, ix.implied);
        out.obstacle_reach = ix.reach;
        Ok(out)
    }

    fn assemble(
        &self,
        placement: &[(f64, usize)],
        checks: &[Checked],
        angle: impl Fn(f64) -> f64,
        params: &Params,
    ) -> Spotting {
        let structures: Vec<Placed> = placement
            .iter()
            .enumerate()
            .map(|(k, &(s, c))| {
                let cand = &self.candidates[c];
                let a = angle(s);
                let wind_span = wind_span_at(checks, k);
                let weights: Vec<(f64, Condition)> = params
                    .loads
                    .iter()
                    .enumerate()
                    .map(|(q, l)| (weight_at(checks, k, q), l.cond))
                    .collect();
                // The first is the design condition's, which wins a tie.
                let pick = |better: fn(f64, f64) -> bool| {
                    weights
                        .iter()
                        .copied()
                        .reduce(|a, b| if better(b.0, a.0) { b } else { a })
                        .expect("the design condition")
                };
                let swing = params
                    .loads
                    .iter()
                    .zip(&weights)
                    .flat_map(|(l, &(w, cond))| {
                        cand.swings.iter().map(move |st| Swing {
                            angle_deg: l.swing_deg(wind_span, w, a, st),
                            condition: cond,
                            max_deg: st.max_deg,
                        })
                    })
                    // The largest share of its limit.
                    .reduce(|x, y| {
                        if y.angle_deg / y.max_deg > x.angle_deg / x.max_deg {
                            y
                        } else {
                            x
                        }
                    });
                Placed {
                    station: s,
                    ground: self.ground_at(s),
                    candidate: c,
                    angle_deg: a,
                    wind_span,
                    weight_span: weights[0].0,
                    weight_largest: pick(|b, a| b > a),
                    weight_smallest: pick(|b, a| b < a),
                    swing,
                    limits: allowed(cand, a).flatten(),
                }
            })
            .collect();
        let spans: Vec<SpanResult> = checks
            .iter()
            .map(|(length, c, _)| SpanResult {
                length: *length,
                wire_length: c.wire_length,
                clearance: c.clearance,
                clearance_at: c.clearance_at,
                obstacle: c.obstacle,
            })
            .collect();
        let structure_cost = placement
            .iter()
            .map(|&(_, c)| self.candidates[c].cost)
            .sum();
        let span_cost = self.span_cost * spans.len() as f64;
        let wire_cost = self.wire_cost_per_m * spans.iter().map(|s| s.wire_length).sum::<f64>();
        Spotting {
            structures,
            spans,
            structure_cost,
            span_cost,
            wire_cost,
            total: structure_cost + span_cost + wire_cost,
            clearance_condition: params.sag.1,
            uplift: params.uplift,
            stations: 0,
            states: 0,
            obstacle_requirements: (0, 0),
            obstacle_reach: 0.0,
            elapsed: Duration::ZERO,
        }
    }
}

/// Wind span of structure `k` from its spans.
fn wind_span_at(checks: &[Checked], k: usize) -> f64 {
    let back = k.checked_sub(1).map_or(0.0, |b| checks[b].0);
    (back + checks.get(k).map_or(0.0, |a| a.0)) / 2.0
}

/// Weight span of structure `k` in condition `q` ([`Params::loads`]): its
/// back span's ahead part and its ahead span's back part.
fn weight_at(checks: &[Checked], k: usize, q: usize) -> f64 {
    let back = k.checked_sub(1).map_or(0.0, |b| checks[b].2[q][1]);
    back + checks.get(k).map_or(0.0, |a| a.2[q][0])
}

const NONE: u32 = u32::MAX;

/// The most stations a route is divided into by its step (a limit of the
/// computation, not of the design: 1 000 km at 1 m).
pub const MAX_STATIONS: usize = 1_000_000;

impl Problem {
    /// The stations within reach behind each station, not beyond a
    /// required one, as [`spot`] takes them: a range of station indices
    /// (the stations rise, so those whose span is within the limits lie
    /// together).
    fn reach(&self, st: &[Station]) -> Vec<std::ops::Range<usize>> {
        let mut first = 0;
        (0..st.len())
            .map(|j| {
                let from = first;
                if st[j].required {
                    first = j;
                }
                let sj = st[j].s;
                let lo = from + st[from..j].partition_point(|x| sj - x.s > self.max_span + 1e-9);
                let hi = from + st[from..j].partition_point(|x| sj - x.s >= self.min_span - 1e-9);
                lo..hi.max(lo)
            })
            .collect()
    }

    /// How much one round of [`spot`] computes, counted without solving
    /// (cheap: no span is checked).
    pub fn size(&self) -> Result<Size, SpotError> {
        self.check()?;
        let st = self.stations()?;
        let reach = self.reach(&st);
        // Candidates allowed at the stations before each, summed.
        let mut before = vec![0u64; st.len() + 1];
        for (k, s) in st.iter().enumerate() {
            before[k + 1] = before[k] + s.allowed.len() as u64;
        }
        let mut out = Size {
            stations: st.len(),
            ..Size::default()
        };
        for (j, r) in reach.iter().enumerate().skip(1) {
            let k = st[j].allowed.len() as u64;
            out.states += k * r.len() as u64;
            out.span_checks += k * (before[r.end] - before[r.start]);
        }
        Ok(out)
    }

    /// The time one round of [`spot`] takes on this computer, s, measured
    /// on a sample of its states spread evenly along the route (at most
    /// `states` of them, and at most `limit` long): each state's whole
    /// work, every span from the candidates at its previous station
    /// checked and, where a span passes, its structure checked with every
    /// way into it — more than the run does (it skips the ways that cannot
    /// be cheaper), so the time is rather over than under. None: the
    /// route has no state.
    pub fn round_seconds(&self, states: usize, limit: Duration) -> Result<Option<f64>, SpotError> {
        let size = self.size()?;
        if size.states == 0 || states == 0 {
            return Ok(None);
        }
        let started = std::time::Instant::now();
        let params = self.params();
        let ix = self.obstacle_index(&params);
        let st = self.stations()?;
        let reach = self.reach(&st);
        let m = params.loads.len();
        let mut parts: Vec<[f64; 2]> = Vec::with_capacity(m);
        // Every `stride`th state, counted as the run counts them.
        let stride = size.states.div_ceil(states as u64).max(1);
        let (mut next, mut index, mut sampled) = (stride / 2, 0u64, 0u64);
        let timed = std::time::Instant::now();
        'stations: for j in 1..st.len() {
            let width = st[j].allowed.len() as u64 * reach[j].len() as u64;
            while next < index + width {
                let w = (next - index) as usize;
                let (a, p) = (w / reach[j].len(), w % reach[j].len());
                let cj = st[j].allowed[a].0;
                let i = reach[j].start + p;
                let zj = st[j].z + self.candidates[cj].height;
                for &(ci, limits) in &st[i].allowed {
                    let zi = st[i].z + self.candidates[ci].height;
                    if self
                        .span(
                            &params,
                            &ix,
                            st[i].s,
                            zi,
                            st[j].s,
                            zj,
                            Some(self.clearance),
                            &mut parts,
                        )
                        .is_none()
                    {
                        continue;
                    }
                    let length = st[j].s - st[i].s;
                    for h in reach[i].clone() {
                        let wind = (st[i].s - st[h].s + length) / 2.0;
                        let _ = std::hint::black_box(self.fits(
                            &params,
                            ci,
                            limits,
                            st[i].angle,
                            wind,
                            |q| parts[q][0] + parts[q][1],
                        ));
                    }
                }
                sampled += 1;
                next += stride;
                if started.elapsed() > limit {
                    break 'stations;
                }
            }
            index += width;
        }
        // The round's setup (stations, the obstacles' index) once, then
        // the states.
        let setup = (timed - started).as_secs_f64();
        Ok((sampled > 0)
            .then(|| setup + timed.elapsed().as_secs_f64() / sampled as f64 * size.states as f64))
    }
}

/// The least-cost placement of structures (see the crate documentation).
pub fn spot(problem: &Problem, budget: &Budget) -> Result<Spotting, SpotError> {
    spot_with(problem, budget, None)
}

/// [`spot`], counting its states into `progress` as it goes (its round
/// not changed).
pub fn spot_with(
    problem: &Problem,
    budget: &Budget,
    progress: Option<&Progress>,
) -> Result<Spotting, SpotError> {
    use std::sync::atomic::Ordering::Relaxed;
    problem.check()?;
    let mut run = budget.start();
    let params = problem.params();
    let ix = problem.obstacle_index(&params);
    let m = params.loads.len();
    let st = problem.stations()?;
    let n = st.len();
    // Stations within reach behind each station, not beyond a required one.
    let mut first = 0;
    let preds: Vec<Vec<usize>> = (0..n)
        .map(|j| {
            let from = first;
            if st[j].required {
                first = j;
            }
            (from..j)
                .filter(|&i| {
                    let l = st[j].s - st[i].s;
                    l <= problem.max_span + 1e-9 && l >= problem.min_span - 1e-9
                })
                .collect()
        })
        .collect();
    // Per station, per (allowed candidate a, predecessor p): best cost,
    // where it came from (a, p at the predecessor), and the back span's
    // weight-span part at this station in each condition (`m` values).
    let mut value: Vec<Vec<f64>> = Vec::with_capacity(n);
    let mut back: Vec<Vec<(u32, u32)>> = Vec::with_capacity(n);
    let mut part_here: Vec<Vec<f64>> = Vec::with_capacity(n);
    let span_cost = |c: &SpanCheck| problem.span_cost + problem.wire_cost_per_m * c.wire_length;
    // The start: one state per allowed candidate.
    value.push(
        st[0]
            .allowed
            .iter()
            .map(|&(c, _)| problem.candidates[c].cost)
            .collect(),
    );
    back.push(vec![(NONE, NONE); st[0].allowed.len()]);
    part_here.push(vec![0.0; st[0].allowed.len() * m]);
    let mut states = 0u64;
    let mut parts: Vec<[f64; 2]> = Vec::with_capacity(m);
    let mut best_parts: Vec<f64> = vec![0.0; m];
    if let Some(pr) = progress {
        let total = (1..n)
            .map(|j| (st[j].allowed.len() * preds[j].len()) as u64)
            .sum();
        pr.done.store(0, Relaxed);
        pr.total.store(total, Relaxed);
    }
    for j in 1..n {
        let pj = preds[j].len();
        let width = st[j].allowed.len() * pj;
        let mut v = vec![f64::INFINITY; width];
        let mut b = vec![(NONE, NONE); width];
        let mut here = vec![0.0; width * m];
        for (a, &(cj, _)) in st[j].allowed.iter().enumerate() {
            let zj = st[j].z + problem.candidates[cj].height;
            for (p, &i) in preds[j].iter().enumerate() {
                run.step().map_err(SpotError::Stopped)?;
                states += 1;
                let length = st[j].s - st[i].s;
                let mut best = (f64::INFINITY, (NONE, NONE));
                for (ai, &(ci, limits)) in st[i].allowed.iter().enumerate() {
                    let zi = st[i].z + problem.candidates[ci].height;
                    let Some(span) = problem.span(
                        &params,
                        &ix,
                        st[i].s,
                        zi,
                        st[j].s,
                        zj,
                        Some(problem.clearance),
                        &mut parts,
                    ) else {
                        continue;
                    };
                    let add = span_cost(&span);
                    let mut improved = false;
                    if i == 0 {
                        let total = value[0][ai] + add;
                        if total < best.0
                            && problem
                                .fits(&params, ci, limits, st[i].angle, length / 2.0, |q| {
                                    parts[q][0]
                                })
                                .is_ok()
                        {
                            best = (total, (ai as u32, NONE));
                            improved = true;
                        }
                    } else {
                        let pi_n = preds[i].len();
                        for (pi, &h) in preds[i].iter().enumerate() {
                            let prev = value[i][ai * pi_n + pi];
                            if !prev.is_finite() || prev + add >= best.0 {
                                continue;
                            }
                            let wind = (st[i].s - st[h].s + length) / 2.0;
                            let from = &part_here[i][(ai * pi_n + pi) * m..][..m];
                            if problem
                                .fits(&params, ci, limits, st[i].angle, wind, |q| {
                                    from[q] + parts[q][0]
                                })
                                .is_ok()
                            {
                                best = (prev + add, (ai as u32, pi as u32));
                                improved = true;
                            }
                        }
                    }
                    if improved {
                        for (q, x) in best_parts.iter_mut().enumerate() {
                            *x = parts[q][1];
                        }
                    }
                }
                if best.0.is_finite() {
                    let k = a * pj + p;
                    v[k] = best.0 + problem.candidates[cj].cost;
                    b[k] = best.1;
                    here[k * m..][..m].copy_from_slice(&best_parts);
                }
            }
        }
        value.push(v);
        back.push(b);
        part_here.push(here);
        if let Some(pr) = progress {
            pr.done.fetch_add(width as u64, Relaxed);
        }
    }
    // The end: its own spans checked.
    let last = n - 1;
    let pl = preds[last].len();
    let mut end = (f64::INFINITY, 0, 0);
    for (a, &(c, limits)) in st[last].allowed.iter().enumerate() {
        for (p, &i) in preds[last].iter().enumerate() {
            let k = a * pl + p;
            let total = value[last][k];
            let length = st[last].s - st[i].s;
            let from = &part_here[last][k * m..][..m];
            if total < end.0
                && problem
                    .fits(&params, c, limits, st[last].angle, length / 2.0, |q| {
                        from[q]
                    })
                    .is_ok()
            {
                end = (total, a, p);
            }
        }
    }
    if !end.0.is_finite() {
        return Err(SpotError::Infeasible(
            "every chain of spans breaks the clearance, the obstacles' clearances, the span limits, \
             the structures' allowable spans or their strings' swing (try a smaller step, longer \
             spans, taller extensions or more types)"
                .into(),
        ));
    }
    // Back from the end.
    let mut chain = vec![(last, end.1)];
    let (mut j, mut a, mut p) = (last, end.1, end.2 as u32);
    while j > 0 {
        let i = preds[j][p as usize];
        let (ai, pi) = back[j][a * preds[j].len() + p as usize];
        chain.push((i, ai as usize));
        (j, a, p) = (i, ai as usize, pi);
    }
    chain.reverse();
    let placement: Vec<(f64, usize)> = chain
        .iter()
        .map(|&(k, a)| (st[k].s, st[k].allowed[a].0))
        .collect();
    let checks: Vec<Checked> = placement
        .windows(2)
        .map(|w| {
            let (ci, cj) = (&problem.candidates[w[0].1], &problem.candidates[w[1].1]);
            let zi = problem.ground_at(w[0].0) + ci.height;
            let zj = problem.ground_at(w[1].0) + cj.height;
            let mut parts = Vec::new();
            let c = problem
                .span(&params, &ix, w[0].0, zi, w[1].0, zj, None, &mut parts)
                .expect("checked while solving");
            (w[1].0 - w[0].0, c, parts)
        })
        .collect();
    let angle = |s: f64| {
        st.iter()
            .find(|x| (x.s - s).abs() < 1e-9)
            .map_or(0.0, |x| x.angle)
    };
    let mut out = problem.assemble(&placement, &checks, angle, &params);
    out.stations = n;
    out.states = states;
    out.obstacle_requirements = (ix.kept, ix.implied);
    out.obstacle_reach = ix.reach;
    out.elapsed = run.elapsed();
    Ok(out)
}

#[cfg(test)]
mod tests;
