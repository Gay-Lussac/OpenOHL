// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Invented spans against two other calculations.

mod common;

use common::*;
use ohl_core::budget::Budget;
use ohl_ice_drop::follow::{PERIODS, follow, pulls, rises};

/// A span between held ends that sheds its ice: the jump over the rise at
/// rest over 1.25 slowest periods, beside a calculation of another kind done
/// apart (forty modes of the span, no damping, the wire's pull the same
/// along the span). Alone, and as five spans on strings that all shed.
#[test]
fn the_jump_agrees_with_a_calculation_by_modes() {
    let mut worst = compare(1, &CASES);
    // (The two whose wire goes slack take long as five spans.)
    worst = worst.max(compare(5, &CASES[..4]));
    assert!(worst < 0.01, "{worst}");
}

/// The two that go slack, as five spans.
#[test]
#[ignore = "takes long"]
fn five_slack_spans_agree_with_a_calculation_by_modes() {
    let worst = compare(5, &CASES[4..]);
    assert!(worst < 0.01, "{worst}");
}

/// Span m, bare pull N, ice N/m, jump over the rise at rest by modes.
const CASES: [(f64, f64, f64, f64); 6] = [
    (300.0, 25e3, 20.0, 2.569),
    (300.0, 25e3, 2.0, 2.286),
    (200.0, 20e3, 20.0, 2.692),
    (400.0, 30e3, 20.0, 2.573),
    (400.0, 25e3, 40.0, 3.413),
    (150.0, 12e3, 60.0, 3.612),
];

fn compare(spans: usize, cases: &[(f64, f64, f64, f64)]) -> f64 {
    let mut worst: f64 = 0.0;
    for &(span, pull, ice, modes) in cases {
        let shed: Vec<usize> = (0..spans).collect();
        let s = Spans::new(&vec![span; spans], pull, ice, &shed);
        let t = std::time::Instant::now();
        let make = |n| s.ready(n).map(|r| r.0);
        let f = match follow(make, 0.0, &PERIODS[..1], &Budget::new()) {
            Ok(f) => f,
            Err(e) => {
                println!("{spans} x {span} {pull} {ice}: {:.1?} {e}", t.elapsed());
                worst = 9.0;
                continue;
            }
        };
        let mid = f.ready.rises[spans / 2][f.bars / 2];
        let jump = f.seen.highest[mid].value - f.ready.start[mid][2];
        let ratio = jump / s.rise(spans / 2, f.bars);
        println!(
            "{spans} x {span} m {:.0} kN {ice} N/m: modes {modes:.3} chain {ratio:.3} \
                 ({:+.1} %), jump {jump:.3} most {:.3}, {} bars, change {:.2} % pulls {:.2} %, \
                 late {:.2} % {:.2} %, energy {:.1e}, {:.1} s = {} periods, step {:.2} ms, {} \
                 runs {:.2?}, pulls {:.1?} kN",
            pull / 1e3,
            100.0 * (ratio / modes - 1.0),
            rises(&f.ready, &f.seen)
                .iter()
                .fold(0.0, |m: f64, x| m.max(*x)),
            f.bars,
            100.0 * f.change,
            100.0 * f.pull_change,
            100.0 * f.late,
            100.0 * f.late_pull,
            f.seen.energy_error,
            f.seen.seconds,
            f.periods,
            1e3 * f.time_step,
            f.runs,
            t.elapsed(),
            pulls(&f.ready, &f.seen)
                .iter()
                .map(|p| p / 1e3)
                .collect::<Vec<_>>()
        );
        worst = worst.max((ratio / modes - 1.0).abs());
    }
    worst
}
