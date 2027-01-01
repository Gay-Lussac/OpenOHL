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
//!
//! Two ways to solve them: [`JumperWays::solve`] in weather cases whose
//! sections the caller has under every set, and [`JumperWays::each`], one state
//! after the other as a small line to solve by oneself ([`Way`]): what a check
//! of many wind positions, or along the wind, needs.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

use ohl_core::budget::Budget;
use ohl_line::index::LineIndex;
use ohl_line::jumper::{JumperShape, WindPath};
use ohl_line::parameters::{ParameterSets, SetPart};
use ohl_line::solve::SectionShape;
use ohl_line::{Jumper, Line, LineError};
use ohl_weather::WeatherCase;

use crate::each_set::{MAX_STATES, combinations, root};
use crate::jumper_sets::{
    at_ends, drawn_under, of, side_by_side, solve_these, solve_these_on, under_set,
};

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
    ways: Vec<State>,
    /// How many states there are, the one drawn among them.
    count: usize,
}

/// One state of a [`Group`].
#[derive(Debug, Clone, PartialEq, Eq)]
struct State {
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
fn ways(own: &[&[usize]]) -> (Vec<State>, usize) {
    let union: BTreeSet<usize> = own.iter().copied().flatten().copied().collect();
    let product =
        |of: &dyn Fn(&&[usize]) -> usize| own.iter().fold(1_usize, |n, o| n.saturating_mul(of(o)));
    let all = product(&|o| o.len());
    // (Those in which the set is someone's.)
    let count = union.iter().fold(0_usize, |n, i| {
        let without = product(&|o| o.iter().filter(|x| *x != i).count());
        n.saturating_add(all.saturating_sub(without))
    });
    let one = union.iter().map(|i| State {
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
            .map(|own| State {
                own,
                of: of.clone(),
            })
            .collect::<Vec<_>>()
    });
    let mut out: Vec<State> = Vec::new();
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
                    let way = |&own: &usize| State { own, of: vec![] };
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
        let index = LineIndex::of(line);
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
        index: &LineIndex,
        library: &ohl_cables::Library,
        cases: &[&WeatherCase],
        shape: &(dyn Fn(usize, &str, usize) -> Option<&'s SectionShape> + Sync),
    ) -> Vec<(usize, JumperWay)> {
        let mut out = Vec::new();
        let each = self.each_of_group(group, line, index, &mut |way| {
            let sections = way.sections();
            for (c, case) in cases.iter().enumerate() {
                let shapes: Vec<SectionShape> = (way.part.drawn.iter())
                    .filter_map(|(id, set)| shape(c, id, way.set_of(id).unwrap_or(*set)).cloned())
                    .collect();
                let missing = (sections.iter())
                    .map(|(id, _)| id)
                    .find(|id| !shapes.iter().any(|s| s.section == **id));
                let on = &way.part.jumpers;
                let mut solved = match missing {
                    None => solve_these(way.line(), library, case, &shapes, on),
                    Some(_) => Vec::new(),
                };
                for (&k, &n) in group.jumpers.iter().zip(on) {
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
                            own: way.own(),
                            sections: sections.clone(),
                            solved: result,
                        },
                    ));
                }
            }
            Ok::<(), std::convert::Infallible>(())
        });
        match each {
            Ok(()) => out,
            Err(never) => match never {},
        }
    }

    /// How many groups of jumpers solved together there are
    /// ([`JumperWays::each`]).
    pub fn groups(&self) -> usize {
        self.groups.len()
    }

    /// How many states the groups have together, those drawn left out.
    pub fn states(&self) -> usize {
        self.groups.iter().map(|g| g.ways.len()).sum()
    }

    /// The sets of the line ([`ParameterSets::words`] names one).
    pub fn sets(&self) -> &ParameterSets {
        &self.sets
    }

    /// Group `g` ([`JumperWays::groups`]) of `line` (the one of
    /// [`JumperWays::of`], indexed by `index`) in each of its states but the one
    /// drawn, one after the other, until `f` gives an error.
    ///
    /// Expected cost: a copy of the group's part of the line and one per set
    /// its jumpers take.
    pub fn each<E>(
        &self,
        g: usize,
        line: &Line,
        index: &LineIndex,
        f: &mut dyn FnMut(&Way<'_>) -> Result<(), E>,
    ) -> Result<(), E> {
        self.each_of_group(&self.groups[g], line, index, f)
    }

    /// [`JumperWays::each`] of `group`.
    fn each_of_group<E>(
        &self,
        group: &Group,
        line: &Line,
        index: &LineIndex,
        f: &mut dyn FnMut(&Way<'_>) -> Result<(), E>,
    ) -> Result<(), E> {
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
        let part = GroupPart {
            line: part,
            all: &self.sets,
            jumpers,
            drawn: (part.sections.iter())
                .filter_map(|s| {
                    let k = index.position(ohl_line::index::Of::Section, &s.id)?;
                    Some((s.id.as_str(), self.sets.governing(k)))
                })
                .collect(),
            sections: (group.sections.iter())
                .map(|&k| line.sections[k].id.as_str())
                .collect(),
            solved: Mutex::default(),
        };
        let owns: BTreeSet<usize> = group.ways.iter().map(|w| w.own).collect();
        let mut place = 0;
        for own in owns {
            let under = under_set(part.line, &sets, number[&own], &part.jumpers);
            for state in group.ways.iter().filter(|w| w.own == own) {
                f(&Way {
                    part: &part,
                    line: &under,
                    state,
                    place,
                })?;
                place += 1;
            }
        }
        Ok(())
    }
}

/// What the states of a [`Group`] are solved on.
struct GroupPart<'a> {
    /// The part of the line (each route's own parameters still).
    line: &'a Line,
    /// The whole line's sets.
    all: &'a ParameterSets,
    /// The group's jumpers by their numbers in the part.
    jumpers: Vec<usize>,
    /// The sections of the part, each with the set it is drawn with.
    drawn: Vec<(&'a str, usize)>,
    /// The sections at the jumpers' ends.
    sections: Vec<&'a str>,
    /// The part solved ([`Way::solve_sections`]), by the weather case and the
    /// set (None: each section under the one it is drawn with).
    solved: Mutex<HashMap<(String, Option<usize>), Solved>>,
}

/// The sections of a part, solved.
type Solved = Arc<Vec<Result<SectionShape, LineError>>>;

/// One state of jumpers solved together, each section at their ends under one
/// of its sets, as a small line to solve ([`JumperWays::each`]).
pub struct Way<'a> {
    part: &'a GroupPart<'a>,
    line: &'a Cow<'a, Line>,
    state: &'a State,
    place: usize,
}

impl Way<'_> {
    /// The line it is solved on: the part that what joins the jumpers reads,
    /// under the set of their own values.
    pub fn line(&self) -> &Line {
        self.line
    }

    /// The jumpers (their numbers in [`Way::line`]).
    pub fn jumpers(&self) -> &[usize] {
        &self.part.jumpers
    }

    /// Its place among the states of its jumpers.
    pub fn place(&self) -> usize {
        self.place
    }

    /// The set of the jumpers' own values.
    pub fn own(&self) -> usize {
        self.state.own
    }

    /// The set section `id` is under; none: as it is drawn.
    fn set_of(&self, id: &str) -> Option<usize> {
        let k = self.part.sections.iter().position(|x| *x == id)?;
        Some(self.state.of[k])
    }

    /// The sections at the jumpers' ends, each with its set.
    pub fn sections(&self) -> Under {
        let of: BTreeMap<&str, usize> = (self.part.sections.iter().copied())
            .zip(self.state.of.iter().copied())
            .collect();
        (of.iter())
            .map(|(id, set)| ((*id).to_owned(), *set))
            .collect()
    }

    /// The sections of [`Way::line`] solved in `case`, in its order, each under
    /// its set in this state; what the other states of the jumpers have solved
    /// is taken from them.
    ///
    /// Expected cost: one solve of the part per set, once per weather case.
    pub fn solve_sections(
        &self,
        library: &ohl_cables::Library,
        case: &WeatherCase,
        budget: &Budget,
    ) -> Vec<Result<SectionShape, LineError>> {
        let key = format!("{case:?}");
        let under = |set: Option<usize>| -> Solved {
            let kept = || self.part.solved.lock().unwrap_or_else(|e| e.into_inner());
            let key = (key.clone(), set);
            if let Some(s) = kept().get(&key) {
                return Arc::clone(s);
            }
            let line = match set {
                None => Cow::Borrowed(self.part.line),
                Some(i) => Cow::Owned(self.part.line.with_parameters(&self.part.all.sets[i].0)),
            };
            let s = ohl_line::solve::solve_line_with(&line, library, case, budget);
            let s = Arc::new(s);
            kept().insert(key, Arc::clone(&s));
            s
        };
        let mut out = (*under(None)).clone();
        for (k, s) in self.part.line.sections.iter().enumerate() {
            let drawn = |set: &usize| self.part.drawn.contains(&(s.id.as_str(), *set));
            if let Some(set) = self.set_of(&s.id).filter(|set| !drawn(set)) {
                out[k] = under(Some(set))[k].clone();
            }
        }
        out
    }

    /// The jumpers in `case` on the sections' `shapes`
    /// ([`Way::solve_sections`]) along `path`, in the order of
    /// [`Way::jumpers`], on at most `threads` threads.
    ///
    /// Expected cost: one solve of each of the jumpers and those they hang on.
    pub fn solve(
        &self,
        library: &ohl_cables::Library,
        case: &WeatherCase,
        shapes: &[SectionShape],
        path: WindPath,
        threads: usize,
    ) -> Vec<Result<JumperShape, LineError>> {
        let on = self.jumpers();
        let mut solved = solve_these_on(self.line, library, case, shapes, on, path, threads);
        let none = || LineError::Invalid("not solved".into());
        (on.iter())
            .map(|&n| solved[n].take().unwrap_or_else(|| Err(none())))
            .collect()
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
        let way = |own, of: &[usize]| State {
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
