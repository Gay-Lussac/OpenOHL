// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A pad as it bends about its chimney: what sticks out on each side is held
//! at the chimney's face.
//!
//! From below press the ground and piles, from above the pad's own weight and
//! the ground on it. **The ground's pressure is a plane with the resultant the
//! ground's method found**, no pull below. The pressure on the effective area
//! that method compares, the same all over, would bend the pad less: with its
//! resultant d from the pressed edge the plane reaches 3·d and 2·N/(3·d) at
//! the edge, the even one 2·d and N/(2·d), and in a section c from that edge
//!
//! M(c) = N·c²/(3·d)·(1 − c/(9·d)) against N·c²/(4·d) for c up to 2·d,
//!
//! never less; beyond both are N·(c − d) in the end.
//!
//! **Where the base alone does not hold the footing**, pulled up or tipped,
//! what is missing is put along the pad's edges as a line load that goes
//! straight from side to side: the ground rubs on the footing's sides there,
//! and nowhere does a force bend the pad more.
//!
//! **Where beams are the footing** ([`crate::wide`]) the pad is the corner they
//! meet in. What their ends bring there goes into its sections: on the side a
//! beam leaves its bending moment, shear, pull and twist, and beside a beam the
//! share of its push and twist that is beyond the section. Their bars that run
//! through it are its bars.
//!
//! **The chimney through it**: beside free edges a section that ends there can
//! be shorter than the chimney is round, with the force beside its middle. In a
//! plain pad the ground under such a section takes a share of the force, which
//! is taken off where that makes less of it ([`Pad::within`]).
//!
//! **A pile through it**: `sections/pad/heads.rs`.

pub(crate) mod heads;

use nalgebra::{Matrix3, Vector3};
use ohl_foundation_model::bends::beyond;
use ohl_foundation_model::bodies::Part;
use ohl_foundation_model::inside::{What, plan_of};
use ohl_foundation_model::laps::Laps;
use ohl_foundation_model::piles::PileHead;
use ohl_foundation_model::plan::{P, area, common, cut, outline, to_the_edge};

use super::ends::{Held, Needed, SOURCE, along_laps, assumed, assumed_of_laps, in_pieces, longest};
use super::{
    Cross, NOT_HELD, Of, PAD_ABOVE, PAD_ABOVE_ENDS, PAD_ABOVE_LAPS, PAD_AROUND, PAD_BELOW,
    PAD_BELOW_ENDS, PAD_BELOW_LAPS, PAD_PILES, PAD_SHEAR, PLANE, Stress, rectangle,
};
use crate::bending;
use crate::hold::{About, Found, found, mark};
use crate::methods::{neutral, not_safe, not_safe_here, safe};
use crate::plane::{Load, Section, second};
use crate::result::{
    Assumption, CaseResult, FootResult, MethodResult, OnBase, SectionForces, Value,
};
use crate::value;
use crate::wide;

/// Said of a load case the piles do not hold by bending.
const HEADS_OPEN: &str = "NOT ON THE SAFE SIDE: the piles have no answer in this load case where they \
                          bend, so the moments at their heads are not in the pad, or not all; safe \
                          once \"Piles: axial force and bending together\" has one";

/// So many sections from the chimney's face to the pad's edge are given.
const PLACES: usize = 5;

struct Pad<'a> {
    of: &'a Of<'a>,
    foot: usize,
    found: &'a FootResult,
    /// Half its sides across and along the line, and its height, m.
    half: [f64; 2],
    high: f64,
    /// The pad's middle in plan.
    at: P,
    /// The chimney about it.
    chimney: Vec<P>,
    /// From the middle to its face, across and along, m.
    face: [f64; 2],
    /// The chimney's height, m.
    tall: f64,
    /// Below and above, in the sections right, left, ahead and behind.
    bars: [[Vec<Cross<'a>>; 4]; 2],
    /// It is the corner of beams that are the footing.
    corner: bool,
    /// Where a beam leaves it.
    leaves: [bool; 4],
    /// The pull along a beam by its twist, per metre: the way round within its
    /// links over twice the area there.
    round: f64,
}

/// The four sections beside the chimney: the axis they are square to, the
/// way out, in words.
const SIDES: [(usize, f64, &str); 4] = [
    (0, 1.0, "right of the chimney"),
    (0, -1.0, "left of the chimney"),
    (1, 1.0, "ahead of the chimney"),
    (1, -1.0, "behind the chimney"),
];

/// The same as edges.
const WAYS: [&str; 4] = ["right", "left", "ahead", "behind"];

/// What the pad under `foot` and its bars take.
pub(super) fn methods(of: &Of, foot: usize, found: &FootResult) -> Vec<MethodResult> {
    let Some(p) = pad(of, foot, found) else {
        return Vec::new();
    };
    let mut out = vec![p.bent(false), p.bent(true), p.shear(), p.around()];
    out.extend([false, true].into_iter().filter_map(|above| p.ends(above)));
    out.extend(
        [false, true]
            .into_iter()
            .filter_map(|above| p.lapped(above)),
    );
    out
}

/// A pile through the pad under `foot`: no bars are needed for it.
pub(super) fn of_piles(of: &Of, foot: usize, found: &FootResult) -> Option<MethodResult> {
    let footing = of.input.foundation.footing.as_ref()?;
    (!footing.piles.is_empty())
        .then(|| Some(pad(of, foot, found)?.heads_through(&footing.piles)))?
}

fn pad<'a>(of: &'a Of<'a>, foot: usize, found: &'a FootResult) -> Option<Pad<'a>> {
    let pad = of.body(foot, &[Part::Pad])?;
    let chimney = of.body(foot, &[Part::Chimney])?;
    let ([x, y], half, _, bottom, top) = plan_of(&pad.shape);
    let (_, column, round, from, to) = plan_of(&chimney.shape);
    // (Of a round one the square within it.)
    let face = column.map(|h| {
        if round {
            h * std::f64::consts::FRAC_1_SQRT_2
        } else {
            h
        }
    });
    let middle = f64::midpoint(bottom, top);
    let corner = of.input.foundation.by_its_beams();
    let through = |above: bool| {
        SIDES.map(|(axis, sign, _)| {
            let what = match (axis, above) {
                (0, false) => What::BelowAcross,
                (_, false) => What::BelowAlong,
                (0, true) => What::AboveAcross,
                (_, true) => What::AboveAlong,
            };
            let at = [x, y][axis] + sign * face[axis];
            let beside = 1 - axis;
            let place = |p: [f64; 3]| [p[beside] - [x, y][beside], p[2] - middle];
            let mut all = of.through(Some(foot), &[what], (axis, at), place);
            if corner {
                let what = if above {
                    What::BeamAbove
                } else {
                    What::BeamBelow
                };
                all.extend(of.through(None, &[what], (axis, at), place));
            }
            let within = strip(half, face, top - bottom, axis) / 2.0;
            all.retain(|b| b.at[0].abs() <= within + 1e-9);
            all
        })
    };
    Some(Pad {
        of,
        foot,
        found,
        at: [x, y],
        half,
        high: top - bottom,
        chimney: (outline(&chimney.shape).into_iter())
            .map(|p| [p[0] - x, p[1] - y])
            .collect(),
        face,
        tall: to - from,
        bars: [through(false), through(true)],
        corner,
        leaves: SIDES.map(|(axis, sign, _)| corner && of.goes_on(foot, axis, sign)),
        round: of.round(half, top - bottom),
    })
}

/// Where the bar was found that needs the most: its side, how far beyond the
/// chimney's face, the moment and the shear there.
fn there(r: &mut CaseResult, side: usize, [s, m, v]: [f64; 3]) {
    r.values.extend([
        value("bending moment, the pad's whole width", "M", m, "N·m"),
        value("shear force, the pad's whole width", "V", v, "N"),
        value("beyond the chimney's face", "s", s, "m"),
    ]);
    r.notes.push(format!("largest {}", SIDES[side].2));
}

/// The width of the pad that takes its bending beside the chimney, in the
/// section square to `axis`: the chimney's and the pad's height on both
/// sides.
fn strip(half: [f64; 2], face: [f64; 2], high: f64, axis: usize) -> f64 {
    let beside = 1 - axis;
    (2.0 * (face[beside] + high)).min(2.0 * half[beside])
}

/// What presses up on a pad.
#[derive(Clone)]
enum Up {
    /// The ground: the pressure's plane where it presses, and that part.
    Ground([f64; 3], Vec<P>),
    /// A line load along its edges.
    Edges([f64; 3]),
}

/// ∫ q ds, ∫ q·a ds over the edges of `p` where a, how far they are beyond a
/// line, is above 0.
fn on_edges(p: &[P], q: impl Fn(P) -> f64, beyond: impl Fn(P) -> f64) -> [f64; 2] {
    let mut out = [0.0; 2];
    for k in 0..p.len() {
        let (mut a, mut b) = (p[k], p[(k + 1) % p.len()]);
        let (u, v) = (beyond(a), beyond(b));
        if u <= 0.0 && v <= 0.0 {
            continue;
        }
        let at = |t: f64| [0, 1].map(|i| a[i] + t * (b[i] - a[i]));
        let cut = at(u / (u - v));
        if u < 0.0 {
            a = cut;
        } else if v < 0.0 {
            b = cut;
        }
        let mid = [0, 1].map(|i| f64::midpoint(a[i], b[i]));
        let long = (b[0] - a[0]).hypot(b[1] - a[1]) / 6.0;
        // (Simpson's rule is exact for a square.)
        for (p, w) in [(a, 1.0), (mid, 4.0), (b, 1.0)] {
            out[0] += w * long * q(p);
            out[1] += w * long * q(p) * beyond(p);
        }
    }
    out
}

/// A line load along the edges of `p` with the resultant `down` and its first
/// moments, going straight from side to side: at the middle, and per metre
/// each way. `p` is alike on both sides of both axes.
fn along_edges(p: &[P], down: f64, moment: [f64; 2]) -> [f64; 3] {
    let all = |f: &dyn Fn(P) -> f64| on_edges(p, f, |_| 1.0)[0];
    [
        down / all(&|_| 1.0),
        moment[0] / all(&|p| p[0] * p[0]),
        moment[1] / all(&|p| p[1] * p[1]),
    ]
}

/// A line load along `lines` with the resultant `down` and its first moments
/// about the origin, going straight from side to side; none where they are one
/// straight line, that nothing holds from turning about it. The lines need not
/// close, nor be alike on both sides: where the origin is beside their middle,
/// what `down` turns them by is in it.
pub(crate) fn along_lines(lines: &[[P; 2]], down: f64, moment: [f64; 2]) -> Option<[f64; 3]> {
    let q = second_of(lines).try_inverse()? * Vector3::new(down, moment[0], moment[1]);
    Some([q[0], q[1], q[2]])
}

/// The length of `lines`, its first and its second moments.
fn second_of(lines: &[[P; 2]]) -> Matrix3<f64> {
    let mut k = Matrix3::zeros();
    for [a, b] in lines {
        let mid = [0, 1].map(|i| f64::midpoint(a[i], b[i]));
        // (Simpson's rule is exact for a square.)
        for (p, w) in [(*a, 1.0), (mid, 4.0), (*b, 1.0)] {
            let v = Vector3::new(1.0, p[0], p[1]);
            k += v * v.transpose() * (w * long(&[*a, *b]) / 6.0);
        }
    }
    k
}

fn of_all(lines: &[[P; 2]], of: impl Fn(&[P; 2]) -> f64) -> f64 {
    lines.iter().map(of).sum()
}

/// The lines once round `p`.
fn edges(p: &[P]) -> impl Iterator<Item = [P; 2]> {
    (0..p.len()).map(|k| [p[k], p[(k + 1) % p.len()]])
}

fn long([a, b]: &[P; 2]) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// A section round the chimney at its face, in straight lines about its
/// middle, and at which of the pad's sides ([`SIDES`]) it ends.
struct Round {
    lines: Vec<[P; 2]>,
    ends: Vec<usize>,
    /// What of the pad lies within it.
    part: Vec<P>,
}

/// Adds a force `f` at a place, and what it turns about the middle by.
fn add(out: &mut [f64; 3], f: f64, [x, y]: P) {
    for (o, v) in out.iter_mut().zip([f, f * x, f * y]) {
        *o += v;
    }
}

fn at([a, b, c]: [f64; 3], p: P) -> f64 {
    a + b * p[0] + c * p[1]
}

/// The pad in one section, in one state of its base.
struct Bent<'b> {
    side: usize,
    on: &'b OnBase,
    up: Up,
    /// Which face the heads of its piles stretch, above 0 the lower one:
    /// those that relieve it are left out.
    turns: f64,
    /// The bending moment on the pad's whole width, above 0 where it pulls
    /// the lower bars, N·m, and the shear force, N.
    moment: f64,
    shear: f64,
    /// The pull in it by the friction beyond it, N, at the underside.
    pull: f64,
    /// By the beams, N, at half its height.
    tied: f64,
    /// Its level bending moment by the beam that leaves there, N·m.
    level: f64,
}

/// The moment in the section square to `axis`, `s` from the middle, by the
/// heads of the piles beyond it: those that stretch the face `turns`.
fn by_heads(on: &OnBase, turns: f64, (axis, sign): (usize, f64), s: f64) -> f64 {
    (on.piles.iter())
        .filter(|p| sign * p.at[axis] > s)
        .map(|p| turns * (turns * sign * p.turns[axis]).max(0.0))
        .sum()
}

impl Pad<'_> {
    /// What presses up on it in the state `on`.
    fn up(&self, on: &OnBase) -> Up {
        let pad = rectangle(self.half);
        let below = Section {
            concrete: &pad,
            bars: &[],
            ratio: 1.0,
            steel_pushes: false,
        };
        let load = Load {
            push: on.down,
            first: on.moment,
        };
        let found = (on.down > 0.0).then(|| below.under(load)).flatten();
        match found {
            Some(s) => Up::Ground(s.plane, s.pressed),
            None if on.down == 0.0 && on.moment == [0.0; 2] => Up::Edges([0.0; 3]),
            None => Up::Edges(along_edges(&pad, on.down, on.moment)),
        }
    }

    /// What holds the pad within the convex `part` of it from below, less what
    /// lies on it there: the force, N, and its first moments, N·m. `ends`: the
    /// edges it reaches; `up`: what presses up on the pad ([`Self::up`]).
    fn within(&self, on: &OnBase, up: &Up, part: &[P], ends: &[usize]) -> [f64; 3] {
        let mut out = self.presses_within(up, part, ends);
        for p in (on.piles.iter()).filter(|p| to_the_edge(&[p.at], part) >= 0.0) {
            add(&mut out, p.up, p.at);
        }
        let own = second(part);
        for (i, o) in out.iter_mut().enumerate() {
            *o -= on.over * own[(0, i)];
        }
        out
    }

    /// The same of the ground alone, or of what holds the pad along its edges.
    fn presses_within(&self, up: &Up, part: &[P], ends: &[usize]) -> [f64; 3] {
        let mut out = [0.0; 3];
        match up {
            Up::Ground(plane, pressed) => {
                let k = second(&common(pressed, part));
                out = [0, 1, 2].map(|i| (0..3).map(|j| plane[j] * k[(i, j)]).sum());
            }
            Up::Edges(q) => {
                for [a, b] in edges(part).filter(|l| ends.iter().any(|s| self.is_on(l, *s))) {
                    let mid = [0, 1].map(|i| f64::midpoint(a[i], b[i]));
                    // (Simpson's rule is exact for a square.)
                    for (p, w) in [(a, 1.0), (mid, 4.0), (b, 1.0)] {
                        add(&mut out, at(*q, p) * w * long(&[a, b]) / 6.0, p);
                    }
                }
            }
        }
        out
    }

    /// Whether a line lies along the pad's edge `side` ([`SIDES`]).
    fn is_on(&self, line: &[P; 2], side: usize) -> bool {
        let (axis, sign, _) = SIDES[side];
        (line.iter()).all(|p| (sign * p[axis] - self.half[axis]).abs() < 1e-9)
    }

    /// Shear force and bending moment in the section square to `axis`, `s`
    /// from the middle, by what is beyond it.
    /// `turns`: which face the moments of the piles' heads stretch.
    fn beyond(
        &self,
        on: &OnBase,
        up: &Up,
        turns: f64,
        (axis, sign): (usize, f64),
        s: f64,
    ) -> [f64; 2] {
        let off = |p: P| sign * p[axis] - s;
        let [mut v, mut m] = match up {
            Up::Ground(plane, pressed) => {
                let part = cut(pressed, off);
                let k = second(&part);
                let of = |i: usize| (0..3).map(|j| plane[j] * k[(i, j)]).sum::<f64>();
                [of(0), sign * of(axis + 1) - s * of(0)]
            }
            Up::Edges(q) => on_edges(&rectangle(self.half), |p| at(*q, p), off),
        };
        for p in on.piles.iter().filter(|p| off(p.at) > 0.0) {
            v += p.up;
            m += p.up * off(p.at);
        }
        m += by_heads(on, turns, (axis, sign), s);
        for b in &on.beams {
            if b.axis != axis {
                let [more, turned] = wide::across(b, (axis, sign), s);
                (v, m) = (v + more, m + turned);
            } else if b.out * sign > 0.0 {
                v += b.up;
                m += b.moment[0] + b.up * (self.half[axis] - s);
            }
        }
        let c = self.half[axis] - s;
        let weight = on.over * c * 2.0 * self.half[1 - axis];
        [v - weight, m - weight * c / 2.0]
    }

    /// The pull in the section square to `axis`, `s` beyond the chimney's
    /// face, by what holds the horizontal force beyond it: the friction there,
    /// the same all over the base and gone at the edge, or its piles.
    fn pull(&self, on: &OnBase, (axis, sign): (usize, f64), s: f64) -> f64 {
        let long = self.half[axis] - self.face[axis];
        let rubs = on.load.horizontal() * (long - s) / (2.0 * self.half[axis]);
        let from = self.face[axis] + s;
        let its = on.piles.iter().filter(|p| sign * p.at[axis] > from);
        rubs.max(its.map(|p| sign * p.aside[axis]).sum())
    }

    /// The pull there by the beams: that along the one that leaves on this
    /// side and what its twist pulls its bars with; beside one what its level
    /// shear pulls beyond the section.
    fn by_beams(&self, on: &OnBase, (axis, sign): (usize, f64), s: f64) -> f64 {
        let from = self.face[axis] + s;
        (on.beams.iter())
            .map(|b| {
                if b.axis != axis {
                    b.level.abs() * (b.width / 2.0 - from).max(0.0) / b.width
                } else if b.out * sign > 0.0 {
                    b.axial.max(0.0) + b.most * self.round
                } else {
                    0.0
                }
            })
            .sum()
    }

    /// The level bending moment there, by the beam that leaves on this side.
    fn level(&self, on: &OnBase, (axis, sign): (usize, f64), s: f64) -> f64 {
        let long = self.half[axis] - self.face[axis] - s;
        (on.beams.iter())
            .filter(|b| b.axis == axis && b.out * sign > 0.0)
            .map(|b| b.moment[1].abs() + b.level.abs() * long)
            .sum()
    }

    /// All its sections beside the chimney, in every state of the load case,
    /// and with piles held in the pad for each of its faces.
    fn states(&self, k: usize) -> Vec<Bent<'_>> {
        let base = (self.found.methods.iter())
            .filter_map(|m| m.cases.get(k))
            .flat_map(|c| &c.base);
        base.flat_map(|on| {
            let up = self.up(on);
            let held = on.piles.iter().any(|p| p.turns != [0.0; 2]);
            let faces: &[f64] = if held { &[1.0, -1.0] } else { &[1.0] };
            faces.iter().flat_map(move |&turns| {
                let up = up.clone();
                (SIDES.iter().enumerate()).map(move |(side, &(axis, sign, _))| {
                    let up = up.clone();
                    let [shear, moment] =
                        self.beyond(on, &up, turns, (axis, sign), self.face[axis]);
                    Bent {
                        side,
                        on,
                        up,
                        turns,
                        moment,
                        shear,
                        pull: self.pull(on, (axis, sign), 0.0),
                        tied: self.by_beams(on, (axis, sign), 0.0),
                        level: self.level(on, (axis, sign), 0.0),
                    }
                })
            })
        })
        .collect()
    }

    /// Why no load case has anything on its base.
    fn missing(&self) -> Vec<String> {
        let any = (self.found.methods.iter())
            .flat_map(|m| &m.cases)
            .any(|c| !c.base.is_empty());
        if any {
            return Vec::new();
        }
        let mut out: Vec<String> = Vec::new();
        for why in self.found.methods.iter().flat_map(|m| &m.missing) {
            if !out.contains(why) {
                out.push(why.clone());
            }
        }
        if out.is_empty() {
            out.push("what presses on the ground under the pad".into());
        }
        out
    }

    fn found(&self, about: About, f: impl Fn(&mut CaseResult, usize) + Sync) -> MethodResult {
        let missing = self.missing();
        let cases: Found = if missing.is_empty() {
            Ok((
                self.inputs(),
                self.of.cases_at_once(self.foot, |r, k| {
                    f(r, k);
                    r.notes.extend(self.not_bent(k).map(str::to_owned));
                    if r.values.is_empty() && r.open.is_none() {
                        let why = (self.found.methods.iter())
                            .filter_map(|m| m.cases.get(k)?.open.as_deref())
                            .next();
                        r.open = Some(why.unwrap_or(NO_BASE).to_owned());
                    }
                }),
            ))
        } else {
            Err(missing)
        };
        found(about, cases)
    }

    fn inputs(&self) -> Vec<Value> {
        let mut out = vec![
            value("pad across the line", "", 2.0 * self.half[0], "m"),
            value("pad along the line", "", 2.0 * self.half[1], "m"),
            value("its height", "h", self.high, "m"),
        ];
        if let Some(n) = self.of.ratio {
            out.push(value("steel's elasticity over the concrete's", "n", n, ""));
        }
        out
    }

    fn assumed(&self) -> Vec<Assumption> {
        let mut out = vec![
            safe(
                "the ground presses as a plane with the resultant the ground's method finds, and \
                 takes no pull; that bends the pad more than the same pressure all over the \
                 effective area, which that method compares with what the ground carries",
            ),
            not_safe(
                "stiff ground presses more under the edges of a stiff pad than the plane: under a \
                 strip on ground that never yields the moment in the middle is 4/π = 1.27 times \
                 that of an even pressure; safe with that much more on a small load on stiff \
                 ground",
            ),
            safe(
                "where the pad is pulled up or tipped more than its weights and the base hold, the \
                 rest holds it along its edges, where it bends it most",
            ),
            safe(
                "every state the ground's methods look at: the groundwater high and low, and with \
                 piles or a frame each way they share the load; the worst counts",
            ),
        ];
        if self.corner {
            out.extend(corner());
            if self.bars.iter().flatten().any(Vec::is_empty) {
                out.push(not_safe_here(
                    "some sections beside the chimney have no bars, as across a pair of feet: the \
                     concrete's pull is that of concrete without a crack there, and it can crack \
                     at once; safe with bars across the beam under the legs",
                ));
            }
        }
        let piles = self.of.input.foundation.footing.as_ref();
        if piles.is_some_and(|f| !f.piles.is_empty()) {
            out.extend(self.heads());
        }
        out
    }

    /// The piles as they bend: where the moments at their heads are from.
    fn piles_bent(&self) -> Option<&MethodResult> {
        self.found.methods.iter().find(|m| m.id == bending::ID)
    }

    /// Whether a head can hand a moment over: not all are said to turn freely.
    fn held(&self) -> bool {
        let footing = self.of.input.foundation.footing.as_ref();
        footing.is_some_and(|f| f.piles.iter().any(|p| p.head != Some(PileHead::Hinged)))
    }

    /// What is said of the piles' heads in the pad.
    fn heads(&self) -> Vec<Assumption> {
        let why = match self.piles_bent() {
            Some(m) if m.missing.is_empty() => {
                return vec![
                    safe(
                        "the piles push and pull the pad with what they take along and across \
                         their axes, and a head held in it hands its moment over, as \"Piles: \
                         axial force and bending together\" finds them in each of its ways; a \
                         moment counts for the face it stretches and is left out where it would \
                         relieve the other",
                    ),
                    neutral(
                        "a pile is a point in the pad: its force and its moment go in at the middle \
                         of its head. The bars round the head that take them there are not \
                         calculated",
                    ),
                ];
            }
            Some(m) => m.missing.join("; "),
            None => "not calculated".to_owned(),
        };
        if !self.held() {
            return Vec::new();
        }
        vec![not_safe_here(&format!(
            "of the piles only what they push and pull along their axes bends the pad: what their \
             heads hand over by bending is not known ({why}), and a moment there stretches the \
             pad's bars further; safe with those values given, or with heads that turn freely"
        ))]
    }

    /// Said in the case `k` where the piles do not hold it by bending.
    fn not_bent(&self, k: usize) -> Option<&'static str> {
        let c = self.piles_bent()?.cases.get(k)?;
        (self.held() && (c.no_resistance || c.open.is_some())).then_some(HEADS_OPEN)
    }

    fn bent(&self, above: bool) -> MethodResult {
        let bars = &self.bars[usize::from(above)];
        let given = bars.iter().any(|b| !b.is_empty());
        let mut assumptions = self.assumed();
        assumptions.extend([
            safe(
                "the moment of the pad's whole width is taken by the part as wide as the chimney \
                 and the pad's height on both sides, and by the bars in it: the bars under the \
                 chimney have more to do than those at the edges",
            ),
            safe("what the base rubs beyond the section pulls it apart, at the underside"),
        ]);
        assumptions.extend(self.of.shared(given));
        let about = About {
            id: if above { PAD_ABOVE } else { PAD_BELOW },
            title: if above {
                "Inside the concrete, pad: its upper bars"
            } else {
                "Inside the concrete, pad: its lower bars"
            },
            source: PLANE,
            assumptions,
        };
        let sign = if above { -1.0 } else { 1.0 };
        self.found(about, |r, k| {
            let states = self.states(k);
            let mut worst: Option<(&Bent, Stress)> = None;
            for b in &states {
                let m = sign * b.moment;
                if m <= 0.0 {
                    continue;
                }
                let axis = SIDES[b.side].0;
                let wide = strip(self.half, self.face, self.high, axis);
                // (Friction at the underside turns it towards the lower bars:
                // counted there, and not where it helps.)
                let by_friction = if above { 0.0 } else { b.pull * self.high / 2.0 };
                let load = Load {
                    push: -(b.pull + b.tied),
                    first: [b.level, sign * (m + by_friction)],
                };
                let concrete = rectangle([wide / 2.0, self.high / 2.0]);
                let mut all = bars[b.side].clone();
                if !all.is_empty() {
                    // (Those of the other face are there too.)
                    all.extend(&self.bars[usize::from(!above)][b.side]);
                }
                let s = self.of.stresses(&concrete, &all, load);
                if matches!(s, Stress::Not) {
                    r.open = Some(NOT_HELD.into());
                    return;
                }
                let more = worst.as_ref().is_none_or(|(was, w)| {
                    let (a, c) = (s.pull(), w.pull());
                    a > c || (a == c && m > sign * was.moment)
                });
                if more {
                    worst = Some((b, s));
                }
            }
            let bar = if above { "an upper bar" } else { "a lower bar" };
            let Some((b, s)) = worst else {
                if !states.is_empty() {
                    let none = value(&format!("bending moment that pulls {bar}"), "M", 0.0, "N·m");
                    r.values.push(none);
                }
                return;
            };
            let (axis, out, place) = SIDES[b.side];
            r.values.extend(s.pull_value(bar));
            r.values.extend([
                value(
                    "bending moment, the pad's whole width",
                    "M",
                    sign * b.moment,
                    "N·m",
                ),
                value(
                    if b.on.piles.is_empty() {
                        "pull in it by the friction below"
                    } else {
                        "pull in it by what holds it sideways"
                    },
                    "N",
                    b.pull,
                    "N",
                ),
                value(
                    "width that takes it",
                    "b",
                    strip(self.half, self.face, self.high, axis),
                    "m",
                ),
            ]);
            for (what, symbol, v, unit) in [
                (
                    "pull in it by the beams, by their twist too",
                    "N_b",
                    b.tied,
                    "N",
                ),
                (
                    "level bending moment of the beam there",
                    "M_h",
                    b.level,
                    "N·m",
                ),
            ] {
                if v != 0.0 {
                    r.values.push(value(what, symbol, v, unit));
                }
            }
            // (Counted, then left out: what stretches the other face.)
            let by = |turns| sign * by_heads(b.on, turns, (axis, out), self.face[axis]);
            for (what, symbol, v) in [
                ("of it by the heads of the piles", "M_h", by(b.turns)),
                (
                    "the heads of the piles take off it, not counted",
                    "M_r",
                    -by(-b.turns),
                ),
            ] {
                if v != 0.0 {
                    r.values.push(value(what, symbol, v, "N·m"));
                }
            }
            r.values.extend(s.most_value());
            r.notes.push(format!("largest {place}"));
            if matches!(b.up, Up::Edges(_)) {
                r.notes.push(BY_EDGES.into());
            }
            let long = self.half[axis] - self.face[axis];
            r.along = (0..PLACES)
                .map(|i| {
                    let at = long * i as f64 / (PLACES - 1) as f64;
                    let [shear, moment] =
                        self.beyond(b.on, &b.up, b.turns, (axis, out), self.face[axis] + at);
                    SectionForces {
                        at,
                        axial: self.pull(b.on, (axis, out), at)
                            + self.by_beams(b.on, (axis, out), at),
                        shear,
                        moment,
                    }
                })
                .collect();
            let own = &bars[b.side];
            r.parts = s.parts(own);
            mark(r, |p| p.pull);
        })
    }

    /// How the bars are held beyond the chimney's face, and further out as far
    /// as a crack at 45° can start that ends in the pad.
    fn ends(&self, above: bool) -> Option<MethodResult> {
        let bars = &self.bars[usize::from(above)];
        if bars.iter().all(Vec::is_empty) {
            return None;
        }
        // What each bar has beyond the chimney's face.
        let lengths: Vec<Vec<Option<[f64; 2]>>> = (SIDES.iter().zip(bars))
            .map(|(&(axis, sign, _), bars)| {
                let face = self.at[axis] + sign * self.face[axis];
                let of = |b: &Cross, sign: f64| {
                    beyond(&b.bar.line, axis, face, sign).unwrap_or([0.0; 2])
                };
                (bars.iter())
                    .map(|b| {
                        let out = of(b, sign);
                        // (A beam's bar is held in the corner, behind the crack.)
                        let into = b.bar.foot.is_none().then(|| of(b, -sign));
                        Some(
                            into.filter(|i| i[0] + i[1] < out[0] + out[1])
                                .unwrap_or(out),
                        )
                    })
                    .collect()
            })
            .collect();
        let mut said = self.assumed();
        said.extend(assumed(false, "at the chimney's face"));
        said.extend([
            safe(
                "at the chimney's face and in sections further out, where the bars have less to \
                 pull and less length; the worst counts",
            ),
            not_safe(
                "nearer to the edge than the pad is high no section is looked at: a crack at 45° \
                 from there comes out above within the pad's height; safe with bent ends or hooks, \
                 or once a code's length is there",
            ),
            in_pieces(
                self.laps(),
                longest(self.bars[usize::from(above)].iter().flatten()),
            ),
        ]);
        let about = About {
            id: if above {
                PAD_ABOVE_ENDS
            } else {
                PAD_BELOW_ENDS
            },
            title: if above {
                "Inside the concrete, pad: its upper bars held beyond the chimney"
            } else {
                "Inside the concrete, pad: its lower bars held beyond the chimney"
            },
            source: SOURCE,
            assumptions: said,
        };
        // (Less of it left the further out.)
        let left = |side: usize, s: f64| {
            (lengths[side].iter())
                .map(|l| l.map(|[on, bent]| [(on - s).max(0.0), bent]))
                .collect()
        };
        Some(self.found(about, |r, k| {
            let states = self.states(k);
            let (h, side, [s, m, v]) = match self.needs_most(&states, above, &left) {
                Err(why) => return r.open = Some(why),
                Ok(None) => {
                    if !states.is_empty() {
                        r.values.push(value("pull in the bar", "F", 0.0, "N"));
                    }
                    return;
                }
                Ok(Some(found)) => found,
            };
            h.into(
                r,
                &bars[side],
                "a bar that is pulled at the chimney's face does not go on beyond it",
            );
            if r.open.is_none() {
                there(r, side, [s, m, v]);
            }
        }))
    }

    /// What is said of the pieces its bars come in.
    fn laps(&self) -> Laps {
        self.of.input.foundation.laps(if self.corner {
            What::BeamBelow
        } else {
            What::BelowAlong
        })
    }

    /// How the bars are held along their laps, wherever those are.
    fn lapped(&self, above: bool) -> Option<MethodResult> {
        let bars = &self.bars[usize::from(above)];
        let laps = self.laps();
        let its = bars.each_ref().map(|b| along_laps(laps, b));
        if its.iter().all(Option::is_none) {
            return None;
        }
        let mut said = self.assumed();
        said.extend(assumed_of_laps(laps, false));
        let about = About {
            id: if above {
                PAD_ABOVE_LAPS
            } else {
                PAD_BELOW_LAPS
            },
            title: if above {
                "Inside the concrete, pad: its upper bars along their laps"
            } else {
                "Inside the concrete, pad: its lower bars along their laps"
            },
            source: SOURCE,
            assumptions: said,
        };
        let has = |side: usize, _| its[side].clone().unwrap_or_default();
        Some(self.found(about, |r, k| {
            let states = self.states(k);
            match self.needs_most(&states, above, &has) {
                Err(why) => r.open = Some(why),
                Ok(None) if states.is_empty() => {}
                Ok(None) => r.values.push(value("pull in the bar", "F", 0.0, "N")),
                Ok(Some((h, side, at))) => {
                    h.lapped(r, &bars[side]);
                    there(r, side, at);
                }
            }
        }))
    }

    /// The bar that needs the most bond in any of `states`, at the chimney's
    /// face and further out as far as a crack at 45° can start that ends in
    /// the pad: the side it is on, and how far beyond the face, the moment
    /// and the shear there. `left`: what the bars of a side have to be held by
    /// so far out.
    #[allow(clippy::type_complexity)]
    fn needs_most(
        &self,
        states: &[Bent],
        above: bool,
        left: &dyn Fn(usize, f64) -> Vec<Option<[f64; 2]>>,
    ) -> Result<Option<(Held, usize, [f64; 3])>, String> {
        let bars = &self.bars[usize::from(above)];
        let sign = if above { -1.0 } else { 1.0 };
        let mut worst: Option<(Held, (usize, [f64; 3]))> = None;
        for b in states {
            let (axis, out, _) = SIDES[b.side];
            let long = self.half[axis] - self.face[axis];
            let far = (long - self.high).max(0.0);
            let wide = strip(self.half, self.face, self.high, axis);
            let concrete = rectangle([wide / 2.0, self.high / 2.0]);
            let own = &bars[b.side];
            let mut all = own.clone();
            all.extend(&self.bars[usize::from(!above)][b.side]);
            // (Further out on the side of a beam its bars have more length into
            // the corner, and its own section stands for the pad's edge.)
            let places = if far > 0.0 && !self.leaves[b.side] {
                PLACES
            } else {
                1
            };
            for i in 0..places {
                let s = far * i as f64 / (PLACES - 1) as f64;
                let [shear, moment] =
                    self.beyond(b.on, &b.up, b.turns, (axis, out), self.face[axis] + s);
                let m = sign * moment;
                if m <= 0.0 {
                    continue;
                }
                let pull = self.pull(b.on, (axis, out), s);
                let by_friction = if above { 0.0 } else { pull * self.high / 2.0 };
                let level = self.level(b.on, (axis, out), s);
                let tied = self.by_beams(b.on, (axis, out), s);
                let mut left = left(b.side, s);
                left.resize(all.len(), None);
                let turned = |more: f64| Load {
                    push: -(pull + tied),
                    first: [level, sign * (m + by_friction + more)],
                };
                let deep = self.deep(above, std::iter::once(b.side));
                let needed = Needed {
                    concrete: &concrete,
                    bars: &all,
                    beyond: &left,
                    load: turned(0.0),
                    sheared: turned(shear.abs() * deep),
                };
                let at = (b.side, [s, m, shear.abs()]);
                self.of.needs(&needed, &mut worst, at)?;
            }
        }
        Ok(worst.map(|(h, (side, at))| (h, side, at)))
    }

    /// From the pressed face to the bars of the other, m; the pad's height
    /// where there are none.
    fn deep(&self, above: bool, sides: impl Iterator<Item = usize>) -> f64 {
        let bars = &self.bars[usize::from(above)];
        sides
            .flat_map(|s| &bars[s])
            .map(|b| self.high / 2.0 + b.at[1].abs())
            .reduce(f64::min)
            .unwrap_or(self.high)
    }

    fn shear(&self) -> MethodResult {
        let mut assumptions = self.assumed();
        assumptions.extend([
            safe(
                "at the chimney's face, over the part as wide as the chimney and the pad's height \
                 on both sides; further out there is less of it",
            ),
            neutral(
                "over the depth to the bars on the side that is pulled (without bars the pad's \
                 height)",
            ),
        ]);
        let about = About {
            id: PAD_SHEAR,
            title: "Inside the concrete, pad: shear beside the chimney",
            source: "equilibrium of what sticks out beyond the chimney's face",
            assumptions,
        };
        self.found(about, |r, k| {
            let states = self.states(k);
            let of = |b: &Bent| {
                let wide = strip(self.half, self.face, self.high, SIDES[b.side].0);
                let deep = self.deep(b.moment < 0.0, std::iter::once(b.side));
                (b.shear.abs() / wide / deep, wide, deep)
            };
            let Some(b) = states.iter().max_by(|a, b| of(a).0.total_cmp(&of(b).0)) else {
                return;
            };
            let (stress, wide, deep) = of(b);
            r.values.extend([
                value("shear over the depth to the bars", "τ", stress, "Pa"),
                value(
                    "shear force, the pad's whole width",
                    "V",
                    b.shear.abs(),
                    "N",
                ),
                value("width that takes it", "b", wide, "m"),
                value("depth to the bars", "d", deep, "m"),
            ]);
            r.notes.push(format!("largest {}", SIDES[b.side].2));
        })
    }

    /// The sections round the chimney: all round it, and those that end at one
    /// or two of the pad's free edges. (One that ends at three is a straight
    /// line across what is left: the shear beside the chimney.)
    fn rounds(&self) -> Vec<Round> {
        let mut out = vec![Round {
            lines: edges(&self.chimney).collect(),
            ends: Vec::new(),
            part: self.chimney.clone(),
        }];
        let free: Vec<usize> = (0..4).filter(|s| !self.leaves[*s]).collect();
        let one = free.iter().map(|s| vec![*s]);
        let two = (free.iter())
            .flat_map(|a| (free.iter().filter(move |b| a < *b)).map(move |b| vec![*a, *b]));
        for ends in one.chain(two) {
            // How far it goes to each side of the chimney's middle.
            let far = [0, 1, 2, 3].map(|s| {
                let (axis, sign, _) = SIDES[s];
                sign * if ends.contains(&s) {
                    self.half[axis]
                } else {
                    self.face[axis]
                }
            });
            let [x, y] = [[far[1], far[0]], [far[3], far[2]]];
            let part = vec![[x[0], y[0]], [x[1], y[0]], [x[1], y[1]], [x[0], y[1]]];
            let lines = edges(&part)
                .filter(|l| !ends.iter().any(|s| self.is_on(l, *s)))
                .collect();
            out.push(Round { lines, ends, part });
        }
        out
    }

    /// The chimney pushed or pulled through the pad.
    fn around(&self) -> MethodResult {
        let weighs = self.of.heavy() * area(&self.chimney) * self.tall;
        let about = About {
            id: PAD_AROUND,
            title: "Inside the concrete, pad: the chimney through it",
            source: "equilibrium round the chimney's face",
            assumptions: vec![
                if self.corner {
                    safe(
                        "the chimney's whole force and moment go into the corner in one section \
                         at its face: all round it, or one that ends at the beams' free edges, \
                         where the force beside the section's middle turns it too; the largest \
                         stress of all of them counts, and nothing of what the ground under it \
                         takes",
                    )
                } else {
                    safe(
                        "the chimney's whole force and moment go into the pad in one section at \
                         its face: all round it, where nothing is taken off for the ground right \
                         under it, or one that ends at the pad's edges, where the force beside the \
                         section's middle turns it too and what holds the pad within it is taken \
                         off if that gives less; the largest stress of all of them counts; that a \
                         cone is wider further out is not counted",
                    )
                },
                neutral(
                    "the moment as a shear that goes straight from side to side round the \
                     chimney, over the depth to the bars on the far side (without bars the pad's \
                     height)",
                ),
                not_safe(super::UPRIGHTS_END),
            ],
        };
        let rounds = self.rounds();
        self.found(about, |r, k| {
            let states = (self.found.methods.iter())
                .filter_map(|m| m.cases.get(k))
                .flat_map(|c| &c.base)
                .map(|on| (on.load, on.leans, Some(on)));
            // (What the leg hands the chimney; its share in a frame is what the
            // footing keeps of it.)
            let own = &self.of.input.loads.cases[k].feet[self.foot];
            let tied = self.of.input.foundation.frame.is_some();
            let states: Vec<_> = states.collect();
            let own = (tied && !states.is_empty()).then_some((*own, [0.0; 2], None));
            let mut worst: Option<([f64; 4], &Round)> = None;
            for (load, leans, on) in states.into_iter().chain(own) {
                let push = -load.force[2];
                let force = if push > 0.0 { push + weighs } else { push };
                let [x, y] = load.moment_at(self.tall);
                // (With the push of the ground uphill on the chimney.)
                let leans = [x + leans[0], y + leans[1]];
                let [x, y] = if leans[0].hypot(leans[1]) > x.hypot(y) {
                    leans
                } else {
                    [x, y]
                };
                let deep = self.deep(force < 0.0, 0..4);
                // (What beams bring is not split up so.)
                let below = on.filter(|_| !self.corner).map(|on| (on, self.up(on)));
                // (Where it presses the more.)
                let sign = if force < 0.0 { -1.0 } else { 1.0 };
                for of in &rounds {
                    let turns = [sign * y, -sign * x];
                    let most = |q: [f64; 3]| {
                        (of.lines.iter().flatten().map(|p| at(q, *p).abs())).fold(0.0, f64::max)
                    };
                    let most = if of.ends.is_empty() {
                        most(along_edges(&self.chimney, force.abs(), turns))
                    } else {
                        let Some(q) = along_lines(&of.lines, force.abs(), turns) else {
                            continue;
                        };
                        let whole = most(q);
                        let less = below.as_ref().and_then(|(on, up)| {
                            let [f, a, b] = self.within(on, up, &of.part, &of.ends);
                            let turns = [y - a, -x - b];
                            along_lines(&of.lines, force - f, turns).map(most)
                        });
                        less.map_or(whole, |l| l.min(whole))
                    };
                    if worst.as_ref().is_none_or(|(w, _)| most / deep > w[0]) {
                        worst = Some(([most / deep, force, x.hypot(y), deep], of));
                    }
                }
            }
            let Some(([stress, force, moment, deep], of)) = worst else {
                return;
            };
            r.values.extend([
                value("shear round the chimney's face", "τ", stress, "Pa"),
                value("the chimney pushes, pulled below 0", "P", force, "N"),
                value("its moment there", "M", moment, "N·m"),
                value("depth to the bars", "d", deep, "m"),
            ]);
            let u = of_all(&of.lines, long);
            let middle = [0, 1]
                .map(|i| of_all(&of.lines, |l| long(l) * f64::midpoint(l[0][i], l[1][i])) / u);
            let beside = middle[0].hypot(middle[1]);
            r.values.extend([
                value("length of the section", "u", u, "m"),
                value("the force beside its middle", "e", beside, "m"),
            ]);
            r.notes.push(match of.ends.as_slice() {
                [] => "largest all round the chimney".into(),
                ends => {
                    let ends: Vec<&str> = ends.iter().map(|s| WAYS[*s]).collect();
                    let whose = if self.corner { "beams' free" } else { "pad's" };
                    format!(
                        "largest in a section that ends at the {whose} edges: {}",
                        ends.join(" and ")
                    )
                }
            });
        })
    }
}

const NO_BASE: &str = "the ground's methods have no answer for this load: what presses on the pad \
                       is not known";

/// What is said of a pad that is the corner of beams.
fn corner() -> [Assumption; 3] {
    [
        safe(
            "what the ends of the beams bring to the corner where they meet is in its \
             sections: on the side a beam leaves its bending, shear, pull and largest twist all at \
             once; beside a beam what of its push and twist is beyond the section, the push spread \
             evenly over the beam's width though more of it goes straight to the chimney",
        ),
        neutral("the bars of the beams that run through the corner are its bars there"),
        not_safe(
            "the pull and the level moment of a beam that runs beside the section go into the \
             corner within its plane; not counted; safe with the beam's links as close in the \
             corner as beside it",
        ),
    ]
}

/// Said where the ground does not hold the pad by itself.
const BY_EDGES: &str = "the weights and the base alone do not hold this load: the rest is put \
                        along the pad's edges";

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} is not {b}");
    }

    /// Round 3 × 2 m 100 kN: 10 kN/m. A moment of 90 kN·m across: the sides
    /// have ∮x² ds = 2·2·1.5² + 2·3³/12 = 13.5 m³, so 10 kN/m at the edge;
    /// beyond x = 0.5 the end has 2 m · (10 + 10) and the sides 2·(1 m · 10 +
    /// 90/13.5·1·1 m) = 73.33 kN.
    #[test]
    fn a_line_load_round_a_pad() {
        let pad = rectangle([1.5, 1.0]);
        let q = along_edges(&pad, 100e3, [90e3, 0.0]);
        near(q[0], 10e3);
        near(q[1] * 1.5, 10e3);
        let [v, m] = on_edges(&pad, |p| at(q, p), |p| p[0] - 0.5);
        near(v, 40e3 + 2.0 * (10e3 + 90e3 / 13.5));
        // The end 1 m away; the sides ∫(10 + 6.667·(0.5 + a))·a da over 1 m.
        let k = 90e3 / 13.5;
        near(m, 40e3 + 2.0 * ((10e3 + 0.5 * k) / 2.0 + k / 3.0));
    }

    /// Round 3 × 2 m the lines give what the edges do; one line alone gives
    /// nothing.
    #[test]
    fn lines_that_close_are_edges() {
        let pad = rectangle([1.5, 1.0]);
        let lines: Vec<[P; 2]> = (0..4).map(|k| [pad[k], pad[(k + 1) % 4]]).collect();
        let (a, b) = (
            along_edges(&pad, 100e3, [90e3, -40e3]),
            along_lines(&lines, 100e3, [90e3, -40e3]).unwrap(),
        );
        (a.iter().zip(b)).for_each(|(a, b)| near(b, *a));
        assert_eq!(
            along_lines(&[[[0.0, 1.0], [2.0, 1.0]]], 1.0, [0.0; 2]),
            None
        );
    }

    /// A published edge column (Dlubal verification example 9962, the column
    /// of the slab example in the Canadian Concrete Design Handbook): 600 ×
    /// 400 mm, 100 mm from the edge, d = 210 mm; the section half of d from the
    /// column's faces ends at the edge: 2 · 805 + 610 = 2220 mm. 333.56 kN,
    /// 113.1 mm beside its middle; of the moment about that, 129.89 kN·m, 0.434
    /// as shear. Printed there: 1.209 MPa, where the section's upright sides
    /// are lines as here (1.192 with their own height).
    #[test]
    fn an_edge_column_as_published() {
        let (edge, inner, half) = (-0.4, 0.405, 0.305);
        let lines = [
            [[edge, half], [inner, half]],
            [[inner, half], [inner, -half]],
            [[inner, -half], [edge, -half]],
        ];
        let (force, d) = (333.56e3, 0.21);
        let u = of_all(&lines, long);
        near(u, 2.22);
        let middle = of_all(&lines, |l| long(l) * f64::midpoint(l[0][0], l[1][0])) / u;
        assert!((middle - 0.1131).abs() < 5e-5, "{middle}");
        let turns = [force * middle + 0.434 * 129.89e3, 0.0];
        let q = along_lines(&lines, force, turns).unwrap();
        let most = lines
            .iter()
            .flatten()
            .map(|p| at(q, *p))
            .fold(0.0, f64::max);
        assert!((most / d - 1.209e6).abs() < 1e3, "{}", most / d);
    }
}
