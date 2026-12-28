// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The structure loads of a line whose routes carry parameters of their own
//! (roadmap O17, C3's question 10; `docs/theory/route-parameters.md`): the
//! structures where a section of several sets hangs computed again under each
//! of them, the worst kept and its set named. One copy for OHL-Design, the
//! command line and the server's scoped checks (2026-12-24: before, only
//! OHL-Design did, and the others took the first route's set). Each section
//! at a tower under a set of its own: [`crate::each_set`].

use std::collections::BTreeSet;

use crate::capacity::{CaseUsage, StructureUsage, marks};
use crate::{AttachmentLoad, BrokenLoads, CaseLoads, FlexibleLoads};

/// The structure loads' envelope over the parameter sets (C3's question
/// 10, the safe side): per set a section may be under but is not drawn
/// with, the set in words, the line preferring it
/// ([`ohl_line::Line::preferring`]) and the structures where a section
/// taken otherwise there hangs, or a jumper so taken puts a load of its own
/// (`jumper_sets`) — computed again under it, the worst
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
    let of_jumpers = crate::jumper_sets::of(line, &sets);
    let loading = crate::each_set::jumpers_loading(line);
    for i in 0..sets.sets.len() {
        let library = sets.sets[i].0.library;
        let structures: Vec<&String> = versions
            .iter()
            .filter(|(_, s)| s.contains(&library))
            .map(|(id, _)| id)
            .collect();
        if structures.is_empty()
            && !(0..line.sections.len()).any(|k| sets.own[k].contains(&i) && sets.governing(k) != i)
            && !(of_jumpers.iter()).any(|own| own.contains(&i) && own[0] != i)
        {
            continue;
        }
        let variant = line.preferring(&sets, i);
        let theirs = variant.parameter_sets();
        let mut at: BTreeSet<String> = (0..line.sections.len())
            .filter(|&k| theirs.sets[theirs.governing(k)].0 != sets.sets[sets.governing(k)].0)
            .flat_map(|k| crate::section_structures(line, &line.sections[k].id))
            .collect();
        // The jumpers taken otherwise there, by id.
        let otherwise: BTreeSet<&str> = (line.jumpers.iter().zip(&of_jumpers))
            .zip(crate::jumper_sets::of(&variant, &theirs))
            .filter(|((_, a), b)| sets.sets[a[0]].0 != theirs.sets[b[0]].0)
            .map(|((j, _), _)| j.id.as_str())
            .collect();
        at.extend(
            (loading.iter())
                .filter(|(_, js)| js.iter().any(|j| otherwise.contains(j)))
                .map(|(s, _)| (*s).to_owned()),
        );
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
/// routes of different parameters hang at one structure, that every
/// combination of their sets is taken too ([`crate::each_set`]), and where
/// not — NOT ON THE SAFE SIDE, with what is left out, why it can be unsafe
/// and what makes it safe. None: one set. `flexible`: at calculation level 3
/// or 4.
///
/// C3's question 16: with the NOT ON THE SAFE SIDE notes of the routes'
/// library sets ([`ohl_line::Line::route_library_notes`]).
pub fn loads_note(line: &ohl_line::Line, flexible: bool) -> Option<String> {
    let libraries = line.route_library_notes();
    let parameters = parameters_loads_note(line, flexible);
    if libraries.is_empty() {
        return parameters;
    }
    let mut out: Vec<String> = parameters.into_iter().collect();
    out.extend(libraries);
    Some(out.join("\n"))
}

/// [`loads_note`] of the parameter sets alone.
fn parameters_loads_note(line: &ohl_line::Line, flexible: bool) -> Option<String> {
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
    let of_jumpers = crate::jumper_sets::of(line, &sets);
    let between = (crate::each_set::jumpers_loading(line).values().flatten()).any(|id| {
        (line.jumpers.iter().zip(&of_jumpers)).any(|(j, own)| j.id == **id && own.len() > 1)
    });
    let or_jumper = if between {
        ", or a jumper between such routes puts a load of its own,"
    } else {
        ""
    };
    let mut out = format!(
        "{head} {} structure(s) where a section on routes of different parameters hangs{or_jumper} \
         computed again under each other set of their sections (every such section under \
         it), the worse kept with its loads and named in the structure's notes (the \
         safe side): {}.",
        again.len(),
        list(&again)
    );
    for more in crate::each_set::notes(line, &|_| true, flexible) {
        out.push(' ');
        out.push_str(&more);
    }
    Some(out)
}

/// The first ten of `names`.
pub(crate) fn list(names: &[String]) -> String {
    let mut first: Vec<&str> = names.iter().take(10).map(String::as_str).collect();
    if names.len() > 10 {
        first.push("…");
    }
    first.join(", ")
}

/// The largest factored load of a structure's points, its resultant, N, and
/// the point.
pub(crate) fn largest<'a>(loads: &'a [AttachmentLoad], structure: &str) -> Option<(f64, &'a str)> {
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
pub(crate) fn components(loads: &[AttachmentLoad], structure: &str) -> [f64; 3] {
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
            let (worse, by_load) = worse_of((a, their_load), (b, own_load));
            if worse {
                std::mem::swap(&mut theirs, ours);
                ours.under = Some(words.to_owned());
                taken.insert((case.case.clone(), id.clone()));
            }
            // (`theirs` is now the one not kept.)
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
                if let Some(more) = larger(components(l, &id), components(k, &id)) {
                    ours.notes.push(format!(
                        "NOT ON THE SAFE SIDE: with the other of the two sets a component of the \
                            load is larger ({more}), and nothing says which one the structure \
                            withstands less. Safe: a structure type with its allowable loads, \
                            model or pole, so that the usage decides"
                    ));
                    ours.noted += 1;
                }
            }
            crate::route_types::not_checked(ours, &theirs);
            left_out(ours, theirs);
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
        // The solve with the structures' flexibility failed under this set:
        // its loads there, compared above, are those of rigid structures.
        if let (Some(l), Some(why)) = (
            c.level.as_mut(),
            t.level.as_ref().and_then(|l| l.failed.as_ref()),
        ) {
            let why = format!("under {words}: {why}");
            l.failed = Some(match l.failed.take() {
                Some(own) => format!("{own}; {why}"),
                None => why,
            });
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
        match (c.level.as_mut(), t.level.as_ref()) {
            (None, None) => swap_each(&mut c.broken_each, &t.broken_each, &from),
            (Some(l), Some(t)) => swap_level(l, t, &from),
            // (The sets are of different calculation levels: its solves are
            // none of this case's, and theirs are not its loads'.)
            (None, Some(_)) => swap_each(&mut c.broken_each, &[], &from),
            (Some(l), None) => swap_level(l, &FlexibleLoads::none(l.level), &from),
        }
        c.notes.push(format!(
            "Parameters per route: the loads of {} structure(s) under {words}, where they are the \
                worse (the safe side): {}",
            from.len(),
            from.into_iter().collect::<Vec<_>>().join(", ")
        ));
    }
}

/// The usage of `s`, by the check that uses it most.
pub(crate) fn used(s: &StructureUsage) -> Option<f64> {
    s.governing().map(|c| c.usage)
}

/// A usage in words.
pub(crate) fn show(u: Option<f64>) -> String {
    u.map_or("none".to_owned(), |u| format!("{u:.2}"))
}

/// The largest load at a point ([`largest`]) in words.
pub(crate) fn kept(l: Option<(f64, &str)>) -> String {
    l.map_or("none".to_owned(), |(n, p)| {
        let at = if p.is_empty() { "the body" } else { p };
        format!("{:.2} kN at {at}", n / 1000.0)
    })
}

/// Whether the first of two (usage, largest load) is the worse, and whether
/// by the load, neither having a usage.
pub(crate) fn worse_of(
    a: (Option<f64>, Option<(f64, &str)>),
    b: (Option<f64>, Option<(f64, &str)>),
) -> (bool, bool) {
    let newtons = |l: Option<(f64, &str)>| l.map_or(0.0, |l| l.0);
    match (a.0, b.0) {
        (Some(x), Some(y)) => (ohl_structures_fe::check::usage_order(x, y).is_gt(), false),
        (Some(_), None) => (true, false),
        (None, Some(_)) => (false, false),
        (None, None) => (newtons(a.1) > newtons(b.1), true),
    }
}

/// The components ([`components`]) of `other` larger than those kept, in
/// words. None: no one.
pub(crate) fn larger(other: [f64; 3], kept: [f64; 3]) -> Option<String> {
    let more: Vec<String> = ["transverse", "longitudinal", "vertical"]
        .iter()
        .enumerate()
        .filter(|&(i, _)| other[i] > kept[i] * (1.0 + 1e-9))
        .map(|(i, n)| {
            format!(
                "{n} {:.2} kN instead of {:.2} kN",
                other[i] / 1000.0,
                kept[i] / 1000.0
            )
        })
        .collect();
    (!more.is_empty()).then(|| more.join(", "))
}

/// Into `ours`, kept, what `theirs`, not kept, leaves out: its wires not
/// solved, its notes that mark something, its unknown cases.
pub(crate) fn left_out(ours: &mut StructureUsage, theirs: StructureUsage) {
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

/// [`swap_loads`] of each break: one the other set alone has (a solve that did
/// not converge here) is added with the loads at `from`.
fn swap_each(mine: &mut Vec<BrokenLoads>, theirs: &[BrokenLoads], from: &BTreeSet<&str>) {
    for b in mine.iter_mut() {
        let t = theirs.iter().find(|t| t.span == b.span);
        swap_loads(&mut b.loads, t.map_or(&[], |t| &t.loads), from);
    }
    for t in theirs {
        if !mine.iter().any(|b| b.span == t.span) {
            let mut b = BrokenLoads {
                span: t.span,
                loads: Vec::new(),
            };
            swap_loads(&mut b.loads, &t.loads, from);
            mine.push(b);
        }
    }
    mine.sort_by_key(|b| b.span);
}

/// What `mine` holds of the structures `from` at calculation level 3 or 4 (both
/// solves, each break's, the moves, what was taken rigid or failed) taken from
/// `theirs`: beside loads of one set nothing of the other.
fn swap_level(mine: &mut FlexibleLoads, theirs: &FlexibleLoads, from: &BTreeSet<&str>) {
    swap_loads(&mut mine.rigid, &theirs.rigid, from);
    swap_loads(&mut mine.flexible, &theirs.flexible, from);
    swap_each(&mut mine.rigid_each, &theirs.rigid_each, from);
    swap_each(&mut mine.flexible_each, &theirs.flexible_each, from);
    swap(&mut mine.moves, &theirs.moves, from, |m| &m.structure);
    let first: fn(&(String, String)) -> &str = |x| &x.0;
    swap(
        &mut mine.rigid_structures,
        &theirs.rigid_structures,
        from,
        first,
    );
    swap(&mut mine.full_failed, &theirs.full_failed, from, first);
}

/// `mine` with the loads at structures `from` taken from `theirs` (in
/// place of the first of each structure's).
pub(crate) fn swap_loads(
    mine: &mut Vec<AttachmentLoad>,
    theirs: &[AttachmentLoad],
    from: &BTreeSet<&str>,
) {
    swap(mine, theirs, from, |l| &l.structure);
}

/// [`swap_loads`] of anything at a structure (`at`).
fn swap<T: Clone>(mine: &mut Vec<T>, theirs: &[T], from: &BTreeSet<&str>, at: impl Fn(&T) -> &str) {
    let mut out = Vec::with_capacity(mine.len());
    let mut done: BTreeSet<&str> = Default::default();
    for l in mine.drain(..) {
        let s = at(&l);
        if !from.contains(s) {
            out.push(l);
            continue;
        }
        if let Some(&s) = from.get(s)
            && done.insert(s)
        {
            out.extend(theirs.iter().filter(|t| at(t) == s).cloned());
        }
    }
    for &s in from {
        if !done.contains(s) {
            out.extend(theirs.iter().filter(|t| at(t) == s).cloned());
        }
    }
    *mine = out;
}
