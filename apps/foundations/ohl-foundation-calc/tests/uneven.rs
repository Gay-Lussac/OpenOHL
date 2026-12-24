// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Layers, water and a surface that slope by themselves: every foot in its
//! own column of the ground (invented numbers).

use ohl_foundation_calc::giving::{State, with_law};
use ohl_foundation_calc::report::document;
use ohl_foundation_calc::{FootResult, Input, Results, calculate};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::loads::{CaseLoads, Foot, FootLoad, SupportLoads};

const PAD: &str = r#"
    id = "pad"
    [footing]
    length = "2 m"
    width = "2 m"
    pad_height = "0.5 m"
    chimney_width = "0.6 m"
    depth = "2.5 m"
    above_ground = "0.3 m"
    contact = "cast_against_ground"
    [concrete]
    density = "2400 kg/m3"
"#;

/// Clay down to `clay`, gravel under it, water at `water`; `more` of the
/// clay's underside and of the surface.
fn ground(surface: &str, water: &str, clay: &str) -> String {
    format!(
        r#"
        id = "G"
        origin = "test"
        dug_away_to = "0 m"
        {surface}
        [water]
        {water}
        [[layer]]
        name = "Clay"
        {clay}
        weight = "18 kN/m3"
        weight_saturated = "19 kN/m3"
        friction_angle = "24 deg"
        undrained_strength = "50 kPa"
        stiffness = "8 MPa"
        poisson_ratio = 0.3
        [[layer]]
        name = "Gravel"
        weight = "20 kN/m3"
        weight_saturated = "21 kN/m3"
        friction_angle = "35 deg"
        stiffness = "60 MPa"
        poisson_ratio = 0.3
        "#
    )
}

fn deg(tan: f64) -> f64 {
    tan.atan().to_degrees()
}

/// Two feet 6 m apart across the line, one height, each pushed and pressed
/// alike, then pulled.
fn loads() -> SupportLoads {
    let case = |name: &str, up: f64| CaseLoads {
        stands: None,
        case: name.into(),
        solve: String::new(),
        clause: String::new(),
        own_factor: None,
        feet: vec![
            FootLoad {
                force: [15e3, 0.0, up],
                moment: [0.0; 3],
            };
            2
        ],
        of_weight: Vec::new(),
        incomplete: Vec::new(),
        notes: Vec::new(),
    };
    SupportLoads {
        format: "ohl-support-loads".into(),
        version: 1,
        software: "test".into(),
        structure: "T1".into(),
        feet: (["left", "right"].iter().zip([-3.0, 3.0]))
            .map(|(id, x)| Foot {
                id: (*id).into(),
                position: [x, 0.0, 0.0],
                diameter: None,
                bending_stiffness: None,
            })
            .collect(),
        cases: vec![case("pressed", -200e3), case("pulled", 60e3)],
        failed: Vec::new(),
        notes: Vec::new(),
    }
}

fn run(pad: &str, ground: &str) -> Result<Results, String> {
    let (foundation, ground) = (
        FoundationType::parse(pad).unwrap(),
        GroundProfile::parse(ground).unwrap(),
    );
    let loads = loads();
    let input = Input {
        foundation: &foundation,
        ground: &ground,
        loads: &loads,
        rotation_limit: None,
        software: "test",
    };
    let r = calculate(&input)?;
    let html = document(&input, &r, "2026-12-23").html();
    assert!(!html.contains("NaN"));
    assert_eq!(
        html.contains("Stands higher than given"),
        !r.under.is_empty()
    );
    Ok(r)
}

/// All a foot's ratios, with the names of their methods.
fn ratios(f: &FootResult) -> Vec<(&str, Vec<Option<f64>>)> {
    (f.methods.iter())
        .map(|m| (m.id, m.cases.iter().map(|c| c.ratio).collect()))
        .collect()
}

fn same(a: &FootResult, b: &FootResult) {
    let (a, b) = (ratios(a), ratios(b));
    assert!(a.iter().any(|m| m.1.iter().any(Option::is_some)));
    assert_eq!(a.len(), b.len());
    for ((id, a), (other, b)) in a.iter().zip(&b) {
        assert_eq!((id, a.len()), (other, b.len()));
        for (a, b) in a.iter().zip(b) {
            let near = match (a, b) {
                (Some(a), Some(b)) => (a - b).abs() <= 1e-9 * b.abs(),
                (a, b) => a == b,
            };
            assert!(near, "{id}: {a:?} {b:?}");
        }
    }
}

const LEVEL: &str = "slope = \"0 deg\"";

/// The clay's underside 3 m down in the middle and falling 1 in 10 to the
/// right, the water 2 m down falling the other way: under the left foot 2.7
/// and 2.3 m, under the right one 3.3 and 1.7 m. Each foot is as in a level
/// ground with those.
#[test]
fn each_foot_is_calculated_in_its_own_ground() {
    let falls = |way: f64| {
        format!(
            "slope = \"{} deg\"\nslope_direction = \"{way} deg\"",
            deg(0.1)
        )
    };
    let water = format!("depth = \"2 m\"\n{}", falls(-90.0));
    let clay = format!("to = \"3 m\"\n{}", falls(90.0));
    let r = run(PAD, &ground(LEVEL, &water, &clay)).unwrap();
    for (foot, (water, clay)) in [(2.3, 2.7), (1.7, 3.3)].into_iter().enumerate() {
        let alone = ground(
            LEVEL,
            &format!("depth = \"{water} m\""),
            &format!("to = \"{clay} m\""),
        );
        let level = run(PAD, &alone).unwrap();
        same(&r.feet[foot], &level.feet[foot]);
        assert!(level.under.is_empty());
        let u = &r.under[foot];
        assert!((u.to[0].unwrap() - clay).abs() < 1e-9 && u.to[1].is_none());
        assert!((u.water.unwrap() - water).abs() < 1e-9 && u.higher == 0.0);
    }
    assert_ne!(ratios(&r.feet[0]), ratios(&r.feet[1]));
    let off = r.measures.iter().find(|m| m.name.contains("under a foot"));
    assert!((off.unwrap().value - 0.3).abs() < 1e-9);
    // Half the pad, 1 m, times 1 in 10.
    assert!(
        r.notes.iter().any(|n| n.contains("up to 0.10 m higher")),
        "{:?}",
        r.notes
    );
}

/// The surface falls 1 in 10 to the right under two feet at one height: the
/// right one stands 0.6 m more above it, with the longer arm; its layers are
/// as deep as the left one's.
#[test]
fn a_foot_down_the_slope_stands_higher() {
    let falls = format!("slope = \"{} deg\"\nslope_direction = \"90 deg\"", deg(0.1));
    let r = run(PAD, &ground(&falls, "depth = \"2 m\"", "to = \"3 m\"")).unwrap();
    let higher: Vec<f64> = r.under.iter().map(|u| u.higher).collect();
    assert!(
        higher[0] == 0.0 && (higher[1] - 0.6).abs() < 1e-9,
        "{higher:?}"
    );
    assert_eq!(r.under[0].to, r.under[1].to);
    let longer = PAD.replace("above_ground = \"0.3 m\"", "above_ground = \"0.9 m\"");
    let taller = run(&longer, &ground(&falls, "depth = \"2 m\"", "to = \"3 m\"")).unwrap();
    // (The longer chimney's own weight is not in it.)
    let tips = |r: &Results, k: usize| {
        let m = r.feet[k].methods.iter().find(|m| m.id == "footing-tipping");
        m.unwrap().cases[0].ratio.unwrap()
    };
    assert!(tips(&r, 1) > 1.05 * tips(&r, 0));
    assert!((tips(&r, 1) / tips(&taller, 0) - 1.0).abs() < 0.03);
    // Not said where it falls to: as given, and to be confirmed.
    let r = run(
        PAD,
        &ground("slope = \"5 deg\"", "depth = \"2 m\"", "to = \"3 m\""),
    )
    .unwrap();
    assert!(r.under.is_empty());
}

/// What cannot be calculated is said, not guessed.
#[test]
fn what_is_missing_is_said() {
    let clay = "to = \"3 m\"\nslope = \"0 deg\"";
    let e = run(PAD, &ground("", "depth = \"2 m\"", clay)).unwrap_err();
    assert!(e.contains("asks for the surface's `slope`"), "{e}");
    let tied =
        PAD.to_owned() + "[frame]\nwidth = \"0.4 m\"\nheight = \"0.6 m\"\nunderside = \"0.8 m\"\n";
    if FoundationType::parse(&tied).is_ok() {
        let e = run(&tied, &ground(LEVEL, "depth = \"2 m\"", clay)).unwrap_err();
        assert!(e.contains("frame"), "{e}");
    }
}

/// Feet that give stand each in its own ground too: the one on more clay
/// settles more.
#[test]
fn a_giving_foot_gives_as_its_own_ground() {
    let clay = format!(
        "to = \"3 m\"\nslope = \"{} deg\"\nslope_direction = \"90 deg\"",
        deg(0.2)
    );
    // (Down to the gravel under the left foot, 0.6 m above the pad's.)
    let g = GroundProfile::parse(&ground(LEVEL, "depth = \"9 m\"", &clay)).unwrap();
    let f = FoundationType::parse(PAD).unwrap();
    let loads = loads();
    let moved = with_law(&f, &g, &loads.feet, |law| {
        law.moves(&State::of(&[true, true]), &loads.cases[0].feet, None)
    });
    let feet = moved.unwrap().unwrap().feet;
    assert!(
        feet[0][2] < 0.0 && feet[1][2] < 1.5 * feet[0][2],
        "{feet:?}"
    );
}

/// `ground` with its depths in boreholes: name, place, clay down to, end,
/// water, all in m.
fn drilled(surface: &str, holes: &[(&str, [f64; 2], f64, f64, f64)]) -> String {
    let mut out = ground(surface, "", "").replace("[water]", "");
    for (name, [right, ahead], clay, end, water) in holes {
        out += &format!(
            "\n[[borehole]]\nname = \"{name}\"\nat = [{right:?}, {ahead:?}]\nwater = \"{water} \
             m\"\nlayer = [{{ name = \"Clay\", to = \"{clay} m\" }}, {{ name = \"Gravel\", to = \
             \"{end} m\" }}]\n"
        );
    }
    out
}

fn says(r: &Results, what: &str) -> bool {
    r.notes.iter().any(|n| n.contains(what))
}

/// A borehole at each foot: as in a level ground with its depths. Between
/// them straight: half way, 3 and 2 m.
#[test]
fn a_foot_at_a_borehole_stands_in_its_layers() {
    let holes = [
        ("A", [-3.0, 0.0], 2.7, 9.0, 2.3),
        ("B", [3.0, 0.0], 3.3, 8.0, 1.7),
    ];
    let r = run(PAD, &drilled(LEVEL, &holes)).unwrap();
    for (foot, (_, _, clay, _, water)) in holes.into_iter().enumerate() {
        let alone = ground(
            LEVEL,
            &format!("depth = \"{water} m\""),
            &format!("to = \"{clay} m\""),
        );
        same(&r.feet[foot], &run(PAD, &alone).unwrap().feet[foot]);
        assert_eq!(r.under[foot].between, format!("at {}", ["A", "B"][foot]));
    }
    // (Against the middle, which a plugin is told.)
    let off = r.measures.iter().find(|m| m.name.contains("under a foot"));
    assert!((off.unwrap().value - 0.3).abs() < 1e-9);
    assert!(says(&r, "is assumed") && !says(&r, "do not lie between"));
    assert!(!says(&r, "a borehole ends"), "{:?}", r.notes);
}

/// One borehole beside the left foot, and one that ended early: both said.
#[test]
fn outside_and_below_the_boreholes_is_not_on_the_safe_side() {
    let r = run(PAD, &drilled(LEVEL, &[("A", [-3.0, 0.0], 2.7, 3.0, 2.3)])).unwrap();
    let find = |what: &str| r.notes.iter().find(|n| n.contains(what)).unwrap();
    let beside = find("do not lie between");
    assert!(beside.starts_with("NOT ON THE SAFE SIDE: feet right do"));
    assert!(beside.contains("6.0 m"), "{beside}");
    // Down to 2.5 m and the pad's 2 m below it.
    let ends = find("a borehole ends 3.0 m deep");
    assert!(ends.starts_with("NOT") && ends.contains("4.5 m"), "{ends}");
    assert_eq!(r.under[1].between, "6.0 m from A, carried on level");
}

/// Clay that ends before the second borehole reaches to it: never better
/// than with the clay as thick as in the first one.
#[test]
fn a_layer_that_ends_is_taken_where_it_is_weaker() {
    let both = drilled(
        LEVEL,
        &[
            ("A", [-9.0, 0.0], 3.5, 9.0, 2.0),
            ("B", [9.0, 0.0], 3.5, 9.0, 2.0),
        ],
    );
    let ends = both.replacen("{ name = \"Clay\", to = \"3.5 m\" }, ", "", 2);
    let ends = {
        // (Out of B only.)
        let at = both.find("name = \"B\"").unwrap();
        let (a, b) = both.split_at(at);
        assert_ne!(ends, both);
        a.to_owned() + &b.replace("{ name = \"Clay\", to = \"3.5 m\" }, ", "")
    };
    let (thick, ends) = (run(PAD, &both).unwrap(), run(PAD, &ends).unwrap());
    assert!(says(&ends, "Clay, the weakest") && !says(&thick, "the weakest"));
    for k in 0..2 {
        same(&ends.feet[k], &thick.feet[k]);
    }
}

/// The surface straight between boreholes of two heights: the right foot
/// stands higher above it.
#[test]
fn the_boreholes_say_how_the_surface_falls() {
    let holes = [
        ("A", [-3.0, 0.0], 3.0, 9.0, 2.0),
        ("B", [3.0, 0.0], 3.0, 9.0, 2.0),
    ];
    let mut text = drilled("", &holes);
    for (name, height) in [("A", 400.0), ("B", 399.4)] {
        let name = format!("name = \"{name}\"");
        text = text.replace(&name, &format!("{name}\nsurface = \"{height} m\""));
    }
    let r = run(PAD, &text).unwrap();
    assert!((r.under[1].higher - 0.6).abs() < 1e-9 && r.under[0].higher == 0.0);
    assert!(
        r.to_confirm
            .iter()
            .any(|c| c.contains("straight between the boreholes"))
    );
    let falls = format!("slope = \"{} deg\"\nslope_direction = \"90 deg\"", deg(0.1));
    let given = run(PAD, &ground(&falls, "depth = \"2 m\"", "to = \"3 m\"")).unwrap();
    for k in 0..2 {
        same(&r.feet[k], &given.feet[k]);
    }
}
