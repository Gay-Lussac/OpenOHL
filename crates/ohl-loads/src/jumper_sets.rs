// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The parameter sets a jumper's own load is taken under**
//! (`docs/theory/route-parameters.md`, 2026-12-28; before, the line's
//! whatever the jumper's route).
//!
//! A jumper's own load is what its support strings, a post or a point no
//! section ends at take of it. It may be under every set of the routes of the
//! sections at its two ends; jumpers that hang on each other, or meet at a
//! point where no section ends, under those of all of them. The structure
//! loads take it under the first of these, and, computed again under each
//! other one, under that ([`crate::parameter_sets::load_variants`]), the worst
//! kept. (What a jumper puts on a section's clamp is solved with the section,
//! under the section's set.)
//!
//! **Where it hangs** ([`Drawn`]) is under one of them, that of the section at
//! its first end: the one place every check and drawing outside the line's own
//! solve takes it from.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use ohl_line::jumper::{JumperShape, WindPath};
use ohl_line::parameters::ParameterSets;
use ohl_line::solve::SectionShape;
use ohl_line::{JumperEnd, JumperLoads, Line, LineError, SectionPoint, Tap};
use ohl_weather::WeatherCase;

use crate::each_set::{join, root};

/// Per jumper of `line`, the sets (their numbers in `sets`, ascending; never
/// empty) its own load may be under.
pub(crate) fn of(line: &Line, sets: &ParameterSets) -> Vec<Vec<usize>> {
    if sets.is_trivial() {
        return vec![vec![0]; line.jumpers.len()];
    }
    let mut index: HashMap<&str, usize> = HashMap::new();
    let mut holding: HashMap<&SectionPoint, Vec<usize>> = HashMap::new();
    for (k, s) in line.sections.iter().enumerate() {
        index.entry(&s.id).or_insert(k);
        for p in &s.points {
            holding.entry(p).or_default().push(k);
        }
    }
    let number: HashMap<&str, usize> = (line.jumpers.iter().enumerate())
        .map(|(k, j)| (j.id.as_str(), k))
        .collect();
    let mut met: Vec<usize> = (0..line.jumpers.len()).collect();
    let mut first_at: HashMap<&SectionPoint, usize> = HashMap::new();
    let mut each: Vec<BTreeSet<usize>> = Vec::new();
    for (k, j) in line.jumpers.iter().enumerate() {
        let mut own = BTreeSet::new();
        for end in [&j.from, &j.to] {
            match end {
                JumperEnd::Wire(p) => match holding.get(p) {
                    Some(on) => own.extend(on.iter().flat_map(|&s| &sets.own[s])),
                    None => join(&mut met, *first_at.entry(p).or_insert(k), k),
                },
                JumperEnd::Tap { tap } => {
                    let section = line.tap_section(tap, 0);
                    let on = section.and_then(|s| index.get(s.id.as_str()));
                    own.extend(on.into_iter().flat_map(|&s| &sets.own[s]));
                    if let Tap::Jumper { jumper, .. } = tap
                        && let Some(&host) = number.get(jumper.as_str())
                    {
                        join(&mut met, host, k);
                    }
                }
            }
        }
        each.push(own);
    }
    let mut together: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for (k, own) in each.iter().enumerate() {
        together.entry(root(&met, k)).or_default().extend(own);
    }
    // On no section at either end: the routes of the structures it ends at.
    if together.values().any(BTreeSet::is_empty) {
        let routes = line.structure_routes();
        let set_of = |r: &String| sets.sets.iter().position(|(_, on)| on.contains(r));
        let mut found: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        for (k, j) in line.jumpers.iter().enumerate() {
            let at = root(&met, k);
            if !together[&at].is_empty() {
                continue;
            }
            let on = [&j.from, &j.to].into_iter().filter_map(|e| e.structure());
            let on = on.filter_map(|s| routes.get(s)).flatten();
            found.entry(at).or_default().extend(on.filter_map(set_of));
        }
        together.extend(found);
    }
    (0..line.jumpers.len())
        .map(|k| match &together[&root(&met, k)] {
            none if none.is_empty() => vec![0],
            some => some.iter().copied().collect(),
        })
        .collect()
}

/// The jumpers of `line` by the set their own load is taken under: the line to
/// solve them on (its criteria that set's; its sections each under its own
/// routes', its jumpers all of them, in the same order) and their numbers. A
/// line of one set: itself, with all of them.
pub(crate) fn lines(line: &Line) -> Vec<(Cow<'_, Line>, Vec<usize>)> {
    let all = || vec![(Cow::Borrowed(line), (0..line.jumpers.len()).collect())];
    if line.jumpers.is_empty() || !line.has_route_parameters() {
        return all();
    }
    let sets = line.parameter_sets();
    if sets.is_trivial() {
        return all();
    }
    let first = of(line, &sets).into_iter().map(|own| own[0]);
    under(line, &sets, first)
}

/// Per jumper of `line` the set (its number in `sets`) it hangs under, as
/// every weather case draws it: that of the section at its first end, else at
/// its other end, else the first of the routes of the structures it ends at.
///
/// Expected cost: a pass over the line.
pub fn drawn_under(line: &Line, sets: &ParameterSets) -> Vec<usize> {
    if sets.is_trivial() || line.jumpers.is_empty() {
        return vec![0; line.jumpers.len()];
    }
    let index = ohl_line::index::LineIndex::of(line);
    let mut number: HashMap<&str, usize> = HashMap::new();
    for (k, s) in line.sections.iter().enumerate() {
        number.entry(&s.id).or_insert(k);
    }
    let own = std::cell::OnceCell::new();
    (line.jumpers.iter().enumerate())
        .map(|(k, j)| {
            let section = index.jumper_section(line, j);
            match section.and_then(|s| number.get(s.id.as_str())) {
                Some(&s) => sets.governing(s),
                None => own.get_or_init(|| of(line, sets))[k][0],
            }
        })
        .collect()
}

/// The jumpers of `line` by the set they are **drawn** under
/// ([`drawn_under`]). The same pairs as [`lines`].
pub(crate) fn drawn(line: &Line) -> Vec<(Cow<'_, Line>, Vec<usize>)> {
    let sets = (!line.jumpers.is_empty() && line.has_route_parameters())
        .then(|| line.parameter_sets())
        .filter(|s| !s.is_trivial());
    match sets {
        Some(sets) => under(line, &sets, drawn_under(line, &sets).into_iter()),
        None => vec![(Cow::Borrowed(line), (0..line.jumpers.len()).collect())],
    }
}

/// The jumpers of a line ready to be solved on its solved sections, each under
/// the parameters it is drawn with ([`drawn_under`]): what a check or a drawing
/// solves them by (2026-12-29; before, the checks beside the drawing took the
/// line's own parameters for every jumper). A line whose routes carry no
/// parameters of their own: [`ohl_line::jumper::solve_jumpers_on`] of the line
/// itself, the same to the bit.
///
/// Made once for all the solves of a run: it copies the line once per set.
pub struct Drawn<'l> {
    /// Per set the line to solve on (with every jumper: what the others put on
    /// the clamps is in a jumper's own cut) and the numbers of its jumpers.
    lines: Vec<(Cow<'l, Line>, Vec<usize>)>,
    jumpers: usize,
}

impl<'l> Drawn<'l> {
    /// Of `line`.
    ///
    /// Expected cost: none when no route carries parameters; else the sets of
    /// the line once, a pass over its jumpers and a copy of it per set.
    pub fn of(line: &'l Line) -> Self {
        Self {
            lines: drawn(line),
            jumpers: line.jumpers.len(),
        }
    }

    /// Per set the line to solve on and the numbers of the jumpers drawn under
    /// that set.
    pub fn lines(&self) -> impl Iterator<Item = (&Line, &[usize])> {
        self.lines.iter().map(|(l, on)| (&**l, on.as_slice()))
    }

    /// Every jumper solved in `case` on the sections' `shapes` (each under its
    /// own governing set, as every line solve gives them) along `path`, in the
    /// line's order.
    ///
    /// Expected cost: that of [`ohl_line::jumper::solve_jumpers_on`], once per
    /// set some of the jumpers are drawn under.
    pub fn solve(
        &self,
        library: &ohl_cables::Library,
        case: &WeatherCase,
        shapes: &[SectionShape],
        path: WindPath,
    ) -> Vec<Result<JumperShape, LineError>> {
        let solve = |l: &Line| ohl_line::jumper::solve_jumpers_on(l, library, case, shapes, path);
        if let [(one, _)] = self.lines.as_slice() {
            return solve(one);
        }
        let mut out: Vec<Option<Result<JumperShape, LineError>>> = vec![None; self.jumpers];
        for (l, on) in &self.lines {
            let mut solved: Vec<_> = solve(l).into_iter().map(Some).collect();
            for &k in on {
                out[k] = solved[k].take();
            }
        }
        (out.into_iter())
            .map(|r| r.unwrap_or_else(|| Err(LineError::Invalid("not solved".into()))))
            .collect()
    }
}

/// Every jumper of `line` solved in `case` on the sections' `shapes`, each
/// under the parameters of its route ([`Drawn`]): what
/// [`ohl_line::jumper::solve_jumpers`] is on a line whose routes carry none.
pub fn solve_jumpers(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    shapes: &[SectionShape],
) -> Vec<Result<JumperShape, LineError>> {
    Drawn::of(line).solve(library, case, shapes, WindPath::default())
}

/// The jumpers of `line` by the set `of_each` gives each: the line to solve
/// them on and their numbers.
fn under<'l>(
    line: &'l Line,
    sets: &ParameterSets,
    of_each: impl Iterator<Item = usize>,
) -> Vec<(Cow<'l, Line>, Vec<usize>)> {
    let mut by_set: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (k, set) in of_each.enumerate() {
        by_set.entry(set).or_default().push(k);
    }
    (by_set.into_iter())
        .map(|(i, on)| {
            let mut under = match i {
                0 => Cow::Borrowed(line),
                i => Cow::Owned(line.preferring(sets, i)),
            };
            // The wires in the versions of that set.
            let library = sets.sets[i].0.library;
            for &k in &on {
                let cable = &line.jumpers[k].cable;
                let read = line.route_libraries.wire_in(library, cable);
                if read != cable {
                    under.to_mut().jumpers[k].cable = read.to_owned();
                }
            }
            (under, on)
        })
        .collect()
}

/// `line` with the calculation option `how` for its jumpers' loads and only
/// the jumpers that may be under it: what a note on that option reads. None: no
/// jumper is.
pub fn with_loads(line: &Line, how: JumperLoads) -> Option<Cow<'_, Line>> {
    if line.jumpers.is_empty() {
        return None;
    }
    let sets = (line.has_route_parameters())
        .then(|| line.parameter_sets())
        .filter(|s| !s.is_trivial());
    let Some(sets) = sets else {
        return (line.solver.jumper_loads == how).then_some(Cow::Borrowed(line));
    };
    let on: Vec<bool> = (of(line, &sets).iter())
        .map(|own| (own.iter()).any(|&i| sets.sets[i].0.solver.jumper_loads == how))
        .collect();
    if !on.contains(&true) {
        return None;
    }
    if line.solver.jumper_loads == how && !on.contains(&false) {
        return Some(Cow::Borrowed(line));
    }
    let mut out = line.clone();
    out.solver.jumper_loads = how;
    let mut on = on.into_iter();
    out.jumpers.retain(|_| on.next() == Some(true));
    Some(Cow::Owned(out))
}
