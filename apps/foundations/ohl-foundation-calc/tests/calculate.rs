// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A calculation from files to results: by hand, with values missing, and
//! its report.

use ohl_foundation_calc::report::document;
use ohl_foundation_calc::result::{Kind, MethodResult, Side};
use ohl_foundation_calc::{Input, Results, RotationLimit, calculate};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::loads::{CaseLoads, FailedCase, Foot, FootLoad, SupportLoads};

const SAND: &str = r#"
    id = "sand"
    origin = "test"
    slope = "0 deg"
    [site_check]
    by = "A geologist (invented)"
    date = "2026-12-22"
    [water]
    none_down_to = "5 m"
    [[layer]]
    name = "Sand"
    weight = "20 kN/m3"
    weight_saturated = "21 kN/m3"
    friction_angle = "30 deg"
    subgrade_at_2m = "60 MN/m3"
"#;

const POLE: &str = "id = \"pole\"\n[embedded]\ndepth = \"2 m\"\ndiameter = \"0.5 m\"";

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

/// One case per (force right, force down, moment about y).
fn loads(cases: &[(f64, f64, f64)]) -> SupportLoads {
    SupportLoads {
        format: "ohl-support-loads".into(),
        version: 1,
        software: "test".into(),
        structure: "T1".into(),
        feet: vec![Foot {
            id: "base".into(),
            position: [0.0; 3],
            diameter: None,
        }],
        cases: cases
            .iter()
            .enumerate()
            .map(|(k, (h, down, m))| CaseLoads {
                case: format!("case {k}"),
                solve: String::new(),
                clause: String::new(),
                feet: vec![FootLoad {
                    force: [*h, 0.0, -down],
                    moment: [0.0, *m, 0.0],
                }],
                incomplete: Vec::new(),
                notes: Vec::new(),
            })
            .collect(),
        failed: Vec::new(),
        notes: Vec::new(),
    }
}

struct Setup {
    foundation: FoundationType,
    ground: GroundProfile,
    loads: SupportLoads,
    limit: Option<RotationLimit>,
}

impl Setup {
    fn new(foundation: &str, ground: &str, cases: &[(f64, f64, f64)]) -> Self {
        Self {
            foundation: FoundationType::parse(foundation).unwrap(),
            ground: GroundProfile::parse(ground).unwrap(),
            loads: loads(cases),
            limit: None,
        }
    }

    fn input(&self) -> Input<'_> {
        Input {
            foundation: &self.foundation,
            ground: &self.ground,
            loads: &self.loads,
            rotation_limit: self.limit.as_ref(),
            software: "test",
        }
    }

    fn run(&self) -> Results {
        calculate(&self.input()).unwrap()
    }
}

fn method<'a>(r: &'a Results, id: &str) -> &'a MethodResult {
    r.feet[0].methods.iter().find(|m| m.id == id).unwrap()
}

fn near(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs(), "{a} is not {b}");
}

#[test]
fn a_pole_in_sand_by_hand() {
    // γ' B L³ K_p / 2 = 120 kN·m; 5 kN and 50 kN·m: 60 about the toe, 0.5.
    // The second case, without a load, never governs.
    let s = Setup::new(POLE, SAND, &[(0.0, 10e3, 0.0), (5e3, 10e3, 50e3)]);
    let r = s.run();
    let m = method(&r, "broms-sand");
    near(m.cases[1].ratio.unwrap(), 0.5, 1e-9);
    let [h, moment] = m.cases[1].resistance.unwrap();
    near(h, 10e3, 1e-9);
    near(moment, 100e3, 1e-9);
    assert_eq!(m.cases[0].ratio, Some(0.0));
    assert_eq!(m.governing, Some(1));
    assert_eq!(r.feet[0].governing, Some((0, 1)));
    near(m.cases[1].value("z_M").unwrap(), 1.0 / 3.0, 1e-9);
    // No clay: said for each method it is missing for, nothing filled in.
    for id in ["broms-clay", "hays-clay"] {
        let m = method(&r, id);
        assert!(m.cases.is_empty() && m.governing.is_none());
        assert_eq!(
            m.missing,
            ["layer 1 (Sand) of ground sand: no undrained shear strength given"]
        );
    }
    // Ten times the load: more than the resistance, a number like another.
    let much = Setup::new(POLE, SAND, &[(50e3, 0.0, 500e3)]).run();
    let c = &method(&much, "broms-sand").cases[0];
    near(c.ratio.unwrap(), 5.0, 1e-9);
    assert!(c.value("M_max").is_none());
    assert!(r.to_confirm.is_empty(), "{:?}", r.to_confirm);
}

#[test]
fn unknown_water_and_ground_not_counted_lower_the_resistance() {
    let cases = [(5e3, 10e3, 50e3)];
    let ratio = |s: &Setup| method(&s.run(), "broms-sand").cases[0].ratio.unwrap();
    let mut s = Setup::new(POLE, SAND, &cases);
    let dry = ratio(&s);
    // At the surface: 21 − 9.80665 instead of 20 kN/m³.
    s.ground.water = None;
    near(ratio(&s), dry * 20.0 / (21.0 - 9.80665), 1e-9);
    let r = s.run();
    assert!(r.notes.iter().any(|n| n.contains("groundwater not known")));
    assert!(r.to_confirm.iter().any(|n| n.contains("groundwater")));
    // 0.5 m not counted: L 1.5 m: 50.625 kN·m against 5 × (0.5 + 1.5) + 50.
    let text = SAND.replace(
        "slope = \"0 deg\"",
        "slope = \"0 deg\"\nnot_counted_to = \"0.5 m\"",
    );
    near(ratio(&Setup::new(POLE, &text, &cases)), 60.0 / 50.625, 1e-9);
}

#[test]
fn the_lowest_values_of_the_layers_are_taken() {
    let layered = SAND.replace(
        "[[layer]]\n    name = \"Sand\"",
        "[[layer]]\n    name = \"Loose sand\"\n    to = \"1 m\"\n    weight = \"16 kN/m3\"\n    \
         friction_angle = \"35 deg\"\n    [[layer]]\n    name = \"Sand\"",
    );
    let s = Setup::new(POLE, &layered, &[(5e3, 10e3, 50e3)]);
    let r = s.run();
    let m = method(&r, "broms-sand");
    let of = |symbol: &str| {
        let v = m.inputs.iter().find(|v| v.symbol == symbol).unwrap();
        v.value
    };
    near(of("γ'"), 16e3, 1e-12);
    near(of("φ'"), 30f64.to_radians(), 1e-12);
    // The springs miss the upper layer's modulus and say which.
    let missing = &method(&r, "springs").missing;
    assert!(missing[0].contains("Loose sand"), "{missing:?}");
}

#[test]
fn a_block_rotates_by_the_springs_and_gets_a_ratio_only_with_a_limit() {
    let mut s = Setup::new(BLOCK, SAND, &[(10e3, 60e3, 150e3)]);
    let r = s.run();
    let (free, published) = (method(&r, "springs"), method(&r, "sulzberger"));
    assert_eq!(free.kind, Kind::Rotation);
    assert_eq!(free.cases[0].ratio, None);
    // 1.5 across × 2 along × 3 m high: 9 m³.
    let own = 9.0 * 2400.0 * 9.80665;
    near(published.cases[0].value("P").unwrap(), 60e3 + own, 1e-9);
    // Right of the line; the foot is 0.5 m above the surface.
    let m = 150e3 + 10e3 * (0.5 + 2.5 * 2.0 / 3.0);
    near(published.cases[0].value("M").unwrap(), m, 1e-9);
    let tan = published.cases[0].value("tan α").unwrap();
    // C_h = 60 × 2.5 / 2 = 75 MN/m³; 2 m wide against it, 1.5 m along.
    let sides = 2.0 * 2.5f64.powi(3) * 75e6 * tan / 36.0;
    let pressed = (2.0 * (60e3 + own) / (2.0 * 75e6 * tan)).sqrt();
    let base = if pressed <= 1.5 {
        (60e3 + own) * (0.75 - pressed / 3.0)
    } else {
        2.0 * 75e6 * tan * 1.5f64.powi(3) / 12.0
    };
    near(sides + base, m, 1e-9);
    // The horizontal force in the balance: it rotates more.
    assert!(free.cases[0].value("tan α").unwrap() > 0.5 * tan);
    // The pressures at that rotation against what the ground carries: on
    // the sides by hand at one depth, K_p σ' = 3 × 20 z.
    let c = &published.cases[0];
    let (z, p) = (c.value("z_p").unwrap(), c.value("p").unwrap());
    near(p, 75e6 * z / 2.5 * (2.5 * 2.0 / 3.0 - z).abs() * tan, 1e-9);
    near(c.value("p/p_p").unwrap(), p / (60e3 * z), 1e-9);
    for m in [free, published] {
        let c = &m.cases[0];
        let (n, share) = (c.value("N_ult").unwrap(), c.value("P/N_ult").unwrap());
        near(
            share,
            c.value("σ_b").map_or(0.0, |_| (60e3 + own) / n),
            1e-9,
        );
        let says = |text: &str| m.assumptions.iter().any(|a| a.text.contains(text));
        assert!(says("no open measured test of a block"), "{}", m.id);
    }
    assert!(
        published.assumptions[0]
            .text
            .contains("does not show the safety")
    );
    s.limit = Some(RotationLimit {
        tan: 0.004,
        source: "a rule (invented)".into(),
    });
    let r = s.run();
    for id in ["springs", "sulzberger"] {
        let c = &method(&r, id).cases[0];
        let tan = c.value("tan α").unwrap();
        assert_eq!(c.ratio.unwrap() < 1.0, tan < 0.004, "{id}");
    }
    // A rotation is no failure: it does not govern among them.
    let (m, _) = r.feet[0].governing.unwrap();
    assert_eq!(r.feet[0].methods[m].kind, Kind::Failure);
}

#[test]
fn what_is_not_known_or_not_solved_is_said() {
    let mut s = Setup::new(POLE, SAND, &[(5e3, -10e3, 50e3)]);
    s.loads.failed.push(FailedCase {
        case: "ice".into(),
        why: "did not converge".into(),
    });
    s.loads.cases[0].incomplete.push("no wind area".into());
    s.loads.cases[0].feet[0].moment[2] = 1e3;
    s.loads.cases[0].clause = "clause 7 (invented)".into();
    s.ground.slope = None;
    // A block: how its sides were cast is said when not given or filled.
    let block = |contact: &str| {
        let text = BLOCK.replace("    contact = \"cast_against_ground\"\n", contact);
        Setup::new(&text, SAND, &[(5e3, 60e3, 50e3)]).run()
    };
    let sides = |r: &Results| {
        r.not_calculated
            .iter()
            .find(|n| n.starts_with("NOT ON THE SAFE SIDE") && n.contains("fill"))
            .cloned()
    };
    assert!(sides(&block("")).unwrap().contains("not given"));
    let filled = block("contact = \"backfilled\"\n");
    assert!(sides(&filled).unwrap().contains("filled again"));
    assert!(sides(&Setup::new(BLOCK, SAND, &[(5e3, 60e3, 50e3)]).run()).is_none());
    let r = s.run();
    let said = |list: &[String], what: &str| {
        list.iter()
            .any(|n| n.starts_with("NOT ON THE SAFE SIDE") && n.contains(what))
    };
    assert!(said(&r.notes, "\"ice\""));
    for what in ["pulls the foundation up", "twists", "slope is not given"] {
        assert!(said(&r.not_calculated, what), "{what}");
    }
    let c = &method(&r, "broms-sand").cases[0];
    assert!(said(&c.notes, "no wind area"));
    assert_eq!(c.clause, "clause 7 (invented)");
    // Every assumption not on the safe side says what makes it safe.
    for m in &r.feet[0].methods {
        for a in m.assumptions.iter().filter(|a| a.side == Side::NotSafe) {
            assert!(a.text.starts_with("NOT ON THE SAFE SIDE"), "{}", a.text);
            assert!(a.text.contains("safe"), "{}", a.text);
        }
    }
    // Several feet and footings are refused, not half calculated.
    let mut four = Setup::new(POLE, SAND, &[(5e3, 0.0, 0.0)]);
    let mut second = four.loads.feet[0].clone();
    second.id = "B".into();
    four.loads.feet.push(second);
    four.loads.cases[0].feet.push(FootLoad::default());
    let e = calculate(&four.input()).unwrap_err();
    assert!(e.contains("2 feet"), "{e}");
}

#[test]
fn clay_gives_two_methods_and_the_lower_governs() {
    let clay = SAND.replace(
        "friction_angle = \"30 deg\"",
        "undrained_strength = \"60 kPa\"",
    );
    let r = Setup::new(POLE, &clay, &[(8e3, 10e3, 60e3)]).run();
    let ratio = |id| method(&r, id).cases[0].ratio.unwrap();
    let (broms, hays) = (ratio("broms-clay"), ratio("hays-clay"));
    let (m, c) = r.feet[0].governing.unwrap();
    let governs = r.feet[0].methods[m].cases[c].ratio.unwrap();
    assert_eq!(governs, broms.max(hays));
    assert_eq!(r.feet[0].lowest, [Some(m)]);
    for id in ["broms-clay", "hays-clay"] {
        let not_safe = |a: &ohl_foundation_calc::result::Assumption| {
            a.side == Side::NotSafe
                && a.text.contains("eight measured piers")
                && a.text
                    .contains("safe with a resistance factor or a load test")
        };
        assert!(method(&r, id).assumptions.iter().any(not_safe), "{id}");
    }
    assert!(method(&r, "broms-sand").missing[0].contains("friction angle"));
    let tested = |r: &Results| {
        let hays = &method(r, "hays-clay").assumptions;
        hays.iter()
            .any(|a| a.side == Side::NotSafe && a.text.contains("the piers measured were"))
    };
    assert!(!tested(&r), "4 widths deep: as the piers measured");
    // Not deeper than the 1.5 widths Broms leaves out: outside his range,
    // which is no finding; Hays governs and says that it stands alone.
    let short = POLE.replace("2 m", "0.7 m");
    let r = Setup::new(&short, &clay, &[(8e3, 10e3, 60e3)]).run();
    let broms = method(&r, "broms-clay");
    assert!(broms.cases.is_empty() && broms.missing[0].contains("outside the method's range"));
    let (m, _) = r.feet[0].governing.unwrap();
    assert_eq!(r.feet[0].methods[m].id, "hays-clay");
    assert!(tested(&r));
    let hays = &r.feet[0].methods[m].assumptions;
    assert!(hays.iter().any(|a| a.text.contains("stands alone")));
}

#[test]
fn the_report_has_every_input_and_no_verdict() {
    let mut s = Setup::new(BLOCK, SAND, &[(10e3, 60e3, 150e3)]);
    s.ground.layers[0].subgrade_at_2m.as_mut().unwrap().origin =
        Some(ohl_foundation_model::origin::Origin::Assumed);
    let r = s.run();
    let html = document(&s.input(), &r, "2026-12-22").html();
    for text in [
        "Calculated, not checked: no norm plugin",
        "To be confirmed on site",
        "subgrade modulus (assumed, to be confirmed)",
        "= 20.0 kN/m³",
        "Not calculated: layer 1 (Sand) of ground sand: no undrained shear strength given",
        "A geologist (invented)",
        "case 0",
        "Sulzberger",
    ] {
        assert!(html.contains(text), "{text}");
    }
    for verdict in ["passed", "failed", "fulfilled", "adequate", "OK"] {
        assert!(!html.contains(verdict), "{verdict}");
    }
    // The results as a file: no value that is not a number.
    let json = serde_json::to_value(&r).unwrap();
    assert_eq!(json["format"], "ohl-foundation-results");
    assert!(json["feet"][0]["methods"][0]["cases"][0]["ratio"].is_number());
}
