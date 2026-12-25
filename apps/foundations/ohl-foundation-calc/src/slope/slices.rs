// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! One body of ground cut into upright slices, and how many times stronger
//! the ground is than it needs: E. Spencer, *Géotechnique* 17, 1967, with one
//! inclination of the forces between all slices, forces and moments in
//! equilibrium. Beside it A. W. Bishop's simplified formula for round bodies.
//!
//! Along the way the body slides (`s`) and up (`z`), all per metre across.

use ohl_foundation_model::units::WATER;
use serde::Serialize;

/// The least divisor of a slice's force: near 0 the force on a steep base has
/// no bound.
const LEAST_DIVISOR: f64 = 0.2;
/// How exact the equilibrium is, of the body's weight.
const EXACT: f64 = 1e-7;
/// The largest share of a body's base that may hold nothing.
const MOST_OFF: f64 = 0.25;
/// What pushes a body forwards, of its weight, where it is said to rest.
const RESTS: f64 = 1e-3;
/// How far the line of thrust may leave the body, times its height there.
const MOST_OUTSIDE: f64 = 1.0;

/// A slice.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Slice {
    /// The middle of its base, m.
    pub s: f64,
    /// Its height there, m.
    pub z: f64,
    /// Half its width, m.
    pub half: f64,
    /// Its base's slope down the way the body slides: sine.
    pub sin: f64,
    /// And cosine.
    pub cos: f64,
    /// Its height, m, at its upper end.
    pub height: f64,
    /// All that presses down, N/m.
    pub down: f64,
    /// All that pushes the way the body slides, N/m, at the middle of its
    /// base.
    pub push: f64,
    /// Moment about the middle of its base, N·m/m, positive as the body turns
    /// when it slides: its base forward, its top back. A push above its base
    /// is less than 0.
    pub turn: f64,
    /// The pressure of the water on its base, Pa.
    pub water: f64,
    /// Cohesion on its base, Pa.
    pub cohesion: f64,
    /// Tangent of the friction angle there.
    pub friction: f64,
    /// Something stands on it.
    pub loaded: bool,
}

impl Slice {
    fn long(&self) -> f64 {
        2.0 * self.half / self.cos
    }
}

/// Why a body has no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Unsolved {
    /// No strength and inclination were found at which it is in equilibrium.
    NoEquilibrium,
    /// The base of a slice stands too steep against the forces beside it.
    TooSteep,
    /// Too much of its base would have to pull.
    Pulls,
    /// The forces between its slices act far outside it.
    Outside,
    /// It has one: it rests by itself, even on a base that holds nothing.
    Rests,
}

/// What is taken for ground that would have to pull.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pull {
    /// It pulls as its cohesion lets it: as published examples do.
    #[cfg(test)]
    Counted,
    /// It cracks from the surface down, and the crack is full of water.
    CracksFull,
}

impl Pull {
    #[cfg(test)]
    fn cracks(self) -> bool {
        self != Self::Counted
    }

    #[cfg(not(test))]
    fn cracks(self) -> bool {
        true
    }
}

/// What a body comes to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Solved {
    /// How many times stronger the ground is than the body needs.
    pub factor: f64,
    /// The slope of the forces between the slices, rad.
    pub inclination: f64,
    /// The first slice behind the crack (0: there is none).
    pub from: usize,
    /// The share of the base that holds nothing.
    pub off: f64,
}

/// The force the slices beside it hold a slice with, and its divisor.
fn held(k: &Slice, on: bool, factor: f64, [sin, cos]: [f64; 2]) -> (f64, f64) {
    // Cosine and sine of the base's slope less the inclination.
    let c = k.cos * cos + k.sin * sin;
    let s = k.sin * cos - k.cos * sin;
    let on = f64::from(u8::from(on));
    let (cohesion, friction) = (on * k.cohesion / factor, on * k.friction / factor);
    let divisor = c + s * friction;
    let drives = k.down * k.sin + k.push * k.cos;
    let presses = k.down * k.cos - k.push * k.sin - k.water * k.long();
    (
        (drives - cohesion * k.long() - presses * friction) / divisor,
        divisor,
    )
}

/// Whether an upright cut between two of `all` slices has to carry more across
/// than the whole strength of the ground, the largest `cohesion` and
/// `friction` there: the body then holds together as no ground does, which
/// comes from the one inclination for all cuts. (`all`: as they were before
/// they were solved.)
pub fn beyond(all: &mut [Slice], solved: &Solved, [cohesion, friction]: [f64; 2]) -> bool {
    let mut solver = Solver {
        last: Some([solved.factor, solved.inclination]),
        ..Solver::default()
    };
    let Ok(again) = solver.spencer(all, Pull::CracksFull) else {
        return false;
    };
    // (With coarser slices, or another answer.)
    if (again.factor / solved.factor - 1.0).abs() > 0.01 {
        return false;
    }
    let at = [again.inclination.sin(), again.inclination.cos()];
    let of = &all[again.from..];
    let mut force = 0.0_f64;
    (of.windows(2).zip(&solver.off)).any(|(w, off)| {
        force += held(&w[0], !off, again.factor, at).0;
        let pushes = force.max(0.0);
        // (A foundation carries it.)
        let inside = w[0].loaded && w[1].loaded;
        !inside && pushes * at[0].abs() > pushes * at[1] * friction + cohesion * w[1].height
    })
}

/// Whether nothing pushes the body forwards: neither its weight on its base
/// nor what acts on it.
fn rests(all: &[Slice]) -> bool {
    let sum = |of: fn(&Slice) -> f64| all.iter().map(of).sum::<f64>();
    let drives = sum(|k| k.down * k.sin / k.cos + k.push);
    drives <= RESTS * sum(|k| k.down.abs())
}

/// The sums over the slices, with what they change by with the factor and with
/// the inclination.
#[derive(Default)]
struct Sums {
    force: f64,
    moment: f64,
    force_by: [f64; 2],
    moment_by: [f64; 2],
    steep: bool,
}

/// Where the search for the equilibrium starts.
const START: [f64; 2] = [1.2, 0.2];

/// A body being solved: reused, so that nothing is allocated for each.
#[derive(Debug, Default)]
pub struct Solver {
    off: Vec<bool>,
    /// What the last body came to: the next is one beside it as a rule.
    last: Option<[f64; 2]>,
}

impl Solver {
    fn sums(&self, all: &[Slice], [factor, lean]: [f64; 2], about: [f64; 2]) -> Sums {
        let (sin, cos) = lean.sin_cos();
        let mut out = Sums::default();
        for (k, off) in all.iter().zip(&self.off) {
            let on = f64::from(u8::from(!off));
            let (c, s) = (k.cos * cos + k.sin * sin, k.sin * cos - k.cos * sin);
            let friction = on * k.friction / factor;
            let presses = k.down * k.cos - k.push * k.sin - k.water * k.long();
            let grips = on * k.cohesion * k.long() / factor + presses * friction;
            let divisor = c + s * friction;
            let q = (k.down * k.sin + k.push * k.cos - grips) / divisor;
            // By the factor, and by the inclination.
            let by = [
                (grips + q * s * friction) / (factor * divisor),
                -q * (s - c * friction) / divisor,
            ];
            let (x, z) = (k.s - about[0], k.z - about[1]);
            let arm = x * sin + z * cos;
            out.steep |= divisor < LEAST_DIVISOR;
            out.force += q;
            out.moment += q * arm - k.turn;
            for (sum, v) in out.force_by.iter_mut().zip(by) {
                *sum += v;
            }
            out.moment_by[0] += by[0] * arm;
            out.moment_by[1] += by[1] * arm + q * (x * cos - z * sin);
        }
        out
    }

    /// The factor and the inclination at which forces and moments are in
    /// equilibrium, by Newton's method, and whether a base stands too steep.
    fn equilibrium(&self, all: &[Slice], start: [f64; 2]) -> Option<([f64; 2], bool)> {
        let n = all.len() as f64;
        let about = [
            all.iter().map(|k| k.s).sum::<f64>() / n,
            all.iter().map(|k| k.z).fold(f64::MIN, f64::max),
        ];
        let weight: f64 = all.iter().map(|k| k.down.abs() + k.push.abs()).sum();
        let long: f64 = all.iter().map(Slice::long).sum();
        let [mut factor, mut lean] = start;
        for _ in 0..40 {
            let at = self.sums(all, [factor, lean], about);
            if at.force.abs() < EXACT * weight && at.moment.abs() < EXACT * weight * long {
                return Some(([factor, lean], at.steep));
            }
            let ([a, b], [c, d]) = (at.force_by, at.moment_by);
            let det = a * d - b * c;
            if !(det.is_finite() && det != 0.0) {
                break;
            }
            let more = (b * at.moment - d * at.force) / det;
            let turn = (c * at.force - a * at.moment) / det;
            factor = (factor + more.clamp(-0.5 * factor, factor.max(0.5))).clamp(0.01, 1e3);
            lean = (lean + turn.clamp(-0.3, 0.3)).clamp(-1.3, 1.3);
        }
        None
    }

    /// The same from other starts where that finds none, or one that stands too
    /// steep somewhere: whether that one does.
    fn found(&self, all: &[Slice], start: [f64; 2]) -> Result<([f64; 2], bool), Unsolved> {
        let mut steep = None;
        for from in [start, START, [0.6, 0.0], [3.0, 0.5]] {
            match self.equilibrium(all, from) {
                Some((found, false)) => return Ok((found, false)),
                Some(other) => steep = steep.or(Some(other)),
                None => {}
            }
        }
        steep.ok_or_else(|| match rests(all) {
            true => Unsolved::Rests,
            false => Unsolved::NoEquilibrium,
        })
    }

    /// Spencer's answer for the body of `all` slices, uphill first. Ground
    /// that would have to pull at the head cracks and falls away (`pull`); a
    /// base elsewhere that would, holds nothing.
    pub fn spencer(&mut self, all: &mut [Slice], pull: Pull) -> Result<Solved, Unsolved> {
        // (A moment on it can turn it all the same.)
        if all.iter().all(|k| k.turn == 0.0) && rests(all) {
            return Err(Unsolved::Rests);
        }
        let mut from = 0;
        let mut start = self.last.unwrap_or(START);
        self.off.clear();
        self.off.resize(all.len(), false);
        let whole: f64 = all.iter().map(Slice::long).sum();
        // (What stood on the slice behind the crack before the water in it.)
        let mut dry = all.first().copied();
        for _ in 0..12 {
            let of = &all[from..];
            let (found, steep) = self.found(of, start)?;
            let at = [found[1].sin(), found[1].cos()];
            // Where the ground pulls hardest between two slices. (Under a
            // foundation it is the foundation that pulls, which it can.)
            let (mut force, mut least, mut crack) = (0.0, 0.0, 0);
            let mut most = 0.0_f64;
            for (i, (k, off)) in of.iter().zip(&self.off).enumerate() {
                force += held(k, !off, found[0], at).0;
                most = most.max(force);
                let inside = k.loaded && of.get(i + 1).is_some_and(|k| k.loaded);
                if force < least && !inside {
                    (least, crack) = (force, i + 1);
                }
            }
            if pull.cracks() && least < -1e-4 * most.max(1.0) && crack + 1 < of.len() {
                if of[..crack].iter().any(|k| k.loaded) {
                    return Err(Unsolved::Pulls);
                }
                if let Some(k) = dry {
                    all[from] = k;
                }
                from += crack;
                dry = Some(all[from]);
                let k = &mut all[from];
                let deep = k.height;
                let push = 0.5 * WATER.si() * deep * deep;
                // (It stands on the base at the slice's upper end.)
                k.turn -= push * (deep / 3.0 + k.half * k.sin / k.cos);
                k.push += push;
                self.off.clear();
                self.off.resize(all.len() - from, false);
                start = found;
                continue;
            }
            // (Too steep only counts once the head has cracked.)
            if steep {
                return Err(Unsolved::TooSteep);
            }
            let mut more = false;
            let mut without = 0.0;
            for (k, off) in of.iter().zip(&mut self.off) {
                let (q, _) = held(k, !*off, found[0], at);
                let s = k.sin * at[1] - k.cos * at[0];
                let presses = k.down * k.cos - k.push * k.sin - k.water * k.long() + q * s;
                if pull.cracks() && !*off && presses < -1e-6 * k.down.abs().max(1.0) {
                    (*off, more) = (true, true);
                }
                without += if *off { k.long() } else { 0.0 };
            }
            if without > MOST_OFF * whole {
                return Err(Unsolved::Pulls);
            }
            if more {
                start = found;
                continue;
            }
            if pull.cracks() && self.outside(of, found, at, most) > MOST_OUTSIDE {
                return Err(Unsolved::Outside);
            }
            self.last = Some(found);
            return Ok(Solved {
                factor: found[0],
                inclination: found[1],
                from,
                off: without / whole,
            });
        }
        Err(Unsolved::Pulls)
    }

    /// How far the forces between the slices act above or below the body at
    /// most, times its height there; where they are small it says nothing.
    fn outside(&self, of: &[Slice], found: [f64; 2], at: [f64; 2], most: f64) -> f64 {
        let (mut force, mut moment, mut out) = (0.0, 0.0, 0.0_f64);
        for (i, (k, off)) in of.iter().zip(&self.off).enumerate() {
            let q = held(k, !off, found[0], at).0;
            force += q;
            moment += q * (k.s * at[0] + k.z * at[1]) - k.turn;
            let Some(next) = of.get(i + 1) else { break };
            if force.abs() < 0.1 * most || next.height <= 0.0 {
                continue;
            }
            let up = next.half * next.sin / next.cos;
            let z = (moment / force - (next.s - next.half) * at[0]) / at[1] - (next.z + up);
            out = out.max(-z / next.height).max(z / next.height - 1.0);
        }
        out
    }

    /// Bishop's simplified formula about the middle `about` of a round body;
    /// none: it has no answer.
    pub fn bishop(all: &[Slice], about: [f64; 2]) -> Option<f64> {
        let mut factor = 1.0;
        for _ in 0..200 {
            let (mut holds, mut drives) = (0.0, 0.0);
            for k in all {
                let wide = 2.0 * k.half;
                let divisor = k.cos + k.sin * k.friction / factor;
                if divisor < LEAST_DIVISOR {
                    return None;
                }
                let r = (k.s - about[0]).hypot(k.z - about[1]);
                let grips = k.cohesion * wide + (k.down - k.water * wide) * k.friction;
                holds += r * grips / divisor;
                drives += k.down * (about[0] - k.s) + k.push * (about[1] - k.z) + k.turn;
            }
            // (It turns with its base forward: what lies uphill of the middle
            // drives.)
            let next = holds / drives;
            if !(next.is_finite() && next > 0.0) {
                return None;
            }
            if (next - factor).abs() < 1e-7 * next {
                return Some(next);
            }
            factor = next;
        }
        None
    }
}
