// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The worst body in a section, by a fixed grid: nothing is drawn by chance.
//!
//! Three shares make a round body: where it begins, where it ends, how deep
//! it goes between. All combinations of a grid are calculated, then the same
//! cut off at the underside of each layer. Round the lowest few that lie
//! apart the grid is halved until the factor hardly changes, and the corners
//! of the lowest body are moved while its factor falls.
//!
//! A body without an answer is counted with its reason. For a round one
//! Bishop's formula, which asks for less, often gives a number all the same:
//! the lowest of these is kept, for it can be lower than the lowest answer.

use serde::Serialize;

use super::section::{Section, Stands};
use super::slices::{Pull, Slice, Solved, Solver, Unsolved};

/// Straight pieces of a round base and slices of a body while looking, and of
/// the lowest at the end.
const COARSE: usize = 12;
pub const FINE: usize = 24;
/// Corners that are moved at the end.
const CORNERS: usize = 13;
/// So often at most, each time as the ground cracked before.
const ROUNDS: usize = 6;
/// The deepest a body is between its ends, of the distance between them.
const DEEPEST: f64 = 0.5;

/// How fine is looked.
#[derive(Debug, Clone, Copy)]
pub struct Grid {
    /// Steps of where it begins, and of where it ends.
    pub ends: usize,
    /// Steps of how deep it goes.
    pub deep: usize,
    /// How many of the lowest that lie apart are looked at closer.
    pub apart: usize,
    /// Halved until the factor changes by less, of itself.
    pub until: f64,
    /// Of how many of them the corners are moved at the end.
    pub moved: usize,
}

/// The grid used.
pub const USED: Grid = Grid {
    ends: 24,
    deep: 12,
    apart: 6,
    until: 0.005,
    moved: 6,
};

/// The grid for a first look along a strip: which of many are worth more.
pub const GLANCE: Grid = Grid {
    ends: 8,
    deep: 4,
    apart: 1,
    until: 0.05,
    moved: 1,
};

/// A round body: shares from 0 to 1.
pub type Place = [f64; 3];

/// What is looked through.
#[derive(Debug, Clone, Copy)]
pub struct Look<'a> {
    pub section: &'a Section,
    /// Where bodies begin and end: from the nearest to the farthest, m.
    pub begins: [f64; 2],
    pub ends: [f64; 2],
    /// The lowest a body goes, m.
    pub lowest: f64,
    pub stands: &'a [Stands],
    /// The one it has to hold (none: any body counts).
    pub holds: Option<usize>,
    /// The layer under which bodies begin and end, and stay: what lies above
    /// it holds nothing, weighs, and is cut upright at both ends (none: they
    /// begin and end at the surface).
    pub under: Option<usize>,
    /// What slides has to begin no farther than here, m: a body that cracks
    /// farther down begins at its crack (none: anywhere).
    pub before: Option<f64>,
    pub pull: Pull,
}

/// How far below [`Look::under`] a base stays, m: along it the ground above
/// would count.
const BELOW: f64 = 1e-3;

/// How many bodies were looked at, and how many without an answer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Tally {
    /// All.
    pub bodies: usize,
    /// Without an answer, in the order of [`Unsolved`].
    pub unsolved: [usize; 5],
}

impl Tally {
    /// How many are without an answer for the reason `why`.
    pub fn of(&self, why: Unsolved) -> usize {
        self.unsolved[why as usize]
    }

    /// How many are without an answer that could have one.
    pub fn open(&self) -> usize {
        self.unsolved.iter().sum::<usize>() - self.of(Unsolved::Rests)
    }

    pub(super) fn and(&mut self, o: &Self) {
        self.bodies += o.bodies;
        for (a, b) in self.unsolved.iter_mut().zip(o.unsolved) {
            *a += b;
        }
    }
}

/// The worst body.
#[derive(Debug, Clone)]
pub struct Worst {
    pub solved: Solved,
    /// Its base, uphill first.
    pub base: Vec<[f64; 2]>,
    /// The layer it is cut off under (none: round).
    pub along: Option<usize>,
    /// Bishop's factor of the round body.
    pub bishop: Option<f64>,
    /// The lowest on the first grid, before the last halving, before the
    /// corners were moved.
    pub steps: [f64; 3],
    /// Its neighbours on the last grid: with an answer, and without.
    pub beside: [usize; 2],
    /// Whether it lies at the farthest beginning or end looked at.
    pub at_edge: bool,
}

/// A round body without an answer, by Bishop's formula.
#[derive(Debug, Clone)]
pub struct Doubt {
    pub factor: f64,
    pub base: Vec<[f64; 2]>,
}

/// What a search finds.
#[derive(Debug, Clone, Default)]
pub struct Found {
    /// The lowest with an answer; none: there is no such body.
    pub worst: Option<Worst>,
    /// The lowest by Bishop's formula of those without one.
    pub doubt: Option<Doubt>,
    pub tally: Tally,
}

/// What is reused from body to body.
#[derive(Default)]
pub struct Room {
    base: Vec<[f64; 2]>,
    arc: Vec<[f64; 2]>,
    cuts: Vec<f64>,
    slices: Vec<Slice>,
    solver: Solver,
    /// [`FINE`], not [`COARSE`].
    fine: bool,
}

impl Room {
    fn pieces(&self) -> usize {
        if self.fine { FINE } else { COARSE }
    }
}

impl Look<'_> {
    /// How high bodies begin and end at `s`, m.
    fn top(&self, s: f64) -> f64 {
        let sec = self.section;
        (self.under).map_or_else(|| sec.surface(s), |l| sec.under(l, s))
    }

    /// The base of a body, uphill first, and the middle of its circle; false:
    /// there is no such body.
    fn base(&self, at: Place, along: Option<usize>, room: &mut Room) -> Option<[f64; 2]> {
        // (Closer together near the foundation than far from it.)
        let far = |r: [f64; 2], t: f64| r[0] + (r[1] - r[0]) * t * (0.25 + 0.75 * t);
        let (s0, s1) = (far(self.begins, at[0]), far(self.ends, at[1]));
        if s1 - s0 < 0.5 {
            return None;
        }
        let (z0, z1) = (self.top(s0), self.top(s1));
        let chord = (s1 - s0).hypot(z1 - z0);
        let deep = chord * (0.01 + (DEEPEST - 0.01) * at[2] * (0.3 + 0.7 * at[2]));
        let r = (chord * chord / 4.0 + deep * deep) / (2.0 * deep);
        let way = [(z0 - z1) / chord, (s1 - s0) / chord];
        let mid = [
            (s0 + s1) / 2.0 + way[0] * (r - deep),
            (z0 + z1) / 2.0 + way[1] * (r - deep),
        ];
        if s0 < mid[0] - r || s1 > mid[0] + r || z0.max(z1) > mid[1] {
            return None;
        }
        let (a0, a1) = (
            (s0 - mid[0]).atan2(mid[1] - z0),
            (s1 - mid[0]).atan2(mid[1] - z1),
        );
        room.arc.clear();
        room.arc.push([s0, z0]);
        for i in 1..room.pieces() {
            let a = a0 + (a1 - a0) * i as f64 / room.pieces() as f64;
            room.arc.push([mid[0] + r * a.sin(), mid[1] - r * a.cos()]);
        }
        room.arc.push([s1, z1]);
        std::mem::swap(&mut room.base, &mut room.arc);
        if let Some(l) = along {
            self.cut_off(l, room)?;
        }
        (room.base.iter().all(|p| p[1] >= self.lowest)).then_some(mid)
    }

    /// The base no deeper than the underside of `layer`; none: it does not
    /// reach there.
    fn cut_off(&self, layer: usize, room: &mut Room) -> Option<()> {
        let sec = self.section;
        std::mem::swap(&mut room.base, &mut room.arc);
        room.base.clear();
        let under = |s: f64| sec.under(layer, s);
        let mut cut = false;
        for w in room.arc.windows(2) {
            let ([a, b], [oa, ob]) = (
                [w[0], w[1]],
                [w[0][1] - under(w[0][0]), w[1][1] - under(w[1][0])],
            );
            room.base.push([a[0], a[1].max(under(a[0]))]);
            if (oa > 0.0) != (ob > 0.0) {
                let s = a[0] + (b[0] - a[0]) * oa / (oa - ob);
                if s - a[0] > 1e-3 && b[0] - s > 1e-3 {
                    room.base.push([s, under(s)]);
                }
            }
            if ob <= 0.0 {
                cut = true;
                room.base.extend(
                    (sec.at.iter())
                        .filter(|k| k.s > a[0] + 1e-3 && k.s < b[0] - 1e-3 && oa <= 0.0)
                        .map(|k| [k.s, k.under[layer]]),
                );
            }
        }
        room.base.push(room.arc[room.arc.len() - 1]);
        cut.then_some(())
    }

    /// The body above the base in `room`; none: not one that counts.
    fn solve(&self, room: &mut Room) -> Option<Result<Solved, Unsolved>> {
        let (first, last) = (room.base[0][0], room.base[room.base.len() - 1][0]);
        if let Some(f) = self.holds.map(|k| self.stands[k])
            && (first > f.from || last < f.to)
        {
            return None;
        }
        let pieces = room.pieces() as f64;
        let Room {
            base,
            cuts,
            slices,
            solver,
            ..
        } = room;
        if !self.section.cut(base, pieces, self.stands, cuts, slices) || slices.len() < 3 {
            return None;
        }
        let above = |k: &Slice| k.z > self.top(k.s) - BELOW;
        if self.under.is_some() && slices.iter().any(above) {
            return None;
        }
        let solved = solver.spencer(slices, self.pull);
        if let (Ok(s), Some(before)) = (&solved, self.before)
            && slices[s.from].s - slices[s.from].half > before
        {
            return None;
        }
        Some(solved)
    }

    /// One body.
    pub fn body(
        &self,
        at: Place,
        along: Option<usize>,
        room: &mut Room,
    ) -> Option<Result<Solved, Unsolved>> {
        if at.iter().any(|v| !(-1e-9..=1.0 + 1e-9).contains(v)) {
            return None;
        }
        self.base(at, along, room)?;
        self.solve(room)
    }

    /// Bishop's factor of the round body whose base is in `room`.
    fn by_bishop(&self, about: [f64; 2], room: &mut Room) -> Option<f64> {
        let pieces = room.pieces() as f64;
        let Room {
            base, cuts, slices, ..
        } = room;
        (self.section.cut(base, pieces, self.stands, cuts, slices))
            .then(|| Solver::bishop(slices, about))
            .flatten()
    }

    /// A body of the search: its factor, or it is counted in `out`.
    fn look(
        &self,
        at: Place,
        along: Option<usize>,
        room: &mut Room,
        out: &mut Found,
    ) -> Option<f64> {
        let r = self.body(at, along, room)?;
        out.tally.bodies += 1;
        let why = match r {
            Ok(s) => return Some(s.factor),
            Err(why) => why,
        };
        out.tally.unsolved[why as usize] += 1;
        if along.is_none()
            && why != Unsolved::Rests
            && let Some(about) = self.base(at, along, room)
            && let Some(factor) = self.by_bishop(about, room)
            && out.doubt.as_ref().is_none_or(|d| factor < d.factor)
        {
            out.doubt = Some(Doubt {
                factor,
                base: room.base.clone(),
            });
        }
        None
    }

    /// The worst round body, or the worst cut off under layer `along`. `go`:
    /// asked now and then; false stops, and what was found so far is given.
    pub fn worst(
        &self,
        grid: &Grid,
        along: Option<usize>,
        room: &mut Room,
        go: &dyn Fn() -> bool,
    ) -> Found {
        (room.fine, room.solver) = (false, Solver::default());
        let mut out = Found::default();
        let steps = [grid.ends, grid.ends, grid.deep].map(|n| 1.0 / n as f64);
        let mut found: Vec<(Place, f64)> = Vec::new();
        'all: for i in 0..=grid.ends {
            for j in 0..=grid.ends {
                if !go() {
                    break 'all;
                }
                for k in 0..=grid.deep {
                    let at = [
                        i as f64 * steps[0],
                        j as f64 * steps[1],
                        k as f64 * steps[2],
                    ];
                    if let Some(s) = self.look(at, along, room, &mut out) {
                        found.push((at, s));
                    }
                }
            }
        }
        let top = lowest(found, steps, grid.apart);
        let Some(first) = top.first().map(|t| t.1) else {
            return out;
        };
        // Round each of the lowest by itself, else all end in one valley.
        let mut ends: Vec<Way> = Vec::new();
        for start in top {
            let mut way = Way {
                at: start,
                before: start.1,
                steps,
            };
            for round in 0..10 {
                if !go() {
                    break;
                }
                way.steps = way.steps.map(|v| v / 2.0);
                way.before = way.at.1;
                let from = way.at.0;
                for i in 0..125 {
                    let by = [i % 5, i / 5 % 5, i / 25].map(|v| f64::from(v) - 2.0);
                    if by == [0.0; 3] {
                        continue;
                    }
                    let p = [0, 1, 2].map(|d| from[d] + by[d] * way.steps[d]);
                    if let Some(s) = self.look(p, along, room, &mut out)
                        && s < way.at.1
                    {
                        way.at = (p, s);
                    }
                }
                if round > 1 && way.before - way.at.1 < grid.until * way.at.1 {
                    break;
                }
            }
            if ends.iter().all(|e| e.at.0 != way.at.0) {
                ends.push(way);
            }
        }
        ends.sort_by(|a, b| a.at.1.total_cmp(&b.at.1));
        // (Of bodies that lie apart another than the lowest can fall farthest.)
        for end in ends.iter().take(grid.moved) {
            if !go() {
                break;
            }
            // (With finer slices the ground can crack elsewhere, and have no
            // answer: then the one it was found with stands.)
            let Some(mut w) = [true, false].into_iter().find_map(|fine| {
                room.fine = fine;
                self.at(end.at.0, along, end.steps, room)
            }) else {
                continue;
            };
            w.steps = [first, end.before, w.solved.factor];
            // (Then with its corners where the ground behind a crack is.)
            for _ in 0..ROUNDS {
                let was = w.solved.factor;
                self.moved(&mut w, room, &mut out.tally);
                if w.solved.factor > was * (1.0 - 1e-4) {
                    break;
                }
            }
            if (out.worst.as_ref()).is_none_or(|o| w.solved.factor < o.solved.factor) {
                out.worst = Some(w);
            }
        }
        out
    }

    /// The body at `place` with the finer slices, and how many beside it on the
    /// grid have an answer.
    fn at(
        &self,
        place: Place,
        along: Option<usize>,
        steps: [f64; 3],
        room: &mut Room,
    ) -> Option<Worst> {
        let mut beside = [0, 0];
        for d in 0..3 {
            for by in [-1.0, 1.0] {
                let mut p = place;
                p[d] += by * steps[d];
                if let Some(r) = self.body(p, along, room) {
                    beside[usize::from(r.is_err())] += 1;
                }
            }
        }
        let mid = self.base(place, along, room)?;
        let solved = self.solve(room)?.ok()?;
        Some(Worst {
            solved,
            base: room.base.clone(),
            along,
            bishop: (along.is_none())
                .then(|| self.by_bishop(mid, room))
                .flatten(),
            steps: [solved.factor; 3],
            beside,
            at_edge: place[0] > 1.0 - 1e-6 || place[1] > 1.0 - 1e-6,
        })
    }

    /// Moves the corners of the base while the factor falls.
    fn moved(&self, w: &mut Worst, room: &mut Room, tally: &mut Tally) {
        let (first, last) = (w.base[0][0], w.base[w.base.len() - 1][0]);
        let on = |s: f64| {
            let k = w
                .base
                .partition_point(|p| p[0] < s)
                .clamp(1, w.base.len() - 1);
            let (a, b) = (w.base[k - 1], w.base[k]);
            a[1] + (b[1] - a[1]) * ((s - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0)
        };
        // Where the base bends most, and between.
        let evenly =
            |a: f64, b: f64, n: usize| (0..n).map(move |i| a + (b - a) * i as f64 / (n - 1) as f64);
        // (What lies uphill of a crack does not matter: one piece.)
        room.base.clone_from(&w.base);
        let crack = match self.solve(room) {
            Some(Ok(s)) if s.from > 0 => room.slices.get(s.from).map(|k| k.s - k.half),
            _ => None,
        }
        .filter(|c| *c > first + 0.1 * (last - first));
        let uphill = [first].into_iter().filter(|_| crack.is_some());
        let from = crack.unwrap_or(first);
        let mut at: Vec<[f64; 2]> = if w.along.is_some() {
            (uphill.chain(crack))
                .map(|s| [s, on(s)])
                .chain((corners_of(&w.base).into_iter()).filter(|p| crack.is_none_or(|c| p[0] > c)))
                .collect()
        } else {
            uphill
                .chain(evenly(from, last, CORNERS))
                .map(|s| [s, on(s)])
                .collect()
        };
        let ends = [self.begins, self.ends].map(|[a, b]| [a.min(b), a.max(b)]);
        let factor = |c: &[[f64; 2]], room: &mut Room| -> Option<Result<Solved, Unsolved>> {
            let slope = |w: &[[f64; 2]]| (w[1][1] - w[0][1]) / (w[1][0] - w[0][0]);
            let n = c.len() - 1;
            let inside = |s: f64, r: [f64; 2]| s >= r[0] && s <= r[1];
            if c.windows(2).any(|w| w[1][0] - w[0][0] < 0.05)
                || c.windows(3).any(|w| slope(&w[1..]) < slope(&w[..2]) - 1e-6)
                || !inside(c[0][0], ends[0])
                || !inside(c[n][0], ends[1])
                || c.iter().any(|p| p[1] < self.lowest)
            {
                return None;
            }
            room.base.clear();
            room.base.extend_from_slice(c);
            self.solve(room)
        };
        let Some(Ok(mut best)) = factor(&at, room) else {
            return;
        };
        let mut step = (last - first) / 20.0;
        let mut beside = [0, 0];
        while step > (last - first) / 1000.0 {
            let mut any = false;
            beside = [0, 0];
            for i in 0..at.len() {
                for d in 0..8 {
                    let (up, on) = (f64::from(d) * std::f64::consts::FRAC_PI_4).sin_cos();
                    let mut n = at.clone();
                    n[i] = [n[i][0] + step * on, n[i][1] + step * up];
                    if i == 0 || i + 1 == at.len() {
                        n[i][1] = self.top(n[i][0]);
                    }
                    let Some(r) = factor(&n, room) else { continue };
                    tally.bodies += 1;
                    beside[usize::from(r.is_err())] += 1;
                    match r {
                        Ok(f) if f.factor < best.factor * (1.0 - 1e-5) => {
                            (best, at, any) = (f, n, true);
                        }
                        Ok(_) => {}
                        Err(why) => tally.unsolved[why as usize] += 1,
                    }
                }
            }
            if !any {
                step /= 2.0;
            }
        }
        if best.factor < w.solved.factor {
            (w.solved, w.base, w.bishop, w.beside) = (best, at, None, beside);
        }
    }
}

/// The way down from one of the lowest on the first grid.
struct Way {
    /// Where it is, and the factor there.
    at: (Place, f64),
    /// The factor before the last halving.
    before: f64,
    /// Of the grid now.
    steps: [f64; 3],
}

/// The corners of a base that is partly straight, with a few between.
fn corners_of(base: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let n = base.len() - 1;
    let long = base[n][0] - base[0][0];
    let mut out = vec![base[0]];
    for i in 1..n {
        let last = out[out.len() - 1];
        let slope = |a: [f64; 2], b: [f64; 2]| ((b[1] - a[1]) / (b[0] - a[0])).atan();
        let bends = slope(base[i], base[i + 1]) - slope(base[i - 1], base[i]) > 0.15;
        if bends || base[i][0] - last[0] > long / 12.0 {
            out.push(base[i]);
        }
    }
    out.push(base[n]);
    out
}

/// The lowest few of `all` that lie apart.
fn lowest(mut all: Vec<(Place, f64)>, steps: [f64; 3], few: usize) -> Vec<(Place, f64)> {
    all.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut out: Vec<(Place, f64)> = Vec::new();
    for x in all {
        if out.len() == few {
            break;
        }
        if out
            .iter()
            .all(|o| (0..3).any(|d| (o.0[d] - x.0[d]).abs() > 1.5 * steps[d]))
        {
            out.push(x);
        }
    }
    out
}
