// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Where the jumpers hang when the sections at their ends are each under a
//! parameter set of its own** (`docs/theory/route-parameters.md`, 2027-01-01).
//!
//! A jumper joins two sections. Each of them hangs under one of the sets its
//! own routes give, and the jumper with them: its two ends move apart or
//! together, and it hangs deeper or higher than where both are under one set.
//! So a check of the jumpers by themselves (against a structure's body) takes
//! every combination of the sets of the sections at its ends, the jumper's own
//! values (the stiffness of its strings, its wind) under each of the sets in the
//! combination: [`JumperWays`]. Jumpers solved together (one hangs on another,
//! several on a post that gives way or a hinged one, or they meet at a point no
//! section ends at) take the combinations of all their ends.
//!
//! At most [`MAX_STATES`] of them per weather case, those with every section
//! that can be under one set under it first; [`JumperWays::more`] names the
//! jumpers with more.

use std::collections::{BTreeMap, BTreeSet};

use ohl_line::jumper::JumperShape;
use ohl_line::parameters::{ParameterSets, SetPart};
use ohl_line::solve::SectionShape;
use ohl_line::{Jumper, Line};
use ohl_weather::WeatherCase;

use crate::each_set::{MAX_STATES, combinations, root};
use crate::jumper_sets::{at_ends, drawn_under, of, side_by_side, solve_these, under_set};

/// Jumpers solved together and the states they are taken in.
#[derive(Debug, Clone)]
struct Group {
    /// The jumpers (their numbers).
    jumpers: Vec<usize>,
    /// The set each of them is drawn under.
    drawn: Vec<usize>,
    /// The sections at their ends (their places).
    sections: Vec<usize>,
    /// The states taken, but the one drawn.
    ways: Vec<Way>,
    /// How many states there are, the one drawn among them.
    count: usize,
}

/// One state of a [`Group`].
#[derive(Debug, Clone, PartialEq, Eq)]
struct Way {
    /// The set the jumpers' own values are of.
    own: usize,
    /// The set each of the group's sections is under.
    of: Vec<usize>,
}

/// The states to solve the jumpers of a line in besides the one they are drawn
/// in (the module's notes).
#[derive(Debug, Clone)]
pub struct JumperWays {
    sets: ParameterSets,
    groups: Vec<Group>,
}

/// Sections (ids), each with the set it is under ([`ParameterSets::sets`]).
pub type Under = Vec<(String, usize)>;

/// One jumper in one of them, in one weather case.
#[derive(Debug, Clone)]
pub struct JumperWay {
    /// The jumper's id.
    pub jumper: String,
    /// The set its own values are of ([`ParameterSets::sets`]).
    pub own: usize,
    /// The sections at its ends (and of the jumpers solved with it), each with
    /// the set it is under.
    pub sections: Under,
    /// Where it hangs; an error: why it is not solved.
    pub solved: Result<JumperShape, String>,
}

/// The states of sections that may each be under the sets `own`, the jumpers
/// between them under each set of a state: at most [`MAX_STATES`], and how many
/// there are.
fn ways(own: &[&[usize]]) -> (Vec<Way>, usize) {
    let union: BTreeSet<usize> = own.iter().copied().flatten().copied().collect();
    let product =
        |of: &dyn Fn(&&[usize]) -> usize| own.iter().fold(1_usize, |n, o| n.saturating_mul(of(o)));
    let all = product(&|o| o.len());
    // (Those in which the set is someone's.)
    let count = union.iter().fold(0_usize, |n, i| {
        let without = product(&|o| o.iter().filter(|x| *x != i).count());
        n.saturating_add(all.saturating_sub(without))
    });
    let one = union.iter().map(|i| Way {
        own: *i,
        of: (own.iter())
            .map(|o| if o.contains(i) { *i } else { o[0] })
            .collect(),
    });
    let sizes: Vec<usize> = own.iter().map(|o| o.len()).collect();
    let each = combinations(&sizes).flat_map(|c| {
        let of: Vec<usize> = c.iter().zip(own).map(|(&i, o)| o[i]).collect();
        let sets: BTreeSet<usize> = of.iter().copied().collect();
        (sets.into_iter())
            .map(|own| Way {
                own,
                of: of.clone(),
            })
            .collect::<Vec<_>>()
    });
    let mut out: Vec<Way> = Vec::new();
    for w in one.chain(each) {
        if out.len() == MAX_STATES {
            break;
        }
        if !out.contains(&w) {
            out.push(w);
        }
    }
    (out, count)
}

impl JumperWays {
    /// Of the jumpers of `line` that `on` says, with those solved together with
    /// them; empty for a line of one set.
    ///
    /// Expected cost: none when no route carries parameters; else the sets of
    /// the line and a pass over its jumpers.
    pub fn of(line: &Line, on: &dyn Fn(&Jumper) -> bool) -> Self {
        let one_set = line.jumpers.is_empty() || !line.has_route_parameters();
        let sets = match one_set {
            true => ParameterSets {
                sets: Vec::new(),
                of_section: Vec::new(),
                governing_set: Vec::new(),
                own: Vec::new(),
            },
            false => line.parameter_sets(),
        };
        let mut out = Self {
            sets,
            groups: Vec::new(),
        };
        if out.sets.is_trivial() {
            return out;
        }
        let sets = &out.sets;
        let (mut met, sections) = at_ends(line);
        let pivots = ohl_line::post::jumper_pivots(line);
        let hinged: BTreeSet<&str> = (pivots.0.iter().map(|p| p.structure.as_str()))
            .chain(pivots.1.iter().map(|(s, _, _)| s.as_str()))
            .collect();
        let mut first_at: BTreeMap<&str, usize> = BTreeMap::new();
        for (k, j) in line.jumpers.iter().enumerate() {
            for p in j.points() {
                if let Some(at) = hinged.get(p.structure.as_str()) {
                    crate::each_set::join(&mut met, *first_at.entry(at).or_insert(k), k);
                }
            }
        }
        let mut together: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for k in 0..line.jumpers.len() {
            together.entry(root(&met, k)).or_default().push(k);
        }
        let drawn = drawn_under(line, sets);
        let own = of(line, sets);
        out.groups = (together.into_values())
            .filter(|jumpers| jumpers.iter().any(|&k| on(&line.jumpers[k])))
            .filter_map(|jumpers| {
                let at: BTreeSet<usize> = (jumpers.iter())
                    .flat_map(|&k| sections[k].iter().copied())
                    .collect();
                let at: Vec<usize> = at.into_iter().collect();
                let (mut ways, count) = if at.is_empty() {
                    let own = &own[jumpers[0]];
                    let way = |&own: &usize| Way { own, of: vec![] };
                    (own.iter().map(way).collect(), own.len())
                } else {
                    let own: Vec<&[usize]> = at.iter().map(|&k| &*sets.own[k]).collect();
                    ways(&own)
                };
                let governing: Vec<usize> = at.iter().map(|&k| sets.governing(k)).collect();
                ways.retain(|w| w.of != governing || jumpers.iter().any(|&k| drawn[k] != w.own));
                (!ways.is_empty()).then(|| Group {
                    drawn: jumpers.iter().map(|&k| drawn[k]).collect(),
                    jumpers,
                    sections: at,
                    ways,
                    count,
                })
            })
            .collect();
        out
    }

    /// None.
    pub fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }

    /// The jumpers with several states, each as it is drawn: its id, the
    /// sections at its ends with their sets, the set of its own values.
    pub fn drawn(&self, line: &Line) -> Vec<(String, Under, usize)> {
        let mut out = Vec::new();
        for g in &self.groups {
            let sections: Under = (g.sections.iter())
                .map(|&k| (line.sections[k].id.clone(), self.sets.governing(k)))
                .collect();
            for (&k, &own) in g.jumpers.iter().zip(&g.drawn) {
                out.push((line.jumpers[k].id.clone(), sections.clone(), own));
            }
        }
        out
    }

    /// The jumpers (ids) with more states than the [`MAX_STATES`] taken, and how
    /// many each has.
    pub fn more(&self, line: &Line) -> Vec<(String, usize)> {
        (self.groups.iter().filter(|g| g.count > MAX_STATES))
            .flat_map(|g| {
                g.jumpers
                    .iter()
                    .map(|&k| (line.jumpers[k].id.clone(), g.count))
            })
            .collect()
    }

    /// The jumpers of `line` (the one of [`JumperWays::of`]) in each state, per
    /// weather case of `cases`: `shape` gives section `id` solved in the case
    /// with that number under a set. At calculation level 2, on the part of the
    /// line that what joins them reads. `stopped`: asked before each group; once
    /// it says so, nothing more is solved.
    ///
    /// Expected cost: per group of jumpers a copy of its part of the line and,
    /// for each weather case and state, one solve of its jumpers; on all cores.
    pub fn solve<'s>(
        &self,
        line: &Line,
        library: &ohl_cables::Library,
        cases: &[&WeatherCase],
        shape: &(dyn Fn(usize, &str, usize) -> Option<&'s SectionShape> + Sync),
        stopped: &(dyn Fn() -> bool + Sync),
    ) -> Vec<Vec<JumperWay>> {
        let mut out: Vec<Vec<JumperWay>> = vec![Vec::new(); cases.len()];
        if self.groups.is_empty() || cases.is_empty() {
            return out;
        }
        let index = ohl_line::index::LineIndex::of(line);
        let each: Vec<usize> = (0..self.groups.len()).collect();
        let solved = side_by_side(&each, ohl_core::parallel::count(), |g| match stopped() {
            true => Vec::new(),
            false => self.solve_group(&self.groups[g], line, &index, library, cases, shape),
        });
        for of_group in solved {
            for (c, way) in of_group {
                out[c].push(way);
            }
        }
        out
    }

    /// [`JumperWays::solve`] of `group`: each jumper with its case's number.
    fn solve_group<'s>(
        &self,
        group: &Group,
        line: &Line,
        index: &ohl_line::index::LineIndex,
        library: &ohl_cables::Library,
        cases: &[&WeatherCase],
        shape: &(dyn Fn(usize, &str, usize) -> Option<&'s SectionShape> + Sync),
    ) -> Vec<(usize, JumperWay)> {
        // The jumpers and the sets as the part numbers them (none: not all of
        // them are in it).
        let in_part = |part: &Line| {
            let sets = part.parameter_sets();
            let jumpers = (group.jumpers.iter())
                .map(|&k| (part.jumpers.iter()).position(|j| j.id == line.jumpers[k].id))
                .collect::<Option<Vec<usize>>>()?;
            let of = (group.ways.iter())
                .map(|w| {
                    let wanted = &self.sets.sets[w.own].0;
                    Some((w.own, sets.sets.iter().position(|(p, _)| p == wanted)?))
                })
                .collect::<Option<BTreeMap<usize, usize>>>()?;
            Some((sets, jumpers, of))
        };
        let exact: BTreeSet<usize> = group.sections.iter().copied().collect();
        let part = (!exact.is_empty())
            .then(|| SetPart::from_exact(line, index, exact))
            .flatten();
        let found = part
            .as_ref()
            .and_then(|p| Some((&p.line, in_part(&p.line)?)));
        let whole = || {
            let same = (0..self.sets.sets.len()).map(|i| (i, i)).collect();
            (line, (self.sets.clone(), group.jumpers.clone(), same))
        };
        let (part, (sets, jumpers, number)) = found.unwrap_or_else(whole);
        // The set each section of the part is drawn with.
        let drawn: Vec<(&str, usize)> = (part.sections.iter())
            .filter_map(|s| {
                let k = index.position(ohl_line::index::Of::Section, &s.id)?;
                Some((s.id.as_str(), self.sets.governing(k)))
            })
            .collect();
        let ids: Vec<&str> = (group.sections.iter())
            .map(|&k| line.sections[k].id.as_str())
            .collect();
        let mut out = Vec::new();
        let owns: BTreeSet<usize> = group.ways.iter().map(|w| w.own).collect();
        for own in owns {
            let under = under_set(part, &sets, number[&own], &jumpers);
            for way in group.ways.iter().filter(|w| w.own == own) {
                let of: BTreeMap<&str, usize> =
                    ids.iter().copied().zip(way.of.iter().copied()).collect();
                let sections: Under = of
                    .iter()
                    .map(|(id, set)| ((*id).to_owned(), *set))
                    .collect();
                for (c, case) in cases.iter().enumerate() {
                    let shapes: Vec<SectionShape> = (drawn.iter())
                        .filter_map(|(id, set)| {
                            shape(c, id, of.get(id).copied().unwrap_or(*set)).cloned()
                        })
                        .collect();
                    let missing = ids
                        .iter()
                        .find(|id| !shapes.iter().any(|s| s.section == **id));
                    let mut solved = match missing {
                        None => solve_these(&under, library, case, &shapes, &jumpers),
                        Some(_) => Vec::new(),
                    };
                    for (&k, &n) in group.jumpers.iter().zip(&jumpers) {
                        let result = match missing {
                            Some(id) => Err(format!("section {id} at its end is not solved")),
                            None => match solved.get_mut(n).and_then(Option::take) {
                                Some(r) => r.map_err(|e| e.to_string()),
                                None => Err("not solved".to_owned()),
                            },
                        };
                        out.push((
                            c,
                            JumperWay {
                                jumper: line.jumpers[k].id.clone(),
                                own,
                                sections: sections.clone(),
                                solved: result,
                            },
                        ));
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// By hand: a jumper between two sections of two sets each has the two
    /// with one set for all, and two sections apart with the jumper under
    /// either one: 2 + 2 · 2. Seven such sections: 2 · (2⁷ − 1) = 254, the first
    /// two those of one set. A section of one set and one of two: 1 + 2.
    #[test]
    fn the_states_of_sections_under_several_sets() {
        let (two, n) = ways(&[&[0, 1], &[0, 1]]);
        assert_eq!((two.len(), n), (6, 6));
        let way = |own, of: &[usize]| Way {
            own,
            of: of.to_vec(),
        };
        assert_eq!(two[..2], [way(0, &[0, 0]), way(1, &[1, 1])]);
        for w in [way(0, &[0, 1]), way(1, &[0, 1]), way(0, &[1, 0])] {
            assert!(two.contains(&w));
        }
        let (seven, n) = ways(&[&[0, 1][..]; 7]);
        assert_eq!((seven.len(), n), (MAX_STATES, 254));
        assert_eq!(seven[..2], [way(0, &[0; 7]), way(1, &[1; 7])]);
        let (three, n) = ways(&[&[0], &[0, 1]]);
        assert_eq!((three.len(), n), (3, 3));
    }
}
