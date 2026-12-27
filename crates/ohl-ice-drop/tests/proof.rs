// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A run that does not prove itself gives no number.

mod common;

use common::*;
use ohl_core::budget::Budget;
use ohl_ice_drop::chain::{Bar, Chain};
use ohl_ice_drop::follow::{ENOUGH_BARS, NoResult, PERIODS, Ready, follow, rises};
use ohl_ice_drop::law::Law;

/// Masses, each on its own bar 2 m long, without weight, let go `out` m
/// from the point the bars turn about.
fn masses(both_ways: bool, stiffness: f64, out: &[f64]) -> Ready {
    let mut nodes = vec![fixed([0.0; 3])];
    nodes.extend(out.iter().map(|o| free([0.0, 0.0, -o], 10.0, [0.0; 3])));
    let chain = Chain {
        nodes,
        bars: (1..=out.len())
            .map(|j| Bar {
                i: 0,
                j,
                length: 2.0,
                law: 0,
            })
            .collect(),
        laws: vec![Law::straight(stiffness, both_ways)],
    };
    Ready {
        start: chain.places(),
        chain,
        rises: vec![vec![1]],
        pulls: vec![vec![0]],
        period: std::f64::consts::TAU * (10.0 * 2.0 / stiffness).sqrt(),
    }
}

/// A bar that pushes and is shot through the point it turns about: its push
/// changes direction within a step, however short, so the energy is not
/// kept. No number, and the reason says so.
#[test]
fn energy_not_kept_gives_no_result() {
    let r = follow(
        |_| Ok(masses(true, 1e4, &[6.1, 6.7, 7.3, 7.9])),
        0.0,
        &PERIODS,
        &Budget::new(),
    );
    match r {
        Err(NoResult::NotProven(m)) => {
            assert!(m.contains("did not keep its energy"), "{m}");
            assert!(m.contains("simplified method"), "{m}");
        }
        other => panic!("{other:?}"),
    }
}

/// A result that keeps changing with the number of bars gives no number,
/// and the reason says by how much; one that stays does.
#[test]
fn a_result_that_changes_with_the_bars_gives_no_result() {
    // (As if the mass were farther out the finer it is divided.)
    let r = follow(
        |n| Ok(masses(false, 1e4, &[2.0 + 0.002 * n as f64])),
        0.0,
        &PERIODS,
        &Budget::new(),
    );
    match r {
        Err(NoResult::NotProven(m)) => {
            assert!(m.contains("still changes with shorter bars"), "{m}");
            assert!(m.contains("from 128 to 256 bars"), "{m}");
        }
        other => panic!("{other:?}"),
    }
    let f = follow(
        |_| Ok(masses(false, 1e4, &[2.3])),
        0.0,
        &PERIODS,
        &Budget::new(),
    )
    .unwrap();
    // (The same mass: only its time step may differ.)
    assert!(f.bars == ENOUGH_BARS && f.change <= 0.01 && f.pull_proven);
}

/// Two divisions that agree by chance while both are too coarse are not
/// taken: a slack wire's sharp top changes by under 1 % from 32 to 64 bars,
/// then by 5 % to 128. What is given, with the last change on top, reaches
/// the top of a division twice as fine.
#[test]
fn a_chance_agreement_of_coarse_divisions_is_not_taken() {
    let s = Spans::new(&[400.0], 25e3, 40.0, &[0]);
    let f = follow(
        |n| s.ready(n).map(|r| r.0),
        0.0,
        &PERIODS[..1],
        &Budget::new(),
    )
    .unwrap();
    // With 512 bars, calculated once.
    let finer = 11.037;
    let top = rises(&f.ready, &f.seen)[0];
    println!("{} bars {top:.3} + {:.3} m", f.bars, f.rise_more[0]);
    assert!(f.bars >= ENOUGH_BARS);
    assert!(top < finer && top + f.rise_more[0] >= finer);
}

/// Pulls that keep changing where the rises stay: the rises are proven, the
/// pulls are not.
#[test]
fn only_the_pulls_are_withheld_where_only_they_change() {
    let f = follow(
        |n| {
            // The same swing with a mass and a bar as many times stiffer.
            let mut r = masses(false, 1e4 * n as f64, &[2.3]);
            r.chain.nodes[1].mass *= n as f64;
            r.period = 0.3;
            Ok(r)
        },
        0.0,
        &PERIODS,
        &Budget::new(),
    )
    .unwrap();
    assert!(!f.pull_proven && f.pull_change > 0.4, "{}", f.pull_change);
    assert!(f.change < 1e-9, "{}", f.change);
}
