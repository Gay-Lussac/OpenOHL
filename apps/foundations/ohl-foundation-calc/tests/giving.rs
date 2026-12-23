// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A foundation's movements as the structure's calculation takes them:
//! against the source's worked numbers, by hand, and against the results of
//! the calculator itself. The ground and the footings are invented.

use ohl_foundation_calc::giving::{Law, states, with_law};
use ohl_foundation_calc::movement::HalfSpace;
use ohl_foundation_calc::{Input, calculate};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::loads::{CaseLoads, Foot, FootLoad, SupportLoads};

fn near(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs().max(1e-3), "{a} against {b}");
}

/// The two mats of NIST GCR 12-917-21, tables 7-4 and 7-13: half sides 11.0
/// by 28.8 m (at two shear moduli) and 5.8 by 12.8 m, their horizontal
/// stiffness along the long and the short side.
#[test]
fn the_sideways_stiffness_of_the_source_s_mats() {
    let ground = |shear: f64, poisson: f64| HalfSpace {
        shear,
        bulk: 2.0 * shear * (1.0 + poisson) / (3.0 * (1.0 - 2.0 * poisson)),
    };
    let poisson = 0.33;
    for (sides, shear, along) in [
        ([57.6, 22.0], 88.6e6, [8.81e9, 9.56e9]),
        ([57.6, 22.0], 65.2e6, [6.48e9, 7.04e9]),
        ([25.6, 11.6], 469.4e6, [2.24e10, 2.40e10]),
    ] {
        let g = ground(shear, poisson);
        let k = g.along(sides);
        near(k[0], along[0], 0.01);
        near(k[1], along[1], 0.01);
        let turned = g.along([sides[1], sides[0]]);
        assert_eq!(turned, [k[1], k[0]]);
    }
}

const FOOTING: &str = r#"
id = "f"
[footing]
width = "3 m"
length = "2 m"
pad_height = "0.6 m"
depth = "2.5 m"
chimney_width = "0.8 m"
above_ground = "0.3 m"
contact = "cast_against_ground"
[concrete]
density = "2400 kg/m3"
"#;

const GROUND: &str = r#"
id = "g"
origin = "test"
slope = "0 deg"
dug_away_to = "0 m"
[water]
none_down_to = "10 m"
[[layer]]
name = "gravel"
weight = "20 kN/m3"
friction_angle = "35 deg"
stiffness = "40 MPa"
stiffness_upper = "120 MPa"
poisson_ratio = 0.3
subgrade_constant = "40 MN/m3"
"#;

fn feet(n: usize) -> Vec<Foot> {
    (0..n)
        .map(|k| Foot {
            id: format!("{k}"),
            position: [8.0 * (k % 2) as f64, 8.0 * (k / 2) as f64, 0.0],
            diameter: None,
            bending_stiffness: None,
        })
        .collect()
}

fn load(force: [f64; 3], moment: [f64; 3]) -> FootLoad {
    FootLoad { force, moment }
}

fn law<T>(ground: &str, feet: &[Foot], f: impl FnOnce(&Law) -> T) -> T {
    let foundation = FoundationType::parse(FOOTING).unwrap();
    let ground = GroundProfile::parse(ground).unwrap();
    with_law(&foundation, &ground, feet, f).unwrap()
}

/// Pressed and pushed in the middle third: every part of the movement is
/// the load over its stiffness, the steel foot 2.8 m above the underside.
/// The stiff ground a third of it, and its shift the source's.
#[test]
fn a_pressed_footing_by_hand() {
    let on = load([20e3, -10e3, -400e3], [0.0; 3]);
    let (soft, stiff) = law(GROUND, &feet(1), |l| {
        let of = |soft| l.moves(&[soft], &[on]).unwrap();
        (of(true), of(false))
    });
    assert_eq!(soft.beyond, None);
    let g = HalfSpace::new(40e6, 0.3);
    let plan = [3.0, 2.0];
    let (along, turning) = (g.along(plan), g.turning(plan));
    let tips = [20e3 * 2.8 / turning[0], -10e3 * 2.8 / turning[1]];
    let shift = [20e3 / along[0], -10e3 / along[1]];
    let hand = [
        shift[0] + 2.8 * tips[0],
        shift[1] + 2.8 * tips[1],
        -400e3 / g.upright(plan),
        -tips[1],
        tips[0],
        0.0,
    ];
    for ((soft, stiff), hand) in soft.feet[0].iter().zip(stiff.feet[0]).zip(hand) {
        near(*soft, hand, 1e-9);
        near(stiff, hand / 3.0, 1e-9);
    }
    // The foot goes the way it is pushed, and down.
    assert!(soft.feet[0][0] > 0.0 && soft.feet[0][1] < 0.0 && soft.feet[0][2] < 0.0);
}

fn results(ground: &str, feet: Vec<Foot>, on: Vec<FootLoad>) -> ohl_foundation_calc::Results {
    let foundation = FoundationType::parse(FOOTING).unwrap();
    let ground = GroundProfile::parse(ground).unwrap();
    let loads = SupportLoads {
        format: "ohl-support-loads".into(),
        version: 1,
        software: "test".into(),
        structure: "t".into(),
        feet,
        cases: vec![CaseLoads {
            case: "c".into(),
            solve: String::new(),
            clause: String::new(),
            own_factor: None,
            feet: on,
            of_weight: Vec::new(),
            incomplete: Vec::new(),
            notes: Vec::new(),
        }],
        failed: Vec::new(),
        notes: Vec::new(),
    };
    calculate(&Input {
        foundation: &foundation,
        ground: &ground,
        loads: &loads,
        rotation_limit: None,
        software: "test",
    })
    .unwrap()
}

/// Settlement, rise and tilt are those the calculator's results show, for a
/// footing pressed, one whose base gapes and one pulled.
#[test]
fn the_calculator_s_own_movements() {
    for on in [
        load([15e3, 5e3, -300e3], [0.0; 3]),
        load([90e3, 0.0, -100e3], [0.0; 3]),
        load([20e3, 0.0, 150e3], [0.0; 3]),
        load([20e3, 10e3, 500e3], [0.0; 3]),
    ] {
        let r = results(GROUND, feet(1), vec![on]);
        let m = r.feet[0]
            .methods
            .iter()
            .find(|m| m.id == "footing-movement");
        let c = &m.unwrap().cases[0];
        let moved = law(GROUND, &feet(1), |l| l.moves(&[true], &[on]).unwrap());
        let f = moved.feet[0];
        near(-f[2], c.value("s").unwrap(), 1e-6);
        // (Where the ground beside holds a gaping footing nearer, its tilt.)
        let tilt = f[3].hypot(f[4]);
        assert!(tilt <= c.tilt().unwrap() * 1.000_001, "{tilt} {c:?}");
        if on.force[2] != -100e3 {
            near(tilt, c.tilt().unwrap(), 1e-6);
        }
    }
}

/// Pulled by more than it holds and pressed by more than the ground carries:
/// the movement goes on growing, and it is said to be no answer.
#[test]
fn beyond_what_the_ground_holds() {
    law(GROUND, &feet(4), |l| {
        let at = |up: f64| {
            let mut on = vec![load([0.0, 0.0, -100e3], [0.0; 3]); 4];
            on[2].force[2] = up;
            l.moves(&[true; 4], &on).unwrap()
        };
        assert_eq!(at(200e3).beyond, None);
        let (pulled, more) = (at(1.5e6), at(2.0e6));
        assert!(more.feet[2][2] > pulled.feet[2][2] && pulled.feet[2][2] > at(200e3).feet[2][2]);
        let why = pulled.beyond.unwrap();
        assert!(why.starts_with("foot 2: pulled by 1500 kN"), "{why}");
        let why = at(-60e6).beyond.unwrap();
        assert!(why.starts_with("foot 2: pressed on the ground"), "{why}");
    });
}

/// Without a highest stiffness the stiff feet stand still, which is the
/// safe side of any; without a strength nothing says how far the ground
/// holds, and that is said.
#[test]
fn what_is_not_given_is_said() {
    let without = |key: &str| -> String {
        (GROUND.lines())
            .filter(|l| !l.starts_with(key))
            .map(|l| format!("{l}\n"))
            .collect()
    };
    let on = load([20e3, -10e3, -400e3], [0.0; 3]);
    law(&without("stiffness_upper"), &feet(2), |l| {
        let moved = l.moves(&[false, true], &[on, on]).unwrap();
        assert_eq!(moved.feet[0], [0.0; 6]);
        assert_ne!(moved.feet[1], [0.0; 6]);
        assert!(l.taken().iter().any(|t| t.contains("does not move at all")));
    });
    law(&without("friction_angle"), &feet(2), |l| {
        assert!(
            l.taken()
                .iter()
                .any(|t| t.contains("strength is not given"))
        );
    });
    // Pulled with nothing said of the ground beside: no movement known.
    let e = law(&without("subgrade_constant"), &feet(1), |l| {
        l.moves(&[true], &[load([10e3, 0.0, 700e3], [0.0; 3])])
            .err()
    });
    assert!(e.unwrap().contains("subgrade modulus"));
}

/// The states: one foot soft; up to four feet every one; of more the ends
/// that are said.
#[test]
fn the_states_of_the_feet() {
    assert_eq!(states(1), [[true]]);
    for (feet, many) in [(2, 4), (3, 8), (4, 16), (6, 14)] {
        let all = states(feet);
        assert_eq!(all.len(), many);
        for (k, s) in all.iter().enumerate() {
            assert_eq!(s.len(), feet);
            assert!(!all[..k].contains(s));
        }
        assert!(all.contains(&vec![true; feet]) && all.contains(&vec![false; feet]));
    }
}

/// Four feet under a stiff body bend it by how far they are out of one plane,
/// w1 − w2 + w3 − w4 going round, each foot's w its compliance times its
/// force. Which feet soft bend it most: one alone, two opposite ones, or
/// **two beside each other**, one pressed and one pulled, which neither one
/// foot nor a diagonal shows. (The forces of statics have no part that goes
/// round, so a state and its opposite bend it alike.)
#[test]
fn the_worst_state_of_four_feet() {
    let sign = [1.0, -1.0, 1.0, -1.0];
    let bends = |soft: &[bool], f: [f64; 4]| -> f64 {
        let w = |k: usize| f[k] * if soft[k] { 1.0 } else { 0.1 };
        (0..4).map(|k| sign[k] * w(k)).sum::<f64>().abs()
    };
    let soft = |feet: &[usize]| (0..4).map(|k| feet.contains(&k)).collect::<Vec<_>>();
    let most = |f| (states(4).iter().map(|s| bends(s, f))).fold(0.0, f64::max);
    let [one, opposite, beside] = [soft(&[0]), soft(&[0, 2]), soft(&[0, 3])];
    // Its weight, the same on every foot: the diagonal, twice one foot.
    let weight = [1.0; 4];
    near(bends(&opposite, weight), 1.8, 1e-12);
    near(bends(&one, weight), 0.9, 1e-12);
    near(bends(&beside, weight), 0.0, 1e-9);
    near(most(weight), 1.8, 1e-12);
    // Wind over a corner: one foot; on the diagonal the two cancel.
    let corner = [1.0, 0.0, -1.0, 0.0];
    near(bends(&one, corner), 0.9, 1e-12);
    near(bends(&opposite, corner), 0.0, 1e-9);
    near(most(corner), 0.9, 1e-12);
    // Wind over a side, the first two feet pressed, the others pulled.
    let side = [1.0, 1.0, -1.0, -1.0];
    near(bends(&beside, side), 1.8, 1e-12);
    near(bends(&one, side), 0.9, 1e-12);
    near(bends(&opposite, side), 0.0, 1e-9);
    near(most(side), 1.8, 1e-12);
}
