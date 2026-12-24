// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Separate footings under a structure's feet, against calculations by hand
//! (invented numbers).

use ohl_foundation_calc::report::{document, ratio as shown, summary};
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
    run_with(pad, ground, cases, [0.0; 3])
}

/// The same with a moment on every foot, N·m.
fn run_with(pad: &str, ground: &str, cases: &[[[f64; 3]; 4]], moment: [f64; 3]) -> Results {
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
                stands: None,
                case: format!("case {k}"),
                solve: String::new(),
                clause: String::new(),
                own_factor: None,
                feet: feet
                    .iter()
                    .map(|force| FootLoad {
                        force: *force,
                        moment,
                    })
                    .collect(),
                of_weight: Vec::new(),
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

/// The ground beside may be dug away that deep; its wedge then ends short
/// of the next footing, 3 m away.
fn dug(depth: &str) -> String {
    let line = format!("origin = \"test\"\ndug_away_to = \"{depth}\"");
    SAND.replacen("origin = \"test\"", &line, 1)
}

#[test]
fn half_of_the_ground_beside_counts_against_sliding_and_tipping_by_hand() {
    let r = run(PAD, &dug("0.8 m"), &[TIPS]);
    let bare = run(PAD, SAND, &[TIPS]);
    // K_p = 3: 72 kPa at the pad's top, 102 at its underside, 0.5 m high and
    // 3 m wide; half of it counts.
    let half = 0.5 * 3.0 * 0.5 * (72e3 + 102e3) / 2.0;
    let arm = (72.0 * 0.5 * 0.25 + 30.0 / 2.0 * 0.5 * 0.5 / 3.0) / 43.5;
    let s = of(&r, 2, "footing-sliding");
    near(s.value("E_p/2").unwrap(), half, 1e-9);
    near(s.value("z_E").unwrap(), arm, 1e-9);
    let base = (500e3 + CONCRETE + ON_PAD) * 30f64.to_radians().tan();
    near(s.ratio.unwrap(), 40e3 / (base + half), 1e-9);
    // The result without it stays beside.
    for id in ["footing-sliding", "footing-tipping"] {
        let (with, without) = (of(&r, 2, id), of(&bare, 2, id));
        assert_eq!(with.ratio_without_beside, without.ratio, "{id}");
        assert!(with.ratio < without.ratio, "{id}");
        assert_eq!(without.ratio_without_beside, None);
        assert!(shown(with).contains("without the ground beside it"));
        // The leg that pulls gets nothing of it.
        assert_eq!(of(&r, 0, id).ratio, of(&bare, 0, id).ratio);
        assert_eq!(of(&r, 0, id).ratio_without_beside, None);
        let said = |r: &Results| {
            (method(r, 2, id).assumptions.iter()).any(|a| a.text.contains("is not counted: "))
        };
        assert!(said(&bare) && !said(&r));
    }
    let bearing = |r: &Results| of(r, 2, "footing-bearing").ratio;
    assert_eq!(bearing(&r), bearing(&bare));
    // Tipping: so many times the force, less what the ground beside holds
    // where it holds it, and the base just carries the push down.
    let more = 40e3 / of(&r, 2, "footing-tipping").ratio.unwrap();
    let limit = TIPS.map(|[x, _, z]| [x, more - half, z]);
    let limit = run_with(PAD, SAND, &[limit], [-half * (2.8 - arm), 0.0, 0.0]);
    near(bearing(&limit).unwrap(), 1.0, 1e-6);
}

#[test]
fn the_ground_beside_counts_only_where_the_source_and_the_site_allow_it() {
    let why = |pad: &str, ground: &str| {
        let r = run(pad, ground, &[TIPS]);
        let m = method(&r, 2, "footing-sliding");
        assert_eq!(m.cases[0].ratio_without_beside, None);
        let said = |t: &str| t.split_once("is not counted: ").map(|(_, w)| w.to_owned());
        m.assumptions.iter().find_map(|a| said(&a.text)).unwrap()
    };
    let good = dug("0.8 m");
    assert!(why(PAD, SAND).contains("dug_away_to"));
    assert!(why(PAD, &dug("0.5 m")).contains("next footing is 3.0 m away"));
    assert!(why(PAD, &dug("2.5 m")).contains("down to the underside"));
    assert!(why(PAD, &good.replace("0 deg", "3 deg")).contains("not given as level"));
    let loose = PAD.replace("cast_against_ground", "backfilled");
    assert!(why(&loose, &good).contains("[footing.fill]"));
    let clay = good.replace(
        "friction_angle = \"30 deg\"",
        "undrained_strength = \"60 kPa\"",
    );
    assert!(why(PAD, &clay).contains("friction angle"));
    let push = |pad: &str, ground: &str| {
        let r = run(pad, ground, &[TIPS]);
        of(&r, 2, "footing-sliding").value("E_p/2").unwrap()
    };
    // What is not counted on is taken where nothing else is given.
    let top = good.replace("dug_away_to", "not_counted_to");
    near(push(PAD, &top), push(PAD, &good), 1e-9);
    // A looser fill, and an undrained strength of 10 kPa: 24 + 20 and
    // 34 + 20 kPa.
    let filled = loose.replace("[concrete]", FILL);
    let k = (59f64.to_radians()).tan().powi(2);
    near(push(&filled, &good), 0.75 * k * 17.0 / 20.0 * 29e3, 1e-9);
    let soft = good.replace("30 deg\"", "30 deg\"\n    undrained_strength = \"10 kPa\"");
    near(push(PAD, &soft), 0.75 * 49e3, 1e-9);
}

#[test]
fn a_leg_that_pulls_says_what_its_base_leaves_open() {
    let mut pulled = TIPS;
    pulled[0][2] = 600e3;
    let r = run(PAD, SAND, &[pulled]);
    for id in ["footing-sliding", "footing-tipping"] {
        let c = of(&r, 0, id);
        assert!(!c.no_resistance && c.ratio.is_none(), "{id}");
        let open = c.open.as_ref().unwrap();
        assert!(open.contains("does not mean that the structure fails"));
        assert!(open.starts_with("NOT ON THE SAFE SIDE") && open.contains("\"Pulled up\""));
        assert_eq!(shown(c), "no answer");
    }
    // The pull governs, and what is open is said beside it, once a foot.
    let (m, _) = r.feet[0].governing.unwrap();
    assert_eq!(r.feet[0].methods[m].id, "uplift");
    let open = |s: &&String| s.contains("not calculated, no source");
    assert_eq!(summary(&r).iter().filter(open).count(), 1);
    // It presses a little: the ratio, and what it means.
    pulled[0] = [0.0, 40e3, 440e3];
    let r = run(PAD, SAND, &[pulled]);
    let c = of(&r, 0, "footing-sliding");
    assert!(c.ratio.unwrap() > 1.0 && c.open.is_none());
    assert!(c.notes[0].contains("not that the structure fails"), "{c:?}");
    // It governs here, so the summary says it too, once for both feet.
    let both = run(PAD, SAND, &[pulled.map(|_| pulled[0])]);
    let means = |s: &&String| s.contains("not that the structure fails");
    let lines = summary(&both);
    assert_eq!(lines.iter().filter(means).count(), 1, "{lines:?}");
    assert!(lines.iter().find(means).unwrap().matches("foot ").count() > 1);
    // What presses lies outside the pad: open where the leg pulls, not where
    // it is pressed.
    assert!(of(&r, 0, "footing-bearing").open.is_some());
    let pressed = TIPS.map(|[x, _, _]| [x, 400e3, -10e3]);
    let r2 = run(PAD, SAND, &[pressed]);
    assert!(of(&r2, 0, "footing-bearing").no_resistance);
    pulled[0][2] = 600e3;
    let r = run(PAD, SAND, &[pulled]);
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

/// On clay the full weight presses and the ground carries no more for it: a
/// footing under high water is calculated without its lift too. In sand high
/// water stays the worse one.
#[test]
fn what_presses_is_calculated_with_the_water_high_and_low() {
    let water = |ground: &str, w: &str| {
        let dry = "none_down_to = \"8 m\"";
        assert!(ground.contains(dry));
        ground.replace(dry, w)
    };
    let push = [[0.0, 0.0, -500e3]; 4];
    let clay = SAND.replace(
        "friction_angle = \"30 deg\"",
        "undrained_strength = \"40 kPa\"",
    );
    let low = "groundwater down at the underside";
    let said = |c: &CaseResult| c.notes.iter().any(|n| n.contains(low));
    // Water down at the underside from the start, and at the surface.
    let deep = run(PAD, &water(&clay, "depth = \"2.5 m\""), &[push]);
    let high = run(PAD, &water(&clay, "depth = \"0 m\""), &[push]);
    let (d, h) = (
        of(&deep, 0, "footing-bearing"),
        of(&high, 0, "footing-bearing"),
    );
    near(d.value("N").unwrap(), 500e3 + CONCRETE + ON_PAD, 1e-9);
    // Square, on clay: 5.14 c (1 + 0.2) and the ground beside, 2.5 m of 20
    // kN/m³.
    let carries = 9.0 * ((2.0 + std::f64::consts::PI) * 40e3 * (1.0 + 1.0 / 5.14159) + 50e3);
    near(d.value("N_ult").unwrap(), carries, 1e-4);
    let ratio = (500e3 + CONCRETE + ON_PAD) / carries;
    near(d.ratio.unwrap(), ratio, 1e-4);
    let light = 500e3 + CONCRETE + ON_PAD - 9806.65 * (9.0 * 0.5 + 9.0 * 2.0);
    let less = light / (carries - 9.0 * 2.5 * 9806.65);
    near(h.ratio.unwrap(), ratio.max(less), 1e-4);
    assert_eq!(said(h), ratio > less);
    assert!(ratio > less, "{ratio} {less}");
    assert!(!said(d));
    // Sand: the ground beside carries less, and slides earlier.
    let high = run(PAD, &water(SAND, "depth = \"0 m\""), &[TIPS]);
    let dry = run(PAD, SAND, &[TIPS]);
    for id in ["footing-bearing", "footing-sliding", "footing-tipping"] {
        let (h, d) = (of(&high, 2, id), of(&dry, 2, id));
        assert!(!said(h) && h.ratio > d.ratio, "{id}");
    }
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
