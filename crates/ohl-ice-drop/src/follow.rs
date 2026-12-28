// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A run that proves itself, or gives nothing: the time step made smaller
//! until the energy is kept, the bars made shorter until the result stays.

use ohl_core::budget::{Budget, Stop};

use crate::chain::{Chain, ChainError, Motion, Seen, V3};
use crate::near::{Beside, Nearest, Watch};

/// Bars in the longest span at first; doubled from one run to the next.
pub const FIRST_BARS: usize = 32;

/// Bars in the longest span at least of a result: with fewer, two runs can
/// agree by chance while both miss the sharp top of a slack wire's swing.
pub const ENOUGH_BARS: usize = 128;

/// Bars in the longest span at most.
pub const MOST_BARS: usize = 256;

/// The time step as a share of the longest stable one: the first, then the
/// next ones when the energy is not kept.
pub const STEPS: [f64; 3] = [0.8, 0.2, 0.05];

/// The energy the calculation may gain or lose, as a share of the largest
/// energy of motion.
pub const ENERGY_KEPT: f64 = 1e-3;

/// How much a result may change with bars half as long: 1 %.
pub const SAME: f64 = 0.01;

/// How much it may change at [`MOST_BARS`], where the shortest time is all
/// that is left: 2.5 %. A sharp top is found by halves (each change about
/// half of the one before), so what is still missing is about the last
/// change; that is added to every result ([`Followed::rise_more`]).
pub const STILL_SAME: f64 = 0.025;

/// The times it is followed for, in slowest periods: the longest that proves
/// itself is taken.
pub const PERIODS: [f64; 4] = [1.25, 2.5, 5.0, 10.0];

/// The pulls are means over this time, s: a wire that was slack tightens
/// with a jerk, whose height in a shorter time no division shows.
pub const PULLS_OVER: f64 = 0.02;

/// A chain ready to be let go.
#[derive(Debug, Clone, PartialEq)]
pub struct Ready {
    /// The masses and bars after the drop.
    pub chain: Chain,
    /// Where they are at the drop.
    pub start: Vec<V3>,
    /// The nodes whose rise is the result, in groups (the spans).
    pub rises: Vec<Vec<usize>>,
    /// The bars whose pull is the result, in groups (the spans, then each
    /// string).
    pub pulls: Vec<Vec<usize>>,
    /// The slowest period, s.
    pub period: f64,
}

/// A run that kept its energy and whose result stayed with shorter bars.
#[derive(Debug, Clone, PartialEq)]
pub struct Followed {
    /// The chain it was done with.
    pub ready: Ready,
    /// What it did, up to the moment that proved itself.
    pub seen: Seen,
    /// The slowest periods up to then.
    pub periods: f64,
    /// Bars in the longest span.
    pub bars: usize,
    /// The time step, s.
    pub time_step: f64,
    /// How much each rise changed from bars twice as long, m.
    pub rise_more: Vec<f64>,
    /// How much each pull changed from bars twice as long, N.
    pub pull_more: Vec<f64>,
    /// The nearest its spans came to what stands beside them, in the order
    /// asked.
    pub nearest: Vec<Nearest>,
    /// How much each of these distances changed from bars twice as long, m.
    pub nearest_more: Vec<f64>,
    /// How much the greatest rise changed from bars twice as long, as a
    /// share of it.
    pub change: f64,
    /// How much the pulls changed at most from bars twice as long, as a
    /// share of the largest pull of their kind.
    pub pull_change: f64,
    /// The pulls stayed too. Where only they still change at
    /// [`MOST_BARS`] (jerks of a wire that was slack), the rises are proven
    /// and the pulls are not to be shown.
    pub pull_proven: bool,
    /// How much larger the greatest rise is after the second half of the
    /// time, as a share of it.
    pub late: f64,
    /// The same for the pulls.
    pub late_pull: f64,
    /// Runs done in all.
    pub runs: usize,
}

/// Why there is no result.
#[derive(Debug, Clone, PartialEq)]
pub enum NoResult {
    /// The time limit, or the user.
    Stopped(Stop),
    /// It cannot be calculated: the reason, and what to do.
    Refused(String),
    /// It was calculated, and did not pass its own checks: no number is
    /// shown. The reason, and what to do.
    NotProven(String),
}

impl From<ChainError> for NoResult {
    fn from(e: ChainError) -> Self {
        match e {
            ChainError::Stopped(s) => Self::Stopped(s),
            ChainError::Failed(m) => Self::NotProven(m),
        }
    }
}

impl std::fmt::Display for NoResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Stopped(s) => write!(f, "{s}"),
            Self::Refused(m) => write!(f, "not calculated: {m}"),
            Self::NotProven(m) => write!(f, "no result shown: {m}"),
        }
    }
}

impl std::error::Error for NoResult {}

fn most(values: impl Iterator<Item = f64>) -> f64 {
    values.fold(0.0, f64::max)
}

/// The greatest rise of each group of nodes above where they were, m.
pub fn rises(ready: &Ready, seen: &Seen) -> Vec<f64> {
    ready
        .rises
        .iter()
        .map(|g| most(g.iter().map(|&k| seen.highest[k].value - ready.start[k][2])))
        .collect()
}

/// The largest pull of each group of bars, N.
pub fn pulls(ready: &Ready, seen: &Seen) -> Vec<f64> {
    ready
        .pulls
        .iter()
        .map(|g| most(g.iter().map(|&b| seen.pulls[b].value)))
        .collect()
}

/// The differences of two lists.
fn differences(a: &[f64], b: &[f64]) -> Vec<f64> {
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).collect()
}

/// The largest difference of two lists, as a share of the largest value.
fn apart(a: &[f64], b: &[f64]) -> f64 {
    let largest = most(b.iter().copied());
    if largest <= 0.0 {
        return 0.0;
    }
    most(differences(a, b).into_iter()) / largest
}

/// Follows a chain with more and shorter bars until its rises and its pulls
/// change by less than [`SAME`], with [`ENOUGH_BARS`] at least. `make` gives
/// the chain with that many bars in its longest span; `share` is the damping
/// as a share of the critical one at the slowest period (0: none).
///
/// Taken is the longest of `times` (in slowest periods, rising) that proves
/// itself. Without damping, small differences grow over a long time, and
/// then no division is fine enough. Where not even the shortest time does
/// at [`MOST_BARS`], it may still change by [`STILL_SAME`].
///
/// Exit clause: at most [`MOST_BARS`] bars and three time steps; `budget`
/// inside every run.
pub fn follow(
    make: impl Fn(usize) -> Result<Ready, NoResult>,
    share: f64,
    times: &[f64],
    budget: &Budget,
) -> Result<Followed, NoResult> {
    follow_beside(make, share, times, &[], budget)
}

/// [`follow`], and the nearest the spans (the groups of [`Ready::rises`])
/// come to what stands `beside` them. These distances are not asked to
/// prove themselves: how much each changed is given
/// ([`Followed::nearest_more`]), to be taken off it.
pub fn follow_beside(
    make: impl Fn(usize) -> Result<Ready, NoResult>,
    share: f64,
    times: &[f64],
    beside: &[Beside<'_>],
    budget: &Budget,
) -> Result<Followed, NoResult> {
    let mut runs = 0;
    let mut bars = FIRST_BARS;
    let mut count = times.len();
    let mut before: Option<(Ready, Vec<Seen>, Vec<Vec<Nearest>>)> = None;
    let mut best: Option<Followed> = None;
    let mut last = (0.0, 0.0);
    while bars <= MOST_BARS {
        let ready = make(bars)?;
        let mut step = 0;
        let (moved, nearest) = loop {
            let motion = Motion {
                marks: times[..count].iter().map(|p| p * ready.period).collect(),
                step: STEPS[step],
                damping: 2.0 * share * std::f64::consts::TAU / ready.period,
                over: PULLS_OVER,
            };
            runs += 1;
            let mut watch = Watch::new(beside, &ready.rises, &ready.start, &motion.marks);
            let moved =
                ready
                    .chain
                    .let_go_watched(&ready.start, &motion, budget, &mut |time, at| {
                        watch.look(time, at);
                    })?;
            let nearest = watch.done();
            // Four times shorter for the first two times, sixteen for the
            // first alone; a longer one that does not keep it drops out.
            let of = if step == 0 { count.min(2) - 1 } else { 0 };
            if step + 1 == STEPS.len() || moved.seen[of].energy_error <= ENERGY_KEPT {
                break (moved, nearest);
            }
            step += 1;
        };
        if let Some((coarse, seen, were)) = &before {
            let mut proven = 0;
            for (k, (old, new)) in seen.iter().zip(&moved.seen).enumerate() {
                let (rise, pull) = (rises(&ready, new), pulls(&ready, new));
                let change = apart(&rises(coarse, old), &rise);
                let pull_change = apart(&pulls(coarse, old), &pull);
                let energy = new.energy_error;
                if k == 0 {
                    last = (change, energy);
                }
                let same = if k == 0 && bars == MOST_BARS {
                    STILL_SAME
                } else {
                    SAME
                };
                let pull_proven = pull_change <= same;
                // Without the pulls only where there is nothing finer, and
                // no shorter time that has them.
                let without =
                    bars == MOST_BARS && best.as_ref().is_none_or(|b: &Followed| !b.pull_proven);
                if change > same || energy > ENERGY_KEPT || !(pull_proven || without) {
                    break;
                }
                proven = k + 1;
                if bars < ENOUGH_BARS {
                    continue;
                }
                let half = &moved.seen[k.saturating_sub(1)];
                best = Some(Followed {
                    seen: new.clone(),
                    periods: times[k],
                    bars,
                    time_step: moved.time_step,
                    rise_more: differences(&rises(coarse, old), &rise),
                    nearest_more: nearest[k]
                        .iter()
                        .zip(&were[k])
                        .map(|(a, b)| (a.distance - b.distance).abs())
                        .collect(),
                    nearest: nearest[k].clone(),
                    pull_more: differences(&pulls(coarse, old), &pull),
                    change,
                    pull_change,
                    pull_proven,
                    late: apart(&rises(&ready, half), &rise),
                    late_pull: apart(&pulls(&ready, half), &pull),
                    runs,
                    ready: ready.clone(),
                });
            }
            if best.is_some() {
                break;
            }
            // Not much longer than what the last two agree on: the time a
            // finer division takes goes with the square of its bars.
            count = count.min(proven + 1);
        }
        before = Some((ready, moved.seen, nearest));
        bars *= 2;
    }
    best.ok_or_else(|| {
        let tell = "Take the simplified method for this section, and tell us of it";
        NoResult::NotProven(if last.1 > ENERGY_KEPT {
            format!(
                "the calculation did not keep its energy ({:.2} % off, {:.2} % allowed) even with \
                 a time step {:.0} times shorter. {tell}",
                100.0 * last.1,
                100.0 * ENERGY_KEPT,
                STEPS[0] / STEPS[STEPS.len() - 1]
            )
        } else {
            format!(
                "the result still changes with shorter bars: the rise by {:.1} % from {} to {} bars a span ({:.1} % allowed). {tell}",
                100.0 * last.0,
                MOST_BARS / 2,
                MOST_BARS,
                100.0 * STILL_SAME
            )
        })
    })
}
