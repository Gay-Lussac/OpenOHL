// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the steel and the concrete inside take where the ground uphill pushes
//! the foundation: from both runs, with the push and without it, each state
//! with its own load.

use ohl_foundation_calc::result::MethodResult;
use ohl_foundation_calc::sections::{
    BLOCK, CHIMNEY, CHIMNEY_ENDS, PAD_ABOVE, PAD_ABOVE_ENDS, PAD_AROUND, PAD_BELOW, PAD_BELOW_ENDS,
    PAD_SHEAR,
};
use ohl_foundation_calc::{Input, Results, calculate, calculate_with, within};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::inside::Profiles;
use ohl_foundation_model::loads::{CaseLoads, Foot, FootLoad, SupportLoads};

const PAD: &str = include_str!("../../../../examples/foundations/pad-with-stub.ohlfo");
const BLOCK_WITH_BARS: &str =
    include_str!("../../../../examples/foundations/block-with-anchor-bolts.ohlfo");
const GRAVEL: &str = include_str!("../../../../examples/foundations/gravel.ohlgr");
/// Falls to the right of the line (`slope_direction`) by 6°.
const SLOPE: &str = "slope = \"6 deg\"\nslope_direction = \"90 deg\"";

fn ground(slope: &str) -> GroundProfile {
    let flat = "slope = \"0 deg\"";
    assert_eq!(GRAVEL.matches(flat).count(), 1);
    GroundProfile::parse(&GRAVEL.replace(flat, slope)).unwrap()
}

/// Under four feet, or one; the same load on each.
fn run(foundation: &str, slope: &str, load: FootLoad, times: Option<f64>) -> Results {
    let foundation = FoundationType::parse(foundation).unwrap();
    let ground = ground(slope);
    let at: &[[f64; 2]] = if foundation.footing.is_some() {
        &[[-3.0, -3.0], [3.0, -3.0], [3.0, 3.0], [-3.0, 3.0]]
    } else {
        &[[0.0, 0.0]]
    };
    let high = foundation.above_ground();
    let loads = SupportLoads {
        format: "ohl-support-loads".into(),
        version: 1,
        software: "test".into(),
        structure: "T1".into(),
        feet: (at.iter().enumerate())
            .map(|(k, [x, y])| Foot {
                id: format!("F{k}"),
                position: [*x, *y, high],
                diameter: Some(0.4),
                bending_stiffness: None,
            })
            .collect(),
        cases: vec![CaseLoads {
            case: "wind".into(),
            solve: String::new(),
            clause: String::new(),
            own_factor: None,
            feet: vec![load; at.len()],
            of_weight: Vec::new(),
            incomplete: Vec::new(),
            notes: Vec::new(),
        }],
        failed: Vec::new(),
        notes: Vec::new(),
    };
    let input = Input {
        foundation: &foundation,
        ground: &ground,
        loads: &loads,
        rotation_limit: None,
        software: "test",
    };
    let mut r = match times {
        Some(t) => calculate_with(&input, &[t]).unwrap(),
        None => calculate(&input).unwrap(),
    };
    within::add(&mut r, &input, &Profiles::default(), &[]);
    r
}

fn method<'r>(r: &'r Results, id: &str) -> &'r MethodResult {
    (r.inside[0].methods.iter()).find(|m| m.id == id).unwrap()
}

/// The first value of its case: what the method is for.
fn first(r: &Results, id: &str) -> f64 {
    let c = &method(r, id).cases[0];
    c.values
        .first()
        .unwrap_or_else(|| panic!("{id}: {:?}", c.open))
        .value
}

fn load(force: [f64; 3], moment: [f64; 3]) -> FootLoad {
    FootLoad { force, moment }
}

const INSIDE: [&str; 8] = [
    PAD_BELOW,
    PAD_ABOVE,
    PAD_SHEAR,
    PAD_AROUND,
    PAD_BELOW_ENDS,
    PAD_ABOVE_ENDS,
    CHIMNEY,
    CHIMNEY_ENDS,
];

/// Pushed downhill, uphill, across and pulled: nothing inside takes less than
/// in the run without the push.
#[test]
fn nothing_inside_takes_less_than_in_either_run() {
    for force in [
        [20e3, 0.0, -300e3],
        [-20e3, 0.0, -300e3],
        [0.0, 20e3, -300e3],
        [20e3, 0.0, 60e3],
        [-20e3, 0.0, 60e3],
    ] {
        let of = load(force, [0.0; 3]);
        let with = run(PAD, SLOPE, of, None);
        let without = run(PAD, SLOPE, of, Some(0.0));
        assert!(!with.from_uphill.is_empty());
        for id in INSIDE {
            let [a, b] = [&with, &without].map(|r| first(r, id));
            assert!(a >= b * (1.0 - 1e-12), "{id} {force:?}: {a} {b}");
        }
    }
}

/// Pushed downhill the same way as the ground pushes, the lower bars and the
/// pad's shear take more than without it: at least what the footing takes
/// with the push as a load of the structure on it.
#[test]
fn the_push_bends_the_pad() {
    let of = load([20e3, 0.0, -300e3], [0.0; 3]);
    let with = run(PAD, SLOPE, of, None);
    let without = run(PAD, SLOPE, of, Some(0.0));
    let p = &with.from_uphill[0];
    // (Its line of action below the leg's foot, 2.8 m above the underside.)
    let below = 2.8 - p.above;
    let as_load = load([20e3 + p.force, 0.0, -300e3], [0.0, -below * p.force, 0.0]);
    let alone = run(PAD, SLOPE, as_load, Some(0.0));
    for id in [PAD_BELOW, PAD_SHEAR] {
        let [a, b, c] = [&with, &without, &alone].map(|r| first(r, id));
        assert!(a > 1.05 * b, "{id}: {a} {b}");
        assert!((a - c).abs() < 1e-6 * c, "{id}: {a} {c}");
    }
}

/// At the chimney's foot the push turns the same way as the leg does: the
/// load put at the leg's foot alone would say it turns back.
#[test]
fn the_push_leans_on_the_chimney() {
    let of = load([20e3, 0.0, 50e3], [0.0; 3]);
    let with = run(PAD, SLOPE, of, None);
    let c = &method(&with, CHIMNEY).cases[0];
    // The leg's 20 kN · 2.3 m, and what leans on the 2 m in the ground: on the
    // whole pad 0.3 m of topsoil without a friction angle and 1.7 m of gravel.
    let [sin, tan] = [f64::sin, f64::tan].map(|f| f(6f64.to_radians()));
    let k = |phi: f64| (1.0 - phi.to_radians().sin()) * (1.0 + sin);
    let by_ground =
        2.8 * 2.8 * tan * (k(0.0) * 16e3 * 0.3 * (2.0 - 0.15) + k(33.0) * 19e3 * 1.7 * 0.85);
    let hand = 20e3 * 2.3 + by_ground;
    let m = c.value("M").unwrap();
    assert!((m - hand).abs() < 1e-9 * hand, "{m} {hand}");
    assert!((c.value("z").unwrap() - 2.3).abs() < 1e-9);
}

/// A block's bars: at least what they take without the push, and more where
/// it goes the same way.
#[test]
fn a_block_with_bars_is_pushed() {
    for (x, more) in [(15e3, true), (-15e3, false), (0.0, true)] {
        let y = if x == 0.0 { 15e3 } else { 0.0 };
        let of = load([x, y, -20e3], [-y * 6.0, x * 6.0, 0.0]);
        let [a, b] = [None, Some(0.0)].map(|t| {
            let r = run(BLOCK_WITH_BARS, SLOPE, of, t);
            method(&r, BLOCK).cases[0].value("M").unwrap()
        });
        assert!(a >= b * (1.0 - 1e-12) && (!more || a > b), "{x}: {a} {b}");
    }
}

/// Said beside each of them, and nothing on level ground.
#[test]
fn it_is_said() {
    let of = load([20e3, 0.0, -300e3], [0.0; 3]);
    let said = |slope: &str| {
        let r = run(PAD, slope, of, None);
        let methods = &r.inside[0].methods;
        let with = |m: &&MethodResult| {
            (m.assumptions.iter()).any(|a| a.text.contains("the ground uphill"))
        };
        (methods.iter().filter(with).count(), INSIDE.len() + 2)
    };
    let (n, all) = said(SLOPE);
    assert_eq!(n, all);
    assert_eq!(said("slope = \"0 deg\"").0, 0);
}
