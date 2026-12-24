// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Ground that falls away beside the foundation: what it carries and holds
//! less (invented numbers).

use ohl_foundation_calc::giving::{Sideways, State, with_law};
use ohl_foundation_calc::report::document;
use ohl_foundation_calc::result::{MethodResult, Side};
use ohl_foundation_calc::{Input, Results, calculate, calculate_with};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::loads::{CaseLoads, Foot, FootLoad, SupportLoads};

const POLE: &str = r#"
    id = "pole"
    [embedded]
    depth = "2.5 m"
    diameter = "0.5 m"
    bending_stiffness = [["0 m", "100 MN m2"], ["2.5 m", "100 MN m2"]]
"#;

const BLOCK: &str = r#"
    id = "block"
    [block]
    length = "2 m"
    width = "1.5 m"
    depth = "2.5 m"
    above_ground = "0.5 m"
    contact = "cast_against_ground"
    [concrete]
    density = "2400 kg/m3"
"#;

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

const PILES: &str = r#"
    [[footing.pile]]
    at = [["0.7 m", "0.7 m"], ["-0.7 m", "0.7 m"], ["-0.7 m", "-0.7 m"], ["0.7 m", "-0.7 m"]]
    length = "8 m"
    bond_length = "6 m"
    diameter = "150 mm"
    bar_area = "800 mm2"
    bar_yield = "500 MPa"
    elasticity = "200 GPa"
"#;

const SAND: &str = "friction_angle = \"36 deg\"";
const CLAY: &str = "undrained_strength = \"60 kPa\"";

/// One dry layer with the strength given; `surface`: its slope.
fn ground(surface: &str, strength: &str) -> String {
    format!(
        r#"
        id = "G"
        origin = "test"
        dug_away_to = "0 m"
        {surface}
        [water]
        none_down_to = "30 m"
        [[layer]]
        name = "Ground"
        weight = "20 kN/m3"
        {strength}
        stiffness = "30 MPa"
        poisson_ratio = 0.3
        subgrade_at_2m = "50 MN/m3"
        bond_strength = "100 kPa"
        "#
    )
}

/// The surface falling by this tangent to the right.
fn falls(tan: f64) -> String {
    let degrees = tan.atan().to_degrees();
    format!("slope = \"{degrees} deg\"\nslope_direction = \"90 deg\"")
}

/// One case per force on the foot, N.
fn run(foundation: &str, ground: &str, forces: &[[f64; 3]]) -> Results {
    run_with(
        &FoundationType::parse(foundation).unwrap(),
        ground,
        forces,
        4.0,
    )
}

/// One case per force, the horizontal one `arm` m above the foot.
fn loads(forces: &[[f64; 3]], arm: f64) -> SupportLoads {
    SupportLoads {
        format: "ohl-support-loads".into(),
        version: 1,
        software: "test".into(),
        structure: "T1".into(),
        feet: vec![Foot {
            id: "base".into(),
            position: [0.0; 3],
            diameter: None,
            bending_stiffness: None,
        }],
        cases: (forces.iter().enumerate())
            .map(|(k, f)| CaseLoads {
                stands: None,
                case: format!("case {k}"),
                solve: String::new(),
                clause: String::new(),
                own_factor: None,
                feet: vec![FootLoad {
                    force: *f,
                    moment: [0.0, arm * f[0], 0.0],
                }],
                of_weight: Vec::new(),
                incomplete: Vec::new(),
                notes: Vec::new(),
            })
            .collect(),
        failed: Vec::new(),
        notes: Vec::new(),
    }
}

/// The horizontal force `arm` m above the foot.
fn run_with(foundation: &FoundationType, ground: &str, forces: &[[f64; 3]], arm: f64) -> Results {
    let ground = GroundProfile::parse(ground).unwrap();
    let loads = loads(forces, arm);
    let input = Input {
        foundation,
        ground: &ground,
        loads: &loads,
        rotation_limit: None,
        software: "test",
    };
    let r = calculate(&input).unwrap();
    assert!(!document(&input, &r, "2026-12-23").html().contains("NaN"));
    r
}

/// The same without the push of the ground uphill.
fn without_push(foundation: &str, ground: &str, forces: &[[f64; 3]]) -> Results {
    let foundation = FoundationType::parse(foundation).unwrap();
    let ground = GroundProfile::parse(ground).unwrap();
    let input = Input {
        foundation: &foundation,
        ground: &ground,
        loads: &loads(forces, 4.0),
        rotation_limit: None,
        software: "test",
    };
    calculate_with(&input, &vec![0.0; forces.len()]).unwrap()
}

fn method<'r>(r: &'r Results, id: &str) -> &'r MethodResult {
    (r.feet[0].methods.iter())
        .find(|m| m.id == id)
        .unwrap_or_else(|| panic!("{id}"))
}

fn ratio(r: &Results, id: &str) -> f64 {
    let m = method(r, id);
    m.cases[0]
        .ratio
        .unwrap_or_else(|| panic!("{id}: {:?} {:?}", m.missing, m.cases[0]))
}

fn near(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs(), "{a} is not {b}");
}

const PUSH: [f64; 3] = [6e3, 0.0, -20e3];

/// On the slope the tests were made on sand gives 0.3 and clay 0.5 of what
/// it gives on level ground, in every method of failure.
#[test]
fn a_pole_on_the_slope_that_was_measured() {
    for (strength, methods, left) in [
        (SAND, ["broms-sand", "equilibrium"], 0.3),
        (CLAY, ["broms-clay", "hays-clay"], 0.5),
    ] {
        let level = run(POLE, &ground("slope = \"0 deg\"", strength), &[PUSH]);
        // (Nothing uphill pushed those piles.)
        let slope = without_push(POLE, &ground(&falls(0.5), strength), &[PUSH]);
        for id in methods {
            near(ratio(&slope, id), ratio(&level, id) / left, 1e-6);
            let said = &method(&slope, id).assumptions;
            assert!(
                (said.iter()).any(|a| a.text.contains("on the slope of 26.6°")),
                "{id}"
            );
        }
        let lean = |r: &Results| method(r, "springs").cases[0].tilt().unwrap();
        // Springs as much softer.
        near(lean(&slope), lean(&level) / left, 1e-6);
    }
}

/// 2 × 2 m, 2.5 m deep, γ 20 kN/m³, φ 30°, falling 1 in 10, pressed in its
/// middle: at the edge downhill, 1.414 m out, 2.3586 m deep. N_q 18.401,
/// times 0.95⁵ = 0.77378; N_γ the lower of 22.402 · 0.81 and Hansen's
/// 15.070 · 0.77378 = 11.661:
/// 4 m² · (0.5 · 2 · 20 · 11.661 · 0.6 + 47.172 cos 5.711° · 18.401 · 1.5774
/// · 0.77378) = 4776 kN.
#[test]
fn a_pad_on_a_slope_by_hand() {
    let strength = "friction_angle = \"30 deg\"";
    let foundation = FoundationType::parse(PAD).unwrap();
    let ground = GroundProfile::parse(&ground(&falls(0.1), strength)).unwrap();
    // (Without the push of the ground uphill, which tips it.)
    let input = Input {
        foundation: &foundation,
        ground: &ground,
        loads: &loads(&[[0.0, 0.0, -100e3]], 0.0),
        rotation_limit: None,
        software: "test",
    };
    let r = calculate_with(&input, &[0.0]).unwrap();
    let case = &method(&r, "footing-bearing").cases[0];
    let of = |symbol: &str| case.values.iter().find(|v| v.symbol == symbol);
    near(of("N_ult").unwrap().value, 4776.4e3, 2e-4);
}

/// Pulled up on a slope of 1 in 10. The weights: concrete 2 × 2 × 0.5 and
/// 0.36 × 2.3 m³ at 23.54 kN/m³, ground (4 − 0.36) × 2 m³ at 20 kN/m³. The
/// sides, φ 30°, θ 5.711°, as deep as at the lowest corner, 2.5 − 0.1414 m:
/// K sin φ = 0.86603 · 0.5 / (1 + √(0.86603 · sin 35.711° / (0.86603 ·
/// 0.99504)))² = 0.13886, and 8 m · 0.5 · 20 · 2.35858² · 0.13886 = 61.80 kN.
#[test]
fn a_pull_on_a_slope_by_hand() {
    let pull = [[0.0, 0.0, 100e3]];
    let weights = (2.0 + 0.828) * 2.4 * 9.80665 + 3.64 * 2.0 * 20.0;
    let strength = "friction_angle = \"30 deg\"";
    let slope = run(PAD, &ground(&falls(0.1), strength), &pull);
    near(ratio(&slope, "uplift"), 100.0 / (weights + 61.80), 1e-4);
    let level = run(PAD, &ground("slope = \"0 deg\"", strength), &pull);
    // Beside it: the weights alone, and what a slope counting at all takes:
    // 8 m · 0.5 · 20 · 2.5² · (0.28868 on level ground, 0.14859 then).
    let of = |name: &str| {
        let m = method(&slope, "uplift");
        let v = m.inputs.iter().find(|v| v.name.contains(name));
        v.unwrap().value / 1e3
    };
    near(of("weights alone"), weights, 1e-9);
    near(of("were the ground level"), 144.34, 1e-4);
    near(of("as soon as it slopes"), 74.29, 1e-3);
    near(
        ratio(&level, "uplift"),
        100.0 / (weights + of("were the ground level")),
        1e-9,
    );
    // As steep as its friction angle: the weights alone. A cohesion takes
    // off, as such ground holds itself up.
    let steep = run(PAD, &ground(&falls(0.5774), strength), &pull);
    near(ratio(&steep, "uplift"), 100.0 / weights, 1e-9);
    let stands = format!("{strength}\ncohesion = \"3 kPa\"");
    let stands = run(PAD, &ground(&falls(0.1), &stands), &pull);
    assert!(ratio(&stands, "uplift") > ratio(&slope, "uplift"));
    assert!(ratio(&stands, "uplift") < ratio(&steep, "uplift"));
}

/// A slope hardly there takes what counting it takes, and no more.
#[test]
fn hardly_a_slope() {
    let pull = [[0.0, 0.0, 100e3]];
    let of = |tan| ratio(&run(PAD, &ground(&falls(tan), SAND), &pull), "uplift");
    near(of(1e-3), of(1e-7), 2e-3);
}

/// Level ground wide enough round it: as on level ground, however steep it
/// is there; and the slope as a whole is said all the same.
#[test]
fn far_from_the_edge_it_is_level() {
    let far = format!("{}\nlevel_beside = \"60 m\"", falls(1.2));
    let far = format!("{far}\nlevel_uphill = \"60 m\"");
    let cases = [PUSH, [5e3, 0.0, -200e3], [2e3, 0.0, 30e3]];
    for foundation in [POLE, BLOCK, PAD] {
        for strength in [SAND, CLAY] {
            let level = run(foundation, &ground("slope = \"0 deg\"", strength), &cases);
            let slope = run(foundation, &ground(&far, strength), &cases);
            for (a, b) in level.feet[0].methods.iter().zip(&slope.feet[0].methods) {
                assert_eq!(a.missing, b.missing);
                assert_eq!(a.cases.len(), b.cases.len());
                for (a, b) in a.cases.iter().zip(&b.cases) {
                    assert_eq!(a.ratio, b.ratio);
                }
            }
            let said = |r: &Results| {
                (r.not_calculated.iter()).any(|n| n.contains("slope as a whole is not calculated"))
            };
            assert!(said(&slope) && !said(&level));
            assert!(slope.from_uphill.is_empty());
        }
    }
}

/// At the edge of level ground more holds than on the slope, less than far
/// from it.
#[test]
fn level_ground_in_front_counts_as_far_as_measured() {
    let of = |more: &str| {
        let surface = format!("{}\n{more}", falls(0.5));
        ratio(&run(POLE, &ground(&surface, SAND), &[PUSH]), "broms-sand")
    };
    let (on, edge, far) = (
        of(""),
        of("level_beside = \"0 m\""),
        of("level_beside = \"10 m\""),
    );
    assert!(on > edge && edge > far);
    assert_eq!(edge, of("level_beside = \"9.9 m\""));
}

/// The higher ground pushes the pad and the ground on it, 2 × 2 m and 2.5 m
/// deep, φ 30°, 1 in 10: K = 0.5 · (1 + 0.099504) = 0.549752, times 0.1 ·
/// 4 m² · 2.5 m · 20 kN/m³ = 10.9950 kN at half the depth. It is beside the
/// structure's 5 kN in the demand on the pad, and tips it about its underside
/// by 13.744 kN·m more.
#[test]
fn the_push_from_uphill_by_hand() {
    let strength = "friction_angle = \"30 deg\"";
    let on = [[5e3, 0.0, -200e3], [-5e3, 0.0, -200e3], [0.0, 5e3, -200e3]];
    let of = |surface: &str| run(PAD, &ground(surface, strength), &on);
    let slope = of(&falls(0.1));
    let p = &slope.from_uphill[0];
    near(p.force, 10_995.0, 1e-5);
    near(p.above, 1.25, 1e-9);
    let way = p.way.unwrap();
    assert!((way[0] - 1.0).abs() < 1e-9 && way[1].abs() < 1e-9);
    let demand = |r: &Results, k: usize| method(r, "footing-sliding").cases[k].demand;
    near(demand(&slope, 0).horizontal, 15_995.0, 1e-5);
    near(demand(&slope, 2).horizontal, 5e3_f64.hypot(10_995.0), 1e-5);
    // Pushed uphill by the structure: what is worse counts, here the ground's
    // larger push less the structure's, or the structure's alone.
    let up = demand(&slope, 1).horizontal;
    assert!((up - 5_995.0).abs() < 0.1 || (up - 5e3).abs() < 0.1, "{up}");
    // (The demand's moment is that at the surface.)
    let tips = |r: &Results| {
        let d = method(r, "footing-tipping").cases[0].demand;
        d.moment + 2.5 * d.horizontal
    };
    let level = of("slope = \"0 deg\"");
    near(tips(&slope) - tips(&level), 13_744.0, 1e-3);
    // Named beside the load, and none on level ground.
    let named = |r: &Results| {
        (r.feet[0].methods.iter().flat_map(|m| &m.cases))
            .filter(|c| c.value("H_g").is_some())
            .count()
    };
    assert!(named(&slope) > 0 && named(&level) == 0);
    assert!(level.from_uphill.is_empty() && level.measures.iter().all(|m| m.symbol != "H_g"));
    // The way not given: as each case pushes, and said.
    let open = of("slope = \"5.710593 deg\"");
    assert!(open.from_uphill[0].way.is_none());
    near(demand(&open, 1).horizontal, 15_995.0, 1e-5);
    let said = |r: &Results| {
        (r.not_calculated.iter()).any(|n| n.contains("the way the ground falls to is not given"))
    };
    assert!(said(&open) && !said(&slope));
}

/// Groundwater along with the surface, 1 m down: over it dry ground, under it
/// 11 kN/m³ and the water's whole weight without the K.
#[test]
fn the_push_from_uphill_with_water() {
    let wet = ground(&falls(0.1), "friction_angle = \"30 deg\"")
        .replace("none_down_to = \"30 m\"", "depth = \"1 m\"")
        .replace(
            "weight = \"20 kN/m3\"",
            "weight = \"20 kN/m3\"\nweight_saturated = \"20.80665 kN/m3\"",
        );
    let r = run(PAD, &wet, &[PUSH]);
    let hand = 0.1 * 4.0 * (0.549_752 * (20.0 + 11.0 * 1.5) + 9.80665 * 1.5);
    near(r.from_uphill[0].force, hand * 1e3, 1e-4);
}

/// A terrace: level as far as you like downhill, and the ground rises right
/// behind. The push is all there; level on both sides it gets less, by hand
/// 2/π · atan(2.5 / 10) = 0.1560 of it at 10 m, and is left out far away.
#[test]
fn level_ground_downhill_takes_nothing_off_the_push() {
    let strength = "friction_angle = \"30 deg\"";
    let of = |foundation: &str, more: &str| {
        let surface = format!("{}\n{more}", falls(0.1));
        run(foundation, &ground(&surface, strength), &[PUSH])
    };
    let said = |r: &Results, what: &str| r.notes.iter().any(|n| n.contains(what));
    let (beside, uphill) = ("level_beside = \"10 m\"", "level_uphill = \"10 m\"");
    let all = of(PAD, "").from_uphill;
    near(all[0].force, 10_995.0, 1e-5);
    for one in [beside, uphill] {
        let r = of(PAD, one);
        assert_eq!(r.from_uphill, all);
        assert!(said(&r, "takes nothing off that push"));
    }
    let both = of(PAD, &format!("{beside}\n{uphill}"));
    near(both.from_uphill[0].force, 0.155_958 * 10_995.0, 1e-4);
    // The nearer side counts for both.
    let near_one = of(PAD, &format!("{beside}\nlevel_uphill = \"0 m\""));
    near(near_one.from_uphill[0].force, 10_995.0, 1e-5);
    let far = of(PAD, "level_beside = \"40 m\"\nlevel_uphill = \"40 m\"");
    assert!(far.from_uphill.is_empty() && said(&far, "4 % of it is left"));
}

/// The pole, 0.5 m wide and 2.5 m deep: 0.549752 · 0.1 · 0.19635 m² · 50 kPa
/// = 0.5397 kN on the slope, at the surface. On a terrace both sides are as
/// deep, and the difference of the pressures, 0.5 · 0.099504 · 0.5 m · ½ ·
/// 20 · 2.5², 1.5547 kN, is the larger. It counts in every method.
#[test]
fn a_pole_is_pushed_too() {
    let strength = "friction_angle = \"30 deg\"";
    let of = |more: &str| {
        let surface = format!("{}\n{more}", falls(0.1));
        run(POLE, &ground(&surface, strength), &[PUSH])
    };
    let (slope, terrace) = (of(""), of("level_beside = \"10 m\""));
    let p = &slope.from_uphill[0];
    near(p.force, 539.7, 1e-4);
    near(p.above, 2.5, 1e-9);
    near(terrace.from_uphill[0].force, 1554.7, 1e-4);
    let plain = without_push(POLE, &ground(&falls(0.1), strength), &[PUSH]);
    for id in ["broms-sand", "equilibrium"] {
        assert!(ratio(&slope, id) > ratio(&plain, id), "{id}");
        let d = method(&slope, id).cases[0].demand;
        near(d.horizontal, 6539.7, 1e-4);
        near(d.moment, 24e3, 1e-9);
    }
    // The way not given: for one round pole the worst, and no mark.
    let degrees = 0.1_f64.atan().to_degrees();
    let open = run(
        POLE,
        &ground(&format!("slope = \"{degrees} deg\""), strength),
        &[PUSH],
    );
    assert!(
        open.notes
            .iter()
            .any(|n| n.contains("the worst for a round one"))
    );
    let marked = |n: &String| n.contains("the way the ground falls to is not given, and its");
    assert!(!open.not_calculated.iter().any(marked));
    near(
        ratio(&open, "broms-sand"),
        ratio(&slope, "broms-sand"),
        1e-9,
    );
}

/// Loads times a factor, the ground's push with its own.
#[test]
fn the_push_takes_a_factor_of_its_own() {
    let foundation = FoundationType::parse(PAD).unwrap();
    let ground = GroundProfile::parse(&ground(&falls(0.1), SAND)).unwrap();
    let loads = loads(&[[5e3, 0.0, -200e3]], 4.0);
    let input = Input {
        foundation: &foundation,
        ground: &ground,
        loads: &loads,
        rotation_limit: None,
        software: "test",
    };
    let of = |times: &[f64]| {
        let r = calculate_with(&input, times).unwrap();
        method(&r, "footing-sliding").cases[0].demand.horizontal - 5e3
    };
    near(of(&[1.5]), 1.5 * of(&[]), 1e-9);
}

/// A structure on footings that give: they move by the ground's push too, as
/// far as in the results, and it takes its part of what the base holds.
#[test]
fn a_law_with_the_push() {
    let on = FootLoad {
        force: [5e3, 0.0, -300e3],
        moment: [0.0; 3],
    };
    let foundation = FoundationType::parse(PAD).unwrap();
    let feet = loads(&[], 0.0).feet;
    let strength = "friction_angle = \"30 deg\"";
    let of = |surface: &str, on: FootLoad| {
        // (The ground beside, softer on the slope, left out.)
        let ground = ground(surface, strength).replace("dug_away_to = \"0 m\"", "");
        let ground = GroundProfile::parse(&ground).unwrap();
        with_law(&foundation, &ground, &feet, |law| {
            let holds = law.holds(&[true], &[on], Sideways::Slides).unwrap()[0];
            (law.moves(&State::of(&[true]), &[on], None).unwrap(), holds)
        })
        .unwrap()
    };
    // As the structure's 5 kN and the ground's 10.995 kN, 1.25 m above the
    // underside, 1.55 m below the foot, on level ground.
    let push = 10_995.0;
    let both = FootLoad {
        force: [5e3 + push, 0.0, -300e3],
        moment: [0.0, -1.55 * push, 0.0],
    };
    let (slope, level) = (of(&falls(0.1), on), of("slope = \"0 deg\"", both));
    assert!(slope.0.beyond.is_none() && level.0.beyond.is_none());
    for (a, b) in slope.0.feet[0].iter().zip(level.0.feet[0]) {
        assert!((a - b).abs() <= 1e-4 * b.abs() + 1e-12, "{a} is not {b}");
    }
    // What is left for the structure downhill; uphill the base's own.
    let [up, down] = slope.1[0];
    near(-up - down, push, 1e-4);
}

/// Steeper than the sources reach: no result and why, not a number.
#[test]
fn where_no_source_reaches_there_is_no_result() {
    let steep = falls(0.7);
    let r = run(POLE, &ground(&steep, SAND), &[PUSH]);
    for id in ["broms-sand", "equilibrium", "springs", "bending-pole"] {
        let m = method(&r, id);
        assert!(
            m.cases.is_empty() && m.missing.iter().any(|w| w.contains("tests in sand end")),
            "{id}: {:?}",
            m.missing
        );
    }
    let r = run(BLOCK, &ground(&falls(0.6), CLAY), &[PUSH]);
    for id in ["broms-clay", "hays-clay", "springs", "sulzberger"] {
        assert!(!method(&r, id).missing.is_empty(), "{id}");
    }
    let r = run(PAD, &ground(&falls(0.8), SAND), &[[0.0, 0.0, -100e3]]);
    let missing = &method(&r, "footing-bearing").missing;
    assert!(missing[0].contains("not below its friction angle"));
}

/// A steeper slope never lets a method hold more, and what it takes is said
/// with the side it is on.
#[test]
fn steeper_is_never_better() {
    let cases = [
        PUSH,
        [5e3, 3e3, -200e3],
        [2e3, 0.0, 30e3],
        [0.0, 0.0, -300e3],
    ];
    let both = format!("{SAND}\n{CLAY}");
    let piled = PAD.replace("[concrete]", &format!("{PILES}\n[concrete]"));
    for foundation in [POLE, BLOCK, PAD, &piled] {
        for strength in [SAND, CLAY, both.as_str()] {
            let mut before: Option<Results> = None;
            for tan in [0.0, 0.02, 0.1, 0.25, 0.4, 0.5, 0.6] {
                let surface = if tan == 0.0 {
                    "slope = \"0 deg\"".to_owned()
                } else {
                    falls(tan)
                };
                let r = run(foundation, &ground(&surface, strength), &cases);
                if let Some(b) = &before {
                    for (a, m) in b.feet[0].methods.iter().zip(&r.feet[0].methods) {
                        if m.id == "ivey" {
                            assert!((m.assumptions.iter()).any(
                                |a| a.side == Side::NotSafe && a.text.contains("level ground")
                            ));
                            continue;
                        }
                        for (k, (a, c)) in a.cases.iter().zip(&m.cases).enumerate() {
                            if let (Some(a), Some(c)) = (a.ratio, c.ratio) {
                                assert!(
                                    c >= a * (1.0 - 1e-6),
                                    "{} {tan}, {strength}, case {k}: {c} after {a}; {foundation}",
                                    m.id
                                );
                            }
                        }
                    }
                }
                before = Some(r);
            }
        }
    }
}

/// Oregon State University for Caltrans (2012), series II: steel piles
/// 0.324 m wide (EI 84 450 kip·ft²) driven 8.2 m into dense sand (φ 43°,
/// 127 lb/ft³, 225 lb/in³ of growth), pushed 0.914 m above the ground until
/// the head has gone 25.4 mm: 29.5 kip on level ground, 21.8 at the edge of a
/// slope of 1 in 2 and 16.5 on it. The pole that bends holds less than
/// measured in all three, and the slope takes more of it than it took there.
#[test]
fn the_piles_pushed_down_a_slope() {
    const ARM: f64 = 0.914;
    const STIFF: f64 = 34.9e6;
    let pile = r#"
        id = "pile"
        [embedded]
        depth = "8.2 m"
        diameter = "0.324 m"
        bending_stiffness = [["0 m", "34.9 MN m2"], ["8.2 m", "34.9 MN m2"]]
    "#;
    let ground = |surface: &str| {
        format!(
            r#"
            id = "embankment"
            origin = "test"
            {surface}
            [water]
            none_down_to = "30 m"
            [[layer]]
            name = "Sand"
            weight = "19.95 kN/m3"
            friction_angle = "43 deg"
            subgrade_at_2m = "377 MN/m3"
            "#
        )
    };
    let foundation = FoundationType::parse(pile).unwrap();
    let head = |surface: &str, kip: f64| {
        let force = kip * 4448.2;
        let text = ground(surface);
        let r = run_with(&foundation, &text, &[[force, 0.0, 0.0]], ARM);
        let case = &method(&r, "bending-pole").cases[0];
        let of = |symbol: &str| {
            let v = case.values.iter().find(|v| v.symbol == symbol);
            v.unwrap_or_else(|| panic!("{symbol} {kip}")).value
        };
        of("u_0") + ARM * of("tan α") + force * ARM.powi(3) / (3.0 * STIFF)
    };
    // The load at 25.4 mm, halving the interval.
    let load = |surface: &str| {
        let (mut a, mut b) = (0.5, 30.0);
        for _ in 0..30 {
            let mid = 0.5 * (a + b);
            if head(surface, mid) < 0.0254 {
                a = mid
            } else {
                b = mid
            }
        }
        a
    };
    let level = load("slope = \"0 deg\"");
    let edge = load(&format!("{}\nlevel_beside = \"0 m\"", falls(0.5)));
    let on = load(&falls(0.5));
    assert!(level < 29.5 && edge < 21.8 && on < 16.5);
    assert!(edge / level < 21.8 / 29.5 && on / level < 16.5 / 29.5);
}
