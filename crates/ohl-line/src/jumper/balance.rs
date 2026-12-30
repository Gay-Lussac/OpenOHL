// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the jumpers put on the structures, all of it (2026-12-27).
//!
//! The sections at a jumper's ends carry an **estimate** of it
//! ([`super::end_loads`]): the part of the jumper up to its first support.
//! What its supports take is then solved: a string that swings gives the
//! clamp less hold sideways than half the wind there, a slack one none, and
//! the rest goes through the jumper to its ends, where the estimate does not
//! have it. The same at one end alone where the other gets the jumper's own
//! pull (a tap, a pivoting post, a taut jumper). [`EndLoads::rests`] is that
//! rest: with it the structures take all outside forces on the jumper, its
//! objects and its supports, once.
//!
//! What **cannot give way** ([`crate::post::fixed_clamp`]: a point fixed to the
//! structure, a fixed post) and any point where no section ends gets the
//! jumper's own pull whatever the option (2026-12-29; before, the estimate: not
//! on the safe side for a jumper hardly longer than its ends are apart). Its
//! other end then gets it too: what it pulls at one end it pulls back at the
//! other.
//!
//! It is taken where the loads are summed, not in the sections' solve: a
//! clamp hanging from strings is placed with the estimate (Simplification;
//! exact: the jumper's own pull, [`crate::JumperLoads::Pull`]).

use std::borrow::Cow;
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::rc::Rc;

use nalgebra::Vector3;
use ohl_weather::WeatherCase;

use super::{JumperShape, OwnEstimate, place_fraction, solve_one_jumper};
use crate::solve::{SectionShape, p, v};
use crate::{InsulatorString, Jumper, JumperEnd, JumperLoads, Line, LineError};
use crate::{Point, SectionPoint, Structure, Tap, TapLoads};

type Solved = Rc<Result<JumperShape, LineError>>;

/// The jumpers of a line between its solved sections in one weather case, and
/// what they put on their ends: solved as they are asked for, those that hang
/// on each other or end at a pivoting post all together, each once.
pub struct EndLoads<'a> {
    line: &'a Line,
    library: &'a ohl_cables::Library,
    case: &'a WeatherCase,
    shapes: &'a [SectionShape],
    /// The same between the structures as drawn ([`Self::sections`]).
    drawn: OnceCell<Cow<'a, [SectionShape]>>,
    /// The jumpers not solved on their own.
    together: BTreeSet<usize>,
    all: OnceCell<Vec<Solved>>,
    one: RefCell<BTreeMap<usize, Solved>>,
    estimate: OnceCell<Vec<Option<OwnEstimate>>>,
    /// The section points (structure, set).
    sections_at: OnceCell<HashSet<(&'a str, u32)>>,
    /// Whether the sections have the pull of taut jumpers.
    taut: OnceCell<bool>,
}

/// A force of jumper `jumper` (its index) at a section point that neither
/// the sections' solve nor its supports have ([`EndLoads::rests`]), N, the
/// whole bundle's.
#[derive(Debug, Clone, PartialEq)]
pub struct EndRest {
    /// The jumper, by its index in the line's list.
    pub jumper: usize,
    /// Where.
    pub at: SectionPoint,
    /// The force.
    pub force: Point,
}

impl<'a> EndLoads<'a> {
    /// Of `line` in `case`, its sections solved there as `shapes`. Nothing
    /// is solved yet.
    pub fn of(
        line: &'a Line,
        library: &'a ohl_cables::Library,
        case: &'a WeatherCase,
        shapes: &'a [SectionShape],
    ) -> Self {
        let mut together = BTreeSet::new();
        if !line.jumpers.is_empty() {
            let mut hosts: BTreeSet<&str> = BTreeSet::new();
            for (k, j) in line.jumpers.iter().enumerate() {
                for t in j.taps() {
                    if let Tap::Jumper { jumper, .. } = t {
                        together.insert(k);
                        hosts.insert(jumper);
                    }
                }
            }
            let (pivots, _) = crate::post::jumper_pivots(line);
            for (k, j) in line.jumpers.iter().enumerate() {
                if hosts.contains(j.id.as_str())
                    || pivots.iter().any(|x| j.points().any(|q| *q == x.point))
                {
                    together.insert(k);
                }
            }
            // On a post that gives way: with its top (2026-12-28).
            for top in super::on_springs::groups(line).iter().flatten() {
                together.extend(&top.jumpers);
            }
        }
        Self {
            line,
            library,
            case,
            shapes,
            drawn: OnceCell::new(),
            together,
            all: OnceCell::new(),
            one: RefCell::default(),
            estimate: OnceCell::new(),
            sections_at: OnceCell::new(),
            taut: OnceCell::new(),
        }
    }

    /// The solved sections the jumpers are solved between: with the estimate
    /// the clamps back where the structures are drawn, as a jumper's end at a
    /// point no section holds is ([`crate::post::as_drawn`]).
    pub fn sections(&self) -> &[SectionShape] {
        self.drawn.get_or_init(|| {
            if self.line.solver.jumper_loads == JumperLoads::Pull || self.line.jumpers.is_empty() {
                return Cow::Borrowed(self.shapes);
            }
            crate::post::as_drawn(self.line, self.shapes)
        })
    }

    /// Jumper `k` is `solved` already between [`Self::sections`], as
    /// [`super::solve_jumpers`] solves it among all of them: not solved again.
    pub fn know(&self, k: usize, solved: Result<JumperShape, LineError>) {
        self.one.borrow_mut().insert(k, Rc::new(solved));
    }

    /// Every jumper solved, in the line's order.
    pub fn all(&self) -> &[Rc<Result<JumperShape, LineError>>] {
        self.all.get_or_init(|| {
            super::solve_jumpers(self.line, self.library, self.case, self.sections())
                .into_iter()
                .map(Rc::new)
                .collect()
        })
    }

    /// Jumper `k` solved.
    pub fn shape(&self, k: usize) -> Rc<Result<JumperShape, LineError>> {
        if let Some(s) = self.one.borrow().get(&k) {
            return s.clone();
        }
        if self.together.contains(&k) || self.all.get().is_some() {
            return self.all()[k].clone();
        }
        let jumper = &self.line.jumpers[k];
        let between = self.sections();
        let solved = solve_one_jumper(self.line, self.library, self.case, between, jumper);
        let solved = Rc::new(solved);
        self.one.borrow_mut().insert(k, solved.clone());
        solved
    }

    /// Jumper `k`'s own part of the estimate.
    fn estimate(&self, k: usize) -> Option<&OwnEstimate> {
        self.estimate
            .get_or_init(|| super::own_estimates(self.line, self.case, self.library))[k]
            .as_ref()
    }

    /// Whether `at` is a section's.
    fn is_section_point(&self, at: &SectionPoint) -> bool {
        let line = self.line;
        self.sections_at
            .get_or_init(|| {
                (line.sections.iter().flat_map(|s| &s.points))
                    .map(|q| (q.structure.as_str(), q.set))
                    .collect()
            })
            .contains(&(at.structure.as_str(), at.set))
    }

    /// Whether the sections have the pull of `shape`, a jumper's: it is taut,
    /// and they were solved with the pull of such ones
    /// ([`crate::solve::pulls_when_taut`]).
    fn pulled(&self, shape: &JumperShape) -> bool {
        let solved = || crate::solve::pulls_when_taut(self.line, self.shapes.iter());
        shape.taut && *self.taut.get_or_init(solved)
    }

    /// What end `end` of jumper `k` got: (the force, whether that is an
    /// estimate and stays one but for its share of the rest).
    fn given(&self, k: usize, shape: &JumperShape, end: usize) -> (Point, bool) {
        let jumper = &self.line.jumpers[k];
        let own = shape.end_forces[end];
        let estimate = |stays| (self.estimate(k).map_or(own, |e| e.ends[end]), stays);
        let pull = self.line.solver.jumper_loads == JumperLoads::Pull;
        match [&jumper.from, &jumper.to][end] {
            JumperEnd::Wire(at) if self.is_section_point(at) => {
                if pull || self.pulled(shape) {
                    (own, false)
                } else {
                    estimate(!crate::post::fixed_clamp(self.line, at))
                }
            }
            // Where no section ends its own pull is taken as it is.
            JumperEnd::Wire(_) => (own, false),
            JumperEnd::Tap { tap: Tap::Span(_) } => {
                if self.line.solver.taps == TapLoads::Loop || self.pulled(shape) {
                    (own, false)
                } else {
                    estimate(true)
                }
            }
            // The jumper it hangs on is solved with the estimate
            // ([`super::solve_jumpers`]).
            JumperEnd::Tap { .. } => estimate(true),
        }
    }

    /// What of the jumpers' loads neither the sections nor the supports have
    /// (see [`EndRest`]). With an end that has the jumper's own pull, or cannot
    /// give way: at each end its own force in place of the estimate. Else at
    /// each its share of what is missing, as the solved jumper shares it (the
    /// upright part, and the level part along its own direction). Where helping
    /// strings hang from a section's clamp, there. A tap's share goes to the two
    /// structures of its span by its place, to the ends of the jumper it hangs
    /// on by its place. What the estimate has too much is taken off: the sum
    /// is the outside forces'. None for a jumper without supports whose ends
    /// both keep the estimate: it holds all of it; none for one that does not
    /// solve.
    ///
    /// Expected cost: the solve of the jumpers with supports, taps, a pivoting
    /// post or an end at what cannot give way (those not solved before);
    /// nothing without one.
    pub fn rests(&self) -> Vec<EndRest> {
        self.rests_of(&|_| true)
    }

    /// [`Self::rests`] of the jumpers `on` holds for (their indices), with one
    /// every jumper that hangs on it.
    pub fn rests_of(&self, on: &dyn Fn(usize) -> bool) -> Vec<EndRest> {
        let mut out = Vec::new();
        let mut passed: BTreeMap<(String, String), Vector3<f64>> = BTreeMap::new();
        for k in super::end_loads_order(self.line)
            .into_iter()
            .filter(|k| on(*k))
        {
            let jumper = &self.line.jumpers[k];
            let mut ends = self.own_rest(k, &mut out);
            // Of the jumpers hanging on it.
            if !passed.is_empty() {
                let (length, horizontal) = self.lengths(k);
                for q in &jumper.points {
                    let Some(f) = passed.remove(&(jumper.id.clone(), q.label.clone())) else {
                        continue;
                    };
                    let at = place_fraction(&q.at, length, horizontal);
                    ends[0] += f * (1.0 - at);
                    ends[1] += f * at;
                }
            }
            for (end, f) in [&jumper.from, &jumper.to].into_iter().zip(ends) {
                if f == Vector3::zeros() {
                    continue;
                }
                let mut on = |at: SectionPoint, force: Vector3<f64>| {
                    let force = p(force);
                    out.push(EndRest {
                        jumper: k,
                        at,
                        force,
                    });
                };
                match end {
                    JumperEnd::Wire(at) => on(at.clone(), f),
                    JumperEnd::Tap { tap: Tap::Span(r) } => {
                        for (at, share) in self.beside(r) {
                            on(at, f * share);
                        }
                    }
                    JumperEnd::Tap {
                        tap: Tap::Jumper { jumper, point },
                    } => {
                        *passed.entry((jumper.clone(), point.clone())).or_default() += f;
                    }
                }
            }
        }
        out
    }

    /// Jumper `k`'s length and its ends' level distance, m.
    fn lengths(&self, k: usize) -> (f64, f64) {
        match &*self.shape(k) {
            Ok(s) => {
                let ends = s.points.first().zip(s.points.last());
                let level = ends.map_or(0.0, |(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]));
                (s.unstressed_length, level)
            }
            Err(_) => (0.0, 0.0),
        }
    }

    /// The section points beside span point `r` with their shares of a load
    /// there, by its place between them.
    fn beside(&self, r: &crate::SpanPointRef) -> Vec<(SectionPoint, f64)> {
        let place = || {
            let section = self.line.sections.iter().find(|s| s.id == r.section)?;
            let span = section
                .span_points
                .iter()
                .find(|q| q.label == r.point)?
                .span;
            let (a, b) = (section.points.get(span)?, section.points.get(span + 1)?);
            let shape = self.shapes.iter().find(|s| s.section == r.section)?;
            let at = shape.span_points.iter().find(|q| q.0 == r.point)?.1;
            let (from, to) = (shape.clamps.get(span)?, shape.clamps.get(span + 1)?);
            let far = |q: &Point| (at[0] - q[0]).hypot(at[1] - q[1]);
            let (x, y) = (far(from), far(to));
            let f = if x + y > 0.0 { x / (x + y) } else { 0.5 };
            Some(vec![(a.clone(), 1.0 - f), (b.clone(), f)])
        };
        place().unwrap_or_default()
    }

    /// The wind factor on what hangs from a section's clamp at `at`, as its
    /// solve takes it: the larger of the two spans'.
    fn wind_factor_at(&self, at: &SectionPoint) -> f64 {
        let on = (self.line.sections.iter())
            .find_map(|s| Some((s, s.points.iter().position(|q| q == at)?)));
        let Some((section, k)) = on else {
            return 1.0;
        };
        let spans = [
            k.checked_sub(1),
            (k + 1 < section.points.len()).then_some(k),
        ];
        (spans.into_iter().flatten())
            .map(|i| section.solve_wind_factor(i))
            .reduce(f64::max)
            .unwrap_or(1.0)
    }

    /// The rest of jumper `k` at its ends; that at sections' clamps its
    /// helping strings hang from, to `out`.
    fn own_rest(&self, k: usize, out: &mut Vec<EndRest>) -> [Vector3<f64>; 2] {
        let none = [Vector3::zeros(); 2];
        let jumper = &self.line.jumpers[k];
        let held = !jumper.supports().is_empty() || jumper.support().is_some();
        let own = || {
            self.line.solver.jumper_loads == JumperLoads::Estimate
                && (jumper.points())
                    .any(|at| !self.is_section_point(at) || crate::post::fixed_clamp(self.line, at))
        };
        if !(held || jumper.on_tap() || self.together.contains(&k) || own()) {
            return none;
        }
        let shape = self.shape(k);
        let Ok(shape) = &*shape else {
            return none;
        };
        if held {
            self.chained_rest(k, shape, out);
        }
        let given = [0, 1].map(|end| self.given(k, shape, end));
        let own = shape.end_forces.map(v);
        let rests = [0, 1].map(|end| own[end] - v(given[end].0));
        if !given.iter().all(|g| g.1) {
            return rests;
        }
        if !held {
            return none;
        }
        let rest = rests[0] + rests[1];
        // Shared as the solved jumper's ends share it.
        let share = |along: Vector3<f64>| {
            let [a, b] = own.map(|f| f.dot(&along).abs());
            if a + b > 0.0 { a / (a + b) } else { 0.5 }
        };
        let level = Vector3::new(rest.x, rest.y, 0.0);
        let upright = Vector3::new(0.0, 0.0, rest.z);
        let mut ends = none;
        for part in [level, upright] {
            if let Some(along) = part.try_normalize(0.0) {
                let from = part * share(along);
                ends[0] += from;
                ends[1] += part - from;
            }
        }
        ends
    }

    /// What jumper `k`'s helping strings that hang from sections' clamps pull
    /// there beyond what the sections have, to `out`. The section has such a
    /// string and its clamp with their own weight and wind besides, as hanging
    /// free below it: taken off, once is enough.
    fn chained_rest(&self, k: usize, shape: &JumperShape, out: &mut Vec<EndRest>) {
        let line = self.line;
        let jumper = &line.jumpers[k];
        let pulls = super::chained_pulls(line, shape);
        if pulls.is_empty() {
            return;
        }
        let mut rests: BTreeMap<SectionPoint, Vector3<f64>> = BTreeMap::new();
        for support in &shape.supports {
            let Some(structure) = line.structure(&support.structure) else {
                continue;
            };
            for x in &support.strings {
                let Some(string) = structure.string(&x.label) else {
                    continue;
                };
                let Some(at) = crate::chained_top(line, structure, string) else {
                    continue;
                };
                let half = wind_at_top(line, jumper, structure, string, x.top, self.case);
                let half = v(half);
                let factor = line.jumper_wind_factor(jumper);
                let free = if factor > 0.0 {
                    half * (2.0 * self.wind_factor_at(&at) / factor)
                } else {
                    Vector3::zeros()
                };
                let clamp = structure.wire(&support.wire).map_or(0.0, |w| w.weight);
                let weight = string.weight + clamp / support.strings.len() as f64;
                *rests.entry(at).or_default() += half - free + Vector3::new(0.0, 0.0, weight);
            }
        }
        if line.solver.jumper_loads != JumperLoads::Pull {
            for (at, f) in pulls {
                *rests.entry(at).or_default() += v(f);
            }
            for (at, f) in self.estimate(k).map_or(&[][..], |e| &e.chained) {
                *rests.entry(at.clone()).or_default() -= v(*f);
            }
        }
        out.extend(rests.into_iter().map(|(at, f)| EndRest {
            jumper: k,
            at,
            force: p(f),
        }));
    }
}

/// Half the wind in `case` on `string` of `structure`, which jumper `jumper`
/// passes through, at its top (`top`), N; its other half is on the clamp, in
/// the jumper's solve. Across the line from the case's side at the jumper
/// (roadmap O35: the alignment of the sections it joins; without an alignment
/// across the structure's ahead axis, as the other half), at an angle the full
/// pressure along where it blows; times the jumper's wind factor.
pub fn wind_at_top(
    line: &Line,
    jumper: &Jumper,
    structure: &Structure,
    string: &InsulatorString,
    top: Point,
    case: &WeatherCase,
) -> Point {
    let at = [top[0], top[1]];
    // The local wind at its structures (roadmap O15).
    let local = line.jumper_wind_factor(jumper);
    if let Some([x, y]) = case
        .oblique()
        .and_then(|_| line.bisected_direction_at(at))
        .and_then(|a| case.towards_at(a))
    {
        // At an angle: the full pressure along where it blows.
        let q = 0.5 * case.wind_pressure.si() * local * string.wind_area;
        return [x * q, y * q, 0.0];
    }
    let a = line
        .jumper_direction(jumper, at)
        .unwrap_or_else(|| crate::post::ahead_of(structure));
    let push = 0.5 * case.wind_pressure.si() * local * string.wind_area * case.wind_from.to_left();
    [-(a[1] * push), a[0] * push, 0.0]
}
