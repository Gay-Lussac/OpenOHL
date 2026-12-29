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
//! the structure loads; [`wire_note`] what the clamps' place means for what is
//! computed from the wires there ([`Computed`]: a distance, a field, a tension),
//! [`span_note`] for the weight spans, [`measured_note`] for a measurement. [`fixed_point_note`]: a jumper held by a
//! string given by coordinates, which hangs on no structure.
//!
//! Words only: no number is changed by them.

use std::collections::{BTreeMap, HashMap, HashSet};

use ohl_line::{Jumper, JumperEnd, JumperLoads, Line, SectionPoint, Structure, Tap};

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

/// How much harder the wires pull at a clamp on suspension strings, in words.
const TENSION_AT_SUSPENSION: &str = "less than 0.1 % harder";

/// The same on tension strings.
const TENSION_AT_TENSION: &str = "up to 0.4 % harder at 20 kN, 1 % on a slack span of 1 kN";

/// `names` in a list, [`NAMED`] at most.
pub(crate) fn list(mut names: Vec<String>) -> String {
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
pub(crate) fn hangs(structure: &Structure, label: &str) -> bool {
    structure.strings_to(label).next().is_some() && structure.post_at(label).is_none()
}

/// The jumpers of `line` whose load is estimated: none with their own pull; a
/// riser always has its own.
fn estimated(line: &Line) -> impl Iterator<Item = &Jumper> {
    let estimate = line.solver.jumper_loads == JumperLoads::Estimate;
    without_tension(line).filter(move |_| estimate)
}

/// The jumpers of `line` but the risers.
fn without_tension(line: &Line) -> impl Iterator<Item = &Jumper> {
    line.jumpers.iter().filter(|j| j.tension.is_none())
}

/// The hanging clamps of `line` with one of `jumpers` on them, those of a
/// section at a structure `on` holds for: where one ends, or whose wire point
/// its helping string hangs from.
fn clamps<'a>(
    line: &'a Line,
    jumpers: impl Iterator<Item = &'a Jumper>,
    on: &dyn Fn(&str, &str) -> bool,
) -> Clamps<'a> {
    let mut out = Clamps::default();
    let mut jumpers = jumpers.peekable();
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

/// What is computed from the wires, for what the place of their clamps means
/// to it ([`wire_note`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Computed {
    /// A distance from or to a wire or a jumper, checked.
    Distance,
    /// What a measuring tool measures at a wire or a jumper.
    Measured,
    /// The electric or the magnetic field around the line.
    Field,
    /// The electric field at the surface of the wires (its gradient).
    Gradient,
    /// The tension of a wire, checked.
    Tension,
    /// The stringing found that keeps the limits of the tensions. Each section
    /// solved alone, by the estimate whatever the line asks for: said also with
    /// the jumpers' own pull.
    Stringing,
    /// The highest temperature found that keeps the clearances: as
    /// [`Computed::Stringing`].
    TemperatureLimit,
    /// The wires as solved, listed: their sags, heights and tensions.
    Wires,
    /// The angles the wires leave their points by, and how far they are blown
    /// out.
    Angles,
    /// The wind and weight spans ([`span_note`]).
    Spans,
    /// The parameters of the line (impedances, capacitances).
    Parameters,
}

/// What makes a result safe, in words.
pub(crate) const OWN_PULL: &str =
    "\"The jumper's own pull\" (Project › Criteria › Calculation options)";

/// How a result says it: what it is, why it can be unsafe, how much on
/// suspension strings and on tension strings (in the trials of the theory).
struct Words {
    of: &'static str,
    unsafe_for: &'static str,
    suspension: &'static str,
    tension: &'static str,
}

impl Computed {
    /// Whether it is found by solving each section alone, trial by trial: with
    /// the jumpers' estimated loads whatever the line asks for, so that the
    /// jumpers' own pull does not make it safe, but a check of what was found.
    fn alone(self) -> bool {
        matches!(self, Self::Stringing | Self::TemperatureLimit)
    }

    /// The check that makes a result found by trials ([`Self::alone`]) safe.
    fn safe(self) -> String {
        let check = match self {
            Self::Stringing => "Checks › Wire tensions with the stringings found",
            Self::TemperatureLimit => {
                "the clearance check with the limit's temperature as a weather case"
            }
            _ => return OWN_PULL.to_owned(),
        };
        format!("{check} and {OWN_PULL}, which the trials here do not take")
    }

    fn words(self) -> Words {
        match self {
            Self::Distance => Words {
                of: "a distance to the wires and jumpers at the clamps below",
                unsafe_for: "they can hang lower or higher, swing further out or come nearer to \
                             the structure or another wire than computed",
                suspension: SUSPENSION_OFF,
                tension: TENSION_OFF,
            },
            Self::Measured => Words {
                of: "what is measured at the wires and jumpers of the clamps below",
                unsafe_for: "they can hang lower or higher or further to a side than where they \
                             were measured, and a distance to them be smaller",
                suspension: SUSPENSION_OFF,
                tension: TENSION_OFF,
            },
            Self::Field => Words {
                of: "the field near the clamps below",
                unsafe_for: "the field is larger than shown below a wire or jumper that hangs \
                             lower, and beside one that swings further out",
                suspension: "with the wires 10 m above the ground the electric field up to 2 % \
                             larger 1 m above it, the magnetic field 0.3 %",
                tension: "with the wires 10 m above the ground either field up to 0.2 % larger \
                          1 m above it at 20 kN, 8 % on a slack span of 1 kN",
            },
            Self::Gradient => Words {
                of: "the gradient at the wires of the clamps below",
                unsafe_for: "it is a little larger than shown on a wire that hangs lower or \
                             comes nearer to another",
                suspension: "up to 0.1 % larger",
                tension: "up to 0.1 % larger at 20 kN, 0.4 % on a slack span of 1 kN",
            },
            Self::Tension => Words {
                of: "the tension of the wires at the clamps below",
                unsafe_for: "a wire can pull harder than computed",
                suspension: TENSION_AT_SUSPENSION,
                tension: TENSION_AT_TENSION,
            },
            Self::Stringing => Words {
                of: "the stringing found of the wires at the clamps below",
                unsafe_for: "strung so, a wire can pull harder than the rules allow",
                suspension: TENSION_AT_SUSPENSION,
                tension: TENSION_AT_TENSION,
            },
            Self::TemperatureLimit => Words {
                of: "the temperature limit of the wires at the clamps below",
                unsafe_for: "a wire can hang lower, or nearer to what it crosses, than in the \
                             trials, and the real limit be lower",
                suspension: SUSPENSION_OFF,
                tension: TENSION_OFF,
            },
            Self::Wires => Words {
                of: "the sags, heights and tensions of the wires and jumpers at the clamps below",
                unsafe_for: "they can hang lower, higher or further to a side, or pull harder, \
                             than shown",
                suspension: "the wire up to 5 cm lower, its sag and its tension less than 0.1 % \
                             larger",
                tension: "the wire up to 3 cm lower and its tension 0.4 % larger at 20 kN; on a \
                          slack span of 1 kN 26 cm lower, its sag 10 % larger and its tension 1 %",
            },
            Self::Angles => Words {
                of: "the departure angles and the blowout of the wires at the clamps below",
                unsafe_for: "a wire can leave its point steeper, less steep or further to a \
                             side, and be blown out further, than shown",
                suspension: "an angle up to 0.02° and the blowout 1 cm larger",
                tension: "an angle up to 0.02° and the blowout 1 cm larger at 20 kN; on a slack \
                          span of 1 kN an angle 1.4° and the blowout 6 cm larger, the least \
                          angle 0.2° smaller",
            },
            Self::Spans => Words {
                of: "the weight spans at the clamps below",
                unsafe_for: "the largest can be larger than shown, with more load on the \
                             structure, and the least smaller, with its strings lifted sooner",
                suspension: "the largest up to 14 m larger, the least 0.1 m smaller",
                tension: "the largest up to 2 m larger, the least 13 m smaller",
            },
            Self::Parameters => Words {
                of: "the line parameters of the spans at the clamps below",
                unsafe_for: "they can be a little larger or smaller than shown",
                suspension: "less than 0.1 % either way, the unbalance 0.3 %",
                tension: "less than 0.1 % either way at 20 kN, 0.3 % on a slack span of 1 kN",
            },
        }
    }

    /// The words before what it is, why it matters and what helps: the line
    /// parameters have no safe side (a simplification, either way), all
    /// others have.
    fn marks(self) -> [&'static str; 3] {
        match self {
            Self::Parameters => ["Simplification, either way, of", "Effect", "Exact"],
            _ => ["NOT ON THE SAFE SIDE for", "Unsafe", "Safe"],
        }
    }

    /// The note on the clamps `of`; none without one.
    fn note(self, of: Clamps<'_>) -> Option<String> {
        let words = self.words();
        let [mark, why, helps] = self.marks();
        let kinds = [
            ("on suspension strings", words.suspension, of.suspension),
            ("on tension strings", words.tension, of.tension),
        ];
        let hanging: Vec<String> = (kinds.into_iter())
            .filter(|(.., of)| !of.is_empty())
            .map(|(on, off, of)| format!("{on} (in a trial {off}): {}", named(of)))
            .collect();
        (!hanging.is_empty()).then(|| {
            format!(
                "{mark} {}: the jumpers' loads on them are estimated. Left out: \
                 the jumper's tension and stiffness, which move a clamp hanging on strings, the \
                 wire of its spans and the jumper. {why}: {}. {helps}: {}. {}{}",
                words.of,
                words.unsafe_for,
                self.safe(),
                hanging[0][..1].to_uppercase(),
                &hanging.join("; ")[1..]
            )
        })
    }
}

/// What the estimate of the jumpers' loads leaves out of `result`, NOT ON THE
/// SAFE SIDE (of the line parameters: a simplification), in one note: the clamps on strings that carry a jumper, those of
/// a section at a structure `on` holds for (its id, the structure's). None: no
/// such clamp, or the line takes the jumpers' own pull (a result found by
/// solving each section alone does not: said then too). With parameters per
/// route: the jumpers on routes that take the estimate.
///
/// The sizes are those of the trials in the theory (invented lines, 500 Pa):
/// not how far the clamp moves, but what it changes of the result.
///
/// Expected cost: one walk through the sections and the jumpers.
pub fn wire_note(line: &Line, result: Computed, on: &dyn Fn(&str, &str) -> bool) -> Option<String> {
    if result.alone() {
        return result.note(clamps(line, without_tension(line), on));
    }
    let line = &*crate::jumper_sets::with_loads(line, JumperLoads::Estimate)?;
    result.note(clamps(line, estimated(line), on))
}

/// [`wire_note`] of a measurement at `spans` (the section's id, the structures
/// at the span's ends) and at the jumpers with the ids `on_jumpers`: the clamps
/// of those spans and those these jumpers hang on, or a jumper or span they
/// are tapped to.
///
/// Expected cost: as [`wire_note`], twice.
pub fn measured_note(
    line: &Line,
    spans: &[(&str, [&str; 2])],
    on_jumpers: &[&str],
) -> Option<String> {
    let mut jumpers: Vec<&str> = on_jumpers.to_vec();
    let mut sections: Vec<&str> = Vec::new();
    let mut k = 0;
    while let Some(&id) = jumpers.get(k) {
        k += 1;
        let Some(jumper) = line.jumpers.iter().find(|j| j.id == id) else {
            continue;
        };
        for end in [&jumper.from, &jumper.to] {
            match end {
                JumperEnd::Tap {
                    tap: Tap::Jumper { jumper, .. },
                } if !jumpers.contains(&jumper.as_str()) => jumpers.push(jumper),
                JumperEnd::Tap { tap: Tap::Span(at) } => sections.push(&at.section),
                _ => {}
            }
        }
    }
    let line = &*crate::jumper_sets::with_loads(line, JumperLoads::Estimate)?;
    let mut out = clamps(line, estimated(line), &|section, structure| {
        sections.contains(&section)
            || (spans.iter()).any(|(id, ends)| *id == section && ends.contains(&structure))
    });
    if !jumpers.is_empty() {
        let mut own = clamps(line, estimated(line), &|_, _| true);
        for of in [&mut own.suspension, &mut own.tension] {
            of.retain(|_, on| on.iter().any(|j| jumpers.contains(j)));
        }
        out.suspension.extend(own.suspension);
        out.tension.extend(own.tension);
    }
    Computed::Measured.note(out)
}

/// The estimated jumpers of `line` passing through a string or post, with a
/// structure `at` holds for at one of their ends.
fn held_on_their_way<'a>(line: &'a Line, at: &dyn Fn(&str) -> bool) -> Vec<&'a str> {
    estimated(line)
        .filter(|j| !j.supports().is_empty() || j.support().is_some())
        .filter(|j| {
            let on = |e: &JumperEnd| e.structure().is_none_or(at);
            on(&j.from) || on(&j.to)
        })
        .map(|j| j.id.as_str())
        .collect()
}

/// What the ends of the jumpers [`held_on_their_way`] lack, in words, with
/// their ids; none without one.
fn held_part(line: &Line, at: &dyn Fn(&str) -> bool) -> Option<String> {
    let held = held_on_their_way(line, at);
    (!held.is_empty()).then(|| {
        format!(
            "what a string or post on a jumper's way does not take of its weight, ice and wind \
             is missing at the jumper's two ends (in a trial 40 N of a string with 400 N of wind \
             on it; of a slack string all it should hold): {}",
            list(held.into_iter().map(str::to_owned).collect())
        )
    })
}

/// [`wire_note`] of the wind and weight spans ([`Computed::Spans`]) at the
/// wire points of the sections `on` holds for: a weight span is the load on
/// its clamp, so also what the ends of a jumper through a string or post
/// lack, where they are fixed to the structure too.
///
/// Expected cost: as [`wire_note`], twice.
pub fn span_note(line: &Line, on: &dyn Fn(&str) -> bool) -> Option<String> {
    let clamps = wire_note(line, Computed::Spans, &|section, _| on(section));
    let line = &*crate::jumper_sets::with_loads(line, JumperLoads::Estimate)?;
    let at: HashSet<&str> = (line.sections.iter())
        .filter(|s| on(&s.id))
        .flat_map(|s| s.points.iter().map(|p| p.structure.as_str()))
        .collect();
    match (clamps, held_part(line, &|s| at.contains(s))) {
        (Some(note), Some(held)) => Some(format!("{note}. Also: {held}")),
        (None, Some(held)) => Some(format!(
            "NOT ON THE SAFE SIDE for the weight spans where the jumpers' loads on their clamps \
             are estimated: {held}. Unsafe: {}. Safe: {OWN_PULL}",
            Computed::Spans.words().unsafe_for
        )),
        (note, None) => note,
    }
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
    } = clamps(line, estimated(line), &|_, structure| at(structure));
    let kinds = [
        ("on suspension strings", "8 cm and 3 %", suspension),
        (
            "on tension strings",
            "3 cm and 2 % at 20 kN, 46 cm and 28 % on a slack span of 1 kN",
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
    parts.extend(held_part(line, at));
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
