// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The **string check** (decided 2026-10-24): every string as solved in the
//! weather cases of the rules — Checks › String checks… and `ohl strings`.
//!
//! Each rule ([`StringRule`], a `[[string_rule]]` table of a rule file
//! `.ohlr`, which a design-code plugin's preset may bring: `checks =
//! ["strings"]`) names its weather cases and its strings (suspension,
//! strain or all; the voltages of their sections), and what is checked:
//!
//! - **load**: the string's axial force (tension) against **its own
//!   maximum load** (`max_load`, the string's, else its insulator's)
//!   divided by the rule's **strength factor** (`strength_factor`,
//!   decided 2026-12-06) where the rating is a **failing load**; a rating
//!   stated as a **design value** (already divided by the material factor;
//!   the string's `ratings`, decided 2026-12-08) is compared as given. A
//!   failing load meeting no strength factor is compared as given and
//!   every result describes it — what is compared, what EN 50341-1 asks,
//!   what to do ([`StringReport::strength_warning`]); a rating whose kind
//!   is not stated is read as a failing load (said once in the notes). A
//!   string without a maximum load is not checked (counted in the notes).
//! - **swing**: its swing as solved (from straight down; across and
//!   along the line in its structure's axes, either side) against **its
//!   own swing limits** where it has them, and against the rule's own
//!   (`max_swing_deg`, `max_swing_across_deg`, `max_swing_along_deg`)
//!   where the rule gives them: each limit given is checked, a row each.
//! - **uplift**: a suspension string (not a dead end) that **goes slack**
//!   — pushed while it takes tension only — or, one that may push (a
//!   compression limit given), pushed beyond that limit (decided: some
//!   strings hang upside down by design, so not the geometry).
//!
//! - **post ratings** (with `load`; decided 2026-11-14): a post
//!   insulator's load against its own ratings, each where given — its
//!   **cantilever load** (the load across it at its top giving its bending
//!   moment at its base: the wires' force at its top, its own wind at its
//!   middle, the jumpers' moment on its clamp; [`ohl_line::post::PostLoad`]),
//!   its **compression** and its **tension** (`max_load`) along it. A
//!   hinged (braced) post: its axial force as solved, against its
//!   compression and tension ratings (no uplift row: it may push). Each
//!   rating divided by the rule's strength factor, as the load.
//!
//! Every string at every point of every section is checked in each case
//! of the rule ([`check`]): the value, the limit, the usage (value /
//! limit) and pass or fail, the largest usage first ([`StringRow`]). No
//! limit is built in: they are the strings' own and the rules'.

use std::collections::BTreeSet;

use ohl_line::Line;
use ohl_line::solve::SectionShape;

/// Which strings a rule applies to by kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StringKind {
    /// Every string (the default).
    #[default]
    All,
    /// Suspension strings (not dead ends).
    Suspension,
    /// Dead ends (tension strings).
    Strain,
}

impl StringKind {
    /// `"all"`, `"suspension"` or `"strain"`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Suspension => "suspension",
            Self::Strain => "strain",
        }
    }

    /// From its name.
    pub fn parse(text: &str) -> Result<Self, String> {
        match text {
            "all" => Ok(Self::All),
            "suspension" => Ok(Self::Suspension),
            "strain" => Ok(Self::Strain),
            other => Err(format!(
                "strings \"{other}\": use all, suspension or strain"
            )),
        }
    }

    /// In words, for tables.
    pub fn describe(self) -> &'static str {
        match self {
            Self::All => "every string",
            Self::Suspension => "suspension strings",
            Self::Strain => "strain strings (dead ends)",
        }
    }

    /// Whether a string (a dead end or not) is of this kind.
    pub fn takes(self, strain: bool) -> bool {
        match self {
            Self::All => true,
            Self::Suspension => !strain,
            Self::Strain => strain,
        }
    }
}

/// One rule of the string check (`[[string_rule]]`).
#[derive(Debug, Clone, PartialEq)]
pub struct StringRule {
    /// Name, for reports.
    pub name: String,
    /// Weather cases (names, `*` `?` wildcards); empty: every case.
    pub cases: Vec<String>,
    /// How the wires are solved for it (2026-11-01; none: each section's
    /// own calculation; [`crate::calculation`]).
    pub calculation: crate::calculation::Calc,
    /// The strings by kind.
    pub strings: StringKind,
    /// Only the strings of sections of these nominal voltages, kV (0: an
    /// earth wire's); empty: every string.
    pub voltages: Vec<f64>,
    /// Check the strings' own maximum load.
    pub load: bool,
    /// Check the strings' own swing limits.
    pub swing: bool,
    /// The rule's swing limit from straight down, degrees (none: not).
    pub max_swing_deg: Option<f64>,
    /// The rule's swing limit across the line, either side, degrees.
    pub max_swing_across_deg: Option<f64>,
    /// The rule's swing limit along the line, either way, degrees.
    pub max_swing_along_deg: Option<f64>,
    /// Check suspension strings for uplift (going slack, or pushed beyond
    /// their compression limit).
    pub uplift: bool,
    /// The partial factor on the strings' and posts' mechanical ratings
    /// (γM, decided 2026-12-06; optional data): every force limit — the
    /// maximum load, a post's cantilever, compression and tension ratings,
    /// a string's compression limit for uplift — is the rating divided by
    /// it. None: 1, the ratings as given (said in the results:
    /// [`StringReport::strength_warning`]). At least 1.
    pub strength_factor: Option<f64>,
}

impl StringRule {
    /// A rule for every string in every case checking the strings' own
    /// limits and uplift.
    pub fn blank(name: &str) -> Self {
        Self {
            name: name.into(),
            cases: Vec::new(),
            calculation: None,
            strings: StringKind::All,
            voltages: Vec::new(),
            load: true,
            swing: true,
            max_swing_deg: None,
            max_swing_across_deg: None,
            max_swing_along_deg: None,
            uplift: true,
            strength_factor: None,
        }
    }

    /// The strength factor applied: the rule's, else 1.
    pub fn factor(&self) -> f64 {
        self.strength_factor.unwrap_or(1.0)
    }

    /// Whether it applies to weather case `case`.
    pub fn applies(&self, case: &str) -> bool {
        ohl_core::pattern::matches_list(&self.cases, case)
    }

    /// Whether it applies to a section of nominal voltage `kv` (none: 0).
    pub fn takes_voltage(&self, kv: Option<f64>) -> bool {
        let kv = kv.unwrap_or(0.0);
        self.voltages.is_empty() || self.voltages.iter().any(|v| (v - kv).abs() < 1e-6)
    }

    /// The rule's own swing limits: (what, limit).
    fn own_swings(&self) -> impl Iterator<Item = (Measure, f64)> {
        [
            (Measure::Swing, self.max_swing_deg),
            (Measure::SwingAcross, self.max_swing_across_deg),
            (Measure::SwingAlong, self.max_swing_along_deg),
        ]
        .into_iter()
        .filter_map(|(m, v)| v.map(|v| (m, v)))
    }

    /// What is wrong with it (none: nothing).
    pub fn problem(&self) -> Option<String> {
        if self
            .strength_factor
            .is_some_and(|f| !(f.is_finite() && f >= 1.0))
        {
            return Some(format!(
                "\"{}\": a strength factor must be at least 1",
                self.name
            ));
        }
        let bad = self
            .own_swings()
            .any(|(_, v)| !(v.is_finite() && v > 0.0 && v <= 180.0));
        if bad {
            return Some(format!(
                "\"{}\": a swing limit must be above 0° and at most 180°",
                self.name
            ));
        }
        let nothing =
            !self.load && !self.swing && !self.uplift && self.own_swings().next().is_none();
        nothing.then(|| format!("\"{}\": checks nothing", self.name))
    }

    /// What it checks, in words: "load, swing (own; ≤ 60° across),
    /// uplift".
    pub fn describe_checks(&self) -> String {
        let mut parts = Vec::new();
        if self.load {
            parts.push(match self.strength_factor {
                Some(f) => format!("load (ratings / {f})"),
                None => "load".to_owned(),
            });
        }
        let mut swing = Vec::new();
        if self.swing {
            swing.push("the strings' own".to_owned());
        }
        for (m, v) in self.own_swings() {
            swing.push(format!("≤ {v}° {}", m.short()));
        }
        if !swing.is_empty() {
            parts.push(format!("swing ({})", swing.join("; ")));
        }
        if self.uplift {
            parts.push("uplift".to_owned());
        }
        parts.join(", ")
    }

    /// The rule as a `[[string_rule]]` table of a rule file.
    pub fn to_toml(&self) -> String {
        use std::fmt::Write;
        let q = |t: &str| toml::Value::String(t.to_owned()).to_string();
        let mut t = format!("\n[[string_rule]]\nname = {}\n", q(&self.name));
        if !self.cases.is_empty() {
            let list: Vec<String> = self.cases.iter().map(|c| q(c)).collect();
            let _ = writeln!(t, "cases = [{}]", list.join(", "));
        }
        t.push_str(&crate::calculation::toml_line(self.calculation));
        if self.strings != StringKind::All {
            let _ = writeln!(t, "strings = \"{}\"", self.strings.as_str());
        }
        if !self.voltages.is_empty() {
            let list: Vec<String> = self.voltages.iter().map(|v| format!("{v:?}")).collect();
            let _ = writeln!(t, "voltages = [{}]", list.join(", "));
        }
        for (k, v) in [
            ("load", self.load),
            ("swing", self.swing),
            ("uplift", self.uplift),
        ] {
            if !v {
                let _ = writeln!(t, "{k} = false");
            }
        }
        for (k, v) in [
            ("max_swing_deg", self.max_swing_deg),
            ("max_swing_across_deg", self.max_swing_across_deg),
            ("max_swing_along_deg", self.max_swing_along_deg),
        ] {
            if let Some(v) = v {
                let _ = writeln!(t, "{k} = {v:?}");
            }
        }
        if let Some(f) = self.strength_factor {
            let _ = writeln!(t, "strength_factor = {f:?}");
        }
        t
    }
}

/// The note of strings whose load a rule asks to check and that have no
/// rating to check it with. The one place that says how much it counts:
/// beginning with [`crate::not_checked::MARK`] it makes the check's answer
/// "not all checked" (red, status 3; 2026-12-24); without the mark it is a
/// plain note, as that of missing swing limits.
fn no_rating_note(rule: &str, what: &str, give: &str) -> String {
    format!(
        "{}: rule \"{rule}\": {what}; their load can be above what they bear: give the {give} \
         of their insulator types",
        crate::not_checked::MARK
    )
}

fn yes() -> bool {
    true
}

/// A `[[string_rule]]` table as read.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawStringRule {
    name: String,
    #[serde(default)]
    cases: Vec<String>,
    #[serde(default)]
    calculation: Option<ohl_line::condition::Calculation>,
    #[serde(default)]
    strings: Option<String>,
    #[serde(default)]
    voltages: Vec<f64>,
    #[serde(default = "yes")]
    load: bool,
    #[serde(default = "yes")]
    swing: bool,
    #[serde(default)]
    max_swing_deg: Option<f64>,
    #[serde(default)]
    max_swing_across_deg: Option<f64>,
    #[serde(default)]
    max_swing_along_deg: Option<f64>,
    #[serde(default = "yes")]
    uplift: bool,
    #[serde(default)]
    strength_factor: Option<f64>,
}

impl RawStringRule {
    pub(crate) fn resolve(self) -> Result<StringRule, String> {
        let rule = StringRule {
            strings: self
                .strings
                .as_deref()
                .map_or(Ok(StringKind::All), StringKind::parse)
                .map_err(|e| format!("string rule \"{}\": {e}", self.name))?,
            name: self.name,
            cases: self.cases,
            calculation: self.calculation,
            voltages: self.voltages,
            load: self.load,
            swing: self.swing,
            max_swing_deg: self.max_swing_deg,
            max_swing_across_deg: self.max_swing_across_deg,
            max_swing_along_deg: self.max_swing_along_deg,
            uplift: self.uplift,
            strength_factor: self.strength_factor,
        };
        match rule.problem() {
            Some(e) => Err(format!("string rule {e}")),
            None => Ok(rule),
        }
    }
}

/// What a row compares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Measure {
    /// The axial force against the maximum load, N.
    Load,
    /// The swing from straight down, degrees.
    Swing,
    /// The swing across the line, degrees (either side).
    SwingAcross,
    /// The swing along the line, degrees (either way).
    SwingAlong,
    /// A suspension string slack or pushed beyond its compression limit.
    Uplift,
    /// A post's cantilever load (across it at its top, from its bending
    /// moment at its base) against its rating, N.
    Cantilever,
    /// A post's compression along it against its rating, N.
    Compression,
}

impl Measure {
    /// A short name: "load", "swing", "across", "along", "uplift".
    pub fn short(self) -> &'static str {
        match self {
            Self::Load => "load",
            Self::Swing => "swing",
            Self::SwingAcross => "across",
            Self::SwingAlong => "along",
            Self::Uplift => "uplift",
            Self::Cantilever => "cantilever",
            Self::Compression => "compression",
        }
    }

    /// Whether its value and limit are forces, N (else degrees).
    pub fn is_force(self) -> bool {
        matches!(
            self,
            Self::Load | Self::Uplift | Self::Cantilever | Self::Compression
        )
    }

    /// In words, for tables.
    pub fn describe(self) -> &'static str {
        match self {
            Self::Load => "load",
            Self::Swing => "swing from vertical",
            Self::SwingAcross => "swing across the line",
            Self::SwingAlong => "swing along the line",
            Self::Uplift => "uplift",
            Self::Cantilever => "post cantilever load",
            Self::Compression => "post compression",
        }
    }
}

/// Where a row's limit comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The string's own (or its insulator's).
    String,
    /// The rule's.
    Rule,
}

/// One string in one weather case, one limit, under one rule.
#[derive(Debug, Clone, PartialEq)]
pub struct StringRow {
    /// Index of the rule.
    pub rule: usize,
    /// The weather case.
    pub case: String,
    /// The calculation the wires were solved by (none: each section's
    /// own).
    pub calculation: crate::calculation::Calc,
    /// The section, and the index of its point the string holds.
    pub section: String,
    /// Index of the point in the section.
    pub point: usize,
    /// The structure.
    pub structure: String,
    /// The string's label on it.
    pub string: String,
    /// A dead end.
    pub strain: bool,
    /// What is compared.
    pub measure: Measure,
    /// Where its limit comes from.
    pub source: Source,
    /// The value: the force, N (tension positive), or the swing, degrees
    /// (its magnitude); uplift: the force (negative: pushed), of a string
    /// the wire lifts the pull up at its lower end, negative.
    pub value: f64,
    /// The limit: N or degrees — a force limit is the rating divided by
    /// the rule's strength factor ([`StringRule::factor`]); uplift: 0
    /// (failing: slack, or pushed beyond the compression it may take).
    pub limit: f64,
    /// Value / limit; uplift: 1 when slack or beyond (else 0).
    pub usage: f64,
    /// Whether it is within the limit.
    pub pass: bool,
    /// Where it is marked: the string's wire point, as solved.
    pub at: [f64; 3],
    /// At calculation level 3 ([`envelope`]): the value of the rigid
    /// solve and of the level-3 solve (N or degrees) — the row is the one
    /// of the two with the larger usage (never less safe than rigid).
    /// None: the rigid solve alone (level 2, or the case without a
    /// level-3 solve).
    pub levels: Option<[f64; 2]>,
    /// Which solve the row is (2: rigid, 3: the level-3 solve).
    pub level: u8,
    /// What the rating compared is (a force limit's; decided 2026-12-08):
    /// a failing load (divided by the rule's strength factor) or a design
    /// value (compared as given); none: not stated (read as a failing
    /// load), or not a rating (a swing).
    pub rating: Option<ohl_structures::RatingKind>,
    /// Uplift: the wire lifts it ([`ohl_line::solve::LiftedString`],
    /// 2026-12-17).
    pub lifted: bool,
}

impl StringRow {
    /// An uplift row's result in words: how the string hangs.
    pub fn uplift_words(&self) -> &'static str {
        if self.pass {
            "hangs"
        } else if self.lifted {
            "lifted"
        } else if self.value < 0.0 {
            "pushed"
        } else {
            "slack"
        }
    }

    /// The factor its rating was divided by: 1 for a design value or a
    /// swing, else the rule's strength factor (none: 1).
    pub fn divided_by(&self, rule: &StringRule) -> f64 {
        if !self.measure.is_force() || self.rating == Some(ohl_structures::RatingKind::DesignValue)
        {
            1.0
        } else {
            rule.factor()
        }
    }

    /// Whether its limit is a failing load (stated or not) compared with
    /// no strength factor: a rating row of a rule without one, not a
    /// design value.
    pub fn failing_load_undivided(&self, rule: &StringRule) -> bool {
        matches!(
            self.measure,
            Measure::Load | Measure::Cantilever | Measure::Compression
        ) && rule.strength_factor.is_none()
            && self.rating != Some(ohl_structures::RatingKind::DesignValue)
    }
}

/// The report of the rigid solves (`rigid`) and of the level-3 solves of
/// the same cases (`level`, its rows' [`StringRow::level`] 3) merged
/// (calculation level 3, plan of 2026-11-15, phase 5; decided: never less
/// safe than rigid): each string, limit, case and rule once, the row of
/// the larger usage with both values kept ([`StringRow::levels`]); a row
/// of one solve only as it is. The swing of the level-3 solve is measured
/// from the moved top in the structure's axes as drawn (its tilt at the
/// point left out, said in the notes). With the largest change against
/// rigid, in words.
pub fn envelope(
    rigid: StringReport,
    mut level: StringReport,
    coupled: u8,
) -> (StringReport, Option<String>) {
    for r in &mut level.rows {
        r.level = coupled;
    }
    let mut merged = crate::levels::merge((rigid.rows, rigid.notes), (level.rows, level.notes));
    merged.notes.push(format!(
        "level {coupled}: a string's swing measured from its moved top in its structure's axes \
         as drawn — the structure's tilt at the point left out (under wind the structure leans \
         with the string, so the swing from the vertical is the larger there; under other loads \
         either way)"
    ));
    let change = merged.change.map(|(c, at)| {
        format!(
            "largest change of a string's value {:+.2} % at {at} (the worse of rigid and level \
             {coupled} checked)",
            c * 100.0
        )
    });
    let report = StringReport {
        rows: merged.rows,
        notes: merged.notes,
    };
    (report, change)
}

impl crate::levels::LevelRow for StringRow {
    type Key = (
        usize,
        String,
        crate::calculation::Calc,
        String,
        String,
        Measure,
        u8,
    );

    fn key(&self) -> Self::Key {
        (
            self.rule,
            self.case.clone(),
            self.calculation,
            self.structure.clone(),
            self.string.clone(),
            self.measure,
            self.source as u8,
        )
    }

    fn value(&self) -> f64 {
        self.value
    }

    fn compared(&self) -> bool {
        self.measure != Measure::Uplift
    }

    fn place(&self) -> String {
        format!(
            "{} {} {} in {}",
            self.structure,
            self.string,
            self.measure.short(),
            crate::calculation::label(&self.case, self.calculation)
        )
    }

    fn governs(&self, rigid: &Self) -> bool {
        self.usage > rigid.usage || (!self.pass && rigid.pass)
    }

    fn keep(&mut self, both: [f64; 2]) {
        self.levels = Some(both);
    }

    /// Failures first, then the largest usage.
    fn order(&self, other: &Self) -> std::cmp::Ordering {
        self.pass
            .cmp(&other.pass)
            .then(other.usage.total_cmp(&self.usage))
    }
}

/// What is said of hinged post `post` at `structure`, holding nothing.
pub fn free_post_note(structure: &str, post: &str) -> String {
    format!(
        "{}: hinged post {post} at {structure}: nothing holds it (free to pivot), so what it \
         bears is not known: hold it by a string or a wire",
        crate::not_checked::MARK
    )
}

/// The result of a check.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StringReport {
    /// Every limit checked, failures first, then the largest usage.
    pub rows: Vec<StringRow>,
    /// What was not checked, and why.
    pub notes: Vec<String>,
}

impl StringReport {
    /// The description shown above every result while a rule compares a
    /// load with a **failing load** and has no strength factor (decided
    /// 2026-12-06; worded 2026-12-08: "only keep a good description"):
    /// what is compared (the failing load as given, not divided by a
    /// material factor), what the design code asks (EN 50341-1:2001,
    /// 10.7, p. 132: γM ≥ 2.0 on the specified mechanical failing load)
    /// and what to do; naming those rules and how many ratings. None when
    /// every rating row is a design value or its rule has a factor.
    pub fn strength_warning(&self, rules: &[StringRule]) -> Option<String> {
        let mut names: Vec<&str> = Vec::new();
        let mut rows = 0;
        let mut unstated = 0;
        for r in &self.rows {
            let Some(rule) = rules.get(r.rule) else {
                continue;
            };
            if !r.failing_load_undivided(rule) {
                continue;
            }
            rows += 1;
            if r.rating.is_none() {
                unstated += 1;
            }
            if !names.contains(&rule.name.as_str()) {
                names.push(&rule.name);
            }
        }
        if names.is_empty() {
            return None;
        }
        let names: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
        let unstated = if unstated > 0 {
            format!(" ({unstated} of them not stated as either, read as failing loads)")
        } else {
            String::new()
        };
        Some(format!(
            "Failing loads compared without a strength factor — rule(s) {}: {rows} row(s) compare \
             the load with a string's or post's failing load as given, not divided by a material \
             factor{unstated}: a load up to the failing load passes, with no margin against \
             failure. EN 50341-1:2001, 10.7 (p. 132) asks a partial factor γM of at \
             least 2.0 on an insulator's specified mechanical failing load (the empirical \
             approach; a project specification may ask more). To check against the design \
             strength: state the rating as a design value (already divided by γM), or give the \
             rule its strength factor.",
            names.join(", ")
        ))
    }

    /// The rows beyond their limit.
    pub fn failures(&self) -> impl Iterator<Item = &StringRow> {
        self.rows.iter().filter(|r| !r.pass)
    }

    /// The points marked in the views: every string beyond a limit (each
    /// once), else the worst row's.
    pub fn marks(&self) -> Vec<[f64; 3]> {
        let mut failed: Vec<[f64; 3]> = Vec::new();
        for r in self.failures() {
            if !failed.contains(&r.at) {
                failed.push(r.at);
            }
        }
        if failed.is_empty() {
            self.rows.first().map(|r| vec![r.at]).unwrap_or_default()
        } else {
            failed
        }
    }

    /// The results as CSV (one row per string, case, limit and rule).
    pub fn csv(&self, rules: &[StringRule]) -> String {
        use std::fmt::Write;
        let q = ohl_core::text::csv_field;
        let mut out = String::from(
            "rule,case,structure,string,kind,section,point,measure,limit_from,strength_factor,value,limit,unit,usage_pct,status,x,y,z,rating\n",
        );
        for r in &self.rows {
            let unit = if r.measure.is_force() { "N" } else { "deg" };
            let _ = writeln!(
                out,
                "{},{},{},{},{},{},{},{},{},{},{:.2},{:.2},{unit},{:.2},{},{:.3},{:.3},{:.3},{}",
                q(&rules[r.rule].name),
                q(&crate::calculation::label(&r.case, r.calculation)),
                q(&r.structure),
                q(&r.string),
                if r.strain { "strain" } else { "suspension" },
                q(&r.section),
                r.point + 1,
                r.measure.short(),
                match r.source {
                    Source::String => "string",
                    Source::Rule => "rule",
                },
                // The factor the rating was divided by (force limits; a
                // design value: 1).
                if r.measure.is_force() && r.measure != Measure::Uplift {
                    format!("{:?}", r.divided_by(&rules[r.rule]))
                } else {
                    String::new()
                },
                r.value,
                r.limit,
                100.0 * r.usage,
                if r.pass { "pass" } else { "fail" },
                r.at[0],
                r.at[1],
                r.at[2],
                // What the rating is (force limits): failing_load,
                // design_value, or failing_load_not_stated.
                if r.measure.is_force() {
                    match r.rating {
                        Some(k) => k.as_str(),
                        None => "failing_load_not_stated",
                    }
                } else {
                    ""
                },
            );
        }
        out
    }
}

/// The fixed posts' loads of one weather case (its name) solved by one
/// calculation ([`ohl_loads::post_sets::post_loads`]), for [`check`].
pub type PostCase<'a> = (
    &'a str,
    crate::calculation::Calc,
    &'a [ohl_line::post::PostLoad],
);

/// The jumpers held in a fixed post's clamp whose force there is estimated, in
/// words ([`ohl_line::post::moment_with_estimate_note`]): by the options of
/// their routes, under which [`ohl_loads::post_sets::post_loads`] and the
/// sections take them.
fn clamp_moment_note(line: &Line) -> Option<String> {
    let estimated = ohl_loads::jumper_sets::with_loads(line, ohl_line::JumperLoads::Estimate)?;
    ohl_line::post::moment_with_estimate_note(&estimated)
}

/// The posts whose loads are given under several parameter sets
/// ([`ohl_loads::post_sets::post_loads`]), in words.
fn several_sets_note(posts: &[PostCase]) -> Option<String> {
    let mut several: BTreeSet<String> = BTreeSet::new();
    for (_, _, of) in posts {
        let mut seen = BTreeSet::new();
        several.extend(
            (of.iter())
                .filter(|p| !seen.insert((&p.structure, &p.label)))
                .map(|p| format!("{} on {}", p.label, p.structure)),
        );
    }
    (!several.is_empty()).then(|| {
        format!(
            "post insulators with a jumper on routes of different parameters, checked under \
             each, the larger usage kept: {}",
            several.into_iter().collect::<Vec<_>>().join(", ")
        )
    })
}

/// The posts of `posts` not checked for every combination of their jumpers'
/// parameter sets ([`ohl_loads::post_sets::more`]), in words.
fn combinations_note(line: &Line, posts: &[PostCase]) -> Option<String> {
    let checked = |structure: &str, label: &str| {
        (posts.iter().flat_map(|(_, _, of)| of.iter()))
            .any(|p| p.structure == structure && p.label == label)
    };
    let more: Vec<String> = (ohl_loads::post_sets::more(line).into_iter())
        .filter(|(structure, label, _)| checked(structure, label))
        .map(|(structure, label, n)| format!("{label} on {structure} ({n} combinations)"))
        .collect();
    (!more.is_empty()).then(|| {
        format!(
            "NOT ALL CHECKED, NOT ON THE SAFE SIDE: Parameters per route: of the sets of the \
             jumpers on a post insulator {} combinations are taken (those with every jumper \
             under one set at a time first); left out: the others, one of which can load the \
             post more; safe: the same parameters on the routes these jumpers are on: {}",
            ohl_loads::each_set::MAX_STATES,
            more.join(", ")
        )
    })
}

/// Checks `solved` — per weather case (its name), the line's sections
/// solved in it — and `posts`, the fixed posts' loads in the same cases,
/// against `rules`. A string shared by two sections (a TAK's) is checked
/// once per case, rule and limit (the larger usage).
pub fn check(
    line: &Line,
    solved: &[(&str, crate::calculation::Calc, &[SectionShape])],
    posts: &[PostCase],
    rules: &[StringRule],
    filter: &ohl_weather::CaseFilter,
) -> StringReport {
    let mut report = StringReport {
        notes: crate::solve_notes::of(
            line,
            None,
            solved.iter().flat_map(|(_, _, shapes)| *shapes),
            crate::solve_notes::Check::FORCES,
        ),
        ..StringReport::default()
    };
    if posts.iter().any(|(_, _, p)| !p.is_empty()) {
        report.notes.extend(clamp_moment_note(line));
        report.notes.extend(several_sets_note(posts));
        report.notes.extend(combinations_note(line, posts));
        report
            .notes
            .extend(ohl_line::post::turning_clamp_note(line));
        // Those that give way at their top (2026-12-28).
        report
            .notes
            .extend(ohl_line::post::deflection::notes(line, true));
        // Their own ice where it is left out (2026-12-26), each post once.
        let bare: std::collections::BTreeSet<(&str, &str)> = posts
            .iter()
            .flat_map(|(_, _, p)| p.iter())
            .filter(|p| p.ice_left_out)
            .map(|p| (p.structure.as_str(), p.label.as_str()))
            .collect();
        let bare: Vec<(&str, &str)> = bare.into_iter().collect();
        report
            .notes
            .extend(ohl_line::insulator_ice::not_counted_note(&bare));
        // Pulled up by the wire, a post is relieved by its ice: checked
        // with less of it.
        let relieved: std::collections::BTreeSet<String> = posts
            .iter()
            .flat_map(|(_, _, p)| p.iter())
            .filter(|p| p.less_ice_governs())
            .map(|p| format!("{} on {}", p.label, p.structure))
            .collect();
        if !relieved.is_empty() {
            report.notes.push(format!(
                "post insulators checked with less of their own ice in cases where that is \
                 worse for one of their ratings (the ice works against the wires' pull there): {}",
                relieved.into_iter().collect::<Vec<_>>().join(", ")
            ));
        }
    }
    // A hinged post holding nothing (2026-11-15): free to pivot, not
    // checked.
    report.notes.extend(
        ohl_line::post::free_hinged_posts(line)
            .into_iter()
            .map(|(s, p)| free_post_note(&s, &p)),
    );
    // The suspension strings the wire lifts in the cases checked
    // (2026-12-17), one note.
    report
        .notes
        .extend(crate::solve_notes::lifted_in(solved, |case, calc| {
            rules
                .iter()
                .any(|r| r.applies(case) && r.calculation == calc)
        }));
    // Each section's nominal voltage, by its id (a list of the distinct
    // potentials indexed by the section's place gave another section's).
    let potentials = line.potentials().unwrap_or_default();
    let kv_of = |section: &str| -> Option<f64> {
        potentials
            .get(section)
            .copied()
            .flatten()
            .map(|p| p.nominal_kv)
    };
    for (k, rule) in rules.iter().enumerate() {
        if let Some(e) = rule.problem() {
            report.notes.push(crate::not_checked::note(
                "",
                crate::not_checked::Why::Other(e),
            ));
            continue;
        }
        let mut any = false;
        let mut no_load: BTreeSet<(String, String)> = BTreeSet::new();
        let mut no_swing: BTreeSet<(String, String)> = BTreeSet::new();
        let mut no_rating: BTreeSet<(String, String)> = BTreeSet::new();
        let mut design: BTreeSet<(String, String)> = BTreeSet::new();
        let mut unstated: BTreeSet<(String, String)> = BTreeSet::new();
        for (case, calc, shapes) in solved {
            if !rule.applies(case) || rule.calculation != *calc {
                continue;
            }
            any = true;
            let mut rows: Vec<StringRow> = Vec::new();
            for shape in shapes.iter() {
                let Some(si) = line.sections.iter().position(|s| s.id == shape.section) else {
                    continue;
                };
                if !rule.takes_voltage(kv_of(&line.sections[si].id)) {
                    continue;
                }
                let section = &line.sections[si];
                for (p, strings) in shape.strings.iter().enumerate() {
                    let structure = section
                        .points
                        .get(p)
                        .map_or(String::new(), |x| x.structure.clone());
                    // The overrides: the structure's and the section's own
                    // groups' cases only.
                    if !filter.takes(Some(&structure), Some(&section.id), case) {
                        continue;
                    }
                    for st in strings {
                        if !rule.strings.takes(st.strain) {
                            continue;
                        }
                        let key = (structure.clone(), st.label.clone());
                        // What its ratings are (decided 2026-12-08): as
                        // resolved, its own and its insulator's.
                        let rating = line
                            .structure(&structure)
                            .and_then(|s| s.string(&st.label))
                            .and_then(|x| x.ratings);
                        let row =
                            |measure, source, value: f64, limit: f64, usage: f64, pass| StringRow {
                                rule: k,
                                case: (*case).to_owned(),
                                calculation: *calc,
                                section: section.id.clone(),
                                point: p,
                                structure: structure.clone(),
                                string: st.label.clone(),
                                strain: st.strain,
                                measure,
                                source,
                                value,
                                limit,
                                usage,
                                pass,
                                at: st.bottom,
                                levels: None,
                                level: 2,
                                rating: if Measure::is_force(measure) {
                                    rating
                                } else {
                                    None
                                },
                                lifted: false,
                            };
                        // The ratings divided by the rule's strength
                        // factor (none: 1) — a design value compared as
                        // given.
                        let gm = if rating == Some(ohl_structures::RatingKind::DesignValue) {
                            1.0
                        } else {
                            rule.factor()
                        };
                        let rated = rule.load
                            && (st.limits.max_load.is_some()
                                || line
                                    .structure(&structure)
                                    .and_then(|s| s.string(&st.label))
                                    .is_some_and(|x| {
                                        x.compression.is_some() || x.cantilever_load.is_some()
                                    }));
                        if rated {
                            match rating {
                                Some(ohl_structures::RatingKind::DesignValue) => {
                                    design.insert(key.clone());
                                }
                                None => {
                                    unstated.insert(key.clone());
                                }
                                Some(ohl_structures::RatingKind::FailingLoad) => {}
                            }
                        }
                        if rule.load {
                            match st.limits.max_load {
                                Some(max) if max > 0.0 => rows.push(row(
                                    Measure::Load,
                                    Source::String,
                                    st.force,
                                    max / gm,
                                    st.force * gm / max,
                                    st.force * gm <= max,
                                )),
                                _ => {
                                    no_load.insert(key.clone());
                                }
                            }
                        }
                        let swing = |m: Measure| match m {
                            Measure::Swing => st.swing.total_deg.abs(),
                            Measure::SwingAcross => st.swing.across_deg.abs(),
                            _ => st.swing.along_deg.abs(),
                        };
                        if rule.swing {
                            let own = [
                                (Measure::Swing, st.limits.max_swing_deg),
                                (Measure::SwingAcross, st.limits.max_swing_across_deg),
                                (Measure::SwingAlong, st.limits.max_swing_along_deg),
                            ];
                            if own.iter().all(|(_, v)| v.is_none()) {
                                no_swing.insert(key.clone());
                            }
                            for (m, v) in own {
                                if let Some(max) = v.filter(|v| *v > 0.0) {
                                    let a = swing(m);
                                    rows.push(row(m, Source::String, a, max, a / max, a <= max));
                                }
                            }
                        }
                        for (m, max) in rule.own_swings() {
                            let a = swing(m);
                            rows.push(row(m, Source::Rule, a, max, a / max, a <= max));
                        }
                        // A hinged (braced) post: its compression rating;
                        // no uplift (it may push).
                        let post = line
                            .structure(&structure)
                            .and_then(|s| s.string(&st.label))
                            .filter(|x| x.post);
                        if let Some(x) = post {
                            if rule.load
                                && let Some(max) = x.compression.filter(|c| *c > 0.0)
                            {
                                let c = (-st.force).max(0.0);
                                rows.push(row(
                                    Measure::Compression,
                                    Source::String,
                                    c,
                                    max / gm,
                                    c * gm / max,
                                    c * gm <= max,
                                ));
                            }
                            // A pivoting post's hinge holding it by
                            // friction (2026-11-15): the moment at its base,
                            // as the load across its top giving it.
                            let held = shape
                                .hinges
                                .get(p)
                                .and_then(Option::as_ref)
                                .filter(|h| h.post == st.label && h.moment > 0.0);
                            let length = line
                                .structure(&structure)
                                .and_then(|s| s.string_length(x))
                                .filter(|l| *l > 0.0);
                            if rule.load
                                && let (Some(h), Some(length), Some(max)) =
                                    (held, length, x.cantilever_load.filter(|c| *c > 0.0))
                            {
                                let c = h.moment / length;
                                rows.push(row(
                                    Measure::Cantilever,
                                    Source::String,
                                    c,
                                    max / gm,
                                    c * gm / max,
                                    c * gm <= max,
                                ));
                            }
                            continue;
                        }
                        if rule.uplift && !st.strain {
                            // Pushed beyond its compression limit divided
                            // by the strength factor (the solve's flag is
                            // the limit as given).
                            let over = st.over
                                || line
                                    .structure(&structure)
                                    .and_then(|s| s.string(&st.label))
                                    .and_then(|x| x.compression)
                                    .is_some_and(|c| -st.force * gm > c);
                            // Lifted: taut, but turned up by the wire
                            // (2026-12-17); its value the pull up.
                            let lifted = shape.lifted.iter().find(|l| {
                                l.structure == structure && l.strings.contains(&st.label)
                            });
                            let fails = st.slack || over || lifted.is_some();
                            let lifted = lifted.filter(|_| !over);
                            rows.push(StringRow {
                                lifted: lifted.is_some(),
                                ..row(
                                    Measure::Uplift,
                                    Source::String,
                                    lifted.map_or(st.force, |l| -l.up),
                                    0.0,
                                    if fails { 1.0 } else { 0.0 },
                                    !fails,
                                )
                            });
                        }
                    }
                }
            }
            // Fixed posts: their ratings.
            let loads = posts
                .iter()
                .filter(|(c, k, _)| c == case && k == calc)
                .flat_map(|(_, _, p)| p.iter());
            for p in loads {
                if !rule.load || !rule.strings.takes(false) {
                    break;
                }
                let section = p.section.as_ref().map(|(s, _)| s.as_str());
                if !rule.takes_voltage(section.and_then(kv_of))
                    || !filter.takes(Some(&p.structure), section, case)
                {
                    continue;
                }
                let Some(x) = line
                    .structure(&p.structure)
                    .and_then(|s| s.string(&p.label))
                else {
                    continue;
                };
                for m in &p.missing {
                    let note = format!(
                        "\"{}\": post {} on {} in \"{case}\": {m} — its load incomplete",
                        rule.name, p.label, p.structure
                    );
                    if !report.notes.contains(&note) {
                        report.notes.push(note);
                    }
                }
                let ratings = [
                    (Measure::Cantilever, x.cantilever_load, p.cantilever()),
                    (Measure::Compression, x.compression, p.compression()),
                    (Measure::Load, x.max_load, p.tension()),
                ];
                if ratings.iter().all(|(_, r, _)| r.is_none()) {
                    no_rating.insert((p.structure.clone(), p.label.clone()));
                }
                let kind = x.ratings;
                if ratings.iter().any(|(_, r, _)| r.is_some()) {
                    let key = (p.structure.clone(), p.label.clone());
                    match kind {
                        Some(ohl_structures::RatingKind::DesignValue) => {
                            design.insert(key);
                        }
                        None => {
                            unstated.insert(key);
                        }
                        Some(ohl_structures::RatingKind::FailingLoad) => {}
                    }
                }
                for (measure, rating, value) in ratings {
                    let Some(max) = rating.filter(|r| *r > 0.0) else {
                        continue;
                    };
                    let gm = if kind == Some(ohl_structures::RatingKind::DesignValue) {
                        1.0
                    } else {
                        rule.factor()
                    };
                    rows.push(StringRow {
                        rule: k,
                        case: (*case).to_owned(),
                        calculation: *calc,
                        section: section.unwrap_or_default().to_owned(),
                        point: p.section.as_ref().map_or(0, |(_, i)| *i),
                        structure: p.structure.clone(),
                        string: p.label.clone(),
                        strain: false,
                        measure,
                        source: Source::String,
                        value,
                        limit: max / gm,
                        usage: value * gm / max,
                        pass: value * gm <= max,
                        at: p.top,
                        levels: None,
                        level: 2,
                        rating: kind,
                        lifted: false,
                    });
                }
            }
            // A string held by two sections (a TAK's): once, the larger
            // usage kept.
            rows.sort_by(|a, b| {
                (&a.structure, &a.string, a.measure, a.source as u8)
                    .cmp(&(&b.structure, &b.string, b.measure, b.source as u8))
                    .then(b.usage.total_cmp(&a.usage))
            });
            rows.dedup_by(|b, a| {
                (&a.structure, &a.string, a.measure, a.source)
                    == (&b.structure, &b.string, b.measure, b.source)
            });
            report.rows.extend(rows);
        }
        if !any {
            report.notes.push(crate::not_checked::note(
                &rule.name,
                crate::not_checked::Why::NoCase(rule.cases.clone()),
            ));
            continue;
        }
        if let Some(f) = rule.strength_factor.filter(|_| rule.load) {
            report.notes.push(format!(
                "\"{}\": strength factor {f}: every load limit given as a failing load is the \
                 rating divided by it (the maximum loads, the posts' ratings, the compression \
                 limits for uplift)",
                rule.name
            ));
        }
        if rule.load && !design.is_empty() {
            report.notes.push(format!(
                "\"{}\": {} string(s) or post(s) with ratings stated as design values (already \
                 divided by the material factor): compared as given{}",
                rule.name,
                design.len(),
                if rule.strength_factor.is_some() {
                    ", the rule's strength factor not applied to them"
                } else {
                    ""
                }
            ));
        }
        if rule.load && !unstated.is_empty() {
            let note = format!(
                "{} string(s) or post(s) do not state what their ratings are: read as failing \
                 loads (divided by the rule's strength factor where it has one), as files \
                 written before 2026-12-08 are",
                unstated.len()
            );
            // Said once, not per rule.
            if !report
                .notes
                .iter()
                .any(|n| n.contains("do not state what their ratings are"))
            {
                report.notes.push(note);
            }
        }
        if !no_load.is_empty() {
            report.notes.push(no_rating_note(
                &rule.name,
                &format!("{} string(s) without a maximum load", no_load.len()),
                "load rating",
            ));
        }
        if !no_rating.is_empty() {
            report.notes.push(no_rating_note(
                &rule.name,
                &format!("{} fixed post(s) without ratings", no_rating.len()),
                "ratings",
            ));
        }
        if !no_swing.is_empty() && rule.swing {
            report.notes.push(format!(
                "\"{}\": {} string(s) without swing limits of their own{}",
                rule.name,
                no_swing.len(),
                if rule.own_swings().next().is_some() {
                    " (the rule's checked)"
                } else {
                    ": their swing not checked"
                }
            ));
        }
    }
    report
        .rows
        .sort_by(|a, b| a.pass.cmp(&b.pass).then(b.usage.total_cmp(&a.usage)));
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{PresetCheck, RuleSet};
    use ohl_core::budget::Budget;
    use ohl_core::units::{Stress, Temperature};
    use ohl_weather::WeatherCase;

    fn solved(line: &Line, case: &WeatherCase) -> Vec<SectionShape> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
        ohl_line::solve::solve_line(line, &library, case)
            .into_iter()
            .map(Result::unwrap)
            .collect()
    }

    fn example() -> Line {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        Line::load(&root.join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap()
    }

    /// Strings hung on wires past their knee point (2026-12-25): the check
    /// says that the wires can pull harder; not in a cooler case.
    #[test]
    fn the_lowest_tension_is_said() {
        let line = example();
        let rules = [StringRule::blank("invented")];
        let said = |celsius: f64| {
            let case = WeatherCase::still("still", Temperature::from_celsius(celsius));
            let shapes = solved(&line, &case);
            let r = check(
                &line,
                &[("still", None, &shapes)],
                &[],
                &rules,
                &Default::default(),
            );
            let of = |n: &&String| n.contains("load the strings and the structures more");
            r.notes.iter().filter(of).count()
        };
        assert_eq!((said(15.0), said(150.0)), (0, 1));
    }

    /// The example line with INVENTED limits (not from any code): every
    /// string given its own maximum load far above its force, one of them
    /// 1 N (it fails); a rule's limit across the line between the largest
    /// suspension string swing in still air and in the wind: passed in
    /// still air, failed in the wind (dead ends not taken by a suspension
    /// rule: the strings at the sections' ends); a slack suspension string is uplift;
    /// the strings without swing limits of their own said.
    #[test]
    fn load_swing_and_uplift_on_the_example_line() {
        let mut line = example();
        let mut first = None;
        for s in &mut line.structures {
            for st in &mut s.strings {
                let one = first.is_none();
                st.max_load = Some(if one { 1.0 } else { 1e9 });
                if one {
                    first = Some((s.id.clone(), st.label.clone()));
                }
            }
        }
        let (fs, fl) = first.expect("the example has explicit strings");
        let still = WeatherCase::still("still", Temperature::from_celsius(10.0));
        let mut windy = WeatherCase::still("wind", Temperature::from_celsius(10.0));
        windy.wind_pressure = Stress::from_pascals(500.0);
        let (a, b) = (solved(&line, &still), solved(&line, &windy));
        // The largest swing across of a suspension string in each case:
        // the rule's limit between them.
        let most = |shapes: &[SectionShape]| {
            shapes
                .iter()
                .flat_map(|s| s.strings.iter().flatten())
                .filter(|s| !s.strain)
                .map(|s| s.swing.across_deg.abs())
                .fold(0.0f64, f64::max)
        };
        let (calm, blown) = (most(&a), most(&b));
        assert!(blown > calm + 1.0, "{calm} {blown}");
        let limit = (calm + blown) / 2.0;
        let rules = vec![
            StringRule::blank("own limits"),
            StringRule {
                strings: StringKind::Suspension,
                load: false,
                swing: false,
                uplift: false,
                max_swing_across_deg: Some(limit),
                ..StringRule::blank("invented limit across")
            },
        ];
        let r = check(
            &line,
            &[("still", None, &a), ("wind", None, &b)],
            &[],
            &rules,
            &Default::default(),
        );
        // The load: the one at 1 N fails in both cases, the others pass.
        let loads: Vec<&StringRow> = r
            .rows
            .iter()
            .filter(|x| x.measure == Measure::Load)
            .collect();
        assert!(!loads.is_empty());
        for x in &loads {
            let one = (x.structure.as_str(), x.string.as_str()) == (fs.as_str(), fl.as_str());
            assert_eq!(x.pass, !one, "{x:?}");
            assert!((x.usage - x.value / x.limit).abs() < 1e-12);
        }
        // The rule's swing: suspension strings only, passed in still air,
        // some failed in the wind.
        let swings: Vec<&StringRow> = r
            .rows
            .iter()
            .filter(|x| x.measure == Measure::SwingAcross)
            .collect();
        assert!(swings.iter().all(|x| !x.strain && x.source == Source::Rule));
        assert!(swings.iter().filter(|x| x.case == "still").all(|x| x.pass));
        assert!(swings.iter().any(|x| x.case == "wind" && !x.pass));
        // Uplift: none slack on the example line.
        assert!(
            r.rows
                .iter()
                .filter(|x| x.measure == Measure::Uplift)
                .all(|x| x.pass)
        );
        assert!(
            r.notes.iter().any(|n| n.contains("without swing limits")),
            "{:?}",
            r.notes
        );
        // Failures first, then the largest usage.
        let first_pass = r.rows.iter().position(|x| x.pass).unwrap();
        assert!(r.rows[..first_pass].iter().all(|x| !x.pass));
        assert!(
            r.rows[first_pass..]
                .windows(2)
                .all(|w| w[0].usage >= w[1].usage)
        );
        assert!(r.csv(&rules).starts_with("rule,case,structure,string,kind"));
        // A suspension string gone slack: uplift.
        let mut c = a.clone();
        let st = c
            .iter_mut()
            .flat_map(|s| s.strings.iter_mut().flatten())
            .find(|s| !s.strain)
            .unwrap();
        st.slack = true;
        let label = st.label.clone();
        let r = check(
            &line,
            &[("still", None, &c)],
            &[],
            &[StringRule::blank("u")],
            &Default::default(),
        );
        let up: Vec<&StringRow> = r
            .rows
            .iter()
            .filter(|x| x.measure == Measure::Uplift && !x.pass)
            .collect();
        assert_eq!(up.len(), 1, "{up:?}");
        assert_eq!(up[0].string, label);
        assert!(r.marks().contains(&up[0].at));
    }

    /// A suspension string the wire lifts (2026-12-17, an invented
    /// section): in tension, but its uplift row fails, *lifted*, its value
    /// the pull up; the others hang; one note. The wire tensions' results
    /// carry the note too.
    #[test]
    fn a_lifted_string_fails_its_uplift() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let data = root.join("ohl-line/tests/data");
        let line = Line::load(&data.join("lifted-string-steep.ohl.json")).unwrap();
        let insulators =
            ohl_structures::InsulatorLibrary::load_dir(&root.join("../libraries/insulators"))
                .unwrap();
        let line = line
            .resolve(&ohl_structures::StructureLibrary::default(), &insulators)
            .unwrap();
        let library = ohl_cables::Library::load(&data.join("lifted-string.ohlw")).unwrap();
        let case = WeatherCase::still("cold", Temperature::from_celsius(-10.0));
        let shapes: Vec<SectionShape> = ohl_line::solve::solve_line(&line, &library, &case)
            .into_iter()
            .map(Result::unwrap)
            .collect();
        let solved = [("cold", None, &shapes[..])];
        let r = check(
            &line,
            &solved,
            &[],
            &[StringRule::blank("u")],
            &Default::default(),
        );
        let up: Vec<&StringRow> = r
            .rows
            .iter()
            .filter(|x| x.measure == Measure::Uplift)
            .collect();
        assert_eq!(up.len(), 2);
        for x in up {
            let lifted = x.structure == "M2";
            assert_eq!((x.pass, x.lifted), (!lifted, lifted), "{x:?}");
            assert_eq!(x.uplift_words(), if lifted { "lifted" } else { "hangs" });
            assert_eq!(x.value < 0.0, lifted);
        }
        let said = |notes: &[String]| {
            notes
                .iter()
                .filter(|n| n.starts_with("NOT ON THE SAFE SIDE: the wire lifts 1 suspension"))
                .count()
        };
        assert_eq!(said(&r.notes), 1, "{:?}", r.notes);
        let t = crate::tension::check(
            &line,
            &library,
            &solved,
            &[crate::tension::TensionRule {
                factor: 0.5,
                ..crate::tension::TensionRule::blank("t")
            }],
            &Default::default(),
        );
        assert_eq!(said(&t.notes), 1, "{:?}", t.notes);
        // The wind positions (the ground clearances', the danger trees').
        let p = crate::positions::solve_positions(
            &line,
            &library,
            std::slice::from_ref(&case),
            Default::default(),
            &Budget::new(),
        )
        .unwrap();
        assert_eq!(said(&p.notes), 1, "{:?}", p.notes);
    }

    /// String rules in a rule file read and write back; defaults (all
    /// strings, the strings' own limits and uplift checked); bad values
    /// refused.
    /// A rule's voltages take each string by its own section's voltage
    /// (before 2026-10-25 the list of the line's distinct voltages was
    /// indexed by the section's place: another section's).
    #[test]
    fn voltages_by_each_section() {
        let line = example();
        let pot = line.potentials().unwrap();
        let kv = |id: &str| pot.get(id).copied().flatten().map(|p| p.nominal_kv);
        let Some(v) = line.sections.iter().find_map(|s| kv(&s.id)) else {
            return;
        };
        let still = WeatherCase::still("still", Temperature::from_celsius(10.0));
        let a = solved(&line, &still);
        let rule = StringRule {
            voltages: vec![v],
            ..StringRule::blank("one voltage")
        };
        let r = check(
            &line,
            &[("still", None, &a)],
            &[],
            &[rule],
            &Default::default(),
        );
        assert!(!r.rows.is_empty());
        for row in &r.rows {
            let sec = line
                .sections
                .iter()
                .find(|s| s.points.iter().any(|p| p.structure == row.structure))
                .map(|s| s.id.clone());
            assert!(sec.is_some());
        }
        // Every section of that voltage has its strings checked, none other.
        let taken: std::collections::BTreeSet<&str> =
            r.rows.iter().map(|x| x.section.as_str()).collect();
        for s in &line.sections {
            if taken.contains(s.id.as_str()) {
                assert_eq!(kv(&s.id), Some(v), "{}", s.id);
            }
        }
    }

    #[test]
    fn string_rules_in_a_rule_file() {
        let text = "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"s\"\n\
            [[string_rule]]\nname = \"own\"\n\
            [[string_rule]]\nname = \"wind\"\ncases = [\"wind*\"]\nstrings = \"suspension\"\n\
            voltages = [220.0]\nload = false\nmax_swing_across_deg = 60.0\n";
        let set = RuleSet::parse(text).unwrap();
        assert_eq!(set.string_rules.len(), 2);
        let (a, b) = (&set.string_rules[0], &set.string_rules[1]);
        assert_eq!(a, &StringRule::blank("own"));
        assert_eq!(b.strings, StringKind::Suspension);
        assert!(!b.load && b.swing && b.uplift);
        assert_eq!(b.max_swing_across_deg, Some(60.0));
        assert!(b.takes_voltage(Some(220.0)) && !b.takes_voltage(Some(380.0)));
        assert!(b.applies("wind 500") && !b.applies("still"));
        assert!(set.is_for(PresetCheck::Strings));
        let back = RuleSet::parse(&set.to_toml()).unwrap();
        assert_eq!(back.string_rules, set.string_rules);
        // Without a strength factor: none read (1), the file version 1
        // as before (2026-12-06).
        assert!(set.string_rules.iter().all(|r| r.strength_factor.is_none()));
        assert_eq!(
            set.written_version(),
            crate::rules::BEFORE_TO_GROUND_VERSION
        );
        for bad in [
            "strings = \"pin\"",
            "max_swing_deg = 0.0",
            "load = false\nswing = false\nuplift = false",
        ] {
            let e = RuleSet::parse(&format!(
                "format = \"ohl-clearance-rules\"\nversion = 1\n[[string_rule]]\nname = \"x\"\n{bad}\n"
            ))
            .unwrap_err();
            assert!(e.contains("string rule"), "{e}");
        }
    }

    /// A conductor on an upright post 1.6 m tall (T2), INVENTED ratings:
    /// a cantilever load far above its load (passes), a compression
    /// rating of 1 N (fails), no tension rating (no row); in the wind.
    fn on_a_post() -> Line {
        Line::from_json(
            r#"{
  "format": "ohl-line", "version": 17, "name": "post", "crs": "local",
  "structures": [
    {"id": "T1", "position": [0, 0, 0], "orientation_deg": -90,
     "wires": [{"label": "W1", "position": [0, 0, 30], "set": 1}]},
    {"id": "T2", "position": [300, 0, 0], "orientation_deg": -90,
     "points": [{"label": "A1", "position": [300, 0, 28.4]}],
     "strings": [{"label": "P1", "top": "A1", "wire": "W1", "length": 1.6,
                  "angle_deg": 180.0, "weight": 450.0, "wind_area": 0.3,
                  "post": true, "cantilever_load": 80000.0, "compression": 1.0}],
     "wires": [{"label": "W1", "position": [300, 0, 30], "set": 1}]},
    {"id": "T3", "position": [600, 0, 0], "orientation_deg": -90,
     "wires": [{"label": "W1", "position": [600, 0, 30], "set": 1}]}
  ],
  "sections": [{"id": "S", "cable": "acsr-drake-26-7", "bundle": 1,
    "points": [{"structure": "T1", "set": 1}, {"structure": "T2", "set": 1},
               {"structure": "T3", "set": 1}],
    "stringing": {"kind": "tension", "horizontal_tension": 20000.0, "temperature": 15.0}}]
}"#,
        )
        .unwrap()
    }

    /// A fixed post's ratings: a row for each rating given (its
    /// cantilever load from its base moment, its compression), none for
    /// uplift or swing; the value the post's load gives.
    #[test]
    fn a_post_is_checked_against_its_ratings() {
        let line = on_a_post();
        line.validate().unwrap();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
        let mut windy = WeatherCase::still("wind", Temperature::from_celsius(10.0));
        windy.wind_pressure = Stress::from_pascals(500.0);
        let shapes = solved(&line, &windy);
        let posts = ohl_line::post::post_loads(&line, &library, &windy, &shapes);
        assert_eq!(posts.len(), 1);
        let p = &posts[0];
        // The wind across: bending; the wire's weight and its own: pushed.
        assert!(p.cantilever() > 300.0 && p.compression() > 450.0, "{p:?}");
        assert_eq!(p.tension(), 0.0);
        let r = check(
            &line,
            &[("wind", None, &shapes)],
            &[("wind", None, &posts)],
            &[StringRule::blank("own")],
            &Default::default(),
        );
        let of_post: Vec<&StringRow> = r.rows.iter().filter(|x| x.string == "P1").collect();
        assert_eq!(of_post.len(), 2, "{of_post:?}");
        let cantilever = of_post
            .iter()
            .find(|x| x.measure == Measure::Cantilever)
            .unwrap();
        assert!(cantilever.pass && (cantilever.value - p.cantilever()).abs() < 1e-9);
        let pushed = of_post
            .iter()
            .find(|x| x.measure == Measure::Compression)
            .unwrap();
        assert!(!pushed.pass && (pushed.value - p.compression()).abs() < 1e-9);
        assert_eq!(pushed.at, p.top);
        // Without ratings: said.
        let mut bare = line.clone();
        let x = &mut bare.structures[1].strings[0];
        x.cantilever_load = None;
        x.compression = None;
        let r = check(
            &bare,
            &[("wind", None, &shapes)],
            &[("wind", None, &posts)],
            &[StringRule::blank("own")],
            &Default::default(),
        );
        assert!(r.rows.iter().all(|x| x.string != "P1"));
        assert!(
            r.notes.iter().any(|n| n.contains("without ratings")),
            "{:?}",
            r.notes
        );
    }

    /// The remark on the moment in a post's clamp under estimated jumper
    /// forces follows the option of the jumper's route, not the line's, whether
    /// a section ends at the post or not (2026-12-29; before, there the line's).
    #[test]
    fn the_clamp_moment_note_follows_the_routes_option() {
        use ohl_line::JumperLoads::{Estimate, Pull};
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
        let calm = WeatherCase::still("calm", Temperature::from_celsius(10.0));
        let bare = on_a_post();
        let shapes = solved(&bare, &calm);
        let posts = ohl_line::post::post_loads(&bare, &library, &calm, &shapes);
        // A jumper from the post's clamp (`on`: a section there, or a second
        // post without one) to a wire point fixed to the structure.
        let with = |on: u32, own: ohl_line::JumperLoads, routes: ohl_line::JumperLoads| {
            let mut json: serde_json::Value = serde_json::from_str(&bare.to_json()).unwrap();
            json["routes"] = serde_json::json!([{"id": "main"}]);
            json["jumpers"] = serde_json::json!([{"id": "J1", "cable": "acsr-drake-26-7",
                "from": {"structure": "T2", "set": on}, "to": {"structure": "T2", "set": 9},
                "sag": 0.8, "temperature": 15.0}]);
            let t2 = &mut json["structures"][1];
            for (list, more) in [
                (
                    "points",
                    serde_json::json!([
                    {"label": "A2", "position": [300.0, 4.0, 28.4]}]),
                ),
                (
                    "strings",
                    serde_json::json!([
                    {"label": "P2", "top": "A2", "wire": "W2", "length": 1.6, "post": true}]),
                ),
                (
                    "wires",
                    serde_json::json!([
                    {"label": "W2", "position": [300.0, 4.0, 30.0], "set": 2},
                    {"label": "FIX", "position": [300.0, 2.0, 29.0], "set": 9}]),
                ),
            ] {
                let all = t2[list].as_array_mut().unwrap();
                all.extend(more.as_array().unwrap().iter().cloned());
            }
            let mut line = Line::from_json(&json.to_string()).unwrap();
            line.validate().unwrap();
            line.solver.jumper_loads = own;
            let mut p = line.parameters();
            p.solver.jumper_loads = routes;
            line.routes[0].parameters = Some(p);
            for s in &mut line.structures {
                s.routes = vec!["main".into()];
            }
            line
        };
        let note = |line: &Line| {
            let r = check(
                line,
                &[("calm", None, &shapes)],
                &[("calm", None, &posts)],
                &[StringRule::blank("own")],
                &Default::default(),
            );
            (r.notes.into_iter()).find(|n| n.contains("the moment of jumpers held"))
        };
        let right = note(&with(1, Estimate, Estimate));
        assert!(right.as_ref().unwrap().contains("J1"), "{right:?}");
        assert_eq!(note(&with(1, Pull, Estimate)), right);
        assert_eq!(note(&with(1, Estimate, Pull)), None);
        assert_eq!(note(&with(2, Pull, Estimate)), right);
        assert_eq!(note(&with(2, Estimate, Pull)), None);
    }

    /// Six jumpers from a post's clamp, each on two routes of different
    /// parameters, make 64 combinations: all checked. Seven make 128: 64 of
    /// them, and the answer says that not all are.
    #[test]
    fn as_many_combinations_of_a_posts_jumpers_as_the_limit_and_the_post_said() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
        let calm = WeatherCase::still("calm", Temperature::from_celsius(10.0));
        for (n, not_all) in [(6, false), (7, true)] {
            let mut json: serde_json::Value = serde_json::from_str(&on_a_post().to_json()).unwrap();
            json["routes"] = serde_json::json!([{"id": "main"}, {"id": "branch"}]);
            let jumpers = (0..n).map(|k| {
                serde_json::json!({"id": format!("J{k}"), "cable": "acsr-drake-26-7",
                    "from": {"structure": "T2", "set": 1}, "to": {"structure": "T2", "set": 9},
                    "sag": 0.8 + 0.05 * f64::from(k), "temperature": 15.0})
            });
            json["jumpers"] = jumpers.collect();
            let fixed =
                serde_json::json!({"label": "FIX", "position": [300.0, 2.0, 29.0], "set": 9});
            json["structures"][1]["wires"]
                .as_array_mut()
                .unwrap()
                .push(fixed);
            let mut line = Line::from_json(&json.to_string()).unwrap();
            let mut p = line.parameters();
            p.defaults.jumper_exit_angle_deg = 80.0;
            line.routes[1].parameters = Some(p);
            for s in &mut line.structures {
                s.routes = vec!["main".into(), "branch".into()];
            }
            line.validate().unwrap();
            let shapes = solved(&line, &calm);
            let posts = ohl_loads::post_sets::post_loads(&line, &library, &calm, &shapes);
            assert_eq!(posts.len(), 64);
            let r = check(
                &line,
                &[("calm", None, &shapes)],
                &[("calm", None, &posts)],
                &[StringRule::blank("own")],
                &Default::default(),
            );
            let said: Vec<&String> = (r.notes.iter())
                .filter(|n| n.starts_with("NOT ALL CHECKED"))
                .collect();
            assert_eq!(said.len(), usize::from(not_all), "{said:?}");
            for note in said {
                assert!(note.ends_with("on T2 (128 combinations)"), "{note}");
                assert!(ohl_document::is_open(note), "{note}");
            }
        }
    }

    /// A post's own ice (2026-12-26): with its ice diameter its weight is in
    /// the compression checked (by hand: a cylinder 0.26 × 1.64 m of
    /// 900 kg/m³, 768.500 N); without it left out and said.
    #[test]
    fn a_posts_own_ice_is_checked_or_said() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
        let mut iced = WeatherCase::still("iced", Temperature::from_celsius(0.0));
        iced.ice_thickness = ohl_core::units::Length::from_millimeters(20.0);
        iced.ice_density = Some(ohl_core::units::Density::from_kilograms_per_cubic_meter(
            900.0,
        ));
        let bare = on_a_post();
        let mut given = on_a_post();
        given.structures[1].strings[0].ice_diameter = Some(0.22);
        let of = |line: &Line| {
            let shapes = solved(line, &iced);
            let posts = ohl_line::post::post_loads(line, &library, &iced, &shapes);
            let r = check(
                line,
                &[("iced", None, &shapes)],
                &[("iced", None, &posts)],
                &[StringRule::blank("own")],
                &Default::default(),
            );
            let row = (r.rows.iter())
                .find(|x| x.string == "P1" && x.measure == Measure::Compression)
                .unwrap();
            let said = r.notes.iter().filter(|n| n.contains("ice diameter"));
            (row.value, said.count())
        };
        let ((before, said), (after, silent)) = (of(&bare), of(&given));
        assert!(
            (after - before - 768.499_537).abs() < 1e-5,
            "{before} {after}"
        );
        assert_eq!((said, silent), (1, 0));
    }

    /// A level post the wire pulls up (its neighbours 70 m higher): its ice
    /// relieves it, so it is checked without (by hand: 1.6 m × the pull less
    /// half that × its bare 450 N, over 1.6 m), and that is said.
    #[test]
    fn a_post_pulled_up_is_checked_without_its_ice() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
        let mut iced = WeatherCase::still("iced", Temperature::from_celsius(0.0));
        iced.ice_thickness = ohl_core::units::Length::from_millimeters(5.0);
        let mut line = on_a_post();
        for k in [0, 2] {
            line.structures[k].wires[0].position[2] = 100.0;
        }
        line.structures[1].points[0].position = [300.0, 1.6, 30.0];
        line.structures[1].strings[0].ice_diameter = Some(0.22);
        let shapes = solved(&line, &iced);
        let posts = ohl_line::post::post_loads(&line, &library, &iced, &shapes);
        let up = posts[0].top_force;
        assert!(up[2] > 1000.0, "{up:?}");
        let r = check(
            &line,
            &[("iced", None, &shapes)],
            &[("iced", None, &posts)],
            &[StringRule::blank("own")],
            &Default::default(),
        );
        let row = (r.rows.iter())
            .find(|x| x.string == "P1" && x.measure == Measure::Cantilever)
            .unwrap();
        let by_hand = up[0].hypot(up[2] - 225.0);
        assert!(
            (row.value - by_hand).abs() < 1e-6,
            "{} {by_hand}",
            row.value
        );
        assert!(
            (r.notes.iter()).any(|n| n.contains("less of their own ice") && n.contains("P1 on T2")),
            "{:?}",
            r.notes
        );
    }

    /// A jumper passing through a post's clamp (2026-12-26) counts for the
    /// post's ratings: without it the post here carries nothing but itself.
    #[test]
    fn a_post_holding_a_jumper_is_checked_against_its_ratings() {
        // (The jumper read from the project file's form.)
        let mut line = Line::from_json(
            r#"{
  "format": "ohl-line", "version": 17, "name": "post", "crs": "local",
  "structures": [
    {"id": "T1", "position": [0, 0, 0], "orientation_deg": -90,
     "wires": [{"label": "W1", "position": [0, 0, 30], "set": 1}]},
    {"id": "T2", "position": [300, 0, 0], "orientation_deg": -90,
     "points": [{"label": "A4", "position": [300, 2, 27]}],
     "strings": [{"label": "P4", "top": "A4", "wire": "W4", "length": 1.5,
                  "angle_deg": 180.0, "weight": 300.0, "post": true,
                  "cantilever_load": 1.0, "compression": 310.0}],
     "wires": [{"label": "W1", "position": [300, 0, 30], "set": 1},
               {"label": "W4", "position": [300, 2, 28.5]},
               {"label": "W5", "position": [297, 2, 30], "set": 5},
               {"label": "W6", "position": [303, 2, 30], "set": 6}]}
  ],
  "jumpers": [{"id": "J", "cable": "acsr-drake-26-7", "length": 7.2, "temperature": 10.0,
    "from": {"structure": "T2", "set": 5}, "to": {"structure": "T2", "set": 6}}],
  "sections": [{"id": "S", "cable": "acsr-drake-26-7", "bundle": 1,
    "points": [{"structure": "T1", "set": 1}, {"structure": "T2", "set": 1}],
    "stringing": {"kind": "tension", "horizontal_tension": 20000.0, "temperature": 15.0}}]
}"#,
        )
        .unwrap();
        let mut bare = line.clone();
        bare.jumpers.clear();
        line.jumpers[0].edit_supports(|c| c.push(ohl_line::JumperClamp::new("W4", 0.5)));
        line.validate().unwrap();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
        let mut windy = WeatherCase::still("wind", Temperature::from_celsius(10.0));
        windy.wind_pressure = Stress::from_pascals(500.0);
        let rows = |line: &Line| -> Vec<StringRow> {
            let shapes = solved(line, &windy);
            let posts = ohl_line::post::post_loads(line, &library, &windy, &shapes);
            check(
                line,
                &[("wind", None, &shapes)],
                &[("wind", None, &posts)],
                &[StringRule::blank("own")],
                &Default::default(),
            )
            .rows
            .into_iter()
            .filter(|x| x.string == "P4")
            .collect()
        };
        assert!(rows(&bare).iter().all(|x| x.pass), "{:?}", rows(&bare));
        // Said: the clamp taken free to turn.
        let note = ohl_line::post::turning_clamp_note(&line).unwrap();
        assert!(note.ends_with(": J through P4 at T2"), "{note}");
        assert!(ohl_line::post::turning_clamp_note(&bare).is_none());
        let held = rows(&line);
        for measure in [Measure::Cantilever, Measure::Compression] {
            let row = held.iter().find(|x| x.measure == measure);
            let row = row.unwrap_or_else(|| panic!("{measure:?}: {held:?}"));
            assert!(!row.pass, "{row:?}");
        }
    }

    /// The strength factor (decided 2026-12-06), with INVENTED ratings
    /// (not from any code): without one every force row is compared with
    /// the rating as given and the results warn "NOT ON THE SAFE SIDE";
    /// with 2.0 every force limit halves — a string loaded between half
    /// its rating and its rating passes without and fails with it, the
    /// post's cantilever likewise — the swing rows unchanged, no warning,
    /// a note saying the factor; below 1 refused.
    #[test]
    fn the_strength_factor_divides_every_rating() {
        let mut line = example();
        let still = WeatherCase::still("still", Temperature::from_celsius(10.0));
        let a = solved(&line, &still);
        // The first suspension string's force; its rating 1.5 times that.
        let st = a
            .iter()
            .flat_map(|s| s.strings.iter().flatten())
            .find(|s| !s.strain && s.force > 0.0)
            .unwrap()
            .clone();
        for s in &mut line.structures {
            for x in &mut s.strings {
                if x.label == st.label {
                    x.max_load = Some(1.5 * st.force);
                }
            }
        }
        let a = solved(&line, &still);
        let plain = StringRule::blank("plain");
        let factored = StringRule {
            strength_factor: Some(2.0),
            max_swing_deg: Some(45.0),
            ..StringRule::blank("factored")
        };
        let rules = [
            StringRule {
                max_swing_deg: Some(45.0),
                ..plain.clone()
            },
            factored.clone(),
        ];
        let r = check(
            &line,
            &[("still", None, &a)],
            &[],
            &rules,
            &Default::default(),
        );
        let load = |rule: usize| {
            r.rows
                .iter()
                .find(|x| {
                    x.rule == rule
                        && x.measure == Measure::Load
                        && x.string == st.label
                        && (x.value - st.force).abs() < 1e-6
                })
                .unwrap()
                .clone()
        };
        let (p, f) = (load(0), load(1));
        assert!(p.pass && (p.limit - 1.5 * st.force).abs() < 1e-6, "{p:?}");
        assert!((p.usage - 1.0 / 1.5).abs() < 1e-9);
        assert!(!f.pass && (f.limit - 0.75 * st.force).abs() < 1e-6, "{f:?}");
        assert!((f.usage - 2.0 / 1.5).abs() < 1e-9);
        // The swing rows: the same in both rules.
        let swing = |rule: usize| -> Vec<(f64, f64)> {
            r.rows
                .iter()
                .filter(|x| x.rule == rule && x.measure == Measure::Swing)
                .map(|x| (x.value, x.limit))
                .collect()
        };
        assert_eq!(swing(0), swing(1));
        // The warning names the rule without a factor only.
        let w = r.strength_warning(&rules).unwrap();
        assert!(
            w.starts_with("Failing loads compared without a strength factor")
                && w.contains("\"plain\"")
                && w.contains("γM of at least 2.0"),
            "{w}"
        );
        assert!(!w.contains("\"factored\""), "{w}");
        assert!(r.strength_warning(&rules[1..]).is_none());
        assert!(
            r.notes
                .iter()
                .any(|n| n.contains("\"factored\": strength factor 2")),
            "{:?}",
            r.notes
        );
        // The CSV gives the factor of each force row.
        let csv = r.csv(&rules);
        assert!(
            csv.lines()
                .next()
                .unwrap()
                .contains("limit_from,strength_factor,value")
        );
        assert!(
            csv.lines()
                .any(|l| l.starts_with("factored,") && l.contains(",string,2.0,"))
        );
        assert!(
            csv.lines()
                .any(|l| l.starts_with("plain,") && l.contains(",string,1.0,"))
        );
        // A post's ratings likewise.
        let post = on_a_post();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
        let mut windy = WeatherCase::still("wind", Temperature::from_celsius(10.0));
        windy.wind_pressure = Stress::from_pascals(500.0);
        let shapes = solved(&post, &windy);
        let loads = ohl_line::post::post_loads(&post, &library, &windy, &shapes);
        let mut post = post;
        // A cantilever rating 1.5 times its load.
        post.structures[1].strings[0].cantilever_load = Some(1.5 * loads[0].cantilever());
        let cantilever = |rule: &StringRule| {
            check(
                &post,
                &[("wind", None, &shapes)],
                &[("wind", None, &loads)],
                std::slice::from_ref(rule),
                &Default::default(),
            )
            .rows
            .into_iter()
            .find(|x| x.measure == Measure::Cantilever)
            .unwrap()
        };
        assert!(cantilever(&plain).pass);
        let c = cantilever(&factored);
        assert!(
            !c.pass && (c.limit - 0.75 * loads[0].cantilever()).abs() < 1e-6,
            "{c:?}"
        );
        // Read and written back; refused below 1.
        let set = RuleSet {
            string_rules: vec![factored.clone()],
            ..RuleSet::default()
        };
        assert_eq!(set.written_version(), crate::rules::BEFORE_AVIATION_VERSION);
        let text = set.to_toml();
        assert!(text.contains("strength_factor = 2.0"), "{text}");
        assert_eq!(RuleSet::parse(&text).unwrap().string_rules, vec![factored]);
        let e = RuleSet::parse(
            "format = \"ohl-clearance-rules\"\nversion = 2\n[[string_rule]]\nname = \"x\"\n\
             strength_factor = 0.5\n",
        )
        .unwrap_err();
        assert!(e.contains("strength factor"), "{e}");
    }
}
