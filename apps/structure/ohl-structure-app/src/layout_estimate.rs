// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **How long Lay out joints will take** (O44, decided 2026-12-11: "give
//! estimates of time … i still don't know how much time it will take"):
//! the estimate shown next to Run before a run, from the runs this
//! computer made.
//!
//! Each run finished is kept (the last [`KEPT`], in the program's own
//! settings, not in the structure file): how many joints it laid out,
//! how many the tower has, the two run switches that change the time
//! (Solve the clashes after the run, the plates' thickness by the checks
//! with load cases), and its time. The estimate for a run asked is the
//! **median time per joint** of the kept runs with the same switches,
//! times the joints asked — read again after every run, so it follows the
//! computer and its load. With only runs of other switches kept it is
//! scaled by the switches' measured factors ([`switch_factor`]). With no
//! run kept there is **no estimate**, and the window says so: a figure from
//! another computer would be a guess. A run of a few joints still reads the
//! tower and weighs its turns, which a large run spreads over its joints:
//! runs count as one of at least [`LEAST_JOINTS`] joints both ways.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

/// The settings key the runs are kept under.
pub const KEY: &str = "layout-times";

/// How many runs are kept.
pub const KEPT: usize = 24;

/// The least joints a run counts as (all of a smaller tower's).
pub const LEAST_JOINTS: usize = 40;

/// Solve the clashes after the run: seconds per joint the run leaves not
/// whole (measured 2026-11-26, about 20 s per joint left; the share of
/// joints left from the towers measured: about 40 %).
pub const SOLVE_PER_LEFT: f64 = 20.0;

/// The share of joints a run leaves not whole, for the estimate of Solve
/// the clashes after it (the eight private towers, 2026-12-10: 64.8 %
/// whole).
pub const SHARE_LEFT: f64 = 0.35;

/// The plates' thickness by the checks with load cases: the run's time
/// times this (measured 2026-11-30: the run's CPU 44 % more).
pub const BY_CHECKS_FACTOR: f64 = 1.44;

/// A run finished, as kept.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TimedRun {
    /// Joints asked.
    pub joints: usize,
    /// Joints of the tower.
    pub nodes: usize,
    /// Solve the clashes after the run was on.
    pub solve_left: bool,
    /// The plates' thickness by the checks with load cases (on and the
    /// tower has load cases).
    pub by_checks: bool,
    /// Its time, seconds.
    pub seconds: f64,
}

/// The runs kept, newest last.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct LayoutTimes {
    /// Newest last.
    pub runs: VecDeque<TimedRun>,
}

/// What a run asked is estimated from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum From {
    /// The median of this many runs kept with the same switches.
    Runs(usize),
    /// Runs kept with other switches, scaled by the switches' factors.
    Scaled(usize),
}

/// An estimate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Estimate {
    /// Seconds.
    pub seconds: f64,
    /// Where from.
    pub from: From,
}

/// The switches' factor on a run's time (from the measured figures): the
/// plates' thickness by the checks times [`BY_CHECKS_FACTOR`]; Solve the
/// clashes after the run adds [`SOLVE_PER_LEFT`] for each joint likely
/// left ([`SHARE_LEFT`]), given here per joint asked against
/// `per_joint`.
pub fn switch_factor(per_joint: f64, solve_left: bool, by_checks: bool) -> f64 {
    let mut f = 1.0;
    if by_checks {
        f *= BY_CHECKS_FACTOR;
    }
    if solve_left && per_joint > 0.0 {
        f += SOLVE_PER_LEFT * SHARE_LEFT / per_joint;
    }
    f
}

impl LayoutTimes {
    /// Read from the program's settings.
    pub fn load(storage: Option<&dyn eframe::Storage>) -> Self {
        storage
            .and_then(|s| eframe::get_value::<Self>(s, KEY))
            .unwrap_or_default()
    }

    /// Kept in the program's settings.
    pub fn save(&self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, KEY, self);
    }

    /// A run finished: kept (the oldest let go past [`KEPT`]).
    pub fn add(&mut self, run: TimedRun) {
        if !(run.seconds.is_finite() && run.seconds > 0.0) || run.joints == 0 {
            return;
        }
        self.runs.push_back(run);
        while self.runs.len() > KEPT {
            self.runs.pop_front();
        }
    }

    /// The estimate for `joints` joints of a tower of `nodes`, with the
    /// switches given; none while no run is kept.
    pub fn estimate(
        &self,
        joints: usize,
        nodes: usize,
        solve_left: bool,
        by_checks: bool,
    ) -> Option<Estimate> {
        // (A small run costs at least what a run of LEAST_JOINTS does.)
        let counted =
            |joints: usize, nodes: usize| joints.max(LEAST_JOINTS.min(nodes)).max(1) as f64;
        let n = counted(joints, nodes);
        let per = |r: &TimedRun| r.seconds / counted(r.joints, r.nodes);
        let mut same: Vec<f64> = self
            .runs
            .iter()
            .filter(|r| r.solve_left == solve_left && r.by_checks == by_checks)
            .map(per)
            .collect();
        if !same.is_empty() {
            return Some(Estimate {
                seconds: median(&mut same) * n,
                from: From::Runs(same.len()),
            });
        }
        if self.runs.is_empty() {
            return None;
        }
        // Other switches: brought back to none by their factors, then
        // scaled to the switches asked.
        let mut plain: Vec<f64> = self
            .runs
            .iter()
            .map(|r| {
                let p = per(r);
                // (Solve's part is per joint left: taken off first.)
                let base = if r.solve_left {
                    (p - SOLVE_PER_LEFT * SHARE_LEFT).max(p * 0.05)
                } else {
                    p
                };
                if r.by_checks {
                    base / BY_CHECKS_FACTOR
                } else {
                    base
                }
            })
            .collect();
        let p = median(&mut plain);
        Some(Estimate {
            seconds: p * switch_factor(p, solve_left, by_checks) * n,
            from: From::Scaled(plain.len()),
        })
    }
}

impl Estimate {
    /// Where it is from, for its hover.
    pub fn words_of_source(&self) -> String {
        match self.from {
            From::Runs(n) => format!(
                "The median time per joint of the last {n} run(s) with these settings on this \
                 computer, times the joints asked. A busy computer takes longer."
            ),
            From::Scaled(n) => format!(
                "No run with these ticks yet: from the last {n} run(s) with other ones on this \
                 computer, scaled by what each tick was measured to cost. It follows \
                 your computer after the first run with them."
            ),
        }
    }
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    let k = v.len() / 2;
    if v.len() % 2 == 1 {
        v[k]
    } else {
        f64::midpoint(v[k - 1], v[k])
    }
}

/// A time in words: "about 40 s", "about 4 min", "about 1 h 20 min".
pub fn about(seconds: f64) -> String {
    let s = seconds.max(1.0);
    if s < 90.0 {
        format!("about {} s", ((s / 5.0).round() * 5.0).max(5.0))
    } else if s < 3600.0 {
        format!("about {} min", (s / 60.0).round())
    } else {
        let m = (s / 60.0).round() as u64;
        format!("about {} h {} min", m / 60, m % 60)
    }
}

/// A clock time in words: "1 min 05 s", "42 s".
pub fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0).round() as u64;
    if seconds < 1.0 {
        "less than 1 s".into()
    } else if s < 60 {
        format!("{s} s")
    } else if s < 3600 {
        format!("{} min {:02} s", s / 60, s % 60)
    } else {
        format!("{} h {:02} min", s / 3600, (s % 3600) / 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(joints: usize, seconds: f64, solve_left: bool, by_checks: bool) -> TimedRun {
        TimedRun {
            joints,
            nodes: 900,
            solve_left,
            by_checks,
            seconds,
        }
    }

    /// No run kept: no estimate; then the median per joint of the runs
    /// with the same switches; other switches scaled by their factors;
    /// small runs counted as one of LEAST_JOINTS; at most KEPT kept.
    #[test]
    fn the_estimate_follows_the_runs_kept() {
        let mut t = LayoutTimes::default();
        assert_eq!(t.estimate(884, 884, false, false), None);
        t.add(run(800, 400.0, false, false));
        t.add(run(400, 100.0, false, false));
        // (10 joints: as LEAST_JOINTS, 1 s each.)
        t.add(run(10, LEAST_JOINTS as f64, false, false));
        // Per joint 0.5, 0.25, 1.0: median 0.5.
        let e = t.estimate(200, 900, false, false).unwrap();
        assert_eq!(e.from, From::Runs(3));
        assert!((e.seconds - 100.0).abs() < 1e-9);
        // With the checks: scaled.
        let e = t.estimate(200, 900, false, true).unwrap();
        assert_eq!(e.from, From::Scaled(3));
        assert!((e.seconds - 100.0 * BY_CHECKS_FACTOR).abs() < 1e-6);
        // Solving the joints left: so much per joint left more.
        let s = t.estimate(200, 900, true, false).unwrap();
        assert!((s.seconds - 200.0 * (0.5 + SOLVE_PER_LEFT * SHARE_LEFT)).abs() < 1e-6);
        // A small run costs at least as one of LEAST_JOINTS joints; on a
        // tower smaller than that, as its joints.
        let e = t.estimate(1, 900, false, false).unwrap();
        assert!((e.seconds - 0.5 * LEAST_JOINTS as f64).abs() < 1e-9);
        let e = t.estimate(1, 5, false, false).unwrap();
        assert!((e.seconds - 2.5).abs() < 1e-9);
        for _ in 0..40 {
            t.add(run(500, 50.0, false, false));
        }
        assert_eq!(t.runs.len(), KEPT);
        // Nothing kept from a run of no time or no joints.
        t.add(run(0, 5.0, false, false));
        t.add(run(5, 0.0, false, false));
        assert_eq!(t.runs.len(), KEPT);
    }

    #[test]
    fn times_in_words() {
        assert_eq!(about(12.0), "about 10 s");
        assert_eq!(about(250.0), "about 4 min");
        assert_eq!(about(4800.0), "about 1 h 20 min");
        assert_eq!(clock(65.0), "1 min 05 s");
        assert_eq!(clock(42.4), "42 s");
    }
}
