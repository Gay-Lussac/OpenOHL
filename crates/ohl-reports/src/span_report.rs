// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Wind and weight spans (roadmap O34): at each wire point of each
//! structure, in each weather case and condition of the wires chosen, the
//! wind span and the weight span of the back and of the ahead span, what
//! no span carries, and the whole.
//!
//! The values are those of the structure usage's allowable spans
//! ([`ohl_loads::capacity::each_position`]): nothing is worked out a second
//! time here. The largest wind span and the least and the largest weight
//! span of a structure are the ones the usage compares with its type's
//! allowable spans.

use std::collections::BTreeSet;

use ohl_document::{Column, Document, Flag, Judgement, Table};
use ohl_line::{Line, Point};
use ohl_loads::capacity::{PositionSpans, each_position};
use ohl_loads::{LoadCase, WireCondition};
use ohl_weather::WeatherCase;

use crate::sides::{Sides, joined, other_end};
use crate::{Report, Run, fmt, gis, opt};

/// What the report is made from.
pub struct Inputs<'a> {
    /// The line solved (its structures' local conditions on its spans when
    /// they are taken; only the part worked on where not the whole line
    /// is).
    pub line: &'a Line,
    /// The whole line (its alignments, its structures).
    pub whole: &'a Line,
    /// The wire types.
    pub library: &'a ohl_cables::Library,
    /// Every weather case (those of the final conditions among them).
    pub weather: &'a [WeatherCase],
    /// The names of the weather cases taken.
    pub cases: &'a [String],
    /// The conditions of the wires taken.
    pub conditions: &'a [WireCondition],
    /// The sections taken (none: every one): the wire points one of them
    /// is held at.
    pub sections: Option<&'a BTreeSet<String>>,
    /// What to say of the solve besides (local conditions taken or not).
    pub notes: &'a [String],
}

/// One wire point of a structure in one weather case and condition.
#[derive(Debug, Clone, PartialEq)]
pub struct SpanRow {
    /// The structure.
    pub structure: String,
    /// The weather case.
    pub case: String,
    /// The condition of the wires.
    pub condition: WireCondition,
    /// The wire sets held there (a dead end's back and ahead ones
    /// together).
    pub sets: Vec<u32>,
    /// Their circuits.
    pub circuit: String,
    /// Their phases.
    pub phase: String,
    /// The structures at the other ends of the back spans.
    pub back_to: String,
    /// Those of the ahead spans.
    pub ahead_to: String,
    /// The wind span's part of the back spans, m.
    pub wind_back: f64,
    /// Of the ahead spans, m.
    pub wind_ahead: f64,
    /// The wind span, m.
    pub wind: f64,
    /// The weight span (none: no wire load found).
    pub weight: Option<Weight>,
}

/// A weight span, m: `back + ahead + rest = total`, for the least and for
/// the largest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Weight {
    /// The back spans' part.
    pub back: f64,
    /// The ahead spans' part.
    pub ahead: f64,
    /// What no span carries, least and largest.
    pub rest: [f64; 2],
    /// The whole, least and largest.
    pub total: [f64; 2],
}

/// A value with the row giving it (its place in [`WindWeight::rows`]).
pub type Governing = Option<(f64, usize)>;

/// A structure over every row of it.
#[derive(Debug, Clone, PartialEq)]
pub struct StructureSpans {
    /// The structure.
    pub structure: String,
    /// Its type.
    pub structure_type: String,
    /// Where it stands.
    pub position: Point,
    /// The largest wind span.
    pub wind: Governing,
    /// The least weight span.
    pub least: Governing,
    /// The largest weight span.
    pub largest: Governing,
}

/// The wind and weight spans.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WindWeight {
    /// Every wire point in every case and condition, by structure in the
    /// line's order.
    pub rows: Vec<SpanRow>,
    /// The structures.
    pub structures: Vec<StructureSpans>,
    /// The weather cases taken.
    pub cases: Vec<String>,
    /// The conditions taken.
    pub conditions: Vec<WireCondition>,
    /// What did not solve, with its case.
    pub failed: Vec<String>,
    /// Stopped before every case was made.
    pub stopped: bool,
    /// What the solves say.
    pub notes: Vec<String>,
}

/// `line` with every structure taking every load case (its groups say in
/// which load cases a structure is checked: the spans are asked of all).
fn every_structure(line: &Line) -> Line {
    let mut l = line.clone();
    l.structure_groups.clear();
    l.structure_loads.type_load_cases.clear();
    for s in &mut l.structures {
        s.load_cases.clear();
        s.no_load_cases = false;
    }
    l
}

/// The row of position `p` of structure `id`.
fn row(
    line: &Line,
    sides: &Sides<'_>,
    id: &str,
    case: &str,
    condition: WireCondition,
    p: &PositionSpans<'_>,
) -> SpanRow {
    let ahead = |section: &str, span: usize| -> (bool, Option<&str>) {
        let other = line
            .section_by_id(section)
            .and_then(|s| other_end(&s.points, span, id));
        (other.is_none_or(|o| sides.is_ahead(id, o)), other)
    };
    let (mut to, mut wind) = ([Vec::new(), Vec::new()], [0.0; 2]);
    for x in &p.wind {
        let (on, other) = ahead(x.section, x.span);
        wind[usize::from(on)] += x.metres;
        to[usize::from(on)].extend(other);
    }
    let weight = p.weight.first().map(|w| {
        let mut parts = [0.0; 2];
        for x in &w.parts {
            parts[usize::from(ahead(x.section, x.span).0)] += x.metres;
        }
        Weight {
            back: parts[0],
            ahead: parts[1],
            rest: w.rest,
            total: w.total,
        }
    });
    let sections = || p.wind.iter().filter_map(|x| line.section_by_id(x.section));
    SpanRow {
        structure: id.to_owned(),
        case: case.to_owned(),
        condition,
        sets: p.sets.clone(),
        circuit: joined(sections().map(|s| s.circuit_name.as_str())),
        phase: joined(sections().map(|s| s.phase_label.as_str())),
        back_to: joined(to[0].iter().copied()),
        ahead_to: joined(to[1].iter().copied()),
        wind_back: wind[0],
        wind_ahead: wind[1],
        wind: p.wind_span,
        weight,
    }
}

/// The wind and weight spans of `inp`.
///
/// Expected cost: one solve of the line (and its structure loads) per
/// weather case and condition, those side by side on `run`'s threads;
/// `run.progress` counts them.
pub fn wind_weight(inp: &Inputs<'_>, run: &Run<'_>) -> WindWeight {
    let line = every_structure(inp.line);
    let sides = Sides::of(inp.whole);
    let solves: Vec<(&String, WireCondition)> = inp
        .cases
        .iter()
        .flat_map(|c| inp.conditions.iter().map(move |k| (c, *k)))
        .collect();
    let stopped = || run.cancel.as_ref().is_some_and(|c| c.is_cancelled());
    let budget = {
        let b = ohl_loads::default_budget();
        match &run.cancel {
            Some(c) => b.cancel_token(c.clone()),
            None => b,
        }
    };
    type One = Result<
        (
            Vec<SpanRow>,
            Vec<String>,
            Vec<String>,
            ohl_loads::own_pull::OwnPull,
        ),
        String,
    >;
    let made: Vec<Option<One>> = ohl_construction::parallel(
        &solves,
        run.threads,
        &|f| ohl_line::lookups::indexed(&line, Some(inp.library), f),
        &|&(name, condition)| {
            if stopped() {
                return None;
            }
            let case = LoadCase {
                condition,
                ..LoadCase::from_weather(name)
            };
            let loads = match ohl_loads::structure_loads(
                &line,
                inp.library,
                inp.weather,
                std::slice::from_ref(&case),
                &budget,
            ) {
                Ok(l) => l,
                Err(e) => return Some(Err(format!("{name}, wires {}: {e}", condition.words()))),
            };
            let mut rows = Vec::new();
            each_position(&line, &loads, |_, id, positions| {
                for p in positions {
                    let taken = inp
                        .sections
                        .is_none_or(|on| p.wind.iter().any(|x| on.contains(x.section)));
                    if taken {
                        rows.push(row(&line, &sides, id, name, condition, p));
                    }
                }
            });
            // What did not solve: of a part of the line, only what is
            // missing at the wire points taken.
            let held: BTreeSet<&str> = rows.iter().map(|r| r.structure.as_str()).collect();
            let mut failed: Vec<String> = Vec::new();
            for l in &loads {
                let words: Vec<String> = match inp.sections {
                    None => l.failed.clone(),
                    Some(_) => l
                        .missing
                        .iter()
                        .filter(|m| held.contains(m.structure.as_str()))
                        .map(|m| format!("at {}: {}", m.structure, m.describe()))
                        .collect(),
                };
                failed.extend(
                    words
                        .into_iter()
                        .map(|w| format!("{name}, wires {}: {w}", condition.words())),
                );
            }
            let notes = loads.iter().flat_map(|l| l.notes.clone()).collect();
            let mut own_pull = ohl_loads::own_pull::OwnPull::default();
            loads.iter().for_each(|l| own_pull.merge(&l.own_pull));
            Some(Ok((rows, failed, notes, own_pull)))
        },
        run.progress,
    );
    let mut out = WindWeight {
        cases: inp.cases.to_vec(),
        conditions: inp.conditions.to_vec(),
        notes: inp.notes.to_vec(),
        ..WindWeight::default()
    };
    ohl_clearance::solve_notes::add(
        &mut out.notes,
        ohl_clearance::solve_notes::of(
            inp.line,
            Some(inp.library),
            [],
            ohl_clearance::solve_notes::Check::FORCES,
        ),
    );
    // The jumpers' estimated loads in the words of the weight spans, in place
    // of those of the structure loads.
    let estimate = ohl_loads::jumper_notes::estimate_note(&line, &|_| true);
    let taken = |s: &str, _: &str| inp.sections.is_none_or(|on| on.contains(s));
    let of = ohl_loads::jumper_notes::Computed::Spans;
    ohl_clearance::solve_notes::add(
        &mut out.notes,
        ohl_loads::jumper_notes::wire_note(&line, of, &taken),
    );
    let mut own_pull = ohl_loads::own_pull::OwnPull::default();
    for m in made {
        match m {
            None => out.stopped = true,
            Some(Err(e)) => out.failed.push(e),
            Some(Ok((rows, failed, notes, of_run))) => {
                own_pull.merge(&of_run);
                out.rows.extend(rows);
                out.failed.extend(failed);
                let notes = (notes.into_iter())
                    .filter(|n| Some(n) != estimate.as_ref() && !ohl_loads::own_pull::is_note(n));
                ohl_clearance::solve_notes::add(&mut out.notes, notes);
            }
        }
    }
    // The jumpers whose own pull is missing at the structures taken, once.
    let on: BTreeSet<&str> = out.rows.iter().map(|r| r.structure.as_str()).collect();
    let at = |s: &str| inp.sections.is_none() || on.contains(s);
    let of = ohl_loads::own_pull::Of::Loads;
    let missing = ohl_loads::own_pull::notes(&line, &own_pull, of, &at);
    ohl_clearance::solve_notes::add(&mut out.notes, missing);
    out.stopped |= stopped();
    // By structure in the line's order, then as solved.
    let place: std::collections::HashMap<&str, usize> = inp
        .whole
        .structures
        .iter()
        .enumerate()
        .map(|(k, s)| (s.id.as_str(), k))
        .collect();
    out.rows
        .sort_by_key(|r| place.get(r.structure.as_str()).copied());
    out.structures = structures(inp.whole, &out.rows);
    out
}

/// Each structure over its rows (`rows` in the structures' order).
fn structures(line: &Line, rows: &[SpanRow]) -> Vec<StructureSpans> {
    let mut out: Vec<StructureSpans> = Vec::new();
    for (k, r) in rows.iter().enumerate() {
        if out.last().is_none_or(|s| s.structure != r.structure) {
            let Some(s) = line.structure(&r.structure) else {
                continue;
            };
            out.push(StructureSpans {
                structure: s.id.clone(),
                structure_type: s.structure_type.clone().unwrap_or_default(),
                position: s.position,
                wind: None,
                least: None,
                largest: None,
            });
        }
        let Some(s) = out.last_mut() else { continue };
        let more = |e: &mut Governing, v: f64| {
            if e.is_none_or(|(b, _)| v > b) {
                *e = Some((v, k));
            }
        };
        more(&mut s.wind, r.wind);
        if let Some(w) = r.weight {
            more(&mut s.largest, w.total[1]);
            if s.least.is_none_or(|(b, _)| w.total[0] < b) {
                s.least = Some((w.total[0], k));
            }
        }
    }
    out
}

/// The conditions in words: `as strung, after creep`.
fn conditions_words(c: &[WireCondition]) -> String {
    c.iter().map(|c| c.words()).collect::<Vec<_>>().join("; ")
}

/// How the spans are defined.
pub fn definitions(w: &WindWeight) -> Vec<String> {
    vec![
        format!(
            "Weather cases: {}. Wires: {}. Every section by finite elements, the structures \
             rigid, factors 1, no wire broken: the loads of Checks › Structure loads for these \
             cases.",
            w.cases.join(", "),
            conditions_words(&w.conditions)
        ),
        "Wind span: half the horizontal distance to the structure at the other end of each span \
         held at the wire point, times the span's local wind factor where it has one. Total = \
         back + ahead."
            .into(),
        "Weight span: the vertical load of the wires on the wire point, as solved (without the \
         weight of its strings), over the load per metre of the span it comes from: the wire's \
         weight with its ice in that case. Below 0 the wires pull up."
            .into(),
        "Other: what no span carries (jumpers, hanging weights, the weight assumed of a tension \
         string given without one), as metres of span. Back + ahead + other = total. Where the \
         spans at a wire point have different loads per metre (ice on one of them only, another \
         wire type), it is taken over the largest and over the smallest of them: the least and \
         the largest total are then both given."
            .into(),
        "Back and ahead: along the first alignment the structure stands on (on none: along its \
         own axis), whatever the order of a section's points. A dead end's back and ahead wires \
         joined by a jumper are one wire point."
            .into(),
        "The largest wind span and the least and the largest weight span of a structure are the \
         values its usage compares with its type's allowable spans (Checks › Structure loads) \
         in the same cases. A row in red: the least weight span is below 0."
            .into(),
    ]
}

/// What is not on the safe side.
pub fn not_safe(w: &WindWeight) -> Vec<String> {
    let mut out = Vec::new();
    if w.stopped {
        out.push(
            "NOT CHECKED — stopped before every weather case was made: the cases missing are not \
             in the tables, and one of them can govern. Safe: make the report again and let it \
             finish."
                .to_owned(),
        );
    }
    out.extend(w.failed.iter().map(|f| {
        format!(
            "NOT CHECKED — not solved: {f}. Left out: the load of its wires, so the weight spans \
             it should be part of. Safe: correct the section (Setup › Model check) and make the \
             report again."
        )
    }));
    out.push(
        "NOT ON THE SAFE SIDE — only the weather cases and conditions named here, every wire \
         whole and no load factor. Left out: every other one, broken wires and ice on some spans \
         only. Why it can be unsafe: the least weight span (uplift) is often the one of the \
         coldest case, the largest of a case with ice, and a structure can govern in a load case \
         with a broken wire. Safe: take every weather case, and check the structures in all their \
         load cases (Checks › Structure loads), which use the least and the largest of each."
            .to_owned(),
    );
    out.extend(w.notes.iter().filter(|n| crate::warns(n)).cloned());
    out
}

/// What it holds, in one line, with how many notes below are not on the
/// safe side.
pub fn verdict(w: &WindWeight) -> String {
    crate::head_line(&in_words(w), &not_safe(w))
}

/// What it holds, without its notes.
fn in_words(w: &WindWeight) -> String {
    let up = w
        .structures
        .iter()
        .filter(|s| s.least.is_some_and(|(v, _)| v < 0.0))
        .count();
    format!(
        "{} structures, {} weather cases, {} condition(s) of the wires; {}{}{}.",
        w.structures.len(),
        w.cases.len(),
        w.conditions.len(),
        match up {
            0 => "no weight span below 0".to_owned(),
            n => format!("{n} structure(s) with a weight span below 0"),
        },
        if w.failed.is_empty() {
            String::new()
        } else {
            format!("; {} not solved", w.failed.len())
        },
        if w.stopped { "; stopped" } else { "" }
    )
}

/// How it is judged: nothing in it has a limit; what did not solve is not
/// checked.
pub fn judged(w: &WindWeight) -> Judgement {
    Judgement::of(false, false, not_safe(w))
}

/// The flag of a least weight span below 0: the wires lift there (no limit
/// is compared).
fn uplift(least: Option<f64>) -> Flag {
    if least.is_some_and(|v| v < 0.0) {
        Flag::Note("uplift")
    } else {
        Flag::None
    }
}

/// The structures' table.
pub fn structures_table(w: &WindWeight) -> Table {
    let mut t = Table::new(vec![
        Column::text("Structure"),
        Column::text("Type"),
        Column::num("Largest wind span (m)"),
        Column::text("At"),
        Column::text("In"),
        Column::num("Least weight span (m)"),
        Column::text("At"),
        Column::text("In"),
        Column::num("Largest weight span (m)"),
        Column::text("At"),
        Column::text("In"),
    ]);
    for s in &w.structures {
        let mut cells = vec![s.structure.clone(), s.structure_type.clone()];
        for g in [s.wind, s.least, s.largest] {
            cells.push(opt(g.map(|g| g.0), 2));
            let r = g.and_then(|g| w.rows.get(g.1));
            cells.push(r.map_or(String::new(), wire_words));
            cells.push(r.map_or(String::new(), |r| {
                format!("{}, {}", r.case, r.condition.words())
            }));
        }
        t.row_flagged(cells, uplift(s.least.map(|g| g.0)));
    }
    t
}

/// Which wire point a row is of.
fn wire_words(r: &SpanRow) -> String {
    format!("{} {} (set {})", r.circuit, r.phase, sets_words(&r.sets))
        .trim_start()
        .to_owned()
}

/// `1, 4`.
fn sets_words(sets: &[u32]) -> String {
    sets.iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Every wire point in every case and condition.
pub fn table(w: &WindWeight) -> Table {
    let mut t = Table::new(vec![
        Column::text("Structure"),
        Column::text("Circuit"),
        Column::text("Phase"),
        Column::text("Wire set"),
        Column::text("Back to"),
        Column::text("Ahead to"),
        Column::text("Weather case"),
        Column::text("Wires"),
        Column::num("Wind span back (m)"),
        Column::num("Wind span ahead (m)"),
        Column::num("Wind span (m)"),
        Column::num("Weight span back (m)"),
        Column::num("Weight span ahead (m)"),
        Column::num("Other, least (m)"),
        Column::num("Other, largest (m)"),
        Column::num("Weight span, least (m)"),
        Column::num("Weight span, largest (m)"),
    ]);
    for r in &w.rows {
        let x = r.weight;
        t.row_flagged(
            vec![
                r.structure.clone(),
                r.circuit.clone(),
                r.phase.clone(),
                sets_words(&r.sets),
                r.back_to.clone(),
                r.ahead_to.clone(),
                r.case.clone(),
                r.condition.words().to_owned(),
                fmt(r.wind_back, 2),
                fmt(r.wind_ahead, 2),
                fmt(r.wind, 2),
                opt(x.map(|x| x.back), 2),
                opt(x.map(|x| x.ahead), 2),
                opt(x.map(|x| x.rest[0]), 2),
                opt(x.map(|x| x.rest[1]), 2),
                opt(x.map(|x| x.total[0]), 2),
                opt(x.map(|x| x.total[1]), 2),
            ],
            uplift(x.map(|x| x.total[0])),
        );
    }
    t
}

/// The report of `w`.
pub fn report(w: &WindWeight, title: &str, date: &str) -> Report {
    let mut d = Document::new("Wind and weight spans", title, date);
    let not_safe = not_safe(w);
    let mut notes = definitions(w);
    notes.extend(w.notes.iter().filter(|n| !crate::warns(n)).cloned());
    d.h2("What it holds");
    crate::head(&mut d, judged(w), verdict(w), &not_safe);
    d.list(notes.clone());
    d.h2("Structures: the largest and the least");
    let structures = structures_table(w);
    d.table(structures.clone());
    d.h2("Every wire point");
    let table = table(w);
    d.table(table.clone());
    Report {
        document: d,
        table,
        others: vec![("structures", structures.into())],
        layers: Some(gis::span_layers(w).into()),
        verdict: verdict(w),
        not_safe,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::example;

    /// The example's every case, as strung and after creep.
    fn made() -> (Line, WindWeight, Vec<ohl_loads::CaseLoads>) {
        let (line, library, cases) = example();
        let names: Vec<String> = cases.iter().map(|c| c.name.clone()).collect();
        let conditions = [WireCondition::Initial, WireCondition::Creep];
        let w = wind_weight(
            &Inputs {
                line: &line,
                whole: &line,
                library: &library,
                weather: &cases,
                cases: &names,
                conditions: &conditions,
                sections: None,
                notes: &[],
            },
            &Run {
                threads: 4,
                ..Run::default()
            },
        );
        let all: Vec<LoadCase> = names.iter().map(|n| LoadCase::from_weather(n)).collect();
        let loads = ohl_loads::structure_loads(
            &every_structure(&line),
            &library,
            &cases,
            &all,
            &ohl_loads::default_budget(),
        )
        .unwrap();
        (line, w, loads)
    }

    /// The clamps with an estimated jumper, in the words of the weight spans
    /// and not again in those of the structure loads.
    #[test]
    fn the_estimated_jumpers_are_said_once() {
        let (_, w, _) = made();
        let said: Vec<&String> = (w.notes.iter())
            .filter(|n| n.contains("loads on the") && n.contains("are estimated"))
            .collect();
        assert_eq!(said.len(), 1, "{said:#?}");
        assert!(
            said[0].contains("the weight spans at the clamps below")
                && said[0].contains("T3 set 1 (J-T3-branch)"),
            "{said:?}"
        );
        assert!(not_safe(&w).contains(said[0]));
    }

    /// Back, ahead and what no span carries add up to the whole, the wind
    /// span is half of each span beside the structure, and the largest and
    /// the least are those the structure usage compares with the allowable
    /// spans, bit for bit.
    #[test]
    fn the_parts_add_up_to_what_the_usage_takes() {
        let (line, w, loads) = made();
        assert!(w.failed.is_empty(), "{:?}", w.failed);
        assert!(!w.stopped && w.rows.len() > line.structures.len());
        let mut others = 0;
        for r in &w.rows {
            assert!((r.wind_back + r.wind_ahead - r.wind).abs() < 1e-9, "{r:?}");
            let x = r.weight.expect("a wire load");
            for k in 0..2 {
                let sum = x.back + x.ahead + x.rest[k];
                assert!((sum - x.total[k]).abs() < 1e-6, "{r:?}");
            }
            others += usize::from(x.rest[1].abs() > 0.01);
        }
        assert!(others > 0, "the example's jumpers");
        let types = ohl_structures::StructureLibrary::default();
        let (_, library, cases) = example();
        let usage =
            ohl_loads::capacity::usage(&every_structure(&line), &types, &library, &cases, &loads);
        let mut seen = 0;
        for (c, l) in usage.iter().zip(&loads) {
            for s in &c.structures {
                let rows = || {
                    w.rows.iter().filter(|r| {
                        r.structure == s.structure
                            && r.case == l.case.weather
                            && r.condition == WireCondition::Initial
                    })
                };
                let wind = rows().map(|r| r.wind).fold(0.0, f64::max);
                assert_eq!(wind, s.wind_span);
                let totals = || rows().filter_map(|r| r.weight).map(|x| x.total);
                let least = totals().map(|t| t[0]).fold(f64::INFINITY, f64::min);
                let most = totals().map(|t| t[1]).fold(f64::NEG_INFINITY, f64::max);
                assert_eq!(s.weight_span, Some([least, most]), "{}", s.structure);
                seen += 1;
            }
        }
        assert!(seen > 10);
    }

    /// The middle structure of the example by hand: half of the distances
    /// to the structures before and after it; back is the one before.
    #[test]
    fn the_wind_span_by_hand() {
        let (line, w, _) = made();
        let run: Vec<String> = line.alignment_views()[0].run().cloned().collect();
        let at = |k: usize| line.structure(&run[k]).unwrap().position;
        let far = |a: Point, b: Point| (b[0] - a[0]).hypot(b[1] - a[1]) / 2.0;
        let r = w
            .rows
            .iter()
            .find(|r| r.structure == run[1] && r.back_to == run[0] && r.ahead_to == run[2])
            .expect("a wire through the second structure");
        // (The wire points stand on the arms: about the structures' own
        // distance.)
        assert!((r.wind_back - far(at(0), at(1))).abs() < 0.05 * r.wind_back);
        assert!((r.wind_ahead - far(at(1), at(2))).abs() < 0.05 * r.wind_ahead);
    }

    /// Its page, its tables, its points; only the sections taken.
    #[test]
    fn the_report_and_its_scope() {
        let (line, w, _) = made();
        let r = report(&w, "Example", "2026-12-25");
        assert_eq!(r.table.rows.len(), w.rows.len());
        assert_eq!(r.others[0].1.len(), w.structures.len());
        let html = r.document.html();
        assert!(html.contains("Back + ahead + other = total"));
        assert!(html.contains("NOT ON THE SAFE SIDE"));
        assert_eq!(
            r.layers.unwrap().get()[0].layer.features.len(),
            w.structures.len()
        );
        let (_, library, cases) = example();
        let one: BTreeSet<String> = [line.sections[0].id.clone()].into();
        let names = [cases[0].name.clone()];
        let part = wind_weight(
            &Inputs {
                line: &line,
                whole: &line,
                library: &library,
                weather: &cases,
                cases: &names,
                conditions: &[WireCondition::Initial],
                sections: Some(&one),
                notes: &[],
            },
            &Run::default(),
        );
        let held: BTreeSet<&str> = line.sections[0]
            .points
            .iter()
            .map(|p| p.structure.as_str())
            .collect();
        assert!(!part.rows.is_empty());
        for r in &part.rows {
            assert!(held.contains(r.structure.as_str()));
            // The same numbers as with the whole line.
            assert!(w.rows.contains(r));
        }
    }
}
