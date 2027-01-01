// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The internal clearances of a line whose routes carry parameters of their own
//! (`docs/theory/route-parameters.md`, 2027-01-01; before, each section under
//! its first route's set alone).
//!
//! What a live part is measured to is the structure's body, which stands, and
//! the grounded fittings on the strings there, which hang with the section each
//! string holds. So the states are:
//!
//! - **a conductor, a string's live end, a live shape** under each set its
//!   section's own routes give;
//! - against **the fittings of another section's strings** under each of that
//!   one's sets: every pair, without a limit (a part and the fittings of its own
//!   section under one set, as a section is under one at a time);
//! - **a jumper** in every combination of the sets of the sections at its ends
//!   ([`ohl_loads::jumper_ways`]), against the fittings of these sections as in
//!   the combination and of every other one as above.
//!
//! Of each part the worst is kept, its parameters named ([`Under`]).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use ohl_line::Line;
use ohl_line::jumper::JumperShape;
use ohl_line::parameters::ParameterSets;
use ohl_line::solve::SectionShape;
use ohl_loads::jumper_ways::{JumperWay, JumperWays};
use ohl_weather::WeatherCase;

use crate::internal::{StringFit, string_fits};
use crate::parameter_sets::SolvedAgain;

/// The parameter sets a row of the check is under: the worst of those its part
/// and what it is measured to can be under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Under {
    /// In words: "under route B's parameters".
    pub words: String,
    /// The sections in the state, each with its set
    /// ([`ParameterSets::sets`]).
    pub(crate) sections: Vec<(String, usize)>,
    /// Of a jumper: the set its own values are of.
    pub(crate) jumper: Option<usize>,
}

impl Under {
    /// The set section `id` is under in it ([`ParameterSets::sets`]).
    pub fn set_of(&self, id: &str) -> Option<usize> {
        (self.sections.iter())
            .find(|(x, _)| x == id)
            .map(|(_, set)| *set)
    }
}

/// The sets of `sections` and of a jumper's own values `own` in words: "under
/// route B's parameters", or each section's and the jumper's.
pub(crate) fn words_of(
    sets: &ParameterSets,
    sections: &[(String, usize)],
    own: Option<usize>,
) -> String {
    let words = |set: usize| format!("under {}", sets.words(set));
    let of: BTreeSet<usize> = sections.iter().map(|(_, i)| *i).chain(own).collect();
    if let (Some(&one), 1) = (of.first(), of.len()) {
        return words(one);
    }
    let mut each: Vec<String> = (sections.iter())
        .map(|(id, set)| format!("section {id} {}", words(*set)))
        .collect();
    each.extend(own.map(|i| format!("the jumper {}", words(i))));
    each.join(", ")
}

/// What a check says of the jumpers with more combinations of the sets at their
/// ends than are taken (`more`, [`JumperWays::more`]); `worse`: what such a
/// jumper can do in one left out. None: no such jumper.
pub(crate) fn more_note(more: Vec<(String, usize)>, worse: &str) -> Option<String> {
    let more: Vec<String> = (more.into_iter())
        .map(|(id, n)| format!("{id} ({n} combinations)"))
        .collect();
    (!more.is_empty()).then(|| {
        format!(
            "NOT ALL CHECKED, NOT ON THE SAFE SIDE: Parameters per route: of the sets at the ends \
             of a jumper and of those solved with it {} combinations are taken (those with every \
             section under one set first); left out: the others, in one of which the jumper can \
             {worse}; safe: the same parameters on the routes these jumpers are on: {}",
            ohl_loads::each_set::MAX_STATES,
            crate::internal::first_ten(more, ", ")
        )
    })
}

/// The parameter sets a part, or a fitting, is measured under; empty on a line of
/// one set.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct State {
    /// The sections it hangs from, each with its set.
    pub(crate) sections: Vec<(String, usize)>,
    /// Of a jumper: the set of its own values.
    pub(crate) jumper: Option<usize>,
    /// A string two sections share, solved under a set that is the other
    /// section's alone: measured with every part, whatever that one is under.
    pub(crate) shared: bool,
}

impl State {
    /// Whether the part and `other` can be there at the same time: no section
    /// is under two sets at once.
    pub(crate) fn beside(&self, other: &Self) -> bool {
        self.shared
            || other.shared
            || (other.sections.iter())
                .all(|(id, set)| self.sections.iter().all(|(x, i)| x != id || i == set))
    }
}

/// What to solve of a line besides what is drawn.
#[derive(Debug, Clone)]
pub struct Sets {
    sets: ParameterSets,
    /// Each section's place in the line.
    place: HashMap<String, usize>,
    again: Vec<SolvedAgain>,
    /// The strings with volumes as each of [`Sets::again`] has them.
    fits: Vec<Vec<StringFit>>,
    jumpers: JumperWays,
}

/// A weather case solved in them ([`Sets::solve`]).
#[derive(Debug, Clone)]
pub struct CaseSets<'a> {
    pub(crate) of: &'a Sets,
    /// Per set of [`Sets::again`]: the sections solved under it.
    pub(crate) sections: Vec<Vec<SectionShape>>,
    pub(crate) jumpers: Vec<JumperWay>,
    /// What could not be solved, each **NOT CHECKED** with its set.
    pub not_solved: Vec<String>,
}

impl Sets {
    /// Of `line`, for its structures `with_body` (those checked); `insulators`:
    /// the library of the volumes on the strings. None: nothing can be under
    /// another set than drawn.
    ///
    /// Expected cost: none when no route carries parameters; else the sets of
    /// the line, a pass over its jumpers and per set a copy of its part.
    pub fn of(
        line: &Line,
        insulators: &ohl_structures::InsulatorLibrary,
        with_body: &HashSet<&str>,
    ) -> Option<Self> {
        if !line.has_route_parameters() {
            return None;
        }
        let sets = line.parameter_sets();
        if sets.is_trivial() {
            return None;
        }
        let at = |s: &ohl_line::Section| {
            (s.points.iter()).any(|p| with_body.contains(p.structure.as_str()))
        };
        let again = crate::parameter_sets::solves_again_of_strings(line, &at, false);
        let jumpers = JumperWays::of(line, &|j| {
            [&j.from, &j.to]
                .into_iter()
                .filter_map(|e| e.structure())
                .any(|s| with_body.contains(s))
        });
        if again.is_empty() && jumpers.is_empty() {
            return None;
        }
        Some(Self {
            sets,
            place: (line.sections.iter().enumerate())
                .map(|(k, s)| (s.id.clone(), k))
                .collect(),
            fits: (again.iter())
                .map(|a| string_fits(&a.line, insulators))
                .collect(),
            again,
            jumpers,
        })
    }

    /// Per weather case of `solved` (its sections and jumpers as drawn) the
    /// sections and the jumpers in every other state. `stopped`: as
    /// [`JumperWays::solve`]'s; an error then.
    ///
    /// Expected cost: per case and set a solve of the sections that can be under
    /// it, and [`JumperWays::solve`].
    pub fn solve(
        &self,
        line: &Line,
        library: &ohl_cables::Library,
        solved: &[(&WeatherCase, &[SectionShape], &[JumperShape])],
        stopped: &(dyn Fn() -> bool + Sync),
    ) -> Result<Vec<CaseSets<'_>>, String> {
        let mut out = Vec::with_capacity(solved.len());
        for (case, drawn, _) in solved {
            // (One not solved as drawn is said there.)
            let drawn: HashSet<&str> = drawn.iter().map(|s| s.section.as_str()).collect();
            let mut of_case = CaseSets {
                of: self,
                sections: Vec::with_capacity(self.again.len()),
                jumpers: Vec::new(),
                not_solved: Vec::new(),
            };
            for a in &self.again {
                if stopped() {
                    return Err("cancelled".into());
                }
                let results = ohl_line::solve::solve_line(&a.line, library, case);
                let mut shapes = Vec::new();
                for (section, r) in a.line.sections.iter().zip(results) {
                    if !a.takes(&section.id) || !drawn.contains(section.id.as_str()) {
                        continue;
                    }
                    match crate::implausible::real_section(&a.line, section, library, case, r) {
                        Ok(s) => shapes.push(s),
                        Err(e) => of_case.not_solved.push(format!(
                            "{}: \"{}\": section {} under {}: not solved: {e}",
                            crate::not_checked::MARK,
                            case.name,
                            section.id,
                            a.set.words
                        )),
                    }
                }
                a.keep(&mut shapes);
                of_case.sections.push(shapes);
            }
            out.push(of_case);
        }
        let cases: Vec<&WeatherCase> = solved.iter().map(|(c, _, _)| *c).collect();
        // (By case: each section under each set.)
        let mut by_set: Vec<HashMap<(&str, usize), &SectionShape>> = Vec::new();
        for ((_, drawn, _), of_case) in solved.iter().zip(&out) {
            let mut of: HashMap<(&str, usize), &SectionShape> = HashMap::new();
            for (a, shapes) in self.again.iter().zip(&of_case.sections) {
                for s in shapes
                    .iter()
                    .filter(|s| a.set.sections.contains(&s.section))
                {
                    of.insert((&s.section, a.set.set), s);
                }
            }
            for s in *drawn {
                if let Some(&k) = self.place.get(&s.section) {
                    of.insert((&s.section, self.sets.governing(k)), s);
                }
            }
            by_set.push(of);
        }
        let shape = |c: usize, id: &str, set: usize| by_set[c].get(&(id, set)).copied();
        let jumpers = self.jumpers.solve(line, library, &cases, &shape, stopped);
        if stopped() {
            return Err("cancelled".into());
        }
        for ((of_case, ways), (case, _, drawn)) in out.iter_mut().zip(jumpers).zip(solved) {
            let drawn: HashSet<&str> = drawn.iter().map(|j| j.jumper.as_str()).collect();
            let mut failed: BTreeMap<String, (usize, String)> = BTreeMap::new();
            for mut way in ways {
                if !drawn.contains(way.jumper.as_str()) {
                    continue;
                }
                way.solved = crate::implausible::real_jumper(way.solved);
                if let Err(e) = &way.solved {
                    let words = self.jumper_words(&way);
                    let first = || (0, format!("{words}: {e}"));
                    failed.entry(way.jumper.clone()).or_insert_with(first).0 += 1;
                }
                of_case.jumpers.push(way);
            }
            for (jumper, (n, first)) in failed {
                of_case.not_solved.push(format!(
                    "{}: \"{}\": jumper {jumper} not solved in {n} of the combinations of the \
                     parameters at its ends, the first {first}",
                    crate::not_checked::MARK,
                    case.name,
                ));
            }
        }
        Ok(out)
    }

    /// Section `id`, or a string it shares with another one, can be under
    /// several sets.
    fn several(&self, id: &str) -> bool {
        self.again.iter().any(|a| a.takes(id))
    }

    /// The jumpers that hang in several states: the one each is drawn in (the
    /// sections at its ends with their sets, the set of its own values).
    pub(crate) fn drawn_jumpers(&self, line: &Line) -> HashMap<String, State> {
        (self.jumpers.drawn(line).into_iter())
            .map(|(id, sections, own)| {
                let state = State {
                    sections,
                    jumper: Some(own),
                    shared: false,
                };
                (id, state)
            })
            .collect()
    }

    /// The parameters of a part measured in the state `part`, nearest to a
    /// fitting in the state `fitting` (none: to a member). None: both always
    /// under one and the same.
    pub(crate) fn under(&self, part: &State, fitting: Option<&State>) -> Option<Under> {
        let several =
            |s: &State| s.jumper.is_some() || s.sections.iter().any(|(id, _)| self.several(id));
        let mut words = Vec::new();
        if several(part) {
            words.push(self.state_words(&part.sections, part.jumper));
        }
        let mut sections = part.sections.clone();
        if let Some(f) = fitting {
            if several(f) && !f.sections.iter().all(|x| part.sections.contains(x)) {
                words.push(format!(
                    "the fitting {}",
                    self.state_words(&f.sections, None)
                ));
            }
            let more = f.sections.iter().filter(|x| !part.sections.contains(x));
            sections.extend(more.cloned().collect::<Vec<_>>());
        }
        (!words.is_empty()).then(|| Under {
            words: words.join(", "),
            sections,
            jumper: part.jumper,
        })
    }

    /// Section `id` of `case` as solved under `set`; none: as drawn.
    pub(crate) fn shape<'a>(
        &self,
        case: &'a CaseSets,
        id: &str,
        set: usize,
    ) -> Option<&'a SectionShape> {
        (self.again.iter().zip(&case.sections))
            .filter(|(a, _)| a.set.set == set && a.takes(id))
            .find_map(|(_, shapes)| shapes.iter().find(|s| s.section == id))
    }

    /// The set section `id` is drawn with.
    pub(crate) fn drawn(&self, id: &str) -> usize {
        self.place.get(id).map_or(0, |&k| self.sets.governing(k))
    }

    /// The sets solved again, each with the strings with volumes as it has
    /// them.
    pub(crate) fn again(&self) -> impl Iterator<Item = (&SolvedAgain, &[StringFit])> {
        self.again.iter().zip(self.fits.iter().map(Vec::as_slice))
    }

    /// The state of a jumper: "under route B's parameters", or each section's
    /// and the jumper's own.
    fn jumper_words(&self, way: &JumperWay) -> String {
        self.state_words(&way.sections, Some(way.own))
    }

    /// The state of `sections` (and of a jumper of the set `own`) in words.
    pub(crate) fn state_words(&self, sections: &[(String, usize)], own: Option<usize>) -> String {
        words_of(&self.sets, sections, own)
    }

    /// What the check says of them: what is kept, what is left out.
    pub(crate) fn notes(&self, line: &Line, checked: Vec<&str>) -> Vec<String> {
        let several: Vec<&str> = (checked.iter().copied())
            .filter(|s| self.several(s))
            .collect();
        let mut out = Vec::new();
        if !several.is_empty() {
            out.push(format!(
                "Section(s) {} on routes of different parameters: their wires and strings under \
                 each set their routes give, beside the fittings of other sections' strings under \
                 each of theirs, and the jumpers in every combination of the sets at their ends; \
                 per part, weather case and rule the worst is kept and its parameters named (the \
                 safe side; Criteria › Parameters per route).",
                crate::solve_notes::named(&several)
            ));
        }
        out.extend(more_note(
            self.jumpers.more(line),
            "hang nearer to the structure",
        ));
        out.extend(crate::parameter_sets::joined_note(
            line,
            checked,
            false,
            "bring a live part nearer to the structure",
        ));
        out
    }
}

/// What the check says of the structures whose routes' library sets hold
/// different versions of their type: the body of one of them is measured to.
pub(crate) fn several_bodies_note(line: &Line, checked: &HashSet<&str>) -> Option<String> {
    let of: Vec<String> = (ohl_loads::route_types::of_several_types(line).into_iter())
        .map(|(s, _)| s)
        .filter(|s| checked.contains(s.as_str()))
        .collect();
    (!of.is_empty()).then(|| {
        format!(
            "NOT ON THE SAFE SIDE: structure(s) {} are on routes whose library sets hold different \
             versions of their type; each is measured to the body of one version, the one it is \
             drawn with. Left out: the members of the other versions, which can lie nearer to a \
             live part. Safe: one version of the type for these routes, or the check once with \
             each (Criteria › Parameters per route)",
            crate::solve_notes::named(&of.iter().collect::<Vec<_>>())
        )
    })
}

#[cfg(test)]
mod tests;
