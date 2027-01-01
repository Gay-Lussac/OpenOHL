// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The wire clearances of a line whose routes carry parameters of their own
//! (roadmap O17, C3; `docs/theory/route-parameters.md`): which sections are
//! checked again, and under which set. One copy for OHL-Design, the command
//! line and the server's scoped checks (2026-12-24: before, only OHL-Design
//! checked again, and the others took the first route's set).
//!
//! **Two wires, each under a set of its own** ([`EachUnder`], 2026-12-25). A
//! distance between two wires depends on where those two hang and on nothing
//! else, and a section hangs where it does under one of the sets it takes
//! ([`ohl_line::parameters::ParameterSets::of_section`]). So the pairs of (section, set) are all
//! there is: every wire of every section under every set it takes is put into
//! one list ([`EachUnder::together`]), and the checks between wires run once on
//! that list, a pair being two different sections under two different sets
//! ([`Under::pair`]). Two under the same set are in that set's own run, two
//! drawn as they are in the first; no combination of three wires or more can
//! bring two of them nearer than their own pair does. Nothing is solved that
//! the runs under each set do not solve.
//!
//! What is not one of these states is a section *solved together* with another
//! one, each under a set of its own ([`EachUnder::left_out`]): an assembly, a
//! spacer or a jumper joins them. The structures do not: every clearance check
//! solves the wires on rigid structures, at every calculation level, and says
//! so ([`crate::rigid_structures`]); one wire's pull moves no other through
//! its tower there.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ohl_line::Line;
use ohl_line::index::LineIndex;
use ohl_line::parameters::{Parameters, SetPart, SetParts};
use ohl_line::solve::SectionShape;

use crate::checks::{PairResult, Wire};
use crate::rules::{Rule, Target};

/// A set some sections are checked again under.
#[derive(Debug, Clone, PartialEq)]
pub struct Again {
    /// Its place among the line's sets ([`ohl_line::parameters::ParameterSets::sets`]).
    pub set: usize,
    /// The set in words: "route B's parameters".
    pub words: String,
    /// The set: the line is solved under it with
    /// [`ohl_line::Line::with_parameters`].
    pub parameters: Parameters,
    /// The sections checked again: solved under this set too, but drawn
    /// with another.
    pub sections: BTreeSet<String>,
    /// The jumpers joined to one of them.
    pub jumpers: BTreeSet<String>,
}

impl Again {
    /// Whether wire `section` (`jumper:ID` for a jumper) is checked again.
    pub fn takes(&self, section: &str) -> bool {
        match section.strip_prefix("jumper:") {
            Some(j) => self.jumpers.contains(j),
            None => self.sections.contains(section),
        }
    }

    /// A weather case's name with the set: "ice, under route B's
    /// parameters".
    pub fn case(&self, case: &str) -> String {
        format!("{case}, under {}", self.words)
    }

    /// What a check that kept the worst says.
    pub fn note(&self) -> String {
        format!(
            "Section(s) {} on routes of different parameters: checked again under {}, the line's \
                other wires within the rules' reach solved under the same parameters; the worst \
                governs (the safe side; Criteria › Parameters per route).",
            crate::solve_notes::named(&self.sections.iter().collect::<Vec<_>>()),
            self.words
        )
    }
}

/// The set a wire is under in a list that holds a section's wires under
/// several ([`EachUnder`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Under {
    /// The set ([`ohl_line::parameters::ParameterSets::sets`]).
    pub set: usize,
    /// It is the one the section is drawn with: as in the first run, every
    /// section under its own first route's set.
    pub drawn: bool,
}

impl Under {
    /// Whether `a` and `b` are a pair to check: any two wires of a list
    /// without sets; else two different sections (jumpers) under two
    /// different sets, but not both as drawn. A section is under one set at a
    /// time, two under the same set are checked in that set's run, and two as
    /// drawn in the first.
    pub fn pair(a: &Wire, b: &Wire) -> bool {
        match (a.under, b.under) {
            (Some(x), Some(y)) => x.set != y.set && !(x.drawn && y.drawn) && a.section != b.section,
            _ => true,
        }
    }
}

/// The wires of a line whose sections take several sets, each under every one
/// it takes, to be checked beside each other (the module's notes).
#[derive(Debug, Clone)]
pub struct EachUnder {
    /// Each set in words.
    words: Vec<String>,
    /// Per section and `jumper:ID`: its place in the line and the set it is
    /// drawn with.
    of: HashMap<String, (usize, usize)>,
    /// The sections solved together with another one, where the two can be
    /// under different sets ([`coupled`]).
    coupled: Vec<String>,
}

impl EachUnder {
    /// Of `line`; none where no section takes several sets: nothing to check
    /// beside what is drawn.
    ///
    /// Expected cost: none when no route carries parameters; else the sets of
    /// the line once and a pass over its jumpers.
    pub fn of(line: &Line) -> Option<Self> {
        if !line.has_route_parameters() {
            return None;
        }
        let sets = line.parameter_sets();
        if sets.several().is_empty() {
            return None;
        }
        let mut of = HashMap::new();
        for (k, s) in line.sections.iter().enumerate() {
            of.insert(s.id.clone(), (k, sets.governing(k)));
        }
        // As every solve takes them ([`ohl_loads::jumper_sets::Drawn`]).
        let hangs = ohl_loads::jumper_sets::drawn_under(line, &sets);
        for ((n, j), set) in line.jumpers.iter().enumerate().zip(hangs) {
            of.insert(format!("jumper:{}", j.id), (line.sections.len() + n, set));
        }
        Some(Self {
            words: (0..sets.sets.len()).map(|i| sets.words(i)).collect(),
            of,
            coupled: (coupled(line, &sets.own, false).into_iter())
                .map(|k| line.sections[k].id.clone())
                .collect(),
        })
    }

    /// `wires` as drawn, each with the set it is under.
    pub fn drawn(&self, wires: &[Wire]) -> Vec<Wire> {
        let under = |w: &Wire| Under {
            set: self.of.get(&w.section).map_or(0, |(_, set)| *set),
            drawn: true,
        };
        (wires.iter())
            .map(|w| Wire {
                under: Some(under(w)),
                ..w.clone()
            })
            .collect()
    }

    /// Of `wires`, solved under `set`, those of the sections checked again
    /// under it.
    pub fn under(set: &Again, wires: &[Wire]) -> Vec<Wire> {
        let under = Some(Under {
            set: set.set,
            drawn: false,
        });
        (wires.iter())
            .filter(|w| set.takes(&w.section))
            .map(|w| Wire { under, ..w.clone() })
            .collect()
    }

    /// The lists of one weather case (one wind position) as one, by
    /// [`EachUnder::place`].
    pub fn together(&self, lists: impl IntoIterator<Item = Vec<Wire>>) -> Vec<Wire> {
        let mut all: Vec<Wire> = lists.into_iter().flatten().collect();
        all.sort_by_key(|w| self.place(w));
        all
    }

    /// The place of wire `w` in such a list: in the line's order, then by its
    /// set, so that a pair is told in the same order whatever its sets are.
    pub fn place(&self, w: &Wire) -> (usize, usize, bool, Option<Under>) {
        let k = self.of.get(&w.section).map_or(usize::MAX, |(k, _)| *k);
        (k, w.span, w.other_shape, w.under)
    }

    /// "under route B's parameters": the set `under`.
    pub fn named(&self, under: Option<Under>) -> String {
        let words = under.and_then(|u| self.words.get(u.set));
        words.map_or(String::new(), |w| format!("under {w}"))
    }

    /// The sets of a pair: "the wire under route A's parameters, the other
    /// under route B's parameters".
    pub fn pair_words(&self, a: Option<Under>, b: Option<Under>) -> String {
        format!("the wire {}, the other {}", self.named(a), self.named(b))
    }

    /// What a check that took the wires so says.
    pub fn note(&self) -> String {
        "Sections on routes of different parameters: their wires also checked beside each other \
         and beside the line's other wires with each wire under a set of its own, in every \
         combination of the sets their routes give; the worst governs (the safe side; Criteria › \
         Parameters per route)."
            .to_owned()
    }

    /// What it leaves out, where the line has it: sections solved together,
    /// each under a set of its own.
    pub fn left_out(&self) -> Option<String> {
        (!self.coupled.is_empty()).then(|| {
            format!(
                "NOT ON THE SAFE SIDE: section(s) {} are joined to another section by a common \
                 assembly, a spacer or a jumper, and the two can be under different parameters; \
                 they are solved together, both under one set. Left out: the two joined, each \
                 under its own route's set. Why it can be unsafe: they, or the jumper between \
                 them, then hang otherwise than in either solve, perhaps nearer to each other or \
                 to a third wire. Safe: the same parameters on the routes that meet (Criteria › \
                 Parameters per route)",
                crate::solve_notes::named(&self.coupled.iter().collect::<Vec<_>>())
            )
        })
    }
}

/// The sections (indices) joined to another one by an assembly, a spacer or a
/// jumper where the sets `own` of the joined ones are not one and the same: two
/// sections that both take the same two sets count, as the one can be under
/// the first and the other under the second. (Not through a structure: the
/// clearance checks solve on rigid ones; `structures`: through one too.)
///
/// Expected cost: a pass over the sections, spacers and jumpers.
fn coupled(line: &Line, own: &[Vec<usize>], structures: bool) -> BTreeSet<usize> {
    let mut groups = ohl_line::solve::coupled_groups(line);
    groups.extend(ohl_line::solve::spacer_groups(line));
    let mut holding: HashMap<&ohl_line::SectionPoint, Vec<usize>> = HashMap::new();
    let mut index: HashMap<&str, usize> = HashMap::new();
    for (k, s) in line.sections.iter().enumerate() {
        index.insert(&s.id, k);
        for p in &s.points {
            holding.entry(p).or_default().push(k);
        }
    }
    for j in &line.jumpers {
        let mut joined = Vec::new();
        for end in [&j.from, &j.to] {
            match end {
                ohl_line::JumperEnd::Wire(at) => {
                    joined.extend(holding.get(at).into_iter().flatten().copied());
                }
                ohl_line::JumperEnd::Tap { tap } => joined.extend(
                    (line.tap_section(tap, 0)).and_then(|s| index.get(s.id.as_str()).copied()),
                ),
            }
        }
        groups.push(joined);
    }
    if structures {
        let mut at: HashMap<&str, Vec<usize>> = HashMap::new();
        for (k, s) in line.sections.iter().enumerate() {
            for p in &s.points {
                at.entry(p.structure.as_str()).or_default().push(k);
            }
        }
        groups.extend(at.into_values());
    }
    let mut out = BTreeSet::new();
    for group in groups {
        let sections: BTreeSet<usize> = group.into_iter().collect();
        let sets: BTreeSet<usize> = (sections.iter().flat_map(|&k| &own[k]).copied()).collect();
        if sections.len() > 1 && sets.len() > 1 {
            out.extend(sections);
        }
    }
    out
}

/// The rules of `rules` between the wires of one line, the others kept in
/// their places but applying to no case ([`crate::calculation::only`]): those
/// checked with each wire under a set of its own. None without one.
pub fn between(rules: &[Rule]) -> Option<Vec<Rule>> {
    let is = |r: &Rule| {
        matches!(r.target, Target::SameLine { .. }) && r.cases != [crate::calculation::NO_CASE]
    };
    rules.iter().any(is).then(|| {
        (rules.iter())
            .map(|r| {
                let mut r = r.clone();
                if !is(&r) {
                    r.cases = vec![crate::calculation::NO_CASE.into()];
                    r.case_pairs = Vec::new();
                }
                r
            })
            .collect()
    })
}

/// `pairs` of the wires `a` and `b` by the sets the two are under.
pub fn by_sets(
    a: &[Wire],
    b: &[Wire],
    pairs: Vec<PairResult>,
) -> BTreeMap<(Option<Under>, Option<Under>), Vec<PairResult>> {
    let mut out: BTreeMap<_, Vec<PairResult>> = BTreeMap::new();
    for p in pairs {
        out.entry((a[p.a].under, b[p.b].under)).or_default().push(p);
    }
    out
}

/// The sets sections of `line` are checked again under; empty for a line of
/// one set.
///
/// Expected cost: none when no route carries parameters; else the sets of the
/// line once and a pass over its jumpers.
pub fn again(line: &Line) -> Vec<Again> {
    if !line.has_route_parameters() {
        return Vec::new();
    }
    let sets = line.parameter_sets();
    let several = sets.several();
    if several.is_empty() {
        return Vec::new();
    }
    let index = LineIndex::of(line);
    let ends: Vec<(&str, Vec<&str>)> = line
        .jumpers
        .iter()
        .map(|j| {
            let at = [&j.from, &j.to]
                .into_iter()
                .filter_map(|e| index.end_section(line, e, 0))
                .map(|s| s.id.as_str());
            (j.id.as_str(), at.collect())
        })
        .collect();
    sets.sets
        .iter()
        .enumerate()
        .filter_map(|(i, (parameters, _))| {
            let sections: BTreeSet<String> = several
                .iter()
                .filter(|&&k| sets.governing(k) != i && sets.of_section[k].contains(&i))
                .map(|&k| line.sections[k].id.clone())
                .collect();
            let jumpers = ends
                .iter()
                .filter(|(_, at)| at.iter().any(|s| sections.contains(*s)))
                .map(|(j, _)| (*j).to_owned())
                .collect();
            (!sections.is_empty()).then(|| Again {
                set: i,
                words: sets.words(i),
                parameters: parameters.clone(),
                sections,
                jumpers,
            })
        })
        .collect()
}

/// Sections a check looks at each by itself (the wire tensions, the strings), solved again
/// under a set they take besides the one they are drawn with
/// ([`solves_again`]).
#[derive(Debug, Clone)]
pub struct SolvedAgain {
    /// The set, with the sections to take from the solve and no other: the
    /// line may hold more, which those read.
    pub set: Again,
    /// The line to solve: under the set.
    pub line: Line,
    /// The same with each route's own parameters still; none: the whole line.
    part: Option<Line>,
    /// The sections of which only the strings at these structures are taken:
    /// those they share with a section of the set, which it is not one of
    /// theirs ([`solves_again_of_strings`]).
    shared: BTreeMap<String, BTreeSet<String>>,
}

impl SolvedAgain {
    /// Whether something of section `id` is taken from the solve.
    pub fn takes(&self, id: &str) -> bool {
        self.set.sections.contains(id) || self.shared.contains_key(id)
    }

    /// Of section `id` only the strings it shares with a section of the set are
    /// taken, the section itself not being under it.
    pub(crate) fn only_shared(&self, id: &str) -> bool {
        !self.set.sections.contains(id)
    }

    /// Only what is taken from the solve of [`SolvedAgain::line`].
    pub fn keep(&self, shapes: &mut Vec<SectionShape>) {
        shapes.retain(|s| self.takes(&s.section));
        for s in shapes.iter_mut() {
            let Some(at) = self.shared.get(&s.section) else {
                continue;
            };
            let section = self.line.sections.iter().find(|x| x.id == s.section);
            let points = section.into_iter().flat_map(|x| &x.points);
            for (p, strings) in points.zip(&mut s.strings) {
                if !at.contains(&p.structure) {
                    strings.clear();
                }
            }
            s.lifted.retain(|l| at.contains(&l.structure));
        }
    }

    /// [`SolvedAgain::line`] with each route's own parameters still, `line`
    /// the whole one.
    pub fn with_own_sets<'a>(&'a self, line: &'a Line) -> &'a Line {
        self.part.as_ref().unwrap_or(line)
    }
}

/// The sets each section of `line` takes from its own routes besides the one it
/// is drawn with; empty for a line of one set. Not, as [`again`], those of the
/// sections solved together with it: what is checked of a wire by itself (its
/// tension against its strength) is of the wire its own routes give.
///
/// Expected cost: as [`again`].
pub fn again_of_own_routes(line: &Line) -> Vec<Again> {
    let mut sets = again(line);
    if sets.is_empty() {
        return sets;
    }
    let of_line = line.parameter_sets();
    for set in &mut sets {
        let own: BTreeSet<&str> = (line.sections.iter().zip(&of_line.own))
            .filter(|(_, own)| own.contains(&set.set))
            .map(|(s, _)| s.id.as_str())
            .collect();
        set.sections.retain(|id| own.contains(id.as_str()));
    }
    sets.retain(|set| !set.sections.is_empty());
    sets
}

/// The sections of `line` that `on` says and whose own routes give several
/// sets, under each they are not drawn with ([`again_of_own_routes`]): what to
/// solve for a check that looks at each section by itself. At calculation level
/// 2 the part of the line those sections read ([`SetParts`]: their results are
/// the whole line's, bit for bit); at level 3 or 4 (`flexible`) the whole line,
/// as every wire of a structure moves the others there.
///
/// Expected cost: none when no route carries parameters; else [`again`], and
/// per set the line's index and a copy of the part.
pub fn solves_again(
    line: &Line,
    on: &dyn Fn(&ohl_line::Section) -> bool,
    flexible: bool,
) -> Vec<SolvedAgain> {
    let sets = again_of_own_routes(line).into_iter();
    solves_of(line, on, flexible, sets.map(|s| (s, BTreeMap::new())))
}

/// [`solves_again`] for a check of the strings: with the assemblies that hold a
/// section of a set together with one that does not take it. Only one of the
/// two carries the assembly's strings in its solution (the first), so they are
/// taken from that one under the sets of both.
///
/// Expected cost: as [`solves_again`]'s, and a pass over the sections' points.
pub fn solves_again_of_strings(
    line: &Line,
    on: &dyn Fn(&ohl_line::Section) -> bool,
    flexible: bool,
) -> Vec<SolvedAgain> {
    let mut sets = again(line);
    if sets.is_empty() {
        return Vec::new();
    }
    let own = line.parameter_sets().own;
    let of_own: BTreeMap<usize, Again> = (again_of_own_routes(line).into_iter())
        .map(|s| (s.set, s))
        .collect();
    let together = held_together(line);
    let mut shared: BTreeMap<usize, BTreeMap<String, BTreeSet<String>>> = BTreeMap::new();
    for (structure, sections) in &together {
        let of_both: BTreeSet<usize> = sections.iter().flat_map(|&k| &own[k]).copied().collect();
        for &k in sections {
            for i in of_both.iter().filter(|i| !own[k].contains(i)) {
                let at = shared.entry(*i).or_default();
                let at = at.entry(line.sections[k].id.clone()).or_default();
                at.insert((*structure).to_owned());
            }
        }
    }
    for set in &mut sets {
        set.sections = (of_own.get(&set.set)).map_or_else(BTreeSet::new, |s| s.sections.clone());
    }
    let sets = (sets.into_iter()).map(|s| {
        let shared = shared.remove(&s.set).unwrap_or_default();
        (s, shared)
    });
    solves_of(line, on, flexible, sets)
}

/// The sections (their places) that share an assembly at a structure, with the
/// structure.
///
/// Expected cost: a pass over the sections' points.
pub(crate) fn held_together(line: &Line) -> Vec<(&str, BTreeSet<usize>)> {
    let mut out = Vec::new();
    for group in ohl_line::solve::coupled_groups(line) {
        let mut at: BTreeMap<&str, BTreeSet<usize>> = BTreeMap::new();
        for &k in &group {
            for p in &line.sections[k].points {
                at.entry(p.structure.as_str()).or_default().insert(k);
            }
        }
        out.extend(at.into_iter().filter(|(_, on)| on.len() > 1));
    }
    out
}

/// The solves of `sets`, each with the strings it takes of sections that are
/// not its own ([`SolvedAgain::shared`]), of the sections `on` says.
fn solves_of(
    line: &Line,
    on: &dyn Fn(&ohl_line::Section) -> bool,
    flexible: bool,
    sets: impl Iterator<Item = (Again, BTreeMap<String, BTreeSet<String>>)>,
) -> Vec<SolvedAgain> {
    let mut sets = sets.peekable();
    if sets.peek().is_none() {
        return Vec::new();
    }
    let taken: BTreeSet<&str> = (line.sections.iter())
        .filter(|s| on(s))
        .map(|s| s.id.as_str())
        .collect();
    let of_line = line.parameter_sets();
    let part = |set: &Again, shared: &BTreeMap<String, BTreeSet<String>>| {
        if flexible {
            return None;
        }
        // Only the sections asked for are this set's here.
        let of_set = |id: &String| set.sections.contains(id) || shared.contains_key(id);
        let mut only = of_line.clone();
        only.governing_set = (line.sections.iter())
            .map(|s| match of_set(&s.id) {
                true => set.set,
                false => usize::MAX,
            })
            .collect();
        SetParts::new(line, &only).part(set.set).map(|p| p.line)
    };
    sets.filter_map(|(mut set, mut shared)| {
        set.sections.retain(|id| taken.contains(id.as_str()));
        shared.retain(|id, _| taken.contains(id.as_str()));
        (!set.sections.is_empty() || !shared.is_empty()).then(|| {
            let part = part(&set, &shared);
            SolvedAgain {
                line: (part.as_ref().unwrap_or(line)).with_parameters(&set.parameters),
                set,
                part,
                shared,
            }
        })
    })
    .collect()
}

/// The line section `k` of `line` (indexed by `index`) is solved on by itself
/// under `set`: the part of it that solving the section reads.
///
/// Expected cost: a copy of the part.
pub(crate) fn alone(line: &Line, index: &LineIndex, k: usize, set: &Again) -> Line {
    let part = SetPart::from_exact(line, index, BTreeSet::from([k]));
    (part.as_ref().map_or(line, |p| &p.line)).with_parameters(&set.parameters)
}

/// The sections of `line` joined to another one ([`coupled`]; `flexible`: also
/// by a structure, at calculation level 3 or 4) where the two can be under
/// different sets at the same time: each solve has both under one.
///
/// Expected cost: none when no route carries parameters; else the sets of the
/// line once and a pass over its sections, spacers and jumpers.
pub(crate) fn joined_to_another_set(line: &Line, flexible: bool) -> BTreeSet<String> {
    if !line.has_route_parameters() {
        return BTreeSet::new();
    }
    let sets = line.parameter_sets();
    (coupled(line, &sets.own, flexible).into_iter())
        .map(|k| line.sections[k].id.clone())
        .collect()
}

/// What a wire against the ground, the points or the trees can do that is left
/// out ([`of_each_wire`]).
pub const NEARER: &str = "hang nearer to the ground, a point or a tree";

/// What a check of each wire by itself (against the ground, the points, the
/// trees) says of the sections `checked` (ids, in the line's order) on routes of
/// different parameters, each of which it takes under every set its routes give,
/// and of the jumpers between them that `ways` holds (none: no jumper checked):
/// what is kept, what is left out. `worse`: what the wires left out can then do.
///
/// Expected cost: none when no route carries parameters; else the sets of the
/// line once and [`joined_note`].
pub fn of_each_wire(
    line: &Line,
    checked: Vec<&str>,
    ways: Option<&ohl_loads::jumper_ways::JumperWays>,
    worse: &str,
) -> Vec<String> {
    if !line.has_route_parameters() {
        return Vec::new();
    }
    let sets = line.parameter_sets();
    let own: BTreeSet<&str> = (line.sections.iter().zip(&sets.own))
        .filter(|(_, own)| own.len() > 1)
        .map(|(s, _)| s.id.as_str())
        .collect();
    let several: Vec<&str> = (checked.iter().copied())
        .filter(|id| own.contains(id))
        .collect();
    let ways = ways.filter(|w| !w.is_empty());
    let mut out = Vec::new();
    if !several.is_empty() || ways.is_some() {
        let jumpers = match ways {
            Some(_) => {
                ", the jumpers between sections of different parameters in every combination of \
                 the sets at their ends"
            }
            None => "",
        };
        let sections = match several.is_empty() {
            true => "Routes of different parameters".to_owned(),
            false => format!(
                "Section(s) {} on routes of different parameters",
                crate::solve_notes::named(&several)
            ),
        };
        out.push(format!(
            "{sections}: each wire solved and checked under every set its routes give{jumpers}; \
             the worst governs and its parameters are named (the safe side; Criteria › Parameters \
             per route)."
        ));
    }
    out.extend(ways.and_then(|w| crate::internal_sets::more_note(w.more(line), worse)));
    out.extend(joined_note(line, checked, false, worse));
    out
}

/// What a check of each section by itself leaves out of its sections `checked`
/// (ids, in the line's order) that are joined to another one under another set
/// at the same time; `worse`: what what joins them can then do. None: no such
/// section.
///
/// Expected cost: none when no route carries parameters; else the sets of the
/// line once and a pass over its sections, spacers and jumpers.
pub fn joined_note(
    line: &Line,
    mut checked: Vec<&str>,
    flexible: bool,
    worse: &str,
) -> Option<String> {
    let joined = joined_to_another_set(line, flexible);
    checked.retain(|id| joined.contains(*id));
    let how = if flexible {
        "is held with another one by a structure that gives way, or joined to it"
    } else {
        "is joined to another one"
    };
    (!checked.is_empty()).then(|| {
        format!(
            "NOT ON THE SAFE SIDE: each of section(s) {} {how} by an assembly, a spacer or a \
             jumper, and the two can be under different routes' parameters at the same time; each \
             solve has both under one set. Left out: the two each under its own route's \
             parameters. Why it can be unsafe: what joins them then weighs or moves otherwise and \
             can {worse} than in any of the solves. Safe: the same parameters on the routes that \
             meet (Criteria › Parameters per route)",
            crate::solve_notes::named(&checked)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::case::{CaseTargets, Outcome, check_case, check_case_pairs};
    use crate::rules::RuleSet;

    /// The example line, every structure on both of its routes, the second
    /// with softer strings: sections S1, S2 and S3 each under two sets.
    fn line() -> Line {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/synthetic-line/synthetic-line.ohl.json");
        let mut line = Line::load(&path).unwrap();
        let both: Vec<String> = line.routes.iter().map(|r| r.id.clone()).collect();
        for s in &mut line.structures {
            s.routes = both.clone();
        }
        let mut p = line.parameters();
        p.defaults.insulator_stiffness *= 0.25;
        line.routes[1].parameters = Some(p);
        line
    }

    /// A level wire of `section` along x at height `z`.
    fn wire(section: &str, z: f64) -> Wire {
        Wire {
            section: section.into(),
            span: 0,
            circuit: section.into(),
            phase: "L1".into(),
            potential: None,
            bundle: vec![],
            points: (0..=50).map(|k| [2.0 * f64::from(k), 0.0, z]).collect(),
            ends: vec![],
            surface_radius: 0.0,
            polyline_error: 0.0,
            other_shape: false,
            under: None,
        }
    }

    fn rules(text: &str) -> Vec<Rule> {
        RuleSet::parse(text).unwrap().rules
    }

    /// By hand: S1 hangs at 20 m under the line's parameters and at 17 m
    /// under route B's, S2 below it at 15 m and at 12 m, S3 at 5 m under
    /// both. Under one set for both, S1 and S2 are 5 m apart each time; S1
    /// under B's above S2 under the line's 17 − 15 = 2 m, the other way round
    /// 20 − 12 = 8 m. Every pair of two sections under two sets is there once,
    /// in the line's order, and no pair of a section with itself or of two
    /// under one set.
    #[test]
    fn two_wires_nearest_each_under_its_own_set() {
        let line = line();
        let each = EachUnder::of(&line).unwrap();
        let sets = again(&line);
        assert_eq!(sets.len(), 1);
        let drawn = [wire("S1", 20.0), wire("S2", 15.0), wire("S3", 5.0)];
        let other = [wire("S3", 5.0), wire("S2", 12.0), wire("S1", 17.0)];
        let list = each.together([EachUnder::under(&sets[0], &other), each.drawn(&drawn)]);
        assert_eq!(list.len(), 6);
        let all = rules("[[rule]]\nname = \"r\"\ntarget = \"same_line\"\nradial = \"30 m\"\n");
        let rules = between(&all).unwrap();
        let targets = || CaseTargets {
            voltages: &[None],
            other_voltages: &[],
            ground: None,
            surfaces: &[],
            point_classes: &[],
            points: None,
            other_wires: &[],
            min_reach: 0.0,
        };
        let distances = |wires: &[Wire]| -> Vec<(String, String, f64)> {
            let c = check_case(&rules, "any", wires, targets())
                .unwrap()
                .remove(0);
            let Outcome::Pairs(pairs) = &c.outcome else {
                panic!("{c:?}")
            };
            let name = |w: &Wire| {
                let u = w.under.map_or(String::new(), |u| format!(" {}", u.set));
                format!("{}{u}", w.section)
            };
            (pairs.iter())
                .map(|p| {
                    let d = p.result.radial.unwrap().distance;
                    (name(&c.wires[p.a]), name(&c.wires[p.b]), d)
                })
                .collect()
        };
        for one in [&drawn[..], &other[..]] {
            let of = distances(one);
            let d = of.iter().find(|x| !x.0.contains('3') && !x.1.contains('3'));
            assert!((d.unwrap().2 - 5.0).abs() < 1e-9, "{of:?}");
        }
        let mut found = distances(&list);
        found.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
        let want = [
            ("S1 0", "S2 1", 8.0),
            ("S1 0", "S3 1", 15.0),
            ("S1 1", "S2 0", 2.0),
            ("S1 1", "S3 0", 12.0),
            ("S2 0", "S3 1", 10.0),
            ("S2 1", "S3 0", 7.0),
        ];
        assert_eq!(found.len(), want.len(), "{found:?}");
        for (f, w) in found.iter().zip(want) {
            assert_eq!((f.0.as_str(), f.1.as_str()), (w.0, w.1));
            assert!((f.2 - w.2).abs() < 1e-9, "{f:?}, not {w:?}");
        }
        // In words.
        let (a, b) = (list[1].under, list[2].under);
        assert_eq!(
            each.pair_words(a, b),
            "the wire under route branch's parameters, the other under the line's parameters"
        );
    }

    /// The same across two weather cases: S1 with ice 3 m lower than given
    /// above, against S2 without: 17 − 3 − 15 = −1 m of height, 1 m apart, S1
    /// under route B's set with ice and S2 under the line's.
    #[test]
    fn a_case_pair_with_each_wire_under_its_own_set() {
        let line = line();
        let each = EachUnder::of(&line).unwrap();
        let set = again(&line).remove(0);
        let list = |lower: f64| {
            each.together([
                each.drawn(&[wire("S1", 20.0 - lower), wire("S2", 15.0 - lower)]),
                EachUnder::under(&set, &[wire("S1", 17.0 - lower), wire("S2", 12.0 - lower)]),
            ])
        };
        let (ice, bare) = (list(3.0), list(0.0));
        let all = rules(
            "[[rule]]\nname = \"r\"\ntarget = \"same_line\"\nradial = \"30 m\"\n\
             case_pairs = [[\"ice\", \"bare\"]]\n",
        );
        let cases = [("ice", ice.as_slice()), ("bare", bare.as_slice())];
        let c = check_case_pairs(&between(&all).unwrap(), &cases, &[None]).remove(0);
        let mut found: Vec<(String, usize, String, usize, f64)> = (c.pairs.iter())
            .map(|p| {
                let (a, b) = (&c.wires[p.a], &c.others[p.b]);
                let d = p.result.radial.unwrap().distance;
                let set = |w: &Wire| w.under.unwrap().set;
                (a.section.clone(), set(a), b.section.clone(), set(b), d)
            })
            .collect();
        found.sort_by(|a, b| a.4.total_cmp(&b.4));
        assert_eq!(found.len(), 4, "{found:?}");
        let (a, i, b, j, d) = &found[0];
        assert_eq!((a.as_str(), *i, b.as_str(), *j), ("S1", 1, "S2", 0));
        assert!((d - 1.0).abs() < 1e-9, "{d}");
    }

    /// One wire is never a pair with itself: not a span under one set with the
    /// same span under the other, not two spans of one section, not a jumper
    /// in its two shapes, nor any of them across a pair of cases; and wires
    /// joined at a point are none either, though under two sets their ends lie
    /// apart.
    #[test]
    fn one_wire_under_two_sets_is_no_pair() {
        let line = line();
        let each = EachUnder::of(&line).unwrap();
        let set = again(&line).remove(0);
        let along = |section: &str, span: usize, z: f64| Wire {
            span,
            ends: vec![
                format!("{section}:{span}"),
                format!("{section}:{}", span + 1),
            ],
            // Beside each other, 1 m apart, so that they lie within reach.
            points: wire(section, z)
                .points
                .iter()
                .map(|p| [p[0], span as f64, z])
                .collect(),
            ..wire(section, z)
        };
        let shapes = |section: &str, z: f64| {
            [false, true].map(|other_shape| Wire {
                other_shape,
                ends: vec!["S1:0".into(), "S2:0".into()],
                ..wire(section, z)
            })
        };
        let under = |set: usize, wires: Vec<Wire>| -> Vec<Wire> {
            let under = Some(Under {
                set,
                drawn: set == 0,
            });
            wires.into_iter().map(|w| Wire { under, ..w }).collect()
        };
        let list = |z: f64| {
            let all = |z: f64| {
                let mut w: Vec<Wire> = (0..3).map(|k| along("S1", k, z)).collect();
                w.extend(shapes("jumper:J", z + 0.5));
                w
            };
            each.together([under(0, all(20.0 + z)), under(set.set, all(17.0 + z))])
        };
        let text = |more: &str| {
            format!(
                "[[rule]]\nname = \"r\"\ntarget = \"same_line\"\nradial = \"30 m\"\n\
                 include_same_phase = true\n{more}"
            )
        };
        let (a, b) = (list(0.0), list(0.3));
        // The jumper hangs at S1's first point: joined to span 0, to the
        // others it is another wire.
        let two = |x: &Wire, y: &Wire| {
            assert_ne!(x.section, y.section, "{x:?} {y:?}");
            assert!(![x, y].iter().any(|w| w.section == "S1" && w.span == 0));
            assert_ne!(x.under.unwrap().set, y.under.unwrap().set);
        };
        let targets = CaseTargets {
            voltages: &[None],
            other_voltages: &[],
            ground: None,
            surfaces: &[],
            point_classes: &[],
            points: None,
            other_wires: &[],
            min_reach: 0.0,
        };
        let one = between(&rules(&text(""))).unwrap();
        let c = check_case(&one, "a", &a, targets).unwrap().remove(0);
        let Outcome::Pairs(pairs) = &c.outcome else {
            panic!("{c:?}")
        };
        // Spans 1 and 2 with the jumper, each way round, in both its shapes.
        assert_eq!(pairs.len(), 2 * 2 * 2);
        for p in pairs {
            two(&c.wires[p.a], &c.wires[p.b]);
        }
        let of_cases = between(&rules(&text("case_pairs = [[\"a\", \"b\"]]\n"))).unwrap();
        let cases = [("a", a.as_slice()), ("b", b.as_slice())];
        let c = check_case_pairs(&of_cases, &cases, &[None]).remove(0);
        assert!(!c.pairs.is_empty());
        for p in &c.pairs {
            two(&c.wires[p.a], &c.others[p.b]);
        }
    }

    /// Sections joined by a jumper: said as left out where the two can be
    /// under different sets, also when both take the same two (before, only
    /// where they take different ones). Flexible structures join none: the
    /// clearance checks solve on rigid ones at every calculation level, the
    /// same wires to the last bit.
    #[test]
    fn what_is_solved_together_is_said_and_a_tower_joins_nothing() {
        let mut line = line();
        let jumpers = std::mem::take(&mut line.jumpers);
        assert_eq!(EachUnder::of(&line).unwrap().left_out(), None);
        let library = ohl_cables::Library::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"),
        )
        .unwrap();
        let mut case = ohl_weather::WeatherCase::still(
            "wind",
            ohl_core::units::Temperature::from_celsius(5.0),
        );
        case.wind_pressure = ohl_core::units::Stress::from_pascals(600.0);
        let states = crate::zone::wind_states(&[case], |_| true, &Default::default());
        let wires = |line: &Line| {
            let s = crate::zone::solve_states(
                line,
                &library,
                &states,
                &[],
                true,
                &ohl_core::budget::Budget::new(),
                &Default::default(),
            )
            .unwrap();
            assert!(s.failed.is_empty(), "{:?}", s.failed);
            let points: Vec<_> = (s.shapes[0].iter())
                .flat_map(|x| x.spans.iter().map(|x| x.points.clone()))
                .collect();
            points
        };
        let rigid = wires(&line);
        line.solver.structures = ohl_line::StructuresInSolve::Full;
        assert_eq!(wires(&line), rigid);
        assert_eq!(EachUnder::of(&line).unwrap().left_out(), None);
        // The example's jumper at T3, between S1 and S3.
        line.jumpers = jumpers;
        let said = EachUnder::of(&line).unwrap().left_out().unwrap();
        assert!(said.starts_with("NOT ON THE SAFE SIDE"), "{said}");
        assert!(said.contains("S1, S3") && !said.contains("S2"), "{said}");
    }

    /// The line's jumper of two shapes on route "branch", which has the wind
    /// at an angle and the jumpers' stiffness of its own; `everywhere`: every
    /// structure on it, else T6, T7 and, with the other route, T3.
    fn jumper_line(everywhere: bool) -> Line {
        let mut line = line();
        let j = &mut line.jumpers[0];
        (j.sag, j.length) = (None, Some(18.0));
        j.bending_stiffness = None;
        j.angle_from_deg = Some(-80.0);
        line.solver.wind.law = ohl_weather::ObliqueLaw::Projected;
        let mut p = line.parameters();
        p.solver.wind.law = ohl_weather::ObliqueLaw::CrossFlow;
        p.defaults.jumper_stiffness_factor *= 0.3;
        line.routes[1].parameters = Some(p);
        let ids: Vec<String> = line.routes.iter().map(|r| r.id.clone()).collect();
        for s in &mut line.structures {
            s.routes = match s.id.as_str() {
                "T3" if !everywhere => ids.clone(),
                id => {
                    let on = everywhere || ["T6", "T7"].contains(&id);
                    vec![ids[usize::from(on)].clone()]
                }
            };
        }
        line
    }

    fn oblique() -> ohl_weather::WeatherCase {
        let mut case = ohl_weather::WeatherCase::still(
            "oblique",
            ohl_core::units::Temperature::from_celsius(5.0),
        );
        case.wind_pressure = ohl_core::units::Stress::from_pascals(900.0);
        case.wind_direction = Some(ohl_weather::WindDirection::Angle(45.0));
        case
    }

    /// A jumper on a route with parameters of its own hangs under them in the
    /// clearance checks (2026-12-29; before, under the line's): at every wind
    /// position of the wire clearances and of the zones, its shapes between
    /// two pressures and as the wind falls included, and in the positions of
    /// the safety volumes, to the bit as the line with
    /// that route's parameters has it.
    #[test]
    fn a_routes_jumper_is_checked_under_its_parameters() {
        // The other way round, the route has the parameters whose jumper
        // changes its shape between two pressures of the band.
        let mut other = jumper_line(true);
        let p = other.routes[1].parameters.take().unwrap();
        other.routes[1].parameters = Some(other.parameters());
        other.set_parameters(&p);
        assert!(!as_its_route_has_it(&jumper_line(true)));
        assert!(as_its_route_has_it(&other));
    }

    /// Checks the jumper of `line` against the line with its route's
    /// parameters; whether it changes its shape between two pressures.
    fn as_its_route_has_it(line: &Line) -> bool {
        let own = line.with_parameters(line.routes[1].parameters.as_ref().unwrap());
        let wrong = line.with_parameters(&line.parameters());
        let library = ohl_cables::Library::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"),
        )
        .unwrap();
        let budget = ohl_core::budget::Budget::new;
        let steps = crate::rules::WindSteps {
            stepped: true,
            step: 150.0,
            arc: true,
            ..Default::default()
        };
        let states = crate::zone::wind_states(&[oblique()], |_| true, &steps);
        let zone = |line: &Line| {
            crate::zone::solve_states(
                line,
                &library,
                &states,
                &[],
                true,
                &budget(),
                &Default::default(),
            )
            .unwrap()
        };
        let (a, b, c) = (zone(line), zone(&own), zone(&wrong));
        println!(
            "zone: {:?}; the route's {:?}; the line's {:?}",
            a.notes, b.notes, c.notes
        );
        let low = |s: &crate::zone::Solved, k: usize| {
            (s.jumpers[k].iter().flat_map(|j| &j.points))
                .map(|p| p[2])
                .fold(f64::INFINITY, f64::min)
        };
        for (k, state) in states.iter().enumerate() {
            println!(
                "{}: lowest {:.3} m; the route's {:.3} m; the line's {:.3} m",
                state.describe(),
                low(&a, k),
                low(&b, k),
                low(&c, k)
            );
        }
        assert_ne!(format!("{b:?}"), format!("{c:?}"));
        let positions = |line: &Line| {
            let options = crate::positions::PositionOptions {
                swing_arc: true,
                wind_steps: Some(steps),
                jumpers: true,
                ..Default::default()
            };
            crate::positions::solve_positions(line, &library, &[oblique()], options, &budget())
                .unwrap()
        };
        let (d, e, f) = (positions(line), positions(&own), positions(&wrong));
        println!("positions: {:?}\n the route's {:?}", d.notes, e.notes);
        assert_ne!(format!("{e:?}"), format!("{f:?}"));
        let mut wrong = Vec::new();
        if format!("{a:?}") != format!("{b:?}") {
            wrong.push("the wind positions");
        }
        if format!("{:?}", (&d.positions, &d.notes)) != format!("{:?}", (&e.positions, &e.notes)) {
            wrong.push("the positions");
        }
        assert!(wrong.is_empty(), "{wrong:?}");
        b.notes.iter().any(|n| n.contains("shape jumps"))
    }

    /// A jumper between two routes, whichever way round it is drawn: it hangs
    /// under the set of the section at its first end, and is checked again,
    /// with the sections it joins, under the other's. Where it is taken as
    /// drawn is the set the solve has it under.
    #[test]
    fn a_jumper_between_two_routes_is_checked_under_both() {
        let mut line = jumper_line(false);
        let sets = line.parameter_sets();
        let id = format!("jumper:{}", line.jumpers[0].id);
        let mut seen = BTreeSet::new();
        for turned in [false, true] {
            if turned {
                let j = &mut line.jumpers[0];
                std::mem::swap(&mut j.from, &mut j.to);
            }
            let drawn = ohl_loads::jumper_sets::drawn_under(&line, &sets)[0];
            seen.insert(drawn);
            let solved = ohl_loads::jumper_sets::Drawn::of(&line);
            let (under, _) = solved.lines().next().unwrap();
            assert_eq!(under.parameters(), sets.sets[drawn].0);
            let each = EachUnder::of(&line).unwrap();
            assert_eq!(each.drawn(&[wire(&id, 0.0)])[0].under.unwrap().set, drawn);
            let again = again(&line);
            assert!(again.iter().any(|a| a.set != drawn && a.takes(&id)));
        }
        assert_eq!(seen.len(), 2);
    }

    /// A line of one set: nothing is made, nothing more is run; nor for rules
    /// that are not between the line's wires.
    #[test]
    fn a_line_of_one_set_has_nothing_beside() {
        let mut line = line();
        assert!(EachUnder::of(&line).is_some());
        line.routes[1].parameters = None;
        assert!(EachUnder::of(&line).is_none() && again(&line).is_empty());
        let ground = rules("[[rule]]\nname = \"g\"\ntarget = \"ground\"\nvertical = 7\n");
        assert!(between(&ground).is_none());
    }
}
