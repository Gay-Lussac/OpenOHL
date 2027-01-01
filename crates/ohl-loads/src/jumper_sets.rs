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
//! point where no section ends or on a post that gives way, under those of all
//! of them. The structure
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
///
/// Expected cost: a pass over the line.
pub fn of(line: &Line, sets: &ParameterSets) -> Vec<Vec<usize>> {
    if sets.is_trivial() {
        return vec![vec![0]; line.jumpers.len()];
    }
    let (met, sections) = at_ends(line);
    let own_of = |at: &BTreeSet<usize>| -> BTreeSet<usize> {
        at.iter().flat_map(|&s| &sets.own[s]).copied().collect()
    };
    let mut together: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for (k, at) in sections.iter().enumerate() {
        let own = own_of(at);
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

/// The jumpers of `line` that hang on each other, meet at a point where no
/// section ends or share a post that gives way, as one ([`root`] of their
/// numbers), and the sections (their places) at the ends of each jumper.
///
/// Expected cost: a pass over the line.
pub(crate) fn at_ends(line: &Line) -> (Vec<usize>, Vec<BTreeSet<usize>>) {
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
        let mut at = BTreeSet::new();
        for end in [&j.from, &j.to] {
            match end {
                JumperEnd::Wire(p) => match holding.get(p) {
                    Some(on) => at.extend(on.iter().copied()),
                    None => join(&mut met, *first_at.entry(p).or_insert(k), k),
                },
                JumperEnd::Tap { tap } => {
                    let section = line.tap_section(tap, 0);
                    let on = section.and_then(|s| index.get(s.id.as_str()));
                    at.extend(on.copied());
                    if let Tap::Jumper { jumper, .. } = tap
                        && let Some(&host) = number.get(jumper.as_str())
                    {
                        join(&mut met, host, k);
                    }
                }
            }
        }
        each.push(at);
    }
    // (On a post that gives way: each moves the others' ends.)
    for on in ohl_line::post::deflection::sharing(line) {
        let mut on = on.into_iter();
        if let Some(first) = on.next() {
            on.for_each(|k| join(&mut met, first, k));
        }
    }
    (met, each)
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
    lines: Vec<UnderSet<'l>>,
    jumpers: usize,
}

/// The jumpers drawn under one set.
struct UnderSet<'l> {
    /// The line to solve on, with every jumper: what the others put on the
    /// clamps is in a jumper's own cut.
    line: Cow<'l, Line>,
    /// The numbers of the jumpers drawn under the set.
    on: Vec<usize>,
    /// Those to solve for them one by one ([`one_by_one`]). None: every jumper
    /// of the line together.
    order: Option<Vec<Vec<usize>>>,
}

impl<'l> Drawn<'l> {
    /// Of `line`.
    ///
    /// Expected cost: none when no route carries parameters; else the sets of
    /// the line once, a pass over its jumpers and a copy of it per set.
    pub fn of(line: &'l Line) -> Self {
        let lines = drawn(line);
        let several = lines.len() > 1;
        let levels = several.then(|| line.jumper_order().ok()).flatten();
        Self {
            lines: (lines.into_iter())
                .map(|(line, on)| {
                    let order = levels.as_ref().and_then(|l| one_by_one(&line, l, &on));
                    UnderSet { line, on, order }
                })
                .collect(),
            jumpers: line.jumpers.len(),
        }
    }

    /// Per set the line to solve on and the numbers of the jumpers drawn under
    /// that set.
    pub fn lines(&self) -> impl Iterator<Item = (&Line, &[usize])> {
        self.lines.iter().map(|u| (&*u.line, u.on.as_slice()))
    }

    /// Every jumper solved in `case` on the sections' `shapes` (each under its
    /// own governing set, as every line solve gives them) along `path`, in the
    /// line's order; those of a line of several sets on at most `threads`
    /// threads (within jobs run side by side, their share of the cores).
    ///
    /// Expected cost: that of [`ohl_line::jumper::solve_jumpers_on`] and,
    /// under several sets, the lookups of the line once per set. A set with a
    /// jumper at a structure whose hinged post holds jumpers alone or on a post
    /// that gives way, and a line whose jumpers hang on each other in a ring: every jumper of the line
    /// once more.
    pub fn solve(
        &self,
        library: &ohl_cables::Library,
        case: &WeatherCase,
        shapes: &[SectionShape],
        path: WindPath,
        threads: usize,
    ) -> Vec<Result<JumperShape, LineError>> {
        let all = |l: &Line| ohl_line::jumper::solve_jumpers_on(l, library, case, shapes, path);
        if let [one] = self.lines.as_slice() {
            return all(&one.line);
        }
        let mut out: Vec<Option<Result<JumperShape, LineError>>> = vec![None; self.jumpers];
        for u in &self.lines {
            let mut solved = match &u.order {
                Some(order) => solve_in_order(&u.line, library, case, shapes, path, order, threads),
                None => all(&u.line).into_iter().map(Some).collect(),
            };
            for &k in &u.on {
                out[k] = solved[k].take();
            }
        }
        (out.into_iter())
            .map(|r| r.unwrap_or_else(|| Err(LineError::Invalid("not solved".into()))))
            .collect()
    }
}

/// The jumpers of `line` to solve for those of `on`, one by one: themselves and
/// the ones they hang on, as `levels` ([`Line::jumper_order`]) has them. None
/// where they are solved with others: at a structure with a hinged post holding
/// jumpers' ends alone, turned with all of them
/// ([`ohl_line::post::jumper_pivots`]), or on a post that gives way, moved by
/// all of them ([`ohl_line::post::deflection::sharing`]).
fn one_by_one(line: &Line, levels: &[Vec<usize>], on: &[usize]) -> Option<Vec<Vec<usize>>> {
    let mut wanted = vec![false; line.jumpers.len()];
    for &k in on {
        wanted[k] = true;
    }
    let mut wanted_ids: BTreeSet<&str> = BTreeSet::new();
    let mut order: Vec<Vec<usize>> = (levels.iter().rev())
        .map(|level| {
            let of: Vec<usize> = (level.iter().copied())
                .filter(|&k| wanted[k] || wanted_ids.contains(line.jumpers[k].id.as_str()))
                .collect();
            wanted_ids.extend(of.iter().flat_map(|&k| hosts(&line.jumpers[k])));
            of
        })
        .collect();
    order.reverse();
    let (turning, not_solved) = ohl_line::post::jumper_pivots(line);
    let hinged: BTreeSet<&str> = (turning.iter().map(|p| p.structure.as_str()))
        .chain(not_solved.iter().map(|(s, _, _)| s.as_str()))
        .collect();
    let beside =
        |&k: &usize| (line.jumpers[k].points()).any(|p| hinged.contains(p.structure.as_str()));
    let moved = ohl_line::post::deflection::sharing(line);
    let moved = |k: &usize| moved.iter().any(|on| on.contains(k));
    (!order.iter().flatten().any(|k| beside(k) || moved(k))).then_some(order)
}

/// The jumpers `on` of `line` solved in `case` on the sections' `shapes`, by
/// their numbers (None: not one of them, nor one they hang on): each as
/// [`ohl_line::jumper::solve_jumpers`] solves it among all of them, which is
/// what is done where they are solved together ([`one_by_one`]).
pub(crate) fn solve_these(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    shapes: &[SectionShape],
    on: &[usize],
) -> Vec<Option<Result<JumperShape, LineError>>> {
    let (path, threads) = (WindPath::default(), ohl_core::parallel::count());
    solve_these_on(line, library, case, shapes, on, path, threads)
}

/// [`solve_these`] along `path`, on at most `threads` threads.
pub(crate) fn solve_these_on(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    shapes: &[SectionShape],
    on: &[usize],
    path: WindPath,
    threads: usize,
) -> Vec<Option<Result<JumperShape, LineError>>> {
    let levels = line.jumper_order().ok();
    match levels.and_then(|l| one_by_one(line, &l, on)) {
        Some(order) => solve_in_order(line, library, case, shapes, path, &order, threads),
        None => (ohl_line::jumper::solve_jumpers_on(line, library, case, shapes, path).into_iter())
            .map(Some)
            .collect(),
    }
}

/// The jumpers `jumper` hangs on (by id).
fn hosts(jumper: &ohl_line::Jumper) -> impl Iterator<Item = &str> {
    jumper.taps().filter_map(|t| match t {
        Tap::Jumper { jumper, .. } => Some(jumper.as_str()),
        Tap::Span(_) => None,
    })
}

/// The jumpers of `order` ([`one_by_one`]) solved on `line`, by their numbers:
/// each as [`ohl_line::jumper::solve_jumpers_on`] solves it among all of them,
/// with the points of the jumpers it hangs on and what hangs on its own.
fn solve_in_order(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    shapes: &[SectionShape],
    path: WindPath,
    order: &[Vec<usize>],
    threads: usize,
) -> Vec<Option<Result<JumperShape, LineError>>> {
    use ohl_line::jumper::{TapContext, end_loads, solve_one_jumper_in};
    use ohl_line::solve::LoadAt;
    let mut out = vec![None; line.jumpers.len()];
    let solve = || {
        // (Only where a jumper hangs on another.)
        let hung = (line.jumpers.iter()).any(|j| hosts(j).next().is_some());
        let loads = hung.then(|| end_loads(line, case, |id| library.get(id)));
        let mut points = BTreeMap::new();
        for level in order {
            let solved = side_by_side(level, threads, |k| {
                let j = &line.jumpers[k];
                let on = |label: &String| {
                    let at = LoadAt::Jumper(j.id.clone(), label.clone());
                    Some((label.clone(), *loads.as_ref()?.get(&at)?))
                };
                let context = TapContext {
                    points: match hosts(j).next() {
                        Some(_) => points.clone(),
                        None => BTreeMap::new(),
                    },
                    loads: j.points.iter().filter_map(|p| on(&p.label)).collect(),
                    path,
                    ..TapContext::default()
                };
                solve_one_jumper_in(line, library, case, shapes, j, &context)
            });
            for (&k, solved) in level.iter().zip(solved) {
                if let (true, Ok(s)) = (hung, &solved) {
                    let id = &line.jumpers[k].id;
                    points.extend(
                        (s.point_positions.iter()).map(|(l, at)| ((id.clone(), l.clone()), *at)),
                    );
                }
                out[k] = Some(solved);
            }
        }
    };
    ohl_line::lookups::indexed(line, Some(library), || {
        ohl_line::lookups::shapes_indexed(shapes, solve);
    });
    out
}

/// `f` of each of `of`, in their order, on at most `threads` threads, each with the caller's lookups open.
pub(crate) fn side_by_side<R: Send>(
    of: &[usize],
    threads: usize,
    f: impl Fn(usize) -> R + Sync,
) -> Vec<R> {
    let threads = threads.min(of.len()).max(1);
    if threads == 1 {
        return of.iter().map(|&k| f(k)).collect();
    }
    let open = ohl_line::lookups::carried();
    let part = |t: usize| {
        let each = || {
            (of.iter().skip(t).step_by(threads))
                .map(|&k| f(k))
                .collect()
        };
        ohl_line::lookups::carry(open.clone(), || ohl_line::jumper::with_threads(1, each))
    };
    let mut parts: Vec<std::vec::IntoIter<R>> = std::thread::scope(|scope| {
        let part = &part;
        let running: Vec<_> = (0..threads).map(|t| scope.spawn(move || part(t))).collect();
        (running.into_iter())
            .map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .map(|of: Vec<R>| of.into_iter())
            .collect()
    });
    (0..of.len())
        .filter_map(|i| parts[i % threads].next())
        .collect()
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
    let threads = ohl_core::parallel::count();
    Drawn::of(line).solve(library, case, shapes, WindPath::default(), threads)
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
        .map(|(i, on)| (under_set(line, sets, i, &on), on))
        .collect()
}

/// `line` with set `i` of `sets` preferred ([`Line::preferring`]), the wires of
/// its jumpers `on` in the versions of that set, those of its sections and
/// other jumpers in the versions they are solved with: the length of a jumper
/// given by its sag is cut between the spans at its ends (2027-01-01; before,
/// between spans of the model's version of their wires).
///
/// Expected cost: none without routes' own wires; else the sets of the line
/// once more.
pub(crate) fn under_set<'l>(
    line: &'l Line,
    sets: &ParameterSets,
    i: usize,
    on: &[usize],
) -> Cow<'l, Line> {
    let mut under = match i {
        0 => Cow::Borrowed(line),
        i => Cow::Owned(line.preferring(sets, i)),
    };
    let libs = &line.route_libraries;
    if !libs.has_wires() {
        return under;
    }
    let sections = under.route_wires().sections;
    let mut set_of = drawn_under(line, sets);
    for &k in on {
        set_of[k] = i;
    }
    for (k, read) in sections.into_iter().enumerate() {
        if read != under.sections[k].cable {
            under.to_mut().sections[k].cable = read;
        }
    }
    for (k, set) in set_of.into_iter().enumerate() {
        let cable = &line.jumpers[k].cable;
        let read = libs.wire_in(sets.sets[set].0.library, cable);
        if read != cable {
            under.to_mut().jumpers[k].cable = read.to_owned();
        }
    }
    under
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
