// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Each section at a structure under a parameter set of its own**
//! (`docs/theory/route-parameters.md`).
//!
//! Where several sections on routes of different parameters hang at one
//! structure, their loads on it add up, and each can pull hardest under a
//! different route's set. [`crate::parameter_sets`] solves the line once with
//! every such section under each set; here the loads of those solves are taken
//! apart by the section they come from ([`CaseLoads::parts`]) and put together
//! again in every combination of the sets. Nothing more is solved.
//!
//! The parts add up to the load as it is summed for the case, so a combination
//! is exact as long as a section's part does not depend on the set of another
//! one. Those that do are kept together, under one set at a time, as before,
//! and said ([`notes`]): sections joined by an assembly or a spacer, or by a
//! jumper that pulls on them; at one structure also the sections joined by a
//! jumper whose loads it carries. At calculation levels 3 and 4 every wire of
//! a structure moves it, and with it the others: nothing is taken apart.
//!
//! One copy for OHL-Design, the command line, a network's shared towers and
//! the load cases sent to OHL-Structure.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ohl_line::parameters::ParameterSets;
use ohl_line::{JumperEnd, Line, Tap};

use crate::capacity::CaseUsage;
use crate::parameter_sets::{
    components, kept, larger, largest, left_out, list, show, swap_loads, used, worse_of,
};
use crate::{
    AttachmentLoad, BrokenLoads, ByPoint, CaseLoads, LoadSource, MissingWire, WireKind, envelope,
    point_key, set_pulls,
};

/// The combinations of the sets at one structure in one load case, at most;
/// those with every section under one set at a time are among them.
pub const MAX_STATES: usize = 64;

/// What at a structure may be under several sets.
#[derive(Debug, Default)]
struct Several<'a> {
    /// The sections (their numbers) on routes of different parameters.
    sections: Vec<usize>,
    /// The jumpers with a load of their own there, between routes of
    /// different parameters, with their sets ([`crate::jumper_sets`]).
    jumpers: BTreeMap<&'a str, Vec<usize>>,
}

/// The structures with more than one section or jumper that may be under
/// several sets.
fn several_at<'a>(line: &'a Line, sets: &ParameterSets) -> BTreeMap<&'a str, Several<'a>> {
    let mut out: BTreeMap<&str, Several> = BTreeMap::new();
    for (k, s) in line.sections.iter().enumerate() {
        if sets.own[k].len() < 2 {
            continue;
        }
        let at: BTreeSet<&str> = s.points.iter().map(|p| p.structure.as_str()).collect();
        for t in at {
            out.entry(t).or_default().sections.push(k);
        }
    }
    let of_jumper = crate::jumper_sets::of(line, sets);
    let between: HashMap<&str, Vec<usize>> = (line.jumpers.iter().zip(of_jumper))
        .filter(|(_, own)| own.len() > 1)
        .map(|(j, own)| (j.id.as_str(), own))
        .collect();
    if !between.is_empty() {
        for (s, js) in jumpers_loading(line) {
            for j in js {
                if let Some(own) = between.get(j) {
                    let of = out.entry(s).or_default();
                    of.jumpers.insert(j, own.clone());
                }
            }
        }
    }
    out.retain(|_, s| s.sections.len() + s.jumpers.len() > 1);
    out
}

/// The structures whose routes' library sets hold different versions of their
/// type or insulators: no one structure to put the parts of two sets on.
fn of_several_versions(line: &Line) -> BTreeSet<&str> {
    if line.route_libraries.resolved.is_empty() {
        return BTreeSet::new();
    }
    (line
        .structures_of_several_versions(&line.structure_routes())
        .into_iter())
    .map(|(k, _)| line.structures[k].id.as_str())
    .collect()
}

/// The structures of `line` where several sections on routes of different
/// parameters hang (or jumpers between such routes put a load of their own) and
/// their loads can be taken apart. None on a line of one
/// set.
pub fn structures(line: &Line) -> BTreeSet<String> {
    if !line.has_route_parameters() {
        return BTreeSet::new();
    }
    let sets = line.parameter_sets();
    let versions = of_several_versions(line);
    (several_at(line, &sets).into_keys())
        .filter(|s| !versions.contains(s))
        .map(str::to_owned)
        .collect()
}

/// Joins `a` and `b` in the union-find `parent`.
pub(crate) fn join(parent: &mut [usize], a: usize, b: usize) {
    let (a, b) = (root(parent, a), root(parent, b));
    parent[a.max(b)] = a.min(b);
}

/// The root of `k` in the union-find `parent`.
pub(crate) fn root(parent: &[usize], mut k: usize) -> usize {
    while parent[k] != k {
        k = parent[k];
    }
    k
}

/// What of a line depends on which other section's set.
struct Together<'a> {
    /// Per section, by its id, the first of those it is solved together with.
    sections: HashMap<&'a str, usize>,
    /// Per jumper, by its id, what its shape depends on: the sections (as
    /// above) at its ends and at those of the jumpers it meets, and a number
    /// (above every section's) of these jumpers.
    jumpers: HashMap<&'a str, BTreeSet<usize>>,
}

impl<'a> Together<'a> {
    fn of(line: &'a Line, sets: &ParameterSets) -> Self {
        let n = line.sections.len();
        let mut of_section: Vec<usize> = (0..n).collect();
        for g in &ohl_line::solve::spacer_groups(line) {
            for w in g.windows(2) {
                join(&mut of_section, w[0], w[1]);
            }
        }
        let mut index: HashMap<&str, usize> = HashMap::new();
        let mut holding: HashMap<&ohl_line::SectionPoint, Vec<usize>> = HashMap::new();
        for (k, s) in line.sections.iter().enumerate() {
            index.entry(&s.id).or_insert(k);
            for p in &s.points {
                holding.entry(p).or_default().push(k);
            }
        }
        // Those joined by strings, as the solver takes them together
        // (`ohl_line::solve::coupled_groups`): on one string assembly, or on
        // one point that hangs. Two on one point fixed to the structure (a
        // strain clamp) stand still there, each whatever the other does.
        for (p, on) in &holding {
            let Some(s) = line.structure(&p.structure) else {
                continue;
            };
            let Some(w) = s.wire_at_set(p.set) else {
                continue;
            };
            let moving = s.component(&w.label);
            if moving.strings.is_empty() {
                continue;
            }
            for set in moving.wires.iter().filter_map(|&i| s.wires[i].set) {
                let there = ohl_line::SectionPoint::new(p.structure.clone(), set);
                for &k in holding.get(&there).into_iter().flatten() {
                    join(&mut of_section, on[0], k);
                }
            }
        }
        let number: HashMap<&str, usize> = (line.jumpers.iter().enumerate())
            .map(|(k, j)| (j.id.as_str(), k))
            .collect();
        // The jumpers that meet: one hanging on another, two on one point.
        let mut of_jumper: Vec<usize> = (0..line.jumpers.len()).collect();
        let mut first_at: HashMap<&ohl_line::SectionPoint, usize> = HashMap::new();
        let mut ends: Vec<BTreeSet<usize>> = Vec::new();
        for (k, j) in line.jumpers.iter().enumerate() {
            let mut at = BTreeSet::new();
            for end in [&j.from, &j.to] {
                match end {
                    JumperEnd::Wire(p) => {
                        at.extend(holding.get(p).into_iter().flatten().copied());
                        join(&mut of_jumper, *first_at.entry(p).or_insert(k), k);
                    }
                    JumperEnd::Tap { tap } => {
                        let section = line.tap_section(tap, 0);
                        at.extend(section.and_then(|s| index.get(s.id.as_str())));
                        if let Tap::Jumper { jumper, .. } = tap
                            && let Some(&host) = number.get(jumper.as_str())
                        {
                            join(&mut of_jumper, host, k);
                        }
                    }
                }
            }
            // One that pulls on the clamps or the span it hangs on, under any
            // of the sets: the sections at its ends are solved with it.
            let pulls = (j.length.is_some() && !j.rigid)
                || sets.sets.iter().any(|(p, _)| {
                    p.solver.jumper_loads == ohl_line::JumperLoads::Pull
                        || (p.solver.taps == ohl_line::TapLoads::Loop && j.on_tap())
                });
            if pulls {
                let at: Vec<usize> = at.iter().copied().collect();
                for w in at.windows(2) {
                    join(&mut of_section, w[0], w[1]);
                }
            }
            ends.push(at);
        }
        let mut met: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        for (k, at) in ends.iter().enumerate() {
            let group = root(&of_jumper, k);
            let of = met
                .entry(group)
                .or_insert_with(|| BTreeSet::from([n + group]));
            of.extend(at.iter().map(|&s| root(&of_section, s)));
        }
        Self {
            sections: (index.into_iter())
                .map(|(id, k)| (id, root(&of_section, k)))
                .collect(),
            jumpers: (number.into_iter())
                .map(|(id, k)| (id, met[&root(&of_jumper, k)].clone()))
                .collect(),
        }
    }

    /// The numbers of `sources` at one structure, those that depend on each
    /// other together.
    fn units(&self, sources: &[&LoadSource]) -> Vec<Vec<usize>> {
        // (One the line does not have: with everything else of that kind.)
        const UNKNOWN: usize = usize::MAX;
        let mut out: Vec<(BTreeSet<usize>, Vec<usize>)> = Vec::new();
        for (n, source) in sources.iter().enumerate() {
            let mut on: BTreeSet<usize> = match source {
                LoadSource::Section(s) => {
                    BTreeSet::from([self.sections.get(s.as_str()).copied().unwrap_or(UNKNOWN)])
                }
                LoadSource::Post(_) | LoadSource::Unheld => BTreeSet::new(),
                LoadSource::Jumpers(js) => (js.iter())
                    .flat_map(|j| match self.jumpers.get(j.as_str()) {
                        Some(on) => on.clone(),
                        None => BTreeSet::from([UNKNOWN]),
                    })
                    .collect(),
            };
            let mut of = vec![n];
            out.retain(|(theirs, members)| {
                let apart = theirs.is_disjoint(&on);
                if !apart {
                    on.extend(theirs);
                    of.extend(members);
                }
                apart
            });
            of.sort_unstable();
            out.push((on, of));
        }
        let mut out: Vec<Vec<usize>> = out.into_iter().map(|u| u.1).collect();
        out.sort_unstable();
        out
    }
}

/// The jumpers of `line` with a load of their own at a structure, by the
/// structure: their support clamps', and that of an end where no section ends
/// or on a fixed post's clamp.
pub(crate) fn jumpers_loading(line: &Line) -> HashMap<&str, Vec<&str>> {
    let points: std::collections::HashSet<&ohl_line::SectionPoint> =
        line.sections.iter().flat_map(|s| &s.points).collect();
    let mut out: HashMap<&str, Vec<&str>> = HashMap::new();
    for j in &line.jumpers {
        for s in crate::holding_structures(j) {
            if let Some(s) = line.structure(&s) {
                out.entry(&s.id).or_default().push(&j.id);
            }
        }
        for p in [&j.from, &j.to].into_iter().filter_map(|e| e.point()) {
            let on_post = || {
                let s = line.structure(&p.structure)?;
                s.post_at(&s.wire_at_set(p.set)?.label)
            };
            if !points.contains(p) || on_post().is_some() {
                out.entry(&p.structure).or_default().push(&j.id);
            }
        }
    }
    out
}

/// What the structure loads say of the structures `on` says where several
/// sections on routes of different parameters hang: that every combination of
/// their sets is taken; and, NOT ON THE SAFE SIDE, those where it is not.
/// Empty: no such structure. `flexible`: at calculation level 3 or 4.
pub fn notes(line: &Line, on: &dyn Fn(&str) -> bool, flexible: bool) -> Vec<String> {
    if !line.has_route_parameters() {
        return Vec::new();
    }
    let sets = line.parameter_sets();
    let mut at = several_at(line, &sets);
    at.retain(|s, _| on(s));
    if at.is_empty() {
        return Vec::new();
    }
    let versions = of_several_versions(line);
    let posts = ohl_line::post::deflection::any(line);
    let together = Together::of(line, &sets);
    let jumpers = jumpers_loading(line);
    let mut apart = Vec::new();
    // Per reason, the structures.
    let mut whole: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    // Some are jumpers.
    let mut with_jumpers = false;
    for (s, several) in at {
        let ks = &several.sections;
        let here: Vec<LoadSource> = (ks.iter())
            .map(|&k| LoadSource::Section(line.sections[k].id.clone()))
            .chain(
                (jumpers.get(s).into_iter().flatten())
                    .map(|j| LoadSource::Jumpers(vec![(*j).to_owned()])),
            )
            .collect();
        // How many of a unit can be under a set of their own; a jumper with
        // a section of the same sets counts with it.
        let differ = |unit: &Vec<usize>| {
            let with = |own: &Vec<usize>| {
                (unit.iter().filter_map(|&k| ks.get(k))).any(|&s| sets.own[s] == *own)
            };
            let own = |k: usize| match &here[k] {
                LoadSource::Jumpers(j) => several.jumpers.get(j[0].as_str()),
                _ => None,
            };
            (unit.iter())
                .filter(|&&k| k < ks.len() || own(k).is_some_and(|own| !with(own)))
                .count()
        };
        let units = together.units(&here.iter().collect::<Vec<_>>());
        let units_of = units.iter().filter(|u| differ(u) > 0).count();
        let joined = units.iter().any(|u| differ(u) > 1);
        if units_of < 2 && !joined {
            continue;
        }
        with_jumpers |= !several.jumpers.is_empty();
        if flexible {
            let why = "at calculation levels 3 and 4 every wire of a structure moves it, and \
                       with it the others";
            whole.entry(why).or_default().push(s.to_owned());
            continue;
        }
        if posts {
            let why = "post insulators of the line give way: the larger of two solves is kept, \
                       which is no sum of the sections' loads";
            whole.entry(why).or_default().push(s.to_owned());
            continue;
        }
        if versions.contains(s) {
            let why = "the routes' libraries hold the structure's type or insulators in \
                       different versions";
            whole.entry(why).or_default().push(s.to_owned());
            continue;
        }
        if units_of > 1 {
            apart.push(s.to_owned());
        }
        if joined {
            let why = "some of them are joined by an assembly, a spacer or a jumper, and hang \
                       otherwise with each other's set";
            whole.entry(why).or_default().push(s.to_owned());
        }
    }
    let mut out = Vec::new();
    let or_jumpers = if with_jumpers {
        " or jumpers between such routes"
    } else {
        ""
    };
    if !apart.is_empty() {
        out.push(format!(
            "At {} structure(s) several such sections{or_jumpers} hang ({}): each also under a set of its own, \
             in every combination (at most {MAX_STATES} per load case), the worst kept (the safe \
             side).",
            apart.len(),
            list(&apart)
        ));
    }
    if !whole.is_empty() {
        let where_: Vec<String> = (whole.iter())
            .map(|(why, at)| format!("at {} structure(s) ({}): {why}", at.len(), list(at)))
            .collect();
        out.push(format!(
            "NOT ON THE SAFE SIDE: several sections on routes of different parameters{or_jumpers} \
             hang {} — \
             these take one set at a time, all of them the same; what is left out: one of them \
             under one route's parameters and another under another's at the same time; why it can \
             be unsafe: their wires may each pull hardest under a different route's parameters, \
             and their loads on the structure add up; what makes it safe: the same parameters on \
             the routes sharing those structures (Project › Criteria › Parameters per route).",
            where_.join("; ")
        ));
    }
    out
}

/// The loads of the line computed again under another set
/// ([`crate::parameter_sets::load_variants`]).
pub struct Run<'a> {
    /// The set in words.
    pub words: &'a str,
    /// The structures it was computed for.
    pub at: &'a BTreeSet<String>,
    /// Its loads.
    pub loads: Vec<&'a CaseLoads>,
}

/// The loads with each section under a set of its own ([`states`]).
#[derive(Debug, Default)]
pub struct States {
    /// Each a load case of its own, at the structures that have as many
    /// combinations: what the usage is computed on, in this order.
    pub loads: Vec<CaseLoads>,
    /// Per one of `loads`: the load case it is of, and at each of its
    /// structures which section is under which set.
    of: Vec<(String, BTreeMap<String, String>)>,
    /// Per (load case, structure): all combinations, where there are more
    /// than are taken.
    more: BTreeMap<(String, String), usize>,
    /// The (load case, structure) whose parts do not add up to its load.
    whole: BTreeSet<(String, String)>,
}

/// The loads of a source at one structure, summed by point: one per span
/// broken (or one, the case's).
type Shares = Vec<ByPoint>;

/// Adds `l` to `e`, at the same point.
fn merge(e: &mut AttachmentLoad, l: &AttachmentLoad) {
    for s in &l.sections {
        if !e.sections.contains(s) {
            e.sections.push(s.clone());
        }
    }
    for s in &l.sets {
        if !e.sets.contains(s) {
            e.sets.push(*s);
        }
    }
    for i in 0..3 {
        e.force[i] += l.force[i];
        e.local[i] += l.local[i];
        e.factored[i] += l.factored[i];
        e.couple[i] += l.couple[i];
        e.couple_factored[i] += l.couple_factored[i];
    }
    for i in 0..2 {
        e.pull_back[i] += l.pull_back[i];
        e.pull_ahead[i] += l.pull_ahead[i];
    }
    for p in &l.pulls_by_set {
        let own = set_pulls(&mut e.pulls_by_set, p.set);
        for i in 0..2 {
            own.back[i] += p.back[i];
            own.ahead[i] += p.ahead[i];
        }
    }
    e.span_verticals.extend_from_slice(&l.span_verticals);
}

/// The sum of `loads` by point.
fn sum<'a>(loads: impl IntoIterator<Item = &'a AttachmentLoad>) -> ByPoint {
    let mut out = ByPoint::new();
    for l in loads {
        match out.entry((l.structure.clone(), point_key(&l.point, l.lever))) {
            std::collections::btree_map::Entry::Vacant(e) => {
                e.insert(l.clone());
            }
            std::collections::btree_map::Entry::Occupied(mut e) => merge(e.get_mut(), l),
        }
    }
    out
}

/// Whether the two are the same loads, to rounding.
fn same(a: &ByPoint, b: &ByPoint) -> bool {
    let near = |x: &[f64; 3], y: &[f64; 3]| {
        let size = x.iter().chain(y).fold(1.0f64, |m, v| m.max(v.abs()));
        x.iter().zip(y).all(|(x, y)| (x - y).abs() <= 1e-9 * size)
    };
    a.len() == b.len()
        && a.iter().zip(b).all(|((k, x), (l, y))| {
            k == l
                && near(&x.force, &y.force)
                && near(&x.factored, &y.factored)
                && near(&x.couple_factored, &y.couple_factored)
        })
}

/// The loads of a case by structure and source: per span its loads.
type BySource<'a> = HashMap<
    &'a str,
    Vec<(
        &'a LoadSource,
        BTreeMap<Option<usize>, Vec<&'a AttachmentLoad>>,
    )>,
>;

fn by_source(c: &CaseLoads) -> BySource<'_> {
    let mut out: BySource = HashMap::new();
    for p in &c.parts {
        for l in &p.loads {
            let here = out.entry(&l.structure).or_default();
            let at = match here.iter().position(|(s, _)| **s == p.source) {
                Some(k) => k,
                None => {
                    here.push((&p.source, BTreeMap::new()));
                    here.len() - 1
                }
            };
            here[at].1.entry(p.span).or_default().push(l);
        }
    }
    out
}

/// What the parts of a unit are under one set.
struct Choice {
    /// The run it is of (none: its sections under their own routes' sets).
    run: Option<usize>,
    loads: Shares,
}

/// The structure something is at.
type StructureOf<T> = fn(&T) -> &str;

/// What of a case is at each structure, in its order there: sorted by
/// structure once, so that no structure reads the whole line's.
struct AtEach<'a, T> {
    of: HashMap<&'a str, Vec<&'a T>>,
    /// (The tests' comparison: every structure reads all of them.)
    #[cfg(test)]
    unsorted: Option<(&'a [T], StructureOf<T>)>,
}

impl<'a, T> AtEach<'a, T> {
    fn new(all: &'a [T], structure: StructureOf<T>, _sorted: bool) -> Self {
        #[cfg(test)]
        if !_sorted {
            return Self {
                of: HashMap::new(),
                unsorted: Some((all, structure)),
            };
        }
        let mut of: HashMap<&str, Vec<&T>> = HashMap::new();
        for x in all {
            of.entry(structure(x)).or_default().push(x);
        }
        Self {
            of,
            #[cfg(test)]
            unsorted: None,
        }
    }

    /// Those at structure `id`.
    fn at(&self, id: &str) -> Vec<&'a T> {
        #[cfg(test)]
        if let Some((all, structure)) = self.unsorted {
            return all.iter().filter(|x| structure(x) == id).collect();
        }
        self.of.get(id).cloned().unwrap_or_default()
    }
}

impl<'a> AtEach<'a, AttachmentLoad> {
    fn loads(all: &'a [AttachmentLoad], sorted: bool) -> Self {
        Self::new(all, |l| &l.structure, sorted)
    }
}

impl<'a> AtEach<'a, MissingWire> {
    fn missing(of: &'a CaseLoads, sorted: bool) -> Self {
        Self::new(&of.missing, |m| &m.structure, sorted)
    }
}

/// Every combination of the sets at the structures of `line` where several
/// sections may be under different ones ([`structures`]), for each load case
/// of `base` (each section under its own routes' first set), from the solves
/// `runs` under the others; without those that are one of these solves.
/// Structures or cases of level 3 or 4: none.
///
/// Expected cost: sums only, a few microseconds a combination; the loads of a
/// case are read once, whatever the number of structures.
pub fn states(line: &Line, base: &[&CaseLoads], runs: &[Run<'_>]) -> States {
    states_read(line, base, runs, true)
}

/// [`states`]; `sorted`: false in the tests alone, each structure looking for
/// its own through all the loads.
pub(crate) fn states_read(
    line: &Line,
    base: &[&CaseLoads],
    runs: &[Run<'_>],
    sorted: bool,
) -> States {
    let mut out = States::default();
    if runs.is_empty() {
        return out;
    }
    let on = structures(line);
    let sets = line.parameter_sets();
    let index: HashMap<&str, usize> = (line.sections.iter().enumerate())
        .map(|(k, s)| (s.id.as_str(), k))
        .collect();
    let naming = Naming {
        sets: &sets,
        jumpers: (line.jumpers.iter().map(|j| j.id.as_str()))
            .zip(crate::jumper_sets::of(line, &sets))
            .collect(),
        index: &index,
        of_run: (runs.iter())
            .map(|r| (0..sets.sets.len()).find(|&i| sets.words(i) == r.words))
            .collect(),
    };
    let together = Together::of(line, &sets);
    for base in base.iter().filter(|c| c.level.is_none()) {
        let own = by_source(base);
        let theirs: Vec<Option<(AtEach<MissingWire>, BySource)>> = (runs.iter())
            .map(|r| r.loads.iter().find(|c| c.case.name == base.case.name))
            .map(|c| c.map(|c| (AtEach::missing(c, sorted), by_source(c))))
            .collect();
        let of_case = AtEach::loads(&base.loads, sorted);
        let of_breaks: Vec<AtEach<AttachmentLoad>> = (base.broken_each.iter())
            .map(|b| AtEach::loads(&b.loads, sorted))
            .collect();
        let missing = AtEach::missing(base, sorted);
        let spans: Vec<Option<usize>> = if base.broken_each.is_empty() {
            vec![None]
        } else {
            base.broken_each.iter().map(|b| Some(b.span)).collect()
        };
        let mut made: Vec<(CaseLoads, BTreeMap<String, String>)> = Vec::new();
        for id in &on {
            let mine = of_case.at(id);
            let at_points = |loads: &[&AttachmentLoad]| -> ByPoint {
                sum((loads.iter().copied()).filter(|l| !l.point.is_empty()))
            };
            // (Not computed for it: another load case's, or left out.)
            if !mine.iter().any(|l| !l.point.is_empty()) {
                continue;
            }
            let load: Shares = if base.broken_each.is_empty() {
                vec![at_points(&mine)]
            } else {
                of_breaks.iter().map(|b| at_points(&b.at(id))).collect()
            };
            let here: Vec<(usize, Vec<&MissingWire>, &BySource)> = (theirs.iter().enumerate())
                .filter(|(r, _)| runs[*r].at.contains(id))
                .filter_map(|(r, c)| c.as_ref().map(|(missing, by)| (r, missing.at(id), by)))
                .collect();
            let mut sources: Vec<&LoadSource> = Vec::new();
            let all = std::iter::once(&own).chain(here.iter().map(|h| h.2));
            for (s, _) in all.filter_map(|by| by.get(id.as_str())).flatten() {
                if !sources.contains(s) {
                    sources.push(s);
                }
            }
            let shares = |by: &BySource, unit: &[usize]| -> Shares {
                let of = by.get(id.as_str());
                (spans.iter())
                    .map(|span| {
                        sum((unit.iter())
                            .filter_map(|&k| of?.iter().find(|(s, _)| *s == sources[k]))
                            .filter_map(|(_, at)| at.get(span))
                            .flatten()
                            .copied())
                    })
                    .collect()
            };
            let every: Vec<usize> = (0..sources.len()).collect();
            let key = (base.case.name.clone(), id.clone());
            let whole = shares(&own, &every);
            if whole.iter().zip(&load).any(|(a, b)| !same(a, b)) {
                // (Never: tested. Then nothing is taken apart, and said.)
                out.whole.insert(key);
                continue;
            }
            let units = together.units(&sources);
            // Per unit, what it can be under; per run, which of these it is.
            let mut choices: Vec<Vec<Choice>> = Vec::new();
            let mut of_run: Vec<Vec<Option<usize>>> = vec![Vec::new(); here.len()];
            for unit in &units {
                let mut can = vec![Choice {
                    run: None,
                    loads: shares(&own, unit),
                }];
                for (n, (r, missing, by)) in here.iter().enumerate() {
                    let not_solved = missing.iter().any(|m| {
                        unit.iter().any(|&k| match (sources[k], m.kind) {
                            (LoadSource::Section(s), WireKind::Section) => *s == m.id,
                            (LoadSource::Jumpers(js), WireKind::Jumper) => js.contains(&m.id),
                            _ => false,
                        })
                    });
                    of_run[n].push((!not_solved).then(|| {
                        let loads = shares(by, unit);
                        let alike =
                            |c: &Choice| c.loads.iter().zip(&loads).all(|(a, b)| same(a, b));
                        can.iter().position(alike).unwrap_or_else(|| {
                            can.push(Choice {
                                run: Some(*r),
                                loads,
                            });
                            can.len() - 1
                        })
                    }));
                }
                choices.push(can);
            }
            // Those solved as they are.
            let mut solved: BTreeSet<Vec<usize>> = BTreeSet::from([vec![0; units.len()]]);
            solved.extend((of_run.into_iter()).filter_map(|r| r.into_iter().collect()));
            let count = choices
                .iter()
                .fold(1usize, |n, c| n.saturating_mul(c.len()));
            if count > solved.len().max(MAX_STATES) {
                out.more.insert(key, count);
            }
            let room = MAX_STATES.saturating_sub(solved.len());
            let of_count: Vec<usize> = choices.iter().map(Vec::len).collect();
            let mixed = combinations(&of_count).filter(|c| !solved.contains(c));
            let bodies: Vec<&AttachmentLoad> =
                (mine.into_iter()).filter(|l| l.point.is_empty()).collect();
            let missing = missing.at(id);
            for (n, chosen) in mixed.take(room).enumerate() {
                if made.len() == n {
                    made.push((empty_state(base, n), BTreeMap::new()));
                }
                let (into, words) = &mut made[n];
                let picked = || choices.iter().zip(&chosen).map(|(can, &k)| &can[k]);
                put(into, line, !base.broken_each.is_empty(), &spans, &|span| {
                    sum(picked().flat_map(|c| c.loads[span].values()))
                });
                into.loads.extend(bodies.iter().copied().cloned());
                into.missing.extend(missing.iter().copied().cloned());
                let units = units.iter().zip(&choices).zip(picked());
                let units = units.filter(|((_, can), _)| can.len() > 1);
                words.insert(
                    id.clone(),
                    naming.words(
                        units.map(|((unit, _), c)| {
                            (unit.iter().map(|&k| sources[k]).collect(), c.run)
                        }),
                    ),
                );
            }
        }
        for (loads, words) in made {
            out.loads.push(loads);
            out.of.push((base.case.name.clone(), words));
        }
    }
    out
}

/// Every choice of one of `sizes[k]` for each k, the first changing fastest.
pub fn combinations(sizes: &[usize]) -> impl Iterator<Item = Vec<usize>> + use<> {
    let sizes = sizes.to_vec();
    let mut next = (!sizes.contains(&0)).then(|| vec![0; sizes.len()]);
    std::iter::from_fn(move || {
        let now = next.take()?;
        let mut then = now.clone();
        for (k, n) in sizes.iter().enumerate() {
            then[k] += 1;
            if then[k] < *n {
                next = Some(then);
                break;
            }
            then[k] = 0;
        }
        Some(now)
    })
}

/// The `n`th combination of the case of `base`, without loads.
fn empty_state(base: &CaseLoads, n: usize) -> CaseLoads {
    let mut case = base.case.clone();
    case.of_set = Some(case.set_name().to_owned());
    // (A name of its own: a plugin gets every case of a structure at once.)
    case.name = format!("{} · combination {}", case.name, n + 1);
    CaseLoads {
        case,
        loads: Vec::new(),
        failed: Vec::new(),
        missing: Vec::new(),
        structure_wind: base.structure_wind,
        broken_each: (base.broken_each.iter())
            .map(|b| BrokenLoads {
                span: b.span,
                loads: Vec::new(),
            })
            .collect(),
        notes: Vec::new(),
        unknown_sets: Vec::new(),
        lifted: Default::default(),
        own_pull: Default::default(),
        // (The combinations are put together of the solves of the case.)
        broken_slack: base.broken_slack.clone(),
        level: None,
        parts: Vec::new(),
    }
}

/// Into `into` the wires' loads `of` (by the number of the span in `spans`)
/// at a structure.
fn put(
    into: &mut CaseLoads,
    line: &Line,
    broken_each: bool,
    spans: &[Option<usize>],
    of: &dyn Fn(usize) -> ByPoint,
) {
    let mut worst = of(0);
    if broken_each {
        // As a broken wire in every span: the largest of each component, and
        // each break on its own.
        for k in 0..spans.len() {
            let at = of(k);
            if k > 0 {
                for (key, l) in &at {
                    match worst.get_mut(key) {
                        Some(e) => envelope(e, l, line),
                        None => {
                            worst.insert(key.clone(), l.clone());
                        }
                    }
                }
            }
            into.broken_each[k].loads.extend(at.into_values());
        }
    }
    into.loads.extend(worst.into_values());
}

/// Which section is under which set, in words.
struct Naming<'a> {
    sets: &'a ParameterSets,
    /// The sections' numbers by id.
    index: &'a HashMap<&'a str, usize>,
    /// The sets each jumper may be under, by id.
    jumpers: HashMap<&'a str, Vec<usize>>,
    /// The set of each run.
    of_run: Vec<Option<usize>>,
}

impl Naming<'_> {
    /// (under) "the line's parameters (S1, S3) and route B's parameters
    /// (S2)" of `units`: their sources and the run they are of.
    fn words<'s>(
        &self,
        units: impl Iterator<Item = (Vec<&'s LoadSource>, Option<usize>)>,
    ) -> String {
        let mut by_set: Vec<(usize, Vec<String>)> = Vec::new();
        for (sources, run) in units {
            let run = run.and_then(|r| self.of_run[r]);
            let mut named: Vec<(usize, String)> = Vec::new();
            for s in &sources {
                let LoadSource::Section(id) = s else { continue };
                let Some(&k) = self.index.get(id.as_str()) else {
                    continue;
                };
                if self.sets.own[k].len() > 1 {
                    let own = run.filter(|i| self.sets.own[k].contains(i));
                    let set = own.unwrap_or_else(|| self.sets.governing(k));
                    named.push((set, id.clone()));
                }
            }
            if named.is_empty() {
                // A jumper between sections of one set each: it alone changes.
                for s in &sources {
                    let LoadSource::Jumpers(js) = s else { continue };
                    for j in js {
                        if let Some(own) = self.jumpers.get(j.as_str())
                            && own.len() > 1
                        {
                            let set = run.filter(|i| own.contains(i)).unwrap_or(own[0]);
                            named.push((set, format!("jumper {j}")));
                        }
                    }
                }
            }
            if named.is_empty() {
                let names: Vec<_> = sources.iter().map(|s| s.name()).collect();
                named.push((run.unwrap_or(0), names.join(", ")));
            }
            for (set, name) in named {
                match by_set.iter_mut().find(|b| b.0 == set) {
                    Some(b) => b.1.push(name),
                    None => by_set.push((set, vec![name])),
                }
            }
        }
        let each: Vec<String> = (by_set.iter())
            .map(|(set, names)| format!("{} ({})", self.sets.words(*set), names.join(", ")))
            .collect();
        each.join(" and ")
    }
}

impl States {
    /// The combinations of load case `case` at structure `id`: which section
    /// is under which set, and the loads (those of other structures too).
    pub fn at<'a>(
        &'a self,
        case: &'a str,
        id: &'a str,
    ) -> impl Iterator<Item = (&'a str, &'a CaseLoads)> {
        (self.of.iter().zip(&self.loads))
            .filter(move |((of, _), _)| of == case)
            .filter_map(move |((_, words), c)| Some((words.get(id)?.as_str(), c)))
    }

    /// How many combinations load case `case` has at structure `id`, where
    /// they are not all taken.
    pub fn more(&self, case: &str, id: &str) -> Option<usize> {
        self.more.get(&(case.to_owned(), id.to_owned())).copied()
    }

    /// What is not taken of load case `case` at structure `id`, in words.
    pub fn left_out(&self, case: &str, id: &str) -> Vec<String> {
        let key = (case.to_owned(), id.to_owned());
        let mut out = Vec::new();
        if let Some(n) = self.more.get(&key) {
            out.push(format!(
                "NOT ALL CHECKED, NOT ON THE SAFE SIDE: Parameters per route: the sets of its \
                 sections make {n} combinations, of which {MAX_STATES} are taken (those with every \
                 section under one set at a time first); one left out can load it more; safe: the \
                 same parameters on the routes sharing it"
            ));
        }
        if self.whole.contains(&key) {
            out.push(
                "NOT ON THE SAFE SIDE: Parameters per route: its loads by section do not add up to \
                 its load, so each set is taken for all of its sections at once; left out: each \
                 under a set of its own, which can load it more; safe: the same parameters on the \
                 routes sharing it"
                    .to_owned(),
            );
        }
        out
    }

    /// Every combination as a load case of its own at its structure, named by
    /// it: "ice, under route A's parameters (S1) and route B's parameters
    /// (S2)".
    pub fn cases(&self) -> Vec<(&str, CaseLoads)> {
        let mut out = Vec::new();
        for ((case, words), c) in self.of.iter().zip(&self.loads) {
            for (id, words) in words {
                let mut c = c.clone();
                c.case.name = format!("{case}, under {words}");
                c.loads.retain(|l| l.structure == *id);
                c.missing.retain(|m| m.structure == *id);
                for b in &mut c.broken_each {
                    b.loads.retain(|l| l.structure == *id);
                }
                c.notes = self.left_out(case, id);
                c.notes.extend(c.broken_slack.at(id).note());
                out.push((id.as_str(), c));
            }
        }
        out
    }
}

/// Into `loads` and their `usage` (the worst of every section under one set at
/// a time, [`crate::parameter_sets::keep_worst`]) the worst of the
/// combinations `states`, whose usage is `of_states` (one per
/// [`States::loads`], in their order): where it is the larger **usage** (none
/// to compare: the larger load) it is kept with its loads, named. What is not
/// taken is said at the structure and in the case.
pub fn keep_worst(
    loads: &mut [CaseLoads],
    usage: &mut [CaseUsage],
    states: &States,
    of_states: Vec<CaseUsage>,
) {
    // Per (case, structure) its combinations' usage, by their number.
    let mut found: BTreeMap<(&str, &str), Vec<(usize, crate::capacity::StructureUsage)>> =
        BTreeMap::new();
    for (k, u) in of_states.into_iter().enumerate() {
        let (case, words) = &states.of[k];
        for s in u.structures {
            if let Some((id, _)) = words.get_key_value(&s.structure) {
                found.entry((case, id)).or_default().push((k, s));
            }
        }
    }
    let of_case = |usage: &mut [CaseUsage], case: &str| usage.iter().position(|c| c.case == case);
    // Per case, the structure and the number of the combination kept.
    let mut taken: BTreeMap<&str, Vec<(&str, usize)>> = BTreeMap::new();
    for ((case, id), mut all) in found {
        let (Some(at), Some(own)) = (
            of_case(usage, case),
            loads.iter().find(|c| c.case.name == case),
        ) else {
            continue;
        };
        let Some(ours) = usage[at].structures.iter_mut().find(|s| s.structure == id) else {
            continue;
        };
        let of = |k: usize| largest(&states.loads[k].loads, id);
        let mut best = 0;
        for k in 1..all.len() {
            let two = [k, best].map(|k| (used(&all[k].1), of(all[k].0)));
            if worse_of(two[0], two[1]).0 {
                best = k;
            }
        }
        let count = all.len();
        let (k, mut theirs) = all.swap_remove(best);
        let words = &states.of[k].1[id];
        let own_load = largest(&own.loads, id);
        let (a, b) = (used(&theirs), used(ours));
        let (worse, by_load) = worse_of((a, of(k)), (b, own_load));
        let what = |now: String, before: String, of: &str| {
            if worse {
                format!(
                    "under {words} — the larger {of}, {now}, kept (with every section under one \
                     set at a time: {before}; the safe side)"
                )
            } else {
                format!(
                    "also computed with each section under a set of its own ({count} more \
                     combinations of the sets) — {of} {now} at most, under {words}, not larger"
                )
            }
        };
        let what = if by_load {
            what(kept(of(k)), kept(own_load), "load")
        } else {
            what(show(a), show(b), "usage")
        };
        // The largest components of those not kept.
        let mut others = [0.0f64; 3];
        let mut add = |c: [f64; 3]| others.iter_mut().zip(c).for_each(|(m, x)| *m = m.max(x));
        for (n, _) in &all {
            add(components(&states.loads[*n].loads, id));
        }
        let (mine, best) = (
            components(&own.loads, id),
            components(&states.loads[k].loads, id),
        );
        add(if worse { mine } else { best });
        let more = by_load
            .then(|| larger(others, if worse { best } else { mine }))
            .flatten();
        if worse {
            std::mem::swap(&mut theirs, ours);
            ours.under = Some(words.clone());
            taken.entry(case).or_default().push((id, k));
        }
        ours.notes.push(format!("Parameters per route: {what}"));
        if let Some(more) = more {
            ours.notes.push(format!(
                "NOT ON THE SAFE SIDE: with another combination of the sets a component of the \
                 load is larger ({more}), and nothing says which one the structure withstands \
                 less. Safe: a structure type with its allowable loads, model or pole, so that \
                 the usage decides"
            ));
            ours.noted += 1;
        }
        left_out(ours, theirs);
        for (_, s) in all {
            left_out(ours, s);
        }
    }
    // What is not taken.
    let keys: BTreeSet<&(String, String)> = states.more.keys().chain(&states.whole).collect();
    for (case, id) in keys {
        let said = states.left_out(case, id);
        if let Some(at) = of_case(usage, case)
            && let Some(s) = usage[at].structures.iter_mut().find(|s| s.structure == *id)
        {
            s.noted += said.len();
            s.notes.extend(said.iter().cloned());
        }
        if let Some(c) = loads.iter_mut().find(|c| c.case.name == *case) {
            c.notes.extend(said.iter().map(|n| format!("{id}: {n}")));
        }
    }
    for c in loads.iter_mut() {
        c.parts = Vec::new();
        let Some(from) = taken.get(c.case.name.as_str()) else {
            continue;
        };
        for &(id, k) in from {
            let (id, theirs) = (BTreeSet::from([id]), &states.loads[k]);
            swap_loads(&mut c.loads, &theirs.loads, &id);
            for (b, t) in c.broken_each.iter_mut().zip(&theirs.broken_each) {
                swap_loads(&mut b.loads, &t.loads, &id);
            }
        }
        let named: Vec<String> = (from.iter())
            .map(|&(id, k)| format!("{id} under {}", states.of[k].1[id]))
            .collect();
        c.notes.push(format!(
            "Parameters per route: the loads of {} structure(s) with each section under a set of \
             its own, where they are the worse (the safe side): {}",
            named.len(),
            list(&named)
        ));
    }
}
