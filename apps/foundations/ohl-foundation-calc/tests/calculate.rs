// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A calculation from files to results: by hand, with values missing, and
//! its report.

use ohl_foundation_calc::report::{document, summary};
use ohl_foundation_calc::result::{CaseResult, Kind, MethodResult, Side};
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
            bending_stiffness: None,
        }],
        cases: cases
            .iter()
            .enumerate()
            .map(|(k, (h, down, m))| CaseLoads {
                stands: None,
                case: format!("case {k}"),
                solve: String::new(),
                clause: String::new(),
                own_factor: None,
                feet: vec![FootLoad {
                    force: [*h, 0.0, -down],
                    moment: [0.0, *m, 0.0],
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

/// Nobody looked at the ground as deep as it counts: said of a pole, a block
/// and a drilled shaft alike, by how deep it was looked at. No number changes
/// with that.
#[test]
fn ground_nobody_looked_at_is_said() {
    let shaft = BLOCK.replace(
        "length = \"2 m\"\n    width = \"1.5 m\"",
        "diameter = \"1.5 m\"",
    );
    for (foundation, counts) in [(POLE, 2.5), (BLOCK, 4.5), (&shaft, 4.0)] {
        let with = |to: &str| {
            let ground = SAND.replace("name = \"Sand\"", &format!("name = \"Sand\"\n{to}"));
            Setup::new(foundation, &ground, &[(20e3, 50e3, 80e3)]).run()
        };
        let says = |r: &Results| {
            let mut all = r
                .notes
                .iter()
                .filter(|n| n.contains("a weaker one can lie"));
            (all.next().cloned(), all.count())
        };
        let open = with("");
        let (note, 0) = says(&open) else {
            panic!("said twice")
        };
        let note = note.unwrap();
        assert!(note.starts_with("NOT ON THE SAFE SIDE: how deep"), "{note}");
        assert!(
            note.contains(&format!("down to {counts:.1} m, its depth")),
            "{note}"
        );
        let less = with(&format!("to = \"{} m\"", counts - 0.5));
        let note = says(&less).0.unwrap();
        assert!(
            note.contains(&format!("given down to {:.1} m", counts - 0.5)),
            "{note}"
        );
        let enough = with(&format!("to = \"{counts} m\""));
        assert_eq!(says(&enough), (None, 0));
        assert!(open.feet == less.feet && open.feet == enough.feet);
    }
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
    // The toe's force with the depth it needs holds less, and governs.
    let (at, c) = r.feet[0].governing.unwrap();
    assert_eq!((r.feet[0].methods[at].id, c), ("equilibrium", 1));
    // Half of what the ground holds: it presses half as much as at its limit,
    // 45·z²/2 kN down to z. No shear at z² = 2·5/45, two thirds of 5·z there.
    let z = 2f64.sqrt() / 3.0;
    near(m.cases[1].value("z_M").unwrap(), z, 1e-9);
    near(
        m.cases[1].value("M_max").unwrap(),
        50e3 + 5e3 * z * 2.0 / 3.0,
        1e-9,
    );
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

/// Weaker sand from 0.26 m down, between two of the depths looked at (every
/// 25 mm): the largest share of the passive pressure is right below the
/// border, by hand with K_p = 3 there.
#[test]
fn the_largest_share_of_the_passive_pressure_at_a_layers_border() {
    let two = SAND.replace(
        "[[layer]]\n    name = \"Sand\"",
        r#"[[layer]]
    name = "Dense sand"
    to = "0.26 m"
    weight = "20 kN/m3"
    weight_saturated = "21 kN/m3"
    friction_angle = "38 deg"
    subgrade_at_2m = "60 MN/m3"
    [[layer]]
    name = "Sand""#,
    );
    let r = Setup::new(BLOCK, &two, &[(10e3, 60e3, 150e3)]).run();
    let c = &method(&r, "sulzberger").cases[0];
    let of = |symbol: &str| c.value(symbol).unwrap();
    near(of("z_p"), 0.26, 1e-4);
    // 75 MN/m³ at the base 2.5 m deep, turning at two thirds of it.
    let p = 75e6 * 0.26 / 2.5 * (2.5 * 2.0 / 3.0 - 0.26) * of("tan α");
    near(of("p"), p, 1e-4);
    near(of("p/p_p"), p / (3.0 * 20e3 * 0.26), 1e-4);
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

/// What a block presses the ground with, with the water high and low.
#[test]
fn a_block_presses_most_with_the_water_low() {
    let ground = |water: &str| {
        format!(
            r#"
            id = "clay"
            origin = "test"
            slope = "0 deg"
            [water]
            depth = "{water}"
            [[layer]]
            name = "Clay"
            weight = "18 kN/m3"
            weight_saturated = "19 kN/m3"
            undrained_strength = "40 kPa"
            subgrade_at_2m = "30 MN/m3"
        "#
        )
    };
    let load = [(5e3, 200e3, 40e3)];
    let high = Setup::new(BLOCK, &ground("0.5 m"), &load).run();
    let low = Setup::new(BLOCK, &ground("2.5 m"), &load).run();
    // 2 m of the 2.5 m in the water, 1.5 × 2 m.
    let (own, lift) = (9.0 * 2400.0 * 9.80665, 6.0 * 1000.0 * 9.80665);
    for id in ["springs", "sulzberger"] {
        let (h, l) = (&method(&high, id).cases[0], &method(&low, id).cases[0]);
        let of = |c: &CaseResult, s: &str| c.value(s).unwrap();
        near(of(h, "P/N_ult"), of(l, "P/N_ult"), 1e-9);
        near(of(h, "N_ult"), of(l, "N_ult"), 1e-9);
        near(of(h, "P_w"), 200e3 + own, 1e-9);
        assert!(h.notes.iter().any(|n| n.contains("the worse of two")));
        assert!(l.value("P_w").is_none());
        // The rotation is still the one with the water high.
        assert!(of(h, "tan α") >= of(l, "tan α"));
    }
    let c = &method(&high, "sulzberger").cases[0];
    near(c.value("P").unwrap(), 200e3 + own - lift, 1e-9);
    // Without the lift the clay carries hardly more.
    assert!(c.value("P/N_ult").unwrap() > 1.05 * (200e3 + own - lift) / c.value("N_ult").unwrap());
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

/// The ground's 3 K_p γ' z B = 90 z kN/m, turned round at a depth x: for a
/// moment alone x = L/√2 and M = 90 L³/3 (1 − 1/√2) = 70.29 kN·m, Broms 120;
/// for a force alone x = L/∛2 and H = 90 L²/2 (∛2 − 1) = 46.79 kN, Broms 60.
/// In clay Broms' own formula has that depth: the same.
#[test]
fn the_ground_in_equilibrium_by_hand() {
    let cases = [(0.0, 10e3, 50e3), (30e3, 10e3, 0.0)];
    let r = Setup::new(POLE, SAND, &cases).run();
    let of = |id: &str, c: usize| method(&r, id).cases[c].ratio.unwrap();
    near(
        of("equilibrium", 0),
        50.0 / (240.0 * (1.0 - 0.5f64.sqrt())),
        1e-6,
    );
    near(
        of("equilibrium", 1),
        30.0 / (180.0 * (2f64.cbrt() - 1.0)),
        1e-6,
    );
    near(of("broms-sand", 0), 50.0 / 120.0, 1e-9);
    near(of("broms-sand", 1), 0.5, 1e-9);
    let clay = SAND.replace(
        "friction_angle = \"30 deg\"",
        "undrained_strength = \"60 kPa\"",
    );
    let r = Setup::new(POLE, &clay, &[(8e3, 10e3, 60e3), (30e3, 0.0, 0.0)]).run();
    for c in [0, 1] {
        let of = |id: &str| method(&r, id).cases[c].ratio.unwrap();
        near(of("equilibrium"), of("broms-clay"), 1e-6);
    }
    // A block has none: its base takes a part of the toe's force.
    let r = Setup::new(BLOCK, SAND, &cases).run();
    assert!(r.feet[0].methods.iter().all(|m| m.id != "equilibrium"));
}

/// A pole that Broms' formula holds and the equilibrium does not: the worst
/// governs, and that they do not agree is said with both numbers.
#[test]
fn no_equilibrium_governs_over_a_ratio() {
    let r = Setup::new(&slender(), SAND, &[(1e3, 60e3, 10e3), (0.0, 60e3, 100e3)]).run();
    let foot = &r.feet[0];
    let broms = method(&r, "broms-sand").cases[1].ratio.unwrap();
    let whole = method(&r, "equilibrium").cases[1].ratio.unwrap();
    assert!(broms < 1.0 && whole > 1.0, "{broms} {whole}");
    let (m, c) = foot.governing.unwrap();
    assert_eq!((foot.methods[m].id, c), ("bending-pole", 1));
    assert_eq!(foot.lowest, [Some(3), Some(m)]);
    assert_eq!(foot.methods[3].id, "equilibrium");
    let said = summary(&r).join("\n");
    let line = format!(
        "the methods do not agree on whether the ground holds \"case 1\": it does by Broms 1964, \
         short pile in sand ({broms:.2}); it does not by Ground giving way over the whole depth, \
         in equilibrium ({whole:.2}), Pole that bends, on springs that yield (no resistance). The \
         worst counts"
    );
    assert!(said.contains(&line), "{said}");
    assert!(said.contains(
        "governs: Pole that bends, on springs that yield, case 1, demand / resistance no \
         resistance"
    ));
    // The ground alone would hold it, not with the push down as it leans:
    // no resistance for whoever reads the failure methods only.
    let near_it = 0.98 * 100e3 / whole;
    let r = Setup::new(&slender(), SAND, &[(0.0, 2e6, near_it)]).run();
    let c = &method(&r, "equilibrium").cases[0];
    assert!(c.no_resistance && c.ratio.is_none(), "{c:?}");
    assert!(c.notes.last().unwrap().contains("without the push down"));
    // Both hold: nothing to say.
    let r = Setup::new(&slender(), SAND, &[(1e3, 60e3, 10e3)]).run();
    assert!(r.feet[0].disagree().is_empty());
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
    near(governs, broms.max(hays), 1e-6);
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
    let beside = method(&r, "equilibrium");
    assert!(beside.cases.is_empty() && beside.missing[0].contains("outside the method's range"));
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
        "Calculated, no design code: the ratios are demand",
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

/// 0.5 m wide, 2 m deep, E·I 10 MN·m².
fn slender() -> String {
    format!("{POLE}\nbending_stiffness = [{{ value = \"10 MN m2\" }}]")
}

/// The formula of the source puts all the ground can carry near the top. For
/// 5 kN alone, a twelfth of what the sand holds, that is 45·z²/2 with no shear at
/// 1/3 m and 5·1/3·2/3 = 1.11 kN·m; pressing a twelfth as much at z = 2/√3, and
/// 3.85 kN·m. The pole on springs has more than the first.
#[test]
fn a_small_load_bends_a_pole_deeper_down() {
    let r = Setup::new(&slender(), SAND, &[(5e3, 0.0, 0.0)]).run();
    let c = &method(&r, "broms-sand").cases[0];
    near(c.ratio.unwrap(), 1.0 / 12.0, 1e-9);
    let z = 2.0 / 3f64.sqrt();
    near(c.value("z_M").unwrap(), z, 1e-9);
    let most = c.value("M_max").unwrap();
    near(most, 5e3 * z * 2.0 / 3.0, 1e-9);
    let bends = method(&r, "bending-pole").cases[0].value("M_max").unwrap();
    assert!(
        bends > 2.0 * 5e3 / 3.0 * 2.0 / 3.0 && bends < most,
        "{bends}"
    );
}

/// In clay of any strength, 0.5 m wide and 2 m deep, nothing to 0.75 m: the
/// ground holds the load with no shear f below that and g more, f + g = 1.25
/// and g² = 3·f + 2·f², so f² + 5.5·f = 1.5625. The moment is H·(0.75 + f/2).
#[test]
fn a_small_load_bends_a_pole_deeper_down_in_clay() {
    let clay = SAND.replace(
        "friction_angle = \"30 deg\"",
        "undrained_strength = \"50 kPa\"",
    );
    let r = Setup::new(POLE, &clay, &[(1e3, 0.0, 0.0)]).run();
    let c = &method(&r, "broms-clay").cases[0];
    let f = (36.5f64.sqrt() - 5.5) / 2.0;
    near(c.value("z_M").unwrap(), 0.75 + f, 1e-6);
    near(c.value("M_max").unwrap(), 1e3 * (0.75 + f / 2.0), 1e-6);
}

/// Springs of next to nothing to 1 m and even ones below: the pole is loaded at
/// 1 m by H and H·1 m, the springs press H·(10 − 18·ζ), V = H·(1 − 10·ζ + 9·ζ²)
/// is 0 at ζ = 1/9 and M = H·(1 + ζ − 5·ζ² + 3·ζ³) there. More than the sand's own
/// method gives as one layer, so it takes the springs' and says so.
#[test]
fn the_largest_moment_knows_a_soft_layer() {
    let layers = SAND.replace(
        "subgrade_at_2m = \"60 MN/m3\"",
        r#"subgrade_constant = "1 kN/m3"
    to = "1 m"
    [[layer]]
    name = "Sand, stiff"
    weight = "20 kN/m3"
    weight_saturated = "21 kN/m3"
    friction_angle = "30 deg"
    subgrade_constant = "60 MN/m3""#,
    );
    let r = Setup::new(POLE, &layers, &[(5e3, 0.0, 0.0)]).run();
    let c = &method(&r, "broms-sand").cases[0];
    let z: f64 = 1.0 / 9.0;
    let most = 5e3 * (1.0 + z - 5.0 * z * z + 3.0 * z.powi(3));
    near(c.value("M_max").unwrap(), most, 1e-3);
    near(c.value("z_M").unwrap(), 1.0 + z, 1e-2);
    assert!(
        c.notes
            .iter()
            .any(|n| n.contains("springs that never yield"))
    );
}

/// On a slope the push of the ground uphill counts at the surface for the
/// largest moment of a block, not lower down where it would make it smaller.
/// In sand no shear is at z² = L³·H/(3·(H·L + M)), whatever the slope leaves, and
/// the moment there M + 2/3·H·z, with 0.5 m from the block's top to the ground.
#[test]
fn a_block_on_a_slope_has_the_push_at_the_surface() {
    let slope = SAND.replace("slope = \"0 deg\"", "slope = \"10 deg\"");
    let r = Setup::new(BLOCK, &slope, &[(20e3, 100e3, 60e3)]).run();
    let c = &method(&r, "broms-sand").cases[0];
    let push = c.value("H_g").unwrap();
    assert!(push > 1e3, "{push}");
    let (h, m, l) = (20e3 + push, 70e3, 2.5_f64);
    let z = (l.powi(3) * h / (3.0 * (h * l + m))).sqrt();
    near(c.value("z_M").unwrap(), z, 1e-6);
    near(c.value("M_max").unwrap(), m + 2.0 / 3.0 * h * z, 1e-6);
}

#[test]
fn a_pole_that_bends_leans_more_than_the_rigid_one() {
    // Small loads: the ground gives way nowhere.
    let cases = [(1.5e3, 60e3, 15e3), (0.0, 60e3, 0.0)];
    let r = Setup::new(&slender(), SAND, &cases).run();
    let (bends, rigid) = (method(&r, "bending-pole"), method(&r, "springs"));
    let c = &bends.cases[0];
    let v = |symbol: &str| c.value(symbol).unwrap();
    let stiff = rigid.cases[0].value("tan α").unwrap();
    assert!(v("tan α") > 1.0 * stiff && v("tan α") < 1.5 * stiff);
    let named = |name: &str| c.values.iter().find(|v| v.name.contains(name)).unwrap();
    near(
        named("rotation over the rigid").value,
        v("tan α") / stiff,
        1e-9,
    );
    // The push down shifts it further, a little.
    let push = named("without the push down").value;
    assert!(push > 1.0 && push < 1.1, "{push}");
    // The largest moment lies below the surface and is larger than there.
    assert!(v("M_max") > 15e3 && v("z_M") > 0.0);
    // The profile begins with the loads and ends with nothing.
    let (top, toe) = (c.profile[0], c.profile.last().unwrap());
    near(top.moment[1], 15e3, 1e-9);
    near(top.shear[0], 1.5e3, 1e-9);
    near(top.shift[0], v("u_0"), 1e-9);
    assert!(toe.moment[1].abs() < 1.0 && toe.shear[0].abs() < 1.0);
    assert_eq!((top.shift[1], top.moment[0]), (0.0, 0.0));
    // At most at 1 m: 3 × 3 × 20 kPa; the pressure over the width π/4 C u,
    // C = 30 MN/m³.
    let at = c.profile[20];
    near(at.depth, 1.0, 1e-9);
    near(at.carried.unwrap(), 180e3, 1e-9);
    let spring = std::f64::consts::FRAC_PI_4 * 30e6;
    near(at.pressure, spring * at.shift[0].abs(), 1e-9);
    assert_eq!(named("gives way").value, 0.0);
    // Shift and rotation at the surface times the stiffness: the loads.
    let k = c.head.unwrap().stiffness;
    let (u, t) = (top.shift[0], top.rotation[1]);
    near(k.force_per_shift * u + k.force_per_lean * t, 1.5e3, 1e-6);
    near(k.force_per_lean * u + k.moment_per_lean * t, 15e3, 1e-6);
    // No load: no shift, and nothing that is not a number.
    let still = &bends.cases[1];
    assert_eq!(still.value("u_0"), Some(0.0));
    assert!(still.values.iter().all(|v| v.value.is_finite()));
    // A rotation: it does not govern among the failures, and gets a ratio
    // only with a limit, in proportion.
    assert_eq!((bends.kind, c.ratio), (Kind::Rotation, None));
    let mut limited = Setup::new(&slender(), SAND, &cases);
    limited.limit = Some(RotationLimit {
        tan: 0.004,
        source: "a rule (invented)".into(),
    });
    let l = limited.run();
    let l = &method(&l, "bending-pole").cases[0];
    near(l.ratio.unwrap(), v("tan α") / 0.004, 1e-4);
}

#[test]
fn a_pole_in_ground_that_gives_way() {
    let run = |ground: &str, h: f64, m: f64, limit: Option<f64>| {
        let mut s = Setup::new(&slender(), ground, &[(h, 60e3, m)]);
        s.limit = limit.map(|tan| RotationLimit {
            tan,
            source: "a rule (invented)".into(),
        });
        let r = s.run();
        method(&r, "bending-pole").cases[0].clone()
    };
    let named = |c: &ohl_foundation_calc::result::CaseResult, name: &str| {
        c.values
            .iter()
            .find(|v| v.name.contains(name))
            .map(|v| v.value)
    };
    let c = run(SAND, 4e3, 40e3, None);
    let part = named(&c, "where the ground gives way").unwrap();
    assert!(part > 0.05 && part < 0.95, "{part}");
    assert!(named(&c, "shift at the surface over that in ground").unwrap() > 1.05);
    assert!(named(&c, "largest moment over that in ground").unwrap() > 0.99);
    assert!(c.value("λ").unwrap() > 1.0);
    // Nowhere above what it carries, and the forces still balance.
    assert!(
        c.profile
            .iter()
            .all(|s| s.pressure <= s.carried.unwrap() * (1.0 + 1e-9))
    );
    assert!(
        c.profile
            .iter()
            .any(|s| s.depth > 0.0 && s.pressure > 0.999 * s.carried.unwrap())
    );
    assert!(c.profile.last().unwrap().moment[1].abs() < 1.0);
    // The largest rotation is reached at the load found for it.
    let tan = c.value("tan α").unwrap();
    let limited = run(SAND, 4e3, 40e3, Some(1.3 * tan));
    let more = 1.0 / limited.ratio.unwrap();
    assert!(more > 1.0 && more < 1.3, "{more}");
    let there = run(SAND, more * 4e3, more * 40e3, None);
    near(there.value("tan α").unwrap(), 1.3 * tan, 1e-3);
    // More than the ground holds: said, and no number.
    let over = run(SAND, 20e3, 200e3, Some(0.01));
    assert!(over.no_resistance && over.values.is_empty() && over.head.is_none());
    assert!(over.profile.is_empty() && over.ratio.is_none());
    let why = &over.notes.last().unwrap();
    assert!(
        why.contains("NOT CALCULATED: the ground cannot carry this load"),
        "{why}"
    );
    // Nor in words is there one.
    let r = Setup::new(&slender(), SAND, &[(20e3, 60e3, 200e3)]).run();
    let lines = summary(&r).join("\n");
    assert!(
        lines.contains("no rotation found, no resistance"),
        "{lines}"
    );
    assert!(!lines.contains("NaN"), "{lines}");
    // Without a strength it never gives way, and that is said.
    let text: String = (SAND
        .lines()
        .filter(|l| !l.trim_start().starts_with("friction_angle")))
    .map(|l| format!("{l}\n"))
    .collect();
    let whole = run(&text, 4e3, 40e3, None);
    assert!(whole.value("tan α").unwrap() < tan && whole.value("λ").is_none());
    assert!(
        whole
            .notes
            .iter()
            .any(|n| n.contains("NOT ON THE SAFE SIDE: a layer has no strength"))
    );
}

#[test]
fn how_much_too_small_a_bending_pole_can_be_stands_on_its_result() {
    let clay = SAND.replace(
        "friction_angle = \"30 deg\"",
        "undrained_strength = \"80 kPa\"",
    );
    let both = clay.replace(
        "[[layer]]",
        "[[layer]]\nname = \"Top\"\nto = \"1 m\"\nweight = \"19 kN/m3\"\n\
         friction_angle = \"30 deg\"\nsubgrade_at_2m = \"40 MN/m3\"\n[[layer]]",
    );
    let (in_clay, in_sand) = ("up to 47 %", "up to 9 %");
    for (ground, clayey, sandy) in [
        (SAND, false, true),
        (&clay, true, false),
        (&both, true, true),
    ] {
        let r = Setup::new(&slender(), ground, &[(1e3, 60e3, 10e3), (2e3, 60e3, 15e3)]).run();
        let m = method(&r, "bending-pole");
        // With every case, and in the summary once.
        for c in &m.cases {
            for (text, there) in [(in_clay, clayey), (in_sand, sandy)] {
                let found: Vec<_> = c.notes.iter().filter(|n| n.contains(text)).collect();
                assert_eq!(found.len(), usize::from(there), "{:?}", c.notes);
                assert!(found.iter().all(|n| {
                    n.starts_with("NOT ON THE SAFE SIDE") && n.contains("; safe with the moment")
                }));
            }
        }
        let summary = summary(&r);
        for (text, there) in [(in_clay, clayey), (in_sand, sandy)] {
            let n = summary.iter().filter(|l| l.contains(text)).count();
            assert_eq!(n, usize::from(there), "{summary:?}");
        }
    }
}

#[test]
fn a_layer_that_ends_where_clay_begins_to_count() {
    // 1.5 widths of 0.8 m and the layer's 1.2 m differ in the last digit.
    let ground = |to: &str| {
        SAND.replace(
            "friction_angle = \"30 deg\"",
            "undrained_strength = \"80 kPa\"",
        )
        .replace(
            "[[layer]]",
            &format!(
                "[[layer]]\nname = \"Top\"\nto = \"{to}\"\nweight = \"19 kN/m3\"\n\
                      undrained_strength = \"60 kPa\"\nsubgrade_at_2m = \"40 MN/m3\"\n[[layer]]"
            ),
        )
    };
    let pole = format!(
        "{}\nbending_stiffness = [{{ value = \"10 MN m2\" }}]",
        POLE.replace("0.5 m", "0.8 m")
    );
    let lean = |to: &str| {
        let r = Setup::new(&pole, &ground(to), &[(2e3, 5e3, 20e3)]).run();
        let c = method(&r, "bending-pole").cases[0].clone();
        c.value("tan α").unwrap_or_else(|| panic!("{:?}", c.notes))
    };
    near(lean("1.2 m"), lean("1.201 m"), 1e-2);
}

#[test]
fn both_directions_together_are_one_push_the_way_they_add_up() {
    // 3 and 4 kN with their moments 10 m up: 5 kN in between.
    let one = Setup::new(&slender(), SAND, &[(5e3, 60e3, 50e3)]).run();
    let mut s = Setup::new(&slender(), SAND, &[(5e3, 60e3, 50e3)]);
    s.loads.cases[0].feet[0] = FootLoad {
        force: [3e3, 4e3, -60e3],
        moment: [-40e3, 30e3, 0.0],
    };
    let two = s.run();
    let (a, b) = (
        &method(&one, "bending-pole").cases[0],
        &method(&two, "bending-pole").cases[0],
    );
    for symbol in ["tan α", "u_0", "u_f", "M_max", "V_max", "λ"] {
        near(b.value(symbol).unwrap(), a.value(symbol).unwrap(), 1e-6);
    }
    for (p, q) in a.profile.iter().zip(&b.profile) {
        assert!((q.shift[0] - 0.6 * p.shift[0]).abs() < 1e-12);
        assert!((q.shift[1] - 0.8 * p.shift[0]).abs() < 1e-12);
        assert!((q.moment[0] + 0.8 * p.moment[1]).abs() < 1e-3);
        assert!((q.rotation[0] + 0.8 * p.rotation[1]).abs() < 1e-12);
    }
}

#[test]
fn the_poles_stiffness_is_given_or_the_structures_or_missing() {
    let cases = [(5e3, 10e3, 50e3)];
    let mut s = Setup::new(POLE, SAND, &cases);
    let r = s.run();
    assert_eq!(
        method(&r, "bending-pole").missing,
        ["foundation pole and the loads on it: no bending stiffness of the pole given"]
    );
    let bending = |r: &Results| {
        let of = |n: &&String| n.contains("bending") && !n.contains("strength");
        r.not_calculated.iter().find(of).cloned().unwrap()
    };
    assert!(bending(&r).starts_with("NOT ON THE SAFE SIDE"));
    // From the structure, said; its own value goes before it.
    s.loads.feet[0].bending_stiffness = Some(10e6);
    let r = s.run();
    let from = |r: &Results| {
        (method(r, "bending-pole").assumptions.iter()).any(|a| a.text.contains("the structure's"))
    };
    assert!(from(&r) && !bending(&r).starts_with("NOT ON"));
    let mut own = Setup::new(&slender(), SAND, &cases);
    own.loads.feet[0].bending_stiffness = Some(1e6);
    let own = own.run();
    assert!(!from(&own));
    let tan = |r: &Results| method(r, "bending-pole").cases[0].value("tan α").unwrap();
    near(tan(&own), tan(&r), 1e-12);
    // Narrowing with the depth, and in one step: softer.
    let more = |points: &str| {
        let text = format!("{POLE}\nbending_stiffness = [{points}]");
        tan(&Setup::new(&text, SAND, &cases).run())
    };
    let first = "{ value = \"10 MN m2\" }";
    let narrows = more(&format!("{first}, {{ at = \"2 m\", value = \"2 MN m2\" }}"));
    let steps = more(&format!(
        "{first}, {{ at = \"0.5 m\", value = \"10 MN m2\" }}, {{ at = \"0.5 m\", value = \"2 MN m2\" }}"
    ));
    assert!(tan(&r) < narrows && narrows < steps, "{narrows} {steps}");
}

#[test]
fn ground_not_counted_on_leaves_the_pole_free_there() {
    let cases = [(2e3, 0.0, 15e3)];
    let text = SAND.replace(
        "slope = \"0 deg\"",
        "slope = \"0 deg\"\nnot_counted_to = \"0.5 m\"",
    );
    // The topsoil not counted on is a layer without a strength.
    let text = text.replace(
        "[[layer]]",
        "[[layer]]\nname = \"Topsoil\"\nto = \"0.5 m\"\nweight = \"16 kN/m3\"\n[[layer]]",
    );
    let r = Setup::new(&slender(), &text, &cases).run();
    let c = &method(&r, "bending-pole").cases[0];
    // 0.5 m deep the moment is M + H z, the force still whole.
    let at = c.profile[10];
    near(at.depth, 0.5, 1e-9);
    near(at.moment[1], 16e3, 1e-6);
    near(at.shear[0], 2e3, 1e-6);
    assert_eq!(
        (c.profile[5].pressure, c.profile[5].carried),
        (0.0, Some(0.0))
    );
    // Known there too, of the layer below: the drawing goes on.
    assert!(c.profile.iter().all(|s| s.carried.is_some()));
    assert!(at.pressure < 1e-6 && c.profile[12].pressure > 0.0);
}

#[test]
fn a_subgrade_modulus_the_same_at_every_depth() {
    let text = SAND.replace("subgrade_at_2m", "subgrade_constant");
    let cases = [(5e3, 60e3, 50e3)];
    let r = Setup::new(POLE, &text, &cases).run();
    // The rigid pole: k = 60 MN/m³ × π/4 × 0.5 m; lean 6 H/(k L²) + 12 M/(k L³).
    let k = 60e6 * std::f64::consts::FRAC_PI_4 * 0.5;
    let lean = 6.0 * 5e3 / (k * 4.0) + 12.0 * 50e3 / (k * 8.0);
    near(
        method(&r, "springs").cases[0].value("tan α").unwrap(),
        lean,
        1e-9,
    );
    // Sulzberger's method knows a growing one only: said, not filled in.
    let r = Setup::new(BLOCK, &text, &cases).run();
    assert!(method(&r, "sulzberger").missing[0].contains("subgrade modulus at 2 m"));
    assert!(method(&r, "springs").cases[0].value("tan α").is_some());
}

#[test]
fn the_report_draws_the_pole_by_depth() {
    let s = Setup::new(&slender(), SAND, &[(5e3, 60e3, 50e3)]);
    let r = s.run();
    let html = document(&s.input(), &r, "2026-12-22").html();
    for text in [
        "Pole that bends, on springs that yield",
        "Stiffness at the surface",
        "<svg",
        "Depth below the surface (m)",
        "10.0 MN·m²",
    ] {
        assert!(html.contains(text), "{text}");
    }
    assert!(!html.contains("NaN"));
    let json = serde_json::to_value(&r).unwrap();
    let method = (json["feet"][0]["methods"].as_array().unwrap().iter())
        .find(|m| m["id"] == "bending-pole")
        .unwrap();
    assert!(method["cases"][0]["head"]["force_per_shift"].is_number());
    assert_eq!(method["cases"][0]["profile"].as_array().unwrap().len(), 41);
    // Other methods carry neither.
    assert!(json["feet"][0]["methods"][0]["cases"][0]["profile"].is_null());
}
