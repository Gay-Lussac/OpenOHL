// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! How long a run takes, said before it.
//!
//! What it is made of was measured (`how_long_a_run_takes`, a test, on two
//! lattice bodies of 178 and 312 members and a pole, with up to 101 load
//! cases); this computer's own runs then say how much faster or slower it is.

use std::collections::VecDeque;

use ohl_foundation_calc::slope;
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use serde::{Deserialize, Serialize};

/// What the time of a run depends on.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Size {
    /// The members of the structure (a pole: 0).
    pub members: usize,
    /// Its load cases.
    pub cases: usize,
    /// Each case solved with and without the joint options.
    pub twice: bool,
    /// Each case solved in at most so many ways the loads of the structure's
    /// equipment can act (0 and 1: once).
    pub ways: usize,
    /// Its load cases are a design code's: a norm has the structure solved
    /// again under its own factors.
    pub again: bool,
    /// On giving feet: so many times it is solved with all its cases.
    pub states: usize,
    /// The slope as a whole: what the search for its worst body goes with
    /// ([`ohl_foundation_calc::slope::size`]; 0: not asked for).
    pub slope: f64,
}

/// Seconds a load case takes in a lattice body, times its members squared
/// (0.7 ms at 178 members, 2.7 ms at 312; more members: carried on so), and
/// in a pole.
const PER_CASE: f64 = 2.8e-8;
const POLE_CASE: f64 = 1e-4;
/// Seconds per member before the first case (its capacities, its bolts).
const PER_MEMBER: f64 = 1.6e-4;
/// Seconds a load case takes in the foundation, tied by beams and not.
const FRAME: f64 = 1.2e-3;
const APART: f64 = 2e-4;
/// Seconds a load case takes longer on giving feet than on others, in each
/// state of the feet: the ground asked round by round. (The structure's own
/// time stays that of one solve: only its springs change.)
const LAW: f64 = 1e-4;
/// The same of footings tied by beams, the frame solved in every round, and
/// the search for the worst combinations shared among the states.
const LAW_TIED: f64 = 3e-3;
/// Seconds the first run of the program takes longer: the plugins' code is
/// compiled then.
const FIRST: f64 = 0.5;
/// A run that should be shorter than this, s, says nothing about longer ones.
const SHORT: f64 = 0.2;

/// How many runs are kept.
const KEPT: usize = 9;

/// The last runs on this computer: each its time over the one worked out.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Times {
    runs: VecDeque<f64>,
    /// The same of the searches for the worst body of a slope.
    #[serde(default)]
    slopes: VecDeque<f64>,
    /// The program has run one already.
    #[serde(skip)]
    started: bool,
}

/// Seconds a run takes on the computer the parts were measured on: of a
/// foundation tied by beams (`frame`), checked by a norm (`norm`).
fn measured(size: Size, frame: bool, norm: bool) -> f64 {
    // A norm has the foundation calculated for each of its situations (three
    // as a rule), and made load cases solved again under each factor.
    let situations = if norm { 4.0 } else { 1.0 };
    let solves = if norm && size.again { 3.0 } else { 1.0 };
    let ways = size.ways.max(1) as f64;
    let solves = if size.twice { 2.0 * solves } else { solves } * ways;
    let members = size.members as f64;
    let each = POLE_CASE.max(PER_CASE * members * members);
    let (foundation, law) = if frame {
        (FRAME, LAW_TIED)
    } else {
        (APART, LAW)
    };
    // Every state is solved round by round, and its loads go through the
    // foundation as the others do.
    let states = size.states as f64;
    let solved = solves * (each * (1.0 + states) + states * law);
    PER_MEMBER * members * (1.0 + solves * states)
        + size.cases as f64 * (solved + ways * situations * foundation * (1.0 + states))
}

impl Size {
    /// With the slope as a whole of `foundation` in `ground` under `feet` feet.
    /// Every solve of a load case is one more: with and without the joint
    /// options, in each state of giving feet, and in each way the loads of the
    /// structure's equipment can act. (Those with the same loads are searched
    /// once: how many these are is known after the solve.)
    #[must_use]
    pub fn with_slope(self, f: &FoundationType, ground: &GroundProfile, feet: usize) -> Self {
        let solves = (1 + usize::from(self.twice)) * (1 + self.states) * self.ways.max(1);
        Self {
            slope: slope::size(f, ground, feet, self.cases * solves),
            ..self
        }
    }
}

/// The one in the middle.
fn middle(all: &VecDeque<f64>) -> Option<f64> {
    let mut all: Vec<f64> = all.iter().copied().collect();
    all.sort_by(f64::total_cmp);
    all.get(all.len() / 2).copied()
}

impl Times {
    /// Keeps the time the search for the worst body of the slope took for what
    /// it `worked` ([`slope::Slope::worked`]), also one cut short: the next time
    /// limit is then long enough.
    pub(crate) fn add_slope(&mut self, worked: f64, seconds: f64) {
        let worked_out = slope::seconds(worked);
        if worked_out < SHORT {
            return;
        }
        self.slopes.push_back(seconds / worked_out);
        while self.slopes.len() > KEPT {
            self.slopes.pop_front();
        }
    }

    /// Keeps a run's time, without that search.
    pub(crate) fn add(&mut self, size: Size, frame: bool, norm: bool, seconds: f64) {
        let first = !std::mem::replace(&mut self.started, true);
        let worked_out = measured(size, frame, norm);
        if first || worked_out < SHORT {
            return;
        }
        self.runs.push_back(seconds / worked_out);
        while self.runs.len() > KEPT {
            self.runs.pop_front();
        }
    }

    /// Seconds a run takes once the program has run one.
    pub(crate) fn work(&self, size: Size, frame: bool, norm: bool) -> f64 {
        measured(size, frame, norm) * self.here().unwrap_or(1.0) + self.search(size)
    }

    /// Seconds of it that are the search for the worst body of the slope.
    pub fn search(&self, size: Size) -> f64 {
        slope::seconds(size.slope) * middle(&self.slopes).unwrap_or(1.0)
    }

    /// How many times as long as measured such a search takes here, for its
    /// time limit: 1 at least, since this computer may have been quiet.
    pub fn slower(&self) -> f64 {
        middle(&self.slopes).unwrap_or(1.0).max(1.0)
    }

    /// The longest that search may take, by itself.
    pub(crate) fn longest(&self, size: Size) -> f64 {
        slope::allowed(slope::seconds(size.slope) * self.slower()).as_secs_f64()
    }

    /// How much slower than where it was measured this computer is.
    fn here(&self) -> Option<f64> {
        middle(&self.runs)
    }

    /// Seconds a run will take, and whether runs on this computer say so.
    pub(crate) fn estimate(&self, size: Size, frame: bool, norm: bool) -> (f64, bool) {
        let first = if self.started { 0.0 } else { FIRST };
        let work = self.work(size, frame, norm);
        let known = if size.slope > 0.0 {
            &self.slopes
        } else {
            &self.runs
        };
        (first + work, !known.is_empty())
    }
}

/// Seconds in words.
pub(crate) fn about(seconds: f64) -> String {
    if seconds < 1.0 {
        "less than a second".into()
    } else if seconds < 90.0 {
        format!("about {:.0} s", seconds.ceil())
    } else {
        format!("about {:.0} min", (seconds / 60.0).ceil())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_estimate_follows_this_computers_runs() {
        let size = Size {
            members: 300,
            cases: 100,
            ..Size::default()
        };
        let mut t = Times::default();
        let (first, known) = t.estimate(size, false, true);
        let work = measured(size, false, true);
        assert!(!known && (first - work - FIRST).abs() < 1e-9);
        // The program's first run compiles the plugins, a short one says
        // little: neither is learned from.
        t.add(size, false, true, first);
        t.add(Size { cases: 1, ..size }, false, true, 10.0);
        assert!(t.runs.is_empty());
        // Twice as slow here, one run disturbed.
        for k in [2.0, 2.0, 30.0] {
            t.add(size, false, true, k * work);
        }
        let (now, known) = t.estimate(size, false, true);
        assert!(known && (now - 2.0 * work).abs() < 1e-9, "{now}");
        for _ in 0..50 {
            t.add(size, false, true, work);
        }
        assert_eq!(t.runs.len(), KEPT);
        assert!((t.estimate(size, false, true).0 - work).abs() < 1e-9);
    }

    /// The slope has times of its own: a long search says nothing of a solve.
    #[test]
    fn the_slope_is_learned_by_itself() {
        let without = Size {
            members: 300,
            cases: 100,
            ..Size::default()
        };
        let with = Size {
            slope: 5000.0,
            ..without
        };
        let mut t = Times::default();
        let more = |t: &Times| t.work(with, false, false) - t.work(without, false, false);
        let before = more(&t);
        assert!((before - slope::seconds(5000.0)).abs() < 1e-9 && before > SHORT);
        // (Cut short after a fifth of it: that says as much.)
        t.add_slope(1000.0, 3.0 * before / 5.0);
        assert!((more(&t) - 3.0 * before).abs() < 1e-9);
        assert!((t.work(without, false, false) - measured(without, false, false)).abs() < 1e-9);
        assert!(t.estimate(with, false, false).1 && !t.estimate(without, false, false).1);
        // The time limit follows, and is never short.
        assert!((t.longest(with) - (4.0 * 3.0 * before).ceil()).abs() < 1.0 || before < 25.0);
        assert!((t.longest(without) - 300.0).abs() < 1e-9);
        t.add_slope(5000.0, 0.1 * before);
        t.add_slope(5000.0, 0.1 * before);
        assert!((t.slower() - 1.0).abs() < 1e-9 && t.search(with) < 0.2 * before);
    }

    /// Every solve of a load case is searched, on giving feet too.
    #[test]
    fn giving_feet_are_searched_in_every_state() {
        let read = |f: &str| {
            let at = concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../../examples/foundations/"
            );
            std::fs::read_to_string(format!("{at}{f}")).unwrap()
        };
        let f = FoundationType::parse(&read("pad-footing.ohlfo")).unwrap();
        let g = GroundProfile::parse(&read("stream-bank.ohlgr")).unwrap();
        let of = |cases, states, twice| {
            let size = Size {
                cases,
                states,
                twice,
                ..Size::default()
            };
            size.with_slope(&f, &g, 4).slope
        };
        assert!((of(10, 16, false) - of(170, 0, false)).abs() < 1e-9);
        assert!((of(10, 16, true) - of(340, 0, false)).abs() < 1e-9);
    }

    /// A structure's equipment: each case solved and searched in every way its
    /// loads can act.
    #[test]
    fn the_ways_of_the_equipment_count() {
        let one = Size {
            cases: 75,
            ..Size::default()
        };
        let four = Size { ways: 4, ..one };
        let more = measured(four, false, false) / measured(one, false, false);
        assert!((more - 4.0).abs() < 1e-9, "{more}");
    }

    /// What was measured: never estimated shorter, nor three times longer.
    #[test]
    fn the_estimate_against_what_was_measured() {
        for (members, cases, states, frame, norm, seconds) in [
            (178, 101, 0, false, false, 0.097),
            (178, 101, 0, true, false, 0.200),
            (178, 101, 0, true, true, 0.338),
            (312, 20, 0, false, false, 0.109),
            (312, 100, 0, false, false, 0.321),
            (312, 100, 0, false, true, 0.322),
            (312, 100, 0, true, true, 0.436),
            (0, 75, 0, false, false, 0.020),
            (0, 75, 0, false, true, 0.039),
            // On giving feet, in 16 states.
            (178, 21, 16, false, false, 0.470),
            (178, 101, 16, false, false, 1.7),
            (178, 101, 16, false, true, 2.1),
            (312, 4, 16, false, false, 0.989),
            (312, 20, 16, false, false, 1.8),
            (312, 100, 16, false, false, 5.7),
            (312, 100, 16, false, true, 5.8),
            (0, 75, 1, false, false, 0.024),
            // Tied by beams, in the ends and 40 more (2026-12-24; so many are
            // estimated, 16 to 26 were solved).
            (178, 21, 44, true, false, 2.3),
            (178, 101, 44, true, false, 9.3),
            (178, 101, 44, true, true, 14.2),
            (312, 4, 44, true, false, 2.6),
            (312, 20, 44, true, false, 6.6),
            (312, 20, 44, true, true, 7.5),
            (312, 100, 44, true, false, 29.2),
            (312, 100, 44, true, true, 33.6),
        ] {
            let size = Size {
                members,
                cases,
                states,
                ..Size::default()
            };
            let s = measured(size, frame, norm);
            assert!(s >= 0.95 * seconds && s < 3.0 * seconds, "{size:?}: {s}");
        }
    }

    #[test]
    fn times_in_words() {
        assert_eq!(about(0.4), "less than a second");
        assert_eq!(about(2.2), "about 3 s");
        assert_eq!(about(95.0), "about 2 min");
    }
}
