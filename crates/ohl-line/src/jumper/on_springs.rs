// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Jumpers on **posts that give way** ([`mod@crate::post::deflection`],
//! 2026-12-28, in active development) where no section holds the post's top:
//! the tops and the jumpers ending there or passing through their clamps in
//! one balance. Unknown: how far each top moves, u; the jumpers solved with
//! their ends and clamps there pull on it with F(u); in balance u is what
//! the post's spring gives under F(u).
//!
//! A jumper is far softer than a post, so u ← the spring under F(u) settles
//! in a few passes; where it does not (a taut jumper), Newton's method on
//! the tops' places with its derivatives from small moves. Not settled: the
//! jumpers are not solved, by name — never a jumper on a top out of balance.

use std::collections::{BTreeMap, BTreeSet};

use nalgebra::{DMatrix, DVector};

use super::{JumperShape, MovedTop};
use crate::post::deflection::Spring;
use crate::{Line, LineError, Point, SectionPoint};

/// Where jumpers' points are, by (jumper, label).
type Points = BTreeMap<(String, String), Point>;

/// A post's top held by its spring, with the jumpers on it.
pub(super) struct Top {
    structure: String,
    post: String,
    /// Its wire point, the point's set and where it is given.
    wire: String,
    set: Option<u32>,
    given: Point,
    spring: Spring,
    /// The jumpers there (indices), each once.
    pub(super) jumpers: BTreeSet<usize>,
}

/// The posts of `line` that give way with jumpers on them and no section,
/// in groups that share jumpers.
pub(super) fn groups(line: &Line) -> Vec<Vec<Top>> {
    let mut out: Vec<Vec<Top>> = Vec::new();
    for structure in &line.structures {
        for post in structure.strings.iter().filter(|x| x.deflection.is_some()) {
            let Some(Ok(spring)) = crate::post::deflection::of_post(line, structure, post) else {
                continue;
            };
            let Some(wire) = structure.wire(&post.wire) else {
                continue;
            };
            let there = |p: &SectionPoint| Some(p.set) == wire.set && p.structure == structure.id;
            if line.sections.iter().any(|s| s.points.iter().any(there)) {
                continue;
            }
            let through = |j: &crate::Jumper| {
                let clamps = j.supports();
                clamps
                    .iter()
                    .any(|c| c.wire == wire.label && c.structure_id(j) == structure.id)
            };
            let jumpers: BTreeSet<usize> = line
                .jumpers
                .iter()
                .enumerate()
                .filter(|(_, j)| j.points().any(there) || through(j))
                .map(|(k, _)| k)
                .collect();
            if jumpers.is_empty() {
                continue;
            }
            let top = Top {
                structure: structure.id.clone(),
                post: post.label.clone(),
                wire: wire.label.clone(),
                set: wire.set,
                given: wire.position,
                spring,
                jumpers,
            };
            let mut group: Vec<Top> = Vec::new();
            // Every group sharing a jumper with it joins it.
            let mut k = 0;
            while k < out.len() {
                let shares = (out[k].iter()).any(|t| !t.jumpers.is_disjoint(&top.jumpers));
                if shares {
                    group.extend(out.remove(k));
                } else {
                    k += 1;
                }
            }
            group.push(top);
            out.push(group);
        }
    }
    out
}

/// Solves a jumper with the tops where they are.
type One<'a> = dyn Fn(&crate::Jumper, &[MovedTop]) -> Result<JumperShape, LineError> + 'a;

/// Whether a post that gives a deflection holds an end or a clamp of
/// `jumper` (one held rigid all the same included): what a line without
/// such posts pays.
fn touches(line: &Line, jumper: &crate::Jumper) -> bool {
    let gives = |structure: &str, wire: &dyn Fn(&crate::Structure) -> Option<String>| {
        line.structure(structure).is_some_and(|s| {
            s.strings.iter().any(|x| x.deflection.is_some())
                && wire(s)
                    .and_then(|w| s.post_at(&w).map(|x| x.deflection.is_some()))
                    .unwrap_or(false)
        })
    };
    jumper
        .points()
        .any(|p| gives(&p.structure, &|s| Some(s.wire_at_set(p.set)?.label.clone())))
        || (jumper.supports().iter())
            .any(|c| gives(c.structure_id(jumper), &|_| Some(c.wire.clone())))
}

/// `jumper` solved with the posts that give way on it and the other jumpers
/// there, `one` solving a jumper with their tops where they are. None: no
/// post gives way there, or it is no jumper of `line`.
pub(super) fn alone(
    line: &Line,
    jumper: &crate::Jumper,
    one: &One,
) -> Option<Result<JumperShape, LineError>> {
    if !touches(line, jumper) {
        return None;
    }
    let k = line.jumpers.iter().position(|j| j.id == jumper.id)?;
    let tops = groups(line)
        .into_iter()
        .find(|g| g.iter().any(|t| t.jumpers.contains(&k)))?;
    let on: BTreeSet<usize> = tops.iter().flat_map(|t| t.jumpers.clone()).collect();
    let on: Vec<usize> = on.into_iter().collect();
    let mut out = vec![None; line.jumpers.len()];
    for &k in &on {
        out[k] = Some(one(&line.jumpers[k], &[]));
    }
    let solve = |k: usize, _: &Points, moved: &[MovedTop]| one(&line.jumpers[k], moved);
    couple(line, &tops, &on, &mut Points::new(), &mut out, solve);
    out[k].take()
}

/// Where the tops of the posts that give way are in `shape`, `jumper` as
/// solved.
pub(super) fn tops_in(line: &Line, jumper: &crate::Jumper, shape: &JumperShape) -> Vec<MovedTop> {
    if !touches(line, jumper) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut add = |structure: &str, wire: &str, at: Option<&Point>| {
        let gives = |s: &crate::Structure| crate::post::deflection::at(line, s, wire).is_some();
        if let Some(at) = at
            && line.structure(structure).is_some_and(gives)
        {
            out.push(MovedTop {
                structure: structure.to_owned(),
                wire: wire.to_owned(),
                at: *at,
            });
        }
    };
    let ends = [shape.points.first(), shape.points.last()];
    for (end, at) in [&jumper.from, &jumper.to].into_iter().zip(ends) {
        if let Some(p) = end.point()
            && let Some(w) = line
                .structure(&p.structure)
                .and_then(|s| s.wire_at_set(p.set))
        {
            add(&p.structure, &w.label, at);
        }
    }
    for s in &shape.supports {
        add(&s.structure, &s.wire, Some(&s.clamp));
    }
    out
}

impl Top {
    /// The post in words.
    pub(super) fn name(&self) -> String {
        format!("post {} at {}", self.post, self.structure)
    }

    /// Where it is, moved by `u`.
    fn moved(&self, u: &[f64]) -> MovedTop {
        MovedTop {
            structure: self.structure.clone(),
            wire: self.wire.clone(),
            at: [0, 1, 2].map(|c| self.given[c] + u[c]),
        }
    }

    /// The force of its jumpers on it, N (the whole bundles').
    fn force(&self, line: &Line, shapes: &BTreeMap<usize, JumperShape>) -> Point {
        let mut sum = [0.0; 3];
        let mut add = |f: Point| {
            for (sum, f) in sum.iter_mut().zip(f) {
                *sum += f;
            }
        };
        for &k in &self.jumpers {
            let (jumper, shape) = (&line.jumpers[k], &shapes[&k]);
            for (end, f) in [&jumper.from, &jumper.to].into_iter().zip(shape.end_forces) {
                if end
                    .point()
                    .is_some_and(|p| Some(p.set) == self.set && p.structure == self.structure)
                {
                    add(f);
                }
            }
            for s in &shape.supports {
                if s.structure == self.structure && s.wire == self.wire {
                    s.strings
                        .iter()
                        .filter_map(|x| x.on_post)
                        .for_each(&mut add);
                }
            }
        }
        sum
    }
}

/// Settled: no top is further than this from where its jumpers' force on it
/// puts it, m.
const SETTLED: f64 = 1e-6;
/// Passes of the plain iteration.
const PASSES: usize = 12;
/// Steps of Newton's method after it, and halvings of each.
const STEPS: usize = 25;
const HALVINGS: usize = 8;
/// The move the derivatives are taken from, m.
const DERIVATIVE_MOVE: f64 = 1e-4;
/// The most a top moves in one step of Newton's method, m.
const LARGEST_STEP: f64 = 0.1;

/// Settles the posts `tops` with their jumpers ([`settle`]) in `out`, where
/// those are solved with the tops as given; the jumpers solved before
/// (`done`, in the order solved) that hang on them solved again with them,
/// their points in `points` too. `solve`: a jumper, with the points of others
/// it hangs on and the tops where they are. A jumper there not solved, or no
/// balance: none of them solved, said.
pub(super) fn couple(
    line: &Line,
    tops: &[Top],
    done: &[usize],
    points: &mut Points,
    out: &mut [Option<Result<JumperShape, LineError>>],
    solve: impl Fn(usize, &Points, &[MovedTop]) -> Result<JumperShape, LineError>,
) {
    let mut taking: BTreeSet<usize> = tops.iter().flat_map(|t| t.jumpers.clone()).collect();
    let on: Vec<usize> = taking.iter().copied().collect();
    let mut order: Vec<usize> = Vec::new();
    for &k in done {
        let hangs = line.jumpers[k].taps().any(|t| match t {
            crate::Tap::Jumper { jumper, .. } => {
                order.iter().any(|&o| line.jumpers[o].id == *jumper)
            }
            crate::Tap::Span(_) => false,
        });
        if hangs || taking.contains(&k) {
            taking.insert(k);
            order.push(k);
        }
    }
    let mut first = BTreeMap::new();
    let mut why = None;
    for &k in &order {
        match &out[k] {
            Some(Ok(s)) => {
                first.insert(k, s.clone());
            }
            _ if on.contains(&k) => {
                why = Some(format!("jumper {} is not solved", line.jumpers[k].id));
            }
            // (One hanging on them, on its own: said there.)
            _ => {}
        }
    }
    order.retain(|k| first.contains_key(k));
    let add = |points: &mut Points, k: usize, s: &JumperShape| {
        for (label, q) in &s.point_positions {
            points.insert((line.jumpers[k].id.clone(), label.clone()), *q);
        }
    };
    let settled = match why {
        Some(why) => Err(why),
        None => {
            let before = points.clone();
            settle(line, tops, first, |moved| {
                let mut points = before.clone();
                let mut shapes = BTreeMap::new();
                for &k in &order {
                    let s = solve(k, &points, moved).map_err(|e| e.to_string())?;
                    add(&mut points, k, &s);
                    shapes.insert(k, s);
                }
                Ok(shapes)
            })
        }
    };
    match settled {
        Ok(shapes) => {
            for (k, s) in shapes {
                add(points, k, &s);
                out[k] = Some(Ok(s));
            }
        }
        Err(why) => {
            let posts: Vec<String> = tops.iter().map(Top::name).collect();
            for k in order {
                out[k] = Some(Err(LineError::Invalid(format!(
                    "jumper {}: {} giving way under its jumpers: {why}; its loads and its place \
                     are not computed",
                    line.jumpers[k].id,
                    posts.join(", ")
                ))));
            }
        }
    }
}

/// Every jumper of `tops` (and `with`, solved along: those hanging on them)
/// with the tops where they are in balance. `first`: them solved with the
/// tops as given; `solve`: all of them, in order, with the tops moved.
///
/// Expected cost: two to four solves of the jumpers there; taut ones a few
/// tens. Exit clauses: [`PASSES`], [`STEPS`], [`HALVINGS`].
pub(super) fn settle(
    line: &Line,
    tops: &[Top],
    first: BTreeMap<usize, JumperShape>,
    solve: impl Fn(&[MovedTop]) -> Result<BTreeMap<usize, JumperShape>, String>,
) -> Result<BTreeMap<usize, JumperShape>, String> {
    let n = 3 * tops.len();
    // How far each top is from where the force on it puts it.
    let off = |u: &DVector<f64>, shapes: &BTreeMap<usize, JumperShape>| {
        let mut r = DVector::zeros(n);
        for (k, top) in tops.iter().enumerate() {
            let to = top.spring.moved(top.force(line, shapes));
            for c in 0..3 {
                r[3 * k + c] = to[c] - u[3 * k + c];
            }
        }
        r
    };
    let at = |u: &DVector<f64>| -> Result<(BTreeMap<usize, JumperShape>, DVector<f64>), String> {
        let moved: Vec<MovedTop> = tops
            .iter()
            .enumerate()
            .map(|(k, t)| t.moved(&u.as_slice()[3 * k..3 * k + 3]))
            .collect();
        let shapes = solve(&moved)?;
        let r = off(u, &shapes);
        Ok((shapes, r))
    };
    let mut u = DVector::zeros(n);
    let mut r = off(&u, &first);
    let mut shapes = first;
    for _ in 0..PASSES {
        if r.amax() < SETTLED {
            return Ok(shapes);
        }
        let next = &u + &r;
        match at(&next) {
            Ok((s, rn)) if rn.amax() <= 0.5 * r.amax() => (u, shapes, r) = (next, s, rn),
            _ => break,
        }
    }
    for _ in 0..STEPS {
        if r.amax() < SETTLED {
            return Ok(shapes);
        }
        let mut jacobian = DMatrix::zeros(n, n);
        for c in 0..n {
            let mut v = u.clone();
            v[c] += DERIVATIVE_MOVE;
            let (_, rc) = at(&v)?;
            jacobian.set_column(c, &((rc - &r) / DERIVATIVE_MOVE));
        }
        let mut step = jacobian
            .lu()
            .solve(&-&r)
            .ok_or("no direction found to move them in")?;
        let largest = step.amax();
        if largest > LARGEST_STEP {
            step *= LARGEST_STEP / largest;
        }
        let mut better = None;
        for _ in 0..HALVINGS {
            if let Ok((s, rn)) = at(&(&u + &step))
                && rn.amax() < r.amax()
            {
                better = Some((&u + &step, s, rn));
                break;
            }
            step *= 0.5;
        }
        match better {
            Some(b) => (u, shapes, r) = b,
            None => break,
        }
    }
    if r.amax() < SETTLED {
        return Ok(shapes);
    }
    Err(format!(
        "the post's top and its jumpers did not come into balance: still {:.3} mm apart",
        r.amax() * 1000.0
    ))
}
