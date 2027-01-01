// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Structure checks: how much of its capacity each structure uses in each
//! load case (its type's `[capacity]`, see `ohl_structures::structures`).
//!
//! - **Method 1, allowable spans**: the structure's wind span (half the sum
//!   of the adjacent spans) and weight span (the wires' vertical load at
//!   the attachments, without the insulators, over their vertical load per
//!   metre, each span's own (`weight_span_of`) — the distance between the low points of the adjacent spans for
//!   a catenary; negative under uplift) of each conductor position, both
//!   sides summed: one attachment (a suspension point, a line end), or a
//!   dead-end's back and ahead strings — separate attachments of the
//!   structure joined by a jumper between two section ends there. The
//!   largest wind span and the largest and smallest weight span over the
//!   positions are taken against the type's allowable spans at the
//!   structure's line angle. Usage: the largest of wind span / allowable
//!   and weight span / allowable; a weight span below the minimum (uplift)
//!   is 100 % plus the shortfall over the allowable weight span; a line
//!   angle beyond the type's last one fails outright. The strength factor
//!   does not apply (allowable spans are the type's design spans).
//! - **Method 2, allowable loads** (load trees): at every attachment the
//!   type gives, the factored loads in the structure's axes (summed over a
//!   V-string's legs) against the allowable loads times the load case's
//!   strength factor; per direction, or added up with a linear
//!   interaction. Usage: the largest over the attachments.
//! - **Finite elements** (`fe`): the type's structure model (its members
//!   when it is a full design, or `model = "….ohlfe"`) solved with the factored attachment loads (and its
//!   members' weight times the vertical factor, and the wind on members
//!   whose section comes from the section library); usage: the member
//!   using most of its capacity times the strength factor
//!   ([`ohl_structures_fe`]).
//! - **Pole** (`pole`): the type's pole (`pole = "id"`): the bending
//!   moment of the factored loads at the type's attachment points and of
//!   the wind on the pole, P-Delta amplified, against the strength factor
//!   times the moment capacity along the pole.
//!
//! A structure's usage is the largest of its checks; a structure without
//! a type or a type with nothing to check against is listed, not checked.
//! A structure whose loads in a case miss a wire that did not solve
//! ([`crate::CaseLoads::missing`]) is **incomplete** in that case: its
//! checks are computed from the loads there are (nothing made up) and
//! marked ([`Check::incomplete`], [`StructureUsage::missing`],
//! [`UsageStatus::Incomplete`]) — never a plain pass.
//!
//! A finite-element check whose tension-only members did not settle even
//! with their ties split (the solver's last resort: kept active as
//! trusses, [`ohl_structures_fe::Solution::kept_active`])
//! is **approximate** ([`Check::approximate`], [`UsageStatus::Approximate`]):
//! its usage is computed and shown, marked so — never a plain pass.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use ohl_document::limit::{pair, pair_by, pair_least, percent};
use ohl_line::Line;
use ohl_structures::{Interaction, StructureLibrary};
use ohl_weather::WeatherCase;

use crate::CaseLoads;

/// Said in what governs the allowable spans and loads of a type with
/// equipment and nothing else that checks it.
const EQUIPMENT_LEFT_OUT: &str = " [not on the safe side: the equipment on the structure is not \
     in the allowable spans and loads: its weight, wind, ice and snow are not checked, so it can \
     carry more than allowed; give the type its members or its pole, or allowable values that \
     allow for the equipment]";

/// Which method a check is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// Allowable spans (Method 1).
    Spans,
    /// Allowable loads at the attachments (Method 2).
    Loads,
    /// The type's finite-element model.
    Fe,
    /// The type's pole.
    Pole,
}

impl Method {
    /// Name in reports.
    pub fn as_str(self) -> &'static str {
        match self {
            Method::Spans => "spans",
            Method::Loads => "loads",
            Method::Fe => "fe",
            Method::Pole => "pole",
        }
    }
}

/// One check of a structure in one load case.
#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    /// Which method.
    pub method: Method,
    /// Share of the capacity used (1 = 100 %; infinite: not allowed at all,
    /// e.g. a line angle beyond the type's).
    pub usage: f64,
    /// What governs, in words (e.g. "weight span 640 m of 600 m").
    pub governs: String,
    /// Computed from incomplete loads: a section or jumper at the
    /// structure did not solve in this case ([`StructureUsage::missing`]),
    /// so the usage may be too low.
    pub incomplete: bool,
    /// Approximate: the finite-element solve kept tension-only members
    /// active because their set did not settle (the solver's last resort,
    /// [`ohl_structures_fe::Solution::kept_active`]).
    pub approximate: bool,
    /// The members whose check is not on the safe side (part of it not
    /// done: [`ohl_structures_fe::check::NOT_SAFE`]; 2026-11-08): with
    /// any, the structure never passes plainly.
    pub not_safe: usize,
}

/// What a structure's checks in one load case come to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsageStatus {
    /// Nothing to check against (no type, no capacity).
    NotChecked,
    /// A wire at the structure did not solve: its loads are incomplete
    /// and the checks cannot pass (whatever their usage).
    Incomplete,
    /// A check is approximate ([`Check::approximate`]: tension-only
    /// members kept active because their set did not settle): not a plain
    /// pass (whatever its usage).
    Approximate,
    /// Within its capacity, but part of a member's check not done
    /// ([`Check::not_safe`]) or something left out, as a note says
    /// ([`StructureUsage::noted`]): not a pass (2026-11-08, notes since
    /// 2026-12-21).
    NotSafe,
    /// Every check within its capacity (100 % or less).
    Pass,
    /// A check over 100 %.
    Over,
}

impl UsageStatus {
    /// How bad it is, for the worst of several cases: a pass 0, over 5.
    fn rank(self) -> u8 {
        match self {
            Self::Pass => 0,
            Self::NotChecked => 1,
            Self::Approximate => 2,
            Self::NotSafe => 3,
            Self::Incomplete => 4,
            Self::Over => 5,
        }
    }

    /// In words.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotChecked => "not checked",
            Self::Incomplete => "incomplete",
            Self::Approximate => "approximate",
            Self::NotSafe => "not all checked",
            Self::Pass => "pass",
            Self::Over => "over",
        }
    }
}

/// A structure in one load case.
#[derive(Debug, Clone, PartialEq)]
pub struct StructureUsage {
    /// Structure id.
    pub structure: String,
    /// Its type, if it has one.
    pub structure_type: Option<String>,
    /// Line angle, degrees (the largest of its routes, either way).
    pub line_angle_deg: f64,
    /// Wind span, m: the largest over the conductor positions.
    pub wind_span: f64,
    /// Weight span, m: smallest and largest over the conductor positions
    /// and, with a broken wire in every span or at calculation level 3 and
    /// 4, over every solve of the case (none: no wire load found).
    pub weight_span: Option<[f64; 2]>,
    /// Method 1, when the type gives allowable spans.
    pub spans: Option<Check>,
    /// Method 2, when the type gives allowable loads.
    pub loads: Option<Check>,
    /// The finite-element check, when the type names a model.
    pub fe: Option<Check>,
    /// The pole check, when the type names a pole.
    pub pole: Option<Check>,
    /// Why something is not checked.
    pub notes: Vec<String>,
    /// How many of the notes say something was left out that can make a
    /// usage too low ([`marks`]: NOT ON THE SAFE SIDE, NOT CHECKED): with
    /// any, the structure never passes plainly (2026-12-21; before, only a
    /// mark on a member did).
    pub noted: usize,
    /// The sections and jumpers at the structure that did not solve in
    /// this case: their forces are missing from its loads, and its checks
    /// are incomplete.
    pub missing: Vec<crate::MissingWire>,
    /// The parameter set, or the combination of sets, its loads and usage
    /// here are under, in words, where it is the larger and so kept
    /// ([`crate::parameter_sets::keep_worst`],
    /// [`crate::each_set::keep_worst`], 2026-12-26); none: each section
    /// under its own route's parameters.
    pub under: Option<String>,
    /// The load cases of its set not in the line's load case library
    /// ([`crate::UnknownCases`], 2026-11-14): it is not checked in them, so
    /// it is never a pass — its usage in the cases it takes is still
    /// shown.
    pub unknown_cases: Vec<String>,
}

impl StructureUsage {
    /// The governing check (the largest usage).
    pub fn governing(&self) -> Option<&Check> {
        [
            self.spans.as_ref(),
            self.loads.as_ref(),
            self.fe.as_ref(),
            self.pole.as_ref(),
        ]
        .into_iter()
        .flatten()
        .max_by(|a, b| ohl_structures_fe::check::usage_order(a.usage, b.usage))
    }

    /// Whether its loads miss a wire that did not solve.
    pub fn is_incomplete(&self) -> bool {
        !self.missing.is_empty()
    }

    /// How many members' checks are not on the safe side
    /// ([`Check::not_safe`]).
    pub fn not_safe(&self) -> usize {
        [&self.spans, &self.loads, &self.fe, &self.pole]
            .into_iter()
            .flatten()
            .map(|c| c.not_safe)
            .sum()
    }

    /// Whether a check is approximate ([`Check::approximate`]).
    pub fn is_approximate(&self) -> bool {
        [&self.spans, &self.loads, &self.fe, &self.pole]
            .into_iter()
            .flatten()
            .any(|c| c.approximate)
    }

    /// What its checks come to: incomplete whenever a wire is missing
    /// (even with no check, or one over 100 %: the loads are not all
    /// there), else not checked when its set names a case not in the
    /// library (2026-11-14), else over when a check that is not approximate
    /// is (2026-12-24; before, approximate), else approximate when a check
    /// is, else not checked, over or pass.
    pub fn status(&self) -> UsageStatus {
        if self.is_incomplete() {
            return UsageStatus::Incomplete;
        }
        if !self.unknown_cases.is_empty() {
            return UsageStatus::NotChecked;
        }
        let over = [&self.spans, &self.loads, &self.fe, &self.pole]
            .into_iter()
            .flatten()
            .filter(|c| !c.approximate)
            .any(|c| {
                ohl_structures_fe::check::classify_usage(c.usage)
                    == ohl_structures_fe::check::UsageClass::Over
            });
        if over {
            return UsageStatus::Over;
        }
        if self.is_approximate() {
            return UsageStatus::Approximate;
        }
        match self.governing() {
            None => UsageStatus::NotChecked,
            // A usage that is not a number never passes.
            Some(g) => match ohl_structures_fe::check::classify_usage(g.usage) {
                ohl_structures_fe::check::UsageClass::Over => UsageStatus::Over,
                _ if self.not_safe() > 0 || self.noted > 0 => UsageStatus::NotSafe,
                _ => UsageStatus::Pass,
            },
        }
    }

    /// The notes saying what was left out ([`marks`]).
    pub fn left_out(&self) -> impl Iterator<Item = &str> {
        self.notes.iter().map(String::as_str).filter(|n| marks(n))
    }

    /// Why it is no plain pass though within its capacity
    /// ([`UsageStatus::NotSafe`]), in words (empty when nothing is marked).
    pub fn not_safe_text(&self) -> String {
        let mut why = Vec::new();
        if self.not_safe() > 0 {
            why.push(format!(
                "{} check(s) not on the safe side (part of them not done)",
                self.not_safe()
            ));
        }
        why.extend(self.left_out().map(str::to_owned));
        if why.is_empty() {
            return String::new();
        }
        format!("not all checked: {}", why.join("; "))
    }

    /// The missing wires in words: `incomplete: section S12 not solved
    /// (reason); …` (empty when complete).
    pub fn incomplete_text(&self) -> String {
        if self.missing.is_empty() {
            return String::new();
        }
        format!(
            "incomplete: {}",
            self.missing
                .iter()
                .map(crate::MissingWire::describe)
                .collect::<Vec<_>>()
                .join("; ")
        )
    }

    /// The approximate checks in words: `approximate: fe (tension-only
    /// members kept active, set did not settle)` (empty when none is).
    pub fn approximate_text(&self) -> String {
        if self.fe.as_ref().is_some_and(|c| c.approximate) {
            APPROXIMATE_FE.to_owned()
        } else {
            String::new()
        }
    }

    /// The missing wires, short: `not checked: S12 not solved`; and the
    /// cases of its set not in the library: `not checked: ice ULS not in
    /// the library` (empty when complete and every case of its set is
    /// there).
    pub fn not_checked_text(&self) -> String {
        let mut why: Vec<String> = self.missing.iter().map(crate::MissingWire::short).collect();
        if !self.unknown_cases.is_empty() {
            why.push(format!(
                "{} not in the library",
                self.unknown_cases.join(", ")
            ));
        }
        if why.is_empty() {
            return String::new();
        }
        format!("not checked: {}", why.join(", "))
    }
}

/// [`StructureUsage::approximate_text`] of an approximate finite-element
/// check.
pub const APPROXIMATE_FE: &str =
    "approximate: fe (tension-only members kept active, set did not settle)";

/// Whether a note says something was left out that can make a usage too
/// low, or was not checked: the words that make a note red in every report
/// and window ([`ohl_document::is_warning`]; before 2026-12-26, not a bare
/// `NOT CHECKED` or `NOT ALL CHECKED`, which passed plainly).
pub fn marks(note: &str) -> bool {
    ohl_document::is_warning(note)
}

/// What a structure comes to over every load case: the governing case
/// alone (the most used) hides what another case marks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Overall<'a> {
    /// The worst status of its cases.
    pub status: UsageStatus,
    /// The cases having it.
    pub cases: Vec<&'a str>,
}

/// Every structure's [`Overall`] over `cases` (2026-12-21: before, the
/// governing view took the governing case's own status, so a mark in a
/// case using less was lost).
pub fn over_the_cases(cases: &[CaseUsage]) -> BTreeMap<&str, Overall<'_>> {
    let mut out: BTreeMap<&str, Overall> = BTreeMap::new();
    for c in cases {
        for s in &c.structures {
            let status = s.status();
            match out.entry(s.structure.as_str()) {
                std::collections::btree_map::Entry::Vacant(e) => {
                    e.insert(Overall {
                        status,
                        cases: vec![c.case.as_str()],
                    });
                }
                std::collections::btree_map::Entry::Occupied(mut e) => {
                    let e = e.get_mut();
                    match status.rank().cmp(&e.status.rank()) {
                        std::cmp::Ordering::Greater => {
                            e.status = status;
                            e.cases = vec![c.case.as_str()];
                        }
                        std::cmp::Ordering::Equal => e.cases.push(c.case.as_str()),
                        std::cmp::Ordering::Less => {}
                    }
                }
            }
        }
    }
    out
}

/// The structures in one load case.
#[derive(Debug, Clone, PartialEq)]
pub struct CaseUsage {
    /// Load case name.
    pub case: String,
    /// Every structure with loads in this case, and the structures that
    /// take no load case (not checked, saying so).
    pub structures: Vec<StructureUsage>,
}

/// A wire end: (structure, set).
pub(crate) type Key = (String, u32);

/// The loads at one point of a structure in one load case.
#[derive(Default)]
struct AtPoint {
    /// Factored, structure axes, N.
    factored: [f64; 3],
    /// The moment of the factored loads acting away from the point (a
    /// post insulator's: [`crate::AttachmentLoad::lever`]) about it,
    /// structure axes (right, ahead, up), N·m.
    moment: [f64; 3],
    /// The spans pulling there.
    spans: Vec<crate::SpanVertical>,
    /// The sets of the wires hanging there.
    sets: Vec<u32>,
}

/// One span's part of the wind span or of the weight span of a conductor
/// position ([`PositionSpans`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpanPart<'a> {
    /// The section.
    pub section: &'a str,
    /// The span in it (0 = its first).
    pub span: usize,
    /// Its part, m (a weight span's negative: it pulls up).
    pub metres: f64,
}

/// The weight span of a conductor position in one solve of a load case
/// (`weight_span_of`): its parts and [`Self::rest`] added up are
/// [`Self::total`].
#[derive(Debug, Clone, PartialEq)]
pub struct WeightSpan<'a> {
    /// The solve in words (`span 3 broken`, `level 3`; empty: the case's
    /// only one).
    pub solve: &'a str,
    /// Each span's part.
    pub parts: Vec<SpanPart<'a>>,
    /// What no span carries (jumpers, hanging weights), as metres of
    /// span: the least and the largest it can be.
    pub rest: [f64; 2],
    /// The weight span: the least and the largest it can be.
    pub total: [f64; 2],
}

/// The wind span and the weight span of one conductor position of a
/// structure in a load case, by span: what Method 1 takes the largest and
/// the least of ([`StructureUsage::wind_span`],
/// [`StructureUsage::weight_span`]).
#[derive(Debug, Clone, PartialEq)]
pub struct PositionSpans<'a> {
    /// Its wire sets (a dead end's back and ahead ones are one position).
    pub sets: Vec<u32>,
    /// Each span's part of the wind span: half its length, times its local
    /// wind factor and the load case's own on it.
    pub wind: Vec<SpanPart<'a>>,
    /// The wind span, m.
    pub wind_span: f64,
    /// The weight span in each solve of the case (empty: no wire load
    /// found).
    pub weight: Vec<WeightSpan<'a>>,
}

/// Half the horizontal spans of one section next to a wire end, m (none:
/// no span on that side); each times its local wind factor (roadmap O15:
/// the wind it takes is the case's times it).
struct HalfSpans<'a> {
    section: &'a str,
    /// The section's point there: the span before it is `point − 1`, the
    /// one after it `point`.
    point: usize,
    back: Option<f64>,
    ahead: Option<f64>,
}

impl<'a> HalfSpans<'a> {
    /// Their parts of the wind span in a load case (back, ahead): each
    /// times the case's own wind factor `of(section, span)` on it.
    fn parts(&self, of: impl Fn(&str, usize) -> f64) -> [Option<SpanPart<'a>>; 2] {
        let part = |half: f64, span: usize| SpanPart {
            section: self.section,
            span,
            metres: half * of(self.section, span),
        };
        [
            self.back
                .zip(self.point.checked_sub(1))
                .map(|(half, span)| part(half, span)),
            self.ahead.map(|half| part(half, self.point)),
        ]
    }
}

/// [`HalfSpans`] of the sections through each wire end, by (structure,
/// set).
fn wind_spans(line: &Line) -> BTreeMap<Key, Vec<HalfSpans<'_>>> {
    let mut out: BTreeMap<Key, Vec<HalfSpans>> = BTreeMap::new();
    for s in &line.sections {
        let at: Vec<Option<[f64; 3]>> = s
            .points
            .iter()
            .map(|p| line.wire_point(p).map(|w| w.position))
            .collect();
        let half = |a: Option<[f64; 3]>, b: Option<[f64; 3]>| match (a, b) {
            (Some(a), Some(b)) => 0.5 * (b[0] - a[0]).hypot(b[1] - a[1]),
            _ => 0.0,
        };
        for (k, p) in s.points.iter().enumerate() {
            let back = (k > 0).then(|| half(at[k - 1], at[k]) * s.wind_factor(k - 1));
            let ahead = at.get(k + 1).map(|&b| half(at[k], b) * s.wind_factor(k));
            out.entry((p.structure.clone(), p.set))
                .or_default()
                .push(HalfSpans {
                    section: &s.id,
                    point: k,
                    back,
                    ahead,
                });
        }
    }
    out
}

/// The conductor position of each wire end: the wire ends of a structure
/// joined by a jumper at that structure whose two ends both end a section
/// (a dead-end's back and ahead strain strings), or hanging on the same
/// strings (a TAK), are one position, keyed by the smallest of them; every
/// other end is its own position. A jumper from a section's end to a point
/// in another section's middle (a tee-off to a suspension point) joins
/// nothing: the branch is another conductor position. Ends not listed are
/// their own position.
pub(crate) fn positions(line: &Line) -> BTreeMap<Key, Key> {
    let key = |p: &ohl_line::SectionPoint| (p.structure.clone(), p.set);
    let ends: std::collections::BTreeSet<Key> = line
        .sections
        .iter()
        .flat_map(|s| [s.points.first(), s.points.last()])
        .flatten()
        .map(key)
        .collect();
    let mut out: BTreeMap<Key, Key> = BTreeMap::new();
    let root = |out: &BTreeMap<Key, Key>, mut k: Key| {
        while let Some(next) = out.get(&k).filter(|n| **n != k) {
            k = next.clone();
        }
        k
    };
    let join = |out: &mut BTreeMap<Key, Key>, a: Key, b: Key| {
        let (ra, rb) = (root(out, a), root(out, b));
        let (lo, hi) = if ra <= rb { (ra, rb) } else { (rb, ra) };
        out.insert(hi, lo.clone());
        out.entry(lo.clone()).or_insert(lo);
    };
    for j in &line.jumpers {
        let (Some(a), Some(b)) = (j.from.point().map(key), j.to.point().map(key)) else {
            continue;
        };
        if a.0 != b.0 || a == b || !ends.contains(&a) || !ends.contains(&b) {
            continue;
        }
        join(&mut out, a, b);
    }
    // Wire ends on the same strings.
    for s in &line.structures {
        for w in s.wires.iter().filter(|w| w.set.is_some()) {
            let sets: Vec<u32> = s
                .component(&w.label)
                .wires
                .iter()
                .filter_map(|&i| s.wires[i].set)
                .collect();
            for pair in sets.windows(2) {
                join(&mut out, (s.id.clone(), pair[0]), (s.id.clone(), pair[1]));
            }
        }
    }
    let keys: Vec<Key> = out.keys().cloned().collect();
    for k in keys {
        let r = root(&out, k.clone());
        out.insert(k, r);
    }
    out
}

/// The largest line angle of each structure over the routes through it,
/// degrees.
fn line_angles(line: &Line) -> BTreeMap<String, f64> {
    let mut out: BTreeMap<String, f64> = BTreeMap::new();
    for r in line.alignment_views() {
        for s in r.stations(line).unwrap_or_default() {
            let a = out.entry(s.structure).or_default();
            *a = a.max(s.line_angle_deg.abs());
        }
    }
    out
}

/// The loads of one solve of a case ([`CaseLoads::check_variants`]).
struct Solve<'a> {
    /// In words (`span 3 broken`, `level 3`; empty: the case's only one).
    words: String,
    /// Its loads at the points of each structure.
    at: BTreeMap<&'a str, Vec<&'a crate::AttachmentLoad>>,
}

/// Every solve of case `r`.
fn solves(r: &CaseLoads) -> Vec<Solve<'_>> {
    r.check_variants()
        .into_iter()
        .map(|v| {
            let mut at: BTreeMap<&str, Vec<&crate::AttachmentLoad>> = BTreeMap::new();
            for l in v.loads.iter().filter(|l| !l.point.is_empty()) {
                at.entry(l.structure.as_str()).or_default().push(l);
            }
            Solve { words: v.words, at }
        })
        .collect()
}

/// The weight span of a conductor position, m, the least and the largest
/// it can be: `vertical` its wires' load without the strings, N; `sides`
/// of each span held there its part of that load, N, and its load per
/// metre, N/m (above 0).
///
/// Each span's part over its own load per metre, added up. What no span
/// carries (`vertical` less the parts: a jumper, a hanging weight) is no
/// length of a span: it is taken over the largest and over the smallest
/// load per metre there, the least and the largest result kept
/// (conservative). Not the sum of the loads over one load per metre: with
/// one span pulling up and the other down, no single value between the two
/// bounds the weight span. With one load per metre at the position all
/// that is `vertical` over it.
///
/// First what no span carries, as metres, then the whole.
fn weight_span_of(vertical: f64, sides: &[(f64, f64)]) -> Option<([f64; 2], [f64; 2])> {
    let first = sides.first()?.1;
    let rest = vertical - sides.iter().map(|s| s.0).sum::<f64>();
    if sides.iter().all(|(_, w)| *w == first) {
        return Some(([rest / first; 2], [vertical / first; 2]));
    }
    let least = sides.iter().map(|s| s.1).fold(f64::INFINITY, f64::min);
    let most = sides.iter().map(|s| s.1).fold(0.0, f64::max);
    let spans: f64 = sides.iter().map(|(v, w)| v / w).sum();
    let (a, b) = (rest / most, rest / least);
    let rest = [a.min(b), a.max(b)];
    Some((rest, [spans + rest[0], spans + rest[1]]))
}

/// The line the cases taking the structures' local conditions are solved
/// on (none: no such case, or no structure gives any).
fn localized_for(line: &Line, results: &[CaseLoads]) -> Option<Line> {
    (ohl_line::local::has_local(line) && results.iter().any(|r| r.case.use_local))
        .then(|| ohl_line::local::localized(line, ohl_line::local::Purpose::Strength))
}

/// The loads of case `r` at each point of each structure (the wind on the
/// structure body is at no point).
fn at_points(r: &CaseLoads) -> BTreeMap<(String, String), AtPoint> {
    let mut at: BTreeMap<(String, String), AtPoint> = BTreeMap::new();
    for l in r.loads.iter().filter(|l| !l.point.is_empty()) {
        let e = at
            .entry((l.structure.clone(), l.point.clone()))
            .or_default();
        for (sum, f) in e.factored.iter_mut().zip(l.factored) {
            *sum += f;
        }
        for (sum, m) in e.moment.iter_mut().zip(lever_moment(l)) {
            *sum += m;
        }
        e.spans.extend_from_slice(&l.span_verticals);
        for set in &l.sets {
            if !e.sets.contains(set) {
                e.sets.push(*set);
            }
        }
    }
    at
}

/// The wind span and the weight span of each conductor position (a
/// suspension point, or a dead-end's back and ahead strings together) of
/// structure `id` in one load case: `points` its points with their loads,
/// `position` the conductor positions ([`positions`]), `on` the half spans
/// at the wire ends ([`wind_spans`]), `solves` every solve of the case.
///
/// The wind span is added up over the position's ends; the weight span is
/// the wires' vertical load at its points, without the strings, over their
/// vertical load per metre ([`weight_span_of`]), in every solve of the
/// case on its own: the loads summed per point keep the largest by size,
/// whose weight span need not be the least (2026-12-23; before, theirs
/// only: not on the safe side for uplift). The wind a load case's own rules
/// put on a span counts as its local wind does: the span as long as takes
/// that wind at the case's pressure.
fn position_spans<'a>(
    id: &str,
    structure: Option<&ohl_line::Structure>,
    points: &[(&String, &AtPoint)],
    position: &BTreeMap<Key, Key>,
    on: &BTreeMap<Key, Vec<HalfSpans<'a>>>,
    solves: &'a [Solve<'a>],
) -> Vec<PositionSpans<'a>> {
    // Its wire ends, by position.
    let mut ends: BTreeMap<Key, Vec<u32>> = BTreeMap::new();
    for (_, p) in points {
        for set in &p.sets {
            let k = (id.to_owned(), *set);
            let pos = position.get(&k).cloned().unwrap_or(k);
            let e = ends.entry(pos).or_default();
            if !e.contains(set) {
                e.push(*set);
            }
        }
    }
    let own_wind = |section: &str, span: usize| {
        points
            .iter()
            .flat_map(|(_, p)| &p.spans)
            .find(|v| v.section == section && v.span == span)
            .map_or(1.0, |v| v.wind)
    };
    let mut out = Vec::with_capacity(ends.len());
    for sets in ends.into_values() {
        let (mut wind, mut wind_span) = (Vec::new(), 0.0);
        for h in sets
            .iter()
            .filter_map(|set| on.get(&(id.to_owned(), *set)))
            .flatten()
        {
            let [back, ahead] = h.parts(own_wind);
            wind_span += back.map_or(0.0, |p| p.metres) + ahead.map_or(0.0, |p| p.metres);
            wind.extend(back.into_iter().chain(ahead));
        }
        let strings: f64 = structure.map_or(0.0, |s| {
            let mut seen = std::collections::BTreeSet::new();
            for set in &sets {
                if let Some(w) = s.wire_at_set(*set) {
                    seen.extend(s.component(&w.label).strings);
                }
            }
            seen.iter().map(|&i| s.strings[i].weight).sum()
        });
        let mut weight = Vec::new();
        for solve in solves {
            let here = solve.at.get(id).into_iter().flatten();
            let here = here.filter(|l| l.sets.iter().any(|s| sets.contains(s)));
            let (mut vertical, mut sides) = (0.0, Vec::new());
            let mut parts: Vec<SpanPart<'a>> = Vec::new();
            for l in here {
                vertical += l.local[2];
                for v in l.span_verticals.iter().filter(|v| v.per_metre > 0.0) {
                    sides.push((v.vertical, v.per_metre));
                    // (A clamp held from several points: one part.)
                    let metres = v.vertical / v.per_metre;
                    match parts
                        .iter_mut()
                        .find(|p| p.section == v.section && p.span == v.span)
                    {
                        Some(p) => p.metres += metres,
                        None => parts.push(SpanPart {
                            section: &v.section,
                            span: v.span,
                            metres,
                        }),
                    }
                }
            }
            if let Some((rest, total)) = weight_span_of(vertical - strings, &sides) {
                weight.push(WeightSpan {
                    solve: &solve.words,
                    parts,
                    rest,
                    total,
                });
            }
        }
        out.push(PositionSpans {
            sets,
            wind,
            wind_span,
            weight,
        });
    }
    out
}

/// Calls `f` with every structure's conductor positions in every load case
/// of `results` ([`crate::structure_loads`] of the same `line`): the
/// case's index, the structure, its positions' wind and weight spans by
/// span — the values [`usage`] takes the largest and the least of.
///
/// Expected cost: linear in the loads.
pub fn each_position(
    line: &Line,
    results: &[CaseLoads],
    mut f: impl FnMut(usize, &str, &[PositionSpans<'_>]),
) {
    let read = line.reading_wires();
    let line = &*read;
    let plain = wind_spans(line);
    let localized = localized_for(line, results);
    let local = localized.as_ref().map(wind_spans);
    let position = positions(line);
    for (k, r) in results.iter().enumerate() {
        let on = local
            .as_ref()
            .filter(|_| r.case.use_local)
            .unwrap_or(&plain);
        let at = at_points(r);
        let solves = solves(r);
        let mut by_structure: BTreeMap<&str, ByPoint> = BTreeMap::new();
        for ((structure, label), v) in &at {
            by_structure
                .entry(structure.as_str())
                .or_default()
                .push((label, v));
        }
        for (id, points) in by_structure {
            let spans = position_spans(id, line.structure(id), &points, &position, on, &solves);
            f(k, id, &spans);
        }
    }
}

/// The moment about its point of load `l`'s factored force acting at its
/// lever (a post's top or middle; zero for the others), with its own
/// factored moment ([`crate::AttachmentLoad::couple_factored`]: a jumper's
/// on a post's clamp), structure axes (right, ahead, up), N·m.
pub fn lever_moment(l: &crate::AttachmentLoad) -> [f64; 3] {
    let r = l.lever;
    // The force in the same axes: transverse, longitudinal, up.
    let f = [l.factored[0], l.factored[1], -l.factored[2]];
    let c = l.couple_factored;
    [
        r[1] * f[2] - r[2] * f[1] + c[0],
        r[2] * f[0] - r[0] * f[2] + c[1],
        r[0] * f[1] - r[1] * f[0] + c[2],
    ]
}

/// The factored loads at the points of structure `structure` in `loads`,
/// summed per point, by label (the order of the usage's points), with the
/// moment of those acting away from it.
fn factored_at(loads: &[crate::AttachmentLoad], structure: &str) -> Vec<crate::analysis::Factored> {
    let mut at: BTreeMap<&str, ([f64; 3], [f64; 3])> = BTreeMap::new();
    for l in loads
        .iter()
        .filter(|l| l.structure == structure && !l.point.is_empty())
    {
        let e = at.entry(l.point.as_str()).or_default();
        for (sum, f) in e.0.iter_mut().zip(l.factored) {
            *sum += f;
        }
        for (sum, m) in e.1.iter_mut().zip(lever_moment(l)) {
            *sum += m;
        }
    }
    at.into_iter()
        .map(|(k, (f, m))| (k.to_owned(), f, m))
        .collect()
}

/// The factored loads of `loads` (one structure's, at its points) summed
/// per point.
fn summed_at<'a>(
    loads: impl Iterator<Item = &'a crate::AttachmentLoad>,
) -> Vec<(String, [f64; 3])> {
    let mut at: BTreeMap<&str, [f64; 3]> = BTreeMap::new();
    for l in loads {
        for (sum, f) in at
            .entry(l.point.as_str())
            .or_default()
            .iter_mut()
            .zip(l.factored)
        {
            *sum += f;
        }
    }
    at.into_iter().map(|(k, f)| (k.to_owned(), f)).collect()
}

/// The worse of two checks (the larger usage, one that is not a number
/// the worst; the first kept on a tie).
fn worse(a: Option<Check>, b: Option<Check>) -> Option<Check> {
    match (a, b) {
        (Some(a), Some(b)) => Some(
            if ohl_structures_fe::check::usage_order(b.usage, a.usage).is_gt() {
                b
            } else {
                a
            },
        ),
        (a, b) => a.or(b),
    }
}

/// How much of its capacity every structure uses in every load case of
/// `results` ([`crate::structure_loads`] of the same `line`, `library`
/// and `weather`). `types`: the structure types (their `[capacity]`,
/// models and poles; files they name are read once per call).
///
/// Expected cost: Methods 1 and 2 are instant; a model or pole check is a
/// finite-element solve per structure and load case (milliseconds).
pub fn usage(
    line: &Line,
    types: &StructureLibrary,
    library: &ohl_cables::Library,
    weather: &[WeatherCase],
    results: &[CaseLoads],
) -> Vec<CaseUsage> {
    let none = ohl_sections::SectionLibrary::default();
    usage_with_sections(line, types, &none, library, weather, results)
}

/// [`usage`], the members of the structure models taking their sections
/// from `sections` (the project's section library) first, and the wind on
/// those with a profile.
pub fn usage_with_sections(
    line: &Line,
    types: &StructureLibrary,
    sections: &ohl_sections::SectionLibrary,
    library: &ohl_cables::Library,
    weather: &[WeatherCase],
    results: &[CaseLoads],
) -> Vec<CaseUsage> {
    usage_with_progress(
        line,
        types,
        sections,
        library,
        weather,
        results,
        &Progress::default(),
    )
    .unwrap_or_default()
}

/// How a usage run reports and stops ([`usage_with_progress`]).
#[derive(Default)]
pub struct Progress<'a> {
    /// The structures checked at once (0: as many as the computer has
    /// cores; 1: one after the other). The answer is the same either way:
    /// each structure is checked on its own.
    pub threads: usize,
    /// Called as structures are done: (done, of).
    pub done: Option<&'a (dyn Fn(usize, usize) + Sync)>,
    /// Stops the run (between structures): no answer.
    pub cancel: Option<&'a ohl_core::budget::CancelToken>,
}

/// [`usage_with_sections`] with its structures checked in parallel (each
/// structure on its own, in the cases' order: the same answer as one
/// after the other), reporting how many are done, stopped by `progress`'s
/// cancel token (`None`: stopped). The member checks are made once per
/// structure and case on the solved forces ([`ohl_structures_fe::analyse`]:
/// solve, then check), never inside the solver's iterations.
///
/// `_library` is not read since 2026-12-23: the loads carry each span's
/// load per metre as it was solved ([`crate::SpanVertical::per_metre`]).
pub fn usage_with_progress(
    line: &Line,
    types: &StructureLibrary,
    sections: &ohl_sections::SectionLibrary,
    _library: &ohl_cables::Library,
    weather: &[WeatherCase],
    results: &[CaseLoads],
    progress: &Progress<'_>,
) -> Option<Vec<CaseUsage>> {
    // C3's question 24: the wires' weight and ice as their routes' library
    // sets read them.
    let read = line.reading_wires();
    // Question 32: each structure's type as its route's library set holds it.
    let read = crate::route_types::reading_types(&read);
    let line = &*read;
    let mut analyses = crate::analysis::Analyses::load_for(types, sections, line);
    // Members checked by a plugin (a structure file's `[analysis]
    // capacity = "plugin:…"`): a first pass solves those structures in
    // every case, each plugin is called once per structure with all its
    // cases, and the run itself takes what it gave.
    if analyses.find_plugins(types) {
        analyses.collect_for_plugins(true);
        let quiet = Progress {
            threads: progress.threads,
            done: None,
            cancel: progress.cancel,
        };
        usage_pass(line, types, weather, results, &analyses, &quiet)?;
        analyses.collect_for_plugins(false);
        analyses.check_plugins();
    }
    usage_pass(line, types, weather, results, &analyses, progress)
}

/// The points of one structure in one case, with the loads summed there.
type ByPoint<'a> = Vec<(&'a String, &'a AtPoint)>;

/// One pass of [`usage_with_progress`] over every case and structure:
/// the loads summed per point in each case, then each structure (in
/// parallel) checked in every case it is in, in the cases' order.
fn usage_pass(
    line: &Line,
    types: &StructureLibrary,
    weather: &[WeatherCase],
    results: &[CaseLoads],
    analyses: &crate::analysis::Analyses,
    progress: &Progress<'_>,
) -> Option<Vec<CaseUsage>> {
    // Which cases each structure takes: resolved once (its groups).
    let sets = line.case_sets();
    let plain = wind_spans(line);
    // The cases taking the structures' local conditions: on the line their
    // wires were solved on (2026-12-23; before, the wind span of such a
    // case left the local wind out).
    let localized = localized_for(line, results);
    let local = localized.as_ref().map(wind_spans);
    let position = positions(line);
    let angles = line_angles(line);
    // Per case, per point of a structure: the factored loads and the
    // wires' unfactored vertical load (the wind on the structure body is
    // at no point).
    let points: Vec<BTreeMap<(String, String), AtPoint>> = results.iter().map(at_points).collect();
    // Per case, each set of loads solved on its own (every break of a
    // broken wire in every span, the rigid and the flexible solve), by
    // structure: what the weight spans are read from.
    let solved: Vec<Vec<Solve>> = results.iter().map(solves).collect();
    let by_case: Vec<BTreeMap<&str, ByPoint>> = results
        .iter()
        .zip(&points)
        .map(|(r, at)| {
            let mut by_structure: BTreeMap<&str, ByPoint> = BTreeMap::new();
            for ((structure, label), v) in at {
                by_structure
                    .entry(structure.as_str())
                    .or_default()
                    .push((label, v));
            }
            // A structure every wire of which did not solve has no load
            // at all: listed (incomplete) all the same.
            for m in &r.missing {
                by_structure.entry(m.structure.as_str()).or_default();
            }
            // A structure taking no load case: listed, not checked.
            for id in sets.without_load_cases() {
                by_structure.entry(id.as_str()).or_default();
            }
            // A structure whose set names only cases not in the library
            // (2026-11-14): listed, not checked, never silently absent.
            for u in r.unknown_sets.iter().filter(|u| u.none_known) {
                by_structure.entry(u.structure.as_str()).or_default();
            }
            by_structure
        })
        .collect();
    // One structure `id` in one case `r`, its points `points`.
    let one = |r: &CaseLoads, solves: &[Solve], id: &str, points: &ByPoint| -> StructureUsage {
        let points = points.as_slice();
        let case = weather.iter().find(|w| w.name == r.case.weather);
        let on = local
            .as_ref()
            .filter(|_| r.case.use_local)
            .unwrap_or(&plain);
        let structure = line.structure(id);
        let type_id = structure.and_then(|s| s.structure_type.clone());
        if sets.takes_none(id) {
            let angle = angles.get(id).copied().unwrap_or(0.0);
            return without_load_case(id, type_id, angle);
        }
        let unknown = r.unknown_sets.iter().find(|u| u.structure == id);
        if let Some(u) = unknown.filter(|u| u.none_known) {
            let angle = angles.get(id).copied().unwrap_or(0.0);
            let mut out = without_load_case(id, type_id, angle);
            out.notes = vec![u.describe()];
            out.unknown_cases = u.names.clone();
            return out;
        }
        let type_def = type_id.as_deref().and_then(|t| types.get(t));
        let capacity = type_def.and_then(|t| t.capacity.as_ref());
        let analysed = type_def.is_some_and(|t| {
            t.members_designed()
                || t.model.is_some()
                || t.pole_detail() == Some(ohl_structures::Detail::Design)
        });
        let line_angle_deg = angles.get(id).copied().unwrap_or(0.0);
        // The largest wind span over its conductor positions, the least
        // and the largest weight span, each with the solve giving it.
        let positions = position_spans(id, structure, points, &position, on, solves);
        let mut wind_span = 0.0f64;
        let mut weight: Option<[(f64, &str); 2]> = None;
        for p in &positions {
            wind_span = wind_span.max(p.wind_span);
            for x in &p.weight {
                let ([lo, hi], words) = (x.total, x.solve);
                let w = weight.get_or_insert([(lo, words), (hi, words)]);
                if lo < w[0].0 {
                    w[0] = (lo, words);
                }
                if hi > w[1].0 {
                    w[1] = (hi, words);
                }
            }
        }
        let mut notes = Vec::new();
        match (&type_id, capacity) {
            (None, _) => notes.push("no structure type: not checked".into()),
            (Some(t), None) if !analysed => {
                notes.push(format!("type {t} gives no capacity"));
            }
            _ => {}
        }
        // A case with the spans' own weather (2026-11-29): the allowable
        // spans are of one weather on every span, not checked here.
        let unbalanced = !r.case.spans.is_empty();
        if unbalanced && capacity.is_some_and(|c| !c.spans.is_empty()) {
            notes.push(
                "allowable spans not checked in this case: its spans carry different weather \
                 (the allowable loads and the analyses check it)"
                    .into(),
            );
        }
        // Its equipment is at no attachment point: neither the allowable spans
        // nor the allowable loads see it, and without a model or a pole
        // nothing else does (2026-12-27).
        let equipment_left_out = (type_def.is_some_and(|t| !t.equipment.is_empty()) && !analysed)
            .then_some(EQUIPMENT_LEFT_OUT);
        let marked = |mut c: Check| {
            if let Some(mark) = equipment_left_out {
                c.governs.push_str(mark);
                c.not_safe += 1;
            }
            c
        };
        let spans_check = capacity
            .filter(|c| !c.spans.is_empty() && !unbalanced)
            .map(|c| match c.spans_at(line_angle_deg) {
                None => Check {
                    method: Method::Spans,
                    usage: f64::INFINITY,
                    governs: {
                        let most = c.max_angle().unwrap_or(0.0);
                        let [angle, most] = pair(line_angle_deg, most, 1);
                        format!("line angle {angle}° beyond the type's {most}°")
                    },
                    incomplete: false,
                    approximate: false,
                    not_safe: 0,
                },
                Some(allowed) => {
                    let [wind, most] = pair(wind_span, allowed.wind_span, 0);
                    let mut worst = (
                        wind_span / allowed.wind_span,
                        format!("wind span {wind} m of {most} m"),
                    );
                    if let Some([(lo, lo_in), (hi, hi_in)]) = weight {
                        let of = |words: &str| match words {
                            "" => String::new(),
                            w => format!(" ({w})"),
                        };
                        let r = hi / allowed.weight_span;
                        if r > worst.0 {
                            let [hi, most] = pair(hi, allowed.weight_span, 0);
                            worst = (r, format!("weight span {hi} m of {most} m{}", of(hi_in)));
                        }
                        if let Some(min) = allowed.min_weight_span
                            && lo < min
                        {
                            let r = 1.0 + (min - lo) / allowed.weight_span;
                            if r > worst.0 {
                                let [lo, min] = pair_least(lo, min, 0);
                                worst = (
                                    r,
                                    format!(
                                        "weight span {lo} m below the minimum \
                                         {min} m (uplift){}",
                                        of(lo_in)
                                    ),
                                );
                            }
                        }
                    }
                    Check {
                        method: Method::Spans,
                        usage: worst.0,
                        governs: worst.1,
                        incomplete: false,
                        approximate: false,
                        not_safe: 0,
                    }
                }
            });
        let loads_check = capacity.filter(|c| !c.attachments.is_empty()).map(|_| {
            let phi = r.case.strength;
            let mut worst = (0.0, String::new());
            // Loads the type gives no allowable value for (2026-12-21:
            // before, passed over): per direction the points and the
            // largest load.
            let mut open: BTreeMap<&str, (Vec<String>, f64)> = BTreeMap::new();
            let mut left = |what: &'static str, label: &String, f: f64| {
                if f.abs() >= 1.0 {
                    let e = open.entry(what).or_default();
                    if !e.0.contains(label) {
                        e.0.push(String::clone(label));
                    }
                    e.1 = e.1.max(f.abs());
                }
            };
            // The loads summed per point, each component its largest by
            // size, and every solve of the case on its own (2026-12-24;
            // before, the first only: an uplift smaller than another
            // break's load down was lost, though it has its own allowable
            // value).
            let summed = points
                .iter()
                .map(|(label, p)| ((*label).clone(), p.factored));
            let alone = solves.iter().filter(|s| !s.words.is_empty()).map(|s| {
                let here = s.at.get(id).into_iter().flatten().copied();
                (s.words.as_str(), summed_at(here))
            });
            for (words, label, factored) in std::iter::once(("", summed.collect::<Vec<_>>()))
                .chain(alone)
                .flat_map(|(w, at)| at.into_iter().map(move |(label, f)| (w, label, f)))
            {
                let label = &label;
                let Some(cap) = type_def.and_then(|t| t.capacity_at(label)) else {
                    let [t, l, v] = factored;
                    left(
                        "any direction (not in its load tree)",
                        label,
                        t.hypot(l).hypot(v),
                    );
                    continue;
                };
                let [t, l, v] = factored;
                // (ratio, direction, load, allowable), kN in words.
                let mut ratios: Vec<(f64, &str, f64, f64)> = Vec::new();
                if let Some(ct) = cap.transverse {
                    ratios.push((t.abs() / (phi * ct.si()), "transverse", t, ct.si()));
                } else {
                    left("transverse", label, t);
                }
                if let Some(cl) = cap.longitudinal {
                    ratios.push((l.abs() / (phi * cl.si()), "longitudinal", l, cl.si()));
                } else {
                    left("longitudinal", label, l);
                }
                if v >= 0.0 {
                    if let Some(cv) = cap.vertical {
                        ratios.push((v / (phi * cv.si()), "vertical", v, cv.si()));
                    } else {
                        left("vertical", label, v);
                    }
                } else if let Some(cu) = cap.uplift {
                    ratios.push((-v / (phi * cu.si()), "uplift", v, cu.si()));
                } else if cap.vertical.is_some() {
                    ratios.push((f64::INFINITY, "uplift (none allowed)", v, 0.0));
                } else {
                    left("uplift", label, v);
                }
                let (usage, why) = match cap.interaction {
                    Interaction::Linear => (
                        ratios.iter().map(|r| r.0).sum::<f64>(),
                        format!(
                            "{label} combined {}",
                            ratios
                                .iter()
                                .map(|r| format!("{} {:.0} %", r.1, r.0 * 100.0))
                                .collect::<Vec<_>>()
                                .join(" + ")
                        ),
                    ),
                    Interaction::None => ratios.iter().max_by(|a, b| a.0.total_cmp(&b.0)).map_or(
                        (0.0, String::new()),
                        |r| {
                            let (load, most) = (r.2.abs() / 1000.0, r.3 / 1000.0);
                            let [load, most] = pair_by(load, most, phi, 1);
                            (
                                r.0,
                                format!("{label} {} {load} kN of {most} kN × {phi}", r.1),
                            )
                        },
                    ),
                };
                if usage > worst.0 || worst.1.is_empty() {
                    let why = match words {
                        "" => why,
                        w => format!("{why} ({w})"),
                    };
                    worst = (usage, why);
                }
            }
            // The structure's own ice or snow is at no point: the
            // allowable loads are taken to allow for it. Without
            // a model or pole that checks it, said not on the
            // safe side (2026-11-08).
            let own = !analysed && case.is_some_and(|w| r.case.ices_or_snows(w));
            let mut governs = worst.1;
            if own {
                governs.push_str(&format!(
                    " {} the structure's own ice and snow not in the allowable \
                     loads (taken as allowed for by them)]",
                    ohl_structures_fe::check::NOT_SAFE
                ));
            }
            for (what, (at, most)) in &open {
                notes.push(format!(
                    "NOT ON THE SAFE SIDE: allowable loads: no value for {what} at {}: a load of \
                     up to {:.1} kN there is not checked and could be too much; give the \
                     structure type its allowable value",
                    at.join(", "),
                    most / 1000.0
                ));
            }
            Check {
                method: Method::Loads,
                usage: worst.0,
                governs,
                incomplete: false,
                approximate: false,
                not_safe: usize::from(own) + open.len(),
            }
        });
        let factored: Vec<crate::analysis::Factored> = points
            .iter()
            .map(|(label, p)| ((*label).clone(), p.factored, p.moment))
            .collect();
        // A wind relative to the line, in a turned
        // structure's axes (2026-11-15).
        let turned = match (case, structure) {
            (Some(w), Some(s)) => r.case.in_structure_axes(w, line, s),
            _ => None,
        };
        let body_case = turned.as_ref().unwrap_or(&r.case);
        let variants = r.check_variants();
        let (fe, pole) = if variants.len() == 1 && variants[0].words.is_empty() {
            (
                type_def.and_then(|t| {
                    analyses.fe(t, structure, &factored, body_case, case, &mut notes)
                }),
                type_def.and_then(|t| {
                    analyses.pole(t, structure, &factored, body_case, case, &mut notes)
                }),
            )
        } else {
            // A broken wire in every span, or the rigid and the flexible
            // solve at calculation level 3: each set on its own (the
            // envelope of the components is not an upper bound of a
            // member force), the worst kept.
            let mut fe: Option<Check> = None;
            let mut pole: Option<Check> = None;
            let mut approximate = false;
            let mut each_notes: Vec<String> = Vec::new();
            for v in &variants {
                let factored = factored_at(v.loads, id);
                let mark = |c: Option<Check>| {
                    c.map(|mut c| {
                        c.governs = format!("{} ({})", c.governs, v.words);
                        c
                    })
                };
                let f = mark(type_def.and_then(|t| {
                    analyses.fe(t, structure, &factored, body_case, case, &mut each_notes)
                }));
                let p = mark(type_def.and_then(|t| {
                    analyses.pole(t, structure, &factored, body_case, case, &mut each_notes)
                }));
                approximate |= f.as_ref().is_some_and(|c| c.approximate);
                fe = worse(fe, f);
                pole = worse(pole, p);
            }
            if let Some(f) = fe.as_mut() {
                // Approximate when any set's solve was.
                f.approximate |= approximate;
            }
            for n in each_notes {
                if !notes.contains(&n) {
                    notes.push(n);
                }
            }
            (fe, pole)
        };
        // A structure whose full solve failed at calculation level 4 in
        // this case: failing there, never a pass (decided 2026-11-15).
        let (mut fe, mut pole) = (fe, pole);
        if let Some((_, why)) = r
            .level
            .as_ref()
            .and_then(|l| l.full_failed.iter().find(|(s, _)| s == id))
        {
            let failing = |method: Method, before: Option<Check>| Check {
                method,
                usage: f64::INFINITY,
                governs: format!(
                    "failed at calculation level 4: {why} — unstable under the loads with the \
                     line (taken linear there){}",
                    before.map_or(String::new(), |c| format!("; its check: {}", c.governs))
                ),
                incomplete: false,
                approximate: false,
                not_safe: 0,
            };
            if fe.is_none() && pole.is_some() {
                pole = Some(failing(Method::Pole, pole.take()));
            } else {
                fe = Some(failing(Method::Fe, fe.take()));
            }
        }
        let missing: Vec<crate::MissingWire> = r.missing_at(id).cloned().collect();
        let mark = |c: Option<Check>| {
            c.map(|mut c| {
                c.incomplete = !missing.is_empty();
                c
            })
        };
        let (spans_check, loads_check, fe, pole) = (
            mark(spans_check.map(marked)),
            mark(loads_check.map(marked)),
            mark(fe),
            mark(pole),
        );
        let notes: Vec<String> = notes
            .into_iter()
            .chain(unknown.map(crate::UnknownCases::describe))
            .collect();
        StructureUsage {
            structure: id.to_owned(),
            structure_type: type_id,
            line_angle_deg,
            wind_span,
            weight_span: weight.map(|w| w.map(|x| x.0)),
            spans: spans_check,
            loads: loads_check,
            fe,
            pole,
            noted: notes.iter().filter(|n| marks(n)).count(),
            notes,
            missing,
            under: None,
            unknown_cases: unknown.map_or_else(Vec::new, |u| u.names.clone()),
        }
    };
    // Every structure, with the cases it is in (in their order).
    let mut work: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (k, by) in by_case.iter().enumerate() {
        for id in by.keys() {
            work.entry(id).or_default().push(k);
        }
    }
    let work: Vec<(&str, Vec<usize>)> = work.into_iter().collect();
    let threads = match progress.threads {
        0 => std::thread::available_parallelism().map_or(1, |n| n.get()),
        n => n,
    }
    .clamp(1, work.len().max(1));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::atomic::AtomicUsize::new(0);
    let stopped = || progress.cancel.is_some_and(|c| c.is_cancelled());
    // A worker: the next structure not taken, until none is left.
    let run = || {
        let mut mine: Vec<(usize, Vec<StructureUsage>)> = Vec::new();
        loop {
            if stopped() {
                break;
            }
            let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let Some((id, cases)) = work.get(k) else {
                break;
            };
            let each = cases
                .iter()
                .map(|&c| one(&results[c], &solved[c], id, &by_case[c][id]))
                .collect();
            mine.push((k, each));
            let n = done.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            if let Some(f) = progress.done {
                f(n, work.len());
            }
        }
        mine
    };
    let mut answers: Vec<Option<Vec<StructureUsage>>> = vec![None; work.len()];
    if threads == 1 {
        for (k, each) in run() {
            answers[k] = Some(each);
        }
    } else {
        std::thread::scope(|s| {
            let handles: Vec<_> = (0..threads).map(|_| s.spawn(run)).collect();
            for h in handles {
                for (k, each) in h.join().expect("a structure check panicked") {
                    answers[k] = Some(each);
                }
            }
        });
    }
    if stopped() {
        return None;
    }
    // Back into the cases, each in its order (the structures by id).
    let mut out: Vec<CaseUsage> = results
        .iter()
        .map(|r| CaseUsage {
            case: r.case.name.clone(),
            structures: Vec::new(),
        })
        .collect();
    for ((_, cases), each) in work.iter().zip(answers) {
        for (&c, u) in cases.iter().zip(each?) {
            out[c].structures.push(u);
        }
    }
    Some(out)
}

/// A structure that takes no load case (its structure groups tick
/// none) in a case's usage: listed, no
/// check made (never a pass), saying so.
fn without_load_case(id: &str, structure_type: Option<String>, angle: f64) -> StructureUsage {
    StructureUsage {
        structure: id.to_owned(),
        structure_type,
        line_angle_deg: angle,
        wind_span: 0.0,
        weight_span: None,
        spans: None,
        loads: None,
        fe: None,
        pole: None,
        notes: vec![format!(
            "{}: not checked (no loads computed for it)",
            crate::TAKES_NO_LOAD_CASE
        )],
        noted: 0,
        missing: Vec::new(),
        under: None,
        unknown_cases: Vec::new(),
    }
}

/// `not checked: ice ULS not in the library` for the CSV's last column
/// (empty when every case of its set is there).
fn unknown_text(s: &StructureUsage) -> String {
    if s.unknown_cases.is_empty() {
        String::new()
    } else {
        format!(
            "{}: {} not in the library",
            crate::NOT_IN_LIBRARY,
            s.unknown_cases.join(", ")
        )
    }
}

/// The governing load case of every structure: the one using most of its
/// capacity (structures not checked left out), worst first.
pub fn governing(cases: &[CaseUsage]) -> Vec<(&str, &StructureUsage)> {
    let mut best: BTreeMap<&str, (&str, &StructureUsage, f64)> = BTreeMap::new();
    for c in cases {
        for s in &c.structures {
            let Some(g) = s.governing() else { continue };
            let e = best
                .entry(s.structure.as_str())
                .or_insert((c.case.as_str(), s, g.usage));
            if ohl_structures_fe::check::usage_order(g.usage, e.2).is_gt() {
                *e = (c.case.as_str(), s, g.usage);
            }
        }
    }
    let mut out: Vec<(&str, &StructureUsage, f64)> = best.into_values().collect();
    out.sort_by(|a, b| b.2.total_cmp(&a.2));
    out.into_iter().map(|(c, s, _)| (c, s)).collect()
}

/// The load cases in which structure `structure` is incomplete (a wire at
/// it did not solve), with the missing wires, in the cases' order.
pub fn incomplete_cases<'a>(
    cases: &'a [CaseUsage],
    structure: &str,
) -> Vec<(&'a str, &'a StructureUsage)> {
    cases
        .iter()
        .filter_map(|c| {
            c.structures
                .iter()
                .find(|s| s.structure == structure && s.is_incomplete())
                .map(|s| (c.case.as_str(), s))
        })
        .collect()
}

/// The usage as CSV, one row per load case and structure:
/// `case,structure,type,line_angle_deg,wind_span,weight_span_min,
/// weight_span_max,spans_usage,loads_usage,fe_usage,pole_usage,usage,
/// governs,notes,incomplete`
/// (usages in %, one over 100 with as many digits as show it, empty when not
/// checked; `incomplete`: the wires missing
/// from the structure's loads in that case, `incomplete: section S12 not
/// solved (reason); …`, empty when its loads are complete — the usages
/// are then those of the loads there are; an approximate check adds
/// [`APPROXIMATE_FE`], a structure within its capacity with something not
/// checked its [`StructureUsage::not_safe_text`]).
pub fn usage_csv(cases: &[CaseUsage]) -> String {
    use ohl_core::text::csv_field;
    let mut out = String::from(
        "case,structure,type,line_angle_deg,wind_span,weight_span_min,weight_span_max,\
         spans_usage,loads_usage,fe_usage,pole_usage,usage,governs,notes,incomplete\n",
    );
    let pct = |c: &Option<Check>| c.as_ref().map_or(String::new(), |c| percent(c.usage, 1));
    for c in cases {
        for s in &c.structures {
            let g = s.governing();
            let (lo, hi) = s
                .weight_span
                .map_or((String::new(), String::new()), |[a, b]| {
                    (format!("{a:.1}"), format!("{b:.1}"))
                });
            let _ = writeln!(
                out,
                "{},{},{},{:.2},{:.1},{lo},{hi},{},{},{},{},{},{},{},{}",
                csv_field(&c.case),
                csv_field(&s.structure),
                csv_field(s.structure_type.as_deref().unwrap_or("")),
                s.line_angle_deg,
                s.wind_span,
                pct(&s.spans),
                pct(&s.loads),
                pct(&s.fe),
                pct(&s.pole),
                g.map_or(String::new(), |g| percent(g.usage, 1)),
                csv_field(g.map_or("", |g| g.governs.as_str())),
                csv_field(&s.notes.join("; ")),
                csv_field(
                    &[
                        s.incomplete_text(),
                        s.approximate_text(),
                        unknown_text(s),
                        s.not_safe_text(),
                    ]
                    .into_iter()
                    .filter(|t| !t.is_empty())
                    .collect::<Vec<_>>()
                    .join("; ")
                ),
            );
        }
    }
    out
}

#[cfg(test)]
mod weight_span_tests {
    use super::weight_span_of;

    /// By hand: 1000 N down at 20 N/m and 900 N up at 10 N/m are
    /// 50 − 90 = −40 m, though the loads together point down; 100 N of a
    /// jumper more are 5 to 10 m. One load per metre: the load over it.
    #[test]
    fn each_side_over_its_own_load_per_metre() {
        let of = |v, sides: &[(f64, f64)]| weight_span_of(v, sides).map(|x| x.1);
        let sides = [(1000.0, 20.0), (-900.0, 10.0)];
        // What no span carries: 100 N over 20 and over 10 N/m.
        assert_eq!(weight_span_of(200.0, &sides).unwrap().0, [5.0, 10.0]);
        assert_eq!(of(100.0, &sides), Some([-40.0, -40.0]));
        assert_eq!(of(200.0, &sides), Some([-35.0, -30.0]));
        assert_eq!(of(0.0, &sides), Some([-50.0, -45.0]));
        let alike = [(1000.0, 20.0), (-900.0, 20.0)];
        assert_eq!(of(200.0, &alike), Some([10.0, 10.0]));
        assert_eq!(of(200.0, &[]), None);
    }
}
