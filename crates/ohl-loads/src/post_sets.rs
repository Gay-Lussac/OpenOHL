// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The loads on the fixed post insulators of a line whose routes carry
//! parameters of their own** (`docs/theory/route-parameters.md`, 2026-12-29;
//! before, the string check took every jumper on a post under the line's): each
//! jumper's force and moment there under every set of its routes.

use std::collections::{BTreeMap, BTreeSet};

use ohl_line::jumper::{EndLoads, EndRest, JumperShape};
use ohl_line::parameters::ParameterSets;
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
    let sets = (!line.jumpers.is_empty() && line.has_route_parameters())
        .then(|| line.parameter_sets())
        .filter(|s| !s.is_trivial());
    let Some(sets) = sets else {
        return ohl_line::post::post_loads(line, library, case, shapes);
    };
    let at = jumpers_at(line);
    if at.is_empty() {
        return ohl_line::post::post_loads(line, library, case, shapes);
    }
    let own = of(line, &sets);
    // (With posts that give way: of the line with rigid posts too, the same
    // combinations.)
    ohl_line::post::with_rigid(line, library, case, shapes, &|line, shapes| {
        in_every_way(line, library, case, shapes, &sets, &at, &own)
    })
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
                        Ok(shape) => Ok(on_post(&under, p, k, shape, shapes, &ends, &rests)),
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
    ends: &EndLoads,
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
                None => ends.on_end(k, shape, e),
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
