// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Feet tied two by two by wide beams on the ground, by hand (invented
//! numbers): the beams of the example of a closed frame, 2.4 m wide, 1 m high
//! and 3.5 m deep in gravel, the legs 6 m apart.

use ohl_foundation_calc::framed::FORCES;
use ohl_foundation_calc::giving::{State, with_law};
use ohl_foundation_calc::pairs::PAIRS;
use ohl_foundation_calc::result::{CaseResult, MethodResult};
use ohl_foundation_calc::{Input, Results, calculate};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::loads::{CaseLoads, Foot, FootLoad, SupportLoads};

const FRAME: &str = include_str!("../../../../examples/foundations/closed-frame.ohlfo");
const GRAVEL: &str = include_str!("../../../../examples/foundations/gravel.ohlgr");
const AT: [[f64; 2]; 4] = [[-3.0, -3.0], [3.0, -3.0], [3.0, 3.0], [-3.0, 3.0]];

/// The wind to the right: the legs on the left pull 360 kN, those on the
/// right press 480 kN, each with 20 kN across.
const WIND: [[f64; 3]; 4] = [
    [20e3, 0.0, 360e3],
    [20e3, 0.0, -480e3],
    [20e3, 0.0, -480e3],
    [20e3, 0.0, 360e3],
];

/// The example, its feet tied as `ties` says (empty: as it is).
fn tied(ties: &str) -> FoundationType {
    let text = if ties.is_empty() {
        FRAME.to_owned()
    } else {
        FRAME
            .replace("version = 1", "version = 5")
            .replace("[frame]", &format!("[frame]\nties = \"{ties}\""))
    };
    FoundationType::parse(&text).unwrap()
}

fn run(ties: &str, feet: [[f64; 3]; 4]) -> Results {
    on(&tied(ties), AT, feet)
}

/// `foundation` under legs at `at`, each loaded by `feet`.
fn on(foundation: &FoundationType, at: [[f64; 2]; 4], feet: [[f64; 3]; 4]) -> Results {
    let loads = SupportLoads {
        format: "ohl-support-loads".into(),
        version: 1,
        software: "test".into(),
        structure: "T1".into(),
        feet: (at.iter().enumerate())
            .map(|(k, [x, y])| Foot {
                id: format!("F{}", k + 1),
                position: [*x, *y, 0.3],
                diameter: None,
                bending_stiffness: None,
            })
            .collect(),
        cases: vec![CaseLoads {
            stands: None,
            case: "wind".into(),
            solve: String::new(),
            clause: String::new(),
            own_factor: None,
            feet: feet
                .map(|force| FootLoad {
                    force,
                    moment: [0.0; 3],
                })
                .to_vec(),
            of_weight: Vec::new(),
            incomplete: Vec::new(),
            notes: Vec::new(),
        }],
        failed: Vec::new(),
        notes: Vec::new(),
    };
    let ground = GroundProfile::parse(GRAVEL).unwrap();
    calculate(&Input {
        foundation,
        ground: &ground,
        loads: &loads,
        rotation_limit: None,
        software: "test",
    })
    .unwrap()
}

fn whole<'a>(r: &'a Results, id: &str) -> Option<&'a MethodResult> {
    r.frame.iter().find(|m| m.id == id)
}

fn case<'a>(r: &'a Results, id: &str) -> &'a CaseResult {
    let m = whole(r, id).unwrap_or_else(|| panic!("no {id}"));
    assert!(m.missing.is_empty(), "{id}: {:?}", m.missing);
    &m.cases[0]
}

fn near(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by * b.abs(), "{a} against {b}");
}

/// The weight of a pair, N: two chimneys, the beam from end to end, and the
/// gravel on it below the topsoil.
fn weight() -> f64 {
    let concrete = 8.4 * 2.4 * 1.0 + 2.0 * 0.49 * 2.8;
    let ground = (8.4 * 2.4 - 2.0 * 0.49) * 2.2;
    concrete * 2400.0 * 9.80665 + ground * 19e3
}

/// Across the line one leg of each pair pulls and one presses: the pair goes
/// down with 120 kN and turns about the axis across its beam.
#[test]
fn a_pair_with_one_leg_pulling_and_one_pressing() {
    let r = run("across", WIND);
    assert_eq!(case(&r, FORCES).beams.len(), 2);
    near(weight(), 1340.8e3, 1e-3);
    let tips = &case(&r, PAIRS[3]).demand;
    near(tips.vertical, 120e3, 1e-9);
    near(tips.horizontal, 40e3, 1e-9);
    // (Below the topsoil, 0.6 m below the feet.)
    near(tips.moment, 840e3 * 3.0 + 40e3 * 0.6, 1e-9);
    // Over the edge of the base: 0.44.
    let edge = (840e3 * 3.0 + 40e3 * 3.8) / ((weight() + 120e3) * 4.2);
    near(edge, 0.4356, 1e-3);
    let ratio = case(&r, PAIRS[3]).ratio.unwrap();
    assert!(
        ratio >= edge - 1e-3 && ratio < 1.0,
        "{ratio} against {edge}"
    );
    // Nothing lifts the pair.
    assert_eq!(case(&r, PAIRS[0]).ratio.unwrap_or(0.0), 0.0);
}

/// Along the line both legs of the pair on the left pull: 720 kN against its
/// weight and what the ground holds on its sides, and 40 kN tip it about its
/// beam's own axis, 1.2 m from the edge.
#[test]
fn a_pair_with_both_legs_pulling() {
    let r = run("along", WIND);
    let up = case(&r, PAIRS[0]);
    let holds = 720e3 / up.ratio.unwrap();
    assert!(holds > weight(), "{holds}");
    let says = |c: &CaseResult| c.notes.iter().any(|n| n.contains("the pair F1 and F4"));
    assert!(says(up), "{:?}", up.notes);
    let edge = 40e3 * 3.8 / ((weight() - 720e3) * 1.2);
    near(edge, 0.204, 5e-3);
    let ratio = case(&r, PAIRS[3]).ratio.unwrap();
    assert!(ratio >= edge && ratio < 1.0, "{ratio} against {edge}");
    // The beam's own weight takes a part of the pull off the feet, no more.
    let share = |foot: usize| {
        let of = r.feet[foot].methods.iter().find(|m| m.id == "uplift");
        -of.unwrap().cases[0].demand.vertical
    };
    let pulled = share(0) + share(3);
    assert!(pulled < 720e3 && pulled > 720e3 - 564.5e3, "{pulled}");
    near(share(0), share(3), 1e-6);
}

/// Twice the loads on the pair ahead: the one behind keeps its own.
#[test]
fn nothing_goes_from_one_pair_to_the_other() {
    let mut more = WIND;
    for k in [2, 3] {
        more[k] = more[k].map(|f| 1.5 * f);
    }
    let share = |feet, foot: usize| {
        let r = run("across", feet);
        let of = r.feet[foot]
            .methods
            .iter()
            .find(|m| m.id == "footing-tipping");
        of.unwrap().cases[0].demand
    };
    for foot in [0, 1] {
        let (a, b) = (share(WIND, foot), share(more, foot));
        near(b.vertical, a.vertical, 1e-3);
        near(b.moment, a.moment, 1e-3);
    }
}

/// All four tied: as before pairs were there, and none of their methods.
#[test]
fn a_closed_frame_has_no_pairs() {
    let r = run("", WIND);
    assert!(PAIRS.iter().all(|id| whole(&r, id).is_none()));
    let all = run("all", WIND);
    assert_eq!(all.feet, r.feet);
    assert_eq!(all.frame, r.frame);
}

/// What a wide beam lacks is said by name; tie beams narrower than the
/// chimney have nothing across them.
#[test]
fn a_wide_beam_says_what_is_not_calculated() {
    let across = |r: &Results| {
        let of = r.not_calculated.iter();
        of.filter(|n| n.contains("across its width")).count()
    };
    assert_eq!(
        [across(&run("", WIND)), across(&run("along", WIND))],
        [1, 1]
    );
    let tilts = |r: &Results| r.not_calculated.iter().any(|n| n.contains("that tilts"));
    assert!(tilts(&run("along", WIND)));
}

/// Under a structure that gives with them: a load on one pair moves its two
/// feet and not those of the other, whichever way they are tied. All four
/// tied, it moves them all.
#[test]
fn a_pair_does_not_move_the_other() {
    let feet: Vec<Foot> = (AT.iter().enumerate())
        .map(|(k, [x, y])| Foot {
            id: format!("F{}", k + 1),
            position: [*x, *y, 0.3],
            diameter: None,
            bending_stiffness: None,
        })
        .collect();
    let ground = GroundProfile::parse(GRAVEL).unwrap();
    // What 50 kN more on the first foot moves each of them down.
    let more = |ties: &str| {
        with_law(&tied(ties), &ground, &feet, |l| {
            let state = State {
                soft: vec![false; 4],
                cracked: true,
                apart: None,
            };
            let at = |push: f64| {
                let on: Vec<FootLoad> = [-200e3 - push, -200e3, -200e3, -200e3]
                    .map(|z| FootLoad {
                        force: [0.0, 0.0, z],
                        moment: [0.0; 3],
                    })
                    .to_vec();
                l.moves(&state, &on, None).unwrap().feet
            };
            let (one, two) = (at(0.0), at(50e3));
            [0, 1, 2, 3].map(|k| (two[k][2] - one[k][2]).abs())
        })
        .unwrap()
    };
    for (ties, with, others) in [("along", 3, [1, 2]), ("across", 1, [2, 3])] {
        let m = more(ties);
        assert!(m[0] > 1e-6 && m[with] > 1e-3 * m[0], "{ties}: {m:?}");
        for k in others {
            assert!(m[k] < 1e-6 * m[0], "{ties}, foot {k}: {m:?}");
        }
    }
    let m = more("");
    assert!(m.iter().all(|v| *v > 1e-3 * m[0]), "{m:?}");
}

/// Legs pushed against each other along the line, 50 kN each and 6 m apart:
/// no force on a pair tied across it, but 300 kN·m that turn it about the
/// upright. Friction holds that over a quarter of its 8.4 m.
#[test]
fn legs_pushed_against_each_other_turn_a_pair() {
    let against = [
        [0.0, 50e3, 0.0],
        [0.0, -50e3, 0.0],
        [0.0, 50e3, 0.0],
        [0.0, -50e3, 0.0],
    ];
    let r = run("across", against);
    let c = case(&r, PAIRS[2]);
    near(c.value("N").unwrap(), weight(), 1e-3);
    let holds = c.value("T_max").unwrap() * 8.4 / 4.0;
    near(c.value("M_z").unwrap(), 300e3, 1e-9);
    near(c.ratio.unwrap(), 300e3 / holds, 1e-6);
    assert!(c.ratio.unwrap() > 0.15);
    // Tied along the line the same forces push and pull the beam.
    let r = run("along", against);
    assert!(case(&r, PAIRS[2]).ratio.unwrap() < 1e-9);
}

/// Legs 3.5 m apart, the wind to the left, those on the left pressed: tied
/// across the line on beams 2.6 m wide a pulled foot tips over the edge once
/// the beam is cracked, and no rest is found. What is said to help does: tied
/// along the line, or 3 m wide.
#[test]
fn the_way_out_for_a_pair_that_finds_no_rest_is_one() {
    let at = [[-1.75, -1.75], [1.75, -1.75], [1.75, 1.75], [-1.75, 1.75]];
    let wind = [
        [-36e3, -55e3, -343e3],
        [-28e3, 47e3, 289e3],
        [-28e3, -47e3, 289e3],
        [-36e3, 55e3, -343e3],
    ];
    let with = |ties: &str, wide: &str| {
        let text = include_str!("../../../../examples/foundations/paired-feet.ohlfo")
            .replace("ties = \"along\"", &format!("ties = \"{ties}\""))
            .replace("\"2.6 m\"", &format!("\"{wide}\""));
        on(&FoundationType::parse(&text).unwrap(), at, wind)
    };
    let none = with("across", "2.6 m");
    let why = case(&none, FORCES).open.clone().unwrap();
    assert!(
        why.contains("tie the feet along the line instead") && why.contains("wider than 2.6 m"),
        "{why}"
    );
    assert!(!why.contains("stiffer"), "{why}");
    for (ties, wide) in [("along", "2.6 m"), ("across", "3 m")] {
        let r = with(ties, wide);
        assert_eq!(case(&r, FORCES).open, None, "{ties} {wide}");
    }
    // Feet that nearly touch: no beam to speak of.
    let short = with("across", "3.49 m");
    let why = case(&short, FORCES).open.clone().unwrap();
    assert!(
        why.contains("nearly touch") && why.contains("one slab"),
        "{why}"
    );
}
