// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The chain against cases worked out by hand.

mod common;

use common::*;
use ohl_core::budget::Budget;
use ohl_ice_drop::chain::{Bar, Chain, Motion};
use ohl_ice_drop::law::Law;

/// A mass hanging on one string, its ice gone at once: a spring let go. By
/// hand: the static rise is ice weight / k, the mass rises to twice it, the
/// string pulls least at the top (weight less ice weight), most at the start
/// (weight with ice), and the period is 2π √(m/k).
#[test]
fn one_mass_on_a_string_rises_twice_its_rise_at_rest() {
    let (own, ice, k) = (200.0, 60.0, 4e5);
    let length = 2.5;
    let stretched = |m: f64| length + m * G / k;
    let hang = |m: f64| Chain {
        nodes: vec![
            fixed([0.0, 0.0, 0.0]),
            free([0.0, 0.0, -stretched(own + ice)], m, [0.0, 0.0, -m * G]),
        ],
        bars: vec![Bar {
            i: 0,
            j: 1,
            length,
            law: 0,
        }],
        laws: vec![Law::straight(k * length, false)],
    };
    let budget = Budget::new();
    let iced = hang(own + ice).at_rest(&budget).unwrap();
    assert!((iced[1][2] + stretched(own + ice)).abs() < 1e-9);
    let bare = hang(own);
    let rest = bare.at_rest(&budget).unwrap();
    let rise = rest[1][2] - iced[1][2];
    assert!((rise - ice * G / k).abs() < 1e-9, "{rise}");
    let period = std::f64::consts::TAU * (own / k).sqrt();
    let motion = Motion {
        marks: vec![10.0 * period],
        step: 0.02,
        damping: 0.0,
        over: 0.0,
    };
    let moved = bare.let_go(&iced, &motion, &budget).unwrap();
    let top = moved.seen[0].highest[1];
    let jump = top.value - iced[1][2];
    assert!((jump / rise - 2.0).abs() < 1e-3, "{}", jump / rise);
    // The first top is half a period after the drop (any later one as high).
    let halves = top.time / (0.5 * period);
    assert!(
        (halves - halves.round()).abs() < 0.02 && halves.round() % 2.0 == 1.0,
        "{halves}"
    );
    assert!((moved.seen[0].pulls[0].value - (own + ice) * G).abs() < 1e-6);
    assert!(
        moved.seen[0].energy_error < 1e-3,
        "{}",
        moved.seen[0].energy_error
    );
}

/// The largest pull by hand, in energy: a mass let fall onto its string
/// from `up` above where the string is just tight. m g (up + s) = k s²/2,
/// so the pull k s = m g (1 + √(1 + 2 k up / (m g))). (A string goes slack,
/// so the mass falls freely first.)
#[test]
fn a_mass_caught_by_its_string_pulls_as_by_energy() {
    let (m, k, length, up) = (150.0, 5e5, 3.0, 0.4);
    let chain = Chain {
        nodes: vec![
            fixed([0.0; 3]),
            free([0.0, 0.0, -length + up], m, [0.0, 0.0, -m * G]),
        ],
        bars: vec![Bar {
            i: 0,
            j: 1,
            length,
            law: 0,
        }],
        laws: vec![Law::straight(k * length, false)],
    };
    let motion = Motion {
        marks: vec![3.0],
        step: 0.02,
        damping: 0.0,
        over: 0.0,
    };
    let moved = chain
        .let_go(&chain.places(), &motion, &Budget::new())
        .unwrap();
    let hand = m * G * (1.0 + (1.0 + 2.0 * k * up / (m * G)).sqrt());
    let pull = moved.seen[0].pulls[0].value;
    assert!((pull / hand - 1.0).abs() < 2e-3, "{pull} by hand {hand}");
    assert!(moved.seen[0].slack[0]);
    assert!(
        moved.seen[0].energy_error < 1e-3,
        "{}",
        moved.seen[0].energy_error
    );
}

/// A mass on a level taut wire of two bars, let go: at every moment energy
/// says how far it falls and what the wire then pulls. By hand, no weight of
/// the wire: m g f = 2 · EA (l₁ − l₀)² / (2 l₀), l₁ = √(a² + f²).
#[test]
fn a_wire_catching_a_mass_pulls_as_by_energy() {
    let (m, ea, a, h) = (100.0, 30e6, 50.0, 10e3);
    let l0 = a / (1.0 + h / ea);
    let chain = Chain {
        nodes: vec![
            fixed([0.0; 3]),
            free([a, 0.0, 0.0], m, [0.0, 0.0, -m * G]),
            fixed([2.0 * a, 0.0, 0.0]),
        ],
        bars: vec![
            Bar {
                i: 0,
                j: 1,
                length: l0,
                law: 0,
            },
            Bar {
                i: 1,
                j: 2,
                length: l0,
                law: 0,
            },
        ],
        laws: vec![Law::straight(ea, false)],
    };
    let stored = |f: f64| {
        let e = |l: f64| ea * (l - l0).powi(2) / l0;
        e(a.hypot(f)) - e(a)
    };
    // The lowest place, by halving.
    let (mut lo, mut hi) = (0.1, 20.0);
    for _ in 0..80 {
        let f = 0.5 * (lo + hi);
        if stored(f) < m * G * f {
            lo = f
        } else {
            hi = f
        }
    }
    let hand = ea * (a.hypot(lo) / l0 - 1.0);
    let motion = Motion {
        marks: vec![30.0],
        step: 0.05,
        damping: 0.0,
        over: 0.0,
    };
    let moved = chain
        .let_go(&chain.places(), &motion, &Budget::new())
        .unwrap();
    let pull = moved.seen[0].pulls[0].value;
    assert!((pull / hand - 1.0).abs() < 1e-3, "{pull} by hand {hand}");
    assert!(
        moved.seen[0].energy_error < 1e-3,
        "{}",
        moved.seen[0].energy_error
    );
}
