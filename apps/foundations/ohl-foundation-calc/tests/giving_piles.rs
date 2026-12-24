// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Footings on micropiles that give under the structure on them, against
//! calculations by hand (invented numbers).

use ohl_foundation_calc::giving::{Law, State, with_law};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::loads::{Foot, FootLoad};

/// Four upright piles 0.7 m off the middle; the pad is not counted on.
const PILED: &str = r#"
    id = "piled"
    [footing]
    length = "2 m"
    width = "2 m"
    pad_height = "0.6 m"
    chimney_width = "0.6 m"
    depth = "1.6 m"
    above_ground = "0.3 m"
    contact = "cast_against_ground"
    pad_carries = false
    [[footing.pile]]
    at = [["0.7 m", "0.7 m"], ["-0.7 m", "0.7 m"], ["-0.7 m", "-0.7 m"], ["0.7 m", "-0.7 m"]]
    length = "8 m"
    bond_length = "6 m"
    diameter = "150 mm"
    bar_area = "800 mm2"
    bar_yield = "500 MPa"
    elasticity = "200 GPa"
    [concrete]
    density = "2400 kg/m3"
"#;
const FOUR: &str =
    r#"[["0.7 m", "0.7 m"], ["-0.7 m", "0.7 m"], ["-0.7 m", "-0.7 m"], ["0.7 m", "-0.7 m"]]"#;

const SAND: &str = r#"
    id = "sand"
    origin = "test"
    slope = "0 deg"
    [water]
    none_down_to = "20 m"
    [[layer]]
    name = "Sand"
    weight = "20 kN/m3"
    friction_angle = "35 deg"
    subgrade_constant = "25 MN/m3"
    bond_strength = "100 kPa"
"#;

/// A pile's load per movement of its head, N/m: 2 m free, 6 m of bond.
const K: f64 = 800e-6 * 200e9 / (2.0 + 6.0 / 2.0);
/// From the underside up to the foot, m.
const UP: f64 = 1.9;

fn law<T>(pad: &str, f: impl FnOnce(&Law) -> T) -> Result<T, String> {
    let at = [[-3.0, -3.0], [3.0, -3.0], [3.0, 3.0], [-3.0, 3.0]];
    let feet: Vec<Foot> = (at.iter().enumerate())
        .map(|(k, [x, y])| Foot {
            id: format!("F{k}"),
            position: [*x, *y, 0.3],
            diameter: None,
            bending_stiffness: None,
        })
        .collect();
    let (foundation, ground) = (
        FoundationType::parse(pad).unwrap(),
        GroundProfile::parse(SAND).unwrap(),
    );
    with_law(&foundation, &ground, &feet, f)
}

/// The same load on every foot, the second one stiff: how the first and the
/// second move, and what is beyond.
fn moved(pad: &str, load: FootLoad) -> ([[f64; 6]; 2], Option<String>) {
    law(pad, |l| {
        let state = State::of(&[true, false, true, true]);
        let m = l.moves(&state, &[load; 4], None).unwrap();
        ([m.feet[0], m.feet[1]], m.beyond)
    })
    .unwrap()
}

fn on(force: [f64; 3], moment: [f64; 3]) -> FootLoad {
    FootLoad { force, moment }
}

#[track_caller]
fn near(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs().max(1e-9), "{a} is not {b}");
}

/// Pulled and pressed by N / 4 k, tipped by M / 4 k a², the steel foot along
/// by that times its height; a stiff one stands still. Only what the loads do
/// counts, not the weights.
#[test]
fn a_footing_on_four_piles_by_hand() {
    for up in [160e3, -240e3] {
        let ([m, stiff], beyond) = moved(PILED, on([0.0, 0.0, up], [0.0; 3]));
        assert_eq!((beyond, stiff), (None, [0.0; 6]));
        near(m[2], up / (4.0 * K), 1e-4);
        for i in [0, 1, 3, 4, 5] {
            assert!(m[i].abs() < 1e-9, "{m:?}");
        }
    }
    let (m, _) = moved(PILED, on([0.0; 3], [20e3, 35e3, 0.0]));
    let tilt = |moment: f64| moment / (4.0 * K * 0.7 * 0.7);
    near(m[0][3], tilt(20e3), 1e-3);
    near(m[0][4], tilt(35e3), 1e-3);
    near(m[0][0], tilt(35e3) * UP, 1e-3);
    near(m[0][1], -tilt(20e3) * UP, 1e-3);
}

/// Pushed aside the piles bend in the ground; heads that are held move less,
/// the same with a pad that is counted on for the check, which holds nothing
/// here.
#[test]
fn a_footing_on_piles_pushed_aside() {
    // (The bar alone buckles under such a push.)
    let push = on([12e3, 0.0, -100e3], [0.0; 3]);
    assert!(moved(PILED, push).1.is_some());
    let cased = PILED.replace(
        "elasticity = \"200 GPa\"",
        "elasticity = \"200 GPa\"\n    casing = { diameter = \"110 mm\", wall = \"8 mm\", \
         length = \"3 m\", yield = \"355 MPa\", threaded = true }",
    );
    let ([free, _], beyond) = moved(&cased, push);
    assert_eq!(beyond, None);
    assert!(free[0] > tilts(&free) && free[0] < 0.01, "{free:?}");
    let held = cased.replace("length = \"8 m\"", "length = \"8 m\"\n    head = \"fixed\"");
    let ([held, _], _) = moved(&held, push);
    assert!(held[0] > 0.0 && held[0] < free[0], "{held:?} {free:?}");
    let with_pad = cased.replace("pad_carries = false", "");
    let ([with_pad, _], _) = moved(&with_pad, push);
    assert_eq!(with_pad, free);
}

/// What the tilt alone does to the foot.
fn tilts(m: &[f64; 6]) -> f64 {
    (m[4] * UP).abs()
}

/// Beyond what the piles hold there is no answer, and still a movement for
/// the rounds that pass there; by statics a foot holds no more than all of it.
#[test]
fn beyond_what_the_piles_hold() {
    let [pressed, pulled] = law(PILED, |l| {
        assert!(!l.stiffest_given() && !l.together());
        assert_eq!(l.states().len(), 15);
        assert!(
            l.holds(
                &[true; 4],
                &[FootLoad::default(); 4],
                ohl_foundation_calc::giving::Sideways::Held
            )
            .is_none()
        );
        l.upright(&[true; 4]).unwrap()[0]
    })
    .unwrap();
    assert!(pressed < 0.0 && pulled > 0.0);
    for (load, says) in [
        (on([0.0, 0.0, 1.01 * pulled], [0.0; 3]), "pulled by"),
        (
            on([0.0, 0.0, 1.01 * pressed], [0.0; 3]),
            "gives way, or they buckle",
        ),
        (on([0.0, 0.0, 0.9 * pulled], [0.0, 150e3, 0.0]), "and holds"),
        (on([900e3, 0.0, -10e3], [0.0; 3]), "gives way"),
    ] {
        let ([m, _], beyond) = moved(PILED, load);
        let why = beyond.unwrap();
        assert!(why.contains(says) && why.contains("no result"), "{why}");
        assert!(m.iter().all(|v| v.is_finite()) && m.iter().any(|v| *v != 0.0));
    }
}

/// One pile in the middle does not hold a footing upright: the ground under
/// the pad does, and that is said; without it there is no law.
#[test]
fn one_pile_needs_the_ground_under_the_pad() {
    let one = PILED.replace(FOUR, r#"[["0 m", "0 m"]]"#);
    let why = law(&one, |_| ()).unwrap_err();
    assert!(why.contains("do not hold it upright"), "{why}");
    let one = one.replace("pad_carries = false", "");
    let says = |pad: &str| {
        law(pad, |l| l.taken().join("\n"))
            .unwrap()
            .contains("ground under its pad is counted on")
    };
    assert!(says(&one) && !says(PILED));
    let ([m, _], _) = moved(&one, on([0.0, 0.0, -50e3], [0.0, 5e3, 0.0]));
    assert!(m[2] < 0.0 && m[4] > 0.0, "{m:?}");
}

/// What is not given is named.
#[test]
fn a_missing_value_is_named() {
    let without = PILED.replace("elasticity = \"200 GPa\"", "");
    let why = law(&without, |_| ()).unwrap_err();
    assert!(why.contains("elasticity"), "{why}");
}
