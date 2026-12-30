// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! How a leg or a pole is held in the concrete, against calculations by hand
//! (invented numbers).

use std::f64::consts::{FRAC_PI_4, PI};

use ohl_foundation_calc::hold::{self, CONE, FACE, PULL, PUSH, SHEAR};
use ohl_foundation_calc::report::{document, summary};
use ohl_foundation_calc::result::{CaseResult, Kind, MethodResult};
use ohl_foundation_calc::{Input, Results, calculate};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::inside::{Leg, Profile, Profiles, What};
use ohl_foundation_model::loads::{CaseLoads, Foot, FootLoad, SupportLoads};

const SAND: &str = r#"
    id = "sand"
    origin = "test"
    slope = "0 deg"
    [water]
    none_down_to = "8 m"
    [[layer]]
    name = "Sand"
    weight = "20 kN/m3"
    friction_angle = "30 deg"
"#;

/// A stub 100 × 100 × 10 straight down in a chimney of 0.7 m, a cleat of
/// 80 × 80 × 8, 120 mm long, on both flanges, two rows.
const STUB: &str = r#"
    id = "stub"
    version = 2
    format = "ohl-foundation"
    [footing]
    length = "3 m"
    width = "3 m"
    pad_height = "0.5 m"
    chimney_width = "0.7 m"
    depth = "2.5 m"
    above_ground = "0.3 m"
    [footing.stub]
    length = "1.4 m"
    follows = "leg"
    [[footing.stub.cleat]]
    section = "C"
    length = "120 mm"
    on = "both"
    depth = "1.0 m"
    number = 2
    spacing = "200 mm"
    bolts = 2
    bolt_diameter = "16 mm"
    [concrete]
    density = "2400 kg/m3"
"#;

/// A block with a plate on four bolts, 0.4 m from each other.
const PLATE: &str = r#"
    id = "plate"
    version = 2
    format = "ohl-foundation"
    [block]
    length = "3 m"
    width = "3 m"
    depth = "2 m"
    [block.base_plate]
    length = "0.6 m"
    width = "0.6 m"
    thickness = "40 mm"
    grout = "30 mm"
    [block.base_plate.bolts]
    along = 2
    across = 2
    spacing_along = "0.4 m"
    spacing_across = "0.4 m"
    diameter = "24 mm"
    length = "0.8 m"
    end = "plate"
    end_size = "80 mm"
    end_thickness = "20 mm"
    [concrete]
    density = "2400 kg/m3"
"#;

fn profiles(yields_at: Option<f64>, down: [f64; 3], feet: usize) -> Profiles {
    let leg = Leg {
        profile: Some(Profile::of_angle("L", 0.1, 0.1, 0.01)),
        axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        down,
    };
    let cleat = Profile {
        yields_at,
        ..Profile::of_angle("C", 0.08, 0.08, 0.008)
    };
    Profiles {
        legs: vec![Some(leg); feet],
        sections: [("C".to_owned(), cleat)].into(),
    }
}

fn run(foundation: &str, profiles: &Profiles, cases: &[FootLoad]) -> Results {
    run_in(SAND, foundation, profiles, cases)
}

fn run_in(ground: &str, foundation: &str, profiles: &Profiles, cases: &[FootLoad]) -> Results {
    let foundation = FoundationType::parse(foundation).unwrap();
    let ground = GroundProfile::parse(ground).unwrap();
    let at: &[[f64; 2]] = if foundation.footing.is_some() {
        &[[-3.0, -3.0], [3.0, -3.0], [3.0, 3.0], [-3.0, 3.0]]
    } else {
        &[[0.0, 0.0]]
    };
    let loads = SupportLoads {
        format: "ohl-support-loads".into(),
        version: 1,
        software: "test".into(),
        structure: "T1".into(),
        feet: (at.iter().enumerate())
            .map(|(k, [x, y])| Foot {
                id: format!("F{k}"),
                position: [*x, *y, 0.3],
                diameter: Some(0.4),
                bending_stiffness: None,
            })
            .collect(),
        cases: (cases.iter().enumerate())
            .map(|(k, load)| CaseLoads {
                stands: None,
                case: format!("case {k}"),
                solve: String::new(),
                clause: String::new(),
                own_factor: None,
                feet: vec![*load; at.len()],
                of_weight: Vec::new(),
                incomplete: Vec::new(),
                notes: Vec::new(),
            })
            .collect(),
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
    let mut r = calculate(&input).unwrap();
    hold::add(&mut r, &input, profiles);
    let html = document(&input, &r, "2026-12-23").html();
    assert!(!html.contains("NaN") && !html.contains(" inf "), "{html}");
    for verdict in ["passed", "failed", "fulfilled", "adequate", "OK"] {
        assert!(!html.contains(verdict), "{verdict}");
    }
    serde_json::to_string(&r).unwrap();
    r
}

fn force(force: [f64; 3]) -> FootLoad {
    FootLoad {
        force,
        moment: [0.0; 3],
    }
}

fn method<'a>(r: &'a Results, id: &str) -> &'a MethodResult {
    (r.inside[0].methods.iter()).find(|m| m.id == id).unwrap()
}

fn of(c: &CaseResult, symbol: &str) -> f64 {
    c.value(symbol)
        .unwrap_or_else(|| panic!("no {symbol} in {:?}", c.values))
}

fn near(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs(), "{a} is not {b}");
}

const DOWN: [f64; 3] = [0.0, 0.0, -1.0];

/// Four cleats share 100 kN: 25 kN each. Pulled each presses beside its leg
/// on the stub over u = 235·8²·120/(3·25 000) = 24.06 mm; pushed over 8 + u/2 +
/// √(u²/4 + 8·u) = 38.40 mm. Its two bolts are 44 mm above its underside, 36
/// below its edge; the arms of the force are 44 and 40 mm.
#[test]
fn cleats_share_a_pull_and_a_push() {
    let loads = [force([0.0, 0.0, 100e3]), force([0.0, 0.0, -100e3])];
    let r = run(STUB, &profiles(Some(235e6), DOWN, 4), &loads);
    assert_eq!(r.inside.len(), 4);
    let pull = method(&r, PULL);
    assert_eq!((pull.kind, pull.governing), (Kind::Forces, Some(0)));
    let c = &pull.cases[0];
    near(of(c, "w"), 0.024_064, 1e-6);
    near(of(c, "p"), 25e3 / (0.024_064 * 0.12), 1e-6);
    near(of(c, "Fc"), 25e3, 1e-9);
    near(of(c, "Vb"), 12.5e3, 1e-9);
    near(of(c, "Tb"), 12.5e3 * 44.0 / (44.0 * 2.0 / 3.0), 1e-9);
    near(of(c, "pb"), 12.5e3 / (0.016 * 0.008), 1e-9);
    near(of(c, "\u{3c3}"), 100e3 / 0.0019, 1e-9);
    // Four cleats and eight bolts; the cleats, alike, all marked.
    assert_eq!(c.parts.len(), 12);
    let marked: Vec<_> = c.parts.iter().filter(|p| p.governs).collect();
    assert_eq!((marked.len(), marked[0].what), (4, What::Cleat));
    assert!(pull.cases[1].values.is_empty());

    let push = method(&r, PUSH);
    assert_eq!(push.governing, Some(1));
    let c = &push.cases[1];
    near(of(c, "w"), 0.038_396_9, 1e-5);
    near(of(c, "p"), 25e3 / (0.038_396_9 * 0.12), 1e-5);
    near(of(c, "Tb"), 12.5e3 * 40.0 / (36.0 * 2.0 / 3.0), 1e-9);
    // Said in the summary with its case; no strength given, so none said.
    let all = summary(&r);
    let line = (all.iter()).find(|l| l.contains("F0: Hold") && l.contains("pulled: the stub"));
    assert!(
        line.unwrap()
            .contains("case 0: largest pressure on the concrete 8.6"),
        "{line:?}"
    );
}

/// Where the cleat's yield strength is not known its whole leg presses, and
/// that is said to be too favourable.
#[test]
fn a_cleat_without_a_strength_is_said() {
    let r = run(STUB, &profiles(None, DOWN, 4), &[force([0.0, 0.0, 100e3])]);
    let m = method(&r, PULL);
    near(of(&m.cases[0], "p"), 100e3 / (4.0 * 0.072 * 0.12), 1e-9);
    assert!(
        m.assumptions
            .iter()
            .any(|a| a.text.contains("where its steel yields is not given"))
    );
}

/// Along the line of a leg that leans: only what goes across it is shear.
#[test]
fn a_leg_that_leans_takes_its_force_along() {
    let n = f64::sqrt(1.0 + 0.01);
    let down = [0.1 / n, 0.0, -1.0 / n];
    // 100 kN pulled up along it, and 5 kN across the line.
    let load = FootLoad {
        force: [-100e3 * down[0], 5e3, -100e3 * down[2]],
        moment: [0.0, 0.0, 0.0],
    };
    let r = run(STUB, &profiles(Some(235e6), down, 4), &[load]);
    near(of(&method(&r, PULL).cases[0], "N"), 100e3, 1e-9);
    near(of(&method(&r, SHEAR).cases[0], "V"), 5e3, 1e-9);
}

/// The strip a cleat presses with by the yield strength given for it, before the
/// section library's.
#[test]
fn a_cleat_s_own_yield_strength_counts_first() {
    let given = STUB.replace(
        "[[footing.stub.cleat]]",
        "[[footing.stub.cleat]]\nyield_strength = \"235 MPa\"",
    );
    let load = [force([0.0, 0.0, 100e3])];
    let strip = |text: &str, library: Option<f64>| {
        let r = run(text, &profiles(library, DOWN, 4), &load);
        of(&method(&r, PULL).cases[0], "w")
    };
    let by_library = strip(STUB, Some(235e6));
    near(strip(&given, None), by_library, 1e-9);
    near(strip(&given, Some(355e6)), by_library, 1e-9);
    assert!(strip(STUB, Some(355e6)) > 1.4 * by_library);
}

/// The bond over the shape round the angle: 4 · 100 less the corner cut off,
/// 200 + 2·10 + √2·90 mm, over 1.4 m at 0.1 MPa. It is taken off the pull, and
/// said to be too favourable.
#[test]
fn bond_only_where_it_is_asked_for() {
    let text = STUB.replace("follows = \"leg\"", "follows = \"leg\"\nbond = \"0.1 MPa\"");
    let r = run(&text, &profiles(None, DOWN, 4), &[force([0.0, 0.0, 100e3])]);
    let m = method(&r, PULL);
    let bond = 0.1e6 * 1.4 * (0.22 + f64::sqrt(2.0) * 0.09);
    near(of(&m.cases[0], "Nb"), bond, 1e-9);
    near(of(&m.cases[0], "Fc"), (100e3 - bond) / 4.0, 1e-9);
    assert!(m.assumptions[0].text.contains("NOT ON THE SAFE SIDE"));
    // By bond alone.
    let from = text.find("[[footing.stub.cleat]]").unwrap();
    let to = text.find("[concrete]").unwrap();
    let alone = text[..from].to_owned() + &text[to..];
    let loads = [force([0.0, 0.0, 40e3]), force([0.0, 0.0, 100e3])];
    let r = run(&alone, &profiles(None, DOWN, 4), &loads);
    let m = method(&r, PULL);
    assert!(m.cases[0].open.is_none() && m.cases[1].open.is_some());
    // Neither: said, not taken as held.
    let r = run(
        &alone.replace("bond = \"0.1 MPa\"", ""),
        &profiles(None, DOWN, 4),
        &loads,
    );
    assert!(method(&r, PULL).missing[0].contains("nothing holds the stub"));
}

/// One cleat 0.3 m deep in a chimney of 1.6 m: the cone starts at the edges of
/// 120 × 80 mm, 0.292 m deep: 2·(0.12 + 0.08)·0.292 + π·0.292². In 0.7 m at 1 m
/// it is cut off at the faces.
#[test]
fn the_cone_over_a_cleat() {
    let one = (STUB.replace("\"both\"", "\"along\""))
        .replace("number = 2", "number = 1")
        .replace("1.0 m\"", "0.3 m\"")
        .replace("chimney_width = \"0.7 m\"", "chimney_width = \"1.6 m\"");
    let r = run(&one, &profiles(None, DOWN, 4), &[force([0.0, 0.0, 100e3])]);
    let c = &method(&r, CONE).cases[0];
    let by_hand = 0.4 * 0.292 + PI * 0.292 * 0.292;
    near(of(c, "d"), 0.292, 1e-9);
    assert!(of(c, "A") < by_hand);
    near(of(c, "A"), by_hand, 4e-3);
    near(of(c, "s"), 100e3 / of(c, "A"), 1e-9);
    assert!(c.notes.is_empty());

    let r = run(STUB, &profiles(None, DOWN, 4), &[force([0.0, 0.0, 100e3])]);
    let c = &method(&r, CONE).cases[0];
    // The lower row carries all of it, over the chimney less the cleats.
    near(of(c, "F"), 100e3, 1e-9);
    near(of(c, "d"), 1.192, 1e-9);
    assert!(of(c, "A") < 0.49 && of(c, "A") > 0.46, "{}", of(c, "A"));
    assert!(c.notes[0].contains("reaches a face"));
}

/// 80 kN pulled: 20 kN a bolt; with 8 kN·m about x 8/(4·0.2) = 10 kN more or
/// less. One cone: 0.08 m square, 0.78 m deep.
#[test]
fn bolts_share_a_pull() {
    let loads = [
        force([0.0, 0.0, 80e3]),
        FootLoad {
            force: [0.0, 0.0, 80e3],
            moment: [8e3, 0.0, 0.0],
        },
    ];
    let r = run(PLATE, &Profiles::default(), &loads);
    let m = method(&r, PULL);
    near(of(&m.cases[0], "T"), 20e3, 1e-6);
    near(of(&m.cases[1], "T"), 30e3, 1e-6);
    near(
        of(&m.cases[1], "p"),
        30e3 / (0.0064 - FRAC_PI_4 * 0.024 * 0.024),
        1e-6,
    );
    // In the thread: 0.6 of the shank, where its area is not given.
    let thread = |r: &Results| of(&method(r, PULL).cases[1], "\u{3c3}_s");
    let shank = FRAC_PI_4 * 0.024 * 0.024;
    near(thread(&r), 30e3 / (0.6 * shank), 1e-6);
    let given = PLATE.replace(
        "diameter = \"24 mm\"",
        "diameter = \"24 mm\"\n    thread_area = \"350 mm²\"",
    );
    let given = given.replace("version = 2", "version = 3");
    near(
        thread(&run(&given, &Profiles::default(), &loads)),
        30e3 / 350e-6,
        1e-6,
    );
    // Without it the note says for which threads 0.6 is on the safe side.
    let said = |r: &Results| -> Vec<String> {
        let all = method(r, PULL).assumptions.iter().map(|a| a.text.clone());
        all.filter(|t| t.contains("thread")).collect()
    };
    let not_given = said(&r).join(" ");
    for words in ["60\u{b0}", "d/5.5", "coil", "trapezoidal"] {
        assert!(not_given.contains(words), "{words}: {not_given}");
    }
    let root = 1.0 - 2.0 * 17.0 / 24.0 * 3f64.sqrt() / 2.0 / 5.5;
    assert!(root * root > 0.6);
    assert!(
        !said(&run(&given, &Profiles::default(), &loads))
            .join(" ")
            .contains("d/5.5")
    );
    // Two bolts on one side are pulled more.
    let more: Vec<_> = m.cases[1].parts.iter().filter(|p| p.pull > 25e3).collect();
    assert_eq!((m.governing, more.len()), (Some(1), 2));
    let c = &method(&r, CONE).cases[0];
    let alone = 0.32 * 0.78 + PI * 0.78 * 0.78;
    let together = of(c, "A");
    assert!(
        together > alone && together < 2.0 * alone,
        "{alone} {together}"
    );
    // Together they pull the concrete more than one alone.
    assert_eq!((of(c, "n"), c.parts.len()), (4.0, 4));
    near(of(c, "s"), 80e3 / together, 1e-6);

    // 12 kN·m: 35 kN in two, 5 kN in the others, whose cones would only spread
    // the pull of the first two. (A plate of 0.5 m: 0.25 m from its middle it
    // is still off the concrete, 20 − 15·0.25/0.2 above 0.)
    let load = FootLoad {
        force: [0.0, 0.0, 80e3],
        moment: [12e3, 0.0, 0.0],
    };
    let r = run(
        &PLATE.replace("0.6 m", "0.5 m"),
        &Profiles::default(),
        &[load],
    );
    let c = &method(&r, CONE).cases[0];
    assert_eq!(of(c, "n"), 2.0);
    near(of(c, "F"), 70e3, 1e-6);
    assert!(of(c, "s") > 1.05 * 80e3 / together);
    assert_eq!(c.parts.iter().filter(|p| p.governs).count(), 2);
    // Nothing is pushed.
    assert_eq!(method(&r, PUSH).governing, None);
}

/// A push up and a moment about x: y·F is about x, so a pull at y > 0 turns
/// by +x: the bolts ahead are pulled.
#[test]
fn a_moment_pulls_the_right_bolts() {
    let load = FootLoad {
        force: [0.0, 0.0, 80e3],
        moment: [8e3, 0.0, 0.0],
    };
    let r = run(PLATE, &Profiles::default(), &[load]);
    let c = &method(&r, PULL).cases[0];
    // In rows from behind: the first two are at y = −0.2.
    let pulls: Vec<f64> = c.parts.iter().map(|p| p.pull.round()).collect();
    assert_eq!(pulls, [10e3, 10e3, 30e3, 30e3]);
}

/// Pressed in its middle: 360 kN over 0.36 m². Open on one side it needs the
/// moduli, and says so; with them the push and the bolts balance.
#[test]
fn a_plate_that_opens_needs_the_moduli() {
    let loads = [
        force([0.0, 0.0, -360e3]),
        FootLoad {
            force: [0.0, 0.0, -100e3],
            moment: [60e3, 0.0, 0.0],
        },
    ];
    let r = run(PLATE, &Profiles::default(), &loads);
    let m = method(&r, PUSH);
    near(of(&m.cases[0], "p"), 1e6, 1e-9);
    assert!(
        m.cases[1]
            .open
            .as_ref()
            .unwrap()
            .contains("[steel] elasticity")
    );
    assert!(
        summary(&r)
            .iter()
            .any(|l| l.contains("no answer in 1 load cases"))
    );

    let text = PLATE.replace(
        "density = \"2400 kg/m3\"",
        "density = \"2400 kg/m3\"\nelasticity = \"20 GPa\"\n[steel]\nelasticity = \"200 GPa\"",
    );
    let r = run(&text, &Profiles::default(), &loads);
    let (push, pull) = (&method(&r, PUSH).cases[1], &method(&r, PULL).cases[1]);
    near(of(push, "N"), 100e3 + of(pull, "\u{3a3}T"), 1e-9);
    // Two bolts pulled, T each; the pressed part b·x is a triangle:
    // 2·T·(0.5 − x/3) + 100·(0.3 − x/3) = 60 with ½·p·0.6·x = 2·T + 100.
    let (x, t) = (of(push, "A") / 0.6, of(pull, "T"));
    near(
        2.0 * t * (0.5 - x / 3.0) + 100e3 * (0.3 - x / 3.0),
        60e3,
        1e-6,
    );
    near(0.3 * of(push, "p") * x, 2.0 * t + 100e3, 1e-6);
    // Its strain goes with the pressure's: T/A = 10·p·(0.5 − x)/x.
    let a = FRAC_PI_4 * 0.024 * 0.024;
    near(t / a, 10.0 * of(push, "p") * (0.5 - x) / x, 1e-6);
}

/// 30 kN across and a twist of 10 kN·m: 7.5 kN a bolt, and 10·0.283/(4·0.08) =
/// 8.84 kN across its radius; the worst has both the same way in part. With a
/// key of 150 mm, 200 mm deep: 30/(0.15·0.2) kPa.
#[test]
fn shear_goes_over_bolts_or_a_key() {
    let load = FootLoad {
        force: [30e3, 0.0, -100e3],
        moment: [0.0, 0.0, 10e3],
    };
    let r = run(PLATE, &Profiles::default(), &[load]);
    let c = &method(&r, SHEAR).cases[0];
    let part: f64 = 10e3 * 0.2 / 0.32;
    near(of(c, "Vb"), (7.5e3 + part).hypot(part), 1e-9);
    near(of(c, "Mb"), of(c, "Vb") * 0.03, 1e-9);
    let key = PLATE.replace(
        "[concrete]",
        "[block.base_plate.shear_key]\nlength = \"150 mm\"\nwidth = \"150 mm\"\n\
         depth = \"200 mm\"\n[concrete]",
    );
    let r = run(&key, &Profiles::default(), &[load]);
    let c = &method(&r, SHEAR).cases[0];
    near(of(c, "p"), 1e6, 1e-9);
    near(of(c, "M"), 30e3 * 0.13, 1e-9);
    near(of(c, "Vb"), part * f64::sqrt(2.0), 1e-9);
}

/// One bolt under the middle of the plate holds no twist, with a key or
/// without: said, and neither left out nor taken for nothing that acts. The
/// same where the force across passes beside it. Without any of it, 30 kN are
/// its shear.
#[test]
fn one_bolt_holds_no_twist() {
    let one = PLATE
        .replace("along = 2\n    across = 2", "along = 1\n    across = 1")
        .replace("    spacing_along = \"0.4 m\"\n", "")
        .replace("    spacing_across = \"0.4 m\"\n", "");
    let key = one.replace(
        "[concrete]",
        "[block.base_plate.shear_key]\nlength = \"150 mm\"\nwidth = \"150 mm\"\n\
         depth = \"200 mm\"\n[concrete]",
    );
    let off = |text: &str| text.replace("along = 1\n    across = 1", "at = [[\"0 m\", \"0.1 m\"]]");
    let (beside, beside_key) = (off(&one), off(&key));
    let of_it = |force, twist| FootLoad {
        force,
        moment: [0.0, 0.0, twist],
    };
    let loads = [
        of_it([0.0, 0.0, -100e3], 10e3),
        of_it([30e3, 0.0, -100e3], 10e3),
        of_it([30e3, 0.0, -100e3], 0.0),
        of_it([0.0, 30e3, -100e3], 0.0),
    ];
    // (The last goes through the bolt beside the middle too.)
    for (text, open) in [
        (&one, [true, true, false, false]),
        (&key, [true, true, false, false]),
        (&beside, [true, true, true, false]),
        // (The key takes the force in the middle: the bolt has none of it.)
        (&beside_key, [true, true, false, false]),
    ] {
        let r = run(text, &Profiles::default(), &loads);
        let m = method(&r, SHEAR);
        assert!(m.missing.is_empty(), "{:?}", m.missing);
        for (c, open) in m.cases.iter().zip(open) {
            let said = c.open.as_ref().is_some_and(|o| o.contains("twist"));
            assert_eq!(said, open, "{} {:?} {:?}", c.title, c.open, c.values);
            assert_eq!(c.values.is_empty(), open, "{} {:?}", c.title, c.values);
        }
    }
    let r = run(&one, &Profiles::default(), &loads);
    near(of(&method(&r, SHEAR).cases[2], "Vb"), 30e3, 1e-9);
}

/// [`PLATE`] with its bolts one by one, m across and along from the leg's axis.
fn placed(at: &[[f64; 2]]) -> String {
    let at: Vec<String> = (at.iter())
        .map(|[x, y]| format!("[\"{x} m\", \"{y} m\"]"))
        .collect();
    PLATE
        .replace(
            "along = 2\n    across = 2",
            &format!("at = [{}]", at.join(", ")),
        )
        .replace("    spacing_along = \"0.4 m\"\n", "")
        .replace("    spacing_across = \"0.4 m\"\n", "")
}

/// Two bolts 0.1 m and 0.2 m from the leg's axis on one side, 30 kN across:
/// half each, and 30 kN · 0.15 m over the 0.1 m between them: 45 kN more on
/// the nearer one, 45 kN the other way on the farther. The same with a twist
/// that takes the turning away: 15 kN each. A key in the middle takes the
/// force: the bolts have none of it, and a twist by their own distance.
#[test]
fn a_group_beside_the_axis_is_turned() {
    let two = placed(&[[0.0, 0.1], [0.0, 0.2]]);
    let of_it = |twist| FootLoad {
        force: [30e3, 0.0, -100e3],
        moment: [0.0, 0.0, twist],
    };
    let loads = [of_it(0.0), of_it(-30e3 * 0.15), of_it(30e3 * 0.15)];
    let r = run(&two, &Profiles::default(), &loads);
    let m = method(&r, SHEAR);
    near(of(&m.cases[0], "Vb"), 60e3, 1e-9);
    near(of(&m.cases[0], "Mt"), 4.5e3, 1e-9);
    let each = |k: usize| m.cases[k].parts.iter().map(|p| p.shear).collect::<Vec<_>>();
    near(each(0)[0], 60e3, 1e-9);
    near(each(0)[1], 30e3, 1e-9);
    near(of(&m.cases[1], "Vb"), 15e3, 1e-9);
    near(of(&m.cases[2], "Vb"), 105e3, 1e-9);
    // Said of the pull and of what goes across, and not where it is centred.
    let said = |r: &Results, id| {
        (method(r, id).assumptions.iter()).any(|a| a.text.contains("150 mm off the leg's axis"))
    };
    assert!(said(&r, SHEAR) && said(&r, PULL));
    let centred = run(PLATE, &Profiles::default(), &loads);
    for id in [SHEAR, PULL] {
        let of = &method(&centred, id).assumptions;
        assert!(!of.iter().any(|a| a.text.contains("off the leg's axis")));
    }
    assert!(!(method(&centred, SHEAR).cases[0].values.iter()).any(|v| v.symbol == "Mt"));

    let key = two.replace(
        "[concrete]",
        "[block.base_plate.shear_key]\nlength = \"150 mm\"\nwidth = \"150 mm\"\n\
         depth = \"200 mm\"\n[concrete]",
    );
    let r = run(&key, &Profiles::default(), &loads);
    let m = method(&r, SHEAR);
    near(of(&m.cases[0], "V"), 30e3, 1e-9);
    assert!(!m.cases[0].values.iter().any(|v| v.symbol == "Vb"));
    near(of(&m.cases[2], "Vb"), 45e3, 1e-9);
}

/// What each bolt has does not depend on where the leg's axis is in the
/// group, nor on which way it is turned: three bolts, no two alike, and the
/// same three turned by 25° and moved, the force turned with them and the
/// twist more by what the force has about the new axis.
#[test]
fn a_group_turned_and_moved_takes_the_same() {
    let at = [[-0.05, -0.06], [0.1, 0.0], [0.02, 0.11]];
    let (force, twist) = ([20e3, -7e3], 3e3);
    let (sin, cos) = 25_f64.to_radians().sin_cos();
    let turned = |p: [f64; 2]| [cos * p[0] - sin * p[1], sin * p[0] + cos * p[1]];
    let shears = |at: &[[f64; 2]], force: [f64; 2], twist: f64| {
        let load = FootLoad {
            force: [force[0], force[1], -100e3],
            moment: [0.0, 0.0, twist],
        };
        let r = run(&placed(at), &Profiles::default(), &[load]);
        let c = &method(&r, SHEAR).cases[0];
        c.parts.iter().map(|p| p.shear).collect::<Vec<_>>()
    };
    let first = shears(&at, force, twist);
    assert_eq!(first.len(), 3);
    for by in [[0.0, 0.0], [0.12, -0.09], [-0.15, 0.11]] {
        let moved = at.map(turned).map(|p| [p[0] + by[0], p[1] + by[1]]);
        let f = turned(force);
        let other = shears(&moved, f, twist + by[0] * f[1] - by[1] * f[0]);
        for (a, b) in first.iter().zip(&other) {
            near(*a, *b, 1e-9);
        }
    }
}

/// Pulled and pressed the group was always taken where it is: four bolts,
/// 0.2 m from each other, their middle 20 mm off the axis, pulled with
/// 80 kN: 80 · 0.12/0.2 = 48 kN on the nearer two. And the concrete beside them is
/// that beside the outermost one.
#[test]
fn a_group_beside_the_axis_is_pulled_where_it_is() {
    let four = placed(&[[-0.08, -0.1], [-0.08, 0.1], [0.12, -0.1], [0.12, 0.1]]);
    let r = run(&four, &Profiles::default(), &[force([0.0, 0.0, 80e3])]);
    let m = method(&r, PULL);
    near(of(&m.cases[0], "T"), 24e3, 1e-9);
    let beside = m.inputs.iter().find(|v| v.symbol == "c").unwrap();
    near(beside.value, 1.5 - 0.12 - 0.04, 1e-9);
    // No cone reaches a face: they cover what those of the same four do in the
    // middle.
    let four = placed(&[[-0.1, -0.1], [-0.1, 0.1], [0.1, -0.1], [0.1, 0.1]]);
    let middle = run(&four, &Profiles::default(), &[force([0.0, 0.0, 80e3])]);
    let [a, b] = [&r, &middle].map(|r| &method(r, CONE).cases[0]);
    near(of(a, "F"), 80e3, 1e-9);
    near(of(a, "A"), of(b, "A"), 1e-9);
}

/// Against published tests: only with the concrete's strength, for comparison
/// and never among what governs a foot.
#[test]
fn bolts_by_a_face_are_compared_with_tests() {
    let load = [force([0.0, 0.0, 80e3])];
    let r = run(PLATE, &Profiles::default(), &load);
    assert!(method(&r, FACE).missing[0].contains("[concrete] strength"));
    let text = PLATE
        .replace("[concrete]", "[concrete]\nstrength = \"30 MPa\"")
        .replace("spacing_along = \"0.4 m\"", "spacing_along = \"0.45 m\"")
        .replace("end_size = \"80 mm\"", "end_size = \"70 mm\"");
    let r = run(&text, &Profiles::default(), &load);
    let m = method(&r, FACE);
    assert_eq!(m.kind, Kind::Comparison);
    let c = &m.cases[0];
    near(c.ratio.unwrap(), 20e3 / m.inputs[1].value, 1e-6);
}

/// Nothing given of it: nothing said, the results stay as they are.
#[test]
fn without_steel_nothing_is_added() {
    let from = PLATE.find("[block.base_plate]").unwrap();
    let to = PLATE.find("[concrete]").unwrap();
    let plain = PLATE[..from].to_owned() + &PLATE[to..];
    let r = run(&plain, &Profiles::default(), &[force([0.0, 0.0, 80e3])]);
    assert!(r.inside.is_empty());
    assert!(!r.not_calculated.iter().any(|t| t.contains("leg's hold")));
}

/// The ground's push from uphill acts on the pad and the chimney, below the
/// steel: how the leg is held does not change with it.
#[test]
fn the_ground_uphill_does_not_reach_the_steel() {
    let on = FootLoad {
        force: [5e3, 2e3, 90e3],
        moment: [1e3, 0.0, 0.0],
    };
    let of = |surface: &str| {
        let ground = SAND.replace("slope = \"0 deg\"", surface);
        let profiles = profiles(None, [0.0, 0.0, -1.0], 4);
        run_in(&ground, STUB, &profiles, &[on])
    };
    let level = of("slope = \"0 deg\"");
    let slope = of("slope = \"8 deg\"\nslope_direction = \"90 deg\"");
    assert_eq!(slope.from_uphill.len(), 4);
    assert!(level.from_uphill.is_empty() && !level.inside.is_empty());
    for (a, b) in level.inside.iter().zip(&slope.inside) {
        for (a, b) in a.methods.iter().zip(&b.methods) {
            assert_eq!(a.cases, b.cases, "{}", a.id);
        }
    }
}
