// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a check did not check (2026-12-24): a rule without any of its
//! weather cases, without its surface or its points, and the spans with no
//! ground under a part of them. Kept in one list ([`NotChecked`]) beside
//! the findings of every check, so that "nothing below a rule" is never
//! said of what was not looked at.
//!
//! The ground under the wires is a look of its own ([`without_ground`]):
//! the search for the smallest distance passes over what lies far away and
//! cannot tell "far" from "no ground there"; its results stay as they are.
//! So is the look for where the ground ends beside a wire, nearer than a
//! rule needs it ([`ground_ends_beside`], 2026-12-26), and for where a
//! point cloud has no points at all there ([`scan_ends_beside`]).

use std::collections::HashMap;

use ohl_core::budget::Budget;
use ohl_document::Judgement;
use ohl_terrain::Terrain;
use ohl_terrain::scan::Gaps;

use crate::checks::Wire;
use crate::geometry::P3;

/// How every note of something not checked begins, one that is on the safe
/// side too.
const NOT: &str = ohl_document::NOT_CHECKED;

/// How a note of something not checked begins here.
pub const MARK: &str = "NOT CHECKED, NOT ON THE SAFE SIDE";

/// The shortest length of a span without ground under it that is said, m:
/// less is the rounding of a wire along the edge of a surface.
pub const LEAST: f64 = 0.1;

/// How far the path looked at may lie beside the wire in plan, m: a wire
/// blown out is followed in straight pieces this close to it.
const BESIDE: f64 = 0.05;

/// The words of [`Why::NoCase`].
const NO_CASE: &str = "none of its weather cases";

/// Spans named in a note before "and n more".
const NAMED: usize = 3;

/// Why something was not checked.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Why {
    /// A rule to the ground, and no ground given.
    NoGround,
    /// A rule to a surface that is not there.
    NoSurface(String),
    /// No ground under (a part of) the spans listed: outside the surface or
    /// over a hole in it.
    GroundMissing,
    /// The ground ends beside the spans listed nearer than the rule needs
    /// it ([`SpanWithout::beside`]).
    GroundEnds,
    /// Not all the ground near the spans listed could be had, for the reason
    /// given ([`crate::grounded`]).
    GroundNotHad(String),
    /// The point cloud has no points of any class beside the spans listed
    /// nearer than the rule looks at them ([`SpanWithout::beside`]).
    ScanEnds,
    /// None of the rule's weather cases is among those run (the names it
    /// gives).
    NoCase(Vec<String>),
    /// Weather cases the rule names that are not in the project; it runs in
    /// its others ([`crate::case_names::not_in_project`]).
    NotInProject(Vec<String>),
    /// A pair of weather cases, one of them not among those run.
    NoCasePair(String, String),
    /// A rule to points, and no points given.
    NoPoints,
    /// A rule to points whose classes the class scheme does not have.
    NoClass,
    /// A rule to other lines, and no other line given.
    NoOtherLine,
    /// Another reason, in words: what is not checked and why.
    Other(String),
}

impl Why {
    /// A rule to the ground (`surface`: to the one it names) that is not
    /// there.
    pub fn no_ground(surface: &Option<String>) -> Self {
        match surface {
            Some(name) => Self::NoSurface(name.clone()),
            None => Self::NoGround,
        }
    }
}

/// How far beside a wire the ground or the points go, m.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beside {
    /// How far the rule needs it.
    pub needed: f64,
    /// Where it ends.
    pub there: f64,
}

/// A span (or jumper) with no ground under a part of it, or too little
/// beside it.
#[derive(Debug, Clone, PartialEq)]
pub struct SpanWithout {
    /// Its section, or `jumper:<id>`.
    pub section: String,
    /// Its number in the section, from 0 (a jumper: 0).
    pub span: usize,
    /// The length in plan with no ground under it, m: the most over the
    /// positions looked at.
    pub length: f64,
    /// That length as a share of the wire's own, 0–1.
    pub share: f64,
    /// A point of the wire there: the middle of the longest piece; where
    /// the ground ends beside it, the nearest to its end.
    pub at: P3,
    /// Ground under all of it, but not as far beside it as needed, or
    /// points not that far (length and share are then 0).
    pub beside: Option<Beside>,
}

impl SpanWithout {
    /// "S1 span 2", "jumper J1".
    pub fn name(&self) -> String {
        match self.section.strip_prefix("jumper:") {
            Some(j) => format!("jumper {j}"),
            None => format!("{} span {}", self.section, self.span + 1),
        }
    }

    /// "100 %", "12 %", "under 1 %".
    pub fn percent(&self) -> String {
        match (100.0 * self.share).round() {
            p if p >= 1.0 => format!("{p:.0} %"),
            _ => "under 1 %".into(),
        }
    }

    /// Whether it leaves more unchecked than `other`, of the same span and
    /// reason.
    fn worse(&self, other: &Self) -> bool {
        let short = |s: &Self| s.beside.map_or(s.length, |b| b.needed - b.there);
        short(self) > short(other)
    }
}

/// What one rule did not check, for one reason.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// The rule's name (empty: not of one rule).
    pub rule: String,
    /// Why.
    pub why: Why,
    /// The spans it concerns ([`Why::GroundMissing`]; else none: the whole
    /// rule).
    pub spans: Vec<SpanWithout>,
}

impl Entry {
    /// The largest distance needed beside its spans, and the spans with
    /// the least there, in words.
    fn beside(&self) -> (String, String) {
        let beside = |s: &SpanWithout| s.beside.map_or((0.0, 0.0), |b| (b.needed, b.there));
        let needed = self.spans.iter().map(|s| beside(s).0).fold(0.0, f64::max);
        let mut worst: Vec<&SpanWithout> = self.spans.iter().collect();
        worst.sort_by(|a, b| beside(a).1.total_cmp(&beside(b).1));
        let mut names: Vec<String> = worst
            .iter()
            .take(NAMED)
            .map(|s| format!("{} ({} beside it)", s.name(), down(beside(s).1)))
            .collect();
        let more = self.spans.len().saturating_sub(NAMED);
        if more > 0 {
            names.push(format!("and {more} more"));
        }
        (up(needed), names.join(", "))
    }

    /// The entry in one note: what is left out, why it can be unsafe, what
    /// makes it safe.
    pub fn note(&self) -> String {
        let rule = if self.rule.is_empty() {
            String::new()
        } else {
            format!("rule \"{}\": ", self.rule)
        };
        let (what, unsafe_why, safe) = match &self.why {
            Why::GroundMissing => {
                let mut worst: Vec<&SpanWithout> = self.spans.iter().collect();
                worst.sort_by(|a, b| b.share.total_cmp(&a.share));
                let mut names: Vec<String> = worst
                    .iter()
                    .take(NAMED)
                    .map(|s| format!("{} ({} of it)", s.name(), s.percent()))
                    .collect();
                let more = self.spans.len().saturating_sub(NAMED);
                if more > 0 {
                    names.push(format!("and {more} more"));
                }
                (
                    format!(
                        "no ground under {}: {}",
                        count(self.spans.len(), "span"),
                        names.join(", ")
                    ),
                    "the wire can be nearer to the ground there than required",
                    "give the terrain there",
                )
            }
            Why::GroundEnds => {
                let (needed, names) = self.beside();
                return format!(
                    "{MARK}: {rule}the ground ends nearer to {} than the {needed} it has to be \
                     looked at: {names}; ground farther out can be nearer to the wire than \
                     required: give ground as far as {needed} beside the wires, where they swing \
                     too (a survey or terrain surface reaching farther out; from LiDAR, a surface \
                     built without \"near the line only\" or a larger --corridor)",
                    count(self.spans.len(), "span"),
                );
            }
            Why::GroundNotHad(why) => {
                let mut names: Vec<String> = self
                    .spans
                    .iter()
                    .take(NAMED)
                    .map(SpanWithout::name)
                    .collect();
                let more = self.spans.len().saturating_sub(NAMED);
                if more > 0 {
                    names.push(format!("and {more} more"));
                }
                return format!(
                    "{MARK}: {rule}the ground near {} could not all be made from the LiDAR \
                     points: {} ({why}); a clearance to the ground given there is to the part \
                     that could, and the wire can be nearer to the rest than required: run the \
                     check again with the point cloud at hand; if it says so again, check these \
                     spans against a survey or a terrain surface",
                    count(self.spans.len(), "span"),
                    names.join(", ")
                );
            }
            Why::ScanEnds => {
                let (needed, names) = self.beside();
                return format!(
                    "{MARK}: {rule}the point cloud has places without any point nearer to {} \
                     than the {needed} they have to be looked at: {names}; the scan ends or \
                     has a hole there, or it is water; what stands there was not measured and can \
                     be nearer to the wire than required: give a point cloud that reaches {needed} \
                     beside the wires, where they swing too (one scanned, or cut out of the whole \
                     scan, farther out); over open water look at the map",
                    count(self.spans.len(), "span"),
                );
            }
            Why::NoGround => (
                "no ground given".to_owned(),
                "every wire can be nearer to the ground than required",
                "give the terrain or LiDAR ground",
            ),
            Why::NoSurface(name) => (
                format!("no terrain surface \"{name}\" given"),
                "every wire can be nearer to it than required",
                "give a project that holds the surface, or correct its name in the rule",
            ),
            Why::NoCase(cases) => (
                format!(
                    "{NO_CASE}{} was run",
                    if cases.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", cases.join(", "))
                    }
                ),
                "what it requires can be broken in them",
                "run a weather case it names, or correct the names in the rule",
            ),
            Why::NotInProject(cases) => (
                format!(
                    "{} not in the project (renamed or deleted?)",
                    cases_are(cases)
                ),
                "what it requires can be broken there, the other cases alone are checked",
                "give the case that name in the weather case library, or correct the name in \
                 the rule",
            ),
            Why::NoCasePair(a, b) => (
                format!("its pair of weather cases [{a}, {b}] was not run"),
                "what it requires can be broken between them",
                "run both weather cases, or correct the names in the rule",
            ),
            Why::NoPoints => (
                "no LiDAR points given".to_owned(),
                "every wire can be nearer to the points of its classes than required",
                "give the point cloud",
            ),
            Why::NoClass => (
                "the class scheme has none of its classes".to_owned(),
                "every wire can be nearer to such points than required",
                "give the class scheme the points are classified by",
            ),
            Why::NoOtherLine => (
                "no wire of another line to check against".to_owned(),
                "the wires can be nearer to another line's than required",
                "give the other line",
            ),
            Why::Other(text) => return format!("{MARK}: {rule}{text}"),
        };
        format!("{MARK}: {rule}{what}; {unsafe_why}: {safe}")
    }
}

/// The note of rule `rule` not checked for `why` (empty: not of one rule),
/// for a check whose notes say what it did not check ([`left_out`]).
pub fn note(rule: &str, why: Why) -> String {
    Entry {
        rule: rule.to_owned(),
        why,
        spans: Vec::new(),
    }
    .note()
}

/// The notes of a check that say something was not checked ("NOT CHECKED:
/// …", [`MARK`]), at their start or after what they are about.
pub fn left_out<S: AsRef<str>>(notes: &[S]) -> usize {
    (notes.iter())
        .filter(|n| ohl_document::is_open(n.as_ref()))
        .count()
}

/// Whether `note` says what is not on the safe side or not checked, at its
/// start or after what it is about (`S1: … NOT ON THE SAFE SIDE …`; only at
/// its start before 2026-12-26): [`ohl_document::is_warning`], where the
/// words are decided.
pub fn is_warning(note: &str) -> bool {
    ohl_document::is_warning(note)
}

/// The head line `text` of a result with how many of `notes`, which stand
/// below it, are not checked and how many not on the safe side, split as
/// their headings are ("…; 1 not checked, 8 not on the safe side: see below";
/// none: as it is): nobody reads or quotes the line without it.
pub fn head_line<S: AsRef<str>>(text: &str, notes: &[S]) -> String {
    let Some(counts) = ohl_document::notes::counts(notes) else {
        return text.to_owned();
    };
    let (text, end) = match text.strip_suffix('.') {
        Some(t) => (t, "."),
        None => (text, ""),
    };
    format!("{text}; {counts}: see below{end}")
}

/// What a check found, for its [`verdict`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Found {
    /// Something beyond its limit, or that the check could not look at.
    Failing,
    /// Everything compared holds.
    Holds,
    /// Nothing was compared with a limit: values only.
    Nothing,
}

impl Found {
    /// `failing` something is beyond its limit or was not looked at,
    /// `compared` something was compared with a limit.
    pub fn of(failing: bool, compared: bool) -> Self {
        match (failing, compared) {
            (true, _) => Self::Failing,
            (_, true) => Self::Holds,
            _ => Self::Nothing,
        }
    }
}

/// The verdict over a check's results in every window: how it is judged, and
/// its line. `found` is what the check found, `text` its words ("✔ …"
/// where every rule is met), `notes` all that stand below it.
///
/// One of them that says something is not checked ([`left_out`]) takes the
/// green away, whatever was found, and the line then says NOT ALL CHECKED;
/// one that is only not on the safe side is counted ([`head_line`]) and
/// leaves the colour (2026-12-29: decided here, before by each window, and
/// by some not at all). It holds only where something was compared with a
/// limit, as in the reports ([`Judgement`]).
pub fn verdict<S: AsRef<str>>(found: Found, text: &str, notes: &[S]) -> (Judgement, String) {
    let (failing, compared) = (found == Found::Failing, found == Found::Holds);
    let judged = Judgement::of(failing, compared, notes);
    let line = head_line(text, notes);
    let see = match left_out(notes) {
        0 if judged == Judgement::ValuesOnly => {
            return (judged, line.trim_start_matches("✔ ").to_owned());
        }
        0 => return (judged, line),
        1 => "see the note".to_owned(),
        n => format!("see the {n} notes"),
    };
    let line = match line.strip_prefix("✔ ") {
        Some(met) => format!("NOT ALL CHECKED: {see}. Of what was checked: {met}"),
        // (In its own words already.)
        None if ohl_document::is_open(text) => line,
        None => format!("{line}. NOT ALL CHECKED: {see}"),
    };
    (judged, line)
}

/// Whether `note` is a rule's [`Why::NoCase`].
pub fn is_no_case(note: &str) -> bool {
    note.starts_with(NOT) && note.contains(NO_CASE)
}

/// `weather case "A" is`, `weather cases "A", "B" are`.
fn cases_are(cases: &[String]) -> String {
    let names: Vec<String> = cases.iter().map(|c| format!("\"{c}\"")).collect();
    match names.as_slice() {
        [one] => format!("weather case {one} is"),
        _ => format!("weather cases {} are", names.join(", ")),
    }
}

/// A distance needed: "12.7 m", never less than it is.
fn up(d: f64) -> String {
    format!("{:.1} m", (d * 10.0 - 1e-6).ceil() / 10.0)
}

/// A distance there is: "3.2 m", never more than it is.
fn down(d: f64) -> String {
    format!("{:.1} m", (d * 10.0 + 1e-6).floor() / 10.0)
}

/// "1 span", "12 spans".
fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

/// One row of the list: a span a rule did not check, or a rule not checked
/// at all.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Row<'a> {
    /// The entry it belongs to.
    pub entry: &'a Entry,
    /// The span (none: the whole rule).
    pub span: Option<&'a SpanWithout>,
}

impl Row<'_> {
    /// Why, short: for a table's column.
    pub fn why(&self) -> String {
        match (&self.entry.why, self.span) {
            (
                _,
                Some(SpanWithout {
                    beside: Some(b), ..
                }),
            ) => format!(
                "{} {} beside it, {} needed",
                match self.entry.why {
                    Why::ScanEnds => "no points from",
                    _ => "ground ends",
                },
                down(b.there),
                up(b.needed)
            ),
            (Why::GroundNotHad(why), _) => format!("the ground near it could not be made: {why}"),
            (_, Some(s)) => format!("no ground under {} of it", s.percent()),
            (Why::GroundMissing, None) => "no ground under it".into(),
            (Why::GroundEnds, None) => "ground ends beside it".into(),
            (Why::ScanEnds, None) => "no points beside it".into(),
            (Why::NoGround, _) => "no ground given".into(),
            (Why::NoSurface(n), _) => format!("no surface \"{n}\""),
            (Why::NoCase(_), _) => "none of its weather cases run".into(),
            (Why::NotInProject(c), _) => format!("{} not in the project", cases_are(c)),
            (Why::NoCasePair(a, b), _) => format!("case pair [{a}, {b}] not run"),
            (Why::NoPoints, _) => "no LiDAR points given".into(),
            (Why::NoClass, _) => "none of its classes in the scheme".into(),
            (Why::NoOtherLine, _) => "no wire of another line".into(),
            (Why::Other(t), _) => t.clone(),
        }
    }
}

/// What a check did not check: per rule and reason, in the order found.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NotChecked {
    entries: Vec<Entry>,
}

impl NotChecked {
    /// Whether a rule of the weather case checked was left out or a span
    /// had no ground: more checked could have found a smaller clearance in
    /// that very case (a rule of other cases alone could not).
    pub fn can_lower(&self) -> bool {
        self.entries.iter().any(|e| {
            !matches!(
                e.why,
                Why::NoCase(_) | Why::NotInProject(_) | Why::NoCasePair(..)
            )
        })
    }

    /// Whether everything was checked.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The entries, one per rule and reason.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Rule `rule` not checked at all (or in the part said by `why`); said
    /// once.
    pub fn rule(&mut self, rule: &str, why: Why) {
        self.spans(rule, why, Vec::new());
    }

    /// Something not checked, in words; said once.
    pub fn other(&mut self, text: impl Into<String>) {
        self.rule("", Why::Other(text.into()));
    }

    /// The spans rule `rule` did not check for `why`; a span found before
    /// (in another weather case) once, with the most of it.
    fn spans(&mut self, rule: &str, why: Why, spans: Vec<SpanWithout>) {
        let k = match self
            .entries
            .iter()
            .position(|e| e.rule == rule && e.why == why)
        {
            Some(k) => k,
            None => {
                self.entries.push(Entry {
                    rule: rule.to_owned(),
                    why,
                    spans: Vec::new(),
                });
                self.entries.len() - 1
            }
        };
        let known = &mut self.entries[k].spans;
        let mut at: HashMap<(String, usize), usize> = known
            .iter()
            .enumerate()
            .map(|(k, s)| ((s.section.clone(), s.span), k))
            .collect();
        for s in spans {
            match at.get(&(s.section.clone(), s.span)) {
                Some(&k) => {
                    if s.worse(&known[k]) {
                        known[k] = s;
                    }
                }
                None => {
                    at.insert((s.section.clone(), s.span), known.len());
                    known.push(s);
                }
            }
        }
    }

    /// The spans of rule `rule` with no ground under a part of them
    /// (none: nothing said).
    pub fn ground_missing(&mut self, rule: &str, spans: &[SpanWithout]) {
        if !spans.is_empty() {
            self.spans(rule, Why::GroundMissing, spans.to_vec());
        }
    }

    /// The spans beside which the ground ends nearer than rule `rule` needs
    /// it (none: nothing said).
    pub fn ground_ends(&mut self, rule: &str, spans: &[SpanWithout]) {
        if !spans.is_empty() {
            self.spans(rule, Why::GroundEnds, spans.to_vec());
        }
    }

    /// The spans near which not all the ground could be had for rule `rule`,
    /// for the reason `why` (none: nothing said).
    pub fn ground_not_had(&mut self, rule: &str, why: &str, spans: &[SpanWithout]) {
        if !spans.is_empty() {
            self.spans(rule, Why::GroundNotHad(why.to_owned()), spans.to_vec());
        }
    }

    /// The spans beside which the points end nearer than rule `rule` looks
    /// (none: nothing said).
    pub fn scan_ends(&mut self, rule: &str, spans: &[SpanWithout]) {
        if !spans.is_empty() {
            self.spans(rule, Why::ScanEnds, spans.to_vec());
        }
    }

    /// What another part of the check (another weather case, another
    /// calculation) did not check, added.
    pub fn merge(&mut self, other: Self) {
        for e in other.entries {
            self.spans(&e.rule, e.why, e.spans);
        }
    }

    /// The rows of the list: the rules not checked at all first, then the
    /// spans, those without ground under the most of them first.
    pub fn rows(&self) -> Vec<Row<'_>> {
        let mut rows: Vec<Row<'_>> = Vec::new();
        for entry in &self.entries {
            if entry.spans.is_empty() {
                rows.push(Row { entry, span: None });
            }
            rows.extend(entry.spans.iter().map(|s| Row {
                entry,
                span: Some(s),
            }));
        }
        let share = |r: &Row<'_>| r.span.map_or(f64::INFINITY, |s| s.share);
        rows.sort_by(|a, b| share(b).total_cmp(&share(a)));
        rows
    }

    /// One note per rule and reason.
    pub fn notes(&self) -> Vec<String> {
        self.entries.iter().map(Entry::note).collect()
    }

    /// The count for a summary: "3 spans and 1 rule not checked" (none:
    /// nothing left out).
    pub fn summary(&self) -> Option<String> {
        if self.is_empty() {
            return None;
        }
        // A span once, however many rules did not check it.
        let spans: std::collections::BTreeSet<(&str, usize)> = self
            .entries
            .iter()
            .flat_map(|e| &e.spans)
            .map(|s| (s.section.as_str(), s.span))
            .collect();
        let rules: std::collections::BTreeSet<&str> = self
            .entries
            .iter()
            .filter(|e| e.spans.is_empty() && !e.rule.is_empty())
            .map(|e| e.rule.as_str())
            .collect();
        let others = self
            .entries
            .iter()
            .filter(|e| e.spans.is_empty() && e.rule.is_empty())
            .count();
        let mut parts = Vec::new();
        if !spans.is_empty() {
            parts.push(format!("{} not all checked", count(spans.len(), "span")));
        }
        if !rules.is_empty() {
            parts.push(format!("{} not checked", count(rules.len(), "rule")));
        }
        if others > 0 {
            parts.push(format!(
                "{others} more not checked (see the note{})",
                if others == 1 { "" } else { "s" }
            ));
        }
        Some(parts.join(", "))
    }
}

/// The spans of `wires` with no ground of `terrain` under a part of them
/// longer than [`LEAST`], each once (of a span's wires in several weather
/// cases or wind positions the one with the longest such part), in the
/// wires' order. A wire is followed in plan in straight pieces at most
/// 5 cm beside it, the ground along each exactly
/// ([`Terrain::profile`]: every edge crossed).
///
/// Cost: the triangles under each wire once, on every core (measured:
/// docs/development/decisions.md, 2026-12-24); stops with an error when
/// `budget` runs out.
pub fn without_ground(
    wires: &[&Wire],
    terrain: &Terrain,
    budget: &Budget,
) -> Result<Vec<SpanWithout>, String> {
    let found =
        crate::positions::parallel(wires.len(), budget, |k| Ok(wire_without(wires[k], terrain)))?;
    let mut list = NotChecked::default();
    list.ground_missing("", &found.into_iter().flatten().collect::<Vec<_>>());
    Ok(list.entries.pop().map_or(Vec::new(), |e| e.spans))
}

/// The spans of `wires` with ground under them that ends nearer beside them
/// than needed: each wire with how far beside its centre line in plan the
/// ground is looked at (m; none: only under it), by its own points, each
/// span once with where it is shortest. The spans of `without` (no ground
/// under a part of them, [`without_ground`]) are left out: said there.
///
/// Cost: the squares of ground near the wires once for the surface
/// ([`Terrain::rim_distance`]), then a look at them per piece of wire;
/// stops with an error when `budget` runs out.
pub fn ground_ends_beside(
    wires: &[(&Wire, Option<f64>)],
    without: &[SpanWithout],
    terrain: &Terrain,
    budget: &Budget,
) -> Result<Vec<SpanWithout>, String> {
    let said: std::collections::HashSet<(&str, usize)> = without
        .iter()
        .map(|s| (s.section.as_str(), s.span))
        .collect();
    let wires: Vec<(&Wire, f64)> = wires
        .iter()
        .filter(|(w, _)| !said.contains(&(w.section.as_str(), w.span)))
        .filter_map(|&(w, needed)| Some((w, needed?)))
        .collect();
    let mut list = NotChecked::default();
    let found = ends_beside(&wires, budget, |a, b, r| terrain.rim_distance(a, b, r))?;
    list.ground_ends("", &found);
    Ok(list.entries.pop().map_or(Vec::new(), |e| e.spans))
}

/// The spans of `wires` beside which the point cloud has a place without
/// points (`gaps`, [`ohl_terrain::scan`]: the scan ends, or water) nearer
/// than looked at: each wire with how far beside its centre line in plan
/// the points are looked at, m; by its own points, each span once with
/// where it is shortest.
///
/// Cost: a look at the gaps near each piece of wire; stops with an error
/// when `budget` runs out.
pub fn scan_ends_beside(
    wires: &[(&Wire, f64)],
    gaps: &Gaps,
    budget: &Budget,
) -> Result<Vec<SpanWithout>, String> {
    if gaps.is_empty() {
        return Ok(Vec::new());
    }
    let mut list = NotChecked::default();
    let found = ends_beside(wires, budget, |a, b, r| gaps.distance(a, b, r))?;
    list.scan_ends("", &found);
    Ok(list.entries.pop().map_or(Vec::new(), |e| e.spans))
}

/// The wires of `wires` with an end of what is looked at nearer beside them
/// than needed (each with that distance, m): `nearest` gives that of a
/// piece of wire within a radius, and where along it.
fn ends_beside(
    wires: &[(&Wire, f64)],
    budget: &Budget,
    nearest: impl Fn([f64; 2], [f64; 2], f64) -> Option<(f64, f64)> + Sync,
) -> Result<Vec<SpanWithout>, String> {
    let found = crate::positions::parallel(wires.len(), budget, |k| {
        Ok(end_beside(wires[k].0, wires[k].1, &nearest))
    })?;
    Ok(found.into_iter().flatten().collect())
}

/// The end of what is looked at nearer beside `wire` than `needed` m, if any
/// ([`ends_beside`]).
pub(crate) fn end_beside(
    wire: &Wire,
    needed: f64,
    nearest: impl Fn([f64; 2], [f64; 2], f64) -> Option<(f64, f64)>,
) -> Option<SpanWithout> {
    let mut best: Option<(f64, P3)> = None;
    for s in wire.points.windows(2) {
        let (a, b) = (s[0], s[1]);
        // (Nearer than the nearest so far.)
        let within = best.map_or(needed, |b| b.0);
        if let Some((d, t)) = nearest([a[0], a[1]], [b[0], b[1]], within)
            && (d < within || (d == 0.0 && best.is_none()))
        {
            best = Some((d, [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)));
        }
    }
    best.map(|(there, at)| SpanWithout {
        section: wire.section.clone(),
        span: wire.span,
        length: 0.0,
        share: 0.0,
        at,
        beside: Some(Beside { needed, there }),
    })
}

/// The part of `wire` with no ground under it (none: at most [`LEAST`]).
pub(crate) fn wire_without(wire: &Wire, terrain: &Terrain) -> Option<SpanWithout> {
    let points = &wire.points;
    let (first, last) = (*points.first()?, *points.last()?);
    // The length in plan up to each point.
    let mut along = Vec::with_capacity(points.len());
    let mut total = 0.0;
    along.push(0.0);
    for s in points.windows(2) {
        total += (s[1][0] - s[0][0]).hypot(s[1][1] - s[0][1]);
        along.push(total);
    }
    let result = |length: f64, share: f64, at: P3| SpanWithout {
        section: wire.section.clone(),
        span: wire.span,
        length,
        share,
        at,
        beside: None,
    };
    if total <= LEAST {
        // Upright (a jumper beside its string): one place.
        let none = terrain.height(first[0], first[1]).is_none()
            && terrain.height(last[0], last[1]).is_none();
        return none.then(|| result(total, 1.0, points[points.len() / 2]));
    }
    // The pieces without ground, from and to along the wire.
    let mut gaps: Vec<(f64, f64)> = Vec::new();
    let mut gap = |from: f64, to: f64| {
        if to <= from {
            return;
        }
        match gaps.last_mut() {
            Some(g) if from - g.1 < 1e-6 => g.1 = to,
            _ => gaps.push((from, to)),
        }
    };
    let path = straight_pieces(points);
    for s in path.windows(2) {
        let (a, b) = (points[s[0]], points[s[1]]);
        let (from, to) = (along[s[0]], along[s[1]]);
        if to <= from {
            continue;
        }
        let mut reached = 0.0;
        for run in terrain.profile([a[0], a[1]], [b[0], b[1]]) {
            let (Some(g0), Some(g1)) = (run.first(), run.last()) else {
                continue;
            };
            gap(from + (to - from) * reached, from + (to - from) * g0.t);
            reached = g1.t.max(reached);
        }
        gap(from + (to - from) * reached, to);
    }
    let length: f64 = gaps.iter().map(|g| g.1 - g.0).sum();
    if length <= LEAST {
        return None;
    }
    let longest = gaps
        .iter()
        .max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0)))?;
    let middle = (longest.0 + longest.1) / 2.0;
    let k = along
        .partition_point(|&d| d < middle)
        .clamp(1, points.len() - 1);
    let (a, b) = (points[k - 1], points[k]);
    let t = match along[k] - along[k - 1] {
        d if d > 0.0 => (middle - along[k - 1]) / d,
        _ => 0.0,
    };
    let at = [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t);
    Some(result(length, (length / total).min(1.0), at))
}

/// The points (their indices) of straight pieces in plan no farther than
/// [`BESIDE`] beside the wire `points`: a wire hanging still is one piece
/// (Douglas–Peucker).
fn straight_pieces(points: &[P3]) -> Vec<usize> {
    let mut keep = vec![0];
    let mut open = vec![(0, points.len() - 1)];
    while let Some((i, j)) = open.pop() {
        let (a, b) = (points[i], points[j]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let length2 = d[0] * d[0] + d[1] * d[1];
        let beside = |p: &P3| {
            let t = if length2 > 0.0 {
                (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / length2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (p[0] - a[0] - d[0] * t).hypot(p[1] - a[1] - d[1] * t)
        };
        let farthest = (i + 1..j)
            .map(|k| (k, beside(&points[k])))
            .max_by(|x, y| x.1.total_cmp(&y.1));
        match farthest {
            Some((k, off)) if off > BESIDE => {
                // The first half last: its points come first.
                open.push((k, j));
                open.push((i, k));
            }
            _ => keep.push(j),
        }
    }
    keep
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wire(section: &str, span: usize, points: Vec<P3>) -> Wire {
        Wire {
            section: section.into(),
            span,
            circuit: "c".into(),
            phase: "L1".into(),
            points,
            ends: vec![],
            potential: None,
            bundle: vec![],
            surface_radius: 0.0,
            polyline_error: 0.0,
            other_shape: false,
            under: None,
        }
    }

    /// Flat ground, 40 m wide, from `x0` to `x1`.
    fn strip(x0: f64, x1: f64) -> Terrain {
        Terrain::from_xyz(
            &[
                [x0, -20.0, 0.0],
                [x1, -20.0, 0.0],
                [x1, 20.0, 0.0],
                [x0, 20.0, 0.0],
            ],
            None,
        )
        .unwrap()
    }

    fn straight(x0: f64, x1: f64) -> Vec<P3> {
        (0..=40)
            .map(|k| [x0 + (x1 - x0) * k as f64 / 40.0, 0.0, 20.0])
            .collect()
    }

    /// Spans over the ground, partly over it and beside it; blown out over
    /// the ground's edge: the lengths without ground by hand.
    #[test]
    fn the_part_of_a_span_without_ground() {
        let ground = strip(-20.0, 640.0);
        // Blown to a side: a triangle in plan 30 m out at mid-span, over
        // the edge at 20 m on 2 × 50 m of its length each side of there.
        let blown: Vec<P3> = (0..=60)
            .map(|k| {
                let x = 5.0 * k as f64;
                [x, 0.2 * (150.0 - (x - 150.0).abs()), 20.0]
            })
            .collect();
        let wires = [
            wire("S", 0, straight(0.0, 300.0)),
            wire("S", 1, straight(300.0, 700.0)),
            wire("S2", 0, straight(2000.0, 2600.0)),
            wire("S", 0, blown),
        ];
        let all: Vec<&Wire> = wires.iter().collect();
        let found = without_ground(&all, &ground, &Budget::new()).unwrap();
        let names: Vec<String> = found.iter().map(SpanWithout::name).collect();
        assert_eq!(names, ["S span 2", "S2 span 1", "S span 1"]);
        assert!((found[0].length - 60.0).abs() < 1e-6, "{found:?}");
        assert!((found[0].share - 0.15).abs() < 1e-9);
        assert!((found[0].at[0] - 670.0).abs() < 1e-6);
        assert_eq!(found[1].percent(), "100 %");
        let expected = 100.0 * 1.0f64.hypot(0.2);
        assert!((found[2].length - expected).abs() < 1e-6, "{found:?}");
        // All over the ground: nothing.
        assert!(
            without_ground(&all[..1], &ground, &Budget::new())
                .unwrap()
                .is_empty()
        );
    }

    /// Ground 20 m wide on each side of the line: enough for 15 m beside
    /// it, not for 25 m; a wire blown out 12 m at mid-span lies 8 m from the
    /// edge there; one over the edge is the other look's. By hand.
    #[test]
    fn the_ground_ends_beside_a_span() {
        let ground = strip(-60.0, 660.0);
        let blown = |out: f64| -> Vec<P3> {
            (0..=60)
                .map(|k| {
                    let x = 5.0 * k as f64;
                    [x, out / 150.0 * (150.0 - (x - 150.0).abs()), 20.0]
                })
                .collect()
        };
        let still = wire("S", 0, straight(0.0, 300.0));
        let (out, over) = (wire("S", 0, blown(12.0)), wire("S", 1, blown(30.0)));
        let look = |wires: &[(&Wire, Option<f64>)]| {
            let all: Vec<&Wire> = wires.iter().map(|w| w.0).collect();
            let without = without_ground(&all, &ground, &Budget::new()).unwrap();
            ground_ends_beside(wires, &without, &ground, &Budget::new()).unwrap()
        };
        assert!(look(&[(&still, Some(15.0)), (&out, None)]).is_empty());
        let found = look(&[(&still, Some(25.0))]);
        let beside = found[0].beside.unwrap();
        assert!((beside.there - 20.0).abs() < 1e-9 && beside.needed == 25.0);
        // In two positions: the shorter; the one over the edge not here.
        let found = look(&[
            (&still, Some(25.0)),
            (&out, Some(25.0)),
            (&over, Some(25.0)),
        ]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!((found[0].beside.unwrap().there - 8.0).abs() < 1e-9);
        assert_eq!(found[0].at, [150.0, 12.0, 20.0]);
        let mut n = NotChecked::default();
        n.ground_ends("Ground", &found);
        assert_eq!(
            n.notes(),
            [
                "NOT CHECKED, NOT ON THE SAFE SIDE: rule \"Ground\": the ground ends nearer to 1 \
                 span than the 25.0 m it has to be looked at: S span 1 (8.0 m beside it); ground \
                 farther out can be nearer to the wire than required: give ground as far as 25.0 m \
                 beside the wires, where they swing too (a survey or terrain surface reaching \
                 farther out; from LiDAR, a surface built without \"near the line only\" or a \
                 larger --corridor)"
            ]
        );
        assert_eq!(
            n.rows()[0].why(),
            "ground ends 8.0 m beside it, 25.0 m needed"
        );
        assert_eq!(n.summary().as_deref(), Some("1 span not all checked"));
    }

    /// How long the looks for the ground take on 10 km of ground of a point
    /// each metre, 130 m wide (2.6 million triangles): 28 spans of 6 wires
    /// in 9 positions; run with `--ignored --nocapture`.
    #[test]
    #[ignore = "a measurement"]
    fn how_long_the_looks_for_the_ground_take() {
        let points: Vec<P3> = (0..=10_000)
            .flat_map(|x| (-65..=65).map(move |y| [f64::from(x), f64::from(y), 0.0]))
            .collect();
        let ground = Terrain::from_xyz(&points, Some(50.0)).unwrap();
        let mut wires = Vec::new();
        for span in 0..28 {
            for of in 0..6 {
                for swing in -4..=4 {
                    let x0 = 100.0 + 350.0 * f64::from(span);
                    let y = 3.0 * f64::from(of) - 7.5;
                    let points = (0..=60)
                        .map(|k| {
                            let t = f64::from(k) / 60.0;
                            let out = 3.0 * f64::from(swing) * 4.0 * t * (1.0 - t);
                            [x0 + 350.0 * t, y + out, 20.0]
                        })
                        .collect();
                    wires.push(wire(&format!("S{of}"), span as usize, points));
                }
            }
        }
        let all: Vec<&Wire> = wires.iter().collect();
        let needed: Vec<_> = all.iter().map(|w| (*w, Some(12.8))).collect();
        for round in ["first", "again"] {
            let t = std::time::Instant::now();
            assert!(
                without_ground(&all, &ground, &Budget::new())
                    .unwrap()
                    .is_empty()
            );
            let under = t.elapsed();
            let t = std::time::Instant::now();
            assert!(
                ground_ends_beside(&needed, &[], &ground, &Budget::new())
                    .unwrap()
                    .is_empty()
            );
            println!("{round}: under {under:.1?}, beside {:.1?}", t.elapsed());
        }
    }

    /// A hole in the surface (triangles left out for their long sides) and
    /// a jumper hanging upright beside the surface.
    #[test]
    fn a_hole_in_the_ground_and_an_upright_jumper() {
        // A grid every 10 m but for a pond at x 100–150.
        let points: Vec<P3> = (0..=30)
            .flat_map(|i| (-3..=3).map(move |j| [10.0 * i as f64, 10.0 * j as f64, 0.0]))
            .filter(|p| p[0] <= 100.0 || p[0] >= 150.0)
            .collect();
        let ground = Terrain::from_xyz(&points, Some(15.0)).unwrap();
        let wires = [
            wire("S", 0, straight(0.0, 300.0)),
            wire(
                "jumper:J1",
                0,
                vec![[400.0, 0.0, 20.0], [400.0, 0.0, 18.0], [400.0, 0.0, 16.0]],
            ),
        ];
        let all: Vec<&Wire> = wires.iter().collect();
        let found = without_ground(&all, &ground, &Budget::new()).unwrap();
        assert_eq!(found.len(), 2);
        assert!((found[0].length - 50.0).abs() < 1e-6, "{found:?}");
        assert!((found[0].at[0] - 125.0).abs() < 1e-6);
        assert_eq!(found[1].name(), "jumper J1");
    }

    /// One note per rule, its first spans named; a span found in two cases
    /// once; the summary counts it once for two rules.
    #[test]
    fn the_notes_and_the_summary() {
        let span = |k: usize, length: f64| SpanWithout {
            section: "S".into(),
            span: k,
            length,
            share: length / 100.0,
            at: [0.0; 3],
            beside: None,
        };
        let mut n = NotChecked::default();
        assert_eq!(n.summary(), None);
        n.ground_missing("Ground", &(0..5).map(|k| span(k, 10.0)).collect::<Vec<_>>());
        n.ground_missing("Ground", &[span(4, 100.0), span(3, 5.0)]);
        n.ground_missing("Road", &[span(4, 100.0)]);
        n.rule("Max sag", Why::NoCase(vec!["80 C*".into()]));
        n.rule("Max sag", Why::NoCase(vec!["80 C*".into()]));
        assert_eq!(
            n.notes(),
            [
                "NOT CHECKED, NOT ON THE SAFE SIDE: rule \"Ground\": no ground under 5 spans: \
                 S span 5 (100 % of it), S span 1 (10 % of it), S span 2 (10 % of it), and 2 \
                 more; the wire can be nearer to the ground there than required: give the \
                 terrain there",
                "NOT CHECKED, NOT ON THE SAFE SIDE: rule \"Road\": no ground under 1 span: \
                 S span 5 (100 % of it); the wire can be nearer to the ground there than \
                 required: give the terrain there",
                "NOT CHECKED, NOT ON THE SAFE SIDE: rule \"Max sag\": none of its weather \
                 cases (80 C*) was run; what it requires can be broken in them: run a weather \
                 case it names, or correct the names in the rule",
            ]
        );
        assert_eq!(
            n.summary().as_deref(),
            Some("5 spans not all checked, 1 rule not checked")
        );
        let rows = n.rows();
        assert_eq!(rows.len(), 7);
        assert_eq!(rows[0].why(), "none of its weather cases run");
        assert_eq!(rows[1].span.unwrap().length, 100.0);
    }

    /// A note is found wherever its words stand; the head line counts what was
    /// not checked and what is not on the safe side as the headings do.
    #[test]
    fn a_head_line_counts_the_notes_as_their_headings_do() {
        let notes = [
            "S1: a part left out, NOT ON THE SAFE SIDE".to_owned(),
            "S2: NOT CHECKED".into(),
            format!("{MARK}: S3"),
            "A definition.".into(),
        ];
        let warnings: Vec<bool> = notes.iter().map(|n| is_warning(n)).collect();
        assert_eq!(warnings, [true, true, true, false]);
        assert_eq!(left_out(&notes), 2);
        assert_eq!(head_line("All met", &notes[3..]), "All met");
        assert_eq!(
            head_line("All met", &notes[..1]),
            "All met; 1 not on the safe side: see below"
        );
        assert_eq!(
            head_line("All met.", &notes),
            "All met; 2 not checked, 1 not on the safe side: see below."
        );
    }

    #[test]
    fn a_note_not_checked_takes_the_green_away_one_not_safe_does_not() {
        let unsafe_only = ["NOT ON THE SAFE SIDE: no creep"];
        let open = ["S1: NOT CHECKED: no points", unsafe_only[0]];
        assert_eq!(
            verdict(Found::Holds, "✔ All met", &unsafe_only),
            (
                Judgement::Holds,
                "✔ All met; 1 not on the safe side: see below".into()
            )
        );
        assert_eq!(
            verdict(Found::Holds, "✔ All met", &open),
            (
                Judgement::NotAllChecked,
                "NOT ALL CHECKED: see the note. Of what was checked: All met; 1 not checked, 1 \
                 not on the safe side: see below"
                    .into()
            )
        );
        // Nothing compared with a limit: values only, no pass.
        assert_eq!(
            verdict(Found::Nothing, "✔ 0 pairs", &unsafe_only),
            (
                Judgement::ValuesOnly,
                "0 pairs; 1 not on the safe side: see below".into()
            )
        );
        assert_eq!(
            verdict(Found::Nothing, "0 pairs", &open).0,
            Judgement::NotAllChecked
        );
        // Said once.
        let own = "NOT ALL CHECKED — none among what was checked";
        assert_eq!(verdict(Found::Failing, own, &open).1, head_line(own, &open));
        assert!(
            verdict(Found::Failing, "✖ 2 below", &open)
                .1
                .ends_with("NOT ALL CHECKED: see the note")
        );
    }
}
