// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Footings tied by beams where the ground is not the same under each: a
//! surface that falls, water that slopes, boreholes. The frame is level.

use ohl_foundation_calc::framed::{BEARING, FORCES};
use ohl_foundation_calc::result::FootResult;
use ohl_foundation_calc::{Input, Results, calculate};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::loads::{CaseLoads, Foot, FootLoad, StandsOn, SupportLoads};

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

const TIED: &str = r#"
    [frame]
    width = "0.5 m"
    height = "0.8 m"
    underside = "1.6 m"
    on_ground = true
    origin = "test"
    elasticity = "30 GPa"
    cracked_share = 0.4
"#;

const SAND: &str = r#"
    id = "sand"
    origin = "test"
    slope = "0 deg"
    [water]
    depth = "2 m"
    [[layer]]
    name = "Sand"
    weight = "19 kN/m3"
    weight_saturated = "21 kN/m3"
    friction_angle = "33 deg"
    stiffness = "50 MPa"
    stiffness_upper = "150 MPa"
    poisson_ratio = 0.3
"#;

/// Over the line: F0, F3 on the left, F1, F2 on the right.
const AT: [[f64; 2]; 4] = [[-3.0, -3.0], [3.0, -3.0], [3.0, 3.0], [-3.0, 3.0]];
const TIP: [[f64; 3]; 4] = [
    [30e3, 4e3, 150e3],
    [40e3, -6e3, -420e3],
    [35e3, 5e3, -400e3],
    [25e3, 3e3, 120e3],
];

/// The ground with its one stiffness: nothing of it stiffer than elsewhere.
fn known(ground: &str) -> String {
    ground.replace("    stiffness_upper = \"150 MPa\"\n", "")
}

/// Beams as good as not there.
fn thin() -> String {
    TIED.replace("0.5 m", "0.0000001 m")
        .replace("0.8 m", "0.0001 m")
        .replace("30 GPa", "1 Pa")
}

/// `falls` 1 in 10 to the right of the line.
fn falling() -> String {
    let angle = 0.1_f64.atan().to_degrees();
    SAND.replace(
        "slope = \"0 deg\"",
        &format!("slope = \"{angle} deg\"\nslope_direction = \"90 deg\""),
    )
}

/// Under the feet `of` alone.
fn run(foundation: &str, ground: &str, of: &[usize]) -> Result<Results, String> {
    stood(foundation, ground, of, None)
}

/// The same, the loads from a structure that stood on `stands`.
fn stood(
    foundation: &str,
    ground: &str,
    of: &[usize],
    stands: Option<StandsOn>,
) -> Result<Results, String> {
    loaded(foundation, ground, of, stands, TIP)
}

/// The same under `loads`.
fn loaded(
    foundation: &str,
    ground: &str,
    of: &[usize],
    stands: Option<StandsOn>,
    on: [[f64; 3]; 4],
) -> Result<Results, String> {
    let foundation = FoundationType::parse(foundation).unwrap();
    let ground = GroundProfile::parse(ground).unwrap();
    let loads = SupportLoads {
        format: "ohl-support-loads".into(),
        version: 1,
        software: "test".into(),
        structure: "T1".into(),
        feet: (of.iter())
            .map(|k| Foot {
                id: format!("F{k}"),
                position: [AT[*k][0], AT[*k][1], 0.3],
                diameter: None,
                bending_stiffness: None,
            })
            .collect(),
        cases: vec![CaseLoads {
            stands,
            case: "wind".into(),
            solve: String::new(),
            clause: String::new(),
            own_factor: None,
            feet: (of.iter())
                .map(|k| FootLoad {
                    force: on[*k],
                    moment: [0.0; 3],
                })
                .collect(),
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
}

#[track_caller]
fn same(a: &FootResult, b: &FootResult) {
    assert_eq!((&a.foot, a.methods.len()), (&b.foot, b.methods.len()));
    for (a, b) in a.methods.iter().zip(&b.methods) {
        assert_eq!((a.id, &a.missing), (b.id, &b.missing));
        for (x, y) in a.cases.iter().zip(&b.cases) {
            assert_eq!(x.open, y.open, "{}", a.id);
            for (x, y) in [(x.ratio, y.ratio), (x.value("s"), y.value("s"))] {
                match (x, y) {
                    (Some(x), Some(y)) => {
                        assert!((x - y).abs() <= 1e-5 * y.abs(), "{}: {x} {y}", a.id);
                    }
                    (x, y) => assert_eq!(x, y, "{}", a.id),
                }
            }
        }
    }
}

/// On a surface falling 0.1 to the right the right feet lie 0.6 m lower: with
/// beams as good as not there each footing is a separate one, those on the
/// left as given, those on the right 0.6 m less deep and out of the ground.
#[test]
fn a_level_frame_lies_less_deep_downhill() {
    let tied = run(&format!("{PAD}{}", thin()), &falling(), &[0, 1, 2, 3]).unwrap();
    let left = run(PAD, &falling(), &[0, 3]).unwrap();
    let less = (PAD.replace("depth = \"2.5 m\"", "depth = \"1.9 m\""))
        .replace("above_ground = \"0.3 m\"", "above_ground = \"0.9 m\"");
    let right = run(&less, &falling(), &[1, 2]).unwrap();
    same(&tied.feet[0], &left.feet[0]);
    same(&tied.feet[3], &left.feet[1]);
    same(&tied.feet[1], &right.feet[0]);
    same(&tied.feet[2], &right.feet[1]);
    assert!((tied.under[1].higher - 0.6).abs() < 1e-9);
    assert!(tied.notes.iter().any(|n| n.contains("up to 0.60 m less")));
}

/// A frame deep enough for level ground and not for the slope.
#[test]
fn a_pad_that_would_stand_out_is_refused() {
    let shallow = format!("{PAD}{TIED}")
        .replace("depth = \"2.5 m\"", "depth = \"1.1 m\"")
        .replace("underside = \"1.6 m\"", "underside = \"0.9 m\"");
    let e = run(&shallow, &falling(), &[0, 1, 2, 3]).unwrap_err();
    assert!(
        e.contains("foot F1 lies 0.60 m") && e.contains("0.10 m out"),
        "{e}"
    );
}

/// Water that slopes, a borehole at each foot, both with beams as good as not
/// there: as separate footings, each in its own ground.
#[test]
fn every_corner_stands_in_its_own_ground() {
    let sloping = SAND.replace(
        "depth = \"2 m\"",
        "depth = \"2 m\"\nslope = \"6 deg\"\nslope_direction = \"90 deg\"",
    );
    let mut drilled = SAND
        .replace("[water]\n", "")
        .replace("    depth = \"2 m\"\n", "");
    for (name, [x, y], water) in [("A", AT[0], 2.4), ("B", AT[1], 1.2), ("C", AT[2], 1.9)] {
        drilled += &format!(
            "\n[[borehole]]\nname = \"{name}\"\nat = [{x:?}, {y:?}]\nwater = \"{water} m\"\nlayer = \
             [{{ name = \"Sand\", to = \"9 m\" }}]\n"
        );
    }
    for ground in [sloping, drilled] {
        let tied = run(&format!("{PAD}{}", thin()), &ground, &[0, 1, 2, 3]).unwrap();
        let apart = run(PAD, &ground, &[0, 1, 2, 3]).unwrap();
        for (a, b) in tied.feet.iter().zip(&apart.feet) {
            same(a, b);
        }
        // (Not alike by chance.)
        let pulled = |k: usize| tied.feet[k].methods[0].cases[0].ratio;
        assert_ne!(pulled(0), pulled(3));
    }
}

const NOT_LEVEL: &str = "the water does not stand level under the foundation";

fn note<'a>(r: &'a Results, words: &str) -> Option<&'a str> {
    let mut of = r.notes.iter().filter(|n| n.contains(words));
    let one = of.next().map(String::as_str);
    assert!(of.next().is_none(), "said twice: {words}");
    one
}

/// Sand 9 m deep in a borehole at every foot, with the water so deep; none: a
/// dry one.
fn wet(water: [Option<f64>; 4]) -> String {
    let mut out = SAND
        .replace("[water]\n", "")
        .replace("    depth = \"2 m\"\n", "");
    for (k, ([x, y], water)) in AT.iter().zip(water).enumerate() {
        let water = water.map_or("no_water_to = \"9 m\"".into(), |w| {
            format!("water = \"{w} m\"")
        });
        out += &format!(
            "\n[[borehole]]\nname = \"B{k}\"\nat = [{x:?}, {y:?}]\n{water}\nlayer = [{{ name = \
             \"Sand\", to = \"9 m\" }}]\n"
        );
    }
    out
}

/// The largest ratio and the largest force of every method, by its id and the
/// force's symbol.
fn largest(r: &Results) -> std::collections::BTreeMap<String, f64> {
    let mut out = std::collections::BTreeMap::new();
    let feet = r.feet.iter().flat_map(|f| &f.methods);
    for m in feet.chain(&r.frame).chain(&r.movement) {
        for c in &m.cases {
            assert!(c.open.is_none(), "{}: {:?}", m.id, c.open);
            let of = c.ratio.map(|v| (m.id.to_owned(), v));
            let forces = (c.values.iter())
                .filter(|v| m.id == FORCES && !v.symbol.is_empty())
                .map(|v| (v.symbol.to_owned(), v.value));
            for (of, v) in of.into_iter().chain(forces) {
                let most = out.entry(of).or_insert(v);
                *most = most.max(v);
            }
        }
    }
    out
}

/// Where the water does not stand as high over the underside of each footing
/// of a frame, it is taken high under some and down under the others, each way
/// round: every ratio and every force is the largest of the frame with the
/// water down in the boreholes at some of the feet, all 16 ways, and names the way it came from.
/// So too under loads that say what the structure stood on.
#[test]
fn a_frame_has_the_water_high_under_some_feet_alone() {
    const SOME: &str = "water at its highest under F";
    let tied = format!("{PAD}{TIED}");
    let of = |water, stands| stood(&tied, &known(&wet(water)), &[0, 1, 2, 3], stands).unwrap();
    let levels = [Some(0.5), Some(0.5), Some(2.2), Some(2.2)];
    for soft in [None, Some(true)] {
        let stands = || {
            soft.map(|s| StandsOn {
                settles: vec![s; 4],
                tilts: vec![s; 4],
                shifts: vec![s; 4],
                beams: vec![s; 4],
                ..StandsOn::default()
            })
        };
        let now = of(levels, stands());
        let text = serde_json::to_string(&now).unwrap();
        assert!(text.contains(SOME) && text.contains(", down at the underside under F"));
        let now = largest(&now);
        let mut most = std::collections::BTreeMap::new();
        for ways in 0..16 {
            // (Down is at the underside, 2.5 m deep.)
            let some =
                std::array::from_fn(|k| levels[k].filter(|_| ways >> k & 1 == 1).or(Some(2.5)));
            for (of, v) in largest(&of(some, stands())) {
                let m = most.entry(of).or_insert(v);
                *m = m.max(v);
            }
        }
        for (of, v) in &now {
            let other = most.get(of).unwrap();
            assert!((v - other).abs() <= 1e-5 * other.abs(), "{of}: {v} {other}");
        }
    }
    // As high under all, or dry: high under all and down under all.
    for water in [Some(1.2), None] {
        let text = serde_json::to_string(&of([water; 4], None)).unwrap();
        assert!(!text.contains(SOME), "{water:?}");
    }
}

/// Water that falls under a foundation lifts one edge more: said, with the
/// moment of the pressure by hand, for a pad, and for a slab the larger.
#[test]
fn water_that_is_not_level_under_a_foundation_is_said() {
    let falls = SAND.replace(
        "depth = \"2 m\"",
        "depth = \"1 m\"\nslope = \"5 deg\"\nslope_direction = \"90 deg\"",
    );
    let by_hand = |b: f64, l: f64| 9.80665 * 5_f64.to_radians().tan() * b.powi(3) * l / 12.0;
    let slab = PAD.replace("[footing]", "[slab]").replace("2.4 m", "9 m");
    for (foundation, side) in [(PAD.to_owned(), 2.4), (slab, 9.0)] {
        let r = run(&foundation, &falls, &[0, 1, 2, 3]).unwrap();
        let text = note(&r, NOT_LEVEL).unwrap();
        let m = format!("up to {:.1} kN\u{b7}m", by_hand(side, side));
        assert!(
            text.contains(&m) && text.contains("safe with"),
            "{m}: {text}"
        );
        let level = run(&foundation, SAND, &[0, 1, 2, 3]).unwrap();
        assert!(note(&level, NOT_LEVEL).is_none());
    }
}

/// The moment and the lift said in a note, kN·m and kN.
fn left_out(text: &str) -> (f64, f64) {
    let after = |words: &str| {
        let rest = text.split(words).nth(1).unwrap_or("0 ");
        rest.split(' ').next().unwrap().parse::<f64>().unwrap()
    };
    (after("a moment of up to "), after("a lift of up to "))
}

/// A slab of 9 × 9 m whose middle is dry. Water that falls to the right: wet
/// under the left edge alone. Boreholes with water on the left and none on the
/// right: wet under the left side. Said, with a moment and a lift no smaller
/// than by hand (a triangle of pressure on a strip w wide, its middle w/3 from
/// the wet end) and not much larger. In the ground given as dry: nothing.
#[test]
fn a_dry_middle_and_a_wet_edge_are_said_under_a_slab() {
    let slab = PAD.replace("[footing]", "[slab]").replace("2.4 m", "9 m");
    let steep = 5_f64.to_radians().tan();
    let falls = SAND.replace(
        "depth = \"2 m\"",
        "depth = \"2.7 m\"\nslope = \"5 deg\"\nslope_direction = \"90 deg\"",
    );
    let gamma = 9.80665;
    // Over the underside at the left edge 0.39 m less 0.2 m.
    let edge = 4.5 * steep - 0.2;
    let w = edge / steep;
    let lift = gamma * edge * w / 2.0 * 9.0;
    let one = (lift * (4.5 - w / 3.0), lift);
    // From 1 m deep at the holes on the left (3 m from the middle), and from
    // there on level, to none down to 9 m on the right: 1.5 m over the
    // underside, 0 where it is 2.5 m deep, 1.125 m farther on.
    let w = 6.0 * 1.5 / 8.0;
    let (even, slope) = (gamma * 1.5 * 1.5 * 9.0, gamma * 1.5 * w / 2.0 * 9.0);
    let two = (even * 3.75 + slope * (3.0 - w / 3.0), even + slope);
    let side = wet([Some(1.0), None, None, Some(1.0)]);
    for (ground, (moment, lift)) in [(falls, one), (side, two)] {
        let r = run(&slab, &ground, &[0, 1, 2, 3]).unwrap();
        let text = note(&r, NOT_LEVEL).unwrap();
        assert!(text.contains("0.00 m in the middle"), "{text}");
        let said = left_out(text);
        assert!(
            said.0 >= moment - 0.05 && said.0 < 1.25 * moment,
            "{moment} {text}"
        );
        assert!(
            said.1 >= lift - 0.05 && said.1 < 1.25 * lift,
            "{lift} {text}"
        );
    }
    let dry = run(&slab, &wet([None; 4]), &[0, 1, 2, 3]).unwrap();
    assert!(note(&dry, NOT_LEVEL).is_none());
}

/// Where the way the surface falls to is not given, the water that goes along
/// with it falls some way: said with the one that is worst.
#[test]
fn water_on_a_slope_that_falls_some_way_is_said() {
    let slab = (PAD.replace("[footing]", "[slab]"))
        .replace("length = \"2.4 m\"", "length = \"9 m\"")
        .replace("width = \"2.4 m\"", "width = \"8 m\"");
    let any = SAND.replace("slope = \"0 deg\"", "slope = \"4 deg\"");
    let of = |ground: &str| {
        let r = run(&slab, ground, &[0, 1, 2, 3]).unwrap();
        left_out(note(&r, NOT_LEVEL).unwrap()).0
    };
    let every = of(&any);
    for way in [0, 20, 45, 90, 200] {
        let to = format!("slope = \"4 deg\"\nslope_direction = \"{way} deg\"");
        let one = of(&any.replace("slope = \"4 deg\"", &to));
        assert!(
            one <= every + 0.05 && one > 0.5 * every,
            "{way}: {one} {every}"
        );
    }
}

/// Where the water stands as high over all undersides, a frame is calculated
/// with it at levels in between too: a footing can tip sooner there than with
/// the water at its highest or down at the underside. Checked against the program
/// before that, which knew the two ends alone, started once at each level.
#[test]
fn a_frame_is_calculated_with_the_water_between_its_two_ends() {
    const TIPPING: &str = "footing-tipping";
    let tied = format!("{PAD}{TIED}");
    let mut on = TIP;
    (on[0][2], on[3][2]) = (195e3, 156e3);
    let of = |water: f64| {
        let ground = known(&wet([Some(water); 4]));
        loaded(&tied, &ground, &[0, 1, 2, 3], None, on).unwrap()
    };
    let r = of(0.5);
    let now = largest(&r)[TIPPING];
    let (ends, level) = (0.867_287, 0.894_930_6);
    assert!(now > 1.03 * ends && (now - level).abs() < 1e-6, "{now}");
    // It says at which level, and with the water no higher than that it is the
    // same.
    let feet = r.feet.iter().flat_map(|f| &f.methods);
    let named = feet
        .filter(|m| m.id == TIPPING)
        .any(|m| (m.cases[0].notes.iter()).any(|n| n.contains("water 1.75 m over the undersides")));
    let there = largest(&of(0.75))[TIPPING];
    assert!(named && (there - level).abs() < 1e-6, "{named} {there}");
}

/// The ground can be soft under some footings of a frame and stiff under the
/// others: every ratio and every force is the largest of the frame on each of
/// these grounds, by the calculation for a structure that says what it stood
/// on, cracked and not, and names the feet it came from.
#[test]
fn a_frame_stands_soft_under_some_feet_and_stiff_under_others() {
    let tied = format!("{PAD}{TIED}");
    let dry = wet([None; 4]);
    let now = run(&tied, &dry, &[0, 1, 2, 3]).unwrap();
    let text = serde_json::to_string(&now).unwrap();
    assert!(text.contains("ground soft under F") && text.contains(" and stiff under F"));
    let now = largest(&now);
    let on = |of: &dyn Fn(usize) -> bool, cracked| {
        let soft: Vec<bool> = (0..4).map(of).collect();
        let stands = StandsOn {
            settles: soft.clone(),
            tilts: soft.clone(),
            shifts: soft.clone(),
            beams: soft,
            cracked,
        };
        largest(&stood(&tied, &dry, &[0, 1, 2, 3], Some(stands)).unwrap())
    };
    let mut most = std::collections::BTreeMap::new();
    let mut alike = most.clone();
    for ways in 0..16 {
        for cracked in [false, true] {
            for (of, v) in on(&|k| ways >> k & 1 == 1, cracked) {
                let ends = (ways % 15 == 0).then_some(&mut alike);
                for into in [&mut most].into_iter().chain(ends) {
                    let m = into.entry(of.clone()).or_insert(v);
                    *m = f64::max(*m, v);
                }
            }
        }
    }
    for (of, v) in &now {
        let other = most.get(of).unwrap();
        assert!((v - other).abs() <= 1e-5 * other.abs(), "{of}: {v} {other}");
    }
    assert!(now["M"] > 1.2 * alike["M"], "{} {}", now["M"], alike["M"]);
}

/// Where the water does not stand as high over each underside too the ground is
/// soft under some footings and stiff under the others. No force and no ratio is
/// above the largest of the frame on each of these grounds with the water every
/// way round, nor further below it than the tenth the result names as margin,
/// and the moment is far above that of one soft or stiff under all.
#[test]
fn one_foot_is_softer_where_the_water_differs_too() {
    const NEAR: f64 = 0.1;
    let tied = format!("{PAD}{TIED}");
    let ground = wet([Some(0.5), Some(0.5), Some(2.2), Some(2.2)]);
    let all = [0, 1, 2, 3];
    let now = run(&tied, &ground, &all).unwrap();
    let text = serde_json::to_string(&now).unwrap();
    assert!(text.contains("ground soft under F") && text.contains(" and stiff under F"));
    let now = largest(&now);
    let mut most = std::collections::BTreeMap::new();
    let mut alike = most.clone();
    for ways in 0..16_u8 {
        for cracked in [false, true] {
            let soft: Vec<bool> = (0..4).map(|k| ways >> k & 1 == 1).collect();
            let stands = StandsOn {
                settles: soft.clone(),
                tilts: soft.clone(),
                shifts: soft.clone(),
                beams: soft,
                cracked,
            };
            let on = stood(&tied, &ground, &all, Some(stands)).unwrap();
            for (of, v) in largest(&on) {
                let ends = (ways % 15 == 0).then_some(&mut alike);
                for into in [&mut most].into_iter().chain(ends) {
                    let m = into.entry(of.clone()).or_insert(v);
                    *m = f64::max(*m, v);
                }
            }
        }
    }
    for (of, v) in &now {
        let other = most.get(of).unwrap();
        let least = other * (1.0 - NEAR);
        assert!(
            *v <= other * (1.0 + 1e-5) && *v >= least,
            "{of}: {v} {other}"
        );
    }
    assert!(now["M"] > 1.2 * alike["M"], "{} {}", now["M"], alike["M"]);
}

/// Levels between the highest and the underside are not calculated where the
/// water does not stand as high over each: said for a frame then, not where it
/// does, all is dry, the water lies below the underside, or no beams tie the
/// footings.
#[test]
fn water_in_between_is_said_for_a_frame() {
    const BETWEEN: &str = "with no level in between";
    let tied = format!("{PAD}{TIED}");
    let of = |foundation: &str, water| run(foundation, &wet(water), &[0, 1, 2, 3]).unwrap();
    let uneven = [Some(0.5), Some(0.5), Some(1.0), Some(1.0)];
    assert!(note(&of(&tied, uneven), BETWEEN).is_some());
    for (foundation, water) in [
        (tied.as_str(), [None; 4]),
        (&tied, [Some(0.5); 4]),
        (&tied, [Some(2.6); 4]),
        (PAD, uneven),
    ] {
        assert!(note(&of(foundation, water), BETWEEN).is_none());
    }
}

/// Clay over gravel close under the pad, the water in the clay: that the water
/// in the gravel can press is said, with what the foundation and the clay below
/// it hold down by hand. Not where the water given is the gravel's, the clay
/// ends far below, or nothing holds water back.
#[test]
fn water_under_pressure_below_a_tight_layer_is_said() {
    const PRESSED: &str = "holds water back";
    let clay = |to: &str, water: &str| {
        SAND.replace("depth = \"2 m\"", &format!("depth = \"{water} m\""))
            .replace(
                "[[layer]]\n",
                &format!(
                    "[[layer]]\n    name = \"Clay\"\n    to = \"{to} m\"\n    weight = \"17 \
                 kN/m3\"\n    weight_saturated = \"18 kN/m3\"\n    undrained_strength = \"50 \
                 kPa\"\n    stiffness = \"5 MPa\"\n    poisson_ratio = 0.35\n    [[layer]]\n"
                ),
            )
    };
    let r = run(PAD, &clay("4", "1"), &[0, 1, 2, 3]).unwrap();
    let text = note(&r, PRESSED).unwrap();
    let (pad, neck, g) = (2.4 * 2.4, 0.7 * 0.7, 9.80665);
    let on = (pad * 0.6 + neck * 2.2) * 2.4 * g + (pad - neck) * 1.9 * 17.0;
    let up = (on / pad + 1.5 * 17.0) / g - 4.0;
    assert!(
        text.contains(&format!("{up:.1} m above the surface")) && text.contains("from 4.0 m down"),
        "{up}: {text}"
    );
    let slab = PAD.replace("[footing]", "[slab]").replace("2.4 m", "9 m");
    let of = |foundation: &str, ground: &str| {
        note(&run(foundation, ground, &[0, 1, 2, 3]).unwrap(), PRESSED).is_some()
    };
    assert!(of(&slab, &clay("8", "1")));
    for ground in [clay("4", "4.2"), clay("8", "1"), SAND.to_owned()] {
        assert!(!of(PAD, &ground), "{ground}");
    }
}

/// With real beams on the slope: a result for everything, and no better than
/// on level ground.
#[test]
fn a_frame_on_a_slope_is_never_better() {
    let of = |ground: &str| run(&format!("{PAD}{TIED}"), ground, &[0, 1, 2, 3]).unwrap();
    // (With one value of the stiffness, and with two: soft under some footings.)
    let pairs = [(known(SAND), known(&falling())), (SAND.into(), falling())];
    let ratio = |r: &Results, k: usize, m: usize| r.feet[k].methods[m].cases[0].ratio;
    for (level, slope) in pairs {
        let (level, slope) = (of(&level), of(&slope));
        for m in 0..4 {
            let worst = |r: &Results| (0..4).filter_map(|k| ratio(r, k, m)).fold(0.0, f64::max);
            assert!(worst(&slope) > worst(&level), "{m}");
        }
        for id in [FORCES, BEARING] {
            let m = slope.frame.iter().find(|m| m.id == id).unwrap();
            assert!(m.missing.is_empty() && m.cases[0].open.is_none(), "{id}");
        }
    }
}

/// A frame under loads that say what each footing stood on has them on that
/// ground alone: with all of it at one end no more than in all the states there
/// are, with one footing on soft ground among stiff ones a larger moment in the
/// beams than with all of it at one end.
#[test]
fn a_frame_on_the_ground_the_structure_stood_on() {
    let foundation = format!("{PAD}{TIED}");
    let ground = SAND.replace("150 MPa", "1000 MPa");
    let all = [0, 1, 2, 3];
    let moment = |stands: Option<StandsOn>| {
        let r = stood(&foundation, &ground, &all, stands).unwrap();
        let m = r.frame.iter().find(|m| m.id == FORCES).unwrap();
        (m.cases.iter().flat_map(|c| &c.values))
            .filter(|v| v.symbol == "M")
            .map(|v| v.value)
            .fold(0.0, f64::max)
    };
    let on = |soft: [bool; 4], cracked: bool| {
        moment(Some(StandsOn {
            settles: soft.to_vec(),
            tilts: soft.to_vec(),
            shifts: soft.to_vec(),
            beams: soft.to_vec(),
            cracked,
        }))
    };
    let ends = [(true, false), (true, true), (false, false), (false, true)]
        .map(|(soft, cracked)| on([soft; 4], cracked));
    let every = moment(None);
    let most = ends.into_iter().fold(0.0, f64::max);
    assert!(most <= every * (1.0 + 1e-6), "{ends:?} {every}");
    let one = on([false, true, false, false], false);
    assert!(one > 1.1 * most, "{one} {most}");
}

/// Clay over gravel in two boreholes, the right one ended in the clay
/// `ended` m deep. `clay`: its weight and Poisson's ratio; `gravel`: its
/// highest stiffness.
fn clay_or_gravel([weight, nu]: [f64; 2], ended: u32, gravel: &str) -> String {
    let layer = |name: &str, weight: f64, angle: u32, low: u32, high: &str, nu: f64| {
        format!(
            "[[layer]]\nname = \"{name}\"\nweight = \"{weight} kN/m3\"\nweight_saturated = \"{} \
             kN/m3\"\nfriction_angle = \"{angle} deg\"\nstiffness = \"{low} \
             MPa\"\n{high}\npoisson_ratio = {nu}\n",
            weight + 1.0
        )
    };
    let hole = |name: &str, x: f64, layers: &str| {
        format!(
            "[[borehole]]\nname = \"{name}\"\nat = [{x:?}, 0.0]\nno_water_to = \"9 m\"\nlayer = \
             [{layers}]\n"
        )
    };
    [
        "id = \"G\"\norigin = \"test\"\nslope = \"0 deg\"\n".to_owned(),
        layer("Clay", weight, 24, 8, "stiffness_upper = \"20 MPa\"", nu),
        layer("Gravel", 20.0, 35, 60, gravel, 0.3),
        hole(
            "A",
            -9.0,
            "{ name = \"Clay\", to = \"1 m\" }, { name = \"Gravel\", to = \"9 m\" }",
        ),
        hole(
            "B",
            9.0,
            &format!("{{ name = \"Clay\", to = \"{ended} m\" }}"),
        ),
    ]
    .concat()
}

/// What a footing on stiff ground takes per settlement, MN/m.
fn stiff(r: &Results) -> Option<f64> {
    let all = r.feet.iter().flat_map(|f| &f.methods).chain(r.together());
    let mut inputs = all.flat_map(|m| &m.inputs);
    let v = inputs.find(|v| v.name == "load per settlement of a footing, stiff ground")?;
    Some(v.value / 1e6)
}

/// Clay over gravel, the right borehole ended in the clay: it can go on under
/// every foot, and is taken as the weaker one; under one of them there can be
/// the gravel all the same. By hand, per foot of 2.4 × 2.4 m with ν = 0.3:
/// G = 0.4 M / 1.4, E / (1 − ν²) = 2 G · 1.3 / 0.91, times 2.4 m and 1.08:
/// with M = 180 MPa 380.9 MN/m, with the clay's highest, 20 MPa, 42.3.
#[test]
fn a_foot_can_stand_on_the_stiffer_of_two_layers() {
    let ground = |gravel: &str| clay_or_gravel([18.0, 0.3], 4, gravel);
    let tied = format!("{PAD}{TIED}");
    let r = run(
        &tied,
        &ground("stiffness_upper = \"180 MPa\""),
        &[0, 1, 2, 3],
    )
    .unwrap();
    let plane: f64 = 2.0 * (0.4 / 1.4 * 180.0) * 1.3 / 0.91;
    let by_hand = plane * 2.4 * 1.08;
    assert!((by_hand - 380.9).abs() < 0.1);
    let found = stiff(&r).unwrap();
    assert!((found - by_hand).abs() < 1e-6 * by_hand, "{found}");
    // The soft end, what holds and what settles: the clay's.
    assert!(
        r.notes
            .iter()
            .any(|n| n.contains("Clay, the weakest; for a foot on stiff ground")),
        "{:?}",
        r.notes
    );
    // The gravel at most as stiff as at least, 60 MPa: a third.
    let less = run(
        &tied,
        &ground("stiffness_upper = \"60 MPa\""),
        &[0, 1, 2, 3],
    )
    .unwrap();
    assert!((stiff(&less).unwrap() - by_hand / 3.0).abs() < 1e-6 * by_hand);
    // Not known how stiff the gravel can be: no stiff end, and said.
    let r = run(&tied, &ground(""), &[0, 1, 2, 3]).unwrap();
    assert_eq!(stiff(&r), None);
    let said = serde_json::to_string(&r).unwrap();
    assert!(
        said.contains("highest stiffness to be expected") && said.contains("layer Gravel"),
        "{:?}",
        r.notes
    );
}

/// The clay heavier than the gravel, so that neither is the weaker one: the
/// mean of both has the clay's Poisson's ratio, 0.4, with the gravel's highest
/// stiffness. By hand with it alone: G = 180 / 6 = 30 MPa, 2 G / (1 − ν) =
/// 100 MPa, times 2.4 m and 1.08: 259 MN/m, softer than the gravel by itself,
/// 380.9. Now the higher G, 51.4 MPa, and the higher K, 140 MPa, of all:
/// 4 G (3 K + G) / (3 K + 4 G) = 155.0 MPa, 401.7 MN/m.
#[test]
fn of_two_mixed_a_stiff_foot_has_the_stiffer_ones_own_values() {
    let ground = clay_or_gravel([21.0, 0.4], 2, "stiffness_upper = \"180 MPa\"");
    let r = run(&format!("{PAD}{TIED}"), &ground, &[0, 1, 2, 3]).unwrap();
    let [g, k] = [180.0 * 0.4 / 1.4, 180.0 * 1.4 / 1.8_f64];
    let plane = 4.0 * g * (3.0 * k + g) / (3.0 * k + 4.0 * g);
    let by_hand = plane * 2.4 * 1.08;
    assert!((by_hand - 401.7).abs() < 0.1);
    let found = stiff(&r).unwrap();
    assert!((found - by_hand).abs() < 1e-6 * by_hand, "{found}");
}
