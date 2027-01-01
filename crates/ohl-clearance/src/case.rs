// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The checks of one weather case, as `ohl line` and the application run
//! them: every rule that applies to the case, its parts of the wires
//! (exclusion zones) against the ground, points of its classes, the
//! line's other wires or other lines' wires. Reporting is left to the
//! caller.

use std::cell::OnceCell;
use std::collections::BTreeSet;

use ohl_core::budget::Budget;
use ohl_line::Line;
use ohl_line::electrical::Potential;
use ohl_terrain::Terrain;
use ohl_terrain::scan::Gaps;

use crate::checks::{
    Hit, PairMode, PairResult, PointCheck, Wire, WireResult, WireSet, checked_parts, ground_check,
    wire_pairs,
};
use crate::grounded::GroundRules;
use crate::not_checked::{NotChecked, SpanWithout, Why};
use crate::rules::{CheckScope, Rule, Target, Wires};

/// The distinct potentials of a line's sections (earthed: `None`).
pub fn voltages_of(line: &Line) -> Result<Vec<Option<Potential>>, String> {
    let mut v: Vec<Option<Potential>> = Vec::new();
    for p in line.potentials().map_err(|e| e.to_string())?.into_values() {
        if !v.contains(&p) {
            v.push(p);
        }
    }
    Ok(v)
}

/// Whether `rule` applies to weather case `case` (its `cases` list,
/// `*` `?` wildcards, case-insensitive; empty: every case).
pub fn applies(rule: &Rule, case: &str) -> bool {
    rule.cases.is_empty()
        || rule
            .cases
            .iter()
            .any(|c| ohl_core::pattern::matches(c, case))
}

/// The wires a check checks, as far as a rule asks (2026-12-26): one of its
/// `voltages`, a span's or a jumper's. A rule that takes none of them does
/// not apply: no point is read for it, and those of its classes are not
/// checked by it.
pub struct WiresChecked<'a> {
    line: &'a Line,
    check: &'a CheckScope,
    sections: Option<&'a BTreeSet<String>>,
    jumpers: bool,
    /// The nominal voltages of the spans' wires and of the jumpers, kV
    /// (0: earthed), looked for when a rule asks first.
    known: OnceCell<[Vec<f64>; 2]>,
}

impl<'a> WiresChecked<'a> {
    /// Those of `line` in the circuits and on the routes and alignments of
    /// `check`, of `sections` only when given (the routes worked on). A
    /// jumper with one of its ends there counts, whether it is solved or
    /// not: what is said to be checked never depends on fewer wires than
    /// the check takes.
    pub fn of(
        line: &'a Line,
        check: &'a CheckScope,
        sections: Option<&'a BTreeSet<String>>,
    ) -> Self {
        Self {
            line,
            check,
            sections,
            jumpers: true,
            known: OnceCell::new(),
        }
    }

    /// Its spans' wires only (a check that leaves the jumpers out).
    pub fn spans_only(self) -> Self {
        Self {
            jumpers: false,
            ..self
        }
    }

    /// Whether a rule of `voltages` (none: any) to `wires` takes one of
    /// them.
    ///
    /// Cost: nothing without a voltage or jumpers asked for; else the first
    /// time a look at each section and jumper.
    pub fn any(&self, voltages: &[f64], wires: Wires) -> bool {
        if voltages.is_empty() && wires != Wires::Jumpers {
            return true;
        }
        let [spans, jumpers] = self.known.get_or_init(|| self.look());
        let of = |kvs: &[f64]| (kvs.iter()).any(|kv| takes_voltage(voltages, *kv));
        (wires != Wires::Jumpers && of(spans)) || (wires != Wires::Sections && of(jumpers))
    }

    /// Whether `rule` takes one of them ([`WiresChecked::any`]).
    pub fn takes(&self, rule: &Rule) -> bool {
        self.any(&rule.voltages, rule.wires)
    }

    fn look(&self) -> [Vec<f64>; 2] {
        // (An invalid line is checked as earthed: [`crate::wires_of`].)
        let potentials = self.line.potentials().unwrap_or_default();
        let on = self.check.wires_on(self.line);
        let checked = |s: &ohl_line::Section| {
            self.check.takes_circuit(&s.circuit_name)
                && on.as_ref().is_none_or(|(on, _)| on.contains(&s.id))
                && self.sections.is_none_or(|of| of.contains(&s.id))
        };
        let kv = |s: &ohl_line::Section| {
            let p = potentials.get(&s.id).copied().flatten();
            p.map_or(0.0, |p| p.nominal_kv)
        };
        let mut found = [Vec::new(), Vec::new()];
        let mut add = |k: usize, kv: f64| {
            if !found[k].contains(&kv) {
                found[k].push(kv);
            }
        };
        for s in self.line.sections.iter().filter(|s| checked(s)) {
            add(0, kv(s));
        }
        if self.jumpers && !self.line.jumpers.is_empty() {
            let index = ohl_line::index::LineIndex::of(self.line);
            for j in &self.line.jumpers {
                let at = |e| index.end_section(self.line, e, 0);
                let ends = [at(&j.from), at(&j.to)];
                // Its voltage as its wire's: the section it takes its
                // defaults from; of no section known: earthed.
                let own = ends[0].or(ends[1]);
                if own.is_none() || ends.iter().flatten().any(|s| checked(s)) {
                    add(1, own.map_or(0.0, kv));
                }
            }
        }
        found
    }
}

/// Whether a rule of `voltages` (none: any) takes a wire of `kv`.
fn takes_voltage(voltages: &[f64], kv: f64) -> bool {
    voltages.is_empty() || voltages.iter().any(|v| (v - kv).abs() < 1e-6)
}

/// Said of a rule that no wire checked is one of: "\"110\": no wire of
/// 110 kV".
pub fn no_wire(rule: &str, wires: Wires, voltages: &[f64]) -> String {
    format!(
        "\"{rule}\": no {} of {}",
        match wires {
            Wires::Both => "wire",
            Wires::Sections => "section",
            Wires::Jumpers => "jumper",
        },
        crate::zone::voltages_text(voltages)
    )
}

/// The lowest vertical and radial clearances over `results`, in words:
/// "lowest vertical 6.12 m, radial 5.80 m", or with `places` where on the
/// wire: "lowest vertical 6.12 m at (x, y); lowest radial …".
pub fn lowest<'a>(results: impl Iterator<Item = &'a WireResult> + Clone, places: bool) -> String {
    let min = |f: fn(&WireResult) -> Option<Hit>| {
        results
            .clone()
            .filter_map(f)
            .min_by(|x, y| x.distance.total_cmp(&y.distance))
    };
    let found: Vec<(&str, Hit)> = [
        ("vertical", min(|r| r.vertical)),
        ("radial", min(|r| r.radial)),
    ]
    .into_iter()
    .filter_map(|(k, h)| h.map(|h| (k, h)))
    .collect();
    if found.is_empty() {
        return "nothing within reach".into();
    }
    if places {
        found
            .iter()
            .map(|(k, h)| {
                format!(
                    "lowest {k} {:.2} m at ({:.1}, {:.1})",
                    h.distance, h.wire[0], h.wire[1]
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
    } else {
        let parts: Vec<String> = found
            .iter()
            .map(|(k, h)| format!("{k} {:.2} m", h.distance))
            .collect();
        format!("lowest {}", parts.join(", "))
    }
}

/// Why a rule was not checked in a weather case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Skipped {
    /// A ground rule, and no ground surface.
    NoGround,
    /// A point rule whose classes and roles match no class of the scheme.
    NoClasses,
    /// A point rule, and no points.
    NoPoints,
    /// A rule on other lines, and no other line.
    NoOtherLines,
    /// A wire rule with case pairs: checked across weather cases.
    AcrossCases,
}

/// What one rule found in a weather case.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// One result per wire (ground and point rules).
    Wires(Vec<WireResult>),
    /// Wire pairs: `a` indexes the rule's wires, `b` the same wires (same
    /// line) or the other lines' wires.
    Pairs(Vec<PairResult>),
    /// Not checked.
    Skipped(Skipped),
}

/// One rule checked in a weather case.
#[derive(Debug, Clone, PartialEq)]
pub struct RuleCheck {
    /// Index of the rule.
    pub rule: usize,
    /// The rule's parts of the wires (exclusion zones left out).
    pub wires: Vec<Wire>,
    /// What it found.
    pub outcome: Outcome,
}

impl RuleCheck {
    /// Whether there are wires and the rule takes none of them (its
    /// voltages, spans or jumpers, the spans it excludes): it does not
    /// apply here, whatever it lacks.
    pub fn no_wire(&self) -> bool {
        !self.wires.is_empty() && self.wires.iter().all(|w| w.points.is_empty())
    }
}

/// What a weather case is checked against.
pub struct CaseTargets<'a> {
    /// Potentials of the line's sections ([`voltages_of`]).
    pub voltages: &'a [Option<Potential>],
    /// Potentials of the other lines' sections.
    pub other_voltages: &'a [Option<Potential>],
    /// The ground surface (of the ground rules naming none).
    pub ground: Option<&'a Terrain>,
    /// The terrain surfaces the ground rules name ([`Rule::surface`]),
    /// by name.
    pub surfaces: &'a [(String, &'a Terrain)],
    /// Classes of each point rule, by rule index (others: ignored).
    pub point_classes: &'a [Vec<u8>],
    /// Feeds the points of the classes asked for to the visitor (called
    /// once, when a point rule applies); `None`: no points.
    #[allow(clippy::type_complexity)]
    pub points:
        Option<&'a mut dyn FnMut(&[u8], &mut dyn FnMut(f64, f64, f64, u8)) -> Result<(), String>>,
    /// The other lines' wires in this weather case.
    pub other_wires: &'a [Wire],
    /// The wire-to-wire checks look at least this far, m (0: their rules'
    /// reach): a check of a working set with its neighbours pulled in
    /// (country server, phase 10) gives its own reach, so that no pair
    /// within a rule's distance is left out however long its wires'
    /// pieces are.
    pub min_reach: f64,
}

/// The terrain surface of ground rule `rule`: the one it names, else the
/// checks' own.
fn ground_of<'a>(
    rule: &Rule,
    ground: Option<&'a Terrain>,
    surfaces: &[(String, &'a Terrain)],
) -> Option<&'a Terrain> {
    match &rule.surface {
        Some(name) => surfaces.iter().find(|(n, _)| n == name).map(|(_, t)| *t),
        None => ground,
    }
}

/// What [`check_case`] did not check in a weather case: the rules it
/// skipped and why (across cases: left out, checked there), the spans
/// without ground under them ([`crate::not_checked::without_ground`]) and
/// those beside which it ends nearer than the rule needs it
/// ([`crate::not_checked::ground_ends_beside`]); of a rule to points the
/// spans beside which the point cloud has places without any, nearer than
/// the rule looks (`gaps`; none: not known, nothing said:
/// [`crate::not_checked::scan_ends_beside`]).
/// `checks` of `rules` as it gave them, against `ground` and `surfaces`,
/// for the wires `of` (others in the checks are targets only); stops with
/// an error when `budget` runs out.
pub fn not_checked<'a>(
    rules: &[Rule],
    checks: impl IntoIterator<Item = &'a RuleCheck>,
    of: &dyn Fn(&Wire) -> bool,
    ground: Option<&Terrain>,
    surfaces: &[(String, &Terrain)],
    gaps: Option<&Gaps>,
    budget: &Budget,
) -> Result<NotChecked, String> {
    not_checked_with(rules, checks, of, ground, surfaces, gaps, None, budget)
}

/// [`not_checked`] with the rules to the ground looked at before, a part of
/// the wires at a time (`grounded`, as given to [`check_case_ahead`]).
#[allow(clippy::too_many_arguments)]
pub fn not_checked_with<'a>(
    rules: &[Rule],
    checks: impl IntoIterator<Item = &'a RuleCheck>,
    of: &dyn Fn(&Wire) -> bool,
    ground: Option<&Terrain>,
    surfaces: &[(String, &Terrain)],
    gaps: Option<&Gaps>,
    grounded: Option<&GroundRules>,
    budget: &Budget,
) -> Result<NotChecked, String> {
    let mut out = NotChecked::default();
    let mut looked: Vec<(&RuleCheck, Vec<SpanWithout>)> = Vec::new();
    for c in checks {
        let rule = &rules[c.rule];
        match &c.outcome {
            Outcome::Skipped(_) if c.no_wire() => {}
            Outcome::Skipped(why) => {
                let why = match why {
                    Skipped::NoGround => Why::no_ground(&rule.surface),
                    Skipped::NoClasses => Why::NoClass,
                    Skipped::NoPoints => Why::NoPoints,
                    Skipped::NoOtherLines => Why::NoOtherLine,
                    Skipped::AcrossCases => continue,
                };
                out.rule(&rule.name, why);
            }
            _ if rule.target == Target::Ground => {
                if let Some(g) = grounded
                    && g.left_out((c.rule, rule), &c.wires, of, &mut out)
                {
                    continue;
                }
                let Some(ground) = ground_of(rule, ground, surfaces) else {
                    continue;
                };
                // The same wires over the same surface as a rule before:
                // its answer.
                let known = looked
                    .iter()
                    .find(|(q, _)| rules[q.rule].surface == rule.surface && q.wires == c.wires)
                    .map(|(_, spans)| spans.clone());
                let wires: Vec<&Wire> = c.wires.iter().filter(|w| of(w)).collect();
                let spans = match known {
                    Some(s) => s,
                    None => crate::not_checked::without_ground(&wires, ground, budget)?,
                };
                out.ground_missing(&rule.name, &spans);
                let needed: Vec<_> = wires
                    .into_iter()
                    .map(|w| (w, crate::reach::ground_needed(rule, w)))
                    .collect();
                let ends = crate::not_checked::ground_ends_beside(&needed, &spans, ground, budget)?;
                out.ground_ends(&rule.name, &ends);
                looked.push((c, spans));
            }
            _ if matches!(rule.target, Target::Points { .. }) => {
                let Some(gaps) = gaps else { continue };
                let wires: Vec<_> = c
                    .wires
                    .iter()
                    .filter(|w| of(w))
                    .map(|w| (w, crate::reach::points_needed(rule, w)))
                    .collect();
                let ends = crate::not_checked::scan_ends_beside(&wires, gaps, budget)?;
                out.scan_ends(&rule.name, &ends);
            }
            _ => {}
        }
    }
    Ok(out)
}

/// The rules of `rules` that none of the weather cases `run` is one of
/// (and the pairs of cases one of which is not run), as not checked.
pub fn cases_not_run<'a>(
    rules: &[Rule],
    run: impl IntoIterator<Item = &'a str> + Clone,
) -> NotChecked {
    let mut out = NotChecked::default();
    // (A rule checked by another calculation: [`crate::calculation::only`].)
    let rules = rules
        .iter()
        .filter(|r| r.cases != [crate::calculation::NO_CASE]);
    let has = |pattern: &str| {
        run.clone()
            .into_iter()
            .any(|c| ohl_core::pattern::matches(pattern, c))
    };
    for r in rules {
        for [a, b] in &r.case_pairs {
            if !(has(a) && has(b)) {
                out.rule(&r.name, Why::NoCasePair(a.clone(), b.clone()));
            }
        }
        if r.case_pairs.is_empty() && !run.clone().into_iter().any(|c| applies(r, c)) {
            out.rule(&r.name, Why::NoCase(r.cases.clone()));
        }
    }
    out
}

/// Checks the `wires` of weather case `case` by every rule that applies
/// to it, in rule order. Wire rules with case pairs are left for the
/// check across cases ([`Skipped::AcrossCases`]).
pub fn check_case(
    rules: &[Rule],
    case: &str,
    wires: &[Wire],
    targets: CaseTargets,
) -> Result<Vec<RuleCheck>, String> {
    check_case_with(rules, case, wires, targets, None)
}

/// The highest wire point of a case: the reaches are worked out at it (a
/// rule's altitude term), so that no target is left out.
pub(crate) fn top_of_case(wires: &[Wire], targets: &CaseTargets) -> f64 {
    crate::checks::top_of(wires.iter().chain(targets.other_wires))
}

/// The reach of every rule of `active`, as the point checks were capped
/// before.
pub(crate) fn reach_of_every(
    rules: &[Rule],
    active: &[usize],
    targets: &CaseTargets,
    top: f64,
) -> f64 {
    active
        .iter()
        .map(|&k| rules[k].reach(targets.voltages, targets.other_voltages, top))
        .fold(0.0, f64::max)
}

/// The reach of a point rule for its wires `parts`: its own (no point
/// beyond it counts: the results are those of the reach of every rule).
pub(crate) fn own_reach(
    rule: &Rule,
    parts: &[Wire],
    targets: &CaseTargets,
    top: f64,
    every: f64,
) -> f64 {
    parts
        .iter()
        .map(|w| w.required(rule).largest() + rule.search_margin)
        .fold(
            rule.reach(targets.voltages, targets.other_voltages, top),
            f64::max,
        )
        .min(every)
}

/// [`check_case`] with the rules to points checked before, a stretch of the
/// points at a time (`pointed`, [`crate::stretches::PointRules::of`] the
/// same rules, case, wires and targets): no point is asked for here.
pub fn check_case_with(
    rules: &[Rule],
    case: &str,
    wires: &[Wire],
    targets: CaseTargets,
    pointed: Option<crate::stretches::PointRules>,
) -> Result<Vec<RuleCheck>, String> {
    check_case_ahead(rules, case, wires, targets, pointed, None)
}

/// [`check_case_with`] with the rules to the ground that name no surface
/// checked before too, a part of the wires at a time (`grounded`,
/// [`GroundRules::of`] the same rules, case and wires): their results are
/// taken out of it. The ground is still to be among the `targets`.
pub fn check_case_ahead(
    rules: &[Rule],
    case: &str,
    wires: &[Wire],
    targets: CaseTargets,
    mut pointed: Option<crate::stretches::PointRules>,
    mut grounded: Option<&mut GroundRules>,
) -> Result<Vec<RuleCheck>, String> {
    let active: Vec<usize> = (0..rules.len())
        .filter(|&k| applies(&rules[k], case))
        .collect();
    // The highest wire point: the reaches at it (a rule's altitude term),
    // so that no target is left out.
    let top = top_of_case(wires, &targets);
    // How far the wire-to-wire checks look: a screen's band, not its
    // 1000 m (2026-10-27).
    let reach = active
        .iter()
        .map(|&k| rules[k].reach_in_plan(targets.voltages, targets.other_voltages, top))
        .fold(targets.min_reach.max(0.0), f64::max);
    let every = reach_of_every(rules, &active, &targets, top);
    let classes = |k: usize| targets.point_classes.get(k).map_or(&[][..], Vec::as_slice);
    let mut out: Vec<RuleCheck> = Vec::new();
    let mut sets: Vec<Option<WireSet>> = Vec::new();
    for &k in &active {
        let rule = &rules[k];
        let (parts, outcome) = if !rule.case_pairs.is_empty() {
            (Vec::new(), Some(Outcome::Skipped(Skipped::AcrossCases)))
        } else {
            let parts = checked_parts(rule, wires);
            let skipped = match &rule.target {
                Target::Ground if ground_of(rule, targets.ground, targets.surfaces).is_none() => {
                    Some(Skipped::NoGround)
                }
                Target::Points { .. } if classes(k).is_empty() => Some(Skipped::NoClasses),
                Target::Points { .. } if targets.points.is_none() && pointed.is_none() => {
                    Some(Skipped::NoPoints)
                }
                Target::OtherLines if targets.other_wires.is_empty() => Some(Skipped::NoOtherLines),
                _ => None,
            };
            (parts, skipped.map(Outcome::Skipped))
        };
        sets.push(match rule.target {
            _ if outcome.is_some() => None,
            Target::Points { .. } if pointed.is_some() => None,
            // A point rule: its segments listed as far in plan as a point
            // counts ([`crate::checks::plan_reach`]).
            Target::Points { .. } => {
                let own = own_reach(rule, &parts, &targets, top, every);
                let plan: Vec<f64> = parts
                    .iter()
                    .map(|w| crate::checks::plan_reach(rule, w, own, [true, true]))
                    .collect();
                Some(WireSet::within(parts.clone(), own, None, &plan))
            }
            Target::SameLine { .. } => Some(WireSet::new(parts.clone(), reach)),
            _ => None,
        });
        out.push(RuleCheck {
            rule: k,
            wires: parts,
            // Filled in below.
            outcome: outcome.unwrap_or(Outcome::Wires(Vec::new())),
        });
    }
    let checked = |c: &RuleCheck| !matches!(c.outcome, Outcome::Skipped(_));

    // Point rules: one pass over the points for all of them.
    let mut point_checks: Vec<Option<PointCheck>> = out
        .iter()
        .zip(&sets)
        .map(|(c, set)| {
            let rule = &rules[c.rule];
            (pointed.is_none() && checked(c) && matches!(rule.target, Target::Points { .. }))
                .then(|| PointCheck::new(rule, classes(c.rule), set.as_ref().expect("indexed")))
        })
        .collect();
    if let Some(feed) = targets.points
        && point_checks.iter().any(Option::is_some)
    {
        let mut wanted = [false; 256];
        for (c, _) in out.iter().zip(&point_checks).filter(|(_, p)| p.is_some()) {
            for &class in classes(c.rule) {
                wanted[class as usize] = true;
            }
        }
        let wanted: Vec<u8> = (0..=255u8).filter(|c| wanted[*c as usize]).collect();
        // On every core, to the bit as one point after another
        // (2026-12-27).
        crate::point_blocks::check_points(&mut point_checks, &sets, &mut |visit| {
            feed(&wanted, visit)
        })?;
    }

    let other_set = (!targets.other_wires.is_empty())
        .then(|| WireSet::new(targets.other_wires.to_vec(), reach));
    for (n, c) in out.iter_mut().enumerate() {
        if !checked(c) {
            continue;
        }
        let rule = &rules[c.rule];
        c.outcome = match &rule.target {
            Target::Ground => {
                Outcome::Wires(match grounded.as_mut().and_then(|g| g.take(c.rule)) {
                    Some(found) => found,
                    None => ground_check(
                        rule,
                        &c.wires,
                        ground_of(rule, targets.ground, targets.surfaces).expect("checked above"),
                    ),
                })
            }
            Target::Points { .. } => Outcome::Wires(match &mut pointed {
                Some(p) => p.take(c.rule).expect("the same rules"),
                None => point_checks[n].take().expect("built above").results,
            }),
            Target::SameLine { include_same_phase } => Outcome::Pairs(wire_pairs(
                rule,
                &c.wires,
                sets[n].as_ref().expect("indexed"),
                PairMode::SameLine {
                    include_same_phase: *include_same_phase,
                },
            )),
            Target::OtherLines => Outcome::Pairs(wire_pairs(
                rule,
                &c.wires,
                other_set.as_ref().expect("checked above"),
                PairMode::OtherLines,
            )),
        };
    }
    Ok(out)
}

/// A wire rule with case pairs checked across two weather cases: the
/// rule's wires (its parts, exclusion zones left out) in the first case
/// against those in the second.
#[derive(Debug, Clone, PartialEq)]
pub struct CasePairCheck {
    /// Index of the rule.
    pub rule: usize,
    /// The first case (index in the cases given).
    pub first: usize,
    /// The second case (index in the cases given).
    pub second: usize,
    /// The rule's parts of the wires in the first case.
    pub wires: Vec<Wire>,
    /// The rule's parts of the wires in the second case.
    pub others: Vec<Wire>,
    /// The pairs found: `a` indexes [`CasePairCheck::wires`], `b`
    /// [`CasePairCheck::others`].
    pub pairs: Vec<PairResult>,
}

/// The rules between the wires of this line with case pairs
/// (`case_pairs`, [`Skipped::AcrossCases`] in [`check_case`]): for each
/// pair `[first, second]` (names, `*` `?` wildcards), every case of
/// `cases` (name, its wires) matching the first against every one
/// matching the second — the first wire in the first case, the second in
/// the second, every ordered pair but a wire with itself, connected wires
/// and (unless the rule asks) the same circuit and phase
/// ([`PairMode::SameLineOtherCase`]), as `ohl line --weather` does. Rules
/// to other lines are not checked here. A pair naming no case of `cases`
/// gives nothing (the caller says so).
pub fn check_case_pairs(
    rules: &[Rule],
    cases: &[(&str, &[Wire])],
    voltages: &[Option<Potential>],
) -> Vec<CasePairCheck> {
    let paired: Vec<usize> = (0..rules.len())
        .filter(|&k| {
            !rules[k].case_pairs.is_empty() && matches!(rules[k].target, Target::SameLine { .. })
        })
        .collect();
    // How far the wire-to-wire checks look, as in a case (at the highest
    // wire point of every case).
    let top = crate::checks::top_of(cases.iter().flat_map(|(_, w)| w.iter()));
    let reach = paired
        .iter()
        .map(|&k| rules[k].reach_in_plan(voltages, &[], top))
        .fold(0.0, f64::max);
    let matching = |pattern: &str| -> Vec<usize> {
        (0..cases.len())
            .filter(|&c| ohl_core::pattern::matches(pattern, cases[c].0))
            .collect()
    };
    let mut out = Vec::new();
    for k in paired {
        let rule = &rules[k];
        let Target::SameLine { include_same_phase } = rule.target else {
            continue;
        };
        for [first, second] in &rule.case_pairs {
            for a in matching(first) {
                for b in matching(second) {
                    let wires = checked_parts(rule, cases[a].1);
                    let set = WireSet::new(checked_parts(rule, cases[b].1), reach);
                    let pairs = wire_pairs(
                        rule,
                        &wires,
                        &set,
                        PairMode::SameLineOtherCase { include_same_phase },
                    );
                    out.push(CasePairCheck {
                        rule: k,
                        first: a,
                        second: b,
                        wires,
                        others: set.wires,
                        pairs,
                    });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::envelope::Envelope;
    use crate::rules::RuleSet;

    /// A straight wire of section `section`, phase `phase`, 100 m along x
    /// at `y`, height `z`.
    fn wire(section: &str, phase: &str, y: f64, z: f64) -> Wire {
        Wire {
            section: section.into(),
            span: 0,
            circuit: "c".into(),
            phase: phase.into(),
            points: (0..=50).map(|k| [2.0 * k as f64, y, z]).collect(),
            ends: vec![],
            potential: None,
            bundle: vec![],
            surface_radius: 0.0,
            polyline_error: 0.0,
            other_shape: false,
            under: None,
        }
    }

    /// Phase A over phase B, 2 m across and 6 m apart in height; in "ice"
    /// every wire 3 m lower (the drop of an iced wire, invented).
    fn wires(case: &str) -> Vec<Wire> {
        let drop = if case == "ice" { 3.0 } else { 0.0 };
        vec![
            wire("A", "L1", 0.0, 20.0 - drop),
            wire("B", "L2", 2.0, 14.0 - drop),
        ]
    }

    fn targets<'a>() -> CaseTargets<'a> {
        CaseTargets {
            voltages: &[],
            other_voltages: &[],
            ground: None,
            surfaces: &[],
            point_classes: &[],
            points: None,
            other_wires: &[],
            min_reach: 0.0,
        }
    }

    /// The example line has two sections of 220 kV on "Example 1", one on
    /// "Branch" and a jumper between the two circuits.
    #[test]
    fn a_rule_applies_to_the_wires_checked() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut line =
            Line::load(&root.join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap();
        let whole = CheckScope::default();
        let any = |line: &Line, check: &CheckScope, of: Option<&BTreeSet<String>>, kv: &[f64]| {
            let wires = WiresChecked::of(line, check, of);
            [Wires::Both, Wires::Sections, Wires::Jumpers].map(|w| wires.any(kv, w))
        };
        assert_eq!(any(&line, &whole, None, &[]), [true; 3]);
        assert_eq!(any(&line, &whole, None, &[110.0, 220.0]), [true; 3]);
        assert_eq!(any(&line, &whole, None, &[110.0]), [false; 3]);
        assert_eq!(any(&line, &whole, None, &[0.0]), [false; 3]);
        let spans = WiresChecked::of(&line, &whole, None).spans_only();
        assert!(!spans.any(&[], Wires::Jumpers) && spans.any(&[220.0], Wires::Both));
        // S1, and with it the branch over the jumper, earthed: 220 kV on S2
        // alone; the jumper counts with either of its ends.
        line.sections
            .iter_mut()
            .find(|s| s.id == "S1")
            .unwrap()
            .system = None;
        let of = |id: &str| BTreeSet::from([id.to_owned()]);
        assert_eq!(
            any(&line, &whole, Some(&of("S2")), &[220.0]),
            [true, true, false]
        );
        assert!(!any(&line, &whole, Some(&of("S3")), &[220.0])[1]);
        assert_eq!(any(&line, &whole, Some(&of("S3")), &[0.0]), [true; 3]);
        assert_eq!(any(&line, &whole, Some(&of("S1")), &[0.0]), [true; 3]);
        assert!(!any(&line, &whole, Some(&of("S2")), &[])[2]);
        let branch = CheckScope {
            circuits: vec!["Branch".into()],
            ..Default::default()
        };
        assert!(!any(&line, &branch, None, &[220.0])[1]);
    }

    /// A rule that takes none of the wires lacks nothing: no "not checked"
    /// for its ground or points.
    #[test]
    fn a_rule_without_a_wire_lacks_nothing() {
        let run = |voltages: &str| {
            let rules = RuleSet::parse(&format!(
                "[[rule]]\nname = \"G\"\ntarget = \"ground\"\nvertical = \"8 m\"\n\
                 voltages = [{voltages}]\n\
                 [[rule]]\nname = \"P\"\ntarget = \"points\"\nclasses = [5]\n\
                 radial = \"5 m\"\nvoltages = [{voltages}]\n"
            ))
            .unwrap()
            .rules;
            let checks = check_case(&rules, "still", &wires("still"), targets()).unwrap();
            let none: Vec<bool> = checks.iter().map(RuleCheck::no_wire).collect();
            let not =
                not_checked(&rules, &checks, &|_| true, None, &[], None, &Budget::new()).unwrap();
            (none, not.entries().len())
        };
        assert_eq!(run("0"), (vec![false, false], 2));
        assert_eq!(run("110"), (vec![true, true], 0));
        assert_eq!(
            no_wire("P", Wires::Both, &[110.0]),
            "\"P\": no wire of 110 kV"
        );
    }

    /// Several weather cases: each checked as one case (the same results
    /// as checking it alone), the envelope keeping per wire pair the
    /// lowest clearance with the case that governs it.
    #[test]
    fn every_case_of_the_rules_and_their_envelope() {
        let set = RuleSet::parse(
            "[[rule]]\nname = \"pp\"\ntarget = \"same_line\"\nradial = 7.0\n\
             [[rule]]\nname = \"hot only\"\ntarget = \"same_line\"\nradial = 9.0\ncases = [\"hot\"]",
        )
        .unwrap();
        let mut env = Envelope::default();
        let mut alone = Vec::new();
        for case in ["cold", "hot"] {
            let w = wires(case);
            let checks = check_case(&set.rules, case, &w, targets()).unwrap();
            // A rule applies only in its cases.
            assert_eq!(checks.len(), if case == "hot" { 2 } else { 1 });
            for c in &checks {
                let Outcome::Pairs(pairs) = &c.outcome else {
                    panic!("{c:?}")
                };
                for p in pairs {
                    env.add(
                        c.rule,
                        case,
                        &c.wires[p.a].section,
                        Some(&c.wires[p.b].section),
                        &p.result,
                    );
                }
            }
            alone.push(checks);
        }
        // The same as one case at a time.
        assert_eq!(
            check_case(&set.rules, "cold", &wires("cold"), targets()).unwrap(),
            alone[0]
        );
        let d = 2.0f64.hypot(6.0);
        let e = env.violations(0);
        assert_eq!(e.len(), 1);
        let (hit, case) = e[0].radial.as_ref().unwrap();
        assert!((hit.distance - d).abs() < 1e-9, "{}", hit.distance);
        // Both cases alike: the first one keeps it.
        assert_eq!(case, "cold");
        assert_eq!(e[0].violated_in.iter().collect::<Vec<_>>(), ["cold", "hot"]);
        assert_eq!(
            env.violations(1)[0].violated_in.iter().collect::<Vec<_>>(),
            ["hot"]
        );
    }

    /// A rule with a case pair: skipped by each case, checked across
    /// them — the iced upper wire over the cold lower one is 3 m nearer
    /// than in either case alone; a pair naming no case run gives nothing.
    #[test]
    fn case_pairs_check_one_case_against_another() {
        let set = RuleSet::parse(
            "[[rule]]\nname = \"ice over cold\"\ntarget = \"same_line\"\nradial = 5.0\n\
             case_pairs = [[\"ice\", \"cold\"], [\"wind\", \"cold\"]]",
        )
        .unwrap();
        let (ice, cold) = (wires("ice"), wires("cold"));
        let one = check_case(&set.rules, "ice", &ice, targets()).unwrap();
        assert_eq!(one[0].outcome, Outcome::Skipped(Skipped::AcrossCases));
        let cases: Vec<(&str, &[Wire])> = vec![("cold", &cold), ("ice", &ice)];
        let found = check_case_pairs(&set.rules, &cases, &[]);
        // Only [ice, cold]: no case "wind".
        assert_eq!(found.len(), 1);
        let c = &found[0];
        assert_eq!((c.rule, c.first, c.second), (0, 1, 0));
        // A (iced, z 17) to B (cold, z 14): 2 m across, 3 m down; B (iced,
        // z 11) to A (cold, z 20): 9 m down.
        let mut d: Vec<f64> = c
            .pairs
            .iter()
            .map(|p| p.result.radial.unwrap().distance)
            .collect();
        d.sort_by(f64::total_cmp);
        assert!((d[0] - 2.0f64.hypot(3.0)).abs() < 1e-9, "{d:?}");
        assert!(c.pairs.iter().any(|p| p.result.violates()));
        // Each case alone keeps 6.3 m: no violation without the pair.
        assert!(2.0f64.hypot(6.0) > 5.0);
    }
}
