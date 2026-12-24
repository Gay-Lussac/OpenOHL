// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The second-order moments of a pole **at every height** (2026-12-24;
//! before, the ratio at the ground line on the moment at every height):
//! against an integration of the bent axis that shares nothing with the
//! frame model, and over many invented poles what must always hold.

use crate::pole::{
    Pole, PoleLoad, PoleLoading, ShaftAnswer, ShaftCode, ShaftForces, ShaftInput, check_pole_cases,
};
use crate::{PoleCheck, check_pole, default_budget};
use std::cell::RefCell;

fn pole(more: &str) -> Pole {
    Pole::parse(&format!(
        "id = \"p\"\nmaterial = \"wood\"\nlength = \"14 m\"\nembedment = \"2 m\"\n\
         top_diameter = \"190 mm\"\nground_diameter = \"290 mm\"\nelasticity = \"11 GPa\"\n\
         density = \"650 kg/m3\"\ndrag = 1.0\n{more}"
    ))
    .unwrap()
}

fn load(x: f64, z: f64, force: [f64; 3]) -> PoleLoad {
    PoleLoad {
        point: [x, 0.0, z],
        force,
        moment: [0.0; 3],
    }
}

/// The moment about y at each of the 41 heights with the pole bent, by
/// integrating its curvature M/(E I) twice over 2 400 pieces, again until
/// the axis stays: `h` N across and `v` N down at 11.5 m, `arm` m off the
/// axis, and the pole's own weight.
fn integrated(h: f64, v: f64, arm: f64) -> Vec<f64> {
    const N: usize = 2400;
    let (top, at) = (12.0, 11.5);
    let dz = top / N as f64;
    let z = |k: usize| k as f64 * dz;
    let d = |z: f64| 0.29 - 0.1 * z / top;
    let ei = |z: f64| 11e9 * std::f64::consts::PI / 64.0 * d(z).powi(4);
    let node = (at / dz).round() as usize;
    let mut u = vec![0.0; N + 1];
    loop {
        let mut m = vec![0.0; N + 1];
        let (mut weight, mut turned) = (0.0, 0.0);
        for k in (0..=N).rev() {
            let share = if k == 0 || k == N { 0.5 } else { 1.0 };
            let w =
                share * dz * std::f64::consts::PI / 4.0 * d(z(k)).powi(2) * 650.0 * crate::model::G;
            weight += w;
            turned += w * u[k];
            m[k] = turned - weight * u[k];
            if k < node {
                m[k] += h * (at - z(k)) + v * (arm + u[node] - u[k]);
            }
        }
        let mut next = vec![0.0; N + 1];
        let mut slope = 0.0;
        for k in 1..=N {
            let before = slope;
            slope += dz * (m[k - 1] / ei(z(k - 1)) + m[k] / ei(z(k))) / 2.0;
            next[k] = next[k - 1] + dz * (before + slope) / 2.0;
        }
        let moved = u
            .iter()
            .zip(&next)
            .fold(0.0, |a: f64, (x, y)| a.max((x - y).abs()));
        assert!(next[N].abs() < 5.0, "it buckles");
        u = next;
        if moved < 1e-10 {
            return (0..=40).map(|k| m[k * N / 40]).collect();
        }
    }
}

/// An arm on one side with 12 kN down, a pull the other way: the moments at
/// the ground line cancel more and more, the one under the arm stays. And a
/// slender case, 30 kN down on the axis: above the ground line the bending
/// adds a larger share than at it. The usages of the wood pole (30 MPa) by
/// the integration, %; the program gave before 102.8, 465, 6.3, 59.3, 89.7.
#[test]
fn a_poles_moments_at_every_height() {
    let p = pole("fibre_stress = \"30 MPa\"\n");
    for (across, down, arm, usage, at) in [
        (0.0, 12e3, 1.2, 0.6669, 11.4),
        (-1.2e3, 12e3, 1.2, 0.6585, 11.4),
        (-1.5e3, 12e3, 1.2, 0.6563, 11.4),
        (-2.0e3, 12e3, 1.2, 0.6528, 11.4),
        (2.0e3, 30e3, 0.0, 1.0318, 4.5),
    ] {
        let loads = [load(arm, 11.5, [across, 0.0, -down])];
        let m = integrated(across, down, arm);
        let c = check_pole(&p, &loads, [0.0; 2], 1.0, true, &default_budget()).unwrap();
        assert!((c.usage / usage - 1.0).abs() < 5e-3, "{c:?}");
        assert!((c.height - at).abs() < 0.01, "{c:?}");
        let k = (c.height / 0.3).round() as usize;
        assert!((c.moment / m[k] - 1.0).abs() < 5e-3, "{c:?} {}", m[k]);
        // (The frame's twelve steps of the taper are a little softer: 0.5 %
        // more in the last case, near its buckling load.)
        // At the ground line the moment in balance, turned over in the
        // third case (−0.28 kN m, first order −2.85).
        let ground = c.ground_second_order.unwrap();
        assert!(ground[0].abs() < 1e-6, "{ground:?}");
        assert!(
            (ground[1] - m[0]).abs() < 6e-3 * c.moment.max(m[0]),
            "{ground:?} {}",
            m[0]
        );
        assert!(c.p_delta && c.governs.contains(" there)"), "{}", c.governs);
    }
}

/// Moments that cancel exactly at the ground line: 12 kN down at 1.2 m,
/// 14.4 kN m, against 1 252.17 N across at 11.5 m. Before, no second order
/// at all; and a load on the axis alone still buckles it.
#[test]
fn no_first_order_moment_at_the_ground_line() {
    let p = pole("fibre_stress = \"30 MPa\"\n");
    let budget = default_budget();
    let across = -12e3 * 1.2 / 11.5;
    let m = integrated(across, 12e3, 1.2);
    let loads = [load(1.2, 11.5, [across, 0.0, -12e3])];
    let c = check_pole(&p, &loads, [0.0; 2], 1.0, true, &budget).unwrap();
    assert!(c.ground_moment < 1e-6, "{c:?}");
    let ground = c.ground_second_order.unwrap()[1];
    assert!(
        m[0] > 2e3 && (ground / m[0] - 1.0).abs() < 1e-2,
        "{ground} {}",
        m[0]
    );
    // (Load on the axis only: no moment, first or second order, or none.)
    let on_axis = |down: f64| {
        let loads = [load(0.0, 11.5, [0.0, 0.0, -down])];
        check_pole(&p, &loads, [0.0; 2], 1.0, true, &budget).unwrap()
    };
    let c = on_axis(20e3);
    assert_eq!((c.usage, c.amplification), (0.0, 1.0), "{c:?}");
    let c = on_axis(90e3);
    assert!(
        c.usage.is_infinite() && c.governs.contains("buckles"),
        "{c:?}"
    );
    assert_eq!(c.ground_second_order, None);
}

/// A code that keeps the forces it is asked about.
struct Probe(RefCell<Vec<ShaftForces>>);

impl ShaftCode for Probe {
    fn check_shaft(&self, input: &ShaftInput) -> Result<ShaftAnswer, String> {
        *self.0.borrow_mut() = input.cases[0].forces.clone();
        Err("asked".into())
    }
}

/// Numbers that look random, the same every run (a linear congruence).
struct Dice(u64);

impl Dice {
    fn next(&mut self, from: f64, to: f64) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        from + (to - from) * ((self.0 >> 11) as f64 / (1u64 << 53) as f64)
    }
}

/// Over 400 invented poles, straight and leaning, with loads and wind every
/// way: at no height is the moment or the shear a design code is given below
/// the first-order one; loads and lean the other way round give the same;
/// with the vertical loads and the weight gone nothing is added; and the
/// moment falls short of the balance nowhere (the slope of the second-order
/// moment is the shear square to the axis).
#[test]
fn second_order_forces_over_many_poles() {
    let mut d = Dice(20_261_224);
    let budget = default_budget();
    let p = pole("strength_class = \"C24\"\n");
    let (mut added, mut buckled) = (0, 0);
    for case in 0..400 {
        let mut loads: Vec<PoleLoad> = (0..1 + case % 3)
            .map(|_| PoleLoad {
                point: [d.next(-2.0, 2.0), d.next(-1.0, 1.0), d.next(4.0, 12.0)],
                force: [
                    d.next(-3e3, 3e3),
                    d.next(-3e3, 3e3),
                    d.next(-14e3, if case % 5 == 0 { 14e3 } else { 0.0 }),
                ],
                moment: [d.next(-1e3, 1e3), d.next(-1e3, 1e3), 0.0],
            })
            .collect();
        let wind = [d.next(-900.0, 900.0), d.next(-900.0, 900.0)];
        let lean = if case % 2 == 0 {
            [0.0; 2]
        } else {
            [d.next(-0.03, 0.03), d.next(-0.03, 0.03)]
        };
        let ask = |loads: &[PoleLoad], turn: f64, p_delta: bool, weight: f64| {
            let probe = Probe(RefCell::new(Vec::new()));
            let turned: Vec<PoleLoad> = loads
                .iter()
                .map(|l| PoleLoad {
                    point: [turn * l.point[0], turn * l.point[1], l.point[2]],
                    force: [turn * l.force[0], turn * l.force[1], l.force[2]],
                    moment: [turn * l.moment[0], turn * l.moment[1], l.moment[2]],
                })
                .collect();
            let loading = PoleLoading {
                name: "c",
                loads: &turned,
                wind: wind.map(|w| turn * w),
                strength: 1.0,
                self_weight: weight,
                lean: lean.map(|l| turn * l),
            };
            let r: Vec<Result<PoleCheck, String>> =
                check_pole_cases(&p, &[loading], p_delta, &probe, &budget);
            let buckles = r[0].as_ref().is_ok_and(|c| c.usage.is_infinite());
            (probe.0.into_inner(), buckles)
        };
        let (first, _) = ask(&loads, 1.0, false, 1.0);
        let (second, buckles) = ask(&loads, 1.0, true, 1.0);
        if buckles {
            buckled += 1;
            assert!(ask(&loads, -1.0, true, 1.0).1);
            continue;
        }
        let (mirrored, _) = ask(&loads, -1.0, true, 1.0);
        let scale = first.iter().fold(0.0, |a: f64, f| a.max(f.moment));
        for ((a, b), c) in first.iter().zip(&second).zip(&mirrored) {
            assert!(
                b.moment >= a.moment && b.shear >= a.shear,
                "{case} {a:?} {b:?}"
            );
            assert_eq!((a.axial, a.torsion), (b.axial, b.torsion));
            assert!(
                (b.moment - c.moment).abs() < 1e-7 * scale,
                "{case} {b:?} {c:?}"
            );
            assert!(
                (b.shear - c.shear).abs() < 1e-6 * scale,
                "{case} {b:?} {c:?}"
            );
            if b.moment > 1.02 * a.moment {
                added += 1;
            }
        }
        // Without anything vertical: first order (the moment's arm of the
        // vertical forces is gone with them).
        loads.iter_mut().for_each(|l| l.force[2] = 0.0);
        let (first, _) = ask(&loads, 1.0, false, 0.0);
        let (second, _) = ask(&loads, 1.0, true, 0.0);
        for (a, b) in first.iter().zip(&second) {
            // (Leaning, the loads across have a part along the axis: of
            // the lean's square.)
            let part = if lean == [0.0; 2] { 1e-5 } else { 1e-3 };
            assert!(
                (a.moment - b.moment).abs() < part * scale,
                "{case} {a:?} {b:?}"
            );
        }
    }
    assert!(added > 2000, "{added}");
    assert!(buckled < 40, "{buckled}");
}

/// The shear square to the bent axis: V = H + N s, and it is the slope of
/// the second-order moment (dM/dz = −V) — a load across and down at the
/// top, no weight.
#[test]
fn the_shear_is_the_slope_of_the_moment() {
    let mut p = pole("strength_class = \"C24\"\n");
    p.density = 0.0;
    let probe = Probe(RefCell::new(Vec::new()));
    let loads = [load(0.0, 12.0, [2e3, 0.0, -20e3])];
    let _ = check_pole_cases(
        &p,
        &[PoleLoading {
            name: "c",
            loads: &loads,
            wind: [0.0; 2],
            strength: 1.0,
            self_weight: 1.0,
            lean: [0.0; 2],
        }],
        true,
        &probe,
        &default_budget(),
    );
    let f = probe.0.into_inner();
    // Nodes every metre: ten of the heights checked, 0.3 m apart, 3 m (the
    // last three metres end at the load: nothing is above the top).
    for k in [0, 10, 20] {
        let slope = (f[k].moment - f[k + 10].moment) / 3.0;
        let shear = (k..=k + 10)
            .map(|i| f[i].shear * if i == k || i == k + 10 { 0.5 } else { 1.0 })
            .sum::<f64>()
            / 10.0;
        assert!((slope / shear - 1.0).abs() < 3e-3, "{k}: {slope} {shear}");
    }
    assert!(f[30].shear > 1.3 * 2e3 && f[0].shear < 1.001 * 2e3, "{f:?}");
}
