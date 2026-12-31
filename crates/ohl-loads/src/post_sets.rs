// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The loads on the fixed post insulators of a line whose routes carry
//! parameters of their own** (`docs/theory/route-parameters.md`, 2026-12-29;
//! before, the string check took every jumper on a post under the line's): each
//! jumper's force and moment there under every set of its routes.

use std::collections::{BTreeMap, BTreeSet};

use ohl_line::jumper::{EndLoads, EndRest, JumperShape};
use ohl_line::parameters::{ParameterSets, Parameters};
use ohl_line::post::PostLoad;
use ohl_line::solve::SectionShape;
use ohl_line::{JumperEnd, Line, LineError, Point, SectionPoint, Tap};
use ohl_weather::WeatherCase;

use crate::each_set::{MAX_STATES, combinations};
use crate::jumper_sets::{of, under_set};

/// What a jumper puts on a post's top under one set: its forces there, N, and
/// its moments, N·m, in turn; else why it is not solved.
type OnTop = Result<Vec<(Point, Point)>, LineError>;

/// The jumpers (their numbers) at each fixed post of `line`, by its structure
/// and label: those ending there, those passing through its clamp, then those
/// that hang on a span ending there or on another jumper that is there, whose
/// supports' rest is there too ([`EndLoads::rests`]).
fn jumpers_at(line: &Line) -> BTreeMap<(&str, &str), Vec<usize>> {
    let mut at: BTreeMap<(&str, &str), Vec<usize>> = BTreeMap::new();
    let mut add = |structure: &str, wire: &str, k: usize| {
        let Some(s) = line.structure(structure) else {
            return;
        };
        for post in s.strings.iter().filter(|x| x.post && !x.hinged) {
            if post.wire == wire {
                let there = at.entry((s.id.as_str(), post.label.as_str())).or_default();
                if !there.contains(&k) {
                    there.push(k);
                }
            }
        }
    };
    for (k, j) in line.jumpers.iter().enumerate() {
        for p in j.points() {
            let wire = line
                .structure(&p.structure)
                .and_then(|s| s.wire_at_set(p.set));
            if let Some(w) = wire {
                add(&p.structure, &w.label, k);
            }
        }
    }
    for (k, j) in line.jumpers.iter().enumerate() {
        for c in j.supports() {
            add(c.structure_id(j), &c.wire, k);
        }
    }
    // By section point.
    let mut add_at = |p: &SectionPoint, k: usize| {
        let wire = line.structure(&p.structure);
        if let Some(w) = wire.and_then(|s| s.wire_at_set(p.set)) {
            add(&p.structure, &w.label, k);
        }
    };
    for (k, j) in line.jumpers.iter().enumerate() {
        for end in [&j.from, &j.to] {
            let JumperEnd::Tap { tap: Tap::Span(r) } = end else {
                continue;
            };
            let section = line.sections.iter().find(|s| s.id == r.section);
            let Some((section, point)) =
                section.and_then(|s| Some((s, s.span_points.iter().find(|q| q.label == r.point)?)))
            else {
                continue;
            };
            let beside = section.points.iter().skip(point.span).take(2);
            beside.for_each(|p| add_at(p, k));
        }
        for c in j.supports() {
            let Some(s) = line.structure(c.structure_id(j)) else {
                continue;
            };
            for string in s.strings_to(&c.wire) {
                if let Some(p) = ohl_line::chained_top(line, s, string) {
                    add_at(&p, k);
                }
            }
        }
    }
    at
}

/// The jumpers `on` of `line` and those that hang on them, in order.
fn with_hanging(line: &Line, on: &[usize]) -> Vec<usize> {
    let mut all: BTreeSet<usize> = on.iter().copied().collect();
    loop {
        let ids: BTreeSet<&str> = all.iter().map(|&k| line.jumpers[k].id.as_str()).collect();
        let hangs = |j: &ohl_line::Jumper| {
            (j.taps()).any(|t| matches!(t, Tap::Jumper { jumper, .. } if ids.contains(&**jumper)))
        };
        let more: Vec<usize> = (line.jumpers.iter().enumerate())
            .filter(|(k, j)| !all.contains(k) && hangs(j))
            .map(|(k, _)| k)
            .collect();
        if more.is_empty() {
            return all.into_iter().collect();
        }
        all.extend(more);
    }
}

/// The combinations taken of the sets each of a post's jumpers may be under
/// (`own`, per jumper), a set per jumper each: all of them up to
/// [`MAX_STATES`]; of more, those with every jumper that may be under one set
/// under it first.
fn ways(own: &[&[usize]]) -> Vec<Vec<usize>> {
    let sizes: Vec<usize> = own.iter().map(|o| o.len()).collect();
    let all = combinations(&sizes)
        .map(|c| -> Vec<usize> { c.iter().zip(own).map(|(&i, o)| o[i]).collect() });
    if count(own) <= MAX_STATES {
        return all.collect();
    }
    let sets: BTreeSet<usize> = own.iter().copied().flatten().copied().collect();
    let one = sets.iter().map(|i| -> Vec<usize> {
        let under = |o: &&[usize]| if o.contains(i) { *i } else { o[0] };
        own.iter().map(under).collect()
    });
    let mut taken: Vec<Vec<usize>> = Vec::with_capacity(MAX_STATES);
    for way in one.chain(all) {
        if taken.len() == MAX_STATES {
            break;
        }
        if !taken.contains(&way) {
            taken.push(way);
        }
    }
    taken
}

/// How many combinations of them there are.
fn count(own: &[&[usize]]) -> usize {
    own.iter().fold(1, |n, o| n.saturating_mul(o.len()))
}

/// The fixed posts of `line` (structure, label) whose jumpers' sets make more
/// than the [`MAX_STATES`] combinations [`post_loads`] gives, and how many:
/// one left out can load the post more than those given.
///
/// Expected cost: none without parameters per route; else the line's sets once
/// and a pass over its jumpers.
pub fn more(line: &Line) -> Vec<(String, String, usize)> {
    if line.jumpers.is_empty() || !line.has_route_parameters() {
        return Vec::new();
    }
    let sets = line.parameter_sets();
    if sets.is_trivial() {
        return Vec::new();
    }
    let own = of(line, &sets);
    (jumpers_at(line).into_iter())
        .filter_map(|((structure, label), there)| {
            let of_each: Vec<&[usize]> = there.iter().map(|&k| own[k].as_slice()).collect();
            let n = count(&of_each);
            (n > MAX_STATES).then(|| (structure.to_owned(), label.to_owned(), n))
        })
        .collect()
}

/// The loads on every fixed post of `line` in weather case `case`, the sections
/// solved there as `shapes` ([`ohl_line::post::post_loads`]), each jumper at a
/// post under the parameters of its routes (`jumper_sets`). A post with jumpers
/// that may be under several sets is given **once for every combination** of
/// them, at most [`MAX_STATES`] ([`more`] names the posts with more): a check
/// keeps the worst. Without parameters per route: that function itself.
///
/// Expected cost: that function's, the jumpers at posts solved once for each
/// set they may be under, and a copy of the line for each of these sets.
/// (Combinations: two for a jumper between two routes; those of a post's
/// jumpers multiply.)
pub fn post_loads(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    shapes: &[SectionShape],
) -> Vec<PostLoad> {
    loads_of(line, library, case, shapes, None)
}

/// Fixed posts, each by its structure and its label.
type Posts = BTreeSet<(String, String)>;

/// [`post_loads`] of the posts `only` (none: of every one).
fn loads_of(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    shapes: &[SectionShape],
    only: Option<&Posts>,
) -> Vec<PostLoad> {
    let taken = |structure: &str, label: &str| {
        only.is_none_or(|on| on.contains(&(structure.to_owned(), label.to_owned())))
    };
    let of_the_line = || {
        let mut loads = ohl_line::post::post_loads(line, library, case, shapes);
        loads.retain(|p| taken(&p.structure, &p.label));
        loads
    };
    let sets = (!line.jumpers.is_empty() && line.has_route_parameters())
        .then(|| line.parameter_sets())
        .filter(|s| !s.is_trivial());
    let Some(sets) = sets else {
        return of_the_line();
    };
    let mut at = jumpers_at(line);
    at.retain(|(structure, label), _| taken(structure, label));
    if at.is_empty() {
        return of_the_line();
    }
    let own = of(line, &sets);
    // (With posts that give way: of the line with rigid posts too, the same
    // combinations.)
    ohl_line::post::with_rigid(line, library, case, shapes, &|line, shapes| {
        let mut loads = in_every_way(line, library, case, shapes, &sets, &at, &own);
        loads.retain(|p| taken(&p.structure, &p.label));
        loads
    })
}

/// The fixed posts of a line that load otherwise once some of its sections are
/// solved under another set of their own routes (2026-12-31): those one of
/// these sections is held at, and those with a jumper that hangs from one of
/// them. The jumpers at them are still under every combination of their sets:
/// what [`post_loads`] of the line as drawn does not have, as it has these
/// sections under the set they are drawn with.
#[derive(Debug, Clone)]
pub struct PostsUnder {
    /// The line with the set preferred ([`Line::preferring`]): these sections
    /// under it, every other one under its own governing set.
    line: Line,
    posts: Posts,
}

impl PostsUnder {
    /// Of `line`, its sections `sections` (ids) under the set `parameters`,
    /// one of their own routes'.
    ///
    /// Expected cost: the line's sets, a copy of it and a pass over its
    /// jumpers and those sections.
    pub fn of(line: &Line, parameters: &Parameters, sections: &BTreeSet<String>) -> Self {
        let sets = line.parameter_sets();
        let i = sets.sets.iter().position(|(p, _)| p == parameters);
        let line = i.map_or_else(|| line.clone(), |i| line.preferring(&sets, i));
        let posts = reached(&line, sections);
        Self { line, posts }
    }

    /// The line, each section under one set.
    pub fn line(&self) -> &Line {
        &self.line
    }

    /// The loads on these posts in `case` ([`post_loads`]): `shapes` its
    /// sections solved there, those of [`PostsUnder::of`] under its set, the
    /// others as drawn.
    ///
    /// Expected cost: none without such a post; else [`post_loads`]' for the
    /// jumpers at them.
    pub fn loads(
        &self,
        library: &ohl_cables::Library,
        case: &WeatherCase,
        shapes: &[SectionShape],
    ) -> Vec<PostLoad> {
        if self.posts.is_empty() {
            return Vec::new();
        }
        loads_of(&self.line, library, case, shapes, Some(&self.posts))
    }

    /// Whether there is one.
    pub fn any(&self) -> bool {
        !self.posts.is_empty()
    }
}

/// The fixed posts of `line` whose loads the solution of the sections
/// `sections` is in ([`PostsUnder`]).
fn reached(line: &Line, sections: &BTreeSet<String>) -> Posts {
    let mut out = Posts::new();
    let held = |s: &&ohl_line::Section| sections.contains(&s.id);
    let mut points: BTreeSet<(&str, u32)> = BTreeSet::new();
    for p in line.sections.iter().filter(held).flat_map(|s| &s.points) {
        points.insert((&p.structure, p.set));
        let Some(s) = line.structure(&p.structure) else {
            continue;
        };
        let wire = s.wire_at_set(p.set).map(|w| w.label.as_str());
        let posts = (s.strings.iter())
            .filter(|x| x.post && !x.hinged && Some(x.wire.as_str()) == wire)
            .map(|x| (s.id.clone(), x.label.clone()));
        out.extend(posts);
    }
    if line.jumpers.is_empty() {
        return out;
    }
    let from = |end: &JumperEnd| match end {
        JumperEnd::Wire(p) => points.contains(&(p.structure.as_str(), p.set)),
        JumperEnd::Tap { tap } => {
            (line.tap_section(tap, 0)).is_some_and(|s| sections.contains(&s.id))
        }
    };
    let mut moved: Vec<bool> = (line.jumpers.iter())
        .map(|j| from(&j.from) || from(&j.to))
        .collect();
    // Those that hang on each other, or share a post that gives way, move
    // with them.
    let number: BTreeMap<&str, usize> = (line.jumpers.iter().enumerate())
        .map(|(k, j)| (j.id.as_str(), k))
        .collect();
    let mut together: Vec<BTreeSet<usize>> = ohl_line::post::deflection::sharing(line);
    for (k, j) in line.jumpers.iter().enumerate() {
        for tap in j.taps() {
            if let Tap::Jumper { jumper, .. } = tap
                && let Some(&host) = number.get(jumper.as_str())
            {
                together.push([k, host].into());
            }
        }
    }
    loop {
        let before = moved.iter().filter(|m| **m).count();
        for group in &together {
            if group.iter().any(|&k| moved[k]) {
                group.iter().for_each(|&k| moved[k] = true);
            }
        }
        if moved.iter().filter(|m| **m).count() == before {
            break;
        }
    }
    let with_one = jumpers_at(line).into_iter();
    out.extend(
        with_one
            .filter(|(_, there)| there.iter().any(|&k| moved[k]))
            .map(|((structure, label), _)| (structure.to_owned(), label.to_owned())),
    );
    out
}

/// [`post_loads`] with the posts as `line` has them: `at` the jumpers at each
/// post ([`jumpers_at`]), `own` the sets each jumper may be under.
fn in_every_way(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    shapes: &[SectionShape],
    sets: &ParameterSets,
    at: &BTreeMap<(&str, &str), Vec<usize>>,
    own: &[Vec<usize>],
) -> Vec<PostLoad> {
    // The posts with the wires' and their own loads alone.
    let mut bare = line.clone();
    bare.jumpers.clear();
    let posts = ohl_line::post::post_loads_as_solved(&bare, library, case, shapes);
    let mut by_set: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for &k in at.values().flatten() {
        for &i in &own[k] {
            let on = by_set.entry(i).or_default();
            if !on.contains(&k) {
                on.push(k);
            }
        }
    }
    // Every jumper at a post solved under each of its sets.
    let mut on_top: BTreeMap<(&str, &str, usize, usize), OnTop> = BTreeMap::new();
    for (&i, on) in &by_set {
        let under = under_set(line, sets, i, on);
        ohl_line::lookups::indexed(&under, Some(library), || {
            let ends = EndLoads::of(&under, library, case, shapes);
            let of = with_hanging(&under, on);
            let rests = ends.rests_of(&|k| of.binary_search(&k).is_ok());
            for p in &posts {
                let post = (p.structure.as_str(), p.label.as_str());
                for &k in at
                    .get(&post)
                    .into_iter()
                    .flatten()
                    .filter(|k| on.contains(k))
                {
                    let put = match &*ends.shape(k) {
                        Ok(shape) => Ok(on_post(&under, p, k, shape, shapes, &rests)),
                        Err(e) => Err(e.clone()),
                    };
                    on_top.insert((post.0, post.1, k, i), put);
                }
            }
        });
    }
    let mut out = Vec::with_capacity(posts.len());
    for p in &posts {
        let post = (p.structure.as_str(), p.label.as_str());
        let there = at.get(&post).map_or(&[][..], Vec::as_slice);
        let of_each: Vec<&[usize]> = there.iter().map(|&k| own[k].as_slice()).collect();
        for way in ways(&of_each) {
            let mut load = p.clone();
            for (&k, i) in there.iter().zip(way) {
                match on_top.get(&(post.0, post.1, k, i)) {
                    Some(Ok(put)) => {
                        for (force, moment) in put {
                            for c in 0..3 {
                                load.clamp_moment[c] += moment[c];
                                load.top_force[c] += force[c];
                            }
                        }
                    }
                    Some(Err(e)) => {
                        let why = format!("jumper {}: {e}", line.jumpers[k].id);
                        load.missing.push(why);
                    }
                    None => {}
                }
            }
            out.push(load);
        }
    }
    out
}

/// What jumper `k` of `line`, solved as `shape`, puts on the top of post `p`
/// ([`ohl_line::post::post_loads`]): its moment on the clamp it ends in, and
/// its force where no section ends there (one that does carries it); its force
/// on the clamp it passes through; what neither the sections nor its supports
/// have there (`rests`, of all jumpers).
fn on_post(
    line: &Line,
    p: &PostLoad,
    k: usize,
    shape: &JumperShape,
    shapes: &[SectionShape],
    rests: &[EndRest],
) -> Vec<(Point, Point)> {
    let jumper = &line.jumpers[k];
    let structure = line.structure(&p.structure);
    let Some((structure, post)) = structure.and_then(|s| Some((s, s.string(&p.label)?))) else {
        return Vec::new();
    };
    let at_top = |e: &SectionPoint| {
        let wire = structure.wire_at_set(e.set);
        e.structure == structure.id && wire.is_some_and(|w| w.label == post.wire)
    };
    // On a top that gave way (to `now`) all of it acts there.
    let moved = |now: Point, force: Point| {
        ohl_line::post::deflection::shifted(line, structure, &post.wire, now, force)
            .unwrap_or([0.0; 3])
    };
    let clamp = p.section.as_ref().and_then(|(section, i)| {
        let shape = shapes.iter().find(|s| s.section == *section)?;
        shape.clamps.get(*i).copied()
    });
    let end_at = |at: &SectionPoint| {
        if jumper.from.point() == Some(at) {
            shape.points.first().copied()
        } else {
            shape.points.last().copied()
        }
    };
    let of = [&jumper.from, &jumper.to].into_iter().enumerate();
    let mut put: Vec<(Point, Point)> = of
        .filter(|(_, end)| end.point().is_some_and(at_top))
        .map(|(e, _)| {
            let force = match p.section {
                Some(_) => [0.0; 3],
                None => shape.end_forces[e],
            };
            let now = shape.points[if e == 0 { 0 } else { shape.points.len() - 1 }];
            let (own, way) = (shape.end_moments[e], moved(now, force));
            (force, [0, 1, 2].map(|c| own[c] + way[c]))
        })
        .collect();
    put.extend(
        (shape.supports.iter())
            .filter(|s| s.structure == structure.id && s.wire == post.wire)
            .flat_map(|s| s.strings.iter().map(move |x| (s.clamp, x)))
            .filter_map(|(now, x)| {
                let force = x.on_post?;
                // (That of a clamp held in one direction too.)
                let (own, way) = (x.on_post_moment, moved(now, force));
                Some((force, [0, 1, 2].map(|c| own[c] + way[c])))
            }),
    );
    put.extend(
        (rests.iter())
            .filter(|r| r.jumper == k && at_top(&r.at))
            .map(|r| {
                let now = clamp.or_else(|| end_at(&r.at)).unwrap_or(p.top);
                (r.force, moved(now, r.force))
            }),
    );
    put
}
