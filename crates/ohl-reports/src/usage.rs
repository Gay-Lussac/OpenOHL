// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The usage report (roadmap O34): how much of what is allowed the wires,
//! the strings and the structures use, in one document, the governing row
//! of each — from the last run of each check, never computed anew: a check
//! not run, or run before something changed, is said **first**, as NOT
//! CHECKED, and so is every wire, string and structure without a result.

use std::collections::{BTreeMap, BTreeSet};

use ohl_clearance::calculation::label;
use ohl_clearance::strings::{Measure, StringReport, StringRow, StringRule};
use ohl_clearance::tension::{TensionReport, TensionRow, TensionRule};
use ohl_document::{Column, Document, Flag, Judgement, Table, limit};
use ohl_line::Line;
use ohl_loads::capacity::{self, CaseUsage, UsageStatus};
use ohl_structures_fe::check::usage_order;

use crate::Report;
use crate::warns;

/// The last run of a check.
pub enum Last<T> {
    /// Not run.
    None,
    /// It did not finish: why.
    Failed(String),
    /// Its result.
    Run {
        /// The result.
        result: T,
        /// What changed since (none: nothing).
        stale: Option<String>,
    },
}

/// The structures' check.
pub struct Structures<'a> {
    /// Per load case, every structure.
    pub usage: &'a [CaseUsage],
    /// The load cases not computed, with why and the structures that were
    /// to be computed in each.
    pub failed: &'a [(String, String, Vec<String>)],
    /// What the run says.
    pub notes: &'a [String],
}

/// What the report is made from.
pub struct Inputs<'a> {
    /// The line.
    pub line: &'a Line,
    /// The wire tension check.
    pub wires: Last<(&'a TensionReport, &'a [TensionRule])>,
    /// The string check.
    pub strings: Last<(&'a StringReport, &'a [StringRule])>,
    /// The structures' check.
    pub structures: Last<Structures<'a>>,
    /// Where the three come from (`Checks › Wire tensions`…).
    pub sources: [&'a str; 3],
    /// The checks were run for this report (the command line), not taken
    /// from their last run.
    pub run_here: bool,
}

/// How a row stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Standing {
    /// Beyond what is allowed.
    Over,
    /// No result, or an incomplete one.
    NotChecked,
    /// Within it, but not all of it checked, or approximate.
    NotAll,
    /// Within it.
    Pass,
}

/// The governing row of a wire, a string or a structure.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// `wire`, `string`, `structure`.
    pub kind: &'static str,
    /// Which one.
    pub id: String,
    /// Its wire type, its string's use, its structure type.
    pub of: String,
    /// How it stands.
    pub standing: Standing,
    /// In words (`over`, `not all checked`…).
    pub status: String,
    /// The share used (1 = 100 %; none: not checked).
    pub usage: Option<f64>,
    /// What governs, in words.
    pub governs: String,
    /// The case.
    pub case: String,
    /// The rule (the structures: none).
    pub rule: String,
    /// What else is to be said of it.
    pub note: String,
    /// Over, and not all of it checked besides: its usage can be higher.
    pub more: bool,
}

/// The usage.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Usage {
    /// What is not checked, said first.
    pub not_checked: Vec<String>,
    /// The governing rows: wires, strings, structures, each worst first.
    pub rows: Vec<Row>,
    /// What the checks say is not on the safe side.
    pub not_safe: Vec<String>,
    /// What else they say.
    pub notes: Vec<String>,
}

const NAMES: [&str; 3] = ["wires", "strings", "structures"];

/// Names of a list: at most eight, then how many more.
fn named(of: &[String]) -> String {
    const MOST: usize = 8;
    let mut out = of.iter().take(MOST).cloned().collect::<Vec<_>>().join(", ");
    if of.len() > MOST {
        out.push_str(&format!(" and {} more", of.len() - MOST));
    }
    out
}

/// The result of a check, or what to say of having none; an older one said
/// too.
fn taken<'a, T>(last: &'a Last<T>, k: usize, source: &str, out: &mut Usage) -> Option<&'a T> {
    let what = NAMES[k];
    match last {
        Last::None => {
            out.not_checked.push(format!(
                "NOT CHECKED — the {what}: the check was not run. Left out: every one of them. \
                 Safe: run {source} and make the report again."
            ));
            None
        }
        Last::Failed(e) => {
            out.not_checked.push(format!(
                "NOT CHECKED — the {what}: the last run of {source} did not finish: {e}. Left \
                 out: every one of them. Safe: correct it, run the check and make the report \
                 again."
            ));
            None
        }
        Last::Run { result, stale } => {
            if let Some(changed) = stale {
                out.not_checked.push(format!(
                    "NOT CHECKED — the {what} as they are now: the last run of {source} is out of \
                     date, {changed} changed since. The rows are those of the line as it was; it \
                     can use more now. Safe: run the check again and make the report again."
                ));
            }
            Some(result)
        }
    }
}

/// The governing rows of `inp`.
///
/// Expected cost: linear in the checks' rows; nothing is solved.
pub fn usage(inp: &Inputs<'_>) -> Usage {
    ohl_line::lookups::indexed(inp.line, None, || usage_in(inp))
}

fn usage_in(inp: &Inputs<'_>) -> Usage {
    let mut out = Usage::default();
    if let Some((report, rules)) = taken(&inp.wires, 0, inp.sources[0], &mut out) {
        wires(inp.line, report, rules, &mut out);
        say(&report.notes, "Wires", &mut out);
    }
    if let Some((report, rules)) = taken(&inp.strings, 1, inp.sources[1], &mut out) {
        strings(inp.line, report, rules, &mut out);
        if let Some(w) = report.strength_warning(rules) {
            say(std::slice::from_ref(&w), "Strings", &mut out);
        }
        say(&report.notes, "Strings", &mut out);
    }
    if let Some(s) = taken(&inp.structures, 2, inp.sources[2], &mut out) {
        structures(inp.line, s, &mut out);
        say(s.notes, "Structures", &mut out);
        out.not_safe.extend(of_structures(s.usage));
    }
    out
}

/// What the structures' own checks say is not on the safe side or not
/// checked, over every load case, each once with the structures it is said
/// of: a row says only what its structure's worst case does.
fn of_structures(usage: &[capacity::CaseUsage]) -> Vec<String> {
    const MOST: usize = 20;
    let mut of: Vec<(&str, BTreeSet<&str>)> = Vec::new();
    let mut at: std::collections::HashMap<&str, usize> = Default::default();
    for u in usage.iter().flat_map(|c| &c.structures) {
        for n in u.notes.iter().filter(|n| warns(n)) {
            let k = *at.entry(n).or_insert_with(|| {
                of.push((n, BTreeSet::new()));
                of.len() - 1
            });
            of[k].1.insert(&u.structure);
        }
    }
    let more = of.len().saturating_sub(MOST);
    let mut out: Vec<String> = (of.into_iter().take(MOST))
        .map(|(n, ids)| {
            let ids: Vec<String> = ids.into_iter().map(str::to_owned).collect();
            format!("Structures: {n} ({})", named(&ids))
        })
        .collect();
    if more > 0 {
        out.push(format!(
            "Structures: NOT ON THE SAFE SIDE or NOT CHECKED — {more} more such notes of their \
             checks. Safe: read them at each structure (Checks › Structure loads)."
        ));
    }
    out
}

/// A check's notes, each named after it.
fn say(notes: &[String], what: &str, out: &mut Usage) {
    for n in notes {
        let to = if warns(n) {
            &mut out.not_safe
        } else {
            &mut out.notes
        };
        to.push(format!("{what}: {n}"));
    }
}

/// Worst first: what is over, then what is not checked, then by the share
/// used.
fn worst_first(rows: &mut [Row]) {
    rows.sort_by(|a, b| {
        let share = |r: &Row| r.usage.unwrap_or(0.0);
        a.standing
            .cmp(&b.standing)
            .then_with(|| usage_order(share(b), share(a)))
            .then_with(|| a.id.cmp(&b.id))
    });
}

/// The rows of what has no result, and the words said first.
fn without(
    ids: Vec<(String, String)>,
    kind: &'static str,
    why: &str,
    rows: &mut Vec<Row>,
    out: &mut Usage,
) {
    if ids.is_empty() {
        return;
    }
    let names: Vec<String> = ids.iter().map(|i| i.0.clone()).collect();
    out.not_checked.push(format!(
        "NOT CHECKED — {} {kind}(s) without a result: {}. {why}",
        ids.len(),
        named(&names)
    ));
    rows.extend(ids.into_iter().map(|(id, of)| Row {
        kind,
        id,
        of,
        standing: Standing::NotChecked,
        status: "not checked".into(),
        usage: None,
        governs: String::new(),
        case: String::new(),
        rule: String::new(),
        note: String::new(),
        more: false,
    }));
}

fn wires(line: &Line, report: &TensionReport, rules: &[TensionRule], out: &mut Usage) {
    let mut by: BTreeMap<&str, (&TensionRow, usize)> = BTreeMap::new();
    for r in &report.rows {
        let e = by.entry(&r.section).or_insert((r, 0));
        e.1 += usize::from(!r.passes());
        // (Above first, then the larger share.)
        let worse = (!r.passes(), e.0.passes());
        if worse == (true, true)
            || (r.passes() == e.0.passes() && usage_order(r.usage, e.0.usage).is_gt())
        {
            e.0 = r;
        }
    }
    let mut rows: Vec<Row> = by
        .iter()
        .map(|(id, (r, over))| {
            let [from, to] = line.span_structures(id, r.span);
            Row {
                kind: "wire",
                id: section_words(line, id),
                of: r.wire_type.clone(),
                standing: if r.passes() {
                    Standing::Pass
                } else {
                    Standing::Over
                },
                status: if r.passes() { "pass" } else { "over" }.into(),
                usage: Some(r.usage),
                governs: {
                    let [n, most] = limit::pair(r.tension / 1000.0, r.allowed / 1000.0, 2);
                    format!(
                        "tension {n} kN of {most} kN, span {} ({from} – {to}){}",
                        r.span + 1,
                        r.under_words()
                    )
                },
                case: label(&r.case, r.calculation),
                rule: rules.get(r.rule).map_or(String::new(), |r| r.name.clone()),
                note: match over {
                    0 | 1 => String::new(),
                    n => format!("{n} rows above what is allowed"),
                },
                more: false,
            }
        })
        .collect();
    let none: Vec<(String, String)> = line
        .sections
        .iter()
        .filter(|s| !by.contains_key(s.id.as_str()))
        .map(|s| (section_words(line, &s.id), s.cable.clone()))
        .collect();
    without(
        none,
        "wire",
        "No rule takes it, its wire type gives no strength, it did not solve, or the check was \
         run on a part of the line. Safe: a rule for every wire, run on the whole line.",
        &mut rows,
        out,
    );
    worst_first(&mut rows);
    out.rows.extend(rows);
}

/// `S3 (Circuit 1 L2)`.
fn section_words(line: &Line, id: &str) -> String {
    let Some(s) = line.section_by_id(id) else {
        return id.to_owned();
    };
    let of = format!("{} {}", s.circuit_name, s.phase_label);
    match of.trim() {
        "" => id.to_owned(),
        of => format!("{id} ({of})"),
    }
}

/// A string's row in words.
fn string_words(r: &StringRow) -> String {
    let words = match r.measure {
        Measure::Uplift => format!("{}: {:.2} kN", r.uplift_words(), r.value / 1000.0),
        m if m.is_force() => {
            let [n, most] = limit::pair(r.value / 1000.0, r.limit / 1000.0, 2);
            format!("{} {n} kN of {most} kN", m.describe())
        }
        m => {
            let [angle, most] = limit::pair(r.value, r.limit, 1);
            format!("{} {angle}° of {most}°", m.describe())
        }
    };
    words + &r.under_words()
}

fn strings(line: &Line, report: &StringReport, rules: &[StringRule], out: &mut Usage) {
    let mut by: BTreeMap<(&str, &str), (&StringRow, usize)> = BTreeMap::new();
    for r in &report.rows {
        let e = by.entry((&r.structure, &r.string)).or_insert((r, 0));
        e.1 += usize::from(!r.pass);
        if (!r.pass && e.0.pass) || (r.pass == e.0.pass && usage_order(r.usage, e.0.usage).is_gt())
        {
            e.0 = r;
        }
    }
    // The strings a rule asks to check the load of, that give no maximum
    // load: what was checked of them (their swing, their uplift) is no pass.
    let of = |r: &'_ StringRow| (r.structure.clone(), r.string.clone());
    let with_load: BTreeSet<(String, String)> = report
        .rows
        .iter()
        .filter(|r| r.measure.is_force() && r.measure != Measure::Uplift)
        .map(of)
        .collect();
    let without_load: BTreeSet<(String, String)> = report
        .rows
        .iter()
        .filter(|r| rules.get(r.rule).is_some_and(|x| x.load))
        .map(of)
        .filter(|k| !with_load.contains(k))
        .collect();
    let mut rows: Vec<Row> = by
        .iter()
        .map(|((structure, string), (r, over))| {
            let unloaded = without_load.contains(&((*structure).to_owned(), (*string).to_owned()));
            Row {
                kind: "string",
                id: format!("{structure} {string}"),
                of: if r.strain { "tension" } else { "suspension" }.into(),
                standing: match (r.pass, unloaded) {
                    (false, _) => Standing::Over,
                    (true, true) => Standing::NotAll,
                    (true, false) => Standing::Pass,
                },
                status: match (r.pass, unloaded) {
                    (false, true) => "over, not all checked",
                    (false, false) => "over",
                    (true, true) => "not all checked",
                    (true, false) => "pass",
                }
                .into(),
                // (A string hanging as it should has no share of a limit:
                // the check's own 0 would read as compared.)
                usage: (r.measure != Measure::Uplift || !r.pass).then_some(r.usage),
                governs: string_words(r),
                case: label(&r.case, r.calculation),
                rule: rules.get(r.rule).map_or(String::new(), |r| r.name.clone()),
                note: {
                    let mut note = Vec::new();
                    if *over > 1 {
                        note.push(format!("{over} limits not kept"));
                    }
                    if unloaded {
                        note.push("its load not checked: no maximum load given".to_owned());
                    }
                    note.join("; ")
                },
                more: !r.pass && unloaded,
            }
        })
        .collect();
    let none: Vec<(String, String)> = line
        .structures
        .iter()
        .flat_map(|s| s.strings.iter().map(move |x| (s, x)))
        .filter(|(s, x)| !by.contains_key(&(s.id.as_str(), x.label.as_str())))
        .map(|(s, x)| (format!("{} {}", s.id, x.label), String::new()))
        .collect();
    without(
        none,
        "string",
        "No rule takes it, it gives no limit of its own, no wire of a section hangs on it, or the \
         check was run on a part of the line. Safe: its rated load and swing in the library, a \
         rule for every string, run on the whole line.",
        &mut rows,
        out,
    );
    worst_first(&mut rows);
    out.rows.extend(rows);
}

/// The standing of a structure's status.
fn standing(s: UsageStatus) -> Standing {
    match s {
        UsageStatus::Over => Standing::Over,
        UsageStatus::NotChecked | UsageStatus::Incomplete => Standing::NotChecked,
        UsageStatus::Approximate | UsageStatus::NotSafe => Standing::NotAll,
        UsageStatus::Pass => Standing::Pass,
    }
}

/// What marks the usage of a structure, over every load case it is in: a case
/// marked that uses less, or is no worse than the one over, still says that the
/// usage can be higher (2027-01-01; before, the first of its worst cases alone).
#[derive(Default)]
struct Marked<'a> {
    /// The cases it is in.
    cases: Vec<&'a str>,
    /// Each thing said, with the cases it is said in.
    said: Vec<(String, Vec<&'a str>)>,
    /// A wire not solved.
    incomplete: bool,
    /// A case of its set not in the library.
    unknown: bool,
    /// Something not on the safe side.
    not_safe: bool,
    /// Part of a member's check not done, said at the member alone.
    members: bool,
    /// A check approximate.
    approximate: bool,
}

impl<'a> Marked<'a> {
    fn say(&mut self, text: String, case: &'a str) {
        match self.said.iter_mut().find(|s| s.0 == text) {
            Some(s) => s.1.push(case),
            None if text.is_empty() => {}
            None => self.said.push((text, vec![case])),
        }
    }

    fn add(&mut self, u: &capacity::StructureUsage, case: &'a str) {
        self.cases.push(case);
        self.incomplete |= u.is_incomplete();
        self.unknown |= !u.unknown_cases.is_empty();
        self.approximate |= u.is_approximate();
        self.members |= u.not_safe() > 0;
        self.not_safe |= u.not_safe() > 0 || u.left_out().next().is_some();
        self.say(u.not_checked_text(), case);
        self.say(
            match (u.approximate_text(), u.is_approximate()) {
                (t, true) if t.is_empty() => "approximate".into(),
                (t, _) => t,
            },
            case,
        );
        if u.not_safe() > 0 {
            let n = u.not_safe();
            let text = format!("{n} check(s) not on the safe side (part of them not done)");
            self.say(text, case);
        }
        for n in u.left_out() {
            self.say(n.to_owned(), case);
        }
    }

    /// Whether its usage can be higher than found.
    fn any(&self) -> bool {
        self.incomplete || self.unknown || self.not_safe || self.approximate
    }

    /// What is said, each with its cases where these are not all of them.
    fn words(&self) -> impl Iterator<Item = String> {
        self.said.iter().map(|(text, cases)| {
            if cases.len() == self.cases.len() {
                return text.clone();
            }
            let cases: Vec<String> = cases.iter().map(|c| (*c).to_owned()).collect();
            format!("{text} (in {})", named(&cases))
        })
    }

    /// The marks in words beside `status`, which says one of them.
    fn beside(&self, status: UsageStatus) -> String {
        use UsageStatus::{Approximate, Incomplete, NotChecked, NotSafe};
        [
            (self.incomplete, Incomplete, "incomplete"),
            (self.unknown, NotChecked, "not checked in every case"),
            (self.not_safe, NotSafe, "not all checked"),
            (self.approximate, Approximate, "approximate"),
        ]
        .into_iter()
        .filter(|(is, of, _)| *is && *of != status)
        .map(|(.., words)| format!(", {words}"))
        .collect()
    }
}

fn structures(line: &Line, s: &Structures<'_>, out: &mut Usage) {
    let governing: BTreeMap<&str, (&str, &capacity::StructureUsage)> = capacity::governing(s.usage)
        .into_iter()
        .map(|(case, u)| (u.structure.as_str(), (case, u)))
        .collect();
    let overall = capacity::over_the_cases(s.usage);
    let mut marked: BTreeMap<&str, Marked> = BTreeMap::new();
    for c in s.usage {
        for u in &c.structures {
            let of = marked.entry(&u.structure).or_default();
            of.add(u, &c.case);
        }
    }
    // The load cases not computed, by structure.
    let mut failed: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (case, why, ids) in s.failed {
        out.not_checked.push(format!(
            "NOT CHECKED — the structures in load case {case}, not computed: {why}. Left out: \
             {} structure(s) in it, and it can govern. Safe: correct the case and run the check \
             again.",
            ids.len()
        ));
        for id in ids {
            failed.entry(id).or_default().push(case);
        }
    }
    let mut rows = Vec::new();
    let mut none = Vec::new();
    for x in &line.structures {
        let id = x.id.as_str();
        let of = x.structure_type.clone().unwrap_or_default();
        let Some(o) = overall.get(id) else {
            none.push((id.to_owned(), of));
            continue;
        };
        let gone = failed.get(id);
        let (mut stands, mut status) = (standing(o.status), o.status.as_str().to_owned());
        let of_it = &marked[id];
        status.push_str(&of_it.beside(o.status));
        if gone.is_some() && stands > Standing::NotChecked {
            (stands, status) = (
                Standing::NotChecked,
                "not checked in every case".to_owned() + &of_it.beside(UsageStatus::NotChecked),
            );
        }
        let g = governing.get(id);
        let mut notes: Vec<String> = of_it.words().collect();
        if g.is_none()
            && let Some(u) = s
                .usage
                .iter()
                .filter(|c| o.cases.first().is_some_and(|k| *k == c.case))
                .flat_map(|c| &c.structures)
                .find(|u| u.structure == id)
        {
            notes.extend(u.notes.iter().filter(|n| !capacity::marks(n)).cloned());
        }
        if let Some(c) = gone {
            notes.push(format!("not computed in {}", c.join(", ")));
        }
        let check = g.and_then(|(_, u)| u.governing());
        rows.push(Row {
            kind: "structure",
            id: id.to_owned(),
            of,
            standing: stands,
            status,
            usage: check.map(|c| c.usage),
            governs: check.map_or(String::new(), |c| c.governs.clone()),
            case: g.map_or(String::new(), |(c, _)| (*c).to_owned()),
            rule: String::new(),
            note: notes.join("; "),
            more: stands == Standing::Over && (of_it.any() || gone.is_some()),
        });
    }
    without(
        none,
        "structure",
        "It was in no load case of the run (not chosen in Checks › Structure loads, or its groups \
         take none). Safe: run every structure in its load cases.",
        &mut rows,
        out,
    );
    let of_them = |is: &dyn Fn(&str, &Marked) -> bool| -> Vec<String> {
        (marked.iter().filter(|(id, m)| is(id, m)))
            .filter(|(id, _)| line.structure(id).is_some())
            .map(|(id, _)| (*id).to_owned())
            .collect()
    };
    // (Also of one that is over.)
    let not = of_them(&|id, m| {
        m.incomplete || m.unknown || overall[id].status == UsageStatus::NotChecked
    });
    if !not.is_empty() {
        out.not_checked.push(format!(
            "NOT CHECKED — {} structure(s) not checked, or with incomplete loads: {}. Their rows \
             say why. Safe: a type with a model or allowable spans or loads, and every wire \
             solved.",
            not.len(),
            named(&not)
        ));
    }
    // (What else is left out is said of its structures: [`of_structures`].)
    let parts = of_them(&|_, m| m.members || m.approximate);
    if !parts.is_empty() {
        out.not_safe.push(format!(
            "NOT ON THE SAFE SIDE: the usage of {} structure(s) can be higher than shown: {}. \
             Left out: part of a member's check, or a tension-only member kept although it did \
             not settle (approximate), as their rows say. To make it safe: what the members' \
             notes ask for (Checks › Structure loads).",
            parts.len(),
            named(&parts)
        ));
    }
    worst_first(&mut rows);
    out.rows.extend(rows);
}

/// How the values are defined.
pub fn definitions(inp: &Inputs<'_>) -> Vec<String> {
    vec![
        format!(
            "Each row is the governing one of a wire (a section), a string or a structure in {} \
             of its check: {}. {}",
            if inp.run_here {
                "the run"
            } else {
                "the last run"
            },
            inp.sources.join(", "),
            if inp.run_here {
                "The checks were run for this report."
            } else {
                "Nothing was computed for this report."
            }
        ),
        "Usage: the value over what is allowed, in percent; above 100 % it is over. A limit not \
         kept governs before every one kept; a string the wire lifts or pushes is over, whatever \
         its force."
            .into(),
        "Status of a structure: the worst over all its load cases (over, incomplete, not all \
         checked, approximate, pass), then what else marks it in any of them; its usage is the \
         largest found. With one of these marks it can be higher: incomplete, a wire not solved \
         is not in its loads; not all checked, something is left out; approximate, a tension-only \
         member was kept although it did not settle."
            .into(),
    ]
}

/// What it holds, in one line.
pub fn verdict(u: &Usage) -> String {
    let mut parts = Vec::new();
    for kind in ["wire", "string", "structure"] {
        let of = |s: &[Standing]| {
            u.rows
                .iter()
                .filter(|r| r.kind == kind && s.contains(&r.standing))
                .count()
        };
        let all = u.rows.iter().filter(|r| r.kind == kind).count();
        if all == 0 {
            parts.push(format!("{kind}s not checked"));
            continue;
        }
        let mut words = format!("{} of {all} {kind}s over", of(&[Standing::Over]));
        let more = (u.rows.iter()).filter(|r| r.kind == kind && r.more).count();
        if more > 0 {
            words.push_str(&format!(" ({more} of them not all checked)"));
        }
        let left = of(&[Standing::NotChecked, Standing::NotAll]);
        if left > 0 {
            words.push_str(&format!(", {left} not or not all checked"));
        }
        parts.push(words);
    }
    let mut out = format!("{}.", parts.join("; "));
    if !u.not_checked.is_empty() {
        out.push_str(" NOT ALL CHECKED: see the top of the report.");
    }
    out
}

/// How it is judged: it holds only where every wire, string and structure
/// was checked in full.
pub fn judged(u: &Usage) -> Judgement {
    let some = |f: &dyn Fn(Standing) -> bool| u.rows.iter().any(|r| f(r.standing));
    if some(&|s| s == Standing::Over) {
        Judgement::Over
    } else if !u.not_checked.is_empty() || some(&|s| s != Standing::Pass) {
        Judgement::NotAllChecked
    } else {
        Judgement::of(false, !u.rows.is_empty(), &u.not_safe)
    }
}

/// A usage in percent; not a number: said.
fn percent(u: Option<f64>) -> String {
    match u {
        None => String::new(),
        Some(u) if u.is_finite() => limit::percent(u, 1),
        Some(u) if u.is_nan() => "failed".into(),
        Some(_) => "not allowed".into(),
    }
}

/// The table of the rows of `kind` (none: of every kind, named).
pub fn table(u: &Usage, kind: Option<&str>) -> Table {
    let mut columns = Vec::new();
    if kind.is_none() {
        columns.push(Column::text("What"));
    }
    columns.extend([
        Column::text(match kind {
            Some("wire") => "Section",
            Some("string") => "Structure and string",
            Some("structure") => "Structure",
            _ => "Which",
        }),
        Column::text(match kind {
            Some("wire") => "Wire type",
            Some("string") => "Use",
            _ => "Type",
        }),
        Column::text("Status"),
        Column::num("Usage (%)"),
        Column::text("Governing"),
        Column::text("Case"),
    ]);
    let rule = kind != Some("structure");
    if rule {
        columns.push(Column::text("Rule"));
    }
    columns.push(Column::text("Note"));
    let mut t = Table::new(columns).saying();
    for r in u.rows.iter().filter(|r| kind.is_none_or(|k| k == r.kind)) {
        let mut cells = Vec::new();
        if kind.is_none() {
            cells.push(r.kind.to_owned());
        }
        cells.extend([
            r.id.clone(),
            r.of.clone(),
            r.status.clone(),
            percent(r.usage),
            r.governs.clone(),
            r.case.clone(),
        ]);
        if rule {
            cells.push(r.rule.clone());
        }
        cells.push(r.note.clone());
        t.row_flagged(
            cells,
            Flag::of(r.standing == Standing::Over, r.standing != Standing::Pass),
        );
    }
    t
}

/// The report of `u`, made from `inp`.
pub fn report(inp: &Inputs<'_>, u: &Usage, title: &str, date: &str) -> Report {
    let mut d = Document::new("Usage", title, date);
    let mut not_safe = u.not_checked.clone();
    not_safe.extend(u.not_safe.iter().cloned());
    let words = crate::head_line(&verdict(u), &not_safe);
    crate::head(&mut d, judged(u), words.clone(), &not_safe);
    let mut others = Vec::new();
    for (kind, name) in ["wire", "string", "structure"].into_iter().zip(NAMES) {
        let t = table(u, Some(kind));
        d.h2(match kind {
            "wire" => "Wires",
            "string" => "Strings",
            _ => "Structures",
        });
        if t.rows.is_empty() {
            d.para("Not checked.");
        } else {
            d.table(t.clone());
        }
        others.push((name, t.into()));
    }
    let mut notes = definitions(inp);
    notes.extend(u.notes.iter().cloned());
    d.h2("What it holds");
    d.list(notes.clone());
    Report {
        document: d,
        table: table(u, None),
        others,
        layers: None,
        verdict: words,
        not_safe,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{example, root};
    use ohl_line::solve::SectionShape;

    /// Not run, stopped by an error, out of date: said first in the page,
    /// before any row.
    #[test]
    fn what_was_not_run_is_said_first() {
        let (line, ..) = example();
        let inp = Inputs {
            line: &line,
            wires: Last::None,
            strings: Last::Failed("no weather case".into()),
            structures: Last::Run {
                result: Structures {
                    usage: &[],
                    failed: &[("ice".into(), "no weather case \"ice\"".into(), Vec::new())],
                    notes: &[],
                },
                stale: Some("the line".into()),
            },
            sources: [
                "Checks › Wire tensions",
                "Checks › Strings",
                "Checks › Structure loads",
            ],
            run_here: false,
        };
        let u = usage(&inp);
        let said = u.not_checked.join("\n");
        for words in [
            "the wires: the check was not run",
            "did not finish: no weather case",
            "out of date, the line changed",
            "load case ice, not computed",
            "structure(s) without a result: T1",
        ] {
            assert!(said.contains(words), "{words}: {said}");
        }
        assert!(u.not_checked.iter().all(|n| n.starts_with("NOT CHECKED")));
        let r = report(&inp, &u, "Example", "2026-12-25");
        let html = r.document.html();
        assert!(html.find("class=\"notsafe\">NOT CHECKED").unwrap() < html.find("<table").unwrap());
        assert_eq!(r.document.judgement(), Judgement::NotAllChecked);
        assert!(r.verdict.contains("wires not checked"));
        assert!(r.verdict.contains("NOT ALL CHECKED"));
        assert_eq!(r.table.rows.len(), line.structures.len());
    }

    /// The governing rows are the checks' own largest: every section with
    /// a tension row once, with the largest usage of its rows; each string
    /// the same; nothing out of date, nothing said of the checks run.
    #[test]
    fn the_governing_rows_are_the_checks_own() {
        let (line, library, cases) = example();
        let set = ohl_clearance::RuleSet::load(
            &root().join("examples/synthetic-line/tension-rules.ohlr"),
        )
        .unwrap();
        let solved: Vec<(String, Vec<SectionShape>)> = cases
            .iter()
            .map(|c| {
                let s = ohl_line::solve::solve_line(&line, &library, c);
                (c.name.clone(), s.into_iter().map(Result::unwrap).collect())
            })
            .collect();
        let shapes: Vec<_> = solved
            .iter()
            .map(|(n, s)| (n.as_str(), None, s.as_slice()))
            .collect();
        let tension = ohl_clearance::tension::check(
            &line,
            &library,
            &shapes,
            &set.tension_rules,
            &Default::default(),
        );
        let string_rules = [StringRule {
            max_swing_deg: Some(20.0),
            ..StringRule::blank("swing")
        }];
        let strings =
            ohl_clearance::strings::check(&line, &shapes, &[], &string_rules, &Default::default());
        assert!(!tension.rows.is_empty() && !strings.rows.is_empty());
        let inp = Inputs {
            line: &line,
            wires: Last::Run {
                result: (&tension, &set.tension_rules),
                stale: None,
            },
            strings: Last::Run {
                result: (&strings, &string_rules),
                stale: None,
            },
            structures: Last::None,
            sources: ["ohl tensions", "ohl strings", "ohl line"],
            run_here: false,
        };
        let u = usage(&inp);
        assert!(!u.not_checked.iter().any(|n| n.contains("out of date")));
        let of = |kind: &str| -> Vec<&Row> { u.rows.iter().filter(|r| r.kind == kind).collect() };
        for s in &line.sections {
            let most = tension
                .rows
                .iter()
                .filter(|r| r.section == s.id)
                .map(|r| r.usage)
                .fold(None, |a: Option<f64>, b| Some(a.map_or(b, |a| a.max(b))));
            let words = section_words(&line, &s.id);
            let rows: Vec<_> = of("wire").into_iter().filter(|r| r.id == words).collect();
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].usage, most);
        }
        // Failures first (a string lifted has usage 1), then the largest.
        for r in of("string").iter().filter(|r| !r.governs.is_empty()) {
            let rows = || {
                strings
                    .rows
                    .iter()
                    .filter(|x| format!("{} {}", x.structure, x.string) == r.id)
            };
            let fails = rows().any(|x| !x.pass);
            assert_eq!(fails, r.standing == Standing::Over);
            let most = rows()
                .filter(|x| x.pass != fails)
                .map(|x| x.usage)
                .fold(0.0, f64::max);
            // (Only hanging as it should, with no limit compared: empty,
            // not 0 %.)
            assert_eq!(r.usage, (fails || most > 0.0).then_some(most));
            // The example's strings give no maximum load, which the rule
            // asks for: none of them is a pass.
            if !fails {
                assert_eq!(r.standing, Standing::NotAll);
                assert!(r.note.contains("no maximum load"));
            }
        }
        // A swing just over its limit says so in words, one at it does not.
        let mut swing = strings.rows[0].clone();
        swing.measure = Measure::Swing;
        for (value, want) in [(20.0004, "20.0004° of 20.0000°"), (20.0, "20.0° of 20.0°")] {
            (swing.value, swing.limit) = (value, 20.0);
            assert!(string_words(&swing).contains(want));
        }
        let made = report(&inp, &u, "Example", "2026-12-25");
        assert_eq!(made.table.rows.len(), u.rows.len());
        assert_eq!(made.others[2].1.len(), 0);
    }

    /// A structure over in one case and not computed in another stays over;
    /// one within its capacity but not computed in a case is not checked.
    #[test]
    fn the_structures_take_the_worst_of_their_cases() {
        let (line, library, cases) = example();
        let mut line = line;
        line.structure_groups.clear();
        let load: Vec<ohl_loads::LoadCase> = cases
            .iter()
            .map(|c| ohl_loads::LoadCase::from_weather(&c.name))
            .collect();
        let loads = ohl_loads::structure_loads(
            &line,
            &library,
            &cases,
            &load,
            &ohl_loads::default_budget(),
        )
        .unwrap();
        let mut found = capacity::usage(
            &line,
            &ohl_structures::StructureLibrary::default(),
            &library,
            &cases,
            &loads,
        );
        let give = |c: &mut CaseUsage, id: &str, usage: f64| {
            let u = c.structures.iter_mut().find(|s| s.structure == id).unwrap();
            (u.notes, u.noted) = (Vec::new(), 0);
            u.spans = Some(capacity::Check {
                method: capacity::Method::Spans,
                usage,
                governs: format!("wind span {usage}"),
                incomplete: false,
                approximate: false,
                not_safe: 0,
            });
        };
        for c in &mut found {
            give(c, "T1", 0.5);
            give(c, "T2", 0.5);
            give(c, "T3", 0.5);
        }
        give(&mut found[1], "T1", 1.0004);
        give(&mut found[2], "T2", 0.8);
        let failed = [(
            "broken".to_owned(),
            "no span".to_owned(),
            vec!["T1".into(), "T2".into()],
        )];
        let inp = Inputs {
            line: &line,
            wires: Last::None,
            strings: Last::None,
            structures: Last::Run {
                result: Structures {
                    usage: &found,
                    failed: &failed,
                    notes: &[],
                },
                stale: None,
            },
            sources: ["a", "b", "c"],
            run_here: false,
        };
        let u = usage(&inp);
        let row = |id: &str| u.rows.iter().find(|r| r.id == id).unwrap();
        assert_eq!(row("T1").standing, Standing::Over);
        assert_eq!(
            (row("T1").usage, &row("T1").case),
            (Some(1.0004), &found[1].case)
        );
        // (Over: it never reads 100.0.)
        let t = table(&u, Some("structure"));
        assert_eq!(t.rows[0].0[3], "100.04");
        assert_eq!(row("T2").standing, Standing::NotChecked);
        assert_eq!(row("T2").usage, Some(0.8));
        assert!(row("T2").note.contains("not computed in broken"));
        assert_eq!(row("T3").standing, Standing::Pass);
        assert_eq!((&*row("T3").status, &*row("T3").note), ("pass", ""));
        // No type, no capacity.
        assert_eq!(row("T4").standing, Standing::NotChecked);
        assert_eq!(u.rows[0].id, "T1");
    }

    /// What marks a usage in a case that uses less is said too, also of a
    /// structure that is over: beside its status, with the cases, and in red
    /// on top.
    #[test]
    fn a_usage_marked_in_any_case_says_so() {
        let (line, ..) = example();
        let check = |usage: f64, not_safe: usize| capacity::Check {
            method: capacity::Method::Fe,
            usage,
            governs: format!("member {usage}"),
            incomplete: false,
            approximate: false,
            not_safe,
        };
        let of = |id: &str, usage: f64, not_safe: usize| capacity::StructureUsage {
            structure: id.into(),
            structure_type: None,
            line_angle_deg: 0.0,
            wind_span: 0.0,
            weight_span: None,
            spans: None,
            loads: None,
            fe: Some(check(usage, not_safe)),
            pole: None,
            notes: Vec::new(),
            noted: 0,
            missing: Vec::new(),
            under: None,
            unknown_cases: Vec::new(),
        };
        let gone = |id: &str| ohl_loads::MissingWire {
            structure: id.into(),
            kind: ohl_loads::WireKind::Section,
            id: "S9".into(),
            reason: "too slack".into(),
        };
        // T1 over in wind; in ice a wire is missing and a member's check not
        // whole. T2 within, approximate in wind alone; T3 plainly passes.
        let mut ice = [of("T1", 0.4, 2), of("T2", 0.9, 0), of("T3", 0.5, 0)];
        ice[0].missing.push(gone("T1"));
        let mut wind = [of("T1", 1.2, 0), of("T2", 0.3, 0), of("T3", 0.6, 0)];
        wind[1].fe.as_mut().unwrap().approximate = true;
        let found = [("ice", ice), ("wind", wind)].map(|(case, s)| CaseUsage {
            case: case.into(),
            structures: s.into(),
        });
        let inp = Inputs {
            line: &line,
            wires: Last::None,
            strings: Last::None,
            structures: Last::Run {
                result: Structures {
                    usage: &found,
                    failed: &[],
                    notes: &[],
                },
                stale: None,
            },
            sources: ["a", "b", "c"],
            run_here: false,
        };
        let u = usage(&inp);
        let row = |id: &str| u.rows.iter().find(|r| r.id == id).unwrap();
        let t1 = row("T1");
        assert_eq!((t1.standing, t1.usage), (Standing::Over, Some(1.2)));
        assert_eq!(t1.status, "over, incomplete, not all checked");
        assert!(t1.note.contains("not checked: S9 not solved (in ice)"));
        assert!(t1.note.contains("2 check(s) not on the safe side"));
        let t2 = row("T2");
        assert_eq!((t2.standing, t2.usage), (Standing::NotAll, Some(0.9)));
        assert_eq!(t2.status, "approximate");
        assert!(t2.note.ends_with("(in wind)"), "{}", t2.note);
        assert_eq!((&*row("T3").status, &*row("T3").note), ("pass", ""));
        // On top: T1's loads are not all there; T1 and T2 can use more.
        let top = |words: &str| {
            let n = u.not_checked.iter().chain(&u.not_safe);
            n.filter(|n| n.contains(words)).cloned().collect::<String>()
        };
        assert!(top("with incomplete loads").contains(": T1."));
        assert!(top("can be higher than shown").contains("2 structure(s)"));
        assert!(top("can be higher than shown").contains(": T1, T2."));
        assert!(verdict(&u).contains("1 of"), "{}", verdict(&u));
        assert!(verdict(&u).contains("(1 of them not all checked)"));
    }
}
