// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

use std::f64::consts::PI;

use super::*;
use crate::fine::Fine;
use crate::group::Pile;

/// From, to, bending stiffness, springs at both ends.
fn beam(of: &[(f64, f64, f64, [f64; 2])]) -> Beam {
    Beam {
        stretches: (of.iter())
            .map(|&(from, to, bending, springs)| Stretch {
                from,
                to,
                bending: [bending; 2],
                springs,
                limits: None,
            })
            .collect(),
        down: 0.0,
    }
}

/// Four upright piles at the corners of a square, as stiff along as `along`.
fn four(along: f64) -> Group {
    Group {
        piles: [[1.5, 1.5], [-1.5, 1.5], [-1.5, -1.5], [1.5, -1.5]]
            .map(|head| Pile {
                head,
                axis: [0.0, 0.0, 1.0],
                stiffness: [along; 2],
                across: None,
            })
            .to_vec(),
        bed: None,
    }
}

/// The push on each of four such piles: with the pad free to move, and held.
fn found(beam: &Beam, turns: bool) -> [f64; 2] {
    let column = Column {
        beam: beam.clone(),
        turns,
    };
    let p = pushes(&four(1e10), &vec![column; 4], 0.0);
    assert!(p.pushes.iter().all(|v| *v == p.pushes[0]), "{p:?}");
    [p.pushes[0], p.held[0]]
}

/// `got` is `right` less what is taken off, and never above it.
fn just_below(got: f64, right: f64) {
    let share = got / right;
    assert!((0.987..0.992).contains(&share), "{got} against {right}");
}

/// Euler's columns: no ground beside.
#[test]
fn columns_without_ground() {
    let (ei, long) = (1e6, 5.0);
    let bar = beam(&[(0.0, long, ei, [0.0; 2])]);
    let euler = PI * PI * ei / (long * long);
    // Turning freely at both ends; the pad holds nothing then.
    let [free, held] = found(&bar, true);
    just_below(held, euler);
    assert_eq!(free, 0.0);
    // Turning with the pad alone: tan x = x, and twice as long when it moves.
    let [sways, held] = found(&bar, false);
    just_below(held, 4.493_409_f64.powi(2) * ei / (long * long));
    just_below(sways, euler / 4.0);
}

/// A long bar in even ground: 2 √(EI k) however its head is held sideways,
/// half of it with a head that moves and turns freely.
#[test]
fn a_long_bar_in_even_ground() {
    let (ei, k) = (25e3, 4e5);
    let bar = beam(&[(0.0, 30.0, ei, [k; 2])]);
    let whole = 2.0 * (ei * k).sqrt();
    let [free, held] = found(&bar, true);
    just_below(held, whole);
    just_below(free, whole / 2.0);
    let [sways, held] = found(&bar, false);
    just_below(held, whole);
    just_below(sways, whole);
}

/// A casing that ends in a soft layer, firmer ground growing with the depth
/// below: against a solve of the whole matrix by its eigenvalues, elements of
/// 25 mm.
#[test]
fn a_casing_that_ends_in_a_soft_layer() {
    let pile = beam(&[
        (0.0, 1.0, 3.4e6, [3e6; 2]),
        (1.0, 4.0, 3.4e6, [4e5; 2]),
        (4.0, 5.0, 9e4, [4e5; 2]),
        (5.0, 11.0, 9e4, [6e6, 9e6]),
    ]);
    let [free, held] = found(&pile, true);
    just_below(held, 946_713.0);
    just_below(free, 868_391.0);
    let [sways, held] = found(&pile, false);
    just_below(held, 959_070.0);
    just_below(sways, 942_750.0);
}

/// A load above the heads tips the pad as its piles give along their axes:
/// 4 k a² = 4 P h.
#[test]
fn a_load_that_leans_on_tips_the_pad() {
    let firm = beam(&[(0.0, 9.0, 1e6, [5e7; 2])]);
    let columns = vec![
        Column {
            beam: firm,
            turns: true
        };
        4
    ];
    let (along, above) = (1e6, 4.0);
    let p = pushes(&four(along), &columns, above);
    just_below(p.pushes[0], along * 1.5 * 1.5 / above);
    // Pulled more softly than pushed: the softer counts.
    let mut group = four(along);
    for p in &mut group.piles {
        p.stiffness = [along / 2.0, along];
    }
    let half = pushes(&group, &columns, above);
    just_below(half.pushes[0], along / 2.0 * 1.5 * 1.5 / above);
}

/// One pile whose head turns only with the pad carries it like a flagpole: it
/// tips once push times height is more than the moment the ground holds a long
/// bar with per tilt, its head free to go aside: E I β, β⁴ = k / 4 E I.
#[test]
fn one_pile_holds_a_pad_like_a_flagpole() {
    let (bends, springs, above) = (1e6, 4e6, 40.0);
    let beam = beam(&[(0.0, 30.0, bends, [springs; 2])]);
    let one = |turns| {
        let mut group = four(1e9);
        group.piles.truncate(1);
        group.piles[0].head = [0.0; 2];
        let columns = [Column {
            beam: beam.clone(),
            turns,
        }];
        pushes(&group, &columns, above)
    };
    let beta = (springs / (4.0 * bends)).powf(0.25);
    let p = one(false).pushes[0];
    let tips = bends * beta / above;
    assert!((0.9..1.0).contains(&(p / tips)), "{p} against {tips}");
    assert_eq!(one(true).pushes[0], 0.0);
}

/// Divided finer the push falls, and by less than what is taken off.
#[test]
fn finer_elements_change_little() {
    let piles = [
        beam(&[(0.0, 5.0, 1e6, [0.0; 2])]),
        beam(&[(0.0, 30.0, 25e3, [4e5; 2])]),
        beam(&[(0.0, 3.0, 3.4e6, [2e5; 2]), (3.0, 11.0, 9e4, [2e7; 2])]),
        beam(&[
            (0.0, 2.0, 25e3, [8e6; 2]),
            (2.0, 2.3, 25e3, [1e5; 2]),
            (2.3, 14.0, 25e3, [8e6; 2]),
        ]),
        beam(&[(0.0, 4.0, 3.4e6, [0.0, 4e5]), (4.0, 20.0, 9e4, [4e5, 9e6])]),
    ];
    for beam in piles {
        for turns in [false, true] {
            let column = Column {
                beam: beam.clone(),
                turns,
            };
            let of = |times: f64| {
                column.alone_in(
                    Fine {
                        times,
                        ..Fine::RULE
                    },
                    1e-7,
                )
            };
            let (rule, fine) = (of(1.0), of(8.0));
            let over = rule / fine - 1.0;
            assert!((-1e-6..2e-3).contains(&over), "{over:e}: {beam:?}");
        }
    }
}

/// The springs at every place the softest within so far, the casing as given.
#[test]
fn borders_and_casing_taken_off() {
    let pile = beam(&[
        (0.0, 2.0, 9.0, [8.0; 2]),
        (2.0, 2.2, 9.0, [1.0; 2]),
        (2.2, 9.0, 9.0, [6.0, 74.0]),
    ]);
    let soft = softened(&pile, &[(2.5, 5.0), (9.0, 3.0)], 0.5);
    let k = |z: f64| soft.ground_at(z).0;
    for (z, right) in [
        (0.2, 8.0),
        (1.49, 8.0),
        (1.51, 1.0),
        (2.69, 1.0),
        (2.71, 6.0 + 10.0 * 0.01),
        (5.0, 6.0 + 10.0 * 2.3),
        (9.0, 6.0 + 10.0 * 6.3),
    ] {
        assert!((k(z) - right).abs() < 1e-6, "{z}: {} not {right}", k(z));
    }
    let ends = (soft.stretches.iter()).filter(|s| s.bending == [5.0; 2]);
    assert_eq!(ends.map(|s| s.to).fold(0.0, f64::max), 2.5);
    assert_eq!(soft.length(), 9.0);
    // Nothing taken off: the same ground.
    let same = softened(&pile, &[(9.0, 9.0)], 0.0);
    for z in [0.1, 1.9, 2.1, 2.3, 7.7] {
        assert!((same.ground_at(z).0 - pile.ground_at(z).0).abs() < 1e-9);
    }
    // Soft ground just below the toe reaches up round it.
    let deeper = beam(&[(0.0, 7.2, 9.0, [8.0; 2]), (7.2, 7.5, 0.0, [1.0; 2])]);
    let soft = softened(&deeper, &[(7.0, 3.0)], 0.5);
    assert_eq!(soft.length(), 7.0);
    assert_eq!([6.6, 6.8].map(|z| soft.ground_at(z).0), [8.0, 1.0]);
    // A casing shorter than that is gone.
    let bare = softened(&pile, &[(-0.1, 5.0), (9.0, 3.0)], 0.5);
    assert!(bare.stretches.iter().all(|s| s.bending == [3.0; 2]));
}

/// More ground, more steel, a longer casing: never a smaller push. What
/// borders and casing taken off rest on.
#[test]
fn stiffer_never_buckles_sooner() {
    let of = |casing: f64, soft: [f64; 2], k: f64| {
        let pile = beam(&[
            (0.0, soft[0], 1.0, [3e6; 2]),
            (soft[0], soft[1], 1.0, [k; 2]),
            (soft[1], 11.0, 1.0, [6e6; 2]),
        ]);
        let pile = softened(&pile, &[(casing, 3.4e6), (11.0, 9e4)], 0.0);
        [true, false].map(|turns| found(&pile, turns)).concat()
    };
    let more = |a: &[f64], b: &[f64]| {
        assert!(
            a.iter().zip(b).all(|(a, b)| *a >= b * (1.0 - 2.0 * CLOSE)),
            "{a:?} {b:?}"
        );
    };
    for casing in [1.0, 2.5, 4.0, 6.0] {
        let at = of(casing, [2.0, 4.0], 4e5);
        more(&of(casing + 0.5, [2.0, 4.0], 4e5), &at);
        more(&at, &of(casing, [1.5, 4.5], 4e5));
        more(&of(casing, [2.0, 4.0], 8e5), &at);
    }
}
