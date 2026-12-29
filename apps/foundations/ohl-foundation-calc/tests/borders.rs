// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A layer's underside or the water that slopes along a line of structures
//! passes a depth the foundation has by itself (1.5 widths, its underside, a
//! casing's end) at every distance from it, down to under a micrometre. No
//! result may notice (invented numbers).

use std::collections::HashMap;

use ohl_foundation_calc::result::Turned;
use ohl_foundation_calc::{Input, Results, calculate};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::loads::{CaseLoads, Foot, FootLoad, SupportLoads};

const POLE: &str = include_str!("../../../../examples/foundations/pole-in-ground.ohlfo");
const BLOCK: &str = include_str!("../../../../examples/foundations/block-with-anchor-bolts.ohlfo");
const PAD: &str = include_str!("../../../../examples/foundations/pad-footing.ohlfo");
const FRAME: &str = include_str!("../../../../examples/foundations/closed-frame.ohlfo");
const PILES: &str = include_str!("../../../../examples/foundations/pad-on-micropiles.ohlfo");

const FIRM: &str = r#"
    weight = "19 kN/m3"
    weight_saturated = "20 kN/m3"
    friction_angle = "28 deg"
    undrained_strength = "60 kPa"
    stiffness = "20 MPa"
    poisson_ratio = 0.3
    subgrade_constant = "20 MN/m3"
    bond_strength = "120 kPa"
"#;
const GRAVEL: &str = r#"
    weight = "20 kN/m3"
    weight_saturated = "21 kN/m3"
    friction_angle = "36 deg"
    stiffness = "80 MPa"
    poisson_ratio = 0.3
    subgrade_constant = "60 MN/m3"
    bond_strength = "170 kPa"
"#;

/// What passes the depth.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Passes {
    /// The border between two layers of the same ground.
    Nothing,
    /// The border of firm ground over gravel.
    Layer,
    /// The water, in firm ground.
    Water,
}

/// How far the structures stand off the point the depths are given at, m.
const OFF: f64 = 10.0;
/// What the layer or the water falls by, ahead.
const FALLS: f64 = 0.02;

/// The ground in which `what` lies `deep` m under a structure at [`OFF`].
fn ground(what: Passes, deep: f64) -> String {
    let slope = format!(
        "slope = \"{} deg\"\nslope_direction = \"0 deg\"",
        FALLS.atan().to_degrees()
    );
    let at = deep - OFF * FALLS;
    let below = if what == Passes::Layer { GRAVEL } else { FIRM };
    let (water, layers) = if what == Passes::Water {
        (
            format!("depth = \"{at} m\"\n{slope}"),
            format!("[[layer]]\nname = \"One\"\n{FIRM}"),
        )
    } else {
        (
            "depth = \"0.7 m\"\nslope = \"0 deg\"".to_owned(),
            format!(
                "[[layer]]\nname = \"One\"\nto = \"{at} m\"\n{slope}\n{FIRM}\n\
                 [[layer]]\nname = \"Two\"\n{below}"
            ),
        )
    };
    format!(
        "id = \"G\"\norigin = \"test\"\ndug_away_to = \"0 m\"\nslope = \"0 deg\"\n\
         [water]\n{water}\n{layers}"
    )
}

/// The same ground in four boreholes round the structures: straight between
/// them, so as deep everywhere, and every foot has its own depths from them.
fn drilled(what: Passes, deep: f64) -> String {
    let below = if what == Passes::Layer { GRAVEL } else { FIRM };
    let mut out = format!(
        "id = \"G\"\norigin = \"test\"\ndug_away_to = \"0 m\"\nslope = \"0 deg\"\n\
         [[layer]]\nname = \"One\"\n{FIRM}\n[[layer]]\nname = \"Two\"\n{below}"
    );
    for (name, [x, y]) in [
        ("A", [-9.0, 0.0]),
        ("B", [9.0, 0.0]),
        ("C", [9.0, 2.0 * OFF]),
        ("D", [-9.0, 2.0 * OFF]),
    ] {
        let at = deep + (y - OFF) * FALLS;
        let (border, water) = if what == Passes::Water {
            (15.0, at)
        } else {
            (at, 0.7)
        };
        out += &format!(
            "[[borehole]]\nname = \"{name}\"\nat = [{x:?}, {y:?}]\nwater = \"{water} m\"\n\
             layer = [{{ name = \"One\", to = \"{border} m\" }}, {{ name = \"Two\", to = \"20 m\" }}]\n"
        );
    }
    out
}

/// `foundation` in it, the structure `ahead` m further along the line.
fn run(foundation: &str, ground: &str, ahead: f64) -> Results {
    let foundation = FoundationType::parse(foundation).unwrap();
    let ground = GroundProfile::parse(ground).unwrap();
    let pole = foundation.embedded.is_some();
    // (Feet abreast: the border as deep under all of them; a frame has some
    // behind and ahead.)
    let at: &[[f64; 2]] = if foundation.frame.is_some() {
        &[[-3.0, 0.0], [3.0, 0.0], [3.0, 6.0], [-3.0, 6.0]]
    } else {
        &[[3.0, 0.0]]
    };
    let feet = (at.iter().enumerate())
        .map(|(k, at)| Foot {
            id: format!("F{k}"),
            position: [at[0], OFF + ahead + at[1], 0.0],
            diameter: pole.then_some(0.5),
            bending_stiffness: pole.then_some(90e6),
        })
        .collect::<Vec<_>>();
    let load = |k: usize| FootLoad {
        force: [
            12e3,
            5e3,
            if at.len() == 1 {
                -150e3
            } else {
                [150e3, -420e3, -400e3, 120e3][k]
            },
        ],
        moment: if pole { [0.0, 60e3, 0.0] } else { [0.0; 3] },
    };
    let loads = SupportLoads {
        format: "ohl-support-loads".into(),
        version: 1,
        software: "test".into(),
        structure: "T1".into(),
        cases: vec![CaseLoads {
            stands: None,
            case: "wind".into(),
            solve: String::new(),
            clause: String::new(),
            own_factor: None,
            feet: (0..feet.len()).map(load).collect(),
            of_weight: Vec::new(),
            incomplete: Vec::new(),
            notes: Vec::new(),
        }],
        feet,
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

/// All the numbers of a calculation with their names.
fn numbers(r: &Results) -> Vec<(String, f64)> {
    let mut out = Vec::new();
    let feet = (r.feet.iter()).map(|f| (&f.foot, &f.methods));
    let inside = (r.inside.iter()).map(|f| (&f.foot, &f.methods));
    let all = "all".to_owned();
    let one = feet
        .chain(inside)
        .flat_map(|(f, m)| m.iter().map(move |m| (f, m)));
    for (foot, m) in one.chain(r.together().map(|m| (&all, m))) {
        let mut put = |what: &str, v: f64| {
            out.push((format!("{foot} {} {what}", m.id), v));
        };
        put("cases", if m.missing.is_empty() { 1.0 } else { 0.0 });
        for c in &m.cases {
            put("holds", if c.no_resistance { 0.0 } else { 1.0 });
            put("open", if c.open.is_some() { 1.0 } else { 0.0 });
            put("ratio", c.ratio.unwrap_or(-1.0));
            for v in c.values.iter().filter(|v| {
                v.unit != "m"
                    && !v.name.starts_with("part of the depth")
                    && !v.name.contains(" with it")
            }) {
                put(&v.name, v.value);
            }
            let mut most = [0.0_f64; 5];
            for s in &c.profile {
                for (most, of) in (most.iter_mut()).zip([s.shift, s.rotation, s.moment, s.shear]) {
                    *most = most.max(of[0].hypot(of[1]));
                }
            }
            for b in &c.beams {
                for s in &b.stations {
                    most[4] = most[4].max(s.moment.abs());
                }
            }
            // (A block's with bars, along its depth.)
            if !c.turned.is_empty() {
                let most = |f: fn(&Turned) -> f64| c.turned.iter().map(f).fold(0.0, f64::max);
                put("moment inside", most(|t| t.moment));
                put("shear inside", most(|t| t.shear));
            }
            for (name, v) in ["shift", "lean", "moment", "shear", "beam"]
                .iter()
                .zip(most)
            {
                put(&format!("largest {name}"), v);
            }
        }
    }
    // (Some names come once per beam or per foot.)
    let mut seen = HashMap::new();
    for (name, _) in &mut out {
        let n = seen.entry(name.clone()).or_insert(0);
        *n += 1;
        if *n > 1 {
            name.push_str(&format!(" #{n}"));
        }
    }
    out
}

/// The largest difference of `a` from `b`, of the larger, and in what.
fn apart(a: &[(String, f64)], b: &[(String, f64)]) -> (f64, String) {
    let mut worst = (0.0, String::new());
    for (name, a) in a {
        // (A value given only where there is water at the base, or a second
        // layer.)
        let Some((_, b)) = b.iter().find(|(other, _)| other == name) else {
            assert!(
                !name.ends_with(" ratio") && !name.ends_with(" holds"),
                "{name}"
            );
            continue;
        };
        let off = (a - b).abs() / a.abs().max(b.abs()).max(1e-9);
        if off > worst.0 || off.is_nan() {
            worst = (off, format!("{name}: {a} against {b}"));
        }
    }
    worst
}

/// `what` passes the depths `at` of `foundation`: right beside one, and
/// a millimetre above and below it (5 cm where nothing changes at the
/// border), nothing differs by more than `most`.
fn passes(named: (&str, &str), foundation: &str, at: &[f64], what: Passes, most: f64) {
    passes_in(ground, named, foundation, at, what, most);
}

/// The same in the ground as `made`.
fn passes_in(
    made: fn(Passes, f64) -> String,
    (name, method): (&str, &str),
    foundation: &str,
    at: &[f64],
    what: Passes,
    most: f64,
) {
    const NEAR: [f64; 7] = [7e-4, 3e-4, 1e-4, 3e-5, 1e-5, 2e-6, 3e-7];
    for deep in at {
        let g = made(what, *deep);
        let of = |off: f64| numbers(&run(foundation, &g, off / FALLS));
        let mut worst = (0.0, String::new(), 0.0);
        for side in [-1.0, 1.0] {
            let far = of(side * if what == Passes::Nothing { 5e-2 } else { 1e-3 });
            assert!(
                far.iter().any(|(name, _)| name.contains(method)),
                "{method}"
            );
            for near in NEAR {
                let (off, what) = apart(&of(side * near), &far);
                if off > worst.0 {
                    worst = (off, what, side * near);
                }
            }
        }
        println!("{name}, {what:?} at {deep} m: {worst:?}");
        assert!(worst.0 < most, "{name}, {what:?} at {deep} m: {worst:?}");
    }
}

#[test]
fn a_border_that_passes_a_poles_own_depths() {
    // 1.5 widths and the toe.
    let at = [1.2, 3.4];
    passes(("pole", "bending-pole"), POLE, &at, Passes::Nothing, 1e-3);
    passes(("pole", "bending-pole"), POLE, &at, Passes::Layer, 1e-2);
    passes(("pole", "bending-pole"), POLE, &at, Passes::Water, 1e-2);
}

#[test]
fn a_border_that_passes_a_blocks_underside() {
    passes(
        ("block", "moment inside"),
        BLOCK,
        &[2.2],
        Passes::Nothing,
        1e-3,
    );
    passes(
        ("block", "moment inside"),
        BLOCK,
        &[2.2],
        Passes::Layer,
        1e-2,
    );
    passes(
        ("block", "moment inside"),
        BLOCK,
        &[2.2],
        Passes::Water,
        1e-2,
    );
}

#[test]
fn a_border_that_passes_a_pads_own_depths() {
    // Its underside and its top.
    passes(
        ("pad", "footing-bearing"),
        PAD,
        &[2.5, 2.0],
        Passes::Nothing,
        1e-3,
    );
    passes(
        ("pad", "footing-bearing"),
        PAD,
        &[2.5, 2.0],
        Passes::Layer,
        1e-2,
    );
    passes(
        ("pad", "footing-bearing"),
        PAD,
        &[2.5, 2.0],
        Passes::Water,
        1e-2,
    );
}

#[test]
fn a_border_that_passes_a_frames_underside() {
    passes(
        ("frame", "frame-forces"),
        FRAME,
        &[3.5],
        Passes::Nothing,
        1e-3,
    );
    passes(
        ("frame", "frame-forces"),
        FRAME,
        &[3.5],
        Passes::Layer,
        1e-2,
    );
}

#[test]
fn a_border_that_passes_piles_own_depths() {
    // The upright ones' 1.5 widths below the pad and the casing's end.
    passes(
        ("piles", "pile-bending"),
        PILES,
        &[1.87, 7.6],
        Passes::Nothing,
        1e-3,
    );
    passes(
        ("piles", "pile-bending"),
        PILES,
        &[1.87],
        Passes::Layer,
        1e-2,
    );
}

/// Between boreholes every foot has depths of its own, so a border comes as
/// near to the pole's by chance alone.
#[test]
fn a_border_between_boreholes_that_passes_a_poles_own_depths() {
    for (what, most) in [
        (Passes::Nothing, 1e-3),
        (Passes::Layer, 1e-2),
        (Passes::Water, 1e-2),
    ] {
        let named = ("pole between boreholes", "bending-pole");
        passes_in(drilled, named, POLE, &[1.2, 3.4], what, most);
    }
}
