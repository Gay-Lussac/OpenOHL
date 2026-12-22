// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Separate footings under a structure's feet, against calculations by hand
//! (invented numbers).

use ohl_foundation_calc::report::document;
use ohl_foundation_calc::result::{CaseResult, MethodResult};
use ohl_foundation_calc::{Input, Results, calculate};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::loads::{CaseLoads, Foot, FootLoad, SupportLoads};

const PAD: &str = r#"
    id = "pad"
    [footing]
    length = "3 m"
    width = "3 m"
    pad_height = "0.5 m"
    chimney_width = "0.8 m"
    depth = "2.5 m"
    above_ground = "0.3 m"
    contact = "cast_against_ground"
    [concrete]
    density = "2400 kg/m3"
"#;

const FILL: &str = "[footing.fill]\norigin = \"assumed\"\nweight = \"17 kN/m3\"\n\
                    friction_angle = \"28 deg\"\n[concrete]";

const SAND: &str = r#"
    id = "sand"
    origin = "test"
    slope = "0 deg"
    [site_check]
    by = "A geologist (invented)"
    date = "2026-12-22"
    [water]
    none_down_to = "8 m"
    [[layer]]
    name = "Sand"
    weight = "20 kN/m3"
    friction_angle = "30 deg"
"#;

/// The feet at ± 3 m; per foot of each case the force on it, N.
fn run(pad: &str, ground: &str, cases: &[[[f64; 3]; 4]]) -> Results {
    let at = [[-3.0, -3.0], [3.0, -3.0], [3.0, 3.0], [-3.0, 3.0]];
    let loads = SupportLoads {
        format: "ohl-support-loads".into(),
        version: 1,
        software: "test".into(),
        structure: "T1".into(),
        feet: (at.iter().enumerate())
            .map(|(k, [x, y])| Foot {
                id: format!("F{k}"),
                position: [*x, *y, 0.3],
                diameter: None,
                bending_stiffness: None,
            })
            .collect(),
        cases: (cases.iter().enumerate())
            .map(|(k, feet)| CaseLoads {
                case: format!("case {k}"),
                solve: String::new(),
                clause: String::new(),
                feet: feet
                    .iter()
                    .map(|force| FootLoad {
                        force: *force,
                        moment: [0.0; 3],
                    })
                    .collect(),
                incomplete: Vec::new(),
                notes: Vec::new(),
            })
            .collect(),
        failed: Vec::new(),
        notes: Vec::new(),
    };
    let (foundation, ground) = (
        FoundationType::parse(pad).unwrap(),
        GroundProfile::parse(ground).unwrap(),
    );
    let input = Input {
        foundation: &foundation,
        ground: &ground,
        loads: &loads,
        rotation_limit: None,
        software: "test",
    };
    let r = calculate(&input).unwrap();
    let html = document(&input, &r, "2026-12-22").html();
    assert!(html.contains("foot F0") && !html.contains("NaN") && !html.contains(" inf "));
    for verdict in ["passed", "failed", "fulfilled", "adequate", "OK"] {
        assert!(!html.contains(verdict), "{verdict}");
    }
    r
}

/// Pushed along the line with 40 kN a foot: the two feet behind pulled up
/// with 300 kN, the two ahead pressed with 500 kN.
const TIPS: [[f64; 3]; 4] = [
    [0.0, 40e3, 300e3],
    [0.0, 40e3, 300e3],
    [0.0, 40e3, -500e3],
    [0.0, 40e3, -500e3],
];

fn method<'a>(r: &'a Results, foot: usize, id: &str) -> &'a MethodResult {
    r.feet[foot].methods.iter().find(|m| m.id == id).unwrap()
}

fn of<'a>(r: &'a Results, foot: usize, id: &str) -> &'a CaseResult {
    &method(r, foot, id).cases[0]
}

fn near(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs(), "{a} is not {b}");
}

// 5.972 m³ of concrete; 8.36 m² × 2 m of ground on the pad; 12 m × 0.5 ×
// tan 30° × 20 kN/m³ × 2.5²/2 of friction.
const CONCRETE: f64 = 140_556.753;
const ON_PAD: f64 = 334_400.0;
const FRICTION: f64 = 216_506.351;

#[test]
fn a_pull_and_the_structure_as_a_whole_by_hand() {
    let r = run(PAD, SAND, &[TIPS]);
    let holds = CONCRETE + ON_PAD + FRICTION;
    let c = of(&r, 0, "uplift");
    near(c.value("Q_u").unwrap(), holds, 1e-8);
    near(c.ratio.unwrap(), 300e3 / holds, 1e-8);
    assert_eq!(of(&r, 2, "uplift").ratio, Some(0.0));
    // With the active pressure: 1/3 in place of 1/2.
    let less = (method(&r, 0, "uplift").inputs.iter())
        .find(|v| v.name.contains("active"))
        .unwrap();
    near(less.value, CONCRETE + ON_PAD + FRICTION * 2.0 / 3.0, 1e-8);
    // About the line through the feet ahead, 6 m from the others, 2.8 m
    // below the forces.
    let whole = &r.whole.as_ref().unwrap().cases[0];
    near(
        whole.value("M_o").unwrap(),
        2.0 * 300e3 * 6.0 + 4.0 * 40e3 * 2.8,
        1e-9,
    );
    near(whole.value("M_r").unwrap(), 2.0 * holds * 6.0, 1e-8);
    near(whole.value("T").unwrap(), 300e3, 1e-12);
    // Turned a quarter: the same about another line.
    let quarter = TIPS.map(|[x, y, z]| [y, x, z]);
    let turned = [quarter[0], quarter[2], quarter[3], quarter[1]];
    let turned = run(PAD, SAND, &[turned]);
    near(
        turned.whole.unwrap().cases[0].ratio.unwrap(),
        whole.ratio.unwrap(),
        1e-12,
    );
}

#[test]
fn bearing_sliding_and_tipping_by_hand() {
    let r = run(PAD, SAND, &[TIPS]);
    let down = 500e3 + CONCRETE + ON_PAD;
    let c = of(&r, 2, "footing-bearing");
    near(c.value("N").unwrap(), down, 1e-9);
    // 40 kN × 2.8 m over it, along the line only.
    near(c.value("e_y/l").unwrap(), 112e3 / down / 3.0, 1e-9);
    assert_eq!(c.value("e_x/b"), Some(0.0));
    // The factors by another program.
    near(c.value("N_ult").unwrap(), 13_926_451.0, 1e-6);
    near(c.ratio.unwrap(), 0.070_007_55, 1e-6);
    let s = of(&r, 2, "footing-sliding");
    near(
        s.ratio.unwrap(),
        40e3 / (down * 30f64.to_radians().tan()),
        1e-9,
    );
    // Tipping: with that many times the horizontal force the ground just
    // carries the push down.
    let more = 1.0 / of(&r, 2, "footing-tipping").ratio.unwrap();
    assert!(more > 5.0, "{more}");
    let at_limit = TIPS.map(|[x, y, z]| [x, more * y, z]);
    let at_limit = run(PAD, SAND, &[at_limit]);
    near(
        of(&at_limit, 2, "footing-bearing").ratio.unwrap(),
        1.0,
        1e-6,
    );
    // Off both ways, with the signs turned: the same.
    let mut both = TIPS;
    both[2] = [28e3, -28e3, -500e3];
    let mirrored = run(PAD, SAND, &[both]);
    let c = of(&mirrored, 2, "footing-bearing");
    near(c.value("e_x/b").unwrap(), c.value("e_y/l").unwrap(), 1e-12);
}

#[test]
fn a_footing_pulled_off_its_base_has_nothing_to_slide_on() {
    let mut pulled = TIPS;
    pulled[0][2] = 600e3;
    let r = run(PAD, SAND, &[pulled]);
    for id in ["footing-sliding", "footing-tipping"] {
        let c = of(&r, 0, id);
        assert!(c.no_resistance && c.ratio.is_none(), "{id}");
        assert!(c.notes.iter().any(|n| n.contains("the ground beside it")));
    }
    assert_eq!(of(&r, 0, "footing-bearing").ratio, Some(0.0));
    // The pull itself is held, by the friction too.
    assert!(of(&r, 0, "uplift").ratio.unwrap() < 1.0);
    assert!(r.feet[0].governing.is_some());
}

#[test]
fn a_fill_with_its_own_values_and_water_hold_less() {
    let holds = |pad: &str, ground: &str| {
        let r = run(pad, ground, &[TIPS]);
        let said = r.not_calculated.join(" ").contains("[footing.fill]");
        (of(&r, 0, "uplift").value("Q_u").unwrap(), said, r)
    };
    let filled = PAD.replace("[concrete]", FILL);
    let (whole, said, _) = holds(PAD, SAND);
    assert!(said);
    let (less, said, r) = holds(&filled, SAND);
    assert!(!said);
    // 17 kN/m³ on the pad and beside it, 28°.
    let phi = 28f64.to_radians();
    let friction = 12.0 * (1.0 - phi.sin()) * phi.tan() * 17e3 * 3.125;
    near(less, CONCRETE + 8.36 * 34e3 + friction, 1e-8);
    assert!(less < whole);
    assert!(
        r.to_confirm
            .iter()
            .any(|t| t.contains("fill of foundation"))
    );
    // A fill stronger than the ground: the ground beside it counts.
    let strong = filled.replace("28 deg", "38 deg").replace("17 kN", "20 kN");
    near(holds(&strong, SAND).0, whole, 1e-12);
    // Water not known: at the surface, and said.
    let wet = SAND.replace("[water]\n    none_down_to = \"8 m\"", "");
    let (wet, _, r) = holds(PAD, &wet);
    let buoyant = 20e3 - 1000.0 * 9.80665;
    let expected = CONCRETE - (5.972 - 0.64 * 0.3) * 9806.65 + (ON_PAD + FRICTION) * buoyant / 20e3;
    near(wet, expected, 1e-7);
    assert!(r.notes.iter().any(|n| n.contains("groundwater not known")));
}

#[test]
fn clay_takes_the_lower_of_both_strengths_and_no_friction_unsaid() {
    let clay = SAND.replace(
        "friction_angle = \"30 deg\"",
        "undrained_strength = \"60 kPa\"",
    );
    let r = run(PAD, &clay, &[TIPS]);
    let c = of(&r, 0, "uplift");
    near(c.value("Q_u").unwrap(), CONCRETE + ON_PAD, 1e-8);
    assert!(c.notes.iter().any(|n| n.contains("no friction counted")));
    // Sliding: the strength over the effective area, 60 kPa × 3 × B'.
    let s = of(&r, 2, "footing-sliding");
    let down = 500e3 + CONCRETE + ON_PAD;
    let area = 3.0 * (3.0 - 2.0 * 112e3 / down);
    near(s.value("T_max").unwrap(), 60e3 * area, 1e-9);
    // Both strengths: never above either.
    let both = SAND.replace(
        "friction_angle = \"30 deg\"",
        "friction_angle = \"30 deg\"\n    undrained_strength = \"60 kPa\"",
    );
    let sand = run(PAD, SAND, &[TIPS]);
    let both = run(PAD, &both, &[TIPS]);
    let carries = |r: &Results| of(r, 2, "footing-bearing").value("N_ult").unwrap();
    near(carries(&both), carries(&sand).min(carries(&r)), 1e-12);
    // Neither: named.
    let none = SAND.replace("friction_angle = \"30 deg\"", "");
    let r = run(PAD, &none, &[TIPS]);
    let m = method(&r, 0, "footing-bearing");
    assert!(m.cases.is_empty() && m.missing[0].contains("friction angle or undrained"));
}

#[test]
fn pads_that_overlap_are_refused() {
    let wide = PAD.replace("3 m\"\n    width = \"3 m", "7 m\"\n    width = \"7 m");
    assert_ne!(wide, PAD);
    let refused = std::panic::catch_unwind(|| run(&wide, SAND, &[TIPS]));
    let said = refused.unwrap_err();
    let said = said.downcast_ref::<String>().unwrap();
    assert!(said.contains("overlap"), "{said}");
}
