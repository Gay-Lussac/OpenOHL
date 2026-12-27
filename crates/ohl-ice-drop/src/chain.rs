// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Point masses joined by straight bars: where they hang at rest, and how
//! they move once let go. Nothing here knows of a line.
//!
//! One thread, and in the time loop only additions, multiplications,
//! divisions and square roots: the same input gives the same result to the
//! last digit, whatever the number of cores.

use ohl_core::budget::{Budget, Stop};

use crate::law::Law;

/// A place or a vector, m or N: east, north, up.
pub type V3 = [f64; 3];

/// The steps between two looks at the energy and the time limit.
const LOOK: u64 = 8;

/// Newton steps at most to the place at rest.
const REST_STEPS: usize = 400;

pub(crate) fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn norm(a: V3) -> f64 {
    dot(a, a).sqrt()
}

/// A point mass.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// Where it is, m.
    pub at: V3,
    /// Its mass, kg (not used where it is held).
    pub mass: f64,
    /// The steady force on it, N: its weight, the wind, what hangs on it.
    pub load: V3,
    /// Held where it is.
    pub fixed: bool,
}

/// A straight bar between two nodes.
#[derive(Debug, Clone, PartialEq)]
pub struct Bar {
    /// Its first node.
    pub i: usize,
    /// Its second node.
    pub j: usize,
    /// Its unstretched length, m.
    pub length: f64,
    /// Its law, by its place in [`Chain::laws`].
    pub law: usize,
}

/// Point masses joined by bars.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Chain {
    /// The masses. Joined ones close to each other in the list: the solve at
    /// rest is a band matrix.
    pub nodes: Vec<Node>,
    /// The bars.
    pub bars: Vec<Bar>,
    /// The laws of the bars.
    pub laws: Vec<Law>,
}

/// Why a chain gives no result.
#[derive(Debug, Clone, PartialEq)]
pub enum ChainError {
    /// The time limit, or the user.
    Stopped(Stop),
    /// It does not settle, or its input cannot be used: what is wrong.
    Failed(String),
}

impl From<Stop> for ChainError {
    fn from(s: Stop) -> Self {
        Self::Stopped(s)
    }
}

impl std::fmt::Display for ChainError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Stopped(s) => write!(f, "{s}"),
            Self::Failed(m) => write!(f, "{m}"),
        }
    }
}

/// How a chain is let go.
#[derive(Debug, Clone, PartialEq)]
pub struct Motion {
    /// The moments up to which its largest values are kept, s after the
    /// drop, rising; it is followed to the last.
    pub marks: Vec<f64>,
    /// The time step as a share of the longest stable one.
    pub step: f64,
    /// The damping: the force against the motion per mass and speed, 1/s
    /// (0: none).
    pub damping: f64,
    /// The pulls kept are averaged over about this time, s (each new pull
    /// counts for step / time; 0: as they are).
    pub over: f64,
}

/// The largest of something over time.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Peak {
    /// Its value.
    pub value: f64,
    /// When, s after the drop.
    pub time: f64,
}

/// What a chain did up to a moment.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    /// Up to when, s after the drop.
    pub seconds: f64,
    /// The highest each node came (its z), and when.
    pub highest: Vec<Peak>,
    /// The farthest each node came from where it started, in plan, m.
    pub sideways: Vec<Peak>,
    /// The largest pull of each bar, N, and when.
    pub pulls: Vec<Peak>,
    /// The bar's direction (from its first node to its second, unit) when it
    /// pulled most.
    pub directions: Vec<V3>,
    /// Bars that went slack at some time.
    pub slack: Vec<bool>,
    /// The energy gained or lost by the calculation itself, at its worst, as
    /// a share of the largest energy of motion.
    pub energy_error: f64,
}

/// What a chain did.
#[derive(Debug, Clone, PartialEq)]
pub struct Moved {
    /// Up to each mark of [`Motion::marks`].
    pub seen: Vec<Seen>,
    /// Steps done.
    pub steps: u64,
    /// The time step, s.
    pub time_step: f64,
}

/// The bars laid out for the loop.
struct Loop<'a> {
    ends: Vec<(usize, usize)>,
    lengths: Vec<f64>,
    laws: Vec<&'a Law>,
}

impl<'a> Loop<'a> {
    fn of(chain: &'a Chain) -> Self {
        Self {
            ends: chain.bars.iter().map(|b| (b.i, b.j)).collect(),
            lengths: chain.bars.iter().map(|b| b.length).collect(),
            laws: chain.bars.iter().map(|b| &chain.laws[b.law]).collect(),
        }
    }

    /// The bars' pulls and the forces they put on the nodes (added to
    /// `force`).
    fn pull(&self, at: &[V3], force: &mut [V3], pulls: &mut [f64]) {
        for (b, &(i, j)) in self.ends.iter().enumerate() {
            let d = sub(at[j], at[i]);
            let l = norm(d);
            let p = self.laws[b].pull(l / self.lengths[b] - 1.0);
            pulls[b] = p;
            let k = p / l;
            for a in 0..3 {
                let f = k * d[a];
                force[i][a] += f;
                force[j][a] -= f;
            }
        }
    }

    /// The energy stored in the bars, J.
    fn stored(&self, at: &[V3]) -> f64 {
        self.ends
            .iter()
            .enumerate()
            .map(|(b, &(i, j))| {
                let l = norm(sub(at[j], at[i]));
                self.lengths[b] * self.laws[b].energy(l / self.lengths[b] - 1.0)
            })
            .sum()
    }
}

impl Chain {
    /// The places of its nodes.
    pub fn places(&self) -> Vec<V3> {
        self.nodes.iter().map(|n| n.at).collect()
    }

    /// The bars' pulls with the nodes at `at`, N.
    pub fn pulls(&self, at: &[V3]) -> Vec<f64> {
        let mut force = vec![[0.0; 3]; at.len()];
        let mut pulls = vec![0.0; self.bars.len()];
        Loop::of(self).pull(at, &mut force, &mut pulls);
        pulls
    }

    /// The energy of its place: stored in the bars, and of the loads, J.
    fn potential(&self, bars: &Loop<'_>, at: &[V3]) -> f64 {
        let loads: f64 = self
            .nodes
            .iter()
            .zip(at)
            .filter(|(n, _)| !n.fixed)
            .map(|(n, &x)| dot(n.load, sub(x, n.at)))
            .sum();
        bars.stored(at) - loads
    }

    /// Whether every number in it can be used.
    fn check(&self) -> Result<(), ChainError> {
        let failed = |m: String| Err(ChainError::Failed(m));
        for (k, n) in self.nodes.iter().enumerate() {
            if !n.at.iter().chain(&n.load).all(|x| x.is_finite()) {
                return failed(format!("node {k} has no finite place or load"));
            }
            if !n.fixed && !(n.mass > 0.0 && n.mass.is_finite()) {
                return failed(format!("node {k} has no mass"));
            }
        }
        for (k, b) in self.bars.iter().enumerate() {
            if !(b.length > 0.0 && b.length.is_finite())
                || b.i >= self.nodes.len()
                || b.j >= self.nodes.len()
                || b.law >= self.laws.len()
            {
                return failed(format!("bar {k} has no length, node or law"));
            }
        }
        Ok(())
    }

    /// The free nodes' numbers (none for a held one), and how many.
    fn numbered(&self) -> (Vec<usize>, usize) {
        let mut free = 0;
        let place = self
            .nodes
            .iter()
            .map(|n| {
                if n.fixed {
                    usize::MAX
                } else {
                    free += 1;
                    free - 1
                }
            })
            .collect();
        (place, free)
    }

    /// The stiffness of the free nodes with the nodes at `at` and the bars
    /// pulling `pulls`: along each bar its law's slope, across it its pull.
    fn tangent(
        &self,
        bars: &Loop<'_>,
        at: &[V3],
        pulls: &[f64],
        place: &[usize],
        free: usize,
    ) -> Band {
        let apart = self
            .bars
            .iter()
            .filter(|b| place[b.i] != usize::MAX && place[b.j] != usize::MAX)
            .map(|b| place[b.i].abs_diff(place[b.j]))
            .max()
            .unwrap_or(0);
        let mut band = Band::new(3 * free, 3 * apart + 2);
        for (b, &(i, j)) in bars.ends.iter().enumerate() {
            let d = sub(at[j], at[i]);
            let l = norm(d);
            let along = bars.laws[b].slope(l / bars.lengths[b] - 1.0) / bars.lengths[b];
            let across = pulls[b].max(0.0) / l;
            for a in 0..3 {
                for c in 0..3 {
                    let e = d[a] * d[c] / (l * l);
                    let k = along * e + across * (f64::from(u8::from(a == c)) - e);
                    for (p, q, s) in [(i, i, k), (j, j, k), (i, j, -k), (j, i, -k)] {
                        let (p, q) = (place[p], place[q]);
                        if p != usize::MAX && q != usize::MAX {
                            band.add(3 * p + a, 3 * q + c, s);
                        }
                    }
                }
            }
        }
        band
    }

    /// Where its nodes hang at rest under their loads, from where they are:
    /// the least energy of the bars and the loads, by Newton steps on the
    /// band matrix of the bars. The energy of bars that never push has one
    /// lowest place, so no other can be found.
    ///
    /// Exit clause: 400 steps, then an error.
    pub fn at_rest(&self, budget: &Budget) -> Result<Vec<V3>, ChainError> {
        self.check()?;
        let run = budget.start();
        let bars = Loop::of(self);
        let (place, free) = self.numbered();
        let mut at = self.places();
        if free == 0 {
            return Ok(at);
        }
        let largest = self.nodes.iter().map(|n| norm(n.load)).fold(1.0, f64::max);
        // What the last digit of a place is worth in a bar's pull: no force
        // can be balanced closer than that.
        let far = at.iter().flatten().fold(1.0, |m: f64, x| m.max(x.abs()));
        let digit = 16.0 * f64::EPSILON * far;
        let stiffest = self
            .bars
            .iter()
            .map(|b| self.laws[b.law].stiffest() / b.length)
            .fold(0.0, f64::max);
        let balanced = (1e-7 * largest).max(digit * stiffest);
        let mut pulls = vec![0.0; self.bars.len()];
        let mut energy = self.potential(&bars, &at);
        let mut extra = 1e-9;
        let mut last = (0.0, 0.0);
        for _ in 0..REST_STEPS {
            run.check()?;
            let mut force: Vec<V3> = self.nodes.iter().map(|n| n.load).collect();
            bars.pull(&at, &mut force, &mut pulls);
            let mut rhs = vec![0.0; 3 * free];
            for (f, &p) in force.iter().zip(&place) {
                if p != usize::MAX {
                    rhs[3 * p..3 * p + 3].copy_from_slice(f);
                }
            }
            let off = rhs.iter().fold(0.0, |m: f64, r| m.max(r.abs()));
            let mut band = self.tangent(&bars, &at, &pulls, &place, free);
            let mut moves = rhs.clone();
            if !band.split(extra) {
                extra *= 100.0;
                continue;
            }
            band.solve(&mut moves);
            let longest = moves.iter().fold(0.0, |m: f64, r| m.max(r.abs()));
            last = (off, longest);
            if off < balanced && longest < 1e-6 {
                return Ok(at);
            }
            // Down the energy: the whole step, else half of it, and so on.
            // (To the last digits of the sum and of the places, near the
            // lowest place.)
            let same =
                1e-12 * energy.abs().max(1.0) + digit * pulls.iter().map(|p| p.abs()).sum::<f64>();
            let mut share = 1.0;
            let mut done = false;
            for _ in 0..30 {
                let tried: Vec<V3> = at
                    .iter()
                    .zip(&place)
                    .map(|(&x, &p)| {
                        if p == usize::MAX {
                            x
                        } else {
                            [
                                x[0] + share * moves[3 * p],
                                x[1] + share * moves[3 * p + 1],
                                x[2] + share * moves[3 * p + 2],
                            ]
                        }
                    })
                    .collect();
                let e = self.potential(&bars, &tried);
                if e <= energy + same {
                    at = tried;
                    energy = e;
                    done = true;
                    break;
                }
                share *= 0.5;
            }
            extra = if done && share == 1.0 {
                (extra * 0.1).max(1e-14)
            } else {
                extra * 10.0
            };
        }
        Err(ChainError::Failed(format!(
            "the wire did not come to rest in {REST_STEPS} steps (still {:.1e} N out of balance, \
             {balanced:.1e} N allowed, and {:.1e} m to go)",
            last.0, last.1
        )))
    }

    /// The longest time step that stays stable, s: 2 over a bound of the
    /// fastest frequency (the row sums of stiffness over mass).
    pub fn stable_step(&self) -> f64 {
        let mut stiffness = vec![0.0; self.nodes.len()];
        for b in &self.bars {
            let k = self.laws[b.law].stiffest() / b.length;
            stiffness[b.i] += k;
            stiffness[b.j] += k;
        }
        let fastest = self
            .nodes
            .iter()
            .zip(&stiffness)
            .filter(|(n, _)| !n.fixed)
            .map(|(n, k)| 2.0 * k / n.mass)
            .fold(0.0, f64::max);
        2.0 / fastest.sqrt()
    }

    /// Lets its nodes go from `start` at rest, and follows them (velocity
    /// Verlet: central differences of second order, which keep the energy).
    ///
    /// `budget` is asked every few steps. Exit clause: the number of steps
    /// is known before the first.
    pub fn let_go(
        &self,
        start: &[V3],
        motion: &Motion,
        budget: &Budget,
    ) -> Result<Moved, ChainError> {
        self.let_go_watched(start, motion, budget, &mut |_, _| ())
    }

    /// [`Self::let_go`], giving `watch` the time (s after the drop) and the
    /// places of the nodes every eighth step.
    pub fn let_go_watched(
        &self,
        start: &[V3],
        motion: &Motion,
        budget: &Budget,
        watch: &mut dyn FnMut(f64, &[V3]),
    ) -> Result<Moved, ChainError> {
        self.check()?;
        let run = budget.start();
        let seconds = motion.marks.last().copied().unwrap_or(0.0);
        let longest = motion.step * self.stable_step();
        let count = (seconds / longest).ceil();
        if !(1.0..1e9).contains(&count) {
            return Err(ChainError::Failed(format!(
                "{:.0} s in steps of {longest:.1e} s are too many steps",
                seconds
            )));
        }
        let steps = count as u64;
        let dt = seconds / count;
        let (n, m) = (self.nodes.len(), self.bars.len());
        let bars = Loop::of(self);
        let free: Vec<usize> = (0..n).filter(|&k| !self.nodes[k].fixed).collect();
        let loads: Vec<V3> = self.nodes.iter().map(|x| x.load).collect();
        // The half kick of each step, per newton.
        let kick: Vec<f64> = self.nodes.iter().map(|x| 0.5 * dt / x.mass).collect();
        let drag = 0.5 * dt * motion.damping;
        let (keep, take) = (1.0 - drag, 1.0 / (1.0 + drag));
        let mut at = start.to_vec();
        let mut speed = vec![[0.0; 3]; n];
        let mut force = loads.clone();
        let mut pulls = vec![0.0; m];
        bars.pull(&at, &mut force, &mut pulls);
        let first = self.potential(&bars, &at);
        let mut now = Seen {
            seconds: 0.0,
            highest: at
                .iter()
                .map(|x| Peak {
                    value: x[2],
                    time: 0.0,
                })
                .collect(),
            sideways: vec![Peak::default(); n],
            pulls: pulls
                .iter()
                .map(|&value| Peak { value, time: 0.0 })
                .collect(),
            directions: vec![[0.0; 3]; m],
            slack: vec![false; m],
            energy_error: 0.0,
        };
        let mut seen: Vec<Seen> = Vec::with_capacity(motion.marks.len());
        let mut mean = pulls.clone();
        let new = if motion.over > dt {
            dt / motion.over
        } else {
            1.0
        };
        // Squares while running, the roots at the end.
        let direction = |at: &[V3], b: usize| {
            let (i, j) = bars.ends[b];
            let d = sub(at[j], at[i]);
            let l = norm(d);
            [d[0] / l, d[1] / l, d[2] / l]
        };
        for b in 0..m {
            now.directions[b] = direction(&at, b);
        }
        let (mut worst, mut fastest, mut lost) = (0.0_f64, 0.0_f64, 0.0_f64);
        for step in 1..=steps {
            for &k in &free {
                for a in 0..3 {
                    speed[k][a] = keep * speed[k][a] + kick[k] * force[k][a];
                    at[k][a] += dt * speed[k][a];
                }
                force[k] = loads[k];
            }
            bars.pull(&at, &mut force, &mut pulls);
            let time = dt * step as f64;
            let mut motion_energy = 0.0;
            for &k in &free {
                let mut square = 0.0;
                for a in 0..3 {
                    speed[k][a] = (speed[k][a] + kick[k] * force[k][a]) * take;
                    square += speed[k][a] * speed[k][a];
                }
                motion_energy += 0.5 * self.nodes[k].mass * square;
                if at[k][2] > now.highest[k].value {
                    now.highest[k] = Peak {
                        value: at[k][2],
                        time,
                    };
                }
                let (e, n) = (at[k][0] - start[k][0], at[k][1] - start[k][1]);
                let plan = e * e + n * n;
                if plan > now.sideways[k].value {
                    now.sideways[k] = Peak { value: plan, time };
                }
            }
            for b in 0..m {
                mean[b] += new * (pulls[b] - mean[b]);
                if mean[b] > now.pulls[b].value {
                    now.pulls[b] = Peak {
                        value: mean[b],
                        time,
                    };
                    now.directions[b] = direction(&at, b);
                }
                now.slack[b] |= pulls[b] <= 0.0;
            }
            lost += 2.0 * motion.damping * dt * motion_energy;
            fastest = fastest.max(motion_energy);
            if step % LOOK == 0 || step == steps {
                let total = motion_energy + self.potential(&bars, &at) + lost;
                if !total.is_finite() {
                    return Err(ChainError::Failed(
                        "the calculation did not stay stable".into(),
                    ));
                }
                worst = worst.max((total - first).abs());
                watch(time, &at);
                if step % (LOOK * 32) == 0 {
                    run.check()?;
                }
            }
            while let Some(&mark) = motion.marks.get(seen.len())
                && (step == steps || time >= mark)
            {
                now.seconds = mark;
                now.energy_error = if fastest > 0.0 { worst / fastest } else { 0.0 };
                let mut kept = now.clone();
                for s in &mut kept.sideways {
                    s.value = s.value.sqrt();
                }
                seen.push(kept);
            }
        }
        Ok(Moved {
            seen,
            steps,
            time_step: dt,
        })
    }
}

/// A symmetric matrix of `n` rows whose entries lie within `width` of its
/// diagonal (its lower half kept).
struct Band {
    n: usize,
    width: usize,
    /// Row by row, the diagonal last.
    rows: Vec<f64>,
}

impl Band {
    fn new(n: usize, width: usize) -> Self {
        Self {
            n,
            width,
            rows: vec![0.0; n * (width + 1)],
        }
    }

    #[inline]
    fn index(&self, r: usize, c: usize) -> usize {
        r * (self.width + 1) + self.width - (r - c)
    }

    fn add(&mut self, r: usize, c: usize, v: f64) {
        if c <= r {
            let k = self.index(r, c);
            self.rows[k] += v;
        }
    }

    /// Splits it (Cholesky) with `extra` of the largest diagonal entry added
    /// to the diagonal; false: not positive.
    fn split(&mut self, extra: f64) -> bool {
        let largest = (0..self.n).fold(0.0_f64, |m, r| m.max(self.rows[self.index(r, r)]));
        for r in 0..self.n {
            let low = r.saturating_sub(self.width);
            for c in low..=r {
                let mut s = self.rows[self.index(r, c)];
                if r == c {
                    s += extra * largest;
                }
                for k in low.max(c.saturating_sub(self.width))..c {
                    s -= self.rows[self.index(r, k)] * self.rows[self.index(c, k)];
                }
                let k = self.index(r, c);
                if r == c {
                    if s <= 0.0 || s.is_nan() {
                        return false;
                    }
                    self.rows[k] = s.sqrt();
                } else {
                    self.rows[k] = s / self.rows[self.index(c, c)];
                }
            }
        }
        true
    }

    /// Solves for `b`, once split.
    fn solve(&self, b: &mut [f64]) {
        for r in 0..self.n {
            let low = r.saturating_sub(self.width);
            let known: f64 = b[low..r]
                .iter()
                .enumerate()
                .map(|(k, x)| self.rows[self.index(r, low + k)] * x)
                .sum();
            b[r] = (b[r] - known) / self.rows[self.index(r, r)];
        }
        for r in (0..self.n).rev() {
            b[r] /= self.rows[self.index(r, r)];
            for c in r.saturating_sub(self.width)..r {
                b[c] -= self.rows[self.index(r, c)] * b[r];
            }
        }
    }
}

#[cfg(test)]
mod tests;
