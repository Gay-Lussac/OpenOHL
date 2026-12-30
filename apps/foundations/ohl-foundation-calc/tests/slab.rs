// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! How a slab under all legs bends, on an invented one: 9 × 9 m, 0.9 m high.

use ohl_foundation_calc::result::{CaseResult, MethodResult, Results};
use ohl_foundation_calc::{Input, calculate, sections, slab};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::inside::Profiles;
use ohl_foundation_model::loads::{CaseLoads, Foot, FootLoad, SupportLoads};

const SLAB: &str = r#"format = "ohl-foundation"
version = 1
id = "slab"
name = "Slab (invented)"

[slab]
length = "9 m"
width = "9 m"
pad_height = "0.9 m"
chimney_width = "1 m"
depth = "2 m"
above_ground = "0.3 m"
contact = "cast_against_ground"

[concrete]
density = "2500 kg/m3"
elasticity = "32 GPa"
"#;

const GROUND: &str = r#"format = "ohl-ground"
version = 1
id = "gravel"
name = "Gravel (invented)"
origin = "assumed"
source = "invented"
slope = "0 deg"

[water]
none_down_to = "9 m"

[[layer]]
name = "Gravel"
weight = "19 kN/m3"
weight_saturated = "21 kN/m3"
friction_angle = "34 deg"
stiffness = "40 MPa"
stiffness_upper = "120 MPa"
poisson_ratio = 0.3
"#;

fn run(foundation: &str, feet: [[f64; 6]; 4]) -> Results {
    let f = FoundationType::parse(foundation).unwrap();
    let g = GroundProfile::parse(GROUND).unwrap();
    let at = [[-2.5, -2.5], [2.5, -2.5], [2.5, 2.5], [-2.5, 2.5]];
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
                .map(|[x, y, z, a, b, c]| FootLoad {
                    force: [x, y, z],
                    moment: [a, b, c],
                })
                .to_vec(),
            of_weight: vec![],
            incomplete: vec![],
            notes: vec![],
        }],
        failed: vec![],
        notes: vec![],
    };
    let input = Input {
        foundation: &f,
        ground: &g,
        loads: &loads,
        rotation_limit: None,
        software: "test",
    };
    let mut r = calculate(&input).unwrap();
    sections::add(&mut r, &input, &Profiles::default());
    r
}

fn bends(r: &Results) -> &MethodResult {
    r.frame.iter().find(|m| m.id == slab::ID).unwrap()
}

fn of(c: &CaseResult, symbol: &str) -> f64 {
    c.values.iter().find(|v| v.symbol == symbol).unwrap().value
}

const PUSH: [[f64; 6]; 4] = [[0.0, 0.0, -500e3, 0.0, 0.0, 0.0]; 4];
/// A line's pull across: two feet pulled, two pushed.
const WIND: [[f64; 6]; 4] = [
    [20e3, 5e3, 300e3, 0.0, 0.0, 0.0],
    [20e3, 5e3, -500e3, 0.0, 0.0, 0.0],
    [20e3, 5e3, -500e3, 0.0, 0.0, 0.0],
    [20e3, 5e3, 300e3, 0.0, 0.0, 0.0],
];

fn near(a: f64, b: f64) {
    assert!((a / b - 1.0).abs() < 1e-3, "{a} {b}");
}

/// Four equal pushes: the same both ways, the slab's middle bends up between
/// the legs. By hand round a leg: 500 kN, and its chimney of 34.3 kN in the
/// place of 20.9 kN of ground, in the section that ends at the two edges 1.5 m
/// from the chimney, two sides of 2.5 m with their middle 0.125 m beside the
/// chimney's: P·(1/5 + 6·0.125/2.5²) = 0.32 P per metre, 0.25 P all round.
#[test]
fn four_equal_legs_bend_it_alike_both_ways() {
    let r = run(SLAB, PUSH);
    let c = &bends(&r).cases[0];
    assert!(c.open.is_none() && c.ratio.is_none());
    near(of(c, "m+x"), of(c, "m+y"));
    near(of(c, "m−x"), of(c, "m−y"));
    assert!(of(c, "m−x") > of(c, "m+x"));
    let chimney = 1.4 * 2500.0 * 9.80665 - 1.1 * 19e3;
    near(of(c, "q"), 0.32 * (500e3 + chimney));
    // More on the ground than the stiff footing: 2000 kN, slab and ground.
    let even = 2000e3 / 81.0 + 0.9 * 2500.0 * 9.80665 + 1.1 * 19e3;
    assert!(of(c, "σ") > 1.1 * even && of(c, "σ") < 2.0 * even);
    let says = |t: &str| r.not_calculated.iter().any(|n| n.contains(t));
    assert!(says("given and compared with nothing"));
    assert!(!says("how the slab bends is not calculated"));
}

/// The same in a slab of 0.6 m, where the edges are farther from the chimney
/// than twice its height: still the section that ends there counts.
#[test]
fn edges_farther_off_count_too() {
    let r = run(&SLAB.replace("0.9 m", "0.6 m"), PUSH);
    let c = &bends(&r).cases[0];
    let chimney = 1.7 * 2500.0 * 9.80665 - 1.4 * 19e3;
    near(of(c, "q"), 0.32 * (500e3 + chimney));
}

/// Where two legs pull, a part of the slab lifts; pulled with more than it
/// weighs, or tipped over, it finds no rest and has no numbers.
#[test]
fn it_lifts_and_it_tips() {
    let r = run(SLAB, WIND);
    let c = &bends(&r).cases[0];
    let lifts = c.values.iter().find(|v| v.name.contains("lifts")).unwrap();
    assert!(lifts.value > 0.05 && lifts.value < 0.5, "{}", lifts.value);
    assert!(of(c, "m+x") > of(&bends(&run(SLAB, PUSH)).cases[0], "m+x"));
    let up = WIND.map(|f| [f[0], f[1], 1200e3, 0.0, 0.0, 0.0]);
    let r = run(SLAB, up);
    let c = &bends(&r).cases[0];
    assert!(c.open.as_ref().unwrap().contains("no rest"), "{c:?}");
    assert!(c.values.is_empty());
}

/// Without the concrete's modulus it is not calculated, and said so.
#[test]
fn it_needs_the_modulus_of_the_concrete() {
    let r = run(&SLAB.replace("elasticity = \"32 GPa\"\n", ""), PUSH);
    assert!(bends(&r).missing[0].contains("modulus of elasticity"));
    let says = |t: &str| r.not_calculated.iter().any(|n| n.contains(t));
    assert!(says("how the slab bends is not calculated"));
    assert!(!says("compared with nothing"));
}

const BARS: &str = r#"
[slab.pad_bars]
cover = "50 mm"
outside = "across"
below_along = { diameter = "20 mm", spacing = "150 mm" }
below_across = { diameter = "20 mm", spacing = "150 mm" }
above_along = { diameter = "16 mm", spacing = "150 mm" }
above_across = { diameter = "16 mm", spacing = "150 mm" }

[steel]
elasticity = "200 GPa"
"#;

/// (Bars are in files from version 2 on.)
fn with_steel() -> String {
    SLAB.replace("version = 1", "version = 2")
}

/// Its bars by hand from the moment they have to take: 61 ø20 (8.88 m in steps
/// of at most 150 mm) over 9 m below, the ones across outside, 0.84 m under
/// the slab's top; and the shear round a leg over the least depth of all, the
/// lower ones along: 0.9 − 0.05 − 0.020 − 0.010.
#[test]
fn its_bars_have_their_stresses() {
    let r = run(&(with_steel() + BARS), WIND);
    let c = &bends(&r).cases[0];
    let (area, d, n) = (61.0_f64 * 314.159e-6 / 9.0, 0.84, 200.0 / 32.0);
    let x = n * area * ((1.0 + 2.0 * d / (n * area)).sqrt() - 1.0);
    near(of(c, "σs+x"), of(c, "m+x") / (d - x / 3.0) / area);
    assert!(of(c, "σs+y") / of(c, "m+y") > of(c, "σs+x") / of(c, "m+x"));
    near(of(c, "τ"), of(c, "q") / 0.82);
    let all: Vec<_> = (r.not_calculated.iter())
        .filter(|n| n.contains("compared with nothing"))
        .collect();
    assert_eq!(all.len(), 1, "{all:?}");
    assert!(all[0].contains("the slab and its bars"));
    // Without the upper bars it says where they would be needed.
    let bare: String = (BARS.lines())
        .filter(|l| !l.starts_with("above"))
        .flat_map(|l| [l, "\n"])
        .collect();
    let r = run(&(with_steel() + &bare), WIND);
    let c = &bends(&r).cases[0];
    let says = |t: &str| c.notes.iter().any(|n| n.contains(t));
    assert!(
        says("has no bars: the upper bars across the line"),
        "{:?}",
        c.notes
    );
}

/// How its bars are held: the pull with the shear in it over the surface of
/// the straight part beyond, from beside a chimney (its face is 1.45 m from the
/// bars' ends) or nearer to the end, but no nearer than the slab is high; along
/// a lap the most a bar pulls with, wherever that is. (Laps are in files from
/// version 4 on.)
#[test]
fn its_bars_are_held() {
    let lapped = |version: &str, more: &str| {
        let slab = SLAB.replace("version = 1", version);
        let bars = BARS.replace("outside", &format!("{more}\noutside"));
        run(&(slab + &bars), WIND)
    };
    let of_id = |r: &Results, id: &str| r.frame.iter().find(|m| m.id == id).cloned();
    let r = lapped("version = 2", "");
    assert!(of_id(&r, "slab-bars-laps").is_none());
    let ends = of_id(&r, "slab-bars-ends").unwrap();
    let c = &ends.cases[0];
    let around = std::f64::consts::PI * of(c, "Ø");
    near(of(c, "τ_b"), of(c, "F") / around / of(c, "l"));
    assert!(of(c, "l") < 1.45 && of(c, "l") > 0.9 && of(c, "F") > of(c, "F_0"));
    // Its pull by the moment alone is no more than in the slab's own table.
    let steel = of(&bends(&r).cases[0], "σs+x") * 314.159e-6;
    assert!(of(c, "F_0") < 1.001 * steel && of(c, "F_0") > 0.8 * steel);

    let r = lapped("version = 4", "piece = \"6 m\"\npiece_lap = \"900 mm\"");
    let laps = of_id(&r, "slab-bars-laps").unwrap();
    let c = &laps.cases[0];
    near(
        of(c, "τ_b"),
        of(c, "F") / (std::f64::consts::PI * of(c, "Ø")) / 0.9,
    );
    // Pieces as long as the bars: no lap.
    let r = lapped("version = 4", "piece = \"12 m\"\npiece_lap = \"900 mm\"");
    assert!(of_id(&r, "slab-bars-laps").is_none());
}

/// The drawing of its moments holds at its darkest what the table says, for
/// the case that governs alone; nothing is drawn over a chimney.
#[test]
fn its_moments_over_the_plan() {
    let r = run(&(SLAB.replace("version = 1", "version = 2") + BARS), WIND);
    let m = bends(&r);
    for (k, c) in m.cases.iter().enumerate() {
        assert_eq!(c.over.is_some(), m.governing == Some(k));
    }
    let c = &m.cases[m.governing.unwrap()];
    let over = c.over.as_ref().unwrap();
    for (moments, symbol) in over.moments.iter().zip(["m+x", "m+y", "m−x", "m−y"]) {
        let most = moments.iter().flatten().fold(0.0_f64, |a, v| a.max(*v));
        near(most, of(c, symbol));
        assert!(moments.iter().any(Option::is_none));
        assert_eq!(
            moments.len(),
            (over.lines[0].len() - 1) * (over.lines[1].len() - 1)
        );
    }
    assert_eq!(over.chimneys.len(), 4);
}
