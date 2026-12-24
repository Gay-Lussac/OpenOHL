// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A foundation's movements as the structure's calculation takes them:
//! against the source's worked numbers, by hand, and against the results of
//! the calculator itself. The ground and the footings are invented.

use ohl_foundation_calc::giving::{Law, Sideways, State, carried_up_to, states, with_law};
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
        let of = |soft| l.moves(&State::of(&[soft]), &[on], None).unwrap();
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
            stands: None,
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
        let moved = law(GROUND, &feet(1), |l| {
            l.moves(&State::of(&[true]), &[on], None).unwrap()
        });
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
            l.moves(&State::of(&[true; 4]), &on, None).unwrap()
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

/// Whether four feet carry a load at all, by hand: 4 m by 4 m, each holding
/// 60 kN pressed and 50 kN pulled. P over one corner leaves the feet next to
/// it P − a each and pulls the one across by as much, so P ≤ 60 + 50 kN.
/// Overturned by M about a side: 2 · 4 m · 50 kN. Weight on top raises that
/// until the pressed side is at its limit.
#[test]
fn what_statics_leaves() {
    let at = [[2.0, 2.0], [-2.0, 2.0], [-2.0, -2.0], [2.0, -2.0]];
    let limits = [[-60e3, 50e3]; 4];
    let none = [0.0; 4];
    // (Any split of the load that is one of its reactions says the same.)
    let corner = [-100e3, 0.0, 0.0, 0.0];
    near(carried_up_to(&at, &none, &corner, &limits), 1.10, 1e-9);
    let corner = [-75e3, -25e3, 25e3, -25e3];
    near(carried_up_to(&at, &none, &corner, &limits), 1.10, 1e-9);
    // 80 kN at each foot: M = 640 kN·m against 400.
    let over = [-80e3, 80e3, 80e3, -80e3];
    near(carried_up_to(&at, &none, &over, &limits), 50.0 / 80.0, 1e-9);
    // 5 kN of own weight per foot: both sides end at 55 kN.
    let heavy = [-5e3; 4];
    let all = [-85e3, 75e3, 75e3, -85e3];
    near(carried_up_to(&at, &heavy, &all, &limits), 55.0 / 80.0, 1e-9);
    // Too heavy already; nothing beside the weight.
    assert_eq!(carried_up_to(&at, &[-61e3; 4], &[-70e3; 4], &limits), 0.0);
    assert!(carried_up_to(&at, &heavy, &heavy, &limits).is_infinite());
    // Two feet: about each of them.
    let two = carried_up_to(
        &at[..2],
        &[0.0; 2],
        &[-100e3, 25e3],
        &[[-60e3, 50e3], [-60e3, 50e3]],
    );
    near(two, 0.6, 1e-9);
}

/// What a foot takes at most is what the calculator finds it to hold, and
/// just below it still answers without a word.
#[test]
fn a_foot_takes_what_the_calculator_says() {
    law(GROUND, &feet(4), |l| {
        let on = [load([5e3, 0.0, 100e3], [0.0; 3]); 4];
        let soft = [true; 4];
        for how in Sideways::ALL {
            let limits = l.holds(&soft, &on, how).unwrap();
            let [pressed, pulled] = limits[2][2];
            assert!(pressed < 0.0 && pulled > 0.0);
            let at = |up: f64| {
                let mut on = on;
                on[2].force[2] = up;
                l.moves(&State::of(&soft), &on, None).unwrap().beyond
            };
            for limit in [pressed, pulled] {
                assert_eq!(at(0.999 * limit), None);
                assert!(at(1.001 * limit).is_some());
            }
            // With the bases sliding never more than held.
            let first = l.holds(&soft, &on, Sideways::Held).unwrap()[2];
            assert!((0..6).all(|k| limits[2][k][0] >= first[k][0]));
            assert!((0..6).all(|k| limits[2][k][1] <= first[k][1]));
        }
        let even = l.upright(&soft).unwrap()[0];
        let [pressed, pulled] = l.holds(&soft, &on, Sideways::Held).unwrap()[0][2];
        assert!(even[0] <= pressed && even[1] >= pulled);
    });
}

fn left(share: &str) -> String {
    let head = "id = \"g\"\n";
    GROUND.replace(head, &format!("{head}strength_left = {share}\n"))
}

/// Ground that has slipped: every ratio as with the lower friction angle
/// typed in by hand (tan φ times what is left) or worse, never better than
/// before the slip; all of it left changes nothing but what is said.
#[test]
fn the_strength_left_after_a_slip() {
    let on = vec![
        load([40e3, 10e3, 250e3], [0.0; 3]),
        load([60e3, -10e3, -700e3], [0.0; 3]),
    ];
    let ratios = |ground: &str| {
        let r = results(ground, feet(2), on.clone());
        let of = |f: &ohl_foundation_calc::FootResult| {
            (f.methods.iter())
                .flat_map(|m| m.cases.iter().map(|c| (m.id, c.ratio)))
                .collect::<Vec<_>>()
        };
        (r.feet.iter().flat_map(of).collect::<Vec<_>>(), r.notes)
    };
    let (before, _) = ratios(GROUND);
    let by_hand = (0.6 * 35.0_f64.to_radians().tan()).atan().to_degrees();
    let (typed, _) = ratios(&GROUND.replace("\"35 deg\"", &format!("\"{by_hand} deg\"")));
    let (after, said) = ratios(&left("0.6"));
    assert!(said[0].starts_with("the ground has slipped: 60 % of its strength is left"));
    let mut worse = 0;
    for (((id, was), (_, typed)), (_, now)) in before.iter().zip(&typed).zip(&after) {
        let (Some(was), Some(typed), Some(now)) = (was, typed, now) else {
            assert_eq!(was.is_some(), now.is_some(), "{id}");
            continue;
        };
        assert!(*now >= typed - 1e-9 * typed.abs(), "{id}: {now} {typed}");
        assert!(*now >= was - 1e-9 * was.abs(), "{id}: {now} {was}");
        worse += usize::from(*now > 1.05 * was);
        if id.contains("bearing") {
            near(*now, *typed, 1e-9);
        }
    }
    assert!(worse >= 2, "{before:?} {after:?}");
    let (all, _) = ratios(&left("1.0"));
    assert_eq!(all, before);
    for no in ["0.0", "1.2"] {
        assert!(GroundProfile::parse(&left(no)).is_err(), "{no}");
    }
    // Under a structure on giving feet the soft feet have slipped, the
    // stiff ones not.
    let holds =
        |ground: &str, soft: bool| law(ground, &feet(2), |l| l.upright(&[soft; 2]).unwrap()[0]);
    assert_eq!(holds(&left("0.6"), false), holds(GROUND, false));
    let (weak, whole) = (holds(&left("0.6"), true), holds(GROUND, true));
    assert!(
        weak[0] > whole[0] && weak[1] < whole[1],
        "{weak:?} {whole:?}"
    );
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
        let moved = l
            .moves(&State::of(&[false, true]), &[on, on], None)
            .unwrap();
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
        l.moves(
            &State::of(&[true]),
            &[load([10e3, 0.0, 700e3], [0.0; 3])],
            None,
        )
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
