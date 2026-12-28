// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the way a jumper's load is taken leaves out, in words (2026-12-28).
//!
//! With the **estimate** ([`JumperLoads::Estimate`], the default) a jumper's
//! ends carry the weight, ice and wind of the wire up to its first support,
//! shared by length. The solved jumper pulls otherwise ([theory: its load on
//! the clamps](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/jumpers.md)):
//! a clamp hanging on strings then swings elsewhere and its strings carry
//! another force, and what a string or post along the jumper does not take is
//! missing at its ends. [`estimate_note`] says both, for the string check and
//! the structure loads; [`clearance_note`] what the clamps' place means for a
//! distance to a wire there. [`fixed_point_note`]: a jumper held by a string given
//! by coordinates, which hangs on no structure.
//!
//! Words only: no number is changed by them.

use std::collections::{BTreeMap, HashMap, HashSet};

use ohl_line::{Jumper, JumperLoads, Line, SectionPoint, Structure};

/// The most clamps or jumpers a list names (the others: counted).
const NAMED: usize = 10;

/// How far the wires and the jumper of a clamp on suspension strings hang
/// elsewhere in the trial, in words.
const SUSPENSION_OFF: &str =
    "the wire up to 5 cm lower and the jumper 9 cm, both 7 cm sideways or nearer to the structure";

/// The same on tension strings.
const TENSION_OFF: &str = "up to 3 cm at 20 kN; on a slack span of 1 kN the wire 26 cm lower, \
     39 cm higher or 30 cm sideways, the jumper 79, 51 and 58 cm, and 38 cm nearer to the \
     structure";

/// `names` in a list, [`NAMED`] at most.
fn list(mut names: Vec<String>) -> String {
    let more = names.len().saturating_sub(NAMED);
    names.truncate(NAMED);
    if more > 0 {
        names.push(format!("and {more} more"));
    }
    names.join(", ")
}

/// The clamps of sections that hang on strings and carry a jumper by the
/// estimate, by structure and set, with the jumpers' ids.
#[derive(Debug, Default, PartialEq)]
struct Clamps<'a> {
    suspension: BTreeMap<(&'a str, u32), Vec<&'a str>>,
    tension: BTreeMap<(&'a str, u32), Vec<&'a str>>,
}

/// Whether what ends at wire point `label` hangs on strings: neither fixed to
/// the structure nor on a fixed post.
fn hangs(structure: &Structure, label: &str) -> bool {
    structure.strings_to(label).next().is_some() && structure.post_at(label).is_none()
}

/// The jumpers of `line` whose load is estimated: none with their own pull; a
/// riser always has its own.
fn estimated(line: &Line) -> impl Iterator<Item = &Jumper> {
    let estimate = line.solver.jumper_loads == JumperLoads::Estimate;
    (line.jumpers.iter()).filter(move |j| estimate && j.tension.is_none())
}

/// The hanging clamps of `line` with an estimated jumper on them, those of a
/// section at a structure `on` holds for: where one ends, or whose wire point
/// its helping string hangs from.
fn clamps<'a>(line: &'a Line, on: &dyn Fn(&str, &str) -> bool) -> Clamps<'a> {
    let mut out = Clamps::default();
    let mut jumpers = estimated(line).peekable();
    if jumpers.peek().is_none() {
        return out;
    }
    let (mut held, mut ends) = (HashSet::new(), HashSet::new());
    for section in &line.sections {
        held.extend((section.points.iter()).filter(|p| on(&section.id, &p.structure)));
        ends.extend(
            section
                .points
                .first()
                .into_iter()
                .chain(section.points.last()),
        );
    }
    // (By id, a country-size line walked once.)
    let mut by_id: HashMap<&str, &Structure> = HashMap::new();
    for s in &line.structures {
        by_id.entry(&s.id).or_insert(s);
    }
    for jumper in jumpers {
        let below: Vec<SectionPoint> = (jumper.supports().iter())
            .filter_map(|c| Some((c, *by_id.get(c.structure_id(jumper))?)))
            .flat_map(|(c, s)| {
                let tops = s.strings_to(&c.wire).filter_map(|x| {
                    let set = s.wire(&x.top)?.set?;
                    Some(SectionPoint::new(s.id.clone(), set))
                });
                tops.collect::<Vec<_>>()
            })
            .collect();
        for point in jumper.points().chain(&below) {
            let Some(&point) = held.get(point) else {
                continue;
            };
            let Some(&structure) = by_id.get(point.structure.as_str()) else {
                continue;
            };
            let Some(wire) = structure.wire_at_set(point.set) else {
                continue;
            };
            if !hangs(structure, &wire.label) {
                continue;
            }
            let strain = structure.strings_to(&wire.label).any(|x| x.strain);
            let of = if strain || ends.contains(point) {
                &mut out.tension
            } else {
                &mut out.suspension
            };
            let on = of.entry((&structure.id, point.set)).or_default();
            if !on.contains(&jumper.id.as_str()) {
                on.push(&jumper.id);
            }
        }
    }
    out
}

/// Clamps in words: `T2 set 1 (J, K), T3 set 4 (L)`.
fn named(of: BTreeMap<(&str, u32), Vec<&str>>) -> String {
    let one = |((structure, set), jumpers): ((&str, u32), Vec<&str>)| {
        format!("{structure} set {set} ({})", jumpers.join(", "))
    };
    list(of.into_iter().map(one).collect())
}

/// What the estimate of the jumpers' loads leaves out of a distance from or to
/// a wire or a jumper, NOT ON THE SAFE SIDE, in one note: the clamps on strings
/// that carry a jumper, those of a section at a structure `on` holds for (its
/// id, the structure's). None: no such clamp, or the line takes the jumpers'
/// own pull.
///
/// The sizes are those of the trial in the theory (invented line, 500 Pa): not
/// how far the clamp moves, but the wires of its spans and the jumper.
///
/// Expected cost: one walk through the sections and the jumpers.
pub fn clearance_note(line: &Line, on: &dyn Fn(&str, &str) -> bool) -> Option<String> {
    let line = &*crate::jumper_sets::with_loads(line, JumperLoads::Estimate)?;
    let Clamps {
        suspension,
        tension,
    } = clamps(line, on);
    let kinds = [
        ("on suspension strings", SUSPENSION_OFF, suspension),
        ("on tension strings", TENSION_OFF, tension),
    ];
    let hanging: Vec<String> = (kinds.into_iter())
        .filter(|(.., of)| !of.is_empty())
        .map(|(on, off, of)| format!("{on} (in a trial {off}): {}", named(of)))
        .collect();
    (!hanging.is_empty()).then(|| {
        format!(
            "NOT ON THE SAFE SIDE for a distance to the wires and jumpers at the clamps below: the \
             jumpers' loads on them are estimated. Left out: the jumper's tension and stiffness, \
             which move a clamp hanging on strings, the wire of its spans and the jumper. Unsafe: \
             they can hang lower or higher, swing further out or come nearer to the structure or \
             another wire than computed. Safe: \"The jumper's own pull\" (Project › Criteria › \
             Calculation options). {}{}",
            hanging[0][..1].to_uppercase(),
            &hanging.join("; ")[1..]
        )
    })
}

/// The estimated jumpers of `line` passing through a string or post, with a
/// structure `at` holds for at one of their ends.
fn held_on_their_way<'a>(line: &'a Line, at: &dyn Fn(&str) -> bool) -> Vec<&'a str> {
    estimated(line)
        .filter(|j| !j.supports().is_empty() || j.support().is_some())
        .filter(|j| {
            let on = |e: &ohl_line::JumperEnd| e.structure().is_none_or(at);
            on(&j.from) || on(&j.to)
        })
        .map(|j| j.id.as_str())
        .collect()
}

/// What the estimate of the jumpers' loads leaves out at the structures `at`
/// holds for, NOT ON THE SAFE SIDE, in one note: the clamps on strings that
/// carry a jumper, the jumpers whose ends lack what a string or post on their
/// way does not take. None: no such jumper, or the line takes the jumpers' own
/// pull. With parameters per route: the jumpers on routes that take the
/// estimate.
///
/// The sizes are those of the trial in the theory (invented line, 500 Pa).
///
/// Expected cost: one walk through the sections and the jumpers.
pub fn estimate_note(line: &Line, at: &dyn Fn(&str) -> bool) -> Option<String> {
    let mut parts = Vec::new();
    let line = &*crate::jumper_sets::with_loads(line, JumperLoads::Estimate)?;
    let Clamps {
        suspension,
        tension,
    } = clamps(line, &|_, structure| at(structure));
    let kinds = [
        ("on suspension strings", "8 cm and 3 %", suspension),
        (
            "on tension strings",
            "2 cm and 2 % at 20 kN, 45 cm and 22 % on a slack span of 1 kN",
            tension,
        ),
    ];
    let hanging: Vec<String> = (kinds.into_iter())
        .filter(|(.., of)| !of.is_empty())
        .map(|(on, off, of)| format!("{on} (in a trial up to {off}): {}", named(of)))
        .collect();
    if !hanging.is_empty() {
        parts.push(format!(
            "a clamp hanging on strings can swing further, and the force in its strings be \
             larger, than computed; {}",
            hanging.join("; ")
        ));
    }
    // (The ends' loads are complete with the difference between the solved
    // jumper and the estimate added to them: this part goes then.)
    let held = held_on_their_way(line, at);
    if !held.is_empty() {
        parts.push(format!(
            "what a string or post on a jumper's way does not take of its weight, ice and wind \
             is missing at the jumper's two ends (in a trial 40 N of a string with 400 N of wind \
             on it; of a slack string all it should hold): {}",
            list(held.into_iter().map(str::to_owned).collect())
        ));
    }
    (!parts.is_empty()).then(|| {
        format!(
            "NOT ON THE SAFE SIDE where the jumpers' loads on their clamps are estimated; on the \
             safe side with \"The jumper's own pull\" (Project › Criteria › Calculation \
             options): {}",
            parts.join(". Also: ")
        )
    })
}

/// The jumpers of `line` held by a string from a fixed point, given by its
/// coordinates, in words: no structure has that string, so its pull is in no
/// structure's loads. None: no jumper is.
pub fn fixed_point_note(line: &Line) -> Option<String> {
    let held: Vec<String> = (line.jumpers.iter())
        .filter(|j| j.support().is_some())
        .map(|j| j.id.clone())
        .collect();
    (!held.is_empty()).then(|| {
        format!(
            "NOT ON THE SAFE SIDE: a string holding a jumper from a point given by its \
             coordinates hangs on no structure: its weight and what it holds of the jumper's \
             weight, ice and wind are in no structure's loads, so the structure it really hangs \
             on carries more than computed. On the safe side with a string of that structure to a wire \
             point without a set, and the jumper held there: {}",
            list(held)
        )
    })
}

#[cfg(test)]
mod tests;
