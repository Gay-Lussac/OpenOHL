// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The structure loads of a line whose routes carry parameters of their own
//! (roadmap O17, C3's question 10; `docs/theory/route-parameters.md`): the
//! structures where a section of several sets hangs computed again under each
//! of them, the worst kept and its set named. One copy for OHL-Design, the
//! command line and the server's scoped checks (2026-12-24: before, only
//! OHL-Design did, and the others took the first route's set).

use std::collections::{BTreeMap, BTreeSet};

use crate::capacity::{CaseUsage, StructureUsage, marks};
use crate::{AttachmentLoad, CaseLoads};

/// The structure loads' envelope over the parameter sets (C3's question
/// 10, the safe side): per set a section may be under but is not drawn
/// with, the set in words, the line preferring it
/// ([`ohl_line::Line::preferring`]) and the structures where a section
/// taken otherwise there hangs — computed again under it, the worst
/// kept ([`keep_worst`]). None: one set for every section.
pub fn load_variants(line: &ohl_line::Line) -> Vec<(String, ohl_line::Line, BTreeSet<String>)> {
    if !line.has_route_parameters() {
        return Vec::new();
    }
    let sets = line.parameter_sets();
    if sets.is_trivial() {
        return Vec::new();
    }
    let mut out = Vec::new();
    // C3's question 26: the structures on routes whose library sets hold
    // different versions of their type or insulators, under each.
    let versions: Vec<(String, BTreeSet<usize>)> = if line.route_libraries.resolved.is_empty() {
        Vec::new()
    } else {
        line.structures_of_several_versions(&line.structure_routes())
            .into_iter()
            .map(|(k, s)| (line.structures[k].id.clone(), s))
            .collect()
    };
    for i in 0..sets.sets.len() {
        let library = sets.sets[i].0.library;
        let structures: Vec<&String> = versions
            .iter()
            .filter(|(_, s)| s.contains(&library))
            .map(|(id, _)| id)
            .collect();
        if structures.is_empty()
            && !(0..line.sections.len()).any(|k| sets.own[k].contains(&i) && sets.governing(k) != i)
        {
            continue;
        }
        let variant = line.preferring(&sets, i);
        let theirs = variant.parameter_sets();
        let mut at: BTreeSet<String> = (0..line.sections.len())
            .filter(|&k| theirs.sets[theirs.governing(k)].0 != sets.sets[sets.governing(k)].0)
            .flat_map(|k| crate::section_structures(line, &line.sections[k].id))
            .collect();
        at.extend(structures.into_iter().cloned());
        if !at.is_empty() {
            out.push((sets.words(i), variant, at));
        }
    }
    out
}

/// What the structure loads say of a line whose routes carry parameters
/// of their own: each section under its routes' parameters; the
/// structures computed again under each other set of their sections, the
/// larger usage kept ([`load_variants`]); where several sections on
/// routes of different parameters hang at one structure, that each set is
/// taken for all of them at once — NOT ON THE SAFE SIDE, with what is left
/// out, why it can be unsafe and what makes it safe. None: one set.
///
/// C3's question 16: with the NOT ON THE SAFE SIDE notes of the routes'
/// library sets ([`ohl_line::Line::route_library_notes`]).
pub fn loads_note(line: &ohl_line::Line) -> Option<String> {
    let libraries = line.route_library_notes();
    let parameters = parameters_loads_note(line);
    if libraries.is_empty() {
        return parameters;
    }
    let mut out: Vec<String> = parameters.into_iter().collect();
    out.extend(libraries);
    Some(out.join("\n"))
}

/// [`loads_note`] of the parameter sets alone.
fn parameters_loads_note(line: &ohl_line::Line) -> Option<String> {
    if !line.has_route_parameters() {
        return None;
    }
    let sets = line.parameter_sets();
    if sets.is_trivial() {
        return None;
    }
    let head = format!(
        "Parameters per route: the structure loads with each section under its routes' \
         parameters ({} sets: {}).",
        sets.sets.len(),
        (0..sets.sets.len())
            .map(|i| sets.words(i))
            .collect::<Vec<_>>()
            .join("; ")
    );
    let mut again: BTreeSet<String> = Default::default();
    for (_, _, at) in load_variants(line) {
        again.extend(at);
    }
    if again.is_empty() {
        return Some(head);
    }
    let again: Vec<String> = again.into_iter().collect();
    let mut out = format!(
        "{head} {} structure(s) where a section on routes of different parameters hangs \
         computed again under each other set of their sections (every such section under \
         it), the worse kept with its loads and named in the structure's notes (the \
         safe side): {}.",
        again.len(),
        list(&again)
    );
    if let Some(mixed) = mixed_sets_note(line, &|_| true) {
        out.push(' ');
        out.push_str(&mixed);
    }
    Some(out)
}

/// NOT ON THE SAFE SIDE: the structures `on` says where several sections on
/// routes of different parameters hang, each set taken for all of them at
/// once. None: no such structure.
pub fn mixed_sets_note(line: &ohl_line::Line, on: &dyn Fn(&str) -> bool) -> Option<String> {
    let sets = line.parameter_sets();
    let mut several: BTreeMap<&str, usize> = BTreeMap::new();
    for (k, s) in line.sections.iter().enumerate() {
        if sets.own[k].len() < 2 {
            continue;
        }
        let at: BTreeSet<&str> = s.points.iter().map(|p| p.structure.as_str()).collect();
        for t in at {
            *several.entry(t).or_default() += 1;
        }
    }
    let mixed: Vec<String> = several
        .into_iter()
        .filter(|(t, n)| *n >= 2 && on(t))
        .map(|(t, _)| t.to_owned())
        .collect();
    (!mixed.is_empty()).then(|| {
        format!(
            "NOT ON THE SAFE SIDE: at {} structure(s) several sections on routes of different \
                parameters hang ({}); each set is taken for all of them at once — what is left \
                out: one of them under one route's parameters and another under another's at the \
                same time; why it can be unsafe: their wires may each pull hardest under a \
                different route's parameters, and their loads on the structure add up; what makes \
                it safe: the same parameters on the routes sharing those structures (Project › \
                Criteria › Parameters per route).",
            mixed.len(),
            list(&mixed)
        )
    })
}

/// The first ten of `names`.
fn list(names: &[String]) -> String {
    let mut first: Vec<&str> = names.iter().take(10).map(String::as_str).collect();
    if names.len() > 10 {
        first.push("…");
    }
    first.join(", ")
}

/// The largest factored load of a structure's points, its resultant, N, and
/// the point.
fn largest<'a>(loads: &'a [AttachmentLoad], structure: &str) -> Option<(f64, &'a str)> {
    loads
        .iter()
        .filter(|l| l.structure == structure)
        .map(|l| {
            let [a, b, c] = l.factored;
            ((a * a + b * b + c * c).sqrt(), l.point.as_str())
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
}

/// The largest factored load by size per component over a structure's points.
fn components(loads: &[AttachmentLoad], structure: &str) -> [f64; 3] {
    loads
        .iter()
        .filter(|l| l.structure == structure)
        .fold([0.0; 3], |m, l| {
            std::array::from_fn(|k| f64::max(m[k], l.factored[k].abs()))
        })
}

/// Into `loads` and their `usage` those of the structures `at` computed again
/// under `words` (`other`, `other_usage`), per load case and structure the
/// worse of the two kept with its loads and named:
///
/// - the larger **usage**, where one of them has one;
/// - else (nothing to compare with the structure's capacity) the larger
///   **load**: the largest resultant at a point. A component larger under the
///   other set is then said, NOT ON THE SAFE SIDE, with its value.
///
/// What either could not compute is said of the one kept too: a wire not
/// solved, a note that marks something left out.
pub fn keep_worst(
    loads: &mut [CaseLoads],
    usage: &mut [CaseUsage],
    other: &[CaseLoads],
    other_usage: Vec<CaseUsage>,
    at: &BTreeSet<String>,
    words: &str,
) {
    use ohl_structures_fe::check::usage_order;
    let used = |s: &StructureUsage| s.governing().map(|c| c.usage);
    let show = |u: Option<f64>| u.map_or("none".to_owned(), |u| format!("{u:.2}"));
    // (case, structure) taken from `other`.
    let mut taken: BTreeSet<(String, String)> = BTreeSet::new();
    for case in other_usage {
        let Some(mine) = usage.iter_mut().find(|c| c.case == case.case) else {
            continue;
        };
        let of = |all: &'_ [CaseLoads]| {
            all.iter()
                .find(|c| c.case.name == case.case)
                .map(|c| c.loads.clone())
                .unwrap_or_default()
        };
        let (own_loads, their_loads) = (of(loads), of(other));
        for mut theirs in case.structures {
            let id = theirs.structure.clone();
            if !at.contains(&id) {
                continue;
            }
            let Some(ours) = mine.structures.iter_mut().find(|b| b.structure == id) else {
                continue;
            };
            let (a, b) = (used(&theirs), used(ours));
            let (their_load, own_load) = (largest(&their_loads, &id), largest(&own_loads, &id));
            let newtons = |l: Option<(f64, &str)>| l.map_or(0.0, |l| l.0);
            let (worse, by_load) = match (a, b) {
                (Some(a), Some(b)) => (usage_order(a, b).is_gt(), false),
                (Some(_), None) => (true, false),
                (None, Some(_)) => (false, false),
                (None, None) => (newtons(their_load) > newtons(own_load), true),
            };
            if worse {
                std::mem::swap(&mut theirs, ours);
                taken.insert((case.case.clone(), id.clone()));
            }
            // (`theirs` is now the one not kept.)
            let kept = |l: Option<(f64, &str)>| {
                l.map_or("none".to_owned(), |(n, p)| {
                    format!(
                        "{:.2} kN at {}",
                        n / 1000.0,
                        if p.is_empty() { "the body" } else { p }
                    )
                })
            };
            let what = match (worse, by_load) {
                (true, false) => format!(
                    "under {words} — the larger usage, kept (under its sections' own sets: {}; \
                        the safe side)",
                    show(b)
                ),
                (false, false) => {
                    format!(
                        "also computed under {words} — usage {}, not larger",
                        show(a)
                    )
                }
                (true, true) => format!(
                    "under {words} — the larger load, {}, kept (under its sections' own sets: {}; \
                        the safe side)",
                    kept(their_load),
                    kept(own_load)
                ),
                (false, true) => format!(
                    "also computed under {words} — largest load {}, not larger",
                    kept(their_load)
                ),
            };
            ours.notes.push(format!("Parameters per route: {what}"));
            if by_load {
                let (k, l) = if worse {
                    (&their_loads, &own_loads)
                } else {
                    (&own_loads, &their_loads)
                };
                let (k, l) = (components(k, &id), components(l, &id));
                let more: Vec<String> = ["transverse", "longitudinal", "vertical"]
                    .iter()
                    .enumerate()
                    .filter(|&(i, _)| l[i] > k[i] * (1.0 + 1e-9))
                    .map(|(i, n)| {
                        format!(
                            "{n} {:.2} kN instead of {:.2} kN",
                            l[i] / 1000.0,
                            k[i] / 1000.0
                        )
                    })
                    .collect();
                if !more.is_empty() {
                    ours.notes.push(format!(
                        "NOT ON THE SAFE SIDE: with the other of the two sets a component of the \
                            load is larger ({}), and nothing says which one the structure withstands \
                            less. Safe: a structure type with its allowable loads, model or pole, so \
                            that the usage decides",
                        more.join(", ")
                    ));
                    ours.noted += 1;
                }
            }
            // What the one not kept leaves out.
            for m in theirs.missing {
                if !ours.missing.contains(&m) {
                    ours.missing.push(m);
                }
            }
            for n in theirs.notes.into_iter().filter(|n| marks(n)) {
                if !ours.notes.contains(&n) {
                    ours.notes.push(n);
                    ours.noted += 1;
                }
            }
            for c in theirs.unknown_cases {
                if !ours.unknown_cases.contains(&c) {
                    ours.unknown_cases.push(c);
                }
            }
        }
    }
    // The loads of the structures taken from `other`.
    for c in loads.iter_mut() {
        let Some(t) = other.iter().find(|t| t.case.name == c.case.name) else {
            continue;
        };
        for m in t.missing.iter().filter(|m| at.contains(&m.structure)) {
            if !c.missing.contains(m) {
                c.missing.push(m.clone());
            }
        }
        let from: BTreeSet<&str> = taken
            .iter()
            .filter(|(case, _)| *case == c.case.name)
            .map(|(_, s)| s.as_str())
            .collect();
        if from.is_empty() {
            continue;
        }
        swap_loads(&mut c.loads, &t.loads, &from);
        for b in &mut c.broken_each {
            if let Some(tb) = t.broken_each.iter().find(|x| x.span == b.span) {
                swap_loads(&mut b.loads, &tb.loads, &from);
            }
        }
        if let (Some(l), Some(tl)) = (c.level.as_mut(), t.level.as_ref()) {
            swap_loads(&mut l.rigid, &tl.rigid, &from);
            swap_loads(&mut l.flexible, &tl.flexible, &from);
        }
        c.notes.push(format!(
            "Parameters per route: the loads of {} structure(s) under {words}, where they are the \
                worse (the safe side): {}",
            from.len(),
            from.into_iter().collect::<Vec<_>>().join(", ")
        ));
    }
}

/// `mine` with the loads at structures `from` taken from `theirs` (in
/// place of the first of each structure's).
fn swap_loads(mine: &mut Vec<AttachmentLoad>, theirs: &[AttachmentLoad], from: &BTreeSet<&str>) {
    let mut out = Vec::with_capacity(mine.len());
    let mut done: BTreeSet<&str> = Default::default();
    for l in mine.drain(..) {
        let s = l.structure.as_str();
        if !from.contains(s) {
            out.push(l);
            continue;
        }
        if let Some(&s) = from.get(s)
            && done.insert(s)
        {
            out.extend(theirs.iter().filter(|t| t.structure == s).cloned());
        }
    }
    for &s in from {
        if !done.contains(s) {
            out.extend(theirs.iter().filter(|t| t.structure == s).cloned());
        }
    }
    *mine = out;
}
