// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The **wire tension check** (decided 2026-10-22): the largest tension a
//! wire may carry, by rules — Checks › Wire tensions… and `ohl tensions`.
//!
//! Each rule ([`TensionRule`], a `[[tension_rule]]` table of a rule file
//! `.ohlr`) names the wires it applies to (wire types, electrical systems,
//! circuits; none: every wire), its weather cases and a **factor of the
//! wire type's rated tensile strength** (RTS): the allowed tension is
//! factor × RTS. The tension compared is by default the **maximum**, at
//! the span's most tensioned support (the larger end tension,
//! `SpanShape::max_tension`), or the **horizontal** tension, as the rule
//! says. Every span of every wire is checked in each case of the rule
//! ([`check`]): tension, allowed, usage (tension / allowed) and pass or
//! fail, sorted by usage, the largest first ([`TensionRow`]).
//!
//! In place of the factor a rule may give (roadmap O22 item 3, rule file
//! version 2) an absolute **tension** (`tension = "25 kN"`) or a largest
//! **catenary constant** (`catenary_constant = "1800 m"`): the horizontal
//! tension over the bare weight per metre of the wire as strung
//! ([`ohl_line::solve::strung_cable`]) — also in an iced case, where the
//! ratio to the iced load would be smaller: on the safe side.
//!
//! **Sag to limits** ([`sag_to_limits`]): the largest stringing tension of
//! a section in the blocks that keeps every rule, found by bisection —
//! a command whose result is written back as the section's stringing,
//! never a stringing re-solved on every change.
//!
//! No factor is built in: the factors are the user's or a design code
//! plugin's preset (a preset with `checks = ["tension"]`).

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use ohl_line::Line;
use ohl_line::solve::SectionShape;
use ohl_loads::jumper_notes::{Computed, wire_note};

/// What a tension rule compares with its limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TensionMeasure {
    /// The tension at the span's most tensioned support (the default).
    #[default]
    Max,
    /// The horizontal tension.
    Horizontal,
}

impl TensionMeasure {
    /// `"max"` or `"horizontal"`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Max => "max",
            Self::Horizontal => "horizontal",
        }
    }

    /// From its name.
    pub fn parse(text: &str) -> Result<Self, String> {
        match text {
            "max" => Ok(Self::Max),
            "horizontal" => Ok(Self::Horizontal),
            other => Err(format!("measure \"{other}\": use max or horizontal")),
        }
    }

    /// In words, for tables.
    pub fn describe(self) -> &'static str {
        match self {
            Self::Max => "maximum (most tensioned support)",
            Self::Horizontal => "horizontal",
        }
    }
}

/// The wires a tension rule applies to: a wire counts when it matches
/// every list given (empty lists: every wire).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TensionTargets {
    /// Wire type ids (`*` `?` wildcards).
    pub wire_types: Vec<String>,
    /// Electrical system ids (`none`: the sections without a system).
    pub systems: Vec<String>,
    /// Circuit names.
    pub circuits: Vec<String>,
}

impl TensionTargets {
    /// Every wire.
    pub fn is_all(&self) -> bool {
        self.wire_types.is_empty() && self.systems.is_empty() && self.circuits.is_empty()
    }

    /// Whether section `s` of a line is a target.
    pub fn takes(&self, s: &ohl_line::Section) -> bool {
        let types = self.wire_types.is_empty()
            || self.wire_types.iter().any(|p| {
                // A route's release of the wire (C3's question 24): its
                // entry's id matches too.
                ohl_core::pattern::matches(p, &s.cable)
                    || ohl_core::pattern::matches(p, ohl_line::route_libraries::entry_of(&s.cable))
            });
        let systems = self.systems.is_empty()
            || self.systems.iter().any(|x| match &s.system {
                Some(id) => id == x,
                None => x == "none",
            });
        let circuits = self.circuits.is_empty() || self.circuits.contains(&s.circuit_name);
        types && systems && circuits
    }

    /// In words: "every wire", "wire types a, b; circuits North".
    pub fn describe(&self) -> String {
        if self.is_all() {
            return "every wire".into();
        }
        let mut parts = Vec::new();
        for (what, list) in [
            ("wire types", &self.wire_types),
            ("systems", &self.systems),
            ("circuits", &self.circuits),
        ] {
            if !list.is_empty() {
                parts.push(format!("{what} {}", list.join(", ")));
            }
        }
        parts.join("; ")
    }
}

/// One rule of the wire tension check (`[[tension_rule]]`).
#[derive(Debug, Clone, PartialEq)]
pub struct TensionRule {
    /// Name, for reports.
    pub name: String,
    /// Weather cases (names, `*` `?` wildcards); empty: every case.
    pub cases: Vec<String>,
    /// How the wires are solved for it (2026-11-01; none: each section's
    /// own calculation; [`crate::calculation`]).
    pub calculation: crate::calculation::Calc,
    /// The allowed tension as a factor of the wire type's RTS (above 0;
    /// 0 with one of the two limits below).
    pub factor: f64,
    /// In place of the factor: the largest catenary constant, m — the
    /// horizontal tension over the bare weight per metre of the wire as
    /// strung (the measure is then the horizontal tension).
    pub catenary_constant: Option<f64>,
    /// In place of the factor: the allowed tension, N.
    pub tension: Option<f64>,
    /// The tension compared.
    pub measure: TensionMeasure,
    /// The wires it applies to.
    pub targets: TensionTargets,
}

/// What a tension rule limits the tension to ([`TensionRule::limit`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RuleLimit {
    /// A factor of the wire type's rated tensile strength.
    Factor(f64),
    /// A catenary constant H / w, m (w: the bare weight per metre of the
    /// wire as strung).
    CatenaryConstant(f64),
    /// A tension, N.
    Tension(f64),
}

impl RuleLimit {
    /// In words: "0.4 × RTS", "H/w ≤ 1800 m", "25.00 kN".
    pub fn describe(self) -> String {
        match self {
            Self::Factor(f) => format!("{f} × RTS"),
            Self::CatenaryConstant(c) => format!("H/w ≤ {c} m"),
            Self::Tension(t) => format!("{:.2} kN", t / 1000.0),
        }
    }
}

impl TensionRule {
    /// A rule for every wire in every case, its factor to set (0).
    pub fn blank(name: &str) -> Self {
        Self {
            name: name.into(),
            cases: Vec::new(),
            calculation: None,
            factor: 0.0,
            catenary_constant: None,
            tension: None,
            measure: TensionMeasure::Max,
            targets: TensionTargets::default(),
        }
    }

    /// Its limit: the catenary constant or the tension when given, else
    /// the factor of the RTS.
    pub fn limit(&self) -> RuleLimit {
        match (self.catenary_constant, self.tension) {
            (Some(c), _) => RuleLimit::CatenaryConstant(c),
            (None, Some(t)) => RuleLimit::Tension(t),
            (None, None) => RuleLimit::Factor(self.factor),
        }
    }

    /// The tension compared: the rule's measure; the horizontal tension
    /// for a catenary constant.
    pub fn measured(&self) -> TensionMeasure {
        match self.limit() {
            RuleLimit::CatenaryConstant(_) => TensionMeasure::Horizontal,
            _ => self.measure,
        }
    }

    /// The allowed tension, N, for a wire of rated tensile strength `rts`
    /// (N; 0: none given) and bare weight per metre as strung `weight`
    /// (N/m); none: a factor of an RTS the wire type does not give.
    pub fn allowed(&self, rts: f64, weight: f64) -> Option<f64> {
        match self.limit() {
            RuleLimit::Factor(f) => (rts.is_finite() && rts > 0.0).then_some(f * rts),
            RuleLimit::CatenaryConstant(c) => Some(c * weight),
            RuleLimit::Tension(t) => Some(t),
        }
    }

    /// Whether it applies to weather case `case`.
    pub fn applies(&self, case: &str) -> bool {
        ohl_core::pattern::matches_list(&self.cases, case)
    }

    /// What is wrong with it (none: nothing).
    pub fn problem(&self) -> Option<String> {
        let above_zero = |v: f64| v.is_finite() && v > 0.0;
        let given = usize::from(self.factor != 0.0)
            + usize::from(self.catenary_constant.is_some())
            + usize::from(self.tension.is_some());
        if given > 1 {
            return Some(format!(
                "\"{}\": give one limit — a factor of the RTS, a catenary constant or a tension",
                self.name
            ));
        }
        let (what, value) = match self.limit() {
            RuleLimit::Factor(f) => ("factor of the RTS", f),
            RuleLimit::CatenaryConstant(c) => ("catenary constant", c),
            RuleLimit::Tension(t) => ("tension", t),
        };
        (!above_zero(value)).then(|| format!("\"{}\": the {what} must be above 0", self.name))
    }

    /// Whether it needs rule file version 2 (a catenary constant or a
    /// tension in place of the factor).
    pub fn since_version_2(&self) -> bool {
        self.catenary_constant.is_some() || self.tension.is_some()
    }

    /// The rule as a `[[tension_rule]]` table of a rule file.
    pub fn to_toml(&self) -> String {
        use std::fmt::Write;
        let q = |t: &str| toml::Value::String(t.to_owned()).to_string();
        let list = |v: &[String]| {
            format!(
                "[{}]",
                v.iter().map(|x| q(x)).collect::<Vec<_>>().join(", ")
            )
        };
        let mut t = format!("\n[[tension_rule]]\nname = {}\n", q(&self.name));
        if !self.cases.is_empty() {
            let _ = writeln!(t, "cases = {}", list(&self.cases));
        }
        t.push_str(&crate::calculation::toml_line(self.calculation));
        match self.limit() {
            RuleLimit::Factor(f) => {
                let _ = writeln!(t, "factor = {f:?}");
            }
            RuleLimit::CatenaryConstant(c) => {
                let _ = writeln!(t, "catenary_constant = \"{c:?} m\"");
            }
            RuleLimit::Tension(n) => {
                let _ = writeln!(t, "tension = \"{n:?} N\"");
            }
        }
        if self.measure != TensionMeasure::Max {
            let _ = writeln!(t, "measure = \"{}\"", self.measure.as_str());
        }
        if !self.targets.is_all() {
            let mut parts = Vec::new();
            for (k, v) in [
                ("wire_types", &self.targets.wire_types),
                ("systems", &self.targets.systems),
                ("circuits", &self.targets.circuits),
            ] {
                if !v.is_empty() {
                    parts.push(format!("{k} = {}", list(v)));
                }
            }
            let _ = writeln!(t, "targets = {{ {} }}", parts.join(", "));
        }
        t
    }
}

/// A `[[tension_rule]]` table as read.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawTensionRule {
    name: String,
    #[serde(default)]
    cases: Vec<String>,
    #[serde(default)]
    calculation: Option<ohl_line::condition::Calculation>,
    #[serde(default)]
    factor: Option<f64>,
    #[serde(default)]
    catenary_constant: Option<ohl_core::units::Length>,
    #[serde(default)]
    tension: Option<ohl_core::units::Force>,
    #[serde(default)]
    measure: Option<String>,
    #[serde(default)]
    targets: Option<RawTargets>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTargets {
    #[serde(default)]
    wire_types: Vec<String>,
    #[serde(default)]
    systems: Vec<String>,
    #[serde(default)]
    circuits: Vec<String>,
}

impl RawTensionRule {
    pub(crate) fn resolve(self) -> Result<TensionRule, String> {
        let t = self.targets.unwrap_or(RawTargets {
            wire_types: Vec::new(),
            systems: Vec::new(),
            circuits: Vec::new(),
        });
        let given = usize::from(self.factor.is_some())
            + usize::from(self.catenary_constant.is_some())
            + usize::from(self.tension.is_some());
        if given != 1 {
            return Err(format!(
                "tension rule \"{}\": give one limit — factor (of the RTS), catenary_constant \
                 or tension",
                self.name
            ));
        }
        if self.catenary_constant.is_some() && self.measure.as_deref() == Some("max") {
            return Err(format!(
                "tension rule \"{}\": a catenary constant limits the horizontal tension \
                 (leave measure out)",
                self.name
            ));
        }
        let rule = TensionRule {
            measure: self
                .measure
                .as_deref()
                .map_or(Ok(TensionMeasure::Max), TensionMeasure::parse)
                .map_err(|e| format!("tension rule \"{}\": {e}", self.name))?,
            name: self.name,
            cases: self.cases,
            calculation: self.calculation,
            factor: self.factor.unwrap_or(0.0),
            catenary_constant: self.catenary_constant.map(|c| c.si()),
            tension: self.tension.map(|t| t.si()),
            targets: TensionTargets {
                wire_types: t.wire_types,
                systems: t.systems,
                circuits: t.circuits,
            },
        };
        match rule.problem() {
            Some(e) => Err(format!("tension rule {e}")),
            None => Ok(rule),
        }
    }
}

/// One span of one wire in one weather case under one rule.
#[derive(Debug, Clone, PartialEq)]
pub struct TensionRow {
    /// Index of the rule.
    pub rule: usize,
    /// The weather case.
    pub case: String,
    /// The calculation the wires were solved by (none: each section's
    /// own).
    pub calculation: crate::calculation::Calc,
    /// The section.
    pub section: String,
    /// The span, from 0.
    pub span: usize,
    /// Its wire type.
    pub wire_type: String,
    /// The tension compared (the rule's measure, per wire), N.
    pub tension: f64,
    /// The wire type's RTS, N (0: none given).
    pub rts: f64,
    /// The allowed tension, N: factor × RTS, the rule's tension, or its
    /// catenary constant × the wire's bare weight per metre as strung.
    pub allowed: f64,
    /// Tension / allowed.
    pub usage: f64,
    /// Where it is marked: the most tensioned support (the higher end of
    /// the span; for the horizontal tension too).
    pub at: [f64; 3],
    /// At calculation level 3 ([`envelope`]): the tension of the rigid
    /// solve and of the level-3 solve, N — `tension` is the larger (never
    /// less safe than rigid). None: the rigid solve alone (level 2, or the
    /// case without a level-3 solve).
    pub levels: Option<[f64; 2]>,
    /// The parameters it was found under, in words ("route B's parameters"),
    /// for a section on routes of different parameters: the row is the worst
    /// of them ([`worst_of_sets`], 2026-12-30). None: a section of one set.
    pub under: Option<String>,
}

/// ", under route B's parameters" (nothing for a section of one set): the
/// parameter set `under` after what was found with it.
pub fn under_words(under: Option<&str>) -> String {
    under.map_or(String::new(), |w| format!(", under {w}"))
}

impl TensionRow {
    /// The parameters it was found under, after its values ([`under_words`]).
    pub fn under_words(&self) -> String {
        under_words(self.under.as_deref())
    }

    /// Which solve governs the row: 3 when the level-3 solve's tension is
    /// the larger, else 2 (rigid; also a row of the rigid solve alone).
    pub fn level(&self) -> u8 {
        match self.levels {
            Some([rigid, level]) if level > rigid => 3,
            _ => 2,
        }
    }
}

/// The report of the rigid solves (`rigid`) and of the level-3 solves of
/// the same cases (`level`) merged (calculation level 3, plan of
/// 2026-11-15, phase 5; decided: never less safe than rigid): each span,
/// case and rule once, with the larger tension of the two and both kept
/// ([`TensionRow::levels`]); a row of one solve only (a case without a
/// level-3 solve, a section that did not solve) as it is. The notes of
/// both, each once. With the largest change against rigid, in words.
pub fn envelope(
    rigid: TensionReport,
    level: TensionReport,
    coupled: u8,
) -> (TensionReport, Option<String>) {
    let merged = crate::levels::merge((rigid.rows, rigid.notes), (level.rows, level.notes));
    let change = merged.change.map(|(c, at)| {
        format!(
            "largest change of a span's tension {:+.2} % at {at} (the larger of rigid and level \
             {coupled} checked)",
            c * 100.0
        )
    });
    let report = TensionReport {
        rows: merged.rows,
        notes: merged.notes,
    };
    (report, change)
}

/// The checks of a line whose routes carry parameters, merged (each section
/// under every set its own routes give, 2026-12-30; before, each such section under its first route's set alone):
/// `drawn` with each section under the set it is drawn with, `others` the
/// sections again under each of their other sets
/// ([`crate::parameter_sets::solves_again`]), each [`check_one_set`]'s (at
/// calculation level 3 or 4, `flexible`, with [`envelope`] taken before). Each
/// span, weather case and rule once, with the largest share of what is
/// allowed, and its set named ([`TensionRow::under`]). What is not on the safe
/// side or not checked under another set is said with it.
///
/// Expected cost: none when no route carries parameters; else the sets of the
/// line once and a pass over the rows.
pub fn worst_of_sets(
    line: &Line,
    drawn: TensionReport,
    others: Vec<(crate::parameter_sets::Again, TensionReport)>,
    flexible: bool,
) -> TensionReport {
    use crate::levels::LevelRow;
    let mut out = drawn;
    if !line.has_route_parameters() {
        return out;
    }
    let sets = line.parameter_sets();
    let several = (0..line.sections.len()).filter(|&k| sets.own[k].len() > 1);
    let under: HashMap<&str, String> = several
        .map(|k| (line.sections[k].id.as_str(), sets.words(sets.governing(k))))
        .collect();
    let mut at: HashMap<_, usize> = HashMap::with_capacity(out.rows.len());
    for (k, r) in out.rows.iter_mut().enumerate() {
        r.under = under.get(r.section.as_str()).cloned();
        at.insert(r.key(), k);
    }
    let mut notes = Vec::new();
    for (set, other) in others {
        for mut r in other.rows {
            r.under = Some(set.words.clone());
            match at.get(&r.key()) {
                Some(&k) if r.usage > out.rows[k].usage => out.rows[k] = r,
                Some(_) => {}
                // (Not solved as drawn: said there.)
                None => {
                    at.insert(r.key(), out.rows.len());
                    out.rows.push(r);
                }
            }
        }
        // (A rule without a case is the line's, not the set's; what another
        // section's solve leaves out is said with that one's.)
        let more = (other.notes.into_iter()).filter(|n| {
            crate::not_checked::is_warning(n)
                && !crate::not_checked::is_no_case(n)
                && !out.notes.contains(n)
        });
        notes.extend(more.map(|n| format!("under {}: {n}", set.words)));
    }
    out.rows.sort_by(|a, b| b.usage.total_cmp(&a.usage));
    let rows: HashSet<&str> = out.rows.iter().map(|r| r.section.as_str()).collect();
    let mut checked = Vec::from_iter(line.sections.iter().map(|s| s.id.as_str()));
    checked.retain(|id| rows.contains(id));
    let several: Vec<&&str> = checked
        .iter()
        .filter(|id| under.contains_key(*id))
        .collect();
    if !several.is_empty() {
        notes.push(format!(
            "Section(s) {} on routes of different parameters: the tensions under each set their \
             routes give; per span, weather case and rule the largest share of what is allowed is \
             kept and its parameters named (the safe side; Criteria › Parameters per route).",
            crate::solve_notes::named(&several)
        ));
    }
    let joined = crate::parameter_sets::joined_to_another_set(line, flexible);
    checked.retain(|id| joined.contains(*id));
    if !checked.is_empty() {
        let how = if flexible {
            "is held with another one by a structure that gives way, or joined to it"
        } else {
            "is joined to another one"
        };
        notes.push(format!(
            "NOT ON THE SAFE SIDE: each of section(s) {} {how} by an assembly, a spacer or a \
             jumper, and the two can be under different routes' parameters at the same time; each \
             solve has both under one set. Left out: the two each under its own route's \
             parameters. Why it can be unsafe: what joins them then weighs or moves otherwise and \
             can pull a wire tighter than in any of the solves. Safe: the same parameters on the \
             routes that meet (Criteria › Parameters per route)",
            crate::solve_notes::named(&checked)
        ));
    }
    out.notes.extend(notes);
    out
}

impl crate::levels::LevelRow for TensionRow {
    type Key = (usize, String, crate::calculation::Calc, String, usize);

    fn key(&self) -> Self::Key {
        (
            self.rule,
            self.case.clone(),
            self.calculation,
            self.section.clone(),
            self.span,
        )
    }

    fn value(&self) -> f64 {
        self.tension
    }

    fn place(&self) -> String {
        format!(
            "section {} span {} in {}",
            self.section,
            self.span + 1,
            crate::calculation::label(&self.case, self.calculation)
        )
    }

    fn governs(&self, rigid: &Self) -> bool {
        self.usage > rigid.usage
    }

    fn keep(&mut self, both: [f64; 2]) {
        self.levels = Some(both);
    }

    fn order(&self, other: &Self) -> std::cmp::Ordering {
        other.usage.total_cmp(&self.usage)
    }
}

impl TensionRow {
    /// Whether the tension is within the allowed.
    pub fn passes(&self) -> bool {
        self.tension <= self.allowed
    }
}

/// The result of a check.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TensionReport {
    /// Every span checked, the largest usage first.
    pub rows: Vec<TensionRow>,
    /// What was not checked, and why.
    pub notes: Vec<String>,
}

impl TensionReport {
    /// The rows above their allowed tension.
    pub fn failures(&self) -> impl Iterator<Item = &TensionRow> {
        self.rows.iter().filter(|r| !r.passes())
    }

    /// The points marked in the views: every span above its allowed
    /// tension, else the worst span (the largest usage).
    pub fn marks(&self) -> Vec<[f64; 3]> {
        let failed: Vec<[f64; 3]> = self.failures().map(|r| r.at).collect();
        if failed.is_empty() {
            self.rows.first().map(|r| vec![r.at]).unwrap_or_default()
        } else {
            failed
        }
    }

    /// The results as CSV (one row per span, case and rule; the largest
    /// usage first), each span's structures taken from `line`
    /// ([`Line::span_structures`], 2026-12-02).
    pub fn csv(&self, rules: &[TensionRule], line: &Line) -> String {
        use std::fmt::Write;
        let mut out = String::from(
            "rule,case,section,span,from_structure,to_structure,wire_type,measure,tension_n,rts_n,factor,allowed_n,usage_pct,status,x,y,z,limit,parameters\n",
        );
        for r in &self.rows {
            let rule = &rules[r.rule];
            let [from, to] = line.span_structures(&r.section, r.span);
            let _ = writeln!(
                out,
                "{},{},{},{},{},{},{},{},{:.1},{:.1},{},{:.1},{:.2},{},{:.3},{:.3},{:.3},{},{}",
                ohl_core::text::csv_field(&rule.name),
                ohl_core::text::csv_field(&crate::calculation::label(&r.case, r.calculation)),
                ohl_core::text::csv_field(&r.section),
                r.span + 1,
                ohl_core::text::csv_field(&from),
                ohl_core::text::csv_field(&to),
                ohl_core::text::csv_field(&r.wire_type),
                rule.measured().as_str(),
                r.tension,
                r.rts,
                rule.factor,
                r.allowed,
                100.0 * r.usage,
                if r.passes() { "pass" } else { "fail" },
                r.at[0],
                r.at[1],
                r.at[2],
                ohl_core::text::csv_field(&rule.limit().describe()),
                ohl_core::text::csv_field(r.under.as_deref().unwrap_or_default()),
            );
        }
        out
    }
}

/// Checks `solved` — per weather case (its name), the line's sections
/// solved in it (`SectionShape::section` naming the section) — against
/// `rules`, the RTS of each section's wire type from `library`. A wire
/// type without an RTS (or not in the library) is not checked (a note).
/// A section on a route with a library release of its own is checked
/// against that version of its type, which it is solved with (2026-12-30:
/// against the line's). The notes start with what the solve leaves out
/// ([`crate::solve_notes::of`]).
///
/// Of a line with sections on routes of different parameters: `solved` has them
/// under one set, which the notes say. [`worst_of_sets`] takes them all.
pub fn check(
    line: &Line,
    library: &ohl_cables::Library,
    solved: &[(&str, crate::calculation::Calc, &[SectionShape])],
    rules: &[TensionRule],
    filter: &ohl_weather::CaseFilter,
) -> TensionReport {
    let mut report = check_one_set(line, library, solved, rules, filter);
    crate::solve_notes::add(&mut report.notes, crate::solve_notes::one_set_only(line));
    report
}

/// [`check`] for a caller that gives the result to [`worst_of_sets`]: without
/// the note that the sections are under one parameter set.
pub fn check_one_set(
    line: &Line,
    library: &ohl_cables::Library,
    solved: &[(&str, crate::calculation::Calc, &[SectionShape])],
    rules: &[TensionRule],
    filter: &ohl_weather::CaseFilter,
) -> TensionReport {
    let read = line.reading_wires();
    let line = &*read;
    // The bimetallic model of the wire types (roadmap O22 item 1): above
    // the knee point the default's tension is the lowest of the models.
    let mut report = TensionReport {
        notes: crate::solve_notes::of(
            line,
            Some(library),
            solved.iter().flat_map(|(_, _, shapes)| *shapes),
            crate::solve_notes::Check {
                every_set: true,
                ..crate::solve_notes::Check::FORCES
            },
        ),
        ..TensionReport::default()
    };
    let of_the_solve = report.notes.len();
    // The suspension strings the wire lifts in the cases checked
    // (2026-12-17), one note.
    report
        .notes
        .extend(crate::solve_notes::lifted_in(solved, |case, calc| {
            rules
                .iter()
                .any(|r| r.applies(case) && r.calculation == calc)
        }));
    let mut noted = std::collections::BTreeSet::new();
    for (k, rule) in rules.iter().enumerate() {
        if let Some(e) = rule.problem() {
            report.notes.push(crate::not_checked::note(
                "",
                crate::not_checked::Why::Other(e),
            ));
            continue;
        }
        let mut any = false;
        for (case, calc, shapes) in solved {
            if !rule.applies(case) || rule.calculation != *calc {
                continue;
            }
            any = true;
            for shape in shapes.iter() {
                let Some(section) = line.sections.iter().find(|s| s.id == shape.section) else {
                    continue;
                };
                if !rule.targets.takes(section) {
                    continue;
                }
                let wire = WireLimits::of(line, library, section);
                if rule.allowed(wire.rts, wire.weight).is_none() {
                    if noted.insert(section.cable.clone()) {
                        report.notes.push(format!(
                            "{}: wire type {}: no rated tensile strength; its tension can be \
                             above a share of it: give it in the wire library",
                            crate::not_checked::MARK,
                            section.cable
                        ));
                    }
                    continue;
                }
                span_rows(
                    (k, rule),
                    (case, *calc),
                    section,
                    wire,
                    shape,
                    filter,
                    &mut report.rows,
                );
            }
        }
        if !any {
            report.notes.push(crate::not_checked::note(
                &rule.name,
                crate::not_checked::Why::NoCase(rule.cases.clone()),
            ));
        }
    }
    report.rows.sort_by(|a, b| b.usage.total_cmp(&a.usage));
    // The clamps of the spans checked whose jumpers' loads are estimated,
    // after what the solve leaves out.
    let spans: HashSet<(&str, usize)> = (report.rows.iter())
        .map(|r| (r.section.as_str(), r.span))
        .collect();
    let checked: HashSet<(&str, &str)> = (line.sections.iter())
        .flat_map(|s| {
            let ends = s.points.windows(2).enumerate();
            ends.filter(|(k, _)| spans.contains(&(s.id.as_str(), *k)))
                .flat_map(|(_, ends)| ends.iter().map(|p| (s.id.as_str(), p.structure.as_str())))
        })
        .collect();
    let clamps = wire_note(line, Computed::Tension, &|section, at| {
        checked.contains(&(section, at))
    });
    report.notes.splice(of_the_solve..of_the_solve, clamps);
    report
}

/// What a tension rule's limit needs of a section's wire.
#[derive(Debug, Clone, Copy)]
struct WireLimits {
    /// Rated tensile strength, N (0: none, or the wire type unknown).
    rts: f64,
    /// Bare weight per metre of the wire as strung in the section, N/m.
    weight: f64,
}

impl WireLimits {
    fn of(line: &Line, library: &ohl_cables::Library, section: &ohl_line::Section) -> Self {
        let Some(cable) = library.get(&section.cable) else {
            return Self {
                rts: 0.0,
                weight: 0.0,
            };
        };
        let own = line.bimetallic.apply(cable);
        let weight = ohl_line::solve::strung_cable(section, &own)
            .map_or(cable.weight().si(), |c| c.weight().si());
        Self {
            rts: cable.rated_tensile_strength.si(),
            weight,
        }
    }
}

/// The rows of one section solved (`shape`) in one weather case and
/// calculation under one rule (its index and the rule), pushed to `rows`:
/// every span the `filter` takes — the one implementation of the check
/// ([`check`]) and of sagging to limits ([`sag_to_limits`]). Nothing for a
/// rule whose limit the wire cannot give (a factor without an RTS).
fn span_rows(
    (index, rule): (usize, &TensionRule),
    (case, calculation): (&str, crate::calculation::Calc),
    section: &ohl_line::Section,
    wire: WireLimits,
    shape: &SectionShape,
    filter: &ohl_weather::CaseFilter,
    rows: &mut Vec<TensionRow>,
) {
    let Some(allowed) = rule.allowed(wire.rts, wire.weight) else {
        return;
    };
    for (j, span) in shape.spans.iter().enumerate() {
        // The overrides: the section's and its ends' groups.
        let end = |k: usize| section.points.get(k).map_or("", |p| p.structure.as_str());
        if !filter.takes_span(&section.id, [end(j), end(j + 1)], case) {
            continue;
        }
        let tension = match rule.measured() {
            TensionMeasure::Max => span.max_tension,
            TensionMeasure::Horizontal => span.horizontal_tension,
        };
        let (first, last) = (
            span.points.first().copied().unwrap_or(span.mid_point),
            span.points.last().copied().unwrap_or(span.mid_point),
        );
        rows.push(TensionRow {
            rule: index,
            case: case.to_owned(),
            calculation,
            section: section.id.clone(),
            span: j,
            wire_type: section.cable.clone(),
            tension,
            rts: wire.rts,
            allowed,
            usage: tension / allowed,
            at: if last[2] > first[2] { last } else { first },
            levels: None,
            under: None,
        });
    }
}

/// Seconds a section may take when sagged to limits (the default of
/// `ohl tensions --sag-to-limits`): about 40 trial tensions, each one
/// solve of the section per weather case and calculation of the rules.
pub const SAG_TO_LIMITS_SECONDS: u64 = 60;

/// What governs a section sagged to limits: the row with the largest
/// usage at the tension found.
#[derive(Debug, Clone, PartialEq)]
pub struct Governing {
    /// Index of the rule.
    pub rule: usize,
    /// Its weather case.
    pub case: String,
    /// The calculation it was solved by (none: the section's own).
    pub calculation: crate::calculation::Calc,
    /// The span, from 0.
    pub span: usize,
    /// Tension / allowed there.
    pub usage: f64,
    /// The parameters it governs under, in words, for a section on routes of
    /// different parameters ([`TensionRow::under`]).
    pub under: Option<String>,
}

/// A section sagged to the limits of the tension rules
/// ([`sag_to_limits`]).
#[derive(Debug, Clone, PartialEq)]
pub struct SagToLimits {
    /// The section.
    pub section: String,
    /// The stringing found (a horizontal tension at the section's
    /// stringing temperature, in its stringing's condition); none: not
    /// sagged, `notes` say why.
    pub stringing: Option<ohl_line::Stringing>,
    /// What governs at the tension found (or, stopped early, so far).
    pub governing: Option<Governing>,
    /// Every rule taking the section: its index and largest usage at the
    /// tension found.
    pub usages: Vec<(usize, f64)>,
    /// Trial tensions tried.
    pub trials: usize,
    /// Those of them the wire did not solve at (not the same as above a
    /// rule's limit; said in `notes` where one ended the search).
    pub unsolved: usize,
    /// Whether the search stopped on its time limit (the tension given is
    /// then valid, not the tightest).
    pub stopped: bool,
    /// What the reader must know: why it was not sagged, where it stopped.
    pub notes: Vec<String>,
}

/// The outcome of [`sag_to_limits`].
#[derive(Debug, Clone, PartialEq)]
pub struct SaggedToLimits {
    /// Per section asked, in the line's order.
    pub sections: Vec<SagToLimits>,
    /// The line with the stringings found (the other sections as they
    /// were).
    pub line: Line,
    /// What every reader of the result must know.
    pub notes: Vec<String>,
}

impl SaggedToLimits {
    /// The sections given a stringing: (section id, stringing).
    pub fn stringings(&self) -> impl Iterator<Item = (&str, &ohl_line::Stringing)> {
        self.sections
            .iter()
            .filter_map(|s| Some((s.section.as_str(), s.stringing.as_ref()?)))
    }
}

/// Sags sections of `line` to the limits of `rules`: for each section in
/// the blocks among `sections` (ids; empty: every section), the largest
/// horizontal tension at its stringing temperature and condition
/// ([`ohl_line::StrungAt`]) at which no span exceeds a rule taking it, in
/// the weather cases `weather` each rule applies to and by its calculation
/// (none: the section's own).
///
/// The usage of a trial tension is the largest tension / allowed over
/// those rules, cases and spans ([`check`]'s own rows). It rises with the
/// stringing tension, so the tension is bracketed (from 0.1 × RTS, halved
/// or doubled, never beyond the RTS) and bisected to 10⁻⁶ relative; the
/// result is the bracket's low end rounded down to a newton and solved
/// once more — every rule at or below its limit there, whatever the sets
/// of a wire with curves do (a rule above its limit steps it down, at
/// most 10 times).
///
/// Each section is sagged alone (no shared assembly, no spacer pulls it:
/// the others as they are); check the whole line afterwards
/// ([`check`] on [`SaggedToLimits::line`]). It is sagged with its route's
/// own version of its wire type (2026-12-30: with the line's). The result is the **tightest**
/// line the rules allow: the least sag — and the highest loads on the
/// structures; clearances are to be checked after it, which the notes say.
///
/// **A section on routes of different parameters** is held to the rules under
/// every set it takes, at one stringing (2026-12-30; before, under its first
/// route's alone): as [`worst_of_sets`] checks it.
///
/// Exit clauses: `budget` per section (its time limit, cancellation): the
/// bracket's low end is then given, valid but not the tightest, and said;
/// 60 trials at most.
///
/// Expected cost: about 40 trials per section, each one section solve per
/// weather case, calculation of the rules and parameter set the section takes
/// (10–100 ms for 10 spans; a stringing after creep or load works its initial
/// tension back in each).
pub fn sag_to_limits(
    line: &Line,
    library: &ohl_cables::Library,
    rules: &[TensionRule],
    weather: &[ohl_weather::WeatherCase],
    sections: &[String],
    filter: &ohl_weather::CaseFilter,
    budget: &ohl_core::budget::Budget,
) -> SaggedToLimits {
    let mut out = SaggedToLimits {
        sections: Vec::new(),
        // (Its wire types as they were: the trials alone read the routes'.)
        line: line.clone(),
        notes: vec![
            "sagged to the limits: the tightest line the tension rules allow — the least sag \
             and the highest loads on the structures; check the clearances and the structures \
             after it"
                .to_owned(),
            "each section sagged alone (sections sharing an assembly or a spacer: the others \
             as they are): check the wire tensions of the whole line afterwards"
                .to_owned(),
        ],
    };
    let read = line.reading_wires();
    let line = &*read;
    for (k, rule) in rules.iter().enumerate() {
        if let Some(e) = rule.problem() {
            out.notes.push(format!(
                "NOT ON THE SAFE SIDE: {e}: rule {} left out, and the tensions found can be above \
                 what it is meant to allow. Safe: its limit given",
                k + 1
            ));
        }
    }
    out.notes.extend(rigid_trials(line.solver.structures));
    let asked: HashSet<&str> = sections.iter().map(String::as_str).collect();
    let on = |section: &str, _: &str| asked.is_empty() || asked.contains(section);
    out.notes.extend(wire_note(line, Computed::Stringing, &on));
    let again = crate::parameter_sets::again_of_own_routes(line);
    let of_sets = (!again.is_empty()).then(|| {
        let index = ohl_line::index::LineIndex::of(line);
        (index, line.parameter_sets())
    });
    let mut several = Vec::new();
    for (k, section) in line.sections.iter().enumerate() {
        if !sections.is_empty() && !sections.contains(&section.id) {
            continue;
        }
        // Under its own routes' parameters, once for every trial; and under
        // each other set it takes.
        let own = line.for_section_alone(section);
        let mut under: Vec<UnderSet> = Vec::new();
        if let Some((index, _)) = &of_sets {
            let others = again.iter().filter(|a| a.sections.contains(&section.id));
            under.extend(others.map(|a| UnderSet {
                line: Cow::Owned(crate::parameter_sets::alone(line, index, k, a)),
                words: Some(a.words.clone()),
            }));
        }
        if !under.is_empty() {
            several.push(&section.id);
        }
        let first = UnderSet {
            line: Cow::Borrowed(own.as_deref().unwrap_or(line)),
            words: (of_sets.as_ref().filter(|_| !under.is_empty()))
                .map(|(_, sets)| sets.words(sets.governing(k))),
        };
        under.insert(0, first);
        let sagged = sag_section(&under, library, rules, weather, section, filter, budget);
        if let (Some(s), Some(target)) = (
            &sagged.stringing,
            out.line.sections.iter_mut().find(|s| s.id == section.id),
        ) {
            target.stringing = s.clone();
        }
        out.sections.push(sagged);
    }
    for id in sections {
        if !line.sections.iter().any(|s| &s.id == id) {
            out.notes.push(format!("no section {id}"));
        }
    }
    if !several.is_empty() {
        out.notes.push(format!(
            "Section(s) {} on routes of different parameters: held to the rules under each set \
             their routes give, and the parameters that govern named (the safe side; Criteria › \
             Parameters per route).",
            crate::solve_notes::named(&several)
        ));
    }
    out
}

/// The line a section is sagged on under one of the parameter sets it takes.
struct UnderSet<'a> {
    line: Cow<'a, Line>,
    /// The set in words; none for a section of one set.
    words: Option<String>,
}

/// A section under one of its sets, strung at the trial tensions.
struct Trial<'a> {
    line: &'a Line,
    words: Option<&'a String>,
    /// The section, its wire type the set's.
    section: ohl_line::Section,
    wire: WireLimits,
    /// The rules taking it whose limit its wire can give.
    taking: Vec<(usize, &'a TensionRule)>,
    strung: crate::implausible::Strung<'a>,
}

impl<'a> Trial<'a> {
    fn of(
        under: &'a UnderSet<'_>,
        library: &ohl_cables::Library,
        rules: &'a [TensionRule],
        section: &ohl_line::Section,
    ) -> Self {
        let line: &Line = &under.line;
        // (Its wire type as the set reads it.)
        let section = (line.section_by_id(&section.id)).map_or_else(
            || section.clone(),
            |s| ohl_line::Section {
                cable: s.cable.clone(),
                ..section.clone()
            },
        );
        let wire = WireLimits::of(line, library, &section);
        let taking = (rules.iter().enumerate())
            .filter(|(_, r)| r.problem().is_none() && r.targets.takes(&section))
            .filter(|(_, r)| r.allowed(wire.rts, wire.weight).is_some())
            .collect();
        Self {
            line,
            words: under.words.as_ref(),
            section,
            wire,
            taking,
            strung: crate::implausible::Strung::of(line),
        }
    }
}

/// The note where the line asks for the structures' flexibility (calculation
/// level 3 or 4), which the trial solves do not take.
fn rigid_trials(asked: ohl_line::StructuresInSolve) -> Option<String> {
    (!asked.is_default()).then(|| {
        format!(
            "NOT ON THE SAFE SIDE: the stringings are found with the structures rigid \
             (calculation level 2), although the line asks for {}. Left out: structures that \
             give under the wires' pull, which moves tension from one span to another; in a span \
             it can then be above what the rules allow. Safe: Checks › Wire tensions with the \
             stringings found, which takes the line's level",
            asked.describe()
        )
    })
}

/// What the rules taking `section` ask that sagging it to the limits cannot
/// keep: a factor of a rated tensile strength its wire does not give, a
/// weather case that is not among those given (`names`). Each NOT ON THE
/// SAFE SIDE: the tension found is the largest the *other* rules and cases
/// allow (2026-12-24: before, not said).
fn left_out(
    rules: &[TensionRule],
    section: &ohl_line::Section,
    wire: WireLimits,
    names: &[&str],
) -> Vec<String> {
    let taking = rules
        .iter()
        .filter(|r| r.problem().is_none() && r.targets.takes(section));
    let mut out = Vec::new();
    for r in taking {
        if r.allowed(wire.rts, wire.weight).is_none() {
            out.push(format!(
                "NOT ON THE SAFE SIDE: rule \"{}\" ({}) left out: wire type {} has no rated tensile \
                 strength; the tension found can be above the share of it that is allowed. Safe: \
                 the strength in the wire library",
                r.name,
                r.limit().describe(),
                section.cable
            ));
            continue;
        }
        let missing: Vec<&str> = r
            .cases
            .iter()
            .filter(|p| !names.iter().any(|n| ohl_core::pattern::matches(p, n)))
            .map(String::as_str)
            .collect();
        if !missing.is_empty() {
            out.push(format!(
                "NOT ON THE SAFE SIDE: rule \"{}\": weather case(s) {} not among those of the \
                 project: the tension found can be above what is allowed in them. Safe: the cases \
                 in the weather case library under these names",
                r.name,
                missing.join(", ")
            ));
        }
    }
    out
}

/// The largest usage of `rows`.
fn worst(rows: &[TensionRow]) -> f64 {
    rows.iter().map(|r| r.usage).fold(0.0, f64::max)
}

/// The tension written ([`whole_newtons`]).
struct Written {
    /// The tension, N.
    tension: f64,
    /// Its rows; or, when no trial kept the rules, what the last one did,
    /// in words ("did not solve (…)").
    rows: Result<Vec<TensionRow>, String>,
    /// The last tension the wire did not solve at, with why.
    refused: Option<(f64, String)>,
}

/// The tension found, `lo`, as whole newtons, solved there once more by
/// `rows_at`; a rule above its limit (a set growing faster than the
/// tension) or a trial that does not solve steps it down, ten times at
/// most.
fn whole_newtons(
    lo: f64,
    rows_at: &mut dyn FnMut(f64) -> Result<Vec<TensionRow>, String>,
) -> Written {
    let mut out = Written {
        tension: lo.floor().max(1.0),
        rows: Err(String::new()),
        refused: None,
    };
    for _ in 0..10 {
        match rows_at(out.tension) {
            Ok(rows) if worst(&rows) <= 1.0 + 1e-8 => {
                out.rows = Ok(rows);
                break;
            }
            Ok(rows) => {
                out.rows = Err(format!(
                    "is not solved itself; just above it a rule is at {:.4} % of its limit",
                    100.0 * worst(&rows)
                ));
            }
            Err(e) => {
                out.rows = Err(format!(
                    "is not solved itself; just above it the wire did not solve ({e})"
                ));
                out.refused = Some((out.tension, e));
            }
        }
        out.tension = (out.tension * (1.0 - 1e-6)).floor();
    }
    out
}

/// The note of a section with no tension found because up to `tension` its
/// solve lost some of its wire; `slack`: a trial there, and why; `above`: what
/// ended the search above it.
fn not_sagged(above: &str, tension: f64, slack: &(f64, String)) -> String {
    let (at, why) = slack;
    format!(
        "NOT CHECKED, not sagged: {above}up to {tension:.0} N the wire is too slack to be \
         solved. At {at:.0} N: {why}"
    )
}

/// One section of [`sag_to_limits`], held to the rules under each of the sets
/// `under`.
fn sag_section(
    under: &[UnderSet],
    library: &ohl_cables::Library,
    rules: &[TensionRule],
    weather: &[ohl_weather::WeatherCase],
    section: &ohl_line::Section,
    filter: &ohl_weather::CaseFilter,
    budget: &ohl_core::budget::Budget,
) -> SagToLimits {
    let mut result = SagToLimits {
        section: section.id.clone(),
        stringing: None,
        governing: None,
        usages: Vec::new(),
        trials: 0,
        unsolved: 0,
        stopped: false,
        notes: Vec::new(),
    };
    if section.stringing.clipped() {
        result
            .notes
            .push("clipped in: only a section in the blocks is sagged".into());
        return result;
    }
    let mut each: Vec<Trial> = (under.iter())
        .map(|u| Trial::of(u, library, rules, section))
        .collect();
    let names: Vec<&str> = weather.iter().map(|c| c.name.as_str()).collect();
    let solves: Vec<Vec<(usize, crate::calculation::Calc)>> = (each.iter())
        .map(|t| {
            crate::calculation::solves(
                &names,
                &t.taking,
                |(_, r), c| r.applies(c),
                |(_, r)| r.calculation,
            )
        })
        .collect();
    if solves.iter().all(Vec::is_empty) {
        result.notes.push(
            "no tension rule limits it in the weather cases given (its wire type, its cases, \
             a factor without a rated tensile strength): not sagged"
                .into(),
        );
        return result;
    }
    for t in &each {
        crate::solve_notes::add(
            &mut result.notes,
            left_out(rules, &t.section, t.wire, &names),
        );
    }
    let rts = (each.iter().map(|t| t.wire.rts))
        .filter(|r| r.is_finite() && *r > 0.0)
        .fold(f64::INFINITY, f64::min);
    // Every rule taking it, under any of its sets.
    let taking: std::collections::BTreeSet<usize> = (each.iter())
        .flat_map(|t| t.taking.iter().map(|(index, _)| *index))
        .collect();
    let (temperature, condition) = (
        section.stringing.temperature(),
        section.stringing.condition(),
    );
    let stringing = |tension: f64| ohl_line::Stringing::Tension {
        horizontal_tension: tension,
        temperature,
        condition,
    };
    // The rows of the section strung at a trial tension.
    let trials = std::cell::Cell::new(0usize);
    let unsolved = std::cell::Cell::new(0usize);
    // The last trial that solved: the weather case's place, the section, once
    // per set.
    let last = std::cell::RefCell::new(Vec::<(usize, SectionShape)>::new());
    // Why the last trial's solve is none, where it lost some of the wire
    // ([`crate::implausible`]): strung too slack for its clamps, so a larger
    // tension can be sound.
    let slack = std::cell::RefCell::new(None::<String>);
    let mut solve_at = |tension: f64| -> Result<Vec<TensionRow>, String> {
        trials.set(trials.get() + 1);
        slack.replace(None);
        let mut solved = Vec::with_capacity(solves.iter().map(Vec::len).sum());
        let mut rows = Vec::new();
        for (t, solves) in each.iter_mut().zip(&solves) {
            let said = |why: String| match t.words {
                Some(w) => format!("under {w}: {why}"),
                None => why,
            };
            t.section.stringing = stringing(tension);
            for &(k, calc) in solves {
                t.section.calculation = calc.unwrap_or(section.calculation);
                let shape = ohl_line::solve::solve_one(t.line, &t.section, library, &weather[k])
                    .map_err(|e| said(e.to_string()))?;
                let lost = (library.get(&t.section.cable))
                    .and_then(|cable| t.strung.alone(&t.section, cable, &weather[k], &shape));
                if let Some(why) = lost.map(said) {
                    slack.replace(Some(why.clone()));
                    return Err(why);
                }
                let first = rows.len();
                for &(index, rule) in &t.taking {
                    if rule.calculation == calc && rule.applies(names[k]) {
                        span_rows(
                            (index, rule),
                            (names[k], calc),
                            &t.section,
                            t.wire,
                            &shape,
                            filter,
                            &mut rows,
                        );
                    }
                }
                for r in &mut rows[first..] {
                    r.under = t.words.cloned();
                }
                solved.push((k, shape));
            }
        }
        last.replace(solved);
        Ok(rows)
    };
    let mut rows_at =
        |tension: f64| solve_at(tension).inspect_err(|_| unsolved.set(unsolved.get() + 1));
    let run = budget.start();
    // The bracket: within the rules at `lo`, beyond them at `hi`.
    // (Of several sets' wires the weakest one's strength.)
    let ceiling = rts;
    let start = if ceiling.is_finite() {
        0.1 * ceiling
    } else {
        10_000.0
    };
    let mut lo = start;
    let mut kept: Option<Vec<TensionRow>> = None;
    let mut last_error = None;
    // The low end is too slack to be solved: the first trial that was, and
    // why. No tension is found until a trial above it keeps the rules.
    let mut too_slack: Option<(f64, String)> = None;
    for _ in 0..12 {
        match rows_at(lo) {
            Ok(rows) if rows.is_empty() => {
                result
                    .notes
                    .push("none of its spans is checked in these cases: not sagged".into());
                (result.trials, result.unsolved) = (trials.get(), unsolved.get());
                return result;
            }
            Ok(rows) if worst(&rows) <= 1.0 => {
                kept = Some(rows);
                break;
            }
            Ok(_) => last_error = None,
            Err(e) => {
                too_slack = slack.take().map(|why| (lo, why));
                if too_slack.is_some() {
                    break;
                }
                last_error = Some(e);
            }
        }
        lo /= 2.0;
    }
    if kept.is_none() && too_slack.is_none() {
        result.notes.push(match last_error {
            Some(e) => format!("not sagged: not solved at {:.2} kN: {e}", 2.0 * lo / 1000.0),
            None => format!(
                "not sagged: the rules are not met even at {:.2} kN",
                2.0 * lo / 1000.0
            ),
        });
        (result.trials, result.unsolved) = (trials.get(), unsolved.get());
        return result;
    }
    let mut hi = lo;
    let mut bounded = false;
    // What the high end is: a tension beyond the rules (none), or one the
    // wire did not solve at, with why.
    let mut refused: Option<(f64, String)> = None;
    while !bounded && trials.get() < 30 {
        if hi >= ceiling {
            break;
        }
        hi = (hi * 2.0).min(ceiling);
        match rows_at(hi) {
            Ok(rows) if worst(&rows) <= 1.0 => {
                (lo, kept) = (hi, Some(rows));
            }
            // Still too slack.
            Err(_) if kept.is_none() && slack.take().is_some() => lo = hi,
            // Beyond the rules, or not solved there: the high end.
            Ok(_) => (bounded, refused) = (true, None),
            Err(e) => (bounded, refused) = (true, Some((hi, e))),
        }
    }
    if !bounded && kept.is_some() {
        result.notes.push(format!(
            "not sagged: the rules do not limit the stringing tension below {:.2} kN{}",
            hi / 1000.0,
            if ceiling.is_finite() {
                " (the wire's rated tensile strength)"
            } else {
                ""
            }
        ));
        (result.trials, result.unsolved) = (trials.get(), unsolved.get());
        return result;
    }
    while hi - lo > 1e-6 * hi && trials.get() < 60 {
        if let Err(e) = run.check() {
            result.stopped = true;
            result.notes.push(format!(
                "{e}: stopped at [{lo:.1}, {hi:.1}] N{}",
                if kept.is_some() {
                    " — the low end is a valid stringing, not the tightest"
                } else {
                    ""
                }
            ));
            break;
        }
        let mid = 0.5 * (lo + hi);
        match rows_at(mid) {
            Ok(rows) if worst(&rows) <= 1.0 => (lo, kept) = (mid, Some(rows)),
            Ok(_) => (hi, refused) = (mid, None),
            Err(_) if kept.is_none() && slack.take().is_some() => lo = mid,
            Err(e) => (hi, refused) = (mid, Some((mid, e))),
        }
    }
    let Some(mut kept) = kept else {
        let above = match &refused {
            _ if !bounded => String::new(),
            Some((_, why)) => format!("at {hi:.0} N the wire did not solve ({why}), and "),
            None => format!("the rules allow less than {:.0} N, and ", hi.ceil()),
        };
        let slack = too_slack.unwrap_or_default();
        result.notes.push(not_sagged(&above, lo.floor(), &slack));
        (result.trials, result.unsolved) = (trials.get(), unsolved.get());
        return result;
    };
    let written = whole_newtons(lo, &mut rows_at);
    if let (Err(_), Some(why)) = (&written.rows, slack.take()) {
        // (Within some newtons of the slackest that solves.)
        let at = written.tension;
        result.notes.push(not_sagged("", at, &(at, why)));
        (result.trials, result.unsolved) = (trials.get(), unsolved.get());
        return result;
    }
    let tension = written.tension;
    if let Some(e) = written.refused {
        refused = Some(e);
    }
    match written.rows {
        Ok(rows) => kept = rows,
        Err(why) => result.notes.push(format!(
            "NOT CHECKED, NOT ON THE SAFE SIDE: the tension found, {:.3} kN, {why}. The shares of \
             the limits are those of the last trial that kept the rules, {:.3} kN. Safe: Checks › \
             Wire tensions with the stringing found",
            tension / 1000.0,
            lo / 1000.0
        )),
    }
    if let Some((at, why)) = &refused
        && worst(&kept) < 1.0 - 1e-4
    {
        result.notes.push(format!(
            "HANGS LOWER THAN THE RULES ALLOW: only {:.1} % of the limit is reached, because the \
             wire did not solve at {:.3} kN ({why}); {} of {} trials did not solve. The wire can \
             perhaps be strung tighter. Safe for the tension. NOT ON THE SAFE SIDE for the height: \
             so strung, it hangs lower than the rules allow. Check the clearances with the tension \
             found; to look for a higher one, compute the wire with a linear model (Wires library)",
            100.0 * worst(&kept),
            at / 1000.0,
            unsolved.get(),
            trials.get()
        ));
    }
    if worst(&kept) > 1.0 + 1e-8 {
        result
            .notes
            .push("not sagged: no tension just below the limit keeps every rule".into());
        (result.trials, result.unsolved) = (trials.get(), unsolved.get());
        return result;
    }
    (result.trials, result.unsolved) = (trials.get(), unsolved.get());
    // What the solves at the tension found say of themselves.
    let last = last.take();
    result.notes.extend(crate::solve_notes::lowest_tension(
        last.iter().map(|(_, shape)| shape),
    ));
    result.notes.extend(crate::solve_notes::of_states(
        last.iter()
            .map(|(k, shape)| (names[*k], std::slice::from_ref(shape))),
    ));
    result.stringing = Some(stringing(tension));
    result.governing = kept
        .iter()
        .max_by(|a, b| a.usage.total_cmp(&b.usage))
        .map(|r| Governing {
            rule: r.rule,
            case: r.case.clone(),
            calculation: r.calculation,
            span: r.span,
            usage: r.usage,
            under: r.under.clone(),
        });
    result.usages = taking
        .into_iter()
        .map(|index| {
            let usage = kept
                .iter()
                .filter(|r| r.rule == index)
                .map(|r| r.usage)
                .fold(0.0, f64::max);
            (index, usage)
        })
        .collect();
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::RuleSet;

    /// On the example line, still air at 15 °C, an INVENTED factor 0.2 of
    /// the RTS (not from any code): every span checked once per rule; the
    /// maximum tension of a span by hand — at its higher support the
    /// catenary's T = H + w (z_support − z_low), w the wire's weight per
    /// metre (the conserved weight differs by its strain, 0.1 % here) —
    /// gives its usage T / (0.2 RTS); the horizontal measure H / (0.2 RTS)
    /// exactly; sorted by usage; the marks at the higher support.
    #[test]
    fn usage_by_hand_on_the_example_line() {
        use ohl_core::units::Temperature;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let line =
            Line::load(&root.join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap();
        let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
        let case = ohl_weather::WeatherCase::still("everyday", Temperature::from_celsius(15.0));
        let shapes: Vec<SectionShape> = ohl_line::solve::solve_line(&line, &library, &case)
            .into_iter()
            .map(Result::unwrap)
            .collect();
        let rules = vec![
            TensionRule {
                factor: 0.2,
                ..TensionRule::blank("max, invented 0.2")
            },
            TensionRule {
                factor: 0.2,
                measure: TensionMeasure::Horizontal,
                cases: vec!["every*".into()],
                ..TensionRule::blank("horizontal, invented 0.2")
            },
            TensionRule {
                factor: 0.2,
                cases: vec!["ice".into()],
                ..TensionRule::blank("not in this case")
            },
        ];
        let report = check(
            &line,
            &library,
            &[("everyday", None, &shapes)],
            &rules,
            &Default::default(),
        );
        let spans: usize = shapes.iter().map(|s| s.spans.len()).sum();
        assert_eq!(report.rows.len(), 2 * spans);
        // The section override (decided 2026-10-25): the first section's
        // groups lack "everyday": its spans left out; the structure
        // override with a structure's groups lacking it: the spans at it.
        let groups = vec![ohl_weather::CaseGroup {
            name: "snow".into(),
            description: String::new(),
            cases: vec!["heavy snow".into()],
            ..Default::default()
        }];
        let snow = ["snow".to_owned()];
        let first = &line.sections[0];
        let filter = ohl_weather::CaseFilter {
            sections: Some(ohl_weather::OwnCases::new(
                [(first.id.as_str(), &snow[..])],
                &groups,
            )),
            structures: None,
        };
        let r = check(
            &line,
            &library,
            &[("everyday", None, &shapes)],
            &rules,
            &filter,
        );
        let first_spans = first.points.len() - 1;
        assert_eq!(r.rows.len(), 2 * (spans - first_spans));
        assert!(r.rows.iter().all(|x| x.section != first.id));
        let at = first.points[0].structure.clone();
        let filter = ohl_weather::CaseFilter {
            structures: Some(ohl_weather::OwnCases::new(
                [(at.as_str(), &snow[..])],
                &groups,
            )),
            sections: None,
        };
        let r = check(
            &line,
            &library,
            &[("everyday", None, &shapes)],
            &rules,
            &filter,
        );
        assert!(r.rows.len() < 2 * spans);
        assert!(r.rows.iter().all(|x| {
            let s = line.sections.iter().find(|s| s.id == x.section).unwrap();
            s.points[x.span].structure != at && s.points[x.span + 1].structure != at
        }));
        assert!(report.notes.iter().any(|n| n.contains("not in this case")));
        assert!(report.rows.windows(2).all(|w| w[0].usage >= w[1].usage));
        let section = &line.sections[0];
        let cable = library.get(&section.cable).unwrap();
        let rts = cable.rated_tensile_strength.si();
        let w = cable.weight().si();
        let span = &shapes[0].spans[0];
        let (a, b) = (span.points[0], *span.points.last().unwrap());
        let high = if b[2] > a[2] { b } else { a };
        let by_hand = span.horizontal_tension + w * (high[2] - span.low_point[2]);
        let row = |rule: usize| {
            report
                .rows
                .iter()
                .find(|r| r.rule == rule && r.section == section.id && r.span == 0)
                .unwrap()
        };
        let max = row(0);
        assert!(
            (max.usage - by_hand / (0.2 * rts)).abs() < 0.005 * max.usage,
            "{} against {}",
            max.usage,
            by_hand / (0.2 * rts)
        );
        assert_eq!(max.at, high);
        assert_eq!(max.allowed, 0.2 * rts);
        assert_eq!(max.passes(), max.usage <= 1.0);
        let h = row(1);
        assert_eq!(h.usage, span.horizontal_tension / (0.2 * rts));
        assert!(h.usage < max.usage);
        let csv = report.csv(&rules, &line);
        assert!(csv.starts_with(
            "rule,case,section,span,from_structure,to_structure,wire_type,measure,tension_n"
        ));
        // Each row's span's structures, in the line's direction.
        let first = &report.rows[0];
        let [from, to] = line.span_structures(&first.section, first.span);
        assert!(!from.is_empty() && !to.is_empty());
        assert!(
            csv.lines()
                .nth(1)
                .unwrap()
                .contains(&format!(",{},{from},{to},", first.span + 1)),
            "{csv}"
        );
        assert_eq!(csv.lines().count(), 1 + 2 * spans);
        // Every span within 0.2 RTS at 15 °C: the worst marked.
        assert_eq!(report.failures().count(), 0);
        assert_eq!(report.marks(), vec![report.rows[0].at]);
        // A factor so small that every span fails: every span marked.
        let tight = vec![TensionRule {
            factor: 0.01,
            ..TensionRule::blank("tight")
        }];
        let r = check(
            &line,
            &library,
            &[("everyday", None, &shapes)],
            &tight,
            &Default::default(),
        );
        assert_eq!(r.failures().count(), spans);
        assert_eq!(r.marks().len(), spans);
    }

    /// A rule file with tension rules reads and writes them back; one
    /// without reads as before (none).
    #[test]
    fn tension_rules_in_a_rule_file() {
        let text = "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"t\"\n\
            [[tension_rule]]\nname = \"ice\"\ncases = [\"ice*\"]\nfactor = 0.5\n\
            [[tension_rule]]\nname = \"everyday H\"\nfactor = 0.2\nmeasure = \"horizontal\"\n\
            targets = { wire_types = [\"acsr-*\"], circuits = [\"North\"] }\n";
        let set = RuleSet::parse(text).unwrap();
        assert!(set.rules.is_empty());
        assert_eq!(set.tension_rules.len(), 2);
        let (a, b) = (&set.tension_rules[0], &set.tension_rules[1]);
        assert_eq!((a.factor, a.measure), (0.5, TensionMeasure::Max));
        assert!(a.applies("ice heavy") && !a.applies("everyday"));
        assert!(a.targets.is_all());
        assert_eq!(b.measure, TensionMeasure::Horizontal);
        assert_eq!(b.targets.circuits, ["North"]);
        assert!(set.is_for(crate::rules::PresetCheck::Tension));
        assert!(!set.is_for(crate::rules::PresetCheck::Vertical));
        let back = RuleSet::parse(&set.to_toml()).unwrap();
        assert_eq!(back.tension_rules, set.tension_rules);
        // Old files: no tension rule.
        let old = RuleSet::parse(
            "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"o\"\n[[rule]]\nname = \"g\"\n\
             target = \"ground\"\nvertical = \"7 m\"\n",
        )
        .unwrap();
        assert!(old.tension_rules.is_empty());
        assert!(!old.is_for(crate::rules::PresetCheck::Tension));
        // A factor of 0 or below is refused; a wrong measure too.
        for bad in ["factor = 0.0", "factor = 0.5\nmeasure = \"mean\""] {
            let e = RuleSet::parse(&format!(
                "format = \"ohl-clearance-rules\"\nversion = 1\n[[tension_rule]]\nname = \"x\"\n{bad}\n"
            ))
            .unwrap_err();
            assert!(e.contains("tension rule"), "{e}");
        }
    }
}

#[cfg(test)]
mod sag_tests {
    use super::*;
    use crate::rules::RuleSet;
    use ohl_core::units::Temperature;
    use ohl_line::{Stringing, StrungAt};

    fn example() -> (Line, ohl_cables::Library) {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        (
            Line::load(&root.join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap(),
            ohl_cables::Library::load(&root.join("libraries/cables")).unwrap(),
        )
    }

    fn budget() -> ohl_core::budget::Budget {
        ohl_core::budget::Budget::new().time_limit(std::time::Duration::from_secs(120))
    }

    /// The clamps whose jumpers' loads are estimated: said with the tensions
    /// of the spans checked and with the stringing found of the sections asked
    /// for, each in its own words; with the jumpers' own pull only with the
    /// stringing, whose trials do not take it.
    #[test]
    fn the_clamps_with_an_estimated_jumper_are_said() {
        let (mut line, library) = example();
        let case = ohl_weather::WeatherCase::still("everyday", Temperature::from_celsius(15.0));
        let shapes: Vec<SectionShape> = ohl_line::solve::solve_line(&line, &library, &case)
            .into_iter()
            .map(Result::unwrap)
            .collect();
        let said = |notes: &[String], words: &str| -> Option<String> {
            let mut of = notes.iter().filter(|n| n.contains(words));
            let one = of.next().cloned();
            assert!(of.next().is_none(), "{notes:?}");
            one
        };
        let checked = |line: &Line, shapes: &[SectionShape]| {
            let rules = [TensionRule {
                factor: 0.2,
                ..TensionRule::blank("invented")
            }];
            let solved = [("everyday", None, shapes)];
            let r = check(line, &library, &solved, &rules, &Default::default());
            said(&r.notes, "for the tension of the wires at the clamps")
        };
        let all = checked(&line, &shapes).unwrap();
        assert!(all.contains("pull harder than computed"), "{all}");
        assert!(all.contains("on tension strings"), "{all}");
        // One section alone: fewer clamps, or none.
        let one = checked(&line, &shapes[..1]);
        assert!(one.is_none_or(|n| n.len() < all.len()));
        assert_eq!(checked(&line, &[]), None);
        let found = |line: &Line, sections: &[String]| {
            let of = (&Default::default(), &budget());
            let r = sag_to_limits(line, &library, &[], &[], sections, of.0, of.1);
            said(&r.notes, "for the stringing found")
        };
        let ids: Vec<String> = line.sections.iter().map(|s| s.id.clone()).collect();
        let every = found(&line, &[]).unwrap();
        assert!(every.contains("than the rules allow"), "{every}");
        assert_eq!(found(&line, &ids).as_ref(), Some(&every));
        assert_eq!(found(&line, &["gone".into()]), None);
        line.solver.jumper_loads = ohl_line::JumperLoads::Pull;
        assert_eq!(checked(&line, &shapes), None);
        assert_eq!(found(&line, &[]), Some(every));
    }

    /// S1 sagged to `limit` N of horizontal tension in still air at 15 °C.
    fn sagged(line: &Line, library: &ohl_cables::Library, limit: f64) -> SagToLimits {
        let still = ohl_weather::WeatherCase::still("still", Temperature::from_celsius(15.0));
        let rule = TensionRule {
            cases: vec!["still".into()],
            measure: TensionMeasure::Horizontal,
            tension: Some(limit),
            ..TensionRule::blank("invented")
        };
        let of = (&Default::default(), &budget());
        let id = [line.sections[0].id.clone()];
        let mut out = sag_to_limits(line, library, &[rule], &[still], &id, of.0, of.1);
        let found = out.sections.remove(0);
        if let Some(Stringing::Tension { .. }) = &found.stringing {
            let case = ohl_weather::WeatherCase::still("still", Temperature::from_celsius(15.0));
            let s = &out.line.sections[0];
            let shape = ohl_line::solve::solve_one(&out.line, s, library, &case).unwrap();
            let lost = crate::implausible::section(&out.line, s, library, &case, &shape);
            assert_eq!(lost, None, "{limit} N");
        }
        found
    }

    /// The example line, its wire types, and route "branch" (S3) on a release
    /// of its own of S3's: 25 % heavier and of 25 % less strength (INVENTED).
    fn with_a_routes_own_wire() -> (Line, ohl_cables::Library) {
        use ohl_line::route_libraries::{RouteLibraries, RouteLibrary};
        let (mut line, mut library) = example();
        let own = concat!(env!("CARGO_MANIFEST_DIR"), "/../../libraries/cables/");
        let own = std::fs::read_to_string(format!("{own}acsr-examples.ohlw")).unwrap();
        let own = own
            .replace("-26-7\"", "-26-7__2\"")
            .replace("\"31200 lbf\"", "\"23400 lbf\"")
            .replace("\"1.094 lbm/ft\"", "\"1.3675 lbm/ft\"");
        let at = std::path::Path::new("own.ohlw");
        library.add_toml(at, &own).unwrap();
        let cable = line.sections[2].cable.clone();
        let entry = [(cable.clone(), format!("{cable}__2"))].into();
        line.route_libraries = std::sync::Arc::new(RouteLibraries {
            sets: vec![RouteLibrary {
                routes: vec!["branch".into()],
                entries: [("cables".into(), entry)].into(),
                words: String::new(),
            }],
            ..RouteLibraries::default()
        });
        let wires = line.route_wires().sections;
        assert_eq!(wires, [cable.clone(), cable.clone(), format!("{cable}__2")]);
        (line, library)
    }

    /// [`with_a_routes_own_wire`] with every structure on both routes: each
    /// section under the line's wire and under the branch's.
    fn on_both_routes() -> (Line, ohl_cables::Library) {
        let (mut line, library) = with_a_routes_own_wire();
        let both: Vec<String> = line.routes.iter().map(|r| r.id.clone()).collect();
        for s in &mut line.structures {
            s.routes = both.clone();
        }
        (line, library)
    }

    fn still() -> ohl_weather::WeatherCase {
        ohl_weather::WeatherCase::still("still", Temperature::from_celsius(15.0))
    }

    /// The horizontal tension at 15 °C within 0.2 of the strength.
    fn fifth_of_the_strength() -> TensionRule {
        TensionRule {
            cases: vec!["still".into()],
            measure: TensionMeasure::Horizontal,
            factor: 0.2,
            ..TensionRule::blank("invented")
        }
    }

    /// The check of `line`, each section under every set it takes.
    fn every_set(line: &Line, library: &ohl_cables::Library) -> TensionReport {
        let rule = [fifth_of_the_strength()];
        let of = |line: &Line, on: &dyn Fn(&str) -> bool| {
            let shapes: Vec<SectionShape> = ohl_line::solve::solve_line(line, library, &still())
                .into_iter()
                .map(Result::unwrap)
                .filter(|s| on(&s.section))
                .collect();
            let solved = [("still", None, &shapes[..])];
            check_one_set(line, library, &solved, &rule, &Default::default())
        };
        let others = (crate::parameter_sets::solves_again(line, &|_| true, false).into_iter())
            .map(|a| {
                let report = of(&a.line, &|id| a.set.sections.contains(id));
                (a.set, report)
            })
            .collect();
        worst_of_sets(line, of(line, &|_| true), others, false)
    }

    /// A section on routes of two wires is held to the weaker one's strength
    /// too (2026-12-30: to the first route's alone, a third more tension than
    /// the other's is allowed, which the check then passed). By hand: 0.2 of
    /// the smaller strength.
    #[test]
    fn a_section_on_routes_of_two_wires_is_sagged_to_the_weaker_one() {
        let (line, library) = on_both_routes();
        let own = library.get("acsr-drake-26-7__2").unwrap();
        let by_hand = 0.2 * own.rated_tensile_strength.si();
        let rule = [fifth_of_the_strength()];
        let (cases, none) = ([still()], Default::default());
        let found = sag_to_limits(&line, &library, &rule, &cases, &[], &none, &budget());
        let mut n = 0;
        // (One clipped in is not sagged.)
        for s in found.sections.iter().filter(|s| !clipped(&line, s)) {
            n += 1;
            let Some(Stringing::Tension {
                horizontal_tension: h,
                ..
            }) = s.stringing
            else {
                panic!("{:?}", s.notes);
            };
            assert!((h / by_hand - 1.0).abs() < 0.02, "{}: {h}", s.section);
        }
        assert!(n > 1);
    }

    fn clipped(line: &Line, s: &SagToLimits) -> bool {
        let of = line.section_by_id(&s.section).unwrap();
        of.stringing.clipped()
    }

    /// The same line checked: every row the worst of the whole line under each
    /// of its sets, named; the note that only one set is taken where it is so
    /// alone.
    #[test]
    fn the_check_keeps_the_worst_of_a_sections_sets() {
        let (line, library) = on_both_routes();
        let sets = line.parameter_sets();
        assert_eq!((sets.sets.len(), sets.several().len()), (2, 3));
        // By itself: the whole line under each set.
        let rule = [fifth_of_the_strength()];
        let each: Vec<TensionReport> = (sets.sets.iter())
            .map(|(p, _)| {
                let line = line.with_parameters(p);
                let shapes: Vec<SectionShape> =
                    ohl_line::solve::solve_line(&line, &library, &still())
                        .into_iter()
                        .map(Result::unwrap)
                        .collect();
                let solved = [("still", None, &shapes[..])];
                check(&line, &library, &solved, &rule, &Default::default())
            })
            .collect();
        let found = every_set(&line, &library);
        assert_eq!(found.rows.len(), each[0].rows.len());
        for r in &found.rows {
            let of = |i: usize| {
                let mut rows = each[i].rows.iter();
                let same = rows.find(|x| (&x.section, x.span) == (&r.section, r.span));
                same.unwrap().usage
            };
            let i = usize::from(of(1) > of(0));
            assert_eq!(r.usage, of(i), "{r:?}");
            assert_eq!(r.under, Some(sets.words(i)), "{r:?}");
            // (The same stringing, a quarter less strength.)
            assert_eq!(i, 1, "{r:?}");
        }
        let has = |notes: &[String], words: &str| notes.iter().any(|n| n.contains(words));
        assert!(has(&found.notes, "kept and its parameters named"));
        assert!(!has(&found.notes, "under the first route's only"));
        // S3's jumper joins it to S1 and S2: said once, with what it leaves out.
        let joined = |n: &&String| n.contains("each solve has both under one set");
        let joined: Vec<&String> = found.notes.iter().filter(joined).collect();
        assert_eq!(joined.len(), 1, "{:?}", found.notes);
        assert!(joined[0].starts_with("NOT ON THE SAFE SIDE: "));
        let csv = found.csv(&rule, &line);
        let rows: Vec<&str> = csv.lines().collect();
        assert!(rows[0].ends_with(",limit,parameters"));
        assert!(rows[1].ends_with(&sets.words(1)), "{}", rows[1]);
        let shapes: Vec<SectionShape> = ohl_line::solve::solve_line(&line, &library, &still())
            .into_iter()
            .map(Result::unwrap)
            .collect();
        let one = [("still", None, &shapes[..])];
        let one = check(&line, &library, &one, &rule, &Default::default());
        assert!(has(&one.notes, "under the first route's only"));
        assert!(one.rows.iter().all(|r| r.under.is_none()));

        // Sagged, the parameters that govern named, and the check at its limit.
        let (cases, none) = ([still()], Default::default());
        let sagged = sag_to_limits(&line, &library, &rule, &cases, &[], &none, &budget());
        for s in sagged.sections.iter().filter(|s| !clipped(&line, s)) {
            let g = s.governing.as_ref().unwrap();
            assert_eq!(g.under, Some(sets.words(1)), "{}", s.section);
            assert!(g.usage <= 1.0 + 1e-8);
        }
        assert!(has(&sagged.notes, "held to the rules under each set"));
        let after = every_set(&sagged.line, &library).rows;
        let most = (after.iter())
            .filter(|r| !line.section_by_id(&r.section).unwrap().stringing.clipped())
            .map(|r| r.usage)
            .fold(0.0, f64::max);
        assert!((most - 1.0).abs() < 0.005, "{most}");
    }

    /// With only S3 on the branch, joined to S1 and S2 by a jumper: each is held
    /// to its own routes' wire, not to the other's; that the two are solved
    /// under one set is said.
    #[test]
    fn a_section_joined_to_another_routes_keeps_its_own_wire() {
        let (line, library) = with_a_routes_own_wire();
        let found = every_set(&line, &library);
        assert!(found.rows.iter().all(|r| r.under.is_none()));
        let said = |words: &str| found.notes.iter().any(|n| n.contains(words));
        assert!(said("each solve has both under one set") && !said("its parameters named"));
        assert!(!said("under the first route's only"));
    }

    /// A section on a route with a library release of its own is sagged to the
    /// limits of that version of its wire type, and checked against them
    /// (2026-12-30: those of the line's, so S3 was given a third more than its
    /// wire is allowed and passed). By hand: 0.2 of the strength, held in the
    /// stringing state. The line keeps the type it names.
    #[test]
    fn a_route_on_its_own_wire_type_is_held_to_that_ones_strength() {
        let (line, library) = with_a_routes_own_wire();
        let still = ohl_weather::WeatherCase::still("still", Temperature::from_celsius(15.0));
        let rule = [TensionRule {
            cases: vec!["still".into()],
            measure: TensionMeasure::Horizontal,
            factor: 0.2,
            ..TensionRule::blank("invented")
        }];
        let cases = std::slice::from_ref(&still);
        let found = |line: &Line| {
            let of = (&Default::default(), &budget());
            sag_to_limits(line, &library, &rule, cases, &[], of.0, of.1)
        };
        let tension = |s: &SaggedToLimits, k: usize| match &s.sections[k].stringing {
            Some(Stringing::Tension {
                horizontal_tension: h,
                ..
            }) => *h,
            _ => panic!("{:?}", s.sections[k].notes),
        };
        let checked = |line: &Line| {
            let shapes: Vec<SectionShape> = ohl_line::solve::solve_line(line, &library, &still)
                .into_iter()
                .map(Result::unwrap)
                .collect();
            let of = [("still", None, &shapes[..])];
            check(line, &library, &of, &rule, &Default::default()).rows
        };
        let usage = |rows: &[TensionRow], id: &str| {
            let of = rows.iter().filter(|r| r.section == id);
            of.map(|r| r.usage).fold(0.0, f64::max)
        };
        let strength = |id: &str| library.get(id).unwrap().rated_tensile_strength.si();
        let (lines, own) = (strength("acsr-drake-26-7"), strength("acsr-drake-26-7__2"));

        let sagged = found(&line);
        for (k, rts) in [(0, lines), (2, own)] {
            let by_hand = 0.2 * rts;
            let h = tension(&sagged, k);
            assert!((h / by_hand - 1.0).abs() < 0.02, "{k}: {h} {by_hand}");
        }
        let rows = checked(&sagged.line);
        let s3 = rows.iter().find(|r| r.section == "S3").unwrap();
        assert_eq!((&s3.wire_type[..], s3.rts), ("acsr-drake-26-7__2", own));
        for id in ["S1", "S3"] {
            let u = usage(&rows, id);
            // (Sagged alone, checked with the jumpers of the line.)
            assert!(u < 1.005 && u > 0.98, "{id}: {u}");
        }
        let named = |l: &Line| l.sections.iter().map(|s| s.cable.clone()).collect();
        let (before, after): (Vec<String>, Vec<String>) = (named(&line), named(&sagged.line));
        assert_eq!(before, after);

        // Strung as the line's own type allows: a third too tight.
        let mut without = line.clone();
        without.route_libraries = Default::default();
        let as_line = found(&without);
        let mut too_tight = line.clone();
        too_tight.sections[2].stringing = as_line.sections[2].stringing.clone().unwrap();
        let u = usage(&checked(&too_tight), "S3");
        eprintln!(
            "S3 at 0.2 of its strength: {} N, as the line's type {} N, used {:.1} %",
            tension(&sagged, 2),
            tension(&as_line, 2),
            100.0 * u
        );
        assert!((u - lines / own).abs() < 0.03, "{u}");
    }

    /// S1 loses wire up to some 3 230 N ([`crate::implausible`]). A limit that
    /// allows no more gives no stringing: NOT CHECKED, with why (2026-12-30:
    /// "not solved at 0.01 kN"); one just above it, and one whose search
    /// starts at a tension too slack (a wire of INVENTED low strength), the
    /// tension within it, as before; the simplified model any.
    #[test]
    fn a_trial_too_slack_to_be_solved_is_no_answer_and_no_end() {
        let (mut line, library) = example();
        let tension = |s: &SagToLimits| match &s.stringing {
            Some(Stringing::Tension {
                horizontal_tension: h,
                ..
            }) => *h,
            _ => panic!("{:?}", s.notes),
        };
        let types = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../libraries/cables/acsr-examples.ohlw");
        let weak = std::fs::read_to_string(&types).unwrap();
        assert!(weak.contains("31200 lbf"));
        let mut low = ohl_cables::Library::default();
        low.add_toml(&types, &weak.replace("31200 lbf", "4500 lbf"))
            .unwrap();
        for (library, limit, found) in [
            (&library, 3500.0, 3345.0),
            (&library, 5000.0, 4922.0),
            (&low, 4000.0, 3888.0),
            (&low, 5000.0, 4922.0),
        ] {
            let s = sagged(&line, library, limit);
            assert_eq!(tension(&s), found, "{limit} N: {:?}", s.notes);
            assert!(!s.notes.iter().any(|n| n.contains("too slack")));
        }
        for library in [&library, &low] {
            for limit in [1500.0, 3000.0] {
                let s = sagged(&line, library, limit);
                assert_eq!(s.stringing, None);
                let said = (s.notes.iter()).find(|n| n.starts_with("NOT CHECKED, not sagged: "));
                let said = said.unwrap_or_else(|| panic!("{:?}", s.notes));
                assert!(
                    said.contains("the rules allow less than 3233 N, and up to 3232 N the wire")
                        && said.contains(" m of wire are missing in it")
                        && said.contains("Simplified (equal H) solves it"),
                    "{said}"
                );
            }
        }
        line.solver.blocks = ohl_line::InTheBlocks::EqualH;
        let s = sagged(&line, &library, 3000.0);
        assert!((2900.0..=3000.0).contains(&tension(&s)), "{}", tension(&s));
    }

    /// By hand: a limit on the horizontal tension in the stringing state
    /// (still air at the stringing temperature, the wire alone) is the
    /// stringing tension itself — INVENTED limits, not from any code: a
    /// factor 0.2 of the RTS gives 0.2 × RTS, a tension of 21 kN gives
    /// 21 kN, a catenary constant gives C × w (w the bare weight per metre
    /// as strung); each rounded down to a newton. A rule in another case
    /// that does not bind changes nothing; the section's kind and value
    /// before do not matter.
    #[test]
    fn the_stringing_state_gives_back_its_limit() {
        let (mut line, library) = example();
        // The wire alone, on one tension through the section: the
        // stringing state is then exactly the value given.
        line.jumpers.clear();
        line.solver.blocks = ohl_line::InTheBlocks::EqualH;
        let id = line.sections[0].id.clone();
        line.sections[0].clear_point_loads();
        line.sections[0].stringing = Stringing::Sag {
            sag: 12.0,
            temperature: 15.0,
            span: None,
            condition: StrungAt::Initial,
        };
        let cable = library.get(&line.sections[0].cable).unwrap();
        let rts = cable.rated_tensile_strength.si();
        let w = ohl_line::solve::strung_cable(&line.sections[0], cable)
            .unwrap()
            .weight()
            .si();
        let weather = [
            ohl_weather::WeatherCase::still("everyday", Temperature::from_celsius(15.0)),
            ohl_weather::WeatherCase::still("cold", Temperature::from_celsius(-20.0)),
        ];
        let horizontal = |name: &str| TensionRule {
            cases: vec!["everyday".into()],
            measure: TensionMeasure::Horizontal,
            ..TensionRule::blank(name)
        };
        // Loose in the cold case: never governs.
        let loose = TensionRule {
            factor: 0.95,
            cases: vec!["cold".into()],
            ..TensionRule::blank("cold, loose")
        };
        for (rule, by_hand) in [
            (
                TensionRule {
                    factor: 0.2,
                    ..horizontal("factor")
                },
                0.2 * rts,
            ),
            (
                TensionRule {
                    tension: Some(21_000.0),
                    ..horizontal("tension")
                },
                21_000.0,
            ),
            (
                TensionRule {
                    catenary_constant: Some(1500.0),
                    ..TensionRule::blank("catenary constant")
                },
                1500.0 * w,
            ),
        ] {
            let mut rule = rule;
            if rule.catenary_constant.is_some() {
                rule.cases = vec!["everyday".into()];
            }
            let rules = [rule, loose.clone()];
            let out = sag_to_limits(
                &line,
                &library,
                &rules,
                &weather,
                std::slice::from_ref(&id),
                &Default::default(),
                &budget(),
            );
            assert_eq!(out.sections.len(), 1);
            let s = &out.sections[0];
            let Some(Stringing::Tension {
                horizontal_tension,
                temperature,
                condition,
            }) = &s.stringing
            else {
                panic!("{}: {:?}", rules[0].name, s.notes);
            };
            // Within 0.1 % of the hand value, never above it: the spans'
            // tensions differ a little where the strings settle (6 N in
            // 25 kN, `tension_stringing_reproduces_its_tension`).
            assert!(
                *horizontal_tension <= by_hand && *horizontal_tension > by_hand * 0.999,
                "{}: {horizontal_tension} against {by_hand} by hand",
                rules[0].name
            );
            assert_eq!((*temperature, *condition), (15.0, StrungAt::Initial));
            assert_eq!(horizontal_tension.fract(), 0.0);
            let g = s.governing.as_ref().unwrap();
            assert_eq!((g.rule, g.case.as_str()), (0, "everyday"));
            assert!(g.usage <= 1.0 && g.usage > 0.999, "{}", g.usage);
            assert_eq!(s.usages.len(), 2);
            assert!(s.usages[1].1 < 0.9, "{:?}", s.usages);
            assert!(s.trials < 60 && !s.stopped);
            // The line returned carries it; the others as they were.
            assert_eq!(
                out.line.sections[0].stringing,
                *s.stringing.as_ref().unwrap()
            );
            assert_eq!(out.line.sections[1], line.sections[1]);
            assert_eq!(out.stringings().count(), 1);
            assert!(out.notes.iter().any(|n| n.contains("check the clearances")));
        }
    }

    /// The whole line sagged, then checked: no span above its limit, and
    /// every section sagged close to it (INVENTED factors). A value that
    /// holds after creep stays one: the tension found is the tension after
    /// creep, its initial tension worked back from it.
    #[test]
    fn the_line_sagged_keeps_every_rule() {
        let (mut line, library) = example();
        let weather = [
            ohl_weather::WeatherCase::still("everyday", Temperature::from_celsius(15.0)),
            ohl_weather::WeatherCase::still("cold", Temperature::from_celsius(-20.0)),
        ];
        line.creep_stretch.creep_case = Some("everyday".into());
        line.set_weather_cases(&weather);
        let first = line.sections[0].id.clone();
        line.sections[0].stringing = Stringing::Tension {
            horizontal_tension: 20_000.0,
            temperature: 15.0,
            condition: StrungAt::Creep,
        };
        let rules = [
            TensionRule {
                factor: 0.18,
                cases: vec!["everyday".into()],
                measure: TensionMeasure::Horizontal,
                ..TensionRule::blank("everyday, invented 0.18")
            },
            TensionRule {
                factor: 0.22,
                cases: vec!["cold".into()],
                ..TensionRule::blank("cold, invented 0.22")
            },
        ];
        let out = sag_to_limits(
            &line,
            &library,
            &rules,
            &weather,
            &[],
            &Default::default(),
            &budget(),
        );
        assert_eq!(out.sections.len(), line.sections.len());
        for (s, before) in out.sections.iter().zip(&line.sections) {
            // The example's clipped section stays as it is, and says so.
            if before.stringing.clipped() {
                assert!(s.stringing.is_none() && s.notes[0].contains("clipped in"));
                continue;
            }
            assert!(s.stringing.is_some(), "{}: {:?}", s.section, s.notes);
            let g = s.governing.as_ref().unwrap();
            assert!(
                g.usage <= 1.0 && g.usage > 0.999,
                "{}: {}",
                s.section,
                g.usage
            );
        }
        assert_eq!(
            out.line.sections[0].stringing.condition(),
            StrungAt::Creep,
            "the condition of the value is kept"
        );
        let cable = library.get(&line.sections[0].cable).unwrap();
        let back = ohl_line::solve::worked_back(
            &out.line,
            &out.line.sections[0],
            cable,
            &ohl_wirefe::default_fe_budget(),
        )
        .unwrap()
        .unwrap();
        // (This library wire gives no creep: the same as initial, and said.)
        assert!(back.initial >= back.target, "{back:?}");
        // The whole line checked: sections sharing an assembly were sagged
        // alone, so allow them the coupling's part (well under 1 %).
        let solved: Vec<(String, Vec<SectionShape>)> = weather
            .iter()
            .map(|c| {
                let shapes = ohl_line::solve::solve_line(&out.line, &library, c)
                    .into_iter()
                    .map(Result::unwrap)
                    .collect();
                (c.name.clone(), shapes)
            })
            .collect();
        let views: Vec<(&str, crate::calculation::Calc, &[SectionShape])> = solved
            .iter()
            .map(|(n, s)| (n.as_str(), None, s.as_slice()))
            .collect();
        let report = check(&out.line, &library, &views, &rules, &Default::default());
        assert!(!report.rows.is_empty());
        assert!(report.rows[0].usage < 1.01, "{:?}", report.rows[0]);
        let of_first = report
            .rows
            .iter()
            .filter(|r| r.section == first)
            .map(|r| r.usage)
            .fold(0.0, f64::max);
        assert!(of_first > 0.99, "{of_first}");
    }

    /// A rule that takes the section and cannot be kept is said, NOT ON THE
    /// SAFE SIDE, also when another one still limits it (2026-12-24: before,
    /// it fell away without a word and the tension found was called the
    /// tightest the rules allow): a factor of a strength the wire type does
    /// not give, a weather case that is not there.
    #[test]
    fn a_rule_that_cannot_be_kept_is_said() {
        let (line, library) = example();
        let weather = [ohl_weather::WeatherCase::still(
            "everyday",
            Temperature::from_celsius(15.0),
        )];
        let id = line.sections[0].id.clone();
        let rule = |name: &str, cases: &[&str]| TensionRule {
            factor: 0.2,
            measure: TensionMeasure::Horizontal,
            cases: cases.iter().map(|c| (*c).to_owned()).collect(),
            ..TensionRule::blank(name)
        };
        let rules = [
            rule("everyday", &["everyday"]),
            rule("ice", &["everyday", "ice 20 mm"]),
            rule("frost", &["frost"]),
        ];
        let out = sag_to_limits(
            &line,
            &library,
            &rules,
            &weather,
            std::slice::from_ref(&id),
            &Default::default(),
            &budget(),
        );
        let s = &out.sections[0];
        assert!(s.stringing.is_some(), "{s:?}");
        let said = |rule: &str, what: &str| {
            s.notes.iter().any(|n| {
                n.starts_with("NOT ON THE SAFE SIDE") && n.contains(rule) && n.contains(what)
            })
        };
        assert!(said("\"ice\"", "ice 20 mm"), "{:?}", s.notes);
        assert!(said("\"frost\"", "frost"), "{:?}", s.notes);
        assert!(!said("\"everyday\"", ""), "{:?}", s.notes);
        // A wire type without a rated strength: the factor rule left out,
        // the one in newtons kept.
        let wire = WireLimits {
            rts: 0.0,
            weight: 10.0,
        };
        let newtons = TensionRule {
            tension: Some(20e3),
            ..TensionRule::blank("newtons")
        };
        let left = left_out(
            &[rule("share", &[]), newtons],
            &line.sections[0],
            wire,
            &["everyday"],
        );
        assert_eq!(left.len(), 1, "{left:?}");
        assert!(left[0].contains("\"share\"") && left[0].contains("no rated tensile strength"));
    }

    /// A trial the wire does not solve at ends the search below the rules'
    /// limit: said with the tension, the share reached, how often and which
    /// side is safe; not where a rule ended it (a small ACSR in ice,
    /// INVENTED line and rule).
    #[test]
    fn a_trial_not_solved_is_not_a_rule_reached() {
        let ends = |of: &dyn Fn(u32) -> String| (0..5).map(of).collect::<Vec<_>>().join(",");
        let structures = ends(&|k| {
            let x = 300 * k;
            format!(
                r#"{{"id":"T{k}","position":[{x},0,0],"orientation_deg":-90,
                "wires":[{{"label":"W1","position":[{x},0,60],"set":1}}]}}"#
            )
        });
        let points = ends(&|k| format!(r#"{{"structure":"T{k}","set":1}}"#));
        let line = Line::from_json(&format!(
            r#"{{"format":"ohl-line","version":6,"name":"invented","crs":"local",
            "structures":[{structures}],
            "sections":[{{"id":"S","cable":"us-acsr-turkey","bundle":1,"points":[{points}],
            "stringing":{{"kind":"tension","horizontal_tension":1000.0,"temperature":15.0}}}}]}}"#
        ))
        .unwrap();
        let (_, library) = example();
        let weather = [ohl_weather::WeatherCase {
            ice_thickness: ohl_core::units::Length::from_si(0.004),
            wind_pressure: ohl_core::units::Stress::from_si(300.0),
            ..ohl_weather::WeatherCase::still("ice", Temperature::from_celsius(-5.0))
        }];
        let sagged = |factor: f64| {
            let rule = TensionRule {
                factor,
                ..TensionRule::blank("share")
            };
            let ids = ["S".to_owned()];
            let mut out = sag_to_limits(
                &line,
                &library,
                &[rule],
                &weather,
                &ids,
                &Default::default(),
                &budget(),
            );
            out.sections.remove(0)
        };
        let said = |s: &SagToLimits| -> Vec<String> {
            let of = |n: &&String| n.starts_with("HANGS LOWER THAN THE RULES ALLOW");
            s.notes.iter().filter(of).cloned().collect()
        };
        let (low, high) = (sagged(0.5), sagged(0.9));
        assert!(low.stringing.is_some() && said(&low).is_empty(), "{low:?}");
        let used = high.governing.as_ref().expect("sagged").usage;
        assert!(used < 0.99, "{used}: the wire solved up to the limit");
        let n = said(&high);
        assert_eq!(n.len(), 1, "{:?}", high.notes);
        for words in [
            format!("only {:.1} %", 100.0 * used),
            "did not settle".into(),
            format!("{} of {} trials", high.unsolved, high.trials),
            "Safe for the tension".into(),
            "NOT ON THE SAFE SIDE for the height".into(),
        ] {
            assert!(n[0].contains(&words), "{words}: {}", n[0]);
        }
        assert!(high.unsolved > 0 && high.unsolved < high.trials);
    }

    /// A rule's hot case past the knee point of the wire: said with the
    /// section, since the tension there is the lowest of the models; not in
    /// the cold. The structures taken rigid: said where the line asks for
    /// more.
    #[test]
    fn what_the_trial_solves_leave_out_is_said() {
        let (mut line, library) = example();
        let rules = [TensionRule {
            factor: 0.05,
            ..TensionRule::blank("invented")
        }];
        let ids = [line.sections[0].id.clone()];
        let run = |line: &Line, celsius: f64| {
            let case = ohl_weather::WeatherCase::still("case", Temperature::from_celsius(celsius));
            let out = sag_to_limits(
                line,
                &library,
                &rules,
                &[case],
                &ids,
                &Default::default(),
                &budget(),
            );
            assert!(out.sections[0].stringing.is_some(), "{:?}", out.sections);
            (out.notes, out.sections[0].notes.clone())
        };
        let knee = |notes: &[String]| {
            let of = |n: &&String| n.contains("past the knee point") && n.contains("pull harder");
            notes.iter().filter(of).count()
        };
        let rigid = |notes: &[String]| notes.iter().any(|n| n.contains("structures rigid"));
        let (of_all, of_section) = run(&line, -20.0);
        assert_eq!(knee(&of_section), 0, "{of_section:?}");
        assert!(!rigid(&of_all), "{of_all:?}");
        let (_, of_section) = run(&line, 150.0);
        assert_eq!(knee(&of_section), 1, "{of_section:?}");
        line.solver.structures = ohl_line::StructuresInSolve::Linear;
        let (of_all, _) = run(&line, -20.0);
        assert!(rigid(&of_all), "{of_all:?}");
        assert!(!of_all.iter().any(|n| n.contains("  ")), "{of_all:?}");
    }

    /// The step to whole newtons: a trial not solved steps it down and is
    /// kept with its tension and reason; none keeping the rules: said, not
    /// taken for kept.
    #[test]
    fn whole_newtons_keep_a_trial_not_solved() {
        let mut below = |t: f64| {
            if t > 4998.5 {
                Err("no balance".to_owned())
            } else {
                Ok(Vec::new())
            }
        };
        let w = whole_newtons(5000.7, &mut below);
        assert_eq!(w.tension, 4998.0);
        assert!(w.rows.is_ok());
        assert_eq!(w.refused, Some((4999.0, "no balance".to_owned())));
        let w = whole_newtons(5000.7, &mut |_| Err("no balance".to_owned()));
        assert_eq!(w.tension, 4990.0);
        assert!(w.rows.unwrap_err().contains("did not solve (no balance)"));
        let w = whole_newtons(5000.7, &mut |_| Ok(Vec::new()));
        assert!(w.tension == 5000.0 && w.rows.is_ok() && w.refused.is_none());
    }

    /// What is not sagged says why: a clipped section, a section no rule
    /// takes, rules that never bind below the RTS, a section not there; a
    /// time limit of nothing gives the valid low end and says so.
    #[test]
    fn what_is_not_sagged_says_why() {
        let (mut line, library) = example();
        let weather = [ohl_weather::WeatherCase::still(
            "everyday",
            Temperature::from_celsius(15.0),
        )];
        let id = line.sections[0].id.clone();
        let rule = |factor: f64| TensionRule {
            factor,
            measure: TensionMeasure::Horizontal,
            ..TensionRule::blank("everyday")
        };
        let run =
            |line: &Line, rules: &[TensionRule], ids: &[String], b: &ohl_core::budget::Budget| {
                sag_to_limits(line, &library, rules, &weather, ids, &Default::default(), b)
            };
        let ids = [id.clone(), "nowhere".to_owned()];
        // Rules for another wire type only.
        let mut other = rule(0.2);
        other.targets.wire_types = vec!["no-such-wire".into()];
        let out = run(&line, &[other], &ids, &budget());
        assert!(out.sections[0].stringing.is_none());
        assert!(out.sections[0].notes[0].contains("no tension rule limits it"));
        assert!(out.notes.iter().any(|n| n == "no section nowhere"));
        assert_eq!(out.line, line);
        // A limit above the RTS never binds.
        let out = run(&line, &[rule(1.5)], &ids[..1], &budget());
        assert!(
            out.sections[0].notes[0].contains("do not limit the stringing tension"),
            "{:?}",
            out.sections[0].notes
        );
        // No time at all: the bracket's low end, valid, and said.
        let none = ohl_core::budget::Budget::new().time_limit(std::time::Duration::ZERO);
        let out = run(&line, &[rule(0.2)], &ids[..1], &none);
        let s = &out.sections[0];
        assert!(s.stopped && s.stringing.is_some(), "{s:?}");
        assert!(s.notes[0].contains("not the tightest"), "{:?}", s.notes);
        assert!(s.governing.as_ref().unwrap().usage <= 1.0);
        // Clipped in.
        let cable = library.get(&line.sections[0].cable).unwrap();
        let (lengths, temperature) =
            ohl_line::solve::clip_lengths(&line, &line.sections[0], cable).unwrap();
        line.sections[0].stringing = Stringing::UnstressedLengths {
            lengths,
            temperature,
            sagged: None,
        };
        let out = run(&line, &[rule(0.2)], &ids[..1], &budget());
        assert!(out.sections[0].notes[0].contains("clipped in"));
    }

    /// A rule file: a tension rule's limit as a catenary constant or a
    /// tension reads, writes back (the file then of version 2, else 1 as
    /// before), and one limit only is taken.
    #[test]
    fn limits_other_than_a_factor_in_a_rule_file() {
        let head = "format = \"ohl-clearance-rules\"\nversion = 2\nname = \"t\"\n";
        let set = RuleSet::parse(&format!(
            "{head}[[tension_rule]]\nname = \"vibration\"\ncatenary_constant = \"1800 m\"\n\
             [[tension_rule]]\nname = \"absolute\"\ntension = \"25 kN\"\nmeasure = \"horizontal\"\n\
             [[tension_rule]]\nname = \"factor\"\nfactor = 0.4\n"
        ))
        .unwrap();
        let [a, b, c] = &set.tension_rules[..] else {
            panic!()
        };
        assert_eq!(a.limit(), RuleLimit::CatenaryConstant(1800.0));
        assert_eq!(a.measured(), TensionMeasure::Horizontal);
        assert_eq!(a.allowed(0.0, 16.0), Some(28_800.0));
        assert_eq!(b.limit(), RuleLimit::Tension(25_000.0));
        assert_eq!(b.allowed(0.0, 16.0), Some(25_000.0));
        assert_eq!(c.limit(), RuleLimit::Factor(0.4));
        assert_eq!(c.allowed(0.0, 16.0), None);
        assert_eq!(c.allowed(100e3, 16.0), Some(40e3));
        assert_eq!(a.limit().describe(), "H/w ≤ 1800 m");
        let text = set.to_toml();
        assert!(text.contains("version = 2"), "{text}");
        assert_eq!(
            RuleSet::parse(&text).unwrap().tension_rules,
            set.tension_rules
        );
        // Factors only: written as version 1, as before.
        let mut plain = set.clone();
        plain.tension_rules.clear();
        plain.tension_rules.push(c.clone());
        assert!(plain.to_toml().contains("version = 1"));
        for (bad, says) in [
            ("factor = 0.4\ntension = \"25 kN\"", "give one limit"),
            ("name2 = 1", "unknown field"),
            ("", "give one limit"),
            ("catenary_constant = \"0 m\"", "must be above 0"),
            (
                "catenary_constant = \"1800 m\"\nmeasure = \"max\"",
                "limits the horizontal tension",
            ),
        ] {
            let e = RuleSet::parse(&format!("{head}[[tension_rule]]\nname = \"x\"\n{bad}\n"))
                .unwrap_err();
            assert!(e.contains(says), "{bad}: {e}");
        }
    }
}
