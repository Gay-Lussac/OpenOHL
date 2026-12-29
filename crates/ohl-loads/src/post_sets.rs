// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The loads on the fixed post insulators of a line whose routes carry
//! parameters of their own** (`docs/theory/route-parameters.md`, 2026-12-29;
//! before, the string check took every jumper on a post under the line's): each
//! jumper's force and moment there under every set of its routes.

use std::collections::BTreeMap;

use ohl_line::jumper::{JumperShape, end_loads, solve_one_jumper};
use ohl_line::post::{PostLoad, jumper_end_force};
use ohl_line::solve::SectionShape;
use ohl_line::{Line, LineError};
use ohl_weather::WeatherCase;

use crate::jumper_sets::{of, under_set};

/// What a jumper puts on a post's top under one set: its forces there, N, and
/// its moments, N·m, in turn; else why it is not solved.
type OnTop = Result<Vec<([f64; 3], [f64; 3])>, LineError>;

/// The loads on every fixed post of `line` in weather case `case`, the sections
/// solved there as `shapes` ([`ohl_line::post::post_loads`]), each jumper at a
/// post under the parameters of its routes (`jumper_sets`). A post with jumpers
/// that may be under several sets is given **once for every combination** of
/// them: a check keeps the worst. Without parameters per route: that function
/// itself.
///
/// Expected cost: that function's, the jumpers at posts solved once for each
/// set they may be under, and a copy of the line for each of these sets.
/// (Combinations: two for a jumper between two routes; the few jumpers of a
/// post multiply.)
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
    // The posts with the wires' and their own loads alone, and the jumpers at
    // each: those ending there, then those passing through its clamp.
    let mut bare = line.clone();
    bare.jumpers.clear();
    let posts = ohl_line::post::post_loads(&bare, library, case, shapes);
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
    if at.is_empty() {
        return posts;
    }
    let own = of(line, &sets);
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
        let under = under_set(line, &sets, i, on);
        ohl_line::lookups::indexed(&under, Some(library), || {
            let estimate = std::cell::OnceCell::new();
            let estimate =
                || estimate.get_or_init(|| end_loads(&under, case, |id| library.get(id)));
            let solved: BTreeMap<usize, Result<JumperShape, LineError>> = (on.iter())
                .map(|&k| {
                    (
                        k,
                        solve_one_jumper(&under, library, case, shapes, &under.jumpers[k]),
                    )
                })
                .collect();
            for p in &posts {
                let post = (p.structure.as_str(), p.label.as_str());
                for &k in at.get(&post).into_iter().flatten() {
                    let Some(shape) = solved.get(&k) else {
                        continue;
                    };
                    let put = shape.clone().map(|s| on_post(&under, p, k, &s, &estimate));
                    on_top.insert((post.0, post.1, k, i), put);
                }
            }
        });
    }
    let mut out = Vec::with_capacity(posts.len());
    for p in &posts {
        let post = (p.structure.as_str(), p.label.as_str());
        let there = at.get(&post).map_or(&[][..], Vec::as_slice);
        // Every combination of the sets its jumpers may be under.
        let mut ways: Vec<Vec<usize>> = vec![Vec::new()];
        for &k in there {
            ways = (ways.iter())
                .flat_map(|w| own[k].iter().map(move |&i| [w.as_slice(), &[i]].concat()))
                .collect();
        }
        for way in ways {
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
/// on the clamp it passes through.
fn on_post<'a>(
    line: &Line,
    p: &PostLoad,
    k: usize,
    shape: &JumperShape,
    estimate: &impl Fn() -> &'a ohl_line::solve::JumperLoadMap,
) -> Vec<([f64; 3], [f64; 3])> {
    let jumper = &line.jumpers[k];
    let structure = line.structure(&p.structure);
    let Some((structure, post)) = structure.and_then(|s| Some((s, s.string(&p.label)?))) else {
        return Vec::new();
    };
    let ends = [&jumper.from, &jumper.to].into_iter().enumerate();
    let mut put: Vec<([f64; 3], [f64; 3])> = ends
        .filter(|(_, end)| {
            end.point().is_some_and(|e| {
                let wire = structure.wire_at_set(e.set);
                e.structure == structure.id && wire.is_some_and(|w| w.label == post.wire)
            })
        })
        .map(|(e, _)| {
            let force = match p.section {
                Some(_) => [0.0; 3],
                None => jumper_end_force(line, jumper, shape, e, estimate()),
            };
            (force, shape.end_moments[e])
        })
        .collect();
    put.extend(
        (shape.supports.iter())
            .filter(|s| s.structure == structure.id && s.wire == post.wire)
            .flat_map(|s| &s.strings)
            .filter_map(|x| Some((x.on_post?, [0.0; 3]))),
    );
    put
}
