// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Footings tied by beams that give under the structure on them: against
//! separate footings, by hand, and what a load on one does to the others.

use ohl_foundation_calc::frame::{Base, Beam, Bed, Corner, Frame, Load, Pulled};
use ohl_foundation_calc::giving::{Law, Moved, Movement, Sideways, State, with_law};
use ohl_foundation_calc::movement::HalfSpace;
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::loads::{Foot, FootLoad};

const PAD: &str = r#"
    id = "pad"
    [footing]
    length = "2.4 m"
    width = "2.4 m"
    pad_height = "0.6 m"
    chimney_width = "0.7 m"
    depth = "2.5 m"
    above_ground = "0.3 m"
    contact = "backfilled"
    [concrete]
    density = "2400 kg/m3"
"#;

/// Beams above the pads: they hang.
const TIED: &str = r#"
    [frame]
    width = "0.5 m"
    height = "0.8 m"
    underside = "1.6 m"
    on_ground = false
    origin = "test"
    elasticity = "30 GPa"
    cracked_share = 0.4
"#;

const SAND: &str = r#"
    id = "sand"
    origin = "test"
    slope = "0 deg"
    dug_away_to = "0 m"
    [water]
    depth = "6 m"
    [[layer]]
    name = "Sand"
    weight = "19 kN/m3"
    weight_saturated = "21 kN/m3"
    friction_angle = "33 deg"
    stiffness = "50 MPa"
    stiffness_upper = "150 MPa"
    poisson_ratio = 0.3
    subgrade_constant = "40 MN/m3"
"#;

const HALF: f64 = 3.0;
const AT: [[f64; 2]; 4] = [[-HALF, -HALF], [HALF, -HALF], [HALF, HALF], [-HALF, HALF]];
/// From the underside up to the foot, m.
const UP: f64 = 2.8;

/// Beams as good as not there.
fn thin() -> String {
    TIED.replace("0.5 m", "0.0000001 m")
        .replace("0.8 m", "0.0001 m")
        .replace("30 GPa", "1 Pa")
}

fn feet() -> Vec<Foot> {
    (AT.iter().enumerate())
        .map(|(k, [x, y])| Foot {
            id: format!("F{k}"),
            position: [*x, *y, 0.3],
            diameter: None,
            bending_stiffness: None,
        })
        .collect()
}

fn law<T>(foundation: &str, f: impl FnOnce(&Law) -> T) -> T {
    let foundation = FoundationType::parse(foundation).unwrap();
    let ground = GroundProfile::parse(SAND).unwrap();
    with_law(&foundation, &ground, &feet(), f).unwrap()
}

fn on(forces: [[f64; 3]; 4]) -> Vec<FootLoad> {
    (forces.into_iter())
        .map(|force| FootLoad {
            force,
            moment: [0.0; 3],
        })
        .collect()
}

fn moved(l: &Law, state: &State, forces: [[f64; 3]; 4]) -> Moved {
    l.moves(state, &on(forces), None).unwrap()
}

#[track_caller]
fn near(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs().max(1e-6), "{a} is not {b}");
}

/// How far the feet are out of one plane, going round.
fn out(m: &[Movement]) -> f64 {
    m[0][2] - m[1][2] + m[2][2] - m[3][2]
}

/// Beams as good as not there: every foot moves as a separate footing under
/// its own load, soft (pressed, pulled, gaping) and stiff.
#[test]
fn beams_without_stiffness_leave_separate_footings() {
    let forces = [
        [12e3, 4e3, 90e3],
        [20e3, -6e3, -420e3],
        [45e3, 9e3, -300e3],
        [6e3, 0.0, 60e3],
    ];
    let (apart, tied) = (PAD.to_owned(), format!("{PAD}{}", thin()));
    let states = law(&tied, |l| l.states());
    assert_eq!((states.len(), law(&apart, |l| l.states()).len()), (32, 16));
    for s in states.iter().filter(|s| !s.cracked) {
        let [a, t] = [&apart, &tied].map(|f| law(f, |l| moved(l, s, forces)));
        assert!(a.beyond.is_none() && t.beyond.is_none());
        for (k, (a, t)) in a.feet.iter().zip(&t.feet).enumerate() {
            for (i, (a, t)) in a.iter().zip(t).enumerate() {
                // (A stiff footing alone never gapes: no less than that.)
                if s.soft[k] || i == 2 {
                    near(*t, *a, 1e-4);
                } else {
                    assert!(t.abs() >= a.abs() * (1.0 - 1e-4), "{k} {i}: {t} {a}");
                }
            }
        }
    }
}

/// Tipped square to a side on stiff ground, by hand (docs/theory: "Footings
/// tied by beams"): each foot goes up or down by d = A / (K + r), with
/// r = 2 b / (1 + b l² / 2 K_t) and b = 12 E I / c³ of the two beams' one,
/// leans by r d l / 2 K_t and takes the foot along by that times its height.
#[test]
fn a_tower_that_tips_by_hand() {
    let a = 60e3;
    let ground = HalfSpace::new(150e6, 0.3);
    let plan = [2.4; 2];
    let (k, turning) = (ground.upright(plan), ground.turning(plan)[0]);
    for (cracked, left) in [(false, 1.0), (true, 0.4)] {
        let ei = 30e9 * left * 0.5 * 0.8_f64.powi(3) / 12.0;
        let (long, c) = (2.0 * HALF, 2.0 * HALF - 0.7);
        let b = 12.0 * ei / c.powi(3);
        let r = 2.0 * b / (1.0 + b * long * long / (2.0 * turning));
        let (d, tilt) = (a / (k + r), a / (k + r) * r * long / (2.0 * turning));
        let state = State {
            soft: vec![false; 4],
            cracked,
        };
        let up = [a, -a, -a, a].map(|v| [0.0, 0.0, v]);
        let m = law(&format!("{PAD}{TIED}"), |l| moved(l, &state, up));
        for (f, side) in m.feet.iter().zip([1.0, -1.0, -1.0, 1.0]) {
            near(f[2], side * d, 1e-3);
            // Turned towards the pressed side: about y, and the foot along.
            near(f[4], tilt, 1e-2);
            near(f[0], tilt * UP, 1e-2);
            near(f[1], 0.0, 1e-3);
        }
    }
}

/// Beams a thousand times as stiff: the four go down as one plane whatever
/// the ground under each, and keep their distances.
#[test]
fn stiff_beams_make_one_body() {
    let stiff = TIED.replace("30 GPa", "30000 GPa");
    let forces = [
        [10e3, 0.0, -100e3],
        [10e3, 5e3, -500e3],
        [10e3, 0.0, -200e3],
        [10e3, 0.0, -60e3],
    ];
    let state = State::of(&[true, false, false, true]);
    let of = |beams: &str| law(&format!("{PAD}{beams}"), |l| moved(l, &state, forces).feet);
    let (soft, stiff) = (of(TIED), of(&stiff));
    assert!(out(&stiff).abs() < 0.03 * out(&of(&thin())).abs());
    assert!(out(&soft).abs() < out(&of(&thin())).abs());
    near(stiff[1][0], stiff[0][0], 1e-2);
}

/// On stiff ground, nothing gaping or sliding, the ground's answers are in
/// proportion: what a load on foot i in direction p does to foot j in q is
/// what the same load there does here (Maxwell).
#[test]
fn a_load_on_one_foot_moves_the_others_as_they_move_it() {
    law(&format!("{PAD}{TIED}"), |l| {
        let state = State {
            soft: vec![false; 4],
            cracked: true,
        };
        let pressed = [[0.0, 0.0, -200e3]; 4];
        let alone = moved(l, &state, pressed).feet;
        let more = |foot: usize, dof: usize| {
            let mut f = pressed;
            f[foot][dof] += 1e3;
            moved(l, &state, f).feet
        };
        for (i, p, j, q) in [(0, 2, 1, 2), (0, 2, 2, 0), (1, 0, 3, 1), (2, 1, 0, 1)] {
            let there = more(i, p)[j][q] - alone[j][q];
            let here = more(j, q)[i][p] - alone[i][p];
            assert!(
                (there - here).abs() < 1e-3 * there.abs().max(1e-9),
                "{there} {here}"
            );
            assert!(there.abs() > 1e-9 || (p, q) != (2, 2));
        }
    });
}

/// One pulled by more than it holds hands the rest over and is no failure;
/// all pushed harder than the friction holds, or one pressed into the
/// ground: said, and still a movement for the rounds that pass there.
#[test]
fn what_the_frame_holds_and_what_it_does_not() {
    let base = [
        [5e3, 0.0, 100e3],
        [5e3, 0.0, -300e3],
        [5e3, 0.0, -300e3],
        [5e3, 0.0, -100e3],
    ];
    let soft = State::of(&[true; 4]);
    law(PAD, |l| {
        assert!(!l.tied() && l.upright(&[true; 4]).is_some());
        let mut much = base;
        much[0][2] = 1.05 * l.upright(&[true; 4]).unwrap()[0][1];
        assert!(moved(l, &soft, much).beyond.unwrap().contains("F0"));
    });
    let holds = law(PAD, |l| l.upright(&[true; 4]).unwrap()[0]);
    law(&format!("{PAD}{TIED}"), |l| {
        assert!(l.tied() && l.upright(&[true; 4]).is_none());
        assert!(l.holds(&[true; 4], &on(base), Sideways::Held).is_none());
        let less = moved(l, &soft, base);
        assert!(less.beyond.is_none());
        let mut much = base;
        much[0][2] = 1.05 * holds[1];
        let more = moved(l, &soft, much);
        assert!(more.beyond.is_none(), "{:?}", more.beyond);
        assert!(more.feet[0][2] > 2.0 * less.feet[0][2] && more.feet[0][2] < 0.1);
        let pushed = moved(l, &soft, base.map(|[_, y, z]| [600e3, y, z]));
        assert!(
            pushed
                .beyond
                .unwrap()
                .contains("every base of the frame slides")
        );
        assert!(pushed.feet[0][0] > 0.05 && pushed.feet[0][0].is_finite());
        let mut pressed = base;
        pressed[1][2] = 8.0 * holds[0];
        let why = moved(l, &soft, pressed).beyond.unwrap();
        assert!(why.contains("foot F1: pressed on the ground"), "{why}");
    });
}

/// Without a highest stiffness a stiff foot hardly moves, and that is said;
/// without a share left once cracked only uncracked beams are calculated.
#[test]
fn what_is_not_given_is_said() {
    let foundation =
        FoundationType::parse(&format!("{PAD}{TIED}").replace("cracked_share = 0.4", "")).unwrap();
    let ground = GroundProfile::parse(&SAND.replace("stiffness_upper = \"150 MPa\"", "")).unwrap();
    with_law(&foundation, &ground, &feet(), |l| {
        assert_eq!(l.states().len(), 15);
        let said = l.taken().join(" ");
        assert!(said.contains("does not move at all") && said.contains("`cracked_share`"));
        let state = State::of(&[true, false, false, false]);
        let m = moved(l, &state, [[0.0, 0.0, -300e3]; 4]).feet;
        assert!(m[1][2].abs() < 0.01 * m[0][2].abs(), "{m:?}");
    })
    .unwrap();
}

/// Refused with its reason: feet that no frame ties.
#[test]
fn feet_off_a_rectangle_are_refused() {
    let foundation = FoundationType::parse(&format!("{PAD}{TIED}")).unwrap();
    let ground = GroundProfile::parse(SAND).unwrap();
    let e = with_law(&foundation, &ground, &feet()[..3], |_| ()).unwrap_err();
    assert!(e.contains("four feet at the corners"), "{e}");
}

/// A slab under all legs is one stiff footing: it goes down and leans under
/// the sum of the loads, by hand, and takes the four feet with it unstrained.
#[test]
fn a_slab_moves_all_feet_as_one_body() {
    let slab = PAD.replace("[footing]", "[slab]").replace("2.4 m", "9 m");
    let forces = [
        [10e3, 0.0, -300e3],
        [10e3, 0.0, -500e3],
        [10e3, 0.0, -500e3],
        [10e3, 0.0, -300e3],
    ];
    law(&slab, |l| {
        assert!(l.together() && !l.tied() && l.upright(&[true; 4]).is_none());
        let states = l.states();
        assert_eq!(states, [State::of(&[true; 4])]);
        let m = moved(l, &states[0], forces);
        assert!(m.beyond.is_none(), "{:?}", m.beyond);
        let g = HalfSpace::new(50e6, 0.3);
        let plan = [9.0; 2];
        let moment = 40e3 * UP + 2.0 * HALF * (500e3 - 300e3);
        let tilt = moment / g.turning(plan)[0];
        let along = 40e3 / g.along(plan)[0] + tilt * UP;
        let down = 1600e3 / g.upright(plan);
        for (f, [x, _]) in m.feet.iter().zip(AT) {
            near(f[2], -down - tilt * x, 1e-9);
            near(f[0], along, 1e-9);
            near(f[4], tilt, 1e-9);
        }
        assert!(out(&m.feet).abs() < 1e-12);
        let said = l.taken().join(" ");
        assert!(said.contains("the slab bends") && !said.contains("does not move at all"));
        // Pushed over: no other foot takes over, and it is said.
        let over = moved(l, &states[0], forces.map(|[x, y, z]| [x, y, 600.0 * z]));
        assert!(over.beyond.unwrap().contains("foot F0+F1+F2+F3: pressed"));
    });
}

/// What no proof covers: tilt and shift at the other end than settling, for
/// a stiff structure on four pinned feet that shares its loads out by how far
/// the feet are out of one plane. Every combination of both, per foot, against
/// the 32 states calculated: the largest force that goes round.
#[test]
fn tilt_and_shift_apart_from_settling() {
    let (soft, stiff) = (HalfSpace::new(50e6, 0.3), HalfSpace::new(150e6, 0.3));
    let plan = [2.4; 2];
    let of = |up: usize, other: usize| -> Corner {
        let one = |s: usize| if s == 1 { &soft } else { &stiff };
        Corner {
            at: [0.0; 2],
            sides: plan,
            upright: one(up).upright(plan),
            turning: one(other).turning(plan),
            // (Heavy: nothing gapes, slides or lifts.)
            weight: 1e9,
            holds: 2e9,
            depth: 2.5,
            pulled: Pulled::AsPressed,
            rough: 1.0,
            along: one(other).along(plan),
        }
    };
    // The force that goes round, and per leg what the ground has with it.
    let round = |up: usize, other: usize, left: f64, loads: &[[f64; 3]; 4]| -> f64 {
        let frame = Frame {
            corners: std::array::from_fn(|k| Corner {
                at: AT[k],
                ..of(up >> k & 1, other >> k & 1)
            }),
            beams: [
                ([0, 1], false),
                ([1, 2], true),
                ([3, 2], false),
                ([0, 3], true),
            ]
            .map(|(ends, ahead)| Beam {
                ends,
                ahead,
                stiff: 0.35,
                height: 1.3,
                beds: vec![Bed {
                    from: 0.0,
                    to: 5.3,
                    springs: 0.0,
                    weight: 0.0,
                }],
                differ: false,
                bending: [30e9 * left * 0.0213, 30e9 * left * 0.0083],
                axial: 30e9 * left * 0.4,
                twist: if left < 1.0 { 0.0 } else { 15e9 * 0.02 },
            })
            .to_vec(),
        };
        let gap = |f: &[[f64; 3]; 4]| {
            let on = f.map(|[x, y, z]| Load {
                force: [x, y],
                down: -z,
                moment: [-y * UP, x * UP, 0.0],
            });
            let s = frame.solve(&on, Base::Gives([f64::INFINITY; 4])).unwrap();
            // (The feet only go up and down against each other here: the legs
            // hand their sideways forces on as given.)
            (s.corners.iter().zip([1.0, -1.0, 1.0, -1.0]))
                .map(|(c, sign)| sign * c.movement[2])
                .sum::<f64>()
        };
        let one = [1.0, -1.0, 1.0, -1.0].map(|v| [0.0, 0.0, -1e3 * v]);
        -gap(loads) / gap(&one) * 1e3
    };
    for (name, loads) in [
        ("weight", [[0.0, 0.0, -100e3]; 4]),
        (
            "side",
            [1.0, -1.0, -1.0, 1.0].map(|v| [15e3, 0.0, 100e3 * v]),
        ),
        (
            "corner",
            [1.0, 0.0, -1.0, 0.0].map(|v| [10e3, 10e3, 140e3 * v]),
        ),
    ] {
        let (mut ours, mut any) = (0.0_f64, 0.0_f64);
        for left in [1.0, 0.4] {
            for up in 0..16 {
                ours = ours.max(round(up, up, left, &loads).abs());
                for other in 0..16 {
                    any = any.max(round(up, other, left, &loads).abs());
                }
            }
        }
        eprintln!("{name}: {ours:.0} N of all {any:.0} N, {:.3}", any / ours);
        assert!(any <= 1.05 * ours, "{name}: {ours} {any}");
    }
}
