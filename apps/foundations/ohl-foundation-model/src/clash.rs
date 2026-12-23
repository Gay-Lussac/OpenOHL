// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Steel in the same place inside a foundation, and the concrete that is over
//! it, by geometry ([`Inside::clashes`], [`Inside::covers`]).
//!
//! - **Bars** are tested against each other and against the stub, its cleats
//!   and their bolts, the plates and the anchor bolts; the cleats of a stub
//!   against each other, a shear key against the anchor bolts. What is made to
//!   lie on each other (a cleat on the stub, a plate at a bolt's end) is not.
//! - Two run into each other where they do by more than [`TOUCHING`]: bars
//!   tied to each other touch.
//! - A bar is a round rod along the line of its middle, sharp at its bends,
//!   its free ends rounded within its length;
//!   its distance to a flat piece is found along each straight part of it (the
//!   distance to a convex body has one least value along a line).
//! - **The cover** is the least distance from the steel's surface to a face of
//!   the concrete, looked for every [`STEP`] along it. Where a chimney stands
//!   on its pad nothing is a face.

use ohl_core::geometry::cross;
use ohl_core::geometry::vec3::{add, dot, norm, scale, sub};

use crate::bodies::{Body, Part};
use crate::inside::{Bar, Inside, Piece, Solid, What, plan_of};

/// How far two may run into each other and still only touch, m.
pub const TOUCHING: f64 = 0.001;

/// How far apart the cover is looked for along a bar, m.
pub const STEP: f64 = 0.05;

/// Two pieces of steel in the same place.
#[derive(Debug, Clone, PartialEq)]
pub struct Clash {
    /// The foot they are under (none: of a slab or a beam).
    pub foot: Option<usize>,
    /// What they are, with their numbers.
    pub parts: [(What, usize); 2],
    /// How far they run into each other, m.
    pub by: f64,
    /// Where.
    pub at: [f64; 3],
}

/// Clashes alike.
#[derive(Debug, Clone, PartialEq)]
pub struct Clashes {
    /// What runs into what.
    pub what: [What; 2],
    /// How many.
    pub number: usize,
    /// The deepest one.
    pub worst: Clash,
}

/// The least concrete over steel alike.
#[derive(Debug, Clone, PartialEq)]
pub struct Cover {
    /// The steel.
    pub what: What,
    /// The least, m; below 0: it stands out of the concrete.
    pub least: f64,
    /// The foot and the number of the one that has it.
    pub of: (Option<usize>, usize),
    /// Where.
    pub at: [f64; 3],
}

/// A convex piece: a polygon in its plane, moved square to it.
struct Convex {
    origin: [f64; 3],
    u: [f64; 3],
    v: [f64; 3],
    w: [f64; 3],
    /// Counter-clockwise in (u, v).
    ring: Vec<[f64; 2]>,
    high: f64,
}

impl Convex {
    fn of(ring: &[[f64; 3]], through: [f64; 3]) -> Option<Self> {
        let high = norm(through);
        let origin = *ring.first()?;
        let first = sub(*ring.get(1)?, origin);
        if high < 1e-9 || norm(first) < 1e-9 {
            return None;
        }
        let w = scale(through, 1.0 / high);
        let u = scale(first, 1.0 / norm(first));
        let v = cross(w, u);
        let mut flat: Vec<[f64; 2]> = (ring.iter())
            .map(|p| [dot(sub(*p, origin), u), dot(sub(*p, origin), v)])
            .collect();
        let twice: f64 = edges(&flat).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum();
        if twice < 0.0 {
            flat.reverse();
        }
        Some(Self {
            origin,
            u,
            v,
            w,
            ring: flat,
            high,
        })
    }

    /// The distance of `p` from it, below 0 inside.
    fn distance(&self, p: [f64; 3]) -> f64 {
        let q = sub(p, self.origin);
        let (x, h) = ([dot(q, self.u), dot(q, self.v)], dot(q, self.w));
        let mut inside = f64::NEG_INFINITY;
        let mut near = f64::INFINITY;
        for (a, b) in edges(&self.ring) {
            let e = [b[0] - a[0], b[1] - a[1]];
            let d = [x[0] - a[0], x[1] - a[1]];
            let long = e[0].hypot(e[1]).max(1e-12);
            // Outwards of a counter-clockwise edge: to its right.
            inside = inside.max((d[0] * e[1] - d[1] * e[0]) / long);
            let t = ((d[0] * e[0] + d[1] * e[1]) / (long * long)).clamp(0.0, 1.0);
            near = near.min((d[0] - t * e[0]).hypot(d[1] - t * e[1]));
        }
        let flat = if inside <= 0.0 { inside } else { near };
        let ends = (-h).max(h - self.high);
        if flat <= 0.0 && ends <= 0.0 {
            flat.max(ends)
        } else {
            flat.max(0.0).hypot(ends.max(0.0))
        }
    }

    fn corners(&self) -> Vec<[f64; 3]> {
        let at = |p: &[f64; 2], h: f64| {
            let flat = add(scale(self.u, p[0]), scale(self.v, p[1]));
            add(self.origin, add(flat, scale(self.w, h)))
        };
        (self.ring.iter())
            .flat_map(|p| [at(p, 0.0), at(p, self.high)])
            .collect()
    }

    /// How far it and `other` run into each other, below 0: not at all (by
    /// the axes that part two boxes).
    fn into(&self, other: &Self) -> f64 {
        let (a, b) = (self.corners(), other.corners());
        let axes = |c: &Self| {
            let mut all: Vec<[f64; 3]> = (edges(&c.ring))
                .map(|(p, q)| {
                    let n = [q[1] - p[1], p[0] - q[0]];
                    let l = n[0].hypot(n[1]).max(1e-12);
                    add(scale(c.u, n[0] / l), scale(c.v, n[1] / l))
                })
                .collect();
            all.push(c.w);
            all
        };
        let (of_a, of_b) = (axes(self), axes(other));
        let mut all = of_a.clone();
        all.extend(&of_b);
        for p in &of_a {
            for q in &of_b {
                let n = cross(*p, *q);
                if norm(n) > 1e-6 {
                    all.push(scale(n, 1.0 / norm(n)));
                }
            }
        }
        let span = |c: &[[f64; 3]], n: [f64; 3]| {
            c.iter()
                .map(|p| dot(*p, n))
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| {
                    (l.min(v), h.max(v))
                })
        };
        (all.into_iter())
            .map(|n| {
                let ((l1, h1), (l2, h2)) = (span(&a, n), span(&b, n));
                h1.min(h2) - l1.max(l2)
            })
            .fold(f64::INFINITY, f64::min)
    }
}

fn edges(ring: &[[f64; 2]]) -> impl Iterator<Item = ([f64; 2], [f64; 2])> {
    (0..ring.len()).map(|k| (ring[k], ring[(k + 1) % ring.len()]))
}

/// The nearest points of two straight parts: how far apart, and where between
/// them.
fn between(a: [[f64; 3]; 2], b: [[f64; 3]; 2]) -> (f64, [f64; 3]) {
    let (d1, d2, r) = (sub(a[1], a[0]), sub(b[1], b[0]), sub(a[0], b[0]));
    let (aa, ee, f) = (dot(d1, d1), dot(d2, d2), dot(d2, r));
    let (c, bb) = (dot(d1, r), dot(d1, d2));
    let part = |v: f64| v.clamp(0.0, 1.0);
    let (s, t) = if aa <= 1e-18 && ee <= 1e-18 {
        (0.0, 0.0)
    } else if aa <= 1e-18 {
        (0.0, part(f / ee))
    } else if ee <= 1e-18 {
        (part(-c / aa), 0.0)
    } else {
        let below = aa * ee - bb * bb;
        let s = if below > 1e-12 * aa * ee {
            part((bb * f - c * ee) / below)
        } else {
            0.0
        };
        let t = (bb * s + f) / ee;
        if t < 0.0 {
            (part(-c / aa), 0.0)
        } else if t > 1.0 {
            (part((bb - c) / aa), 1.0)
        } else {
            (s, t)
        }
    };
    let (p, q) = (add(a[0], scale(d1, s)), add(b[0], scale(d2, t)));
    (norm(sub(p, q)), scale(add(p, q), 0.5))
}

/// `line`, open or closed, its open ends drawn back by `r`: what is within `r`
/// of it ends where the bar's flat ends do.
fn flat_ends(line: &[[f64; 3]], r: f64) -> Vec<[f64; 3]> {
    let mut out = line.to_vec();
    let n = out.len();
    if n < 2 || norm(sub(out[0], out[n - 1])) < 1e-9 {
        return out;
    }
    let back = |end: [f64; 3], next: [f64; 3]| {
        let d = sub(next, end);
        let long = norm(d).max(1e-12);
        add(end, scale(d, (r / long).min(0.499)))
    };
    let (first, last) = (back(line[0], line[1]), back(line[n - 1], line[n - 2]));
    (out[0], out[n - 1]) = (first, last);
    out
}

/// A round plate from `at` on as a body of flat faces round it.
fn disc(at: [f64; 3], through: [f64; 3], diameter: f64) -> Option<Convex> {
    const SIDES: usize = 32;
    let w = scale(through, 1.0 / norm(through).max(1e-12));
    let off = if w[2].abs() > 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let u = cross(w, off);
    let u = scale(u, 1.0 / norm(u).max(1e-12));
    let v = cross(w, u);
    let r = diameter / 2.0 / (std::f64::consts::PI / SIDES as f64).cos();
    let ring: Vec<[f64; 3]> = (0..SIDES)
        .map(|k| {
            let (sin, cos) = (std::f64::consts::TAU * k as f64 / SIDES as f64).sin_cos();
            add(at, add(scale(u, r * cos), scale(v, r * sin)))
        })
        .collect();
    Convex::of(&ring, through)
}

/// A body along straight parts, or a flat one, with the box round it.
enum Form {
    Rod(Vec<[f64; 3]>, f64),
    Flat(Vec<Convex>),
}

struct Placed {
    foot: Option<usize>,
    what: What,
    nr: usize,
    form: Form,
    low: [f64; 3],
    high: [f64; 3],
}

impl Placed {
    fn new(foot: Option<usize>, what: What, nr: usize, form: Form) -> Self {
        let (points, r): (Vec<[f64; 3]>, f64) = match &form {
            Form::Rod(line, r) => (line.clone(), *r),
            Form::Flat(all) => (all.iter().flat_map(Convex::corners).collect(), 0.0),
        };
        let ends = |f: fn(f64, f64) -> f64, from: f64, r: f64| {
            [0, 1, 2].map(|i| points.iter().map(|p| p[i]).fold(from, f) + r)
        };
        Self {
            foot,
            what,
            nr,
            low: ends(f64::min, f64::INFINITY, -r),
            high: ends(f64::max, f64::NEG_INFINITY, r),
            form,
        }
    }

    fn bar(b: &Bar) -> Self {
        let r = b.diameter / 2.0;
        Self::new(b.foot, b.what, b.nr, Form::Rod(flat_ends(&b.line, r), r))
    }

    fn piece(p: &Piece) -> Self {
        let form = match &p.shape {
            // (A round plate: flat, not a ball.)
            Solid::Rod { from, to, diameter } if norm(sub(*to, *from)) < *diameter => Form::Flat(
                disc(*from, sub(*to, *from), *diameter)
                    .into_iter()
                    .collect(),
            ),
            Solid::Rod { from, to, diameter } => {
                let r = diameter / 2.0;
                Form::Rod(flat_ends(&[*from, *to], r), r)
            }
            Solid::Prism {
                convex, through, ..
            } => Form::Flat(
                (convex.iter())
                    .filter_map(|r| Convex::of(r, *through))
                    .collect(),
            ),
        };
        Self::new(Some(p.foot), p.what, p.nr, form)
    }

    fn near(&self, other: &Self) -> bool {
        (0..3).all(|i| self.low[i] <= other.high[i] && other.low[i] <= self.high[i])
    }

    /// How far they run into each other, and where.
    fn into(&self, other: &Self) -> Option<(f64, [f64; 3])> {
        let deeper = |a: Option<(f64, [f64; 3])>, b: (f64, [f64; 3])| match a {
            Some(a) if a.0 >= b.0 => Some(a),
            _ => Some(b),
        };
        match (&self.form, &other.form) {
            (Form::Rod(a, ra), Form::Rod(b, rb)) => {
                let mut out = None;
                for p in a.windows(2) {
                    for q in b.windows(2) {
                        let (d, at) = between([p[0], p[1]], [q[0], q[1]]);
                        out = deeper(out, (ra + rb - d, at));
                    }
                }
                out
            }
            (Form::Rod(line, r), Form::Flat(all)) | (Form::Flat(all), Form::Rod(line, r)) => {
                let mut out = None;
                for p in line.windows(2) {
                    for c in all {
                        let (d, at) = nearest([p[0], p[1]], |x| c.distance(x));
                        out = deeper(out, (r - d, at));
                    }
                }
                out
            }
            (Form::Flat(a), Form::Flat(b)) => {
                let mut out = None;
                for p in a {
                    for q in b {
                        let at = scale(add(p.origin, q.origin), 0.5);
                        out = deeper(out, (p.into(q), at));
                    }
                }
                out
            }
        }
    }
}

/// The least of `f`, which has one, along a straight part, and where.
fn nearest(part: [[f64; 3]; 2], f: impl Fn([f64; 3]) -> f64) -> (f64, [f64; 3]) {
    let along = sub(part[1], part[0]);
    let at = |t: f64| add(part[0], scale(along, t));
    let (mut low, mut high) = (0.0, 1.0);
    // To a hundredth of a millimetre on any bar there is.
    for _ in 0..48 {
        let (a, b) = (low + (high - low) / 3.0, high - (high - low) / 3.0);
        if f(at(a)) <= f(at(b)) {
            high = b;
        } else {
            low = a;
        }
    }
    [0.0, 1.0, (low + high) / 2.0]
        .into_iter()
        .map(|t| (f(at(t)), at(t)))
        .fold(
            (f64::INFINITY, part[0]),
            |a, b| if b.0 < a.0 { b } else { a },
        )
}

/// Whether the two are looked at: what is made to lie on each other is not.
fn looked_at(a: What, b: What) -> bool {
    use What::{AnchorBolt, BoltEnd, Cleat, ShearKey};
    match (a.is_bar(), b.is_bar()) {
        (true, true) => true,
        (true, false) | (false, true) => true,
        (false, false) => {
            matches!((a, b), (Cleat, Cleat))
                || matches!(
                    (a, b),
                    (AnchorBolt | BoltEnd, ShearKey) | (ShearKey, AnchorBolt | BoltEnd)
                )
                || matches!((a, b), (BoltEnd, BoltEnd))
        }
    }
}

impl Inside {
    /// All that is in the same place, each pair once.
    pub fn clashes(&self) -> Vec<Clash> {
        let mut all: Vec<Placed> = (self.bars.iter().map(Placed::bar))
            .chain(self.pieces.iter().map(Placed::piece))
            .collect();
        // Along one axis, so that only those beside each other are compared.
        all.sort_by(|a, b| a.low[0].total_cmp(&b.low[0]));
        let mut out = Vec::new();
        for (k, a) in all.iter().enumerate() {
            for b in all[k + 1..].iter().take_while(|b| b.low[0] <= a.high[0]) {
                if !looked_at(a.what, b.what) || !a.near(b) {
                    continue;
                }
                let Some((by, at)) = a.into(b).filter(|i| i.0 > TOUCHING) else {
                    continue;
                };
                let mut parts = [(a.what, a.nr), (b.what, b.nr)];
                parts.sort();
                out.push(Clash {
                    foot: a.foot.or(b.foot),
                    parts,
                    by,
                    at,
                });
            }
        }
        out.sort_by_key(|c| (c.foot, c.parts));
        out
    }

    /// The least concrete over each kind of steel in `bodies`. What stands in
    /// a beam between footings is left out: it is laid out from its cover; and
    /// what is over the concrete, a base plate and its grout.
    pub fn covers(&self, bodies: &[Body]) -> Vec<Cover> {
        let mut out: Vec<Cover> = Vec::new();
        let mut keep = |c: Cover| match out.iter_mut().find(|o| o.what == c.what) {
            Some(o) if o.least <= c.least => {}
            Some(o) => *o = c,
            None => out.push(c),
        };
        for b in &self.bars {
            use What::{BeamAbove, BeamBelow, BeamLink};
            if matches!(b.what, BeamAbove | BeamBelow | BeamLink) {
                continue;
            }
            let c = Concrete::of(bodies, b.foot);
            for p in along(&flat_ends(&b.line, b.diameter / 2.0)) {
                keep(Cover {
                    what: b.what,
                    least: c.over(p, true) - b.diameter / 2.0,
                    of: (b.foot, b.nr),
                    at: p,
                });
            }
        }
        for p in &self.pieces {
            if matches!(p.what, What::BasePlate | What::Grout) {
                continue;
            }
            let c = Concrete::of(bodies, Some(p.foot));
            // (They come out at the top: not the concrete over them.)
            let free_top = matches!(p.what, What::Stub | What::AnchorBolt | What::ShearKey);
            let mut look = |at: [f64; 3], r: f64| {
                if free_top && at[2] > c.top {
                    return;
                }
                keep(Cover {
                    what: p.what,
                    least: c.over(at, !free_top) - r,
                    of: (Some(p.foot), p.nr),
                    at,
                });
            };
            match &p.shape {
                Solid::Rod { from, to, diameter } => {
                    let r = diameter / 2.0;
                    along(&flat_ends(&[*from, *to], r)).for_each(|q| look(q, r));
                }
                Solid::Prism {
                    outlines, through, ..
                } => {
                    for q in outlines.iter().flatten() {
                        along(&[*q, add(*q, *through)]).for_each(|q| look(q, 0.0));
                    }
                }
            }
        }
        out.sort_by_key(|c| c.what);
        out
    }
}

/// Clashes alike together, the pairs of the same kinds.
pub fn alike(all: &[Clash]) -> Vec<Clashes> {
    let mut out: Vec<Clashes> = Vec::new();
    for c in all {
        let what = c.parts.map(|p| p.0);
        match out.iter_mut().find(|o| o.what == what) {
            Some(o) => {
                o.number += 1;
                if c.by > o.worst.by {
                    o.worst = c.clone();
                }
            }
            None => out.push(Clashes {
                what,
                number: 1,
                worst: c.clone(),
            }),
        }
    }
    out
}

/// The corners of `line` and points between them, [`STEP`] apart at most.
fn along(line: &[[f64; 3]]) -> impl Iterator<Item = [f64; 3]> {
    line.windows(2).flat_map(|w| {
        let part = sub(w[1], w[0]);
        let n = (norm(part) / STEP).ceil().clamp(1.0, 2000.0) as usize;
        (0..=n).map(move |k| add(w[0], scale(part, k as f64 / n as f64)))
    })
}

/// The concrete round the steel under one foot, or in a slab.
struct Concrete {
    /// The pad or slab.
    pad: Option<Column>,
    /// What stands on it, or the block.
    on: Vec<Column>,
    top: f64,
}

/// An upright body: middle, half its sides, round, underside, top.
type Column = ([f64; 2], [f64; 2], bool, f64, f64);

/// How far `p` is inside the sides of `c`, below 0 outside.
fn inside(c: &Column, p: [f64; 3]) -> f64 {
    let (m, half, round, ..) = c;
    let d = [p[0] - m[0], p[1] - m[1]];
    if *round {
        half[0] - d[0].hypot(d[1])
    } else {
        let over = [half[0] - d[0].abs(), half[1] - d[1].abs()];
        if over[0] < 0.0 && over[1] < 0.0 {
            -over[0].hypot(over[1])
        } else {
            over[0].min(over[1])
        }
    }
}

impl Concrete {
    fn of(bodies: &[Body], foot: Option<usize>) -> Self {
        let mine = |b: &&Body| foot.is_none() || b.foot.is_none() || b.foot == foot;
        let column = |part: fn(&Part) -> bool| {
            (bodies.iter().filter(mine))
                .filter(move |b| part(&b.part))
                .map(|b| plan_of(&b.shape))
                .collect::<Vec<Column>>()
        };
        let on = column(|p| matches!(p, Part::Chimney | Part::Block));
        let pad = column(|p| matches!(p, Part::Pad | Part::Slab)).pop();
        let top = (on.iter().map(|c| c.4)).fold(f64::NEG_INFINITY, f64::max);
        Self { pad, on, top }
    }

    /// The distance of `p` from the nearest face, below 0 outside; `capped`:
    /// the top counts too.
    fn over(&self, p: [f64; 3], capped: bool) -> f64 {
        // How far inside the one it is in, or nearest to.
        let on = (self.on.iter())
            .map(|c| (inside(c, p), c))
            .max_by(|a, b| a.0.total_cmp(&b.0));
        let side = on.map_or(f64::NEG_INFINITY, |o| o.0);
        match &self.pad {
            Some(pad) if p[2] <= pad.4 => {
                // Under a chimney the top of the pad begins at its side.
                let above = (pad.4 - p[2]).hypot(side.max(0.0));
                inside(pad, p).min(p[2] - pad.3).min(above)
            }
            _ => {
                let Some((_, c)) = on else {
                    return f64::NEG_INFINITY;
                };
                let mut out = side;
                if capped {
                    out = out.min(c.4 - p[2]);
                }
                if self.pad.is_none() {
                    out = out.min(p[2] - c.3);
                }
                out
            }
        }
    }
}
