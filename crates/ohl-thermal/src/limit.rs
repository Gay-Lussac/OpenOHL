// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Maximum operating temperature from clearance: per section, the highest
//! conductor temperature at which its wires still meet every ground and
//! point (LiDAR) rule of the clearance rules.
//!
//! Each section is solved alone ([`ohl_line::solve::solve_one`]) in a base
//! weather case (still air, or a case of the user's: ice, wind), by its own
//! calculation (before or after creep: [`line_notes`]), with only its
//! temperature changed, and checked with
//! [`ohl_clearance::check_case`]:
//!
//! 1. at the lowest temperature of the range (fails: the section is below
//!    the range);
//! 2. upwards in steps of `scan_step` °C until a check fails (none fails:
//!    above the range);
//! 3. bisection between the last temperature that passed and the first
//!    that failed, until they are `tolerance` °C apart. The limit is the
//!    temperature that passed (on the safe side).
//!
//! Clearance falls with temperature as the sag grows; the scan finds the
//! first failure on its grid even where it does not (e.g. a structure
//! swinging), so a temperature range that passes between two failures
//! narrower than the step can be missed.
//!
//! Cost: with the defaults (0–150 °C, 10 °C steps, 0.5 °C) at most
//! 1 + 15 + 5 = 21 solutions and checks per section — milliseconds for
//! a short section, about a second for a long section with LiDAR points.
//! Exit clauses: the caller's budget counts every solution
//! ([`default_budget`]).
//!
//! What was not checked is said with the limit ([`SectionLimit::not_checked`],
//! 2026-12-24): the rules for other weather cases than the base case, and
//! the spans without ground under them. A section of which nothing was
//! checked has no limit ([`Limit::NotChecked`]).
//!
//! A section on routes of different parameters (or library sets) is searched
//! under each of them ([`crate::sections::rated_as`], 2027-01-01) and the
//! lowest limit kept, with the parameters it is under. Under parameters of
//! which it has none, it has none.
//!
//! Wire-to-wire rules (same line, other lines, case pairs) are not
//! checked: heating every section alike hardly changes their distances.

use std::collections::{BTreeSet, HashMap};
use std::time::Duration;

use ohl_cables::Library;
use ohl_clearance::not_checked::{NotChecked, Why};
use ohl_clearance::{CaseTargets, Outcome, Rule, Target};
use ohl_core::budget::{Budget, Run};
use ohl_core::units::Temperature;
use ohl_line::Line;
use ohl_terrain::Terrain;
use ohl_terrain::scan::Gaps;
use ohl_weather::WeatherCase;

use crate::sections::{RatedAs, rated_as, readings};

/// Temperature range and resolution of the search.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimitOptions {
    /// Lowest temperature tried, °C.
    pub min_temperature: f64,
    /// Highest temperature tried, °C.
    pub max_temperature: f64,
    /// Step of the upward scan, °C.
    pub scan_step: f64,
    /// Bisection stops when the bracket is this narrow, °C.
    pub tolerance: f64,
}

impl Default for LimitOptions {
    fn default() -> Self {
        Self {
            min_temperature: 0.0,
            max_temperature: 150.0,
            scan_step: 10.0,
            tolerance: 0.5,
        }
    }
}

impl LimitOptions {
    /// Checks the values.
    pub fn validate(&self) -> Result<(), String> {
        if !(self.max_temperature > self.min_temperature
            && self.scan_step > 0.0
            && self.tolerance > 0.0
            && self.max_temperature.is_finite()
            && self.min_temperature.is_finite())
        {
            return Err(
                "temperature range: the maximum must exceed the minimum; step and tolerance > 0"
                    .into(),
            );
        }
        Ok(())
    }

    /// The sections of `line` (of `only` when given) at the lowest and the
    /// highest temperature tried: the wires hang and swing the farthest at
    /// one of them ([`wires_at`]).
    pub fn ends(&self, line: &Line, only: Option<&BTreeSet<String>>) -> Vec<(String, f64)> {
        let sections = (line.sections.iter()).filter(|s| only.is_none_or(|on| on.contains(&s.id)));
        sections
            .flat_map(|s| [self.min_temperature, self.max_temperature].map(|t| (s.id.clone(), t)))
            .collect()
    }

    /// The most solutions one section can take.
    pub fn solves_per_section(&self) -> u64 {
        let scan = ((self.max_temperature - self.min_temperature) / self.scan_step).ceil();
        let bisect = (self.scan_step / self.tolerance).log2().ceil().max(0.0);
        2 + scan as u64 + bisect as u64
    }
}

/// What a clearance limit on `line` leaves out: the thermal calculation's
/// notes ([`crate::sections::not_safe_notes`]) and those of the wires' solve
/// ([`ohl_clearance::solve_notes::of`]: the limit is the lowest wire's), the
/// jumpers' clamps of `sections` alone when given.
pub fn line_notes(
    line: &Line,
    library: &ohl_cables::Library,
    sections: Option<&BTreeSet<String>>,
) -> Vec<String> {
    let mut notes = crate::sections::not_safe_notes(line, library);
    ohl_clearance::solve_notes::add(
        &mut notes,
        ohl_clearance::solve_notes::of(
            line,
            Some(library),
            [],
            ohl_clearance::solve_notes::Check {
                sections,
                finds: ohl_clearance::solve_notes::Computed::TemperatureLimit,
                every_set: true,
                ..ohl_clearance::solve_notes::Check::below(&[None])
            },
        ),
    );
    let checked = (line.sections.iter().map(|s| s.id.as_str()))
        .filter(|id| sections.is_none_or(|on| on.contains(*id)))
        .collect();
    notes.extend(ohl_clearance::parameter_sets::joined_note(
        line,
        checked,
        false,
        "let a wire hang lower",
    ));
    if !line.jumpers.is_empty() {
        notes.push(NO_JUMPERS.to_owned());
    }
    notes
}

/// Said where the line has jumpers.
const NO_JUMPERS: &str = "NOT ON THE SAFE SIDE: the jumpers are not checked at the temperatures \
     tried, only the wires of the spans: a jumper that hangs lower than its spans can come too \
     near the ground first. Safe: the clearance check with the limit's temperature as a weather \
     case";

/// Exit clauses for `sections` sections ([`crate::sections::ratings`]: once
/// per way one is rated): every solution of the search
/// (plus slack), and 30 minutes.
pub fn default_budget(options: &LimitOptions, sections: usize) -> Budget {
    Budget::new()
        .max_iterations(options.solves_per_section() * sections as u64 + 10)
        .time_limit(Duration::from_secs(1800))
}

/// What a section's search found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Limit {
    /// The highest temperature found that meets every clearance, °C.
    At(f64),
    /// Even the lowest temperature of the range fails.
    BelowRange,
    /// The highest temperature of the range passes.
    AboveRange,
    /// Nothing of the section was checked (no ground under it): no limit
    /// is known.
    NotChecked,
}

/// The clearance that fails just above the limit.
#[derive(Debug, Clone, PartialEq)]
pub struct Governing {
    /// Rule name.
    pub rule: String,
    /// Span of the section (0 = first).
    pub span: usize,
    /// `vertical` or `radial`.
    pub measure: &'static str,
    /// Clearance found, m.
    pub clearance: f64,
    /// Clearance required, m.
    pub required: f64,
    /// Temperature it was found at, °C.
    pub temperature: f64,
    /// Where on the wire.
    pub at: [f64; 3],
    /// Where on the target (the ground, a point).
    pub target: [f64; 3],
}

impl Governing {
    /// Clearance found minus clearance required, m (negative: fails).
    pub fn margin(&self) -> f64 {
        self.clearance - self.required
    }

    /// Whether the clearance is met.
    pub fn met(&self) -> bool {
        self.clearance >= self.required
    }
}

/// The limit of one section.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionLimit {
    /// Section id.
    pub section: String,
    /// Its cable: rated in several ways, the lowest limit's.
    pub cable: String,
    /// The parameters that is under, in words ([`RatedAs::under`]).
    pub under: Option<String>,
    /// Every way it was searched ([`rated_as`]), the one it is drawn with
    /// first. The ampacity at the limit is the least of theirs at that one
    /// temperature ([`crate::sections::conductors_of`]): in no way is it
    /// allowed more than at that way's own, higher limit.
    pub wires: Vec<RatedAs>,
    /// The limit, or why there is none.
    pub result: Result<Limit, String>,
    /// The failing clearance (none above the range).
    pub governing: Option<Governing>,
    /// Solutions used.
    pub solves: u32,
    /// What the limit leaves out, not on the safe side (2026-11-08): the
    /// wire-to-wire rules applying to the base case; with a radial rule,
    /// a failure between two steps of the scan.
    pub notes: Vec<String>,
    /// What was not checked: the limit can be lower there.
    pub not_checked: NotChecked,
}

/// What the wires are checked against.
pub struct Targets<'a> {
    /// The ground surface (of the ground rules naming none).
    pub ground: Option<&'a Terrain>,
    /// The terrain surfaces the ground rules name ([`Rule::surface`]),
    /// by name (as [`CaseTargets::surfaces`]).
    pub surfaces: &'a [(String, &'a Terrain)],
    /// Classes of each point rule, by rule index (as
    /// [`CaseTargets::point_classes`]).
    pub point_classes: &'a [Vec<u8>],
    /// Feeds the points of the classes asked for (none: no points).
    #[allow(clippy::type_complexity)]
    pub points:
        Option<&'a mut dyn FnMut(&[u8], &mut dyn FnMut(f64, f64, f64, u8)) -> Result<(), String>>,
    /// Hears the section searched next before its points and its ground are
    /// asked for: who does not hold all of them can have those along it at
    /// hand (none: not told). An error ends the search.
    #[allow(clippy::type_complexity)]
    pub at_section: Option<&'a mut dyn FnMut(&str) -> Result<AtHand, String>>,
    /// The place of each section in the order they are searched in, for who
    /// has only a part of the ground at hand (none: the line's). What is found
    /// is given in the line's order all the same.
    #[allow(clippy::type_complexity)]
    pub order: Option<&'a dyn Fn(&str) -> usize>,
    /// Where the point cloud has no points along the line (none: not
    /// known, nothing said).
    pub gaps: Option<&'a Gaps>,
}

/// What is at hand for the section searched next ([`Targets::at_section`]).
#[derive(Debug, Clone, Default)]
pub struct AtHand {
    /// The ground with all its parts near the section (none:
    /// [`Targets::ground`]).
    pub ground: Option<Terrain>,
    /// Why not all the ground near it could be had: no limit is given for the
    /// section, nor a clearance.
    pub not_had: Option<String>,
}

impl Targets<'_> {
    /// What is at hand for section `id`, searched next.
    fn searched(&mut self, id: &str) -> Result<AtHand, String> {
        match &mut self.at_section {
            Some(hear) => hear(id),
            None => Ok(AtHand::default()),
        }
    }

    /// `of`, each with its section's id, in the order they are searched in.
    fn in_order<T>(&self, mut of: Vec<(&str, T)>) -> Vec<T> {
        if let Some(place) = self.order {
            of.sort_by_key(|(id, _)| place(id));
        }
        of.into_iter().map(|(_, t)| t).collect()
    }
}

/// What a section says for which not all the ground could be had.
fn not_had(why: &str) -> String {
    format!(
        "{}: the ground near it could not all be made from the LiDAR points ({why}); its wires \
         can be nearer to the ground than required at any temperature: run the search again with \
         the point cloud at hand; if it says so again, give a survey or a terrain surface",
        ohl_clearance::not_checked::MARK
    )
}

/// The rules checked (ground and points, applying to `case`), with their
/// point classes.
fn chosen_rules(rules: &[Rule], classes: &[Vec<u8>], case: &str) -> (Vec<Rule>, Vec<Vec<u8>>) {
    rules
        .iter()
        .enumerate()
        .filter(|(_, r)| {
            ohl_clearance::applies(r, case)
                && r.case_pairs.is_empty()
                && matches!(r.target, Target::Ground | Target::Points { .. })
        })
        .map(|(k, r)| (r.clone(), classes.get(k).cloned().unwrap_or_default()))
        .unzip()
}

struct Search<'s, 'a> {
    line: &'s Line,
    library: &'s Library,
    base: &'s WeatherCase,
    rules: Vec<Rule>,
    classes: Vec<Vec<u8>>,
    voltages: Vec<Option<ohl_line::electrical::Potential>>,
    targets: &'s mut Targets<'a>,
    /// What is at hand for the section searched.
    at_hand: AtHand,
    checked_any: bool,
    /// The notes of every section ([`SectionLimit::notes`]).
    notes: Vec<String>,
    /// The rules for other weather cases than the base case.
    other_cases: NotChecked,
    /// What was not checked of the section searched, and whether nothing
    /// of it was: looked at when it is solved first (none: not yet) — in
    /// a base case with wind, whose wires swing as they heat, at every
    /// temperature.
    looked: Option<(NotChecked, bool)>,
}

/// Whether no part of the wires was checked though a rule asks for it: in
/// `checks` every wire of every ground rule without ground under it (the
/// spans of `not_checked`), and no rule to points.
fn nothing_checked(
    rules: &[Rule],
    checks: &[ohl_clearance::RuleCheck],
    not_checked: &NotChecked,
) -> bool {
    let mut asked = false;
    for c in checks {
        let rule = &rules[c.rule];
        let wires = || c.wires.iter().filter(|w| w.points.len() > 1);
        if wires().next().is_none() {
            continue;
        }
        match &c.outcome {
            Outcome::Skipped(_) => {}
            _ if rule.target != Target::Ground => return false,
            _ => {
                let spans = not_checked
                    .entries()
                    .iter()
                    .filter(|e| e.rule == rule.name)
                    .flat_map(|e| &e.spans);
                let without = |w: &ohl_clearance::Wire| {
                    spans
                        .clone()
                        .any(|s| s.section == w.section && s.span == w.span && s.share > 0.999)
                };
                if !wires().all(without) {
                    return false;
                }
            }
        }
        asked = true;
    }
    asked
}

impl Search<'_, '_> {
    /// Checks `section` at `t` °C: `None` when every clearance is met,
    /// else the worst shortfall.
    fn check(
        &mut self,
        section: &ohl_line::Section,
        t: f64,
        run: &mut Run,
        solves: &mut u32,
    ) -> Result<Option<Governing>, String> {
        Ok(self.least(section, t, run, solves)?.filter(|g| !g.met()))
    }

    /// Solves `section` at `t` °C and checks it: the clearance with the
    /// least margin over its requirement (met or not; `None`: nothing of
    /// this section was checked).
    fn least(
        &mut self,
        section: &ohl_line::Section,
        t: f64,
        run: &mut Run,
        solves: &mut u32,
    ) -> Result<Option<Governing>, String> {
        if let Some(why) = &self.at_hand.not_had {
            return Err(not_had(why));
        }
        run.step().map_err(|e| e.to_string())?;
        *solves += 1;
        let mut case = self.base.clone();
        case.temperature = Temperature::from_celsius(t);
        let shape = ohl_line::solve::solve_one(self.line, section, self.library, &case);
        let shape =
            ohl_clearance::implausible::real_alone(self.line, section, self.library, &case, shape)?;
        let wires = ohl_clearance::wires_of(self.line, &[shape], &[]);
        let points = self.targets.points.as_mut().map(|f| &mut **f as _);
        let ground = self.at_hand.ground.as_ref().or(self.targets.ground);
        let checks = ohl_clearance::check_case(
            &self.rules,
            &case.name,
            &wires,
            CaseTargets {
                voltages: &self.voltages,
                other_voltages: &[],
                ground,
                surfaces: self.targets.surfaces,
                point_classes: &self.classes,
                points,
                other_wires: &[],
                min_reach: 0.0,
            },
        )?;
        if self.looked.is_none() || self.base.wind_pressure.si() > 0.0 {
            // Exit clause: the wires of one section over the ground, a
            // moment.
            let not = ohl_clearance::case::not_checked(
                &self.rules,
                &checks,
                &|_| true,
                ground,
                self.targets.surfaces,
                self.targets.gaps,
                &Budget::new(),
            )?;
            let nothing = nothing_checked(&self.rules, &checks, &not);
            match &mut self.looked {
                Some((all, none)) => {
                    all.merge(not);
                    *none &= nothing;
                }
                None => self.looked = Some((not, nothing)),
            }
        }
        let mut worst: Option<Governing> = None;
        for c in &checks {
            let Outcome::Wires(results) = &c.outcome else {
                continue;
            };
            self.checked_any = true;
            for (w, r) in results.iter().enumerate() {
                for (measure, hit, required, _) in r.measures() {
                    let (Some(h), Some(req)) = (hit, required) else {
                        continue;
                    };
                    let margin = h.distance - req;
                    if worst.as_ref().is_none_or(|g| margin < g.margin()) {
                        worst = Some(Governing {
                            rule: self.rules[c.rule].name.clone(),
                            span: c.wires[w].span,
                            measure,
                            clearance: h.distance,
                            required: req,
                            temperature: t,
                            at: h.wire,
                            target: h.target,
                        });
                    }
                }
            }
        }
        Ok(worst)
    }

    /// Has what is needed of section `id`, searched next, at hand.
    fn turn_to(&mut self, id: &str) -> Result<(), String> {
        // (What was at hand let go before more is made.)
        self.at_hand = AtHand::default();
        self.at_hand = self.targets.searched(id)?;
        Ok(())
    }

    fn section(
        &mut self,
        section: &ohl_line::Section,
        way: &RatedAs,
        o: &LimitOptions,
        run: &mut Run,
    ) -> SectionLimit {
        let mut solves = 0;
        let mut governing = None;
        self.looked = None;
        let result = (|| -> Result<Limit, String> {
            if let Some(g) = self.check(section, o.min_temperature, run, &mut solves)? {
                governing = Some(g);
                return Ok(Limit::BelowRange);
            }
            if self.looked.as_ref().is_some_and(|l| l.1) {
                return Ok(Limit::NotChecked);
            }
            let mut lo = o.min_temperature;
            let mut hi = None;
            while lo < o.max_temperature {
                let t = (lo + o.scan_step).min(o.max_temperature);
                match self.check(section, t, run, &mut solves)? {
                    Some(g) => {
                        governing = Some(g);
                        hi = Some(t);
                        break;
                    }
                    None => lo = t,
                }
            }
            let Some(mut hi) = hi else {
                return Ok(Limit::AboveRange);
            };
            while hi - lo > o.tolerance {
                let mid = 0.5 * (lo + hi);
                match self.check(section, mid, run, &mut solves)? {
                    Some(g) => {
                        governing = Some(g);
                        hi = mid;
                    }
                    None => lo = mid,
                }
            }
            Ok(Limit::At(lo))
        })();
        let mut notes = self.notes.clone();
        if matches!(result, Ok(Limit::At(_) | Limit::AboveRange))
            && self.rules.iter().any(|r| r.radial.is_some())
        {
            notes.push(format!(
                "NOT ON THE SAFE SIDE: a radial clearance failing only between two steps of the \
                 scan ({} °C: a span lowering past an object beside it) is not found — a \
                 smaller scan step finds narrower ones",
                o.scan_step
            ));
        }
        SectionLimit {
            section: section.id.clone(),
            cable: way.wire.clone(),
            under: way.under.clone(),
            wires: vec![way.clone()],
            result: result.map_err(|e| way.said(e)),
            governing,
            solves,
            notes,
            not_checked: self.left_out(),
        }
    }

    /// What was not checked of the section searched last.
    fn left_out(&mut self) -> NotChecked {
        let mut out = self.other_cases.clone();
        out.merge(self.looked.take().map(|l| l.0).unwrap_or_default());
        out
    }
}

/// The clearance-limited temperature of every section of `line`: solved in
/// weather case `base` at other temperatures, checked by the ground and
/// point `rules` that apply to `base`. `progress` hears (sections done,
/// sections). Fails when no such rule applies, a ground rule names a
/// surface `targets` does not hold, or none could be checked (no ground,
/// no points); a section that cannot be solved, or the budget
/// running out, gives that section (and those after it) an error.
#[allow(clippy::too_many_arguments)]
pub fn clearance_limits(
    line: &Line,
    library: &Library,
    base: &WeatherCase,
    rules: &[Rule],
    targets: &mut Targets,
    options: &LimitOptions,
    budget: &Budget,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<Vec<SectionLimit>, String> {
    clearance_limits_of(
        line, library, base, rules, targets, options, None, budget, progress,
    )
}

/// [`clearance_limits`] of the sections in `only` (`None`: every one;
/// the Thermal rating window's scope, 2026-10-31): each section is
/// searched on its own, so the others are only skipped.
#[allow(clippy::too_many_arguments)]
pub fn clearance_limits_of(
    line: &Line,
    library: &Library,
    base: &WeatherCase,
    rules: &[Rule],
    targets: &mut Targets,
    options: &LimitOptions,
    only: Option<&std::collections::BTreeSet<String>>,
    budget: &Budget,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<Vec<SectionLimit>, String> {
    options.validate()?;
    let mut run = budget.start();
    let n = crate::sections::ratings(line, only);
    let mut done = 0;
    // (With its place: the reading and the section's there.)
    let mut out: Vec<([usize; 2], SectionLimit)> = Vec::with_capacity(n);
    let ways = ways_of(line);
    let mut place: HashMap<String, usize> = HashMap::new();
    // Each section in each way it is rated, the lowest limit kept.
    for (r, reading) in readings(line, only).iter().enumerate() {
        let read = &*reading.line;
        let mut search = Search::new(read, library, base, rules, targets)?;
        // (The line's lookups made once, not once per solve.)
        ohl_line::lookups::indexed(read, Some(library), || {
            let of = |s: &&ohl_line::Section| {
                only.is_none_or(|o| o.contains(&s.id)) && reading.takes(&s.id)
            };
            let those = (read.sections.iter().enumerate())
                .filter(|(_, s)| of(s))
                .map(|(k, s)| (s.id.as_str(), (k, s)))
                .collect();
            for (k, section) in search.targets.in_order(those) {
                let Some(way) = ways.get(&section.id).and_then(|w| reading.way(w)) else {
                    continue;
                };
                progress(done, n);
                done += 1;
                search.turn_to(&section.id)?;
                let limit = search.section(section, way, options, &mut run);
                if !search.checked_any && limit.result.is_ok() {
                    return Err(NOTHING_CHECKED.to_owned());
                }
                match place.get(&limit.section) {
                    Some(&n) if reading.set.is_some() => out[n].1.or_lower(limit),
                    _ => {
                        place.insert(limit.section.clone(), out.len());
                        out.push(([r, k], limit));
                    }
                }
            }
            Ok(())
        })?;
    }
    progress(n, n);
    out.sort_by_key(|(at, _)| *at);
    Ok(out.into_iter().map(|(_, limit)| limit).collect())
}

/// The ways each section of `line` is rated ([`rated_as`]), by its id.
fn ways_of(line: &Line) -> HashMap<String, Vec<RatedAs>> {
    let ids = line.sections.iter().map(|s| s.id.clone());
    ids.zip(rated_as(line)).collect()
}

/// What of two ways a section is rated holds for it, the worse first: none
/// known, below the range, a temperature, above the range.
fn worse(a: &Result<Limit, String>, b: &Result<Limit, String>) -> std::cmp::Ordering {
    let key = |r: &Result<Limit, String>| match r {
        Err(_) => (0, 0.0),
        Ok(Limit::NotChecked) => (1, 0.0),
        Ok(Limit::BelowRange) => (2, 0.0),
        Ok(Limit::At(t)) => (3, *t),
        Ok(Limit::AboveRange) => (4, 0.0),
    };
    let ((a, t), (b, u)) = (key(a), key(b));
    a.cmp(&b).then(t.total_cmp(&u))
}

impl SectionLimit {
    /// Why there is no limit, or that it can be lower, in words: the column
    /// `reason` of `ohl thermal clearance-limit` and of OHL-Design's file
    /// (2027-01-01). Empty: all of it was checked.
    pub fn reason(&self) -> &str {
        match &self.result {
            Err(e) => e,
            Ok(Limit::NotChecked) => "nothing of it checked",
            Ok(_) if self.not_checked.can_lower() => "not all checked: it can be lower",
            Ok(_) => "",
        }
    }

    /// This, or `other`, the same section rated in another way: the lower
    /// limit, none where one of them has none; what either left out.
    fn or_lower(&mut self, other: SectionLimit) {
        if worse(&other.result, &self.result).is_lt() {
            self.result = other.result;
            self.governing = other.governing;
            self.cable = other.cable;
            self.under = other.under;
        }
        self.wires.extend(other.wires);
        self.solves += other.solves;
        for n in other.notes {
            if !self.notes.contains(&n) {
                self.notes.push(n);
            }
        }
        self.not_checked.merge(other.not_checked);
    }
}

/// Why a search or check found nothing to check.
const NOTHING_CHECKED: &str =
    "no clearance could be checked: the rules need a terrain surface or points";

/// The clearance check of one section at one conductor temperature
/// ([`clearance_at`]).
#[derive(Debug, Clone, PartialEq)]
pub struct SectionCheck {
    /// Section id.
    pub section: String,
    /// Its cable: rated in several ways, the one with the least margin.
    pub cable: String,
    /// The parameters that is under, in words ([`RatedAs::under`]).
    pub under: Option<String>,
    /// The conductor temperature it was solved at, °C (rated in several ways
    /// the hottest's, for each).
    pub temperature: f64,
    /// The clearance with the least margin over its requirement (met or
    /// not; `None`: no rule checked anything of this section), or why the
    /// section could not be solved or checked.
    pub result: Result<Option<Governing>, String>,
    /// What was not checked: a clearance can be missed there.
    pub not_checked: NotChecked,
    /// What else it leaves out (the caller's: points withheld).
    pub notes: Vec<String>,
}

impl SectionCheck {
    /// Whether every clearance is met (`None`: an error, or nothing
    /// checked).
    pub fn passes(&self) -> Option<bool> {
        match &self.result {
            Ok(Some(g)) => Some(g.met()),
            _ => None,
        }
    }
}

/// Exit clauses of [`clearance_at`] for `sections` sections
/// ([`crate::sections::ratings`]): one solution
/// each (plus slack), and 30 minutes.
pub fn check_budget(sections: usize) -> Budget {
    Budget::new()
        .max_iterations(sections as u64 + 10)
        .time_limit(Duration::from_secs(1800))
}

/// The wires of the sections at `temperatures` (section id, conductor
/// temperature °C) in weather case `base`, for how far beside the line its
/// rules look ([`ohl_clearance::reach::read_width`]): in every way a section is
/// rated ([`rated_as`]). A section that has no solution is left out: the check
/// says it.
///
/// Expected cost: a solve per section, way it is rated and temperature.
pub fn wires_at(
    line: &Line,
    library: &Library,
    base: &WeatherCase,
    temperatures: &[(String, f64)],
    budget: &Budget,
) -> Result<Vec<ohl_clearance::Wire>, String> {
    let only: BTreeSet<String> = temperatures.iter().map(|(id, _)| id.clone()).collect();
    let mut out = Vec::new();
    for reading in readings(line, Some(&only)) {
        let of = temperatures.iter().filter(|(id, _)| reading.takes(id));
        let of = of.map(|(id, t)| (id.as_str(), *t));
        out.extend(wires_read_at(&reading.line, library, base, of, budget)?);
    }
    Ok(out)
}

/// The wires of the sections of `limits` at the temperatures given, as
/// [`wires_at`], each in the one way its limit is of.
pub fn wires_of_limits(
    line: &Line,
    library: &Library,
    base: &WeatherCase,
    limits: &[(&SectionLimit, f64)],
    budget: &Budget,
) -> Result<Vec<ohl_clearance::Wire>, String> {
    let only: BTreeSet<String> = limits.iter().map(|(l, _)| l.section.clone()).collect();
    let mut out = Vec::new();
    for reading in readings(line, Some(&only)) {
        let of = limits.iter().filter(|(l, _)| {
            reading.takes(&l.section) && reading.way(&l.wires).is_some_and(|w| w.under == l.under)
        });
        let of = of.map(|(l, t)| (l.section.as_str(), *t));
        out.extend(wires_read_at(&reading.line, library, base, of, budget)?);
    }
    Ok(out)
}

/// The wires of the sections at `temperatures` on `line`, a reading of the
/// line ([`readings`]).
fn wires_read_at<'a>(
    line: &Line,
    library: &Library,
    base: &WeatherCase,
    temperatures: impl Iterator<Item = (&'a str, f64)>,
    budget: &Budget,
) -> Result<Vec<ohl_clearance::Wire>, String> {
    let sections: HashMap<&str, &ohl_line::Section> = (line.sections.iter().rev())
        .map(|s| (s.id.as_str(), s))
        .collect();
    let mut run = budget.start();
    let mut case = base.clone();
    let mut shapes = Vec::new();
    ohl_line::lookups::indexed(line, Some(library), || {
        for (id, t) in temperatures {
            run.step().map_err(|e| e.to_string())?;
            let Some(section) = sections.get(id).filter(|_| t.is_finite()) else {
                continue;
            };
            case.temperature = Temperature::from_celsius(t);
            let shape = ohl_line::solve::solve_one(line, section, library, &case);
            let real = ohl_clearance::implausible::real_alone(line, section, library, &case, shape);
            shapes.extend(real.ok());
        }
        Ok(ohl_clearance::wires_of(line, &shapes, &[]))
    })
}

/// The clearance check of each section of `temperatures` (section id,
/// conductor temperature °C; in the line's order of the sections) at that
/// temperature: solved once in weather case `base` with only its
/// temperature changed, checked by the ground and point `rules` that
/// apply to `base` — the very solve and check of the
/// [clearance-limit search](clearance_limits), at one temperature (the
/// one a current gives, [`crate::sections::section_temperatures`]). A
/// section on routes of different parameters or library sets is checked under
/// each ([`rated_as`]), all at that temperature (the hottest's: more sag than
/// under the others, **conservative**), and the least margin kept.
/// `progress` hears (sections done, sections). Fails as the search does.
#[allow(clippy::too_many_arguments)]
pub fn clearance_at(
    line: &Line,
    library: &Library,
    base: &WeatherCase,
    rules: &[Rule],
    targets: &mut Targets,
    temperatures: &[(String, f64)],
    budget: &Budget,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<Vec<SectionCheck>, String> {
    let mut run = budget.start();
    let only: BTreeSet<String> = temperatures.iter().map(|(id, _)| id.clone()).collect();
    let readings = readings(line, Some(&only));
    let ways = ways_of(line);
    let n = (readings.iter())
        .map(|r| temperatures.iter().filter(|(id, _)| r.takes(id)).count())
        .sum();
    let mut done = 0;
    let mut out: Vec<(usize, SectionCheck)> = Vec::with_capacity(temperatures.len());
    let mut place: HashMap<usize, usize> = HashMap::new();
    // As [`clearance_limits_of`]: in each way, the least margin kept.
    for reading in &readings {
        let read = &*reading.line;
        let mut search = Search::new(read, library, base, rules, targets)?;
        ohl_line::lookups::indexed(read, Some(library), || {
            let those = (temperatures.iter().enumerate())
                .filter(|(_, (id, _))| reading.takes(id))
                .map(|(k, (id, t))| (id.as_str(), (k, id, t)))
                .collect();
            for (k, id, t) in search.targets.in_order(those) {
                progress(done, n);
                done += 1;
                let section = read.sections.iter().find(|s| &s.id == id);
                let way = ways.get(id).and_then(|w| reading.way(w));
                let (Some(section), Some(way)) = (section, way) else {
                    return Err(format!("no section {id}"));
                };
                search.turn_to(id)?;
                let mut solves = 0;
                search.looked = None;
                let result = if t.is_finite() {
                    search.least(section, *t, &mut run, &mut solves)
                } else {
                    Err(format!("conductor temperature {t} °C"))
                };
                if !search.checked_any && result.is_ok() {
                    return Err(NOTHING_CHECKED.into());
                }
                let check = SectionCheck {
                    section: id.clone(),
                    cable: way.wire.clone(),
                    under: way.under.clone(),
                    temperature: *t,
                    result: result.map_err(|e| way.said(e)),
                    not_checked: search.left_out(),
                    notes: Vec::new(),
                };
                match place.get(&k) {
                    Some(&n) if reading.set.is_some() => out[n].1.or_nearer(check),
                    _ => {
                        place.insert(k, out.len());
                        out.push((k, check));
                    }
                }
            }
            Ok(())
        })?;
    }
    progress(n, n);
    out.sort_by_key(|(k, _)| *k);
    Ok(out.into_iter().map(|(_, check)| check).collect())
}

impl SectionCheck {
    /// This, or `other`, the same section rated in another way: the one with
    /// the least margin, none where one of them has none.
    fn or_nearer(&mut self, other: SectionCheck) {
        let nearer = match (&self.result, &other.result) {
            (Err(_), _) => false,
            (_, Err(_)) | (Ok(None), Ok(Some(_))) => true,
            (Ok(Some(a)), Ok(Some(b))) => b.margin() < a.margin(),
            (Ok(_), Ok(None)) => false,
        };
        if nearer {
            self.result = other.result;
            self.cable = other.cable;
            self.under = other.under;
        }
        self.not_checked.merge(other.not_checked);
    }
}

impl<'s, 'a> Search<'s, 'a> {
    /// The rules of `rules` checked in `base` (ground and point rules
    /// applying to it), the surfaces they name, the voltages they need.
    fn new(
        line: &'s Line,
        library: &'s Library,
        base: &'s WeatherCase,
        rules: &[Rule],
        targets: &'s mut Targets<'a>,
    ) -> Result<Self, String> {
        // The wire-to-wire rules applying to the base case: not in the
        // limit (the other wires at their own temperatures), said.
        let left: Vec<&str> = rules
            .iter()
            .filter(|r| {
                ohl_clearance::applies(r, &base.name)
                    && (!r.case_pairs.is_empty()
                        || !matches!(r.target, Target::Ground | Target::Points { .. }))
            })
            .map(|r| r.name.as_str())
            .collect();
        let notes = if left.is_empty() {
            Vec::new()
        } else {
            vec![format!(
                "NOT ON THE SAFE SIDE: wire-to-wire rules not in the limit (a section heated \
                 next to colder wires comes nearer to them, so the limit can be too high; check \
                 these rules in the wire clearances at the limit's temperature): {}",
                left.join(", ")
            )]
        };
        let mut other_cases = NotChecked::default();
        for r in rules {
            if matches!(r.target, Target::Ground | Target::Points { .. })
                && !ohl_clearance::applies(r, &base.name)
            {
                other_cases.rule(&r.name, Why::NoCase(r.cases.clone()));
            }
        }
        let (rules, classes) = chosen_rules(rules, targets.point_classes, &base.name);
        if rules.is_empty() {
            return Err(format!(
                "no ground or point clearance rule applies to weather case \"{}\"",
                base.name
            ));
        }
        // A ground rule naming a surface not given would be skipped (no
        // ground) and the limit found without it: refused instead.
        for r in &rules {
            if let (Target::Ground, Some(name)) = (&r.target, &r.surface)
                && !targets.surfaces.iter().any(|(n, _)| n == name)
            {
                return Err(format!(
                    "ground rule \"{}\": no terrain surface \"{name}\" (the project holds none of that name, or it could not be read)",
                    r.name
                ));
            }
        }
        let voltages = ohl_clearance::voltages_of(line)?;
        for r in &rules {
            r.check_voltages(&voltages, &[])?;
        }
        Ok(Search {
            line,
            library,
            base,
            rules,
            classes,
            voltages,
            targets,
            at_hand: AtHand::default(),
            checked_any: false,
            notes,
            other_cases,
            looked: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ohl_clearance::RuleSet;
    use std::path::Path;

    fn root() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn example() -> (Line, Library, Terrain) {
        let ex = root().join("examples/synthetic-line");
        (
            Line::load(&ex.join("synthetic-line.ohl.json")).unwrap(),
            Library::load(&root().join("libraries/cables")).unwrap(),
            Terrain::load(&ex.join("synthetic-survey.csv")).unwrap(),
        )
    }

    fn limits(required: f64, options: &LimitOptions) -> Vec<SectionLimit> {
        let (line, library, terrain) = example();
        let base = WeatherCase::still("hot", Temperature::from_celsius(15.0));
        let rules = RuleSet::ground(required).rules;
        let mut targets = Targets {
            at_section: None,
            order: None,
            gaps: None,
            ground: Some(&terrain),
            surfaces: &[],
            point_classes: &[],
            points: None,
        };
        let mut calls = 0;
        let out = clearance_limits(
            &line,
            &library,
            &base,
            &rules,
            &mut targets,
            options,
            &default_budget(options, line.sections.len()),
            &mut |_, _| calls += 1,
        )
        .unwrap();
        assert_eq!(calls, line.sections.len() + 1);
        out
    }

    #[test]
    fn the_limit_is_where_the_clearance_is_just_met() {
        let options = LimitOptions::default();
        let (line, library, terrain) = example();
        let out = limits(5.0, &options);
        assert_eq!(out.len(), line.sections.len());
        let s2 = out.iter().find(|s| s.section == "S2").unwrap();
        let Ok(Limit::At(t)) = s2.result else {
            panic!("{s2:?}");
        };
        // The example's lowest clearance is 6–7 m at 15 °C, 4–5.5 m at 80 °C.
        assert!((15.0..80.0).contains(&t), "{t}");
        let g = s2.governing.as_ref().unwrap();
        assert_eq!((g.span, g.measure), (1, "vertical"));
        assert!(g.clearance < 5.0 && g.temperature - t <= options.tolerance + 1e-9);
        assert!(s2.solves as u64 <= options.solves_per_section());
        // Just below the limit the clearance is met, just above it is not.
        let rule = &RuleSet::ground(5.0).rules[0];
        let section = line.sections.iter().find(|s| s.id == "S2").unwrap();
        let lowest = |t: f64| {
            let case = WeatherCase::still("t", Temperature::from_celsius(t));
            let shape = ohl_line::solve::solve_one(&line, section, &library, &case).unwrap();
            let wires = ohl_clearance::wires_of(&line, &[shape], &[]);
            ohl_clearance::checks::ground_check(rule, &wires, &terrain)
                .iter()
                .map(|r| r.vertical.unwrap().distance)
                .fold(f64::INFINITY, f64::min)
        };
        assert!(lowest(t) >= 5.0);
        assert!(lowest(t + options.tolerance) < 5.0);
    }

    /// What the limit leaves out is said on every section, not on the
    /// safe side (2026-11-08): a wire-to-wire rule applying to the base
    /// case, and with a radial requirement a failure between two steps;
    /// the plain vertical ground rule says nothing.
    #[test]
    fn what_the_limit_leaves_out_is_said() {
        let options = LimitOptions::default();
        assert!(limits(5.0, &options).iter().all(|s| s.notes.is_empty()));
        let (line, library, terrain) = example();
        let base = WeatherCase::still("hot", Temperature::from_celsius(15.0));
        let mut rules = RuleSet::ground(5.0).rules;
        rules[0].radial = Some(ohl_clearance::Requirement::Fixed(4.0));
        let mut phases = rules[0].clone();
        phases.name = "phase to phase".into();
        phases.target = Target::SameLine {
            include_same_phase: false,
        };
        rules.push(phases);
        let mut targets = Targets {
            at_section: None,
            order: None,
            gaps: None,
            ground: Some(&terrain),
            surfaces: &[],
            point_classes: &[],
            points: None,
        };
        let out = clearance_limits(
            &line,
            &library,
            &base,
            &rules,
            &mut targets,
            &options,
            &default_budget(&options, line.sections.len()),
            &mut |_, _| {},
        )
        .unwrap();
        for s in out.iter().filter(|s| matches!(s.result, Ok(Limit::At(_)))) {
            assert!(
                s.notes.iter().any(|n| n
                    .starts_with("NOT ON THE SAFE SIDE: wire-to-wire rules not in the limit")
                    && n.ends_with("phase to phase")),
                "{:?}",
                s.notes
            );
            assert!(
                s.notes
                    .iter()
                    .any(|n| n.contains("between two steps of the scan (10 °C")),
                "{:?}",
                s.notes
            );
        }
    }

    /// **A section on routes of two versions of its wire** (question 33): rated
    /// as the line alone with either, the hottest temperature, the lowest
    /// limit, the least margin and the least ampacity kept, named with the
    /// route; a version that cannot be rated leaves it without a value.
    #[test]
    fn a_section_of_several_versions_is_rated_as_each() {
        use crate::sections::{Current, conductors_of, ratings, section_temperatures};
        let (mut line, mut library, terrain) = example();
        let own = line.sections[0].cable.clone();
        // (A jumper has a wire of its own set, and its weight pulls.)
        line.jumpers.clear();
        // The wire of a later release: heavier, and it carries less.
        let other = format!("{own}__0123456789ab");
        let of = library.get(&own).unwrap();
        let text = format!(
            "format = \"ohl-wire\"\nversion = 1\n[[cable]]\nid = \"{other}\"\nname = \"later\"\n\
             kind = \"acsr\"\ndiameter = \"{} m\"\nmass_per_length = \"{} kg/m\"\n\
             rated_tensile_strength = \"31200 lbf\"\n\
             outer = {{ area = \"0.6245 in²\", modulus = \"55 GPa\", thermal_expansion = 23.0e-6 }}\n\
             core = {{ area = \"0.1017 in²\", modulus = \"190 GPa\", thermal_expansion = 11.5e-6 }}\n\
             [cable.electrical]\nac_resistance = [\n\
             {{ temperature = \"25 °C\", resistance = \"0.09 Ω/km\" }},\n\
             {{ temperature = \"75 °C\", resistance = \"0.107 Ω/km\" }},\n]\n\
             emissivity = 0.8\nsolar_absorptivity = 0.8\n",
            of.diameter.si(),
            1.15 * of.mass_per_length.si(),
        );
        library.add_toml(Path::new("later.ohlw"), &text).unwrap();
        let both: Vec<String> = line.routes.iter().map(|r| r.id.clone()).collect();
        assert_eq!(both.len(), 2);
        for s in &mut line.structures {
            s.routes.clone_from(&both);
        }
        let with = |version: &str| {
            let mut line = line.clone();
            let set = ohl_line::route_libraries::RouteLibrary {
                routes: vec![both[1].clone()],
                entries: [(
                    "cables".to_owned(),
                    [(own.clone(), version.to_owned())].into(),
                )]
                .into(),
                words: String::new(),
            };
            line.route_libraries = std::sync::Arc::new(ohl_line::route_libraries::RouteLibraries {
                sets: vec![set],
                ..Default::default()
            });
            line
        };
        let alone = |version: &str| {
            let mut line = line.clone();
            for s in line.sections.iter_mut().filter(|s| s.cable == own) {
                version.clone_into(&mut s.cable);
            }
            line
        };
        let mixed = with(&other);
        // (Every one under both sets: they may differ in more than its wire.)
        assert_eq!(ratings(&mixed, None), 2 * line.sections.len());
        assert_eq!(ratings(&line, None), line.sections.len());

        // The temperatures.
        let ambient = [
            crate::Ambient::still("still", 35.0),
            crate::Ambient::still("cold", 0.0),
        ];
        let heats = |l: &Line| {
            let method = crate::Method::default();
            section_temperatures(l, &library, method, &ambient, Current::Given(600.0), None)
        };
        let (a, b, m) = (heats(&line), heats(&alone(&other)), heats(&mixed));
        let mut differ = 0;
        for ((a, b), m) in a.iter().zip(&b).zip(&m) {
            for k in 0..ambient.len() {
                let hotter = if a.in_case(k) > b.in_case(k) { a } else { b }.in_case(k);
                assert_eq!(m.in_case(k), hotter, "{}", m.section);
                differ += usize::from(a.in_case(k) != b.in_case(k));
            }
        }
        assert!(differ > 0, "the versions differ");
        // The limits, the clearances at a temperature and the ampacities.
        let base = WeatherCase::still("hot", Temperature::from_celsius(15.0));
        let rules = RuleSet::ground(5.0).rules;
        let options = LimitOptions::default();
        let temps: Vec<(String, f64)> = (line.sections.iter())
            .map(|s| (s.id.clone(), 80.0))
            .collect();
        let run = |l: &Line| {
            let mut targets = Targets {
                at_section: None,
                order: None,
                gaps: None,
                ground: Some(&terrain),
                surfaces: &[],
                point_classes: &[],
                points: None,
            };
            let n = ratings(l, None);
            let mut seen = Vec::new();
            let limits = clearance_limits(
                l,
                &library,
                &base,
                &rules,
                &mut targets,
                &options,
                &default_budget(&options, n),
                &mut |k, of| seen.push((k, of)),
            )
            .unwrap();
            assert_eq!(seen, (0..=n).map(|k| (k, n)).collect::<Vec<_>>());
            let checks = clearance_at(
                l,
                &library,
                &base,
                &rules,
                &mut targets,
                &temps,
                &check_budget(n),
                &mut |_, _| {},
            )
            .unwrap();
            (limits, checks)
        };
        let (a, b, m) = (run(&line), run(&alone(&other)), run(&mixed));
        for ((a, b), m) in a.0.iter().zip(&b.0).zip(&m.0) {
            let lower = if worse(&b.result, &a.result).is_lt() {
                b
            } else {
                a
            };
            assert_eq!((&m.result, &m.cable), (&lower.result, &lower.cable));
            assert_eq!(m.governing, lower.governing);
            assert_eq!(m.wires.len(), 2);
            let t = 70.0;
            let least = |wires: &[RatedAs]| {
                let of = conductors_of(&library, wires).unwrap();
                let (b, whose) = of
                    .ampacity(crate::Method::default(), &ambient[0], t)
                    .unwrap();
                (b.current, whose.map(str::to_owned))
            };
            let (i, whose) = least(&m.wires);
            let each = m.wires.iter().map(|w| least(std::slice::from_ref(w)).0);
            assert_eq!(i, each.fold(f64::INFINITY, f64::min));
            assert!(whose.is_some());
        }
        let margin = |c: &SectionCheck| c.result.as_ref().unwrap().as_ref().unwrap().margin();
        for ((a, b), m) in a.1.iter().zip(&b.1).zip(&m.1) {
            assert_eq!(margin(m), margin(a).min(margin(b)));
        }
        let notes = crate::sections::not_safe_notes(&mixed, &library);
        let said = notes.last().unwrap();
        assert!(
            said.contains(&format!("{other} under route {}'s library set", both[1])),
            "{said}"
        );
        assert!(!said.contains("NOT ON THE SAFE SIDE"));

        // A version that is not in the library: no value, and why.
        let lost = with("nowhere");
        let of = |id: &str| id == line.sections[0].id;
        let h = heats(&lost).into_iter().find(|h| of(&h.section)).unwrap();
        assert!(h.hottest().is_none());
        assert!(h.cases[0].as_ref().unwrap_err().contains("nowhere"));
        let l = run(&lost).0.into_iter().find(|l| of(&l.section)).unwrap();
        let why = l.result.unwrap_err();
        let set = format!("nowhere under route {}'s library set", both[1]);
        assert!(why.starts_with(&set), "{why}");
        assert_eq!((l.wires.len(), l.under.is_some()), (2, true));
    }

    /// **A section on routes of different parameters** is searched and checked
    /// under each: on the example line with every tower on both routes, one of
    /// them with softer strings and a wire that keeps its heat, every section's
    /// limit is the lower of the two its line has with either's parameters
    /// alone, its clearance at a temperature the smaller, its temperature the
    /// hotter, its ampacity the less, each named with whose it is.
    #[test]
    fn a_section_is_limited_under_each_of_its_routes_parameters() {
        use crate::sections::{Current, SectionHeat, conductors_of, ratings, section_temperatures};
        let (mut line, library, terrain) = example();
        line.jumpers.clear();
        let both: Vec<String> = line.routes.iter().map(|r| r.id.clone()).collect();
        for s in &mut line.structures {
            s.routes.clone_from(&both);
        }
        let own = line.parameters();
        let mut other = own.clone();
        other.defaults.insulator_stiffness *= 1e-4;
        other.defaults.thermal_emissivity = 0.2;
        line.routes[1].parameters = Some(other.clone());
        let base = WeatherCase::still("hot", Temperature::from_celsius(15.0));
        let rules = RuleSet::ground(5.0).rules;
        let options = LimitOptions {
            tolerance: 0.01,
            ..LimitOptions::default()
        };
        let temps: Vec<(String, f64)> = (line.sections.iter())
            .map(|s| (s.id.clone(), 80.0))
            .collect();
        let run = |l: &Line| {
            let mut targets = Targets {
                at_section: None,
                order: None,
                gaps: None,
                ground: Some(&terrain),
                surfaces: &[],
                point_classes: &[],
                points: None,
            };
            let n = ratings(l, None);
            let limits = clearance_limits(
                l,
                &library,
                &base,
                &rules,
                &mut targets,
                &options,
                &default_budget(&options, n),
                &mut |_, _| {},
            )
            .unwrap();
            let checks = clearance_at(
                l,
                &library,
                &base,
                &rules,
                &mut targets,
                &temps,
                &check_budget(n),
                &mut |_, _| {},
            )
            .unwrap();
            (limits, checks)
        };
        let words = format!("route {}'s parameters", both[1]);
        let alone = line.with_parameters(&other);
        let (a, b, m) = (run(&line.with_parameters(&own)), run(&alone), run(&line));
        assert_eq!(ratings(&line, None), 2 * line.sections.len());
        let mut lower = 0;
        for ((a, b), m) in a.0.iter().zip(&b.0).zip(&m.0) {
            let theirs = worse(&b.result, &a.result).is_lt();
            let of = if theirs { b } else { a };
            assert_eq!((&m.result, &m.governing), (&of.result, &of.governing));
            assert_eq!(m.under.as_deref() == Some(words.as_str()), theirs, "{m:?}");
            assert_eq!(m.wires.len(), 2);
            lower += usize::from(theirs);
        }
        assert!(lower > 0, "no section is lower under the second set");
        let margin = |c: &SectionCheck| c.result.as_ref().unwrap().as_ref().unwrap().margin();
        for ((a, b), m) in a.1.iter().zip(&b.1).zip(&m.1) {
            assert_eq!(margin(m), margin(a).min(margin(b)));
            assert_eq!(
                m.under.as_deref() == Some(words.as_str()),
                margin(b) < margin(a)
            );
        }
        // As far as the rules look: under both.
        let budget = Budget::new();
        let wires = |l: &Line| wires_at(l, &library, &base, &temps, &budget).unwrap();
        assert_eq!(wires(&line).len(), 2 * wires(&alone).len());
        // The limit's own wire is the one drawn.
        let at: Vec<(&SectionLimit, f64)> = (m.0.iter())
            .filter_map(|l| Some((l, l.governing.as_ref()?.temperature)))
            .collect();
        let drawn = wires_of_limits(&line, &library, &base, &at, &budget).unwrap();
        for (l, _) in &at {
            let g = l.governing.as_ref().unwrap();
            let of: Vec<_> = (drawn.iter())
                .filter(|w| w.section == l.section && w.span == g.span)
                .collect();
            assert_eq!(of.len(), 1);
            let near = |p: &[f64; 3]| (0..3).map(|k| (p[k] - g.at[k]).powi(2)).sum::<f64>().sqrt();
            let d = of[0].points.iter().map(near).fold(f64::INFINITY, f64::min);
            assert!(d < 5.0, "{}: {d} m from the clearance found", l.section);
        }

        // The temperatures and the ampacity: a wire type without an emissivity
        // of its own takes that of the parameters it is under.
        let mut bare = library.clone();
        let text = "format = \"ohl-wire\"\nversion = 1\n[[cable]]\nid = \"plain\"\n\
             name = \"plain\"\nkind = \"acsr\"\ndiameter = \"28 mm\"\n\
             mass_per_length = \"1.6 kg/m\"\nrated_tensile_strength = \"140 kN\"\n\
             outer = { area = \"400 mm²\", modulus = \"55 GPa\", thermal_expansion = 23.0e-6 }\n\
             core = { area = \"65 mm²\", modulus = \"190 GPa\", thermal_expansion = 11.5e-6 }\n\
             [cable.electrical]\nac_resistance = [\n\
             { temperature = \"25 °C\", resistance = \"0.07 Ω/km\" },\n\
             { temperature = \"75 °C\", resistance = \"0.085 Ω/km\" },\n]\n";
        bare.add_toml(Path::new("plain.ohlw"), text).unwrap();
        let mut plain = line.clone();
        plain.sections[0].cable = "plain".into();
        let ambient = [crate::Ambient::still("still", 35.0)];
        let heat = |l: &Line| {
            let method = crate::Method::default();
            section_temperatures(l, &bare, method, &ambient, Current::Given(600.0), None).remove(0)
        };
        let (a, b, m) = (
            heat(&plain.with_parameters(&own)),
            heat(&plain.with_parameters(&other)),
            heat(&plain),
        );
        assert!(b.in_case(0) > a.in_case(0), "{a:?} {b:?}");
        assert_eq!(m.in_case(0), b.in_case(0));
        assert_eq!(m.under.as_deref(), Some(words.as_str()));
        let least = |h: &SectionHeat| {
            let c = conductors_of(&bare, &h.wires).unwrap();
            let method = crate::Method::default();
            c.ampacity(method, &ambient[0], 70.0).unwrap().0.current
        };
        assert_eq!(least(&m), least(&a).min(least(&b)));

        // Two joined by a jumper, each under its own at once: said as left out.
        let joined = |l: &Line| {
            let of = |n: &String| n.contains("each solve has both under one set");
            line_notes(l, &library, None)
                .iter()
                .filter(|n| of(n))
                .count()
        };
        let mut jumpered = example().0;
        jumpered.routes[1].parameters = Some(other.clone());
        assert_eq!((joined(&line), joined(&jumpered)), (0, 1));

        // Said, and no longer as computed under one set only.
        let notes = line_notes(&line, &library, None);
        assert!(
            !notes
                .iter()
                .any(|n| n.contains("under the first route's only"))
        );
        assert!(
            notes
                .iter()
                .any(|n| n.contains(&words) && !n.contains("NOT ON THE SAFE SIDE"))
        );
    }

    /// **The default values a route has of its own** (emissivity, solar
    /// absorptivity, albedo, roughness) rate its sections (2026-12-31; before,
    /// the line's for all of them): on the example line with a wire type without
    /// values of its own, a section's temperature and its ampacity are those its
    /// line has with the route's parameters alone; on two routes the worse of
    /// the two, named.
    #[test]
    fn a_routes_own_default_values_rate_its_sections() {
        use crate::sections::{Current, SectionHeat, conductors_of, ratings, section_temperatures};
        let (mut line, _, terrain) = example();
        // (Its wire types without the emissivity and absorptivity they give.)
        let shipped = root().join("libraries/cables/acsr-examples.ohlw");
        let text = std::fs::read_to_string(&shipped).unwrap();
        let given = |l: &&str| l.starts_with("emissivity") || l.starts_with("solar_absorptivity");
        let bare: Vec<&str> = text.lines().filter(|l| !given(l)).collect();
        let mut library = Library::default();
        library.add_toml(&shipped, &bare.join("\n")).unwrap();
        let both: Vec<String> = line.routes.iter().map(|r| r.id.clone()).collect();
        let own = line.parameters();
        let ambient = [
            crate::Ambient {
                sun: crate::Sun::Flux(1000.0),
                ..crate::Ambient::still("sun", 35.0)
            },
            crate::Ambient::still("night", 5.0),
        ];
        let rated = |l: &Line| -> Vec<(SectionHeat, f64)> {
            let method = crate::Method::default();
            let heats =
                section_temperatures(l, &library, method, &ambient, Current::Given(900.0), None);
            let least = |h: &SectionHeat| {
                let c = conductors_of(&library, &h.wires).unwrap();
                c.ampacity(method, &ambient[0], 80.0).unwrap().0.current
            };
            heats
                .into_iter()
                .map(|h| (least(&h), h))
                .map(|(i, h)| (h, i))
                .collect()
        };
        type Change = fn(&mut ohl_line::Defaults);
        // (Hotter, or colder.)
        let changes: [(Change, bool); 3] = [
            (|d| d.thermal_emissivity = 0.3, true),
            (|d| d.thermal_absorptivity = 0.3, false),
            (|d| d.thermal_emissivity = 0.95, false),
        ];
        for (change, hotter) in changes {
            let mut other = own.clone();
            change(&mut other.defaults);
            line.routes[1].parameters = Some(other.clone());
            let words = format!("route {}'s parameters", both[1]);
            // On that route alone.
            for s in &mut line.structures {
                s.routes = vec![both[1].clone()];
            }
            let (a, b) = (
                rated(&line.with_parameters(&own)),
                rated(&line.with_parameters(&other)),
            );
            for ((m, i), ((x, j), (y, k))) in rated(&line).iter().zip(a.iter().zip(&b)) {
                assert_eq!((m.in_case(0), i), (y.in_case(0), k), "{}", m.section);
                assert_eq!((m.wires.len(), &m.under), (1, &None));
                if x.current.is_ok() {
                    assert_eq!(y.in_case(0) > x.in_case(0), hotter);
                    assert_eq!(k < j, hotter);
                }
            }
            // On both.
            for s in &mut line.structures {
                s.routes.clone_from(&both);
            }
            for ((m, i), ((x, j), (y, k))) in rated(&line).iter().zip(a.iter().zip(&b)) {
                for c in 0..ambient.len() {
                    let worse = if x.in_case(c) > y.in_case(c) { x } else { y };
                    assert_eq!(m.in_case(c), worse.in_case(c), "{}", m.section);
                }
                assert_eq!((*i, m.wires.len()), (j.min(*k), 2));
                if x.current.is_ok() {
                    assert_eq!(m.under.as_deref() == Some(words.as_str()), hotter);
                }
            }
            // The clearances under each.
            assert_eq!(ratings(&line, None), 2 * line.sections.len());
        }
        let base = WeatherCase::still("hot", Temperature::from_celsius(15.0));
        let mut targets = Targets {
            at_section: None,
            order: None,
            gaps: None,
            ground: Some(&terrain),
            surfaces: &[],
            point_classes: &[],
            points: None,
        };
        let options = LimitOptions::default();
        let limits = clearance_limits(
            &line,
            &library,
            &base,
            &RuleSet::ground(5.0).rules,
            &mut targets,
            &options,
            &default_budget(&options, ratings(&line, None)),
            &mut |_, _| {},
        )
        .unwrap();
        assert_eq!(limits.len(), line.sections.len());
        assert!(
            limits
                .iter()
                .all(|l| l.under.is_some() && l.wires.len() == 2)
        );
        // Said.
        let notes = line_notes(&line, &library, None);
        assert!(
            notes
                .iter()
                .any(|n| n.starts_with("Parameters per route: "))
        );
    }

    /// The example line's phase sections carry current: the uniform
    /// temperature and the steel cores (its conductors are ACSR) said,
    /// not on the safe side; a wire type alone the same (2026-11-08).
    #[test]
    fn the_thermal_results_say_what_they_leave_out() {
        let (line, library, _) = example();
        let notes = crate::sections::not_safe_notes(&line, &library);
        assert!(
            notes
                .iter()
                .all(|n| n.starts_with("NOT ON THE SAFE SIDE: "))
        );
        assert!(notes.iter().any(|n| n.contains("one uniform temperature")));
        assert!(notes.iter().any(|n| n.contains("along each section")));
        let acsr = line
            .sections
            .iter()
            .filter_map(|s| library.get(&s.cable))
            .find(|c| c.kind == ohl_cables::CableKind::Acsr);
        if let Some(c) = acsr {
            assert!(
                notes.iter().any(|n| n.contains("magnetic heating")),
                "{notes:?}"
            );
            assert_eq!(crate::sections::cable_notes(c).len(), 2);
        }
        let mut earthed = line.clone();
        earthed.sections.clear();
        assert!(crate::sections::not_safe_notes(&earthed, &library).is_empty());
    }

    /// A string without a weight or a wind area is said with the clearance
    /// limit, with the notes of the wires' solve.
    #[test]
    fn strings_without_values_are_said_with_the_limit() {
        use ohl_clearance::solve_notes::{NO_WEIGHT_PREFIX, NO_WIND_AREA_PREFIX};
        let (mut line, library, _) = example();
        let has = |line: &Line, p: &str| {
            line_notes(line, &library, None)
                .iter()
                .any(|n| n.starts_with(p))
        };
        for s in line.structures.iter_mut().flat_map(|s| &mut s.strings) {
            (s.weight, s.wind_area) = (900.0, 0.9);
        }
        assert!(!has(&line, NO_WEIGHT_PREFIX) && !has(&line, NO_WIND_AREA_PREFIX));
        let light = &mut line.structures[1].strings[0];
        (light.weight, light.wind_area) = (0.0, 0.0);
        assert!(has(&line, NO_WEIGHT_PREFIX) && has(&line, NO_WIND_AREA_PREFIX));
    }

    /// The clamps whose jumpers' loads are estimated are said with the limit,
    /// in its own words, whatever the line asks for: each section is solved
    /// alone, by the estimate, and its shape does not change with it.
    #[test]
    fn the_clamps_with_an_estimated_jumper_are_said_with_the_limit() {
        let (mut line, library, _) = example();
        let case = WeatherCase::still("invented", Temperature::from_celsius(60.0));
        let mut found = Vec::new();
        for loads in ohl_line::JumperLoads::ALL {
            line.solver.jumper_loads = loads;
            let notes = line_notes(&line, &library, None);
            let of = |n: &&String| n.contains("for the temperature limit of the wires at");
            let said: Vec<&String> = notes.iter().filter(of).collect();
            assert_eq!(said.len(), 1, "{notes:?}");
            assert!(said[0].contains("which the trials here do not take"));
            assert!(!notes.iter().any(|n| n.contains("for a distance to")));
            let shapes = line.sections.iter().map(|s| {
                let shape = ohl_line::solve::solve_one(&line, s, &library, &case).unwrap();
                shape.spans.iter().map(|s| s.mid_point).collect::<Vec<_>>()
            });
            found.push(shapes.collect::<Vec<_>>());
        }
        assert_eq!(found[0], found[1]);
    }

    #[test]
    fn ranges_and_errors() {
        // Nothing required: every section passes the whole range.
        let options = LimitOptions {
            max_temperature: 60.0,
            ..LimitOptions::default()
        };
        assert!(
            limits(0.0, &options)
                .iter()
                .all(|s| s.result == Ok(Limit::AboveRange) && s.governing.is_none())
        );
        // 30 m: every section fails at once.
        assert!(
            limits(30.0, &options)
                .iter()
                .all(|s| s.result == Ok(Limit::BelowRange) && s.governing.is_some())
        );
        // No ground: nothing can be checked.
        let (line, library, _) = example();
        let base = WeatherCase::still("hot", Temperature::from_celsius(15.0));
        let mut targets = Targets {
            at_section: None,
            order: None,
            gaps: None,
            ground: None,
            surfaces: &[],
            point_classes: &[],
            points: None,
        };
        let budget = default_budget(&options, 4);
        let rules = RuleSet::ground(5.0).rules;
        let r = clearance_limits(
            &line,
            &library,
            &base,
            &rules,
            &mut targets,
            &options,
            &budget,
            &mut |_, _| {},
        );
        assert!(r.unwrap_err().contains("terrain surface"));
        // A budget of three solutions: the first section stops.
        let (_, _, terrain) = example();
        targets.ground = Some(&terrain);
        let tiny = Budget::new().max_iterations(3);
        let out = clearance_limits(
            &line,
            &library,
            &base,
            &rules,
            &mut targets,
            &options,
            &tiny,
            &mut |_, _| {},
        )
        .unwrap();
        assert!(out.iter().any(|s| s.result.is_err()));
    }

    /// Ground under the first spans only (2026-12-24, before: "above
    /// 150 °C" for a section without any ground under it): a section
    /// without ground has no limit, one partly over ground keeps its own
    /// and says the spans, and a rule for other weather cases is said.
    #[test]
    fn a_section_without_ground_has_no_limit() {
        let (line, library, terrain) = example();
        let base = WeatherCase::still("hot", Temperature::from_celsius(15.0));
        let mut rules = RuleSet::ground(5.0).rules;
        let mut other = rules[0].clone();
        other.name = "max sag".into();
        other.cases = vec!["80 C*".into()];
        rules.push(other);
        // The ground cut off beyond the first structure of S2's last span.
        let s2 = line.sections.iter().find(|s| s.id == "S2").unwrap();
        let at = |k: usize| line.structure(&s2.points[k].structure).unwrap().position[0];
        let cut = at(s2.points.len() - 2);
        let part = |keep: &dyn Fn(f64) -> bool| {
            let points: Vec<[f64; 3]> = terrain
                .points()
                .iter()
                .copied()
                .filter(|p| keep(p[0]))
                .collect();
            Terrain::from_xyz(&points, None).unwrap()
        };
        let options = LimitOptions::default();
        let budget = default_budget(&options, line.sections.len());
        let run = |ground: &Terrain| {
            let mut targets = Targets {
                at_section: None,
                order: None,
                gaps: None,
                ground: Some(ground),
                surfaces: &[],
                point_classes: &[],
                points: None,
            };
            let limits = clearance_limits(
                &line,
                &library,
                &base,
                &rules,
                &mut targets,
                &options,
                &budget,
                &mut |_, _| {},
            )
            .unwrap();
            let check = clearance_at(
                &line,
                &library,
                &base,
                &rules,
                &mut targets,
                &[("S2".to_owned(), 60.0)],
                &check_budget(1),
                &mut |_, _| {},
            )
            .unwrap();
            (
                limits.into_iter().find(|s| s.section == "S2").unwrap(),
                check.into_iter().next().unwrap(),
            )
        };
        let (limit, check) = run(&part(&|x| x <= cut));
        assert!(matches!(limit.result, Ok(Limit::At(_))), "{limit:?}");
        let notes = limit.not_checked.notes();
        assert_eq!(notes.len(), 2, "{notes:?}");
        assert!(notes[0].contains("rule \"max sag\": none of its weather cases (80 C*)"));
        assert!(notes[1].contains("S2 span 4 ("), "{notes:?}");
        // (At another temperature: the same spans, the lengths a little other.)
        assert_eq!(check.not_checked.notes(), notes);
        // Ground beside the line only (in x far beyond it): nothing.
        let away: Vec<[f64; 3]> = terrain
            .points()
            .iter()
            .map(|p| [p[0] + 1.0e5, p[1], p[2]])
            .collect();
        let (limit, check) = run(&Terrain::from_xyz(&away, None).unwrap());
        assert_eq!(limit.result, Ok(Limit::NotChecked));
        assert_eq!((limit.solves, &limit.governing), (1, &None));
        assert_eq!(check.result, Ok(None));
        assert_eq!(check.passes(), None);
    }

    /// The check at one temperature per section: the same solve and
    /// check as the search — met just below the limit found, missed just
    /// above it, with the least margin and where.
    #[test]
    fn the_check_at_a_temperature_agrees_with_the_search() {
        let options = LimitOptions::default();
        let (line, library, terrain) = example();
        let s2 = limits(5.0, &options)
            .into_iter()
            .find(|s| s.section == "S2")
            .unwrap();
        let Ok(Limit::At(t)) = s2.result else {
            panic!("{s2:?}");
        };
        let base = WeatherCase::still("hot", Temperature::from_celsius(15.0));
        let rules = RuleSet::ground(5.0).rules;
        let mut targets = Targets {
            at_section: None,
            order: None,
            gaps: None,
            ground: Some(&terrain),
            surfaces: &[],
            point_classes: &[],
            points: None,
        };
        let at = |targets: &mut Targets, t: f64| {
            let temps = vec![("S1".to_owned(), 15.0), ("S2".to_owned(), t)];
            let mut calls = 0;
            let out = clearance_at(
                &line,
                &library,
                &base,
                &rules,
                targets,
                &temps,
                &check_budget(2),
                &mut |_, _| calls += 1,
            )
            .unwrap();
            assert_eq!(calls, 3);
            out
        };
        let below = at(&mut targets, t);
        assert_eq!(below.len(), 2);
        assert_eq!(below[1].section, "S2");
        assert_eq!(below[1].temperature, t);
        assert_eq!(below[1].passes(), Some(true));
        let g = below[1].result.as_ref().unwrap().as_ref().unwrap();
        assert!(g.margin() >= 0.0 && g.margin() < 0.5, "{g:?}");
        assert_eq!(g.span, 1);
        assert!(g.target[2] < g.at[2]);
        let above = at(&mut targets, t + options.tolerance + 0.1);
        assert_eq!(above[1].passes(), Some(false));
        // A section not in the line is said.
        let e = clearance_at(
            &line,
            &library,
            &base,
            &rules,
            &mut targets,
            &[("nope".to_owned(), 50.0)],
            &check_budget(1),
            &mut |_, _| {},
        )
        .unwrap_err();
        assert!(e.contains("nope"));
    }

    #[test]
    fn a_ground_rule_checks_the_surface_it_names() {
        let (line, library, terrain) = example();
        // The example's survey surface raised by 1 m.
        let raised = Terrain::from_mesh(
            terrain
                .points()
                .iter()
                .map(|p| [p[0], p[1], p[2] + 1.0])
                .collect(),
            terrain.triangles().to_vec(),
        )
        .unwrap();
        let options = LimitOptions::default();
        let base = WeatherCase::still("hot", Temperature::from_celsius(15.0));
        let budget = default_budget(&options, line.sections.len());
        let named = [("raised TIN".to_owned(), &raised)];
        let s2 = |surface: Option<&str>| {
            let mut rules = RuleSet::ground(5.0).rules;
            rules[0].surface = surface.map(str::to_owned);
            let mut targets = Targets {
                at_section: None,
                order: None,
                gaps: None,
                ground: Some(&terrain),
                surfaces: &named,
                point_classes: &[],
                points: None,
            };
            clearance_limits(
                &line,
                &library,
                &base,
                &rules,
                &mut targets,
                &options,
                &budget,
                &mut |_, _| {},
            )
            .map(|out| out.into_iter().find(|s| s.section == "S2").unwrap())
        };
        let Ok(Limit::At(default)) = s2(None).unwrap().result else {
            panic!("default surface");
        };
        let own = s2(Some("raised TIN")).unwrap();
        let Ok(Limit::At(t)) = own.result else {
            panic!("{own:?}");
        };
        // 1 m less clearance: a lower limit.
        assert!(t < default - options.tolerance, "{t} {default}");
        assert!(own.governing.unwrap().clearance < 5.0);
        // A name the surfaces do not hold is reported, not passed.
        let e = s2(Some("no such TIN")).unwrap_err();
        assert!(e.contains("no such TIN"), "{e}");
    }
}
