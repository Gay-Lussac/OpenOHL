// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Points without a wire set in a load case whose line forces name sets
//! (2026-12-27; before, they were left out of it without a word: not on the
//! safe side): a string without a wire, a fixed counterweight, a jumper's
//! support string at a point of its own. No table names them, and what hangs
//! there is on the structure whichever wires a table takes. Such a point is
//! taken **once in the case**:
//!
//! - its forces from one of the case's line results: they all have its
//!   weight, and the wind and ice of their own weather;
//! - the factor of an axis: the one of the case's line forces where they
//!   agree (the strings the wires hang on have it too); where they differ, the
//!   factor the case has on what is no wire's: on the structure's own weight
//!   (vertical), on the wind on the body (transverse, longitudinal); none
//!   there: the largest;
//! - of several line results the one with the largest factored force.
//!
//! What was chosen because it is the largest is said in the row, NOT ON THE
//! SAFE SIDE where it relieves the structure ([`LARGEST`]). A case with a
//! table that names no sets takes every point there, as before.
//!
//! A point that carries wire sets of which the case names **none** (a circuit
//! not strung yet at a building stage): no wire of the case is there, its
//! strings, counterweights and posts are, with their own weight and the wind on
//! them ([`crate::LineValues::strings_alone`]), taken once in the same way.
//! Where the line did not send that part apart from the wires' forces it is
//! left out, and said ([`WITH_WIRES`]). A point with some of its wires in the
//! case has all that hangs there in those tables already.

use std::borrow::Cow;

use crate::parts::{LineForces, Part};
use crate::table::{At, LineValues, LoadRow, LoadTable, Source, Target, line_force_row};
use crate::{LineQuantity, LoadCaseRecipe};

/// What a row says after "NOT ON THE SAFE SIDE: " whose force or factor was
/// taken since it is the largest.
pub const LARGEST: &str = "the largest was taken; where this load relieves the structure (holds \
     it down, bends it back) a smaller one is worse. Safe with the smaller one tried too, typed \
     over it in the load table";

/// The same where something with a weight hangs at a point and the line sent
/// no load there.
pub const NOT_SENT: &str = "the line sent no load there, so its weight and the wind on it are \
     left out of the case. Safe with the line's loads computed again and sent (before 2026-12-27 \
     they had none for what no wire hangs on), or with a load added at the point";

/// The same where none of a point's wire sets is in the case, and the line's
/// values have what hangs there only in one sum with the wires' forces.
pub const WITH_WIRES: &str = "none of the wires there is in the case, and the line's values hold \
     its strings and counterweights only together with the wires' forces: their own weight and \
     the wind on them are left out. Safe with the line's loads computed again and sent (since \
     2026-12-28 they have both), or with a load added at the point; where the strings are not \
     hung yet, turn the point off";

const NOT_SAFE: &str = "NOT ON THE SAFE SIDE";

const FORCES: [LineQuantity; 3] = [
    LineQuantity::Transverse,
    LineQuantity::Longitudinal,
    LineQuantity::Vertical,
];

/// The rows of `case` at the points without a wire set: those its line forces
/// leave out, and those the line sent nothing for. At most one per point,
/// with the number of the case's first line forces.
pub(crate) fn rows(case: &LoadCaseRecipe, targets: &[Target], line: &LineValues) -> Vec<LoadRow> {
    if case.line.is_empty() {
        return Vec::new();
    }
    let number = Some(Part::Line.number(0));
    let given = |result: &str, label: &str| {
        (line.values.iter()).any(|v| v.case == result && v.point.as_deref() == Some(label))
    };
    let mut out = Vec::new();
    // What hangs there, and no load of it in any of the results.
    let sent = |l: &LineForces| line.values.iter().any(|v| v.case == l.result);
    if case.line.iter().any(sent) {
        let bare = |t: &&Target| t.sets.is_empty() && !t.bare.is_empty();
        for t in targets.iter().filter(bare) {
            let off = case.line.iter().any(|l| l.off.contains(&t.label));
            if !off && !case.line.iter().any(|l| given(&l.result, &t.label)) {
                out.push(LoadRow {
                    source: Source::Line,
                    note: format!("{} there; {NOT_SAFE}: {NOT_SENT}", t.bare.join(", ")),
                    ..LoadRow::new(&case.name, number, At::Point, &t.label)
                });
            }
        }
    }
    if case.line.iter().any(|l| l.sets.is_empty()) {
        return out;
    }
    let factors = factors(case);
    let all =
        |l: &LineForces, t: &Target| given(&l.result, &t.label).then_some(Cow::Borrowed(line));
    for t in targets.iter().filter(|t| t.sets.is_empty()) {
        let text = "no wire set at this point: taken once in the case";
        out.extend(once(case, t, &factors, text, all));
    }
    // Points with wires, none of them in the case: what hangs there without
    // them.
    let named = |set: &u32| case.line.iter().any(|l| l.sets.contains(set));
    let out_of_it = |t: &&Target| !t.sets.is_empty() && !t.sets.iter().any(named);
    for t in targets.iter().filter(out_of_it) {
        let alone = |l: &LineForces| line.alone(&l.result, &t.label);
        let sent = || case.line.iter().filter(|l| given(&l.result, &t.label));
        if sent().next().is_none() {
            continue;
        }
        if case.line.iter().any(|l| l.off.contains(&t.label)) {
            out.push(LoadRow {
                source: Source::Line,
                note: format!("off: {}'s line forces left out", t.label),
                ..LoadRow::new(&case.name, number, At::Point, &t.label)
            });
        } else if sent().all(|l| alone(l).is_some()) {
            let text = "none of its wires in this case: its strings and counterweights alone, \
                        taken once (not hung yet either: turn the point off)";
            let bare = Target {
                sets: Vec::new(),
                ..t.clone()
            };
            let row = once(case, &bare, &factors, text, |l, _| alone(l).map(Cow::Owned));
            // (Nothing hangs there: no row.)
            out.extend(
                row.filter(|r| r.force != [0.0; 3] || r.moment != [0.0; 3] || r.missing.is_some()),
            );
        } else {
            out.push(LoadRow {
                source: Source::Line,
                note: format!("{NOT_SAFE}: {WITH_WIRES}"),
                ..LoadRow::new(&case.name, number, At::Point, &t.label)
            });
        }
    }
    // A string of the placed structure's own that its type does not have.
    for p in line.points.iter().filter(|p| p.sets.is_empty()) {
        let loaded = |l: &LineForces| {
            FORCES
                .into_iter()
                .any(|q| (line.get(&l.result, &p.label, &[], q)).is_some_and(|v| v != 0.0))
        };
        if !targets.iter().any(|t| t.label == p.label) && case.line.iter().any(loaded) {
            let mut r = LoadRow::new(&case.name, number, At::Point, &p.label)
                .missing(not_in_the_structure(&p.label));
            r.source = Source::Line;
            out.push(r);
        }
    }
    out
}

/// The row of `case` at point `t` taken once: of the case's line results (each
/// with what `values` has of it there, none: not sent) the one with the largest
/// force, with the factors `factors` ([`factors`]) and why they are not one;
/// `text` says what is taken. None: no result has the point.
fn once<'v>(
    case: &LoadCaseRecipe,
    t: &Target,
    (factors, why): &([f64; 3], Option<String>),
    text: &str,
    values: impl Fn(&LineForces, &Target) -> Option<Cow<'v, LineValues>>,
) -> Option<LoadRow> {
    let number = Some(Part::Line.number(0));
    let off = case.line.iter().any(|l| l.off.contains(&t.label));
    // Each result once, its row as of line forces at every point.
    let mut found: Vec<(&str, LoadRow)> = Vec::new();
    for (k, l) in case.line.iter().enumerate() {
        if case.line[..k].iter().any(|b| b.result == l.result) {
            continue;
        }
        let Some(line) = values(l, t) else {
            continue;
        };
        let one = LineForces {
            transverse: factors[0],
            longitudinal: factors[1],
            vertical: factors[2],
            off: off.then(|| t.label.clone()).into_iter().collect(),
            ..LineForces::new(&l.result)
        };
        let text = format!(
            "{}: vertical \u{d7} {}, transverse \u{d7} {}, longitudinal \u{d7} {}; {text}",
            l.result, one.vertical, one.transverse, one.longitudinal
        );
        let row = line_force_row(case, number, &one, &text, t, std::slice::from_ref(t), &line);
        found.push((&l.result, row));
    }
    let size = |r: &LoadRow| r.force.iter().map(|f| f * f).sum::<f64>();
    // (The first of equal ones; one without a value says so.)
    let largest = (0..found.len()).reduce(|a, b| {
        let more = size(&found[b].1) > size(&found[a].1);
        let lacks = found[b].1.missing.is_some() && found[a].1.missing.is_none();
        if more || lacks { b } else { a }
    })?;
    let (_, mut row) = found.swap_remove(largest);
    let others: Vec<&str> = (found.iter())
        .filter(|(_, r)| differ(r, &row))
        .map(|(name, _)| *name)
        .collect();
    if !off && row.missing.is_none() && row.force != [0.0; 3] {
        let mut said = Vec::new();
        if !others.is_empty() {
            said.push(format!("other forces there in {}", others.join(", ")));
        }
        said.extend(why.clone());
        if !said.is_empty() {
            row.note
                .push_str(&format!("; {}: {NOT_SAFE}: {LARGEST}", said.join("; ")));
        }
    }
    Some(row)
}

/// Why the load at point `label`, where no wire set hangs, is on nothing.
pub(crate) fn not_in_the_structure(label: &str) -> String {
    format!(
        "the line has a string or a counterweight at {label}, the structure file no such point: \
         its forces are left out; give the structure type the point"
    )
}

/// Whether the forces of two rows differ by more than a tenth of a newton.
fn differ(a: &LoadRow, b: &LoadRow) -> bool {
    (a.force.iter().zip(b.force)).any(|(a, b)| (a - b).abs() > 0.1)
}

/// The factors (transverse, longitudinal, vertical) on a load that is no
/// wire's, and what was said to be chosen as the largest.
fn factors(case: &LoadCaseRecipe) -> ([f64; 3], Option<String>) {
    let own = case.structure.as_ref();
    let weight = own.and_then(|o| o.self_weight);
    let wind = own.and_then(|o| o.wind.iter().map(|w| w.factor).reduce(f64::max));
    let mut largest = Vec::new();
    let names = ["transverse", "longitudinal", "vertical"];
    let factors = [(0, wind), (1, wind), (2, weight)].map(|(k, of_the_case)| {
        let mut all: Vec<f64> = case.line.iter().map(|l| l.factors()[k]).collect();
        all.sort_by(f64::total_cmp);
        all.dedup();
        match (all.as_slice(), of_the_case) {
            ([one], _) => *one,
            (_, Some(f)) => f,
            (all, None) => {
                let list: Vec<String> = all.iter().map(f64::to_string).collect();
                largest.push(format!("{} factors {}", names[k], list.join(" and ")));
                all.iter().copied().fold(f64::MIN, f64::max)
            }
        }
    });
    (
        factors,
        (!largest.is_empty()).then(|| format!("the line forces have {}", largest.join(", "))),
    )
}

/// What `case` of `table` has to say of its points without a wire set, for the
/// run, the exports and the foundations: each remark once, with the points.
pub fn bare_notes(table: &LoadTable, case: &str) -> Vec<String> {
    [LARGEST, NOT_SENT, WITH_WIRES]
        .into_iter()
        .filter_map(|what| {
            let at: Vec<&str> = (table.case(case))
                .filter(|r| r.note.contains(what))
                .map(|r| r.label.as_str())
                .collect();
            (!at.is_empty()).then(|| {
                format!(
                    "{NOT_SAFE}: what hangs at {} without a wire of the case: {what}",
                    at.join(", ")
                )
            })
        })
        .collect()
}
