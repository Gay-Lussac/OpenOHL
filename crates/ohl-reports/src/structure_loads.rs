// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The structure loads report (roadmap O34): the loads on every structure
//! in every load case as a table with a drawing of the forces — those of
//! the run of the structure loads ([`ohl_loads::CaseLoads`]), never computed
//! anew. Where the routes of a structure have different parameters the set,
//! or the combination of sets, the loads are under is named
//! ([`ohl_loads::each_set`]). What was not computed, or not in full, is said
//! **first**.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use ohl_document::{Column, Document, Flag, Judgement, Table};
use ohl_line::{Line, Point, Structure, links::to_structure_axes};
use ohl_loads::capacity::{CaseUsage, StructureUsage};
use ohl_loads::{AttachmentLoad, CaseLoads};

use crate::figure::{Frame, Labels, Style, around};
use crate::span_report::marked;
use crate::usage::Last;
use crate::{Report, fmt, gis};

/// The most drawings (a structure in a load case) of a report.
pub const MAX_DRAWINGS: usize = 1000;

/// The numbers of a drawing are placed clear of the structure's lines up to
/// this many of them.
const CLEAR_OF: usize = 400;

/// The run of the structure loads.
#[derive(Clone, Copy)]
pub struct Loads<'a> {
    /// The loads per load case.
    pub cases: &'a [CaseLoads],
    /// The usage per load case: its notes name the parameter set the loads
    /// are under.
    pub usage: &'a [CaseUsage],
    /// The load cases not computed, with why and the structures that were to
    /// be computed in each.
    pub failed: &'a [(String, String, Vec<String>)],
    /// What the run says.
    pub notes: &'a [String],
}

/// What the report is made from.
pub struct Inputs<'a> {
    /// The line.
    pub line: &'a Line,
    /// The run.
    pub loads: Last<Loads<'a>>,
    /// The structures taken, by id (none: every one).
    pub structures: Option<&'a BTreeSet<String>>,
    /// Where the run is made (`Checks › Structure loads`).
    pub source: &'a str,
    /// The loads were computed for this report (the command line), not taken
    /// from their last run.
    pub run_here: bool,
    /// Each structure on a printed page of its own.
    pub page_each: bool,
}

impl<'a> Inputs<'a> {
    fn run(&self) -> Option<Loads<'a>> {
        match &self.loads {
            Last::Run { result, .. } => Some(*result),
            _ => None,
        }
    }

    fn takes(&self, structure: &str) -> bool {
        self.structures.is_none_or(|s| s.contains(structure))
    }
}

/// The loads of one structure in one load case.
pub struct InCase<'a> {
    /// The load case with its loads.
    pub case: &'a CaseLoads,
    /// The parameter set, or the combination of sets, they are under (none:
    /// each section under its own route's parameters).
    pub under: Option<&'a str>,
    /// Its loads, in the run's order: number `k + 1` in the drawing.
    pub loads: Vec<&'a AttachmentLoad>,
    /// The wires whose forces are missing.
    pub missing: Vec<String>,
    /// What the run says of the parameter sets here: which was kept, and
    /// what another one gives more of.
    pub sets: Vec<&'a str>,
}

/// The loads of one structure.
pub struct OfStructure<'a> {
    /// The structure.
    pub structure: &'a Structure,
    /// Per load case.
    pub cases: Vec<InCase<'a>>,
}

/// The parameter set, or the combination of sets, the loads and the usage
/// of `u` are under, from the note naming it (none: each section under its
/// own route's parameters, or the line has one set).
pub fn under(u: &StructureUsage) -> Option<&str> {
    u.notes.iter().rev().find_map(|n| {
        let (words, _) = n
            .strip_prefix("Parameters per route: under ")?
            .split_once(" — the larger ")?;
        Some(words)
    })
}

/// Whether a structure's note is of the parameter sets its loads are under
/// (the others are of its checks).
fn of_sets(note: &str) -> bool {
    [
        "Parameters per route: ",
        "combination of the sets",
        "of the two sets",
    ]
    .iter()
    .any(|w| note.contains(w))
}

/// Whether a note says something is not on the safe side or not checked.
fn open_note(note: &str) -> bool {
    marked(note) || note.contains("NOT ALL CHECKED")
}

/// The loads of `inp` by structure, in the line's order, and by load case,
/// in the run's.
///
/// Expected cost: linear in the loads; nothing is solved.
pub fn by_structure<'a>(inp: &Inputs<'a>) -> Vec<OfStructure<'a>> {
    let Some(run) = inp.run() else {
        return Vec::new();
    };
    let mut of: BTreeMap<&str, Vec<InCase<'a>>> = BTreeMap::new();
    for c in run.cases {
        let usage: BTreeMap<&str, &'a StructureUsage> = run
            .usage
            .iter()
            .find(|u| u.case == c.case.name)
            .into_iter()
            .flat_map(|u| u.structures.iter().map(|s| (s.structure.as_str(), s)))
            .collect();
        let mut here: BTreeMap<&str, Vec<&'a AttachmentLoad>> = BTreeMap::new();
        for l in c.loads.iter().filter(|l| inp.takes(&l.structure)) {
            here.entry(&l.structure).or_default().push(l);
        }
        // (Every wire of a structure missing: no load, and said.)
        for m in c.missing.iter().filter(|m| inp.takes(&m.structure)) {
            here.entry(&m.structure).or_default();
        }
        for (id, loads) in here {
            of.entry(id).or_default().push(InCase {
                case: c,
                under: usage.get(id).and_then(|u| under(u)),
                sets: (usage.get(id).into_iter())
                    .flat_map(|u| u.notes.iter().map(String::as_str))
                    .filter(|n| of_sets(n))
                    .collect(),
                loads,
                missing: c.missing_at(id).map(|m| m.short()).collect(),
            });
        }
    }
    inp.line
        .structures
        .iter()
        .filter_map(|s| {
            Some(OfStructure {
                structure: s,
                cases: of.remove(s.id.as_str())?,
            })
        })
        .collect()
}

/// Names of a list: at most eight, then how many more.
fn named(of: &[String]) -> String {
    const MOST: usize = 8;
    let mut out = of.iter().take(MOST).cloned().collect::<Vec<_>>().join(", ");
    if of.len() > MOST {
        let _ = write!(out, " and {} more", of.len() - MOST);
    }
    out
}

/// What was not computed, or not in full: said first.
pub fn not_checked(inp: &Inputs<'_>, found: &[OfStructure<'_>]) -> Vec<String> {
    let source = inp.source;
    let mut out = Vec::new();
    match &inp.loads {
        Last::None => {
            return vec![format!(
                "NOT CHECKED — the loads on the structures: not computed. Left out: every one of \
                 them. Safe: run {source} and make the report again."
            )];
        }
        Last::Failed(e) => {
            return vec![format!(
                "NOT CHECKED — the loads on the structures: the last run of {source} did not \
                 finish: {e}. Left out: every one of them. Safe: correct it, run it and make the \
                 report again."
            )];
        }
        Last::Run { stale, .. } => {
            if let Some(changed) = stale {
                out.push(format!(
                    "NOT CHECKED — the loads as the line is now: the last run of {source} is out \
                     of date, {changed} changed since. The loads are those of the line as it was; \
                     they can be larger now. Safe: run it again and make the report again."
                ));
            }
        }
    }
    let Some(run) = inp.run() else {
        return out;
    };
    for (case, why, ids) in run.failed {
        let n = ids.iter().filter(|s| inp.takes(s)).count();
        out.push(format!(
            "NOT CHECKED — load case {case}, not computed: {why}. Left out: the loads of {n} \
             structure(s) in it, and they can be the largest. Safe: correct the case and run it \
             again."
        ));
    }
    let open: Vec<String> = found
        .iter()
        .flat_map(|s| {
            s.cases.iter().filter(|c| !c.missing.is_empty()).map(|c| {
                format!(
                    "{} in {} ({})",
                    s.structure.id,
                    c.case.case.name,
                    c.missing.join(", ")
                )
            })
        })
        .collect();
    if !open.is_empty() {
        out.push(format!(
            "NOT CHECKED — incomplete loads: {}. Left out: the forces of the wires named, nothing \
             is made up for them. Safe: every wire at the structure solved.",
            named(&open)
        ));
    }
    let unknown: Vec<String> = run
        .cases
        .first()
        .into_iter()
        .flat_map(|c| &c.unknown_sets)
        .filter(|u| inp.takes(&u.structure))
        .map(|u| format!("{} ({})", u.structure, u.names.join(", ")))
        .collect();
    if !unknown.is_empty() {
        out.push(format!(
            "NOT CHECKED — structures whose groups name load cases the library does not hold: {}. \
             Left out: their loads in those cases. Safe: the cases added to the library, or taken \
             out of the groups.",
            named(&unknown)
        ));
    }
    let with: BTreeSet<&str> = found.iter().map(|s| s.structure.id.as_str()).collect();
    let without: Vec<String> = inp
        .line
        .structures
        .iter()
        .map(|s| s.id.clone())
        .filter(|id| inp.takes(id) && !with.contains(id.as_str()))
        .collect();
    if !without.is_empty() {
        out.push(format!(
            "NOT CHECKED — {} structure(s) without loads: {}. Left out: all of theirs (not chosen \
             for the run, no load case taken by their groups, or no wire hanging there). Safe: \
             run every structure in its load cases.",
            without.len(),
            named(&without)
        ));
    }
    out
}

/// The solves a load case's loads are the envelope of, each named with its
/// loads (none: the loads are of one solve).
fn solves(c: &CaseLoads) -> Vec<(String, &[AttachmentLoad])> {
    let breaks = |of: &'_ str, b: &'_ ohl_loads::BrokenLoads| {
        let name = format!("wire of span {} broken", b.span);
        if of.is_empty() {
            name
        } else {
            format!("{of}, {name}")
        }
    };
    let Some(l) = &c.level else {
        return (c.broken_each.iter())
            .map(|b| (breaks("", b), b.loads.as_slice()))
            .collect();
    };
    if l.rigid_each.is_empty() && l.flexible_each.is_empty() {
        return [("rigid", &l.rigid), ("flexible", &l.flexible)]
            .into_iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(n, v)| (n.to_owned(), v.as_slice()))
            .collect();
    }
    [("rigid", &l.rigid_each), ("flexible", &l.flexible_each)]
        .into_iter()
        .flat_map(|(n, each)| each.iter().map(move |b| (breaks(n, b), b.loads.as_slice())))
        .collect()
}

/// Whether each solve of `c` is there for a structure whose loads are under
/// the set `under`: the breaks at calculation level 3 and 4 are held under
/// the sections' own parameters only.
fn solves_there(c: &CaseLoads, under: Option<&str>) -> bool {
    under.is_none() || c.level.as_ref().is_none_or(|l| l.rigid_each.is_empty())
}

/// Whether the load case has wind on the structures and `c` no such load.
fn lacks_body_wind(c: &InCase<'_>) -> bool {
    c.case.structure_wind.pressure > 0.0
        && !(c.loads.iter())
            .any(|l| l.point.is_empty() && l.label.starts_with("wind on the structure"))
}

/// What is not on the safe side: what the run says, and the load cases whose
/// loads are an envelope.
pub fn not_safe(inp: &Inputs<'_>, found: &[OfStructure<'_>]) -> Vec<String> {
    let mut out: Vec<String> = said(inp, found)
        .into_iter()
        .filter(|n| open_note(n))
        .collect();
    let Some(run) = inp.run() else {
        return out;
    };
    // What the load cases and the structures' sets say, each once with where.
    let mut of: Vec<(&str, Vec<String>)> = Vec::new();
    fn add<'n>(of: &mut Vec<(&'n str, Vec<String>)>, n: &'n str, place: String) {
        match of.iter_mut().find(|o| o.0 == n) {
            Some(o) => o.1.push(place),
            None => of.push((n, vec![place])),
        }
    }
    for c in run.cases {
        for n in c
            .notes
            .iter()
            .flat_map(|n| n.lines())
            .filter(|n| open_note(n))
        {
            add(&mut of, n, c.case.name.clone());
        }
    }
    for s in found {
        for c in &s.cases {
            for n in c.sets.iter().filter(|n| open_note(n)) {
                add(
                    &mut of,
                    n,
                    format!("{} in {}", s.structure.id, c.case.case.name),
                );
            }
            // (A load whose own words say it.)
            for l in c.loads.iter().filter(|l| open_note(&l.label)) {
                add(
                    &mut of,
                    &l.label,
                    format!("{} in {}", s.structure.id, c.case.case.name),
                );
            }
        }
    }
    out.extend(
        of.into_iter()
            .map(|(n, at)| format!("{n} ({})", named(&at))),
    );
    // A wind case without the wind on a structure's own body.
    let no_wind: Vec<String> = found
        .iter()
        .filter(|s| s.cases.iter().any(|c| lacks_body_wind(c)))
        .map(|s| s.structure.id.clone())
        .collect();
    if !no_wind.is_empty() {
        out.push(format!(
            "NOT ON THE SAFE SIDE as the whole load on a structure — no wind on the structure's \
             own body among the loads of {}: its type gives no wind areas. Left out: that wind in \
             every load case with wind (a structure model takes its members' wind in the check of \
             its usage, not here). Why it can be unsafe: loads designed from these tables alone \
             are too small. Safe: wind areas in the structure type, or that wind added by hand.",
            named(&no_wind)
        ));
    }
    let failed: Vec<String> = run
        .cases
        .iter()
        .filter_map(|c| {
            Some(format!(
                "{} ({})",
                c.case.name,
                c.level.as_ref()?.failed.as_ref()?
            ))
        })
        .collect();
    if !failed.is_empty() {
        out.push(format!(
            "NOT ALL CHECKED, NOT ON THE SAFE SIDE — the structures' flexibility: the solve with \
             it failed in {}. Left out: its loads there, those of the rigid structures are given. \
             Why it can be unsafe: a structure that moves can take a larger load at another \
             point. Safe: the cause corrected and the loads computed again.",
            named(&failed)
        ));
    }
    let envelopes: Vec<String> = run
        .cases
        .iter()
        .filter(|c| solves(c).len() > 1)
        .map(|c| c.case.name.clone())
        .collect();
    if !envelopes.is_empty() {
        out.push(format!(
            "NOT ON THE SAFE SIDE as one load — load case(s) {}: each component given is the largest by size \
             over several solves (a wire broken in one span after the other, the structures rigid \
             and flexible). Left out: which components act together, and the smaller load the \
             other way. Why it can be unsafe: a part that one component relieves carries more \
             without it, and a part may withstand less one way than the other. Safe: take every \
             solve as a load of its own, as the program's own checks do; the table \"each solve\" \
             lists them.",
            named(&envelopes)
        ));
    }
    let gone: Vec<String> = found
        .iter()
        .filter(|s| {
            s.cases
                .iter()
                .any(|c| solves(c.case).len() > 1 && !solves_there(c.case, c.under))
        })
        .map(|s| s.structure.id.clone())
        .collect();
    if !gone.is_empty() {
        out.push(format!(
            "NOT ALL CHECKED — the table \"each solve\" does not list {}: at calculation levels 3 \
             and 4 the single breaks under another parameter set are not kept. Safe: their usage, \
             in which every break is a load of its own.",
            named(&gone)
        ));
    }
    out
}

/// The run's notes, one a line, each once; those of the parameters per route
/// ([`ohl_loads::each_set::notes`]) among them whatever the run holds.
fn said(inp: &Inputs<'_>, found: &[OfStructure<'_>]) -> Vec<String> {
    let Some(run) = inp.run() else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    let mut add = |text: &str| {
        for n in text.lines().map(str::trim).filter(|n| !n.is_empty()) {
            if !out.iter().any(|o| o == n) {
                out.push(n.to_owned());
            }
        }
    };
    run.notes.iter().for_each(|n| add(n));
    let flexible = run.cases.iter().any(|c| c.level.is_some());
    let taken = |s: &str| found.iter().any(|f| f.structure.id == s);
    for n in ohl_loads::each_set::notes(inp.line, &taken, flexible) {
        add(&n);
    }
    out
}

/// How the values are defined.
pub fn definitions(inp: &Inputs<'_>) -> Vec<String> {
    let mut out =
        vec![
        if inp.run_here {
            format!("The loads are those of {}, computed for this report.", inp.source)
        } else {
            format!(
                "The loads are those of the last run of {}, taken as they are: nothing was \
                 computed for this report.",
                inp.source
            )
        },
        "What the wires, the strings and the jumpers put on each attachment point, and the wind \
         (ice, snow) on the structure's own body where the load case and its type give it. Not in \
         them: the structure's own weight."
            .into(),
        "In the structure's own axes: transverse to the right looking ahead, longitudinal ahead, \
         vertical down; negative the other way. Factored: times the load case's factors; \
         unfactored beside it. The strength factor is on the resistance, not on the loads."
            .into(),
    ];
    if inp.line.has_route_parameters() {
        out.push(
            "Parameters: the set of the routes' parameters, or the combination of sets, each \
             section at the structure is under. The one with the larger usage is kept (without a \
             usage the one with the larger load)."
                .into(),
        );
    }
    out
}

/// A load case in words: weather, condition of the wires, factors.
fn case_words(c: &CaseLoads) -> String {
    let c = &c.case;
    format!(
        "Weather {}, wires {}, factors: vertical {}, transverse {}, longitudinal {}, strength \
         {}{}",
        c.weather,
        c.condition.words(),
        c.vertical,
        c.transverse,
        c.longitudinal,
        c.strength,
        if c.tags.is_empty() {
            String::new()
        } else {
            format!("; {}", c.tags.join(", "))
        }
    )
}

/// The load cases.
pub fn cases_table(cases: &[CaseLoads]) -> Table {
    let mut t = Table::new(vec![
        Column::text("Load case"),
        Column::text("Description"),
        Column::text("Weather case"),
        Column::text("Wires"),
        Column::num("Factor vertical"),
        Column::num("Factor transverse"),
        Column::num("Factor longitudinal"),
        Column::num("Strength factor"),
        Column::num("Structures"),
    ]);
    for r in cases {
        let c = &r.case;
        let n: BTreeSet<&str> = r.loads.iter().map(|l| l.structure.as_str()).collect();
        t.row(vec![
            c.name.clone(),
            c.description.clone(),
            c.weather.clone(),
            c.condition.words().to_owned(),
            c.vertical.to_string(),
            c.transverse.to_string(),
            c.longitudinal.to_string(),
            c.strength.to_string(),
            n.len().to_string(),
        ]);
    }
    t
}

/// Which optional columns a table of loads has.
#[derive(Debug, Clone, Copy, Default)]
struct Extra {
    /// The parameter set.
    under: bool,
    /// The factored moment about the point.
    moment: bool,
    /// The broken span giving each component.
    broken: bool,
}

impl Extra {
    fn of<'l>(line: &Line, loads: impl Iterator<Item = &'l AttachmentLoad>) -> Self {
        let mut out = Self {
            under: line.has_route_parameters(),
            ..Self::default()
        };
        for l in loads {
            out.moment |= lever_moment(l).iter().any(|m| *m != 0.0);
            out.broken |= l.broken_span.is_some();
        }
        out
    }
}

/// The factored moment of a load about its point, N·m, in the structure's
/// axes: of its forces where they act away from it, and its own.
fn lever_moment(l: &AttachmentLoad) -> [f64; 3] {
    let factored = AttachmentLoad {
        local: l.factored,
        ..l.clone()
    };
    let of = factored.moments_by_component();
    [0, 1, 2].map(|k| of.iter().map(|m| m[k]).sum::<f64>() + l.couple_factored[k])
}

/// N in kN.
fn kn(v: f64) -> String {
    match fmt(v / 1000.0, 2) {
        zero if zero == "-0.00" => "0.00".into(),
        v => v,
    }
}

/// The columns of a load, after those saying where it is.
fn load_columns(x: Extra) -> Vec<Column> {
    let mut out = vec![
        Column::num("No"),
        Column::text("Point"),
        Column::text("Sets"),
        Column::text("Sections"),
        Column::num("Transverse, factored (kN)"),
        Column::num("Longitudinal, factored (kN)"),
        Column::num("Vertical, factored (kN)"),
        Column::num("Transverse (kN)"),
        Column::num("Longitudinal (kN)"),
        Column::num("Vertical (kN)"),
    ];
    if x.moment {
        out.extend([
            Column::num("Moment about transverse, factored (kNm)"),
            Column::num("Moment about longitudinal, factored (kNm)"),
            Column::num("Moment about vertical, factored (kNm)"),
        ]);
    }
    if x.broken {
        out.push(Column::text("Broken span of each"));
    }
    out
}

/// The cells of load `l`, number `k`, of `load_columns`.
fn load_cells(k: usize, l: &AttachmentLoad, x: Extra) -> Vec<String> {
    let sets: Vec<String> = l.sets.iter().map(u32::to_string).collect();
    let mut out = vec![
        k.to_string(),
        l.label.clone(),
        sets.join(" "),
        l.sections.join(", "),
    ];
    out.extend(l.factored.iter().chain(&l.local).map(|v| kn(*v)));
    if x.moment {
        out.extend(lever_moment(l).map(kn));
    }
    if x.broken {
        out.push(
            l.broken_span
                .map_or(String::new(), |[a, b, c]| format!("{a} {b} {c}")),
        );
    }
    out
}

/// The parameter set in words.
fn under_words(under: Option<&str>) -> String {
    under
        .unwrap_or("each section under its own route's parameters")
        .to_owned()
}

/// Every load of `found`: the report's main table.
pub fn table(inp: &Inputs<'_>, found: &[OfStructure<'_>]) -> Table {
    let all = || (found.iter()).flat_map(|s| s.cases.iter().map(move |c| (s, c)));
    let x = Extra::of(inp.line, all().flat_map(|(_, c)| c.loads.iter().copied()));
    let mut columns = vec![Column::text("Structure"), Column::text("Load case")];
    if x.under {
        columns.push(Column::text("Parameters"));
    }
    columns.extend(load_columns(x));
    columns.extend(["x (m)", "y (m)", "z (m)"].map(Column::num));
    columns.push(Column::text("Note"));
    let mut t = Table::new(columns).saying();
    for (s, c) in all() {
        let note = if c.missing.is_empty() {
            String::new()
        } else {
            format!("not checked, incomplete: {}", c.missing.join(", "))
        };
        let head = |load: Vec<String>, at: [String; 3]| {
            let mut cells = vec![s.structure.id.clone(), c.case.case.name.clone()];
            if x.under {
                cells.push(under_words(c.under));
            }
            cells.extend(load);
            cells.extend(at);
            cells.push(note.clone());
            cells
        };
        let flag = Flag::of(false, !c.missing.is_empty());
        for (k, l) in c.loads.iter().enumerate() {
            t.row_flagged(head(load_cells(k + 1, l, x), l.at.map(|v| fmt(v, 2))), flag);
        }
        if c.loads.is_empty() {
            let none = vec![String::new(); load_columns(x).len()];
            t.row_flagged(head(none, Default::default()), flag);
        }
    }
    t
}

/// The loads of each solve a load case's are the envelope of (empty: every
/// load case is one solve).
pub fn solves_table(inp: &Inputs<'_>, found: &[OfStructure<'_>]) -> Table {
    let mut rows: Vec<(Vec<String>, &AttachmentLoad)> = Vec::new();
    for s in found {
        for c in &s.cases {
            let each = solves(c.case);
            if each.len() < 2 || !solves_there(c.case, c.under) {
                continue;
            }
            for (name, loads) in each {
                rows.extend(
                    loads
                        .iter()
                        .filter(|l| l.structure == s.structure.id)
                        .map(|l| {
                            let head =
                                vec![l.structure.clone(), c.case.case.name.clone(), name.clone()];
                            (head, l)
                        }),
                );
            }
        }
    }
    let x = Extra {
        under: false,
        broken: false,
        ..Extra::of(inp.line, rows.iter().map(|r| r.1))
    };
    let mut columns = vec![
        Column::text("Structure"),
        Column::text("Load case"),
        Column::text("Solve"),
    ];
    // (Its number is that of the envelope's drawing: left out here.)
    columns.extend(load_columns(x).into_iter().skip(1));
    let mut t = Table::new(columns);
    for (mut cells, l) in rows {
        cells.extend(load_cells(0, l, x).into_iter().skip(1));
        t.row(cells);
    }
    t
}

/// The size of a load, factored, N.
fn size(l: &AttachmentLoad) -> f64 {
    l.factored.iter().map(|v| v * v).sum::<f64>().sqrt()
}

/// A load and its load case.
type Of<'l> = (&'l AttachmentLoad, &'l str);

/// The one of `all` with the most of `f`: the first of equals.
fn most<'l>(all: &[Of<'l>], f: &dyn Fn(&AttachmentLoad) -> f64) -> Option<Of<'l>> {
    all.iter().copied().fold(None, |best, l| match best {
        Some(b) if f(b.0) >= f(l.0) => Some(b),
        _ => Some(l),
    })
}

/// Per structure the largest load (its resultant) and the largest of each
/// component, factored, each with its load case.
pub fn largest_table(found: &[OfStructure<'_>]) -> Table {
    let mut t = Table::new(vec![
        Column::text("Structure"),
        Column::text("Type"),
        Column::num("Load cases"),
        Column::num("Largest load (kN)"),
        Column::text("Where, load case"),
        Column::num("Transverse (kN)"),
        Column::text("Load case (transverse)"),
        Column::num("Longitudinal (kN)"),
        Column::text("Load case (longitudinal)"),
        Column::num("Down (kN)"),
        Column::text("Load case (down)"),
        Column::num("Up (kN)"),
        Column::text("Load case (up)"),
    ]);
    for s in found {
        let all: Vec<Of<'_>> = (s.cases.iter())
            .flat_map(|c| c.loads.iter().map(|l| (*l, c.case.case.name.as_str())))
            .collect();
        let mut cells = vec![
            s.structure.id.clone(),
            s.structure.structure_type.clone().unwrap_or_default(),
            s.cases.len().to_string(),
        ];
        match most(&all, &size) {
            Some((l, case)) => cells.extend([kn(size(l)), format!("{}, {case}", l.label)]),
            None => cells.extend([String::new(), String::new()]),
        }
        for k in [0, 1] {
            match most(&all, &|l| l.factored[k].abs()) {
                Some((l, case)) => cells.extend([kn(l.factored[k]), case.to_owned()]),
                None => cells.extend([String::new(), String::new()]),
            }
        }
        for way in [1.0, -1.0] {
            match most(&all, &|l| way * l.factored[2]).filter(|l| way * l.0.factored[2] > 0.0) {
                Some((l, case)) => cells.extend([kn(way * l.factored[2]), case.to_owned()]),
                None => cells.extend([String::new(), String::new()]),
            }
        }
        t.row_flagged(
            cells,
            Flag::of(false, s.cases.iter().any(|c| !c.missing.is_empty())),
        );
    }
    t
}

/// What it holds, in one line.
pub fn verdict(inp: &Inputs<'_>, found: &[OfStructure<'_>], open: bool) -> String {
    let Some(run) = inp.run() else {
        return "No loads. NOT ALL CHECKED: see the top of the report.".into();
    };
    let rows: usize = found
        .iter()
        .flat_map(|s| &s.cases)
        .map(|c| c.loads.len())
        .sum();
    let most = found
        .iter()
        .flat_map(|s| &s.cases)
        .flat_map(|c| c.loads.iter().map(move |l| (*l, c)))
        .max_by(|a, b| size(a.0).total_cmp(&size(b.0)));
    let mut out = format!(
        "{rows} loads on {} structure(s) in {} load case(s)",
        found.len(),
        run.cases.len()
    );
    if let Some((l, c)) = most {
        let _ = write!(
            out,
            "; the largest {} kN factored: {}, {} in {}",
            kn(size(l)),
            l.structure,
            l.label,
            c.case.case.name
        );
    }
    out.push('.');
    if open {
        out.push_str(" NOT ALL CHECKED: see the top of the report.");
    }
    out
}

/// The body of a structure and its loads in every case, projected: what its
/// drawings have in common, so that they compare.
struct Drawing {
    frame: Frame,
    /// Where across the zero of each view is, m.
    zero: [f64; 2],
    /// Metres of the drawing per newton.
    per_n: f64,
    /// The round force of the scale, N.
    scale: f64,
    /// The body's lines, as path data, px.
    body: String,
    /// The id of the body's path in the page.
    id: String,
    /// Its lines, px (the labels keep clear of them).
    lines: Vec<[[f64; 2]; 2]>,
    /// The body is not known: a stem to the points stands for it.
    stem: bool,
}

/// The two views: across the line and along it.
const VIEWS: [&str; 2] = ["looking ahead", "seen from the right"];

/// `p` (line coordinates) from the base of `s`, in its axes, m.
fn local(s: &Structure, p: Point) -> [f64; 3] {
    let d = [0, 1, 2].map(|k| p[k] - s.position[k]);
    to_structure_axes(s.orientation_deg, d)
}

/// The largest of 1, 2, 5 × 10ⁿ not above `v`.
fn round_below(v: f64) -> f64 {
    if !(v.is_finite() && v > 0.0) {
        return 1.0;
    }
    let p = 10f64.powf(v.log10().floor());
    [5.0, 2.0]
        .into_iter()
        .map(|m| m * p)
        .find(|x| *x <= v)
        .unwrap_or(p)
}

/// The end of a load's arrow in view `k` from its point `p`, m.
fn tip(p: [f64; 3], l: &AttachmentLoad, k: usize, per_n: f64) -> [f64; 2] {
    [p[k] + l.factored[k] * per_n, p[2] - l.factored[2] * per_n]
}

impl Drawing {
    fn of(s: &OfStructure<'_>) -> Self {
        let st = s.structure;
        let mut body: Vec<[[f64; 3]; 2]> = Vec::new();
        for m in st.members.lines() {
            let p: Vec<[f64; 3]> = m.to_vec().into_iter().map(|p| local(st, p)).collect();
            body.extend(p.windows(2).map(|w| [w[0], w[1]]));
        }
        let loads: Vec<(&AttachmentLoad, [f64; 3])> = (s.cases.iter())
            .flat_map(|c| c.loads.iter().map(|l| (*l, local(st, l.at))))
            .collect();
        let stem = body.is_empty();
        if stem {
            let top = loads.iter().map(|l| l.1[2]).fold(0.0, f64::max);
            body.push([[0.0; 3], [0.0, 0.0, top]]);
            body.extend(loads.iter().map(|(_, p)| [[0.0, 0.0, p[2]], *p]));
        }
        let heights = |z: &mut dyn Iterator<Item = f64>| {
            z.fold((0.0f64, 0.0f64), |(a, b), z| (a.min(z), b.max(z)))
        };
        let (low, high) =
            heights(&mut (body.iter().flatten().map(|p| p[2])).chain(loads.iter().map(|l| l.1[2])));
        // The longest arrow a quarter of the structure's height.
        let most = loads.iter().map(|l| size(l.0)).fold(0.0, f64::max);
        let per_n = if most > 0.0 {
            0.25 * (high - low).max(4.0) / most
        } else {
            0.0
        };
        let mut z = (low, high);
        let mut u = [(-1.0f64, 1.0f64); 2];
        for k in [0, 1] {
            let ends = (body.iter().flatten().map(|p| [p[k], p[2]])).chain(
                loads
                    .iter()
                    .flat_map(|(l, p)| [[p[k], p[2]], tip(*p, l, k, per_n)]),
            );
            for p in ends {
                u[k] = (u[k].0.min(p[0]), u[k].1.max(p[0]));
                z = (z.0.min(p[1]), z.1.max(p[1]));
            }
        }
        // Room for the numbers and the words over the views.
        let room = 0.06 * (z.1 - z.0).max(4.0);
        let gap = 0.12 * (z.1 - z.0).max(4.0);
        let zero = [room - u[0].0, room + u[0].1 - u[0].0 + gap - u[1].0];
        let width = zero[1] + u[1].1 + room;
        let frame = Frame::new((0.0, width), (z.0 - room, z.1 + 2.0 * room));
        let mut out = Self {
            frame,
            zero,
            per_n,
            scale: round_below(most),
            body: String::new(),
            id: String::new(),
            lines: Vec::new(),
            stem,
        };
        let mut seen: BTreeSet<[i64; 4]> = BTreeSet::new();
        for k in [0, 1] {
            for [a, b] in &body {
                let (a, b) = (out.px(k, [a[k], a[2]]), out.px(k, [b[k], b[2]]));
                // (The near and the far face of a tower are one line.)
                let key = |v: f64| (v * 10.0).round() as i64;
                let (p, q) = ([key(a[0]), key(a[1])], [key(b[0]), key(b[1])]);
                let (p, q) = if p <= q { (p, q) } else { (q, p) };
                if p == q || !seen.insert([p[0], p[1], q[0], q[1]]) {
                    continue;
                }
                let _ = write!(out.body, "M{:.1} {:.1}L{:.1} {:.1}", a[0], a[1], b[0], b[1]);
                out.lines.push([a, b]);
            }
        }
        // (Of its content: the same id in a page is the same drawing.)
        let hash = (out.body.bytes()).fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
        out.id = format!("body-{hash:016x}");
        out
    }

    /// `p` (across, up) of view `k`, px.
    fn px(&self, k: usize, p: [f64; 2]) -> [f64; 2] {
        [self.frame.x(self.zero[k] + p[0]), self.frame.y(p[1])]
    }

    /// The loads of case `c` of structure `s`: the body drawn in full when
    /// `first`, else taken from the structure's first drawing.
    fn svg(&self, s: &Structure, c: &InCase<'_>, first: bool) -> String {
        let f = &self.frame;
        let mut o = String::new();
        let _ = write!(
            o,
            "<svg viewBox=\"0 0 {w:.0} {h:.0}\" width=\"{w:.0}\" height=\"{h:.0}\" \
             font-family=\"sans-serif\" font-size=\"10\" role=\"img\">",
            w = f.width,
            h = f.height
        );
        let ground = f.y(0.0);
        let _ = write!(
            o,
            "<line x1=\"{:.1}\" y1=\"{ground:.1}\" x2=\"{:.1}\" y2=\"{ground:.1}\" \
             stroke=\"#8d6e63\" stroke-width=\"1.5\"/>",
            f.x(0.0),
            f.width - 12.0
        );
        if first {
            let dash = if self.stem {
                " stroke-dasharray=\"4 3\""
            } else {
                ""
            };
            let _ = write!(
                o,
                "<path id=\"{}\" d=\"{}\" fill=\"none\" stroke=\"#8a8a8a\" \
                 stroke-width=\"1\"{dash}/>",
                self.id, self.body
            );
        } else {
            let _ = write!(o, "<use href=\"#{}\"/>", self.id);
        }
        let mut labels = Labels::new(f);
        // (Clear of a dense tower's members there is no place: the numbers'
        // white edge then sets them off, and no time goes into looking.)
        for l in self.lines.iter().filter(|_| self.lines.len() <= CLEAR_OF) {
            labels.line(l[0], l[1]);
        }
        // (Arrows ending at one place, as the near and the far arm seen
        // along the line: one label with their numbers.)
        let mut words: Vec<([f64; 2], String, &str)> = Vec::new();
        for k in [0, 1] {
            for (n, l) in c.loads.iter().enumerate() {
                let p = local(s, l.at);
                let (a, b) = (
                    self.px(k, [p[k], p[2]]),
                    self.px(k, tip(p, l, k, self.per_n)),
                );
                let colour = if l.point.is_empty() {
                    "#e67e22"
                } else {
                    "#14529a"
                };
                arrow(&mut o, a, b, colour);
                labels.line(a, b);
                labels.mark(a, 2.5);
                let there = words
                    .iter_mut()
                    .find(|w| w.2 == colour && (w.0[0] - b[0]).hypot(w.0[1] - b[1]) < 6.0);
                match there {
                    Some(w) => {
                        let _ = write!(w.1, ", {}", n + 1);
                    }
                    None => words.push((b, (n + 1).to_string(), colour)),
                }
            }
        }
        for (at, n, fill) in words {
            let style = Style {
                bold: true,
                fill,
                size: 10.0,
            };
            labels.place(&mut o, &around(at, 5.0), &n, style);
        }
        for (k, words) in VIEWS.into_iter().enumerate() {
            let x = self.px(k, [0.0, 0.0])[0];
            let _ = write!(
                o,
                "<text x=\"{x:.1}\" y=\"{:.1}\" text-anchor=\"middle\" fill=\"#666\">{words}</text>",
                f.y(f.heights().0) + 13.0
            );
        }
        // The scale of the forces.
        if self.per_n > 0.0 {
            let y = f.height - 7.0;
            let x = f.x(0.0);
            let end = x + self.scale * self.per_n * f.s;
            arrow(&mut o, [x, y], [end, y], "#333");
            let _ = write!(
                o,
                "<text x=\"{:.1}\" y=\"{:.1}\" fill=\"#333\">{} kN</text>",
                end + 6.0,
                y + 3.5,
                self.scale / 1000.0
            );
        }
        o.push_str("</svg>");
        o
    }

    /// The words under a drawing.
    fn legend(&self) -> String {
        format!(
            "The factored loads as they act on the structure: left looking ahead (transverse and \
             vertical), right seen from the right of the line, ahead to the right (longitudinal \
             and vertical). Grey: the structure, to scale{}; blue: an attachment point's load, orange: one on the structure's own body, \
             each numbered as in the table; brown: the height of its base. The arrows are to the \
             scale of forces given, the same in every load case of the structure.",
            if self.stem {
                " (dashed: its shape is not given, only its points)"
            } else {
                ""
            }
        )
    }
}

/// An arrow from `a` to `b`, px, its start a dot; shorter than its head: the
/// dot alone.
fn arrow(o: &mut String, a: [f64; 2], b: [f64; 2], colour: &str) {
    let _ = write!(
        o,
        "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"2\" fill=\"{colour}\"/>",
        a[0], a[1]
    );
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let n = dx.hypot(dy);
    if n < 1.0 {
        return;
    }
    let (dx, dy) = (dx / n, dy / n);
    let head = (0.5 * n).min(7.0);
    let back = [b[0] - head * dx, b[1] - head * dy];
    let _ = write!(
        o,
        "<path d=\"M{:.1} {:.1}L{:.1} {:.1}\" stroke=\"{colour}\" stroke-width=\"1.8\"/>\
         <path d=\"M{:.1} {:.1}L{:.1} {:.1}L{:.1} {:.1}Z\" fill=\"{colour}\"/>",
        a[0],
        a[1],
        back[0],
        back[1],
        b[0],
        b[1],
        back[0] - 0.45 * head * dy,
        back[1] + 0.45 * head * dx,
        back[0] + 0.45 * head * dy,
        back[1] - 0.45 * head * dx
    );
}

/// The drawings a report of `cases` has.
///
/// Expected cost: linear in the loads (a structure's follow each other).
pub fn drawings(cases: &[CaseLoads]) -> usize {
    let of = |c: &CaseLoads| c.loads.chunk_by(|a, b| a.structure == b.structure).count();
    cases.iter().map(of).sum::<usize>().min(MAX_DRAWINGS)
}

/// The structures' load cases drawn: every structure's with the largest load
/// before any other, then the next of each, at most `most`.
fn drawn(found: &[OfStructure<'_>], most: usize) -> BTreeSet<(usize, usize)> {
    let mut all: Vec<(usize, f64, usize, usize)> = Vec::new();
    for (i, s) in found.iter().enumerate() {
        let mut of: Vec<(f64, usize)> = (s.cases.iter().enumerate())
            .filter(|(_, c)| !c.loads.is_empty())
            .map(|(k, c)| (c.loads.iter().map(|l| size(l)).fold(0.0, f64::max), k))
            .collect();
        of.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        all.extend(of.into_iter().enumerate().map(|(r, (v, k))| (r, v, i, k)));
    }
    all.sort_by(|a, b| {
        (a.0.cmp(&b.0))
            .then(b.1.total_cmp(&a.1))
            .then((a.2, a.3).cmp(&(b.2, b.3)))
    });
    all.into_iter().take(most).map(|x| (x.2, x.3)).collect()
}

/// The report of `inp`.
///
/// Expected cost: linear in the loads and, per drawing, in the structure's
/// members; nothing is solved.
pub fn report(inp: &Inputs<'_>, title: &str, date: &str) -> Report {
    made(inp, title, date, MAX_DRAWINGS)
}

fn made(inp: &Inputs<'_>, title: &str, date: &str, most: usize) -> Report {
    let found = by_structure(inp);
    let open = not_checked(inp, &found);
    let unsafe_ = not_safe(inp, &found);
    let not_all = !open.is_empty();
    let words = verdict(inp, &found, not_all);
    let judged = Judgement::of(
        false,
        false,
        std::iter::once(words.as_str()).chain(open.iter().chain(&unsafe_).map(String::as_str)),
    );
    let mut notes = definitions(inp);
    notes.extend(said(inp, &found).into_iter().filter(|n| !open_note(n)));
    let drawn = drawn(&found, most);
    let cases: usize = (found.iter().flat_map(|s| &s.cases))
        .filter(|c| !c.loads.is_empty())
        .count();
    if drawn.len() < cases {
        notes.push(format!(
            "Drawings for {} of the {cases} load cases of the structures (at most {most} in a \
             report): each structure's with its largest load first. The tables hold every load.",
            drawn.len()
        ));
    }

    let mut d = Document::new("Structure loads", title, date);
    if not_all {
        d.h2("NOT CHECKED");
        d.list(open.clone());
    }
    d.verdict(judged, words.clone());
    d.list(unsafe_.clone());
    d.h2("What it holds");
    d.list(notes.clone());
    let main = table(inp, &found);
    let each = solves_table(inp, &found);
    let largest = largest_table(&found);
    let run = inp.run();
    let of_cases = cases_table(run.map_or(&[], |r| r.cases));
    let mut others = Vec::new();
    if run.is_some() {
        d.h2("Load cases");
        d.table(of_cases.clone());
        for c in run.map_or(&[][..], |r| r.cases) {
            let mut of: Vec<String> = (c.notes.iter().flat_map(|n| n.lines()))
                .map(str::to_owned)
                .collect();
            if let Some(l) = c.level.as_ref().filter(|l| !l.rigid_structures.is_empty()) {
                let rigid: Vec<String> = (l.rigid_structures.iter())
                    .map(|(s, why)| format!("{s} ({why})"))
                    .collect();
                of.push(format!(
                    "Calculation level {}, structures taken rigid: {}",
                    l.level,
                    rigid.join(", ")
                ));
            }
            if !of.is_empty() {
                d.h3(c.case.name.clone());
                d.list(of);
            }
        }
        others.push(("load cases", of_cases));
    }
    if !found.is_empty() {
        d.h2("Largest loads of each structure");
        d.para(
            "Factored. The largest of each component need not act at the same point, nor in the \
             same load case.",
        );
        d.table(largest.clone());
        others.push(("largest", largest));
        d.h2("Loads");
    }
    if !each.rows.is_empty() {
        others.push(("each solve", each.clone()));
    }
    let x = Extra {
        under: false,
        ..Extra::of(
            inp.line,
            (found.iter().flat_map(|s| &s.cases)).flat_map(|c| c.loads.iter().copied()),
        )
    };
    for (i, s) in found.iter().enumerate() {
        if inp.page_each {
            d.page_break();
        }
        let st = s.structure;
        d.h3(match &st.structure_type {
            Some(t) => format!("{} ({t})", st.id),
            None => st.id.clone(),
        });
        let drawing = Drawing::of(s);
        let mut first = true;
        for (k, c) in s.cases.iter().enumerate() {
            d.para(format!("{}, load case {}", st.id, c.case.case.name));
            d.note(case_words(c.case));
            if inp.line.has_route_parameters() {
                d.note(format!("Parameters: {}", under_words(c.under)));
                d.list(c.sets.iter().map(|n| (*n).to_owned()).collect());
            }
            if !c.missing.is_empty() {
                d.list(vec![format!(
                    "NOT CHECKED — incomplete: {}; their forces are missing here.",
                    c.missing.join(", ")
                )]);
            }
            if c.loads.is_empty() {
                continue;
            }
            let mut t = Table::new(load_columns(x));
            let flag = Flag::of(false, !c.missing.is_empty());
            for (n, l) in c.loads.iter().enumerate() {
                t.row_flagged(load_cells(n + 1, l, x), flag);
            }
            d.table(t);
            if drawn.contains(&(i, k)) {
                d.figure(
                    drawing.svg(st, c, first),
                    if first {
                        drawing.legend()
                    } else {
                        format!("{} in {}: as the drawing before.", st.id, c.case.case.name)
                    },
                );
                first = false;
            }
        }
    }
    if !each.rows.is_empty() {
        d.h2("Each solve");
        d.para(
            "Of the load cases whose loads above are the largest over several solves: the loads \
             of each solve, which act together; without those on the structure's own body, the \
             same in every one.",
        );
        d.table(each);
    }
    let layers = gis::structure_load_layers(&found);
    let mut not_safe = open;
    not_safe.extend(unsafe_);
    Report {
        document: d,
        table: main,
        others,
        layers: Some(layers),
        verdict: words,
        not_safe,
        notes,
    }
}

#[cfg(test)]
#[path = "structure_loads_tests.rs"]
mod tests;
