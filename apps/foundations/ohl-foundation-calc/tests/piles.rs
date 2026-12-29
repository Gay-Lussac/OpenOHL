// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Footings on micropiles, against calculations by hand (invented numbers).

use ohl_foundation_calc::report::document;
use ohl_foundation_calc::result::{Assumption, CaseResult, Kind, MethodResult, Side};
use ohl_foundation_calc::{Input, Results, calculate};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::loads::{CaseLoads, Foot, FootLoad, SupportLoads};

/// Four upright piles 0.7 m off the middle.
const PILED: &str = r#"
    id = "piled"
    [footing]
    length = "2 m"
    width = "2 m"
    pad_height = "0.6 m"
    chimney_width = "0.6 m"
    depth = "1.6 m"
    above_ground = "0.3 m"
    contact = "cast_against_ground"
    [[footing.pile]]
    at = [["0.7 m", "0.7 m"], ["-0.7 m", "0.7 m"], ["-0.7 m", "-0.7 m"], ["0.7 m", "-0.7 m"]]
    length = "8 m"
    bond_length = "6 m"
    diameter = "150 mm"
    bar_area = "800 mm2"
    bar_yield = "500 MPa"
    elasticity = "200 GPa"
    [concrete]
    density = "2400 kg/m3"
"#;

const SAND: &str = r#"
    id = "sand"
    origin = "test"
    slope = "0 deg"
    [site_check]
    by = "A geologist (invented)"
    date = "2026-12-22"
    [water]
    none_down_to = "20 m"
    [[layer]]
    name = "Sand"
    weight = "20 kN/m3"
    friction_angle = "35 deg"
    subgrade_constant = "25 MN/m3"
    bond_strength = "100 kPa"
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
                stands: None,
                case: format!("case {k}"),
                solve: String::new(),
                clause: String::new(),
                own_factor: None,
                feet: feet
                    .iter()
                    .map(|force| FootLoad {
                        force: *force,
                        moment: [0.0; 3],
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

fn method<'a>(r: &'a Results, foot: usize, id: &str) -> &'a MethodResult {
    r.feet[foot].methods.iter().find(|m| m.id == id).unwrap()
}

fn of<'a>(r: &'a Results, foot: usize, id: &str) -> &'a CaseResult {
    &method(r, foot, id).cases[0]
}

fn near(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs(), "{a} is not {b}");
}

/// The same force on every foot.
fn all(force: [f64; 3]) -> [[f64; 3]; 4] {
    [force; 4]
}

// 2.868 m³ of concrete and 3.64 m² × 1 m of ground on the pad.
const WEIGHT: f64 = 2.868 * 2400.0 * 9.80665 + 72_800.0;

/// The same ground, the water at the surface or not known.
fn wet(ground: &str) -> [String; 2] {
    let w = "    [water]\n    none_down_to = \"20 m\"\n";
    assert!(ground.contains(w));
    [
        ground.replace(w, "    [water]\n    depth = \"0 m\"\n"),
        ground.replace(w, ""),
    ]
}

/// What hangs on the piles is the footing's full weight once the water is
/// low: high water, or water not known, makes no push smaller.
#[test]
fn high_water_takes_nothing_off_the_push_on_the_piles() {
    let push = [all([0.0, 40e3, -400e3])];
    let not_counted = PILED.replace(
        "    [[footing.pile]]",
        "    pad_carries = false\n    [[footing.pile]]",
    );
    let dry = run(&not_counted, SAND, &push);
    // By hand: a quarter each, and the moment over two rows 1.4 m apart.
    let most = (400e3 + WEIGHT) / 4.0 + 40e3 * 1.9 / 2.8;
    near(of(&dry, 0, "pile-bond").value("N").unwrap(), most, 1e-5);
    for ground in wet(SAND) {
        for id in ["pile-bond", "pile-steel"] {
            let r = run(&not_counted, &ground, &push);
            let c = of(&r, 0, id);
            near(c.value("N").unwrap(), most, 1e-5);
            assert!(
                c.notes
                    .iter()
                    .any(|n| n.contains("groundwater down at the underside"))
            );
            // With the pad on its bed too, and what the piles hold alone.
            let (r, dry) = (run(PILED, &ground, &push), run(PILED, SAND, &push));
            let (c, d) = (of(&r, 0, id), of(&dry, 0, id));
            assert!(c.ratio.unwrap() >= d.ratio.unwrap() * (1.0 - 1e-6));
            let alone = |c: &CaseResult| {
                let v = c.values.iter().find(|v| v.name.contains("carries nothing"));
                v.unwrap().value
            };
            near(alone(c), alone(d), 1e-5);
        }
        // Pulled, the highest water is the worse one: 1 m³ of water a m³.
        let pull = [all([0.0, 0.0, 600e3])];
        let r = run(PILED, &ground, &pull);
        let c = of(&r, 0, "pile-bond");
        assert!(c.value("N").unwrap() > (600e3 - WEIGHT) / 4.0 + 1e3);
        assert!(!c.notes.iter().any(|n| n.contains("groundwater down")));
    }
}

// 100 kPa on 6 m of a hole 150 mm wide.
const BOND: f64 = 100e3 * std::f64::consts::PI * 0.15 * 6.0;

#[test]
fn a_pull_hangs_on_the_piles() {
    let r = run(PILED, SAND, &[all([0.0, 0.0, 600e3])]);
    let ids: Vec<&str> = r.feet[0].methods.iter().map(|m| m.id).collect();
    assert_eq!(
        ids,
        [
            "pile-bond",
            "pile-steel",
            "pile-buckling",
            "pile-bending",
            "pile-uplift",
            "footing-bearing",
            "footing-sliding",
            "footing-movement"
        ]
    );
    let each = (600e3 - WEIGHT) / 4.0;
    let c = of(&r, 0, "pile-bond");
    near(c.value("N").unwrap(), each, 1e-5);
    near(c.ratio.unwrap(), each / BOND, 1e-5);
    // 2 m of free bar and half of 6 m: 160 MN over 5 m.
    near(c.value("s").unwrap(), -each / 32e6, 1e-5);
    near(of(&r, 0, "pile-steel").ratio.unwrap(), each / 400e3, 1e-5);
    // The block of ground is far heavier than the piles hold: 1.55 m wide,
    // 5.55 m at its top.
    let up = method(&r, 0, "pile-uplift");
    let block = up.inputs.iter().find(|v| v.symbol == "W_b").unwrap().value;
    let (a, b) = (1.55f64.powi(2), 5.55f64.powi(2));
    near(block, 20e3 * 8.0 / 3.0 * (a + b + 1.55 * 5.55), 1e-9);
    near(up.cases[0].value("Q_u").unwrap(), WEIGHT + 4.0 * BOND, 1e-9);
    near(
        up.cases[0].ratio.unwrap(),
        600e3 / (WEIGHT + 4.0 * BOND),
        1e-9,
    );
    // Nothing presses on the ground.
    assert_eq!(of(&r, 0, "footing-bearing").ratio, Some(0.0));
    assert_eq!(of(&r, 0, "footing-sliding").ratio, Some(0.0));
}

#[test]
fn a_push_is_shared_by_stiffness_and_each_held_alone() {
    let r = run(PILED, SAND, &[all([0.0, 40e3, -800e3])]);
    let down = 800e3 + WEIGHT;
    // The pad 25 MN/m³ × 4 m², the piles 4 × 32 MN/m; 40 kN 1.9 m up.
    let (pad, piles) = (100e6, 128e6);
    let turn = 40e3 * 1.9 / (25e6 * 2.0 * 8.0 / 12.0 + piles * 0.49);
    let settles = down / (pad + piles);
    let most = 32e6 * (settles + 0.7 * turn);
    let c = of(&r, 0, "pile-bond");
    near(c.value("N").unwrap(), most, 1e-5);
    near(c.value("N_b").unwrap(), pad * settles, 1e-5);
    near(c.value("w").unwrap(), settles, 1e-5);
    near(c.ratio.unwrap(), most / BOND, 1e-5);
    let alone = down / 4.0 + 40e3 * 1.9 / 2.8;
    let beside = c.values.iter().find(|v| v.name.contains("carries nothing"));
    near(beside.unwrap().value, alone / BOND, 1e-5);
    assert!(
        c.notes
            .iter()
            .any(|n| n.contains("40.0 kN of the horizontal force are not held along")),
        "{:?}",
        c.notes
    );
    // Upright piles leave the horizontal force to the base, which has only
    // the pad's share to hold it.
    near(c.value("H_b").unwrap(), 40e3, 1e-5);
    let steel = of(&r, 0, "pile-steel");
    assert!(
        (steel.notes.iter()).any(|n| n.contains("the rest bends them")),
        "{:?}",
        steel.notes
    );
    let slides = of(&r, 0, "footing-sliding");
    near(slides.value("N").unwrap(), pad * settles, 1e-5);
    near(
        slides.ratio.unwrap(),
        40e3 / (pad * settles * 35f64.to_radians().tan()),
        1e-5,
    );
    let bears = of(&r, 0, "footing-bearing");
    near(bears.value("N").unwrap(), pad * settles, 1e-5);
    let off = 25e6 * 2.0 * 8.0 / 12.0 * turn / (pad * settles);
    near(bears.value("e_y/l").unwrap(), off / 2.0, 1e-5);
}

/// A pad on upright piles that presses with less than the horizontal force on
/// it: the ground carries nothing of a load that slants so much, and that is
/// said with its numbers, as is what helps; and each of that does help.
#[test]
fn a_pad_that_presses_lightly_says_why_the_ground_carries_nothing() {
    let soft = SAND.replace("25 MN/m3", "5 MN/m3");
    let push = [all([30e3, 0.0, -20e3])];
    let r = run(PILED, &soft, &push);
    let c = of(&r, 2, "footing-bearing");
    assert!(c.no_resistance);
    // The pad's share of the push down, 20 of 148 MN/m.
    let down = (20e3 + WEIGHT) * 20.0 / 148.0;
    near(c.value("N").unwrap(), down, 1e-5);
    let says = format!("presses on the ground with {:.1} kN only", down / 1e3);
    let note = (c.notes.iter().find(|n| n.contains(&says))).unwrap_or_else(|| panic!("{c:?}"));
    for what in ["30.0 kN", "safe side", "raked piles", "deeper", "larger"] {
        assert!(note.contains(what), "{note}");
    }
    let (at, both) = (
        "at = [[\"0.7 m\", \"0.7 m\"], [\"-0.7 m\", \"0.7 m\"], [\"-0.7 m\", \"-0.7 m\"], [\"0.7 m\", \
         \"-0.7 m\"]]",
        PILED.split("[[footing.pile]]").nth(1).unwrap(),
    );
    let (one, rest) = both.split_once("[concrete]").unwrap();
    let raked = |side: &str, way: &str| {
        let ends = format!("at = [[\"{side}0.7 m\", \"0.7 m\"], [\"{side}0.7 m\", \"-0.7 m\"]]");
        let towards = format!("{ends}\n    rake = \"15 deg\"\n    towards = \"{way}90 deg\"");
        assert!(one.contains(at));
        format!("[[footing.pile]]{}", one.replace(at, &towards))
    };
    let raked = format!(
        "{}{}{}[concrete]{rest}",
        PILED.split("[[footing.pile]]").next().unwrap(),
        raked("", ""),
        raked("-", "-"),
    );
    let deeper = PILED.replace("depth = \"1.6 m\"", "depth = \"2.6 m\"");
    let larger = PILED
        .replace("length = \"2 m\"", "length = \"3 m\"")
        .replace("width = \"2 m\"", "width = \"3 m\"");
    for (name, pad) in [("raked", raked), ("deeper", deeper), ("larger", larger)] {
        let r = run(&pad, &soft, &push);
        let c = of(&r, 2, "footing-bearing");
        assert!(!c.no_resistance && c.open.is_none(), "{name}: {c:?}");
        assert!(!c.notes.iter().any(|n| n.contains("slants")), "{name}");
    }
}

/// Piles raked outwards are mirrored from leg to leg: loads mirrored give
/// the same forces; the same way round they do not. Leaning one way, they
/// have the most on a base that holds.
#[test]
fn raked_piles_point_away_from_the_structure_under_every_leg() {
    let raked = PILED.replace(
        "    length = \"8 m\"",
        "    rake = \"15 deg\"\n    towards = \"45 deg\"\n    length = \"8 m\"",
    );
    let out = |x: f64, y: f64| [30e3 * x, 20e3 * y, -500e3];
    let r = run(
        &raked,
        SAND,
        &[
            [
                out(-1.0, -1.0),
                out(1.0, -1.0),
                out(1.0, 1.0),
                out(-1.0, 1.0),
            ],
            all([30e3, 20e3, -500e3]),
        ],
    );
    let ratio = |foot: usize, case: usize| method(&r, foot, "pile-bond").cases[case].ratio.unwrap();
    for k in 1..4 {
        near(ratio(k, 0), ratio(0, 0), 1e-6);
    }
    near(ratio(2, 1), ratio(2, 0), 1e-6);
    let value = |foot: usize, symbol: &str| {
        let c = &method(&r, foot, "footing-sliding").cases[1];
        c.value(symbol).unwrap()
    };
    // Inwards the piles pull the pad onto the ground, outwards they carry.
    assert!(value(0, "N") > value(2, "N") + 50e3);
}

#[test]
fn the_ground_the_piles_stand_in_can_be_the_weaker() {
    let short = PILED
        .replace("length = \"8 m\"", "length = \"3 m\"")
        .replace("bond_length = \"6 m\"", "bond_length = \"2.5 m\"");
    let strong = SAND.replace("100 kPa", "300 kPa");
    let holds = |ground: &str| {
        let r = run(&short, ground, &[all([0.0, 0.0, 300e3])]);
        let c = of(&r, 0, "pile-uplift").clone();
        (c.value("Q_u").unwrap() - WEIGHT, r)
    };
    // 1.55 m wide, 3.05 m at the top, 3 m high.
    let (sand, r) = holds(&strong);
    let opens = 1.55f64.powi(2) + 3.05f64.powi(2) + 1.55 * 3.05;
    near(sand, 20e3 * opens, 1e-6);
    // The structure as a whole takes the same per foot: 1.2 MN of pull with
    // no push anywhere cannot tip it.
    let whole = r.whole.unwrap();
    near(whole.inputs[0].value, sand + WEIGHT, 1e-9);
    // Clay: 60 kPa on 4 × 1.55 m × 3 m of upright sides, and the weight
    // between them (equation 5-16).
    let clay = strong.replace(
        "friction_angle = \"35 deg\"",
        "undrained_strength = \"60 kPa\"",
    );
    let (clay, _) = holds(&clay);
    near(
        clay,
        60e3 * 4.0 * 1.55 * 3.0 + 20e3 * 1.55f64.powi(2) * 3.0,
        1e-6,
    );
    // Next to other footings the block does not open.
    let wide = PILED.replace("length = \"8 m\"", "length = \"12 m\"");
    let r = run(&wide, SAND, &[all([0.0, 0.0, 300e3])]);
    let up = method(&r, 0, "pile-uplift");
    let block = up.inputs.iter().find(|v| v.symbol == "W_b").unwrap().value;
    near(block, 20e3 * 1.55f64.powi(2) * 12.0, 1e-9);
    assert!(
        up.assumptions
            .iter()
            .any(|a| a.text.contains("count twice"))
    );
}

#[test]
fn what_is_missing_or_not_held_is_said() {
    let load = [all([0.0, 40e3, -800e3])];
    // No bond given: no answer; a load test instead of it.
    let without = SAND.replace("    bond_strength = \"100 kPa\"\n", "");
    let r = run(PILED, &without, &load);
    let m = method(&r, 0, "pile-bond");
    assert!(
        m.cases.is_empty() && m.missing[0].contains("no bond strength"),
        "{:?}",
        m.missing
    );
    let tested = PILED.replace(
        "    [concrete]",
        "    tested = { pull = \"250 kN\", push = \"300 kN\", stiffness = \"32000 kN/m\", \
         origin = \"test\" }\n    [concrete]",
    );
    let r = run(&tested, &without, &load);
    let given = run(PILED, SAND, &load);
    near(
        of(&r, 0, "pile-bond").ratio.unwrap() * 300e3,
        of(&given, 0, "pile-bond").ratio.unwrap() * BOND,
        1e-5,
    );
    // No subgrade modulus: the piles take it all, the pad's part is not
    // known.
    let soft = SAND.replace("    subgrade_constant = \"25 MN/m3\"\n", "");
    let r = run(PILED, &soft, &load);
    let c = of(&r, 0, "pile-bond");
    near(
        c.ratio.unwrap(),
        ((800e3 + WEIGHT) / 4.0 + 76e3 / 2.8) / BOND,
        1e-5,
    );
    assert!(method(&r, 0, "footing-bearing").missing[0].contains("subgrade modulus"));
    // A pad that is not counted on: the piles hold the same, nothing of the
    // pad's is missing, and its horizontal force is not held by upright ones.
    let not_counted = PILED.replace(
        "    [[footing.pile]]",
        "    pad_carries = false\n    [[footing.pile]]",
    );
    let r = run(&not_counted, SAND, &load);
    near(
        of(&r, 0, "pile-bond").ratio.unwrap(),
        c.ratio.unwrap(),
        1e-6,
    );
    assert_eq!(of(&r, 0, "footing-bearing").ratio, Some(0.0));
    let slides = of(&r, 0, "footing-sliding");
    assert_eq!(slides.ratio, Some(0.0));
    assert!(
        slides
            .notes
            .iter()
            .any(|n| n.contains("piles hold the horizontal force"))
    );
    // Settling ground is no harmless thing: it drags the piles down.
    for r in [&r, &run(PILED, SAND, &load)] {
        for id in ["pile-bond", "pile-steel"] {
            let said = &method(r, 0, id).assumptions;
            assert!(said.iter().all(|a| !a.text.contains("no harm")));
            let drags = said.iter().find(|a| a.text.contains("drags them down"));
            assert_eq!(drags.map(|a| a.side), Some(Side::NotSafe));
        }
    }
    // One pile in the middle holds no moment when the leg pulls.
    let one = PILED.replace(
        "at = [[\"0.7 m\", \"0.7 m\"], [\"-0.7 m\", \"0.7 m\"], [\"-0.7 m\", \"-0.7 m\"], \
         [\"0.7 m\", \"-0.7 m\"]]",
        "at = [[\"0 m\", \"0 m\"]]",
    );
    let r = run(&one, &soft, &[all([0.0, 40e3, 200e3])]);
    let c = of(&r, 0, "pile-bond");
    assert!(c.ratio.is_none() && c.open.as_ref().unwrap().contains("holds no moment"));
}

/// Long piles on springs that are the same all the way down and never
/// yield, pulled so that no push bends them further: Hetényi's endless beam.
#[test]
fn piles_bend_as_the_exact_beam() {
    let hinged = PILED.replace("    [concrete]", "    head = \"hinged\"\n    [concrete]");
    let bare = SAND.replace("    friction_angle = \"35 deg\"\n", "");
    let pull = [all([0.0, 40e3, 600e3])];
    // The bar alone: 800 mm².
    let d = (4.0 * 800e-6 / std::f64::consts::PI).sqrt();
    let ei = 200e9 * std::f64::consts::PI / 64.0 * d.powi(4);
    let carries = 500e6 * std::f64::consts::PI / 32.0 * d.powi(3);
    let k = 25e6 * std::f64::consts::PI / 4.0 * 0.15;
    let b = (k / (4.0 * ei)).powf(0.25);
    let (each, m) = ((600e3 - WEIGHT) / 4.0, 40e3 * 1.9);
    // Heads that turn freely: 10 kN on each, H/β e^(−π/4) sin(π/4).
    let r = run(&hinged, &bare, &pull);
    let c = of(&r, 0, "pile-bending");
    let quarter = std::f64::consts::FRAC_PI_4;
    let most = 10e3 / b * (-quarter).exp() * quarter.sin();
    near(c.value("M").unwrap(), most, 1e-4);
    near(c.value("z_M").unwrap(), quarter / b, 1e-2);
    near(c.value("V").unwrap(), 10e3, 1e-5);
    near(c.value("u").unwrap(), 2.0 * 10e3 * b / k, 1e-4);
    let n = each + m / 2.8;
    near(c.value("N").unwrap(), n, 1e-5);
    near(c.ratio.unwrap(), n / 400e3 + most / carries, 1e-4);
    // Heads that turn with the pad: two equations, its shift and its turn.
    let (uu, ul, ll) = (4.0 * ei * b.powi(3), -2.0 * ei * b * b, 2.0 * ei * b);
    let stiff = ll + 32e6 * 0.49;
    let det = uu * stiff - ul * ul;
    let (h, m) = (10e3, m / 4.0);
    let (u, turn) = ((h * stiff - m * ul) / det, (uu * m - ul * h) / det);
    let at_head = (ul * u + ll * turn).abs();
    let fixed = hinged.replace("\"hinged\"", "\"fixed\"");
    let r = run(&fixed, &bare, &pull);
    let c = of(&r, 0, "pile-bending");
    near(c.value("M").unwrap(), at_head, 1e-4);
    near(c.value("u").unwrap(), u, 1e-4);
    near(
        c.ratio.unwrap(),
        (each + 32e6 * 0.7 * turn) / 400e3 + at_head / carries,
        1e-4,
    );
    // Not said how: the worse, here the heads that are held.
    let r = run(PILED, &bare, &pull);
    let both = of(&r, 0, "pile-bending");
    assert!(at_head > most);
    assert_eq!(both.ratio, c.ratio);
    assert!(
        both.notes
            .iter()
            .any(|n| n.contains("cannot turn in the pad"))
    );
}

/// `head` said of the piles of `PILED`.
fn heads(head: &str) -> String {
    PILED.replace("    [concrete]", &format!("    {head}\n    [concrete]"))
}

/// The bar alone in springs that are the same all the way down: 2 √(E I E_s),
/// half of it where the heads turn freely and go aside with the pad, less what
/// is taken off, and the column curve, by hand.
#[test]
fn a_thin_pile_buckles_in_the_ground() {
    let d = (4.0 * 800e-6 / std::f64::consts::PI).sqrt();
    let ei = 200e9 * std::f64::consts::PI / 64.0 * d.powi(4);
    let of_ground = |k: f64| 2.0 * (ei * k * std::f64::consts::PI / 4.0 * 0.15).sqrt();
    let carries = |critical: f64| {
        if critical > 200e3 {
            400e3 * (1.0 - 400e3 / (4.0 * critical))
        } else {
            critical
        }
    };
    for (modulus, held) in [("25", of_ground(25e6)), ("2", of_ground(2e6))] {
        let ground = SAND.replace("25 MN/m3", &format!("{modulus} MN/m3"));
        let ratio = |head: &str| {
            let r = run(&heads(head), &ground, &[all([0.0, 0.0, -500e3])]);
            let (buckles, steel) = (of(&r, 0, "pile-buckling"), of(&r, 0, "pile-steel"));
            let n = steel.value("N").unwrap();
            near(steel.ratio.unwrap(), n / 400e3, 1e-9);
            // The steel under axial force and bending has no more either.
            let bends = of(&r, 0, "pile-bending");
            let ratio = buckles.ratio.unwrap();
            assert!(bends.no_resistance || bends.ratio.unwrap() >= 0.999 * ratio);
            (ratio, n)
        };
        for (head, critical) in [
            ("head = \"fixed\"", held),
            ("head = \"hinged\"", held / 2.0),
            ("", held / 2.0),
        ] {
            let (ratio, n) = ratio(head);
            let [low, high] = [1.0, 0.985].map(|share| n / carries(share * critical));
            assert!(
                (low..high).contains(&ratio),
                "{head}: {ratio}, {low} {high}"
            );
        }
        // Pulled it does not buckle.
        let r = run(PILED, &ground, &[all([0.0, 0.0, 500e3])]);
        assert_eq!(
            of(&r, 0, "pile-buckling").ratio,
            of(&r, 0, "pile-steel").ratio
        );
    }
    let r = run(
        PILED,
        &SAND.replace("    subgrade_constant = \"25 MN/m3\"\n", ""),
        &[all([0.0; 3])],
    );
    assert!(method(&r, 0, "pile-buckling").missing[0].contains("subgrade modulus"));
}

/// One pile whose head turns freely does not hold a pad that nothing else
/// holds, and that is said; a head that cannot turn does.
#[test]
fn one_pile_that_turns_in_the_pad_does_not_hold_it() {
    let one = |head: &str| {
        let mut pad = heads(head).replace(
            "    [[footing.pile]]",
            "    pad_carries = false\n    [[footing.pile]]",
        );
        let (a, b) = (
            pad.find("    at = ").unwrap(),
            pad.find("    length = \"8 m\"").unwrap(),
        );
        pad.replace_range(a..b, "    at = [[\"0 m\", \"0 m\"]]\n");
        let r = run(&pad, SAND, &[all([0.0, 0.0, -20e3])]);
        of(&r, 0, "pile-buckling").clone()
    };
    for turns in ["", "head = \"hinged\""] {
        let c = one(turns);
        assert!(c.no_resistance, "{c:?}");
        assert!(c.notes.iter().any(|n| n.contains("do not hold the pad")));
    }
    let c = one("head = \"fixed\"");
    assert!(!c.no_resistance && c.ratio.unwrap() > 0.0);
}

/// A soft layer between firm ones counts thicker than given, half a metre
/// where nobody said how near its borders are known.
#[test]
fn how_near_the_borders_are_known_counts() {
    let ground = |more: &str| {
        let layer = |name: &str, to: &str, k: &str| {
            format!(
                "[[layer]]\nname = \"{name}\"\n{to}\nweight = \"20 kN/m3\"\nfriction_angle = \
                 \"35 deg\"\nsubgrade_constant = \"{k} MN/m3\"\nbond_strength = \"100 kPa\"\n"
            )
        };
        let head = SAND.split("    [[layer]]").next().unwrap();
        format!("{more}\n{head}")
            + &layer("Sand", "to = \"4 m\"", "25")
            + &layer("Clay", "to = \"4.4 m\"", "1")
            + &layer("Gravel", "", "25")
    };
    let push = |more: &str| {
        let piles = heads("head = \"fixed\"");
        let r = run(&piles, &ground(more), &[all([0.0, 0.0, -300e3])]);
        let m = method(&r, 0, "pile-buckling");
        let at = m.inputs.iter().find(|v| v.symbol == "P_cr").unwrap().value;
        (at, m.assumptions.clone())
    };
    let [none, half, whole] = ["0 m", "0.5 m", "1 m"].map(|m| {
        push(&format!(
            "borders_within = {{ value = \"{m}\", origin = \"report\" }}"
        ))
    });
    assert!(none.0 > 1.1 * half.0 && half.0 > 1.01 * whole.0);
    assert_eq!(push("").0, half.0);
    let says = |of: &[Assumption], side: Side, what: &str| {
        of.iter().any(|a| a.side == side && a.text.contains(what))
    };
    assert!(says(&none.1, Side::NotSafe, "exactly as given"));
    assert!(says(&whole.1, Side::Safe, "up to 1 m above and below"));
}

#[test]
fn a_push_bends_piles_further_and_missing_values_are_named() {
    let load = |down: f64| [all([0.0, 20e3, down])];
    let cased = PILED.replace(
        "    [concrete]",
        "    casing = { diameter = \"120 mm\", wall = \"8 mm\", length = \"4 m\", \
         yield = \"240 MPa\" }\n    [concrete]",
    );
    let alone = cased.replace(
        "    [[footing.pile]]",
        "    pad_carries = false\n    [[footing.pile]]",
    );
    // How far the pad goes aside on heads that turn freely.
    let hinged = alone.replace("    [concrete]", "    head = \"hinged\"\n    [concrete]");
    let shift = |down: f64| {
        let r = run(&hinged, SAND, &load(down));
        of(&r, 0, "pile-bending").value("u").unwrap()
    };
    let (little, much) = (shift(-1.0), shift(-500e3));
    assert!(much > 1.05 * little, "{little} {much}");
    // Ground that gives way beside them.
    let r = run(&alone, SAND, &[all([0.0, 900e3, -10e3])]);
    let c = of(&r, 0, "pile-bending");
    assert!(c.no_resistance && c.notes.iter().any(|n| n.contains("gives way")));
    // The bed under the pad takes a part; without it the piles' ratio is
    // the one above.
    let r = run(&cased, SAND, &load(-500e3));
    let c = of(&r, 0, "pile-bending");
    let v = c.values.iter().find(|v| v.name.contains("carries nothing"));
    let r = run(&alone, SAND, &load(-500e3));
    near(
        v.unwrap().value,
        of(&r, 0, "pile-bending").ratio.unwrap(),
        1e-6,
    );
    // Sliding on the base is a comparison now, no way to fail of its own.
    assert_eq!(method(&r, 0, "footing-sliding").kind, Kind::Comparison);
    for (from, to, what) in [
        (
            "    subgrade_constant = \"25 MN/m3\"\n",
            "",
            "subgrade modulus",
        ),
        ("    weight = \"20 kN/m3\"\n", "", "weight"),
    ] {
        assert!(SAND.contains(from));
        let r = run(PILED, &SAND.replace(from, to), &load(-500e3));
        let m = method(&r, 0, "pile-bending");
        assert!(m.missing[0].contains(what), "{:?}", m.missing);
    }
}

/// The ground counts down to the toes of the piles, not to once the pad's
/// width below it: said by the deepest, of layers as they are typed and of
/// boreholes; no number changes with that.
#[test]
fn ground_nobody_looked_at_is_said_down_to_the_toes() {
    let load = [all([10e3, 0.0, -500e3])];
    let says = |r: &Results| {
        let note = |n: &&String| n.contains("a weaker one can lie below");
        r.notes.iter().find(note).cloned().unwrap_or_default()
    };
    let to = |to: &str| SAND.replace("name = \"Sand\"", &format!("name = \"Sand\"\n{to}"));
    let open = run(PILED, SAND, &load);
    // 1.6 m and 8 m.
    let toes = "down to 9.6 m, where a pile ends";
    let note = says(&open);
    assert!(
        note.contains(toes) && note.contains("is not given"),
        "{note}"
    );
    // (Enough for the pad, which counts 3.6 m deep.)
    let short = run(PILED, &to("to = \"9 m\""), &load);
    let note = says(&short);
    assert!(
        note.contains(toes) && note.contains("given down to 9.0 m"),
        "{note}"
    );
    let enough = run(PILED, &to("to = \"9.6 m\""), &load);
    assert_eq!(says(&enough), "");
    assert!(open.feet == short.feet && open.feet == enough.feet);
    // A row that leans ends less deep, and the deepest counts.
    let leans = PILED.replace(
        "length = \"8 m\"",
        "length = \"8 m\"\nrake = \"20 deg\"\ntowards = \"45 deg\"",
    );
    let note = says(&run(&leans, SAND, &load));
    assert!(note.contains("down to 9.1 m"), "{note}");
    for (end, says_so) in [(6.0, true), (9.5, true), (9.7, false)] {
        let holes = SAND
            .replace("slope = \"0 deg\"\n", "")
            .replace("none_down_to = \"20 m\"", "")
            + &format!(
                "[[borehole]]\nname = \"B\"\nat = [0.0, 0.0]\nno_water_to = \"20 m\"\nlayer = [{{ \
             name = \"Sand\", to = \"{end} m\" }}]"
            );
        let note = says(&run(PILED, &holes, &load));
        assert_eq!(!note.is_empty(), says_so, "{end}: {note}");
        assert!(
            !says_so || note.contains(&format!("a borehole ends {end:.1} m deep")),
            "{note}"
        );
        assert!(!says_so || note.contains(toes), "{note}");
    }
}

/// One pile under each leg, 0.5 m out of the middle and raked away from the
/// structure to its side.
const RAKED: &str = r#"
    id = "raked"
    [footing]
    length = "2 m"
    width = "2 m"
    pad_height = "0.6 m"
    chimney_width = "0.6 m"
    depth = "1.6 m"
    above_ground = "0.3 m"
    contact = "cast_against_ground"
    [[footing.pile]]
    at = [["0.5 m", "0 m"]]
    rake = "20 deg"
    towards = "90 deg"
    length = "8 m"
    bond_length = "6 m"
    diameter = "150 mm"
    bar_area = "800 mm2"
    bar_yield = "500 MPa"
    elasticity = "200 GPa"
    [concrete]
    density = "2400 kg/m3"
"#;

/// Clay with 50 kPa of bond over gravel with 200 kPa; `clay`, `surface`: more
/// of the one and of the ground.
fn clay_over_gravel(surface: &str, clay: &str) -> String {
    format!(
        r#"
        id = "G"
        origin = "test"
        {surface}
        [[layer]]
        name = "Clay"
        {clay}
        weight = "18 kN/m3"
        friction_angle = "24 deg"
        subgrade_constant = "5 MN/m3"
        bond_strength = "50 kPa"
        [[layer]]
        name = "Gravel"
        weight = "20 kN/m3"
        friction_angle = "35 deg"
        subgrade_constant = "25 MN/m3"
        bond_strength = "200 kPa"
        "#
    )
}

/// What the ground holds on a pile of foot `k`, N.
fn bond(r: &Results, k: usize) -> f64 {
    let all = &method(r, k, "pile-bond").inputs;
    let of = all
        .iter()
        .find(|v| v.name.ends_with("the ground holds, pulled"));
    of.unwrap_or_else(|| panic!("{:?}", method(r, k, "pile-bond").missing))
        .value
}

/// The same by hand: the clay down to where the axis meets its underside, `to`
/// along it from the head.
fn by_hand(to: f64) -> f64 {
    std::f64::consts::PI * 0.15 * (50e3 * (to - 2.0) + 200e3 * (8.0 - to))
}

/// Layers as deep below a surface that falls 1 in 5 to the right. A pile raked
/// downhill gets less deep into them: its bond by hand along its axis. One raked
/// uphill gets deeper, and that below the foot counts.
#[test]
fn a_raked_pile_on_a_slope_is_held_by_the_ground_along_it() {
    let (sin, cos) = 20f64.to_radians().sin_cos();
    let load = [all([0.0, 0.0, -300e3])];
    let deg = 0.2f64.atan().to_degrees();
    let slope = format!("slope = \"{deg} deg\"");
    let way = format!("{slope}\nslope_direction = \"90 deg\"");
    let run = |surface: &str| run(RAKED, &clay_over_gravel(surface, "to = \"4 m\""), &load);
    let level = run("slope = \"0 deg\"");
    let falls = run(&way);
    // 1.6 + s cos − 0.2 (0.5 + s sin) = 4.
    let downhill = by_hand((2.4 + 0.2 * 0.5) / (cos - 0.2 * sin));
    let below = by_hand(2.4 / cos);
    assert!(downhill < 0.99 * below);
    for (foot, is) in [(0, below), (1, downhill), (2, downhill), (3, below)] {
        near(bond(&level, foot), below, 1e-9);
        near(bond(&falls, foot), is, 1e-9);
    }
    let m = method(&falls, 1, "pile-bond");
    let other = m.inputs.iter().find(|v| v.symbol == "R_g,0").unwrap();
    near(other.value, below, 1e-9);
    assert!((m.assumptions.iter()).any(|a| a.text.contains("along its own axis")));
    // It falls to a way nobody gave: the worst for each.
    let open = run(&slope);
    (0..4).for_each(|k| near(bond(&open, k), downhill, 1e-9));
}

/// An underside that falls by itself, and the same between two boreholes: by
/// hand, between boreholes no more than that and at most a step less.
#[test]
fn a_raked_pile_goes_through_the_layers_it_meets() {
    let (sin, cos) = 20f64.to_radians().sin_cos();
    let load = [all([0.0, 0.0, -300e3])];
    let deg = 0.1f64.atan().to_degrees();
    let falls = format!("to = \"5 m\"\nslope = \"{deg} deg\"\nslope_direction = \"90 deg\"");
    let planes = run(RAKED, &clay_over_gravel("slope = \"0 deg\"", &falls), &load);
    let hole = |x: f64, clay: f64| {
        format!(
            "[[borehole]]\nname = \"at {x}\"\nat = [{x:?}, 0.0]\nno_water_to = \"20 m\"\nlayer = [{{ \
             name = \"Clay\", to = \"{clay} m\" }}, {{ name = \"Gravel\", to = \"20 m\" }}]\n"
        )
    };
    let ground = clay_over_gravel("", "") + &hole(-20.0, 3.0) + &hole(20.0, 7.0);
    let holes = run(RAKED, &ground, &load);
    // On the right 1.6 + s cos = 5 + 0.1 (3.5 + s sin); on the left the clay
    // gets thinner the way the pile goes, and that below the foot counts.
    let right = by_hand((3.4 + 0.35) / (cos - 0.1 * sin));
    let left = by_hand((3.4 - 0.3) / cos);
    for (foot, is) in [(1, right), (3, left)] {
        near(bond(&planes, foot), is, 1e-9);
        let found = bond(&holes, foot);
        assert!(
            found < is * (1.0 + 1e-9) && found > 0.95 * is,
            "{found} {is}"
        );
    }
    // Clay without a bond strength, met by the pile alone: no answer, as where
    // it lies below the foot. (The bond length begins 3.48 m deep.)
    let falls = falls.replace("5 m", "3.3 m");
    let ground = clay_over_gravel("slope = \"0 deg\"", &falls);
    let none = ground.replacen("bond_strength = \"50 kPa\"", "", 1);
    let r = run(RAKED, &none, &load);
    let missing = |k: usize| method(&r, k, "pile-bond").missing.join("");
    assert!(
        missing(1).contains("bond strength on a micropile"),
        "{}",
        missing(1)
    );
}

/// Four upright piles as far to the right as each other, over clay whose
/// underside falls 1 in 2: they bend as in level ground with the clay of where
/// they stand, and never better than in that below the foot's middle.
#[test]
fn upright_piles_bend_in_the_ground_where_they_stand() {
    let aside = PILED.replace(
        "[[\"0.7 m\", \"0.7 m\"], [\"-0.7 m\", \"0.7 m\"], [\"-0.7 m\", \"-0.7 m\"], [\"0.7 m\", \"-0.7 m\"]]",
        "[[\"0.7 m\", \"0.7 m\"], [\"0.7 m\", \"-0.7 m\"], [\"0.7 m\", \"0.2 m\"], [\"0.7 m\", \"-0.2 m\"]]",
    );
    assert_ne!(aside, PILED);
    let load = [all([-15e3, 3e3, 100e3])];
    let ratio = |clay: &str| {
        let ground = clay_over_gravel("slope = \"0 deg\"", clay);
        of(&run(&aside, &ground, &load), 1, "pile-bending")
            .ratio
            .unwrap()
    };
    let level = |to: f64| ratio(&format!("to = \"{to} m\""));
    let deg = 0.5f64.atan().to_degrees();
    let falls = |to: f64, way: f64| {
        ratio(&format!(
            "to = \"{to} m\"\nslope = \"{deg} deg\"\nslope_direction = \"{way} deg\""
        ))
    };
    // The foot on the right at x = 3 m, its piles at 3.7 m.
    let [below, thicker, thinner] = [2.5, 2.85, 2.15].map(level);
    assert!(thicker > 1.01 * below && below > 1.01 * thinner);
    near(falls(1.0, 90.0), thicker, 1e-7);
    near(falls(4.0, 270.0), below, 1e-7);
}

/// Firm ground over soft clay that a raked pile reaches, and one below the
/// foot's middle would not: the lower push counts, near that of even ground as
/// soft.
#[test]
fn a_raked_pile_buckles_in_the_softest_ground_it_meets() {
    let ground = |surface: &str, firm: &str| {
        clay_over_gravel(surface, firm)
            .replace("\"5 MN/m3\"", "\"firm\"")
            .replace("\"25 MN/m3\"", "\"5 MN/m3\"")
            .replace("\"firm\"", "\"25 MN/m3\"")
    };
    let raked = RAKED
        .replace(
            "[[\"0.5 m\", \"0 m\"]]",
            "[[\"0.7 m\", \"0.7 m\"], [\"-0.7 m\", \"0.7 m\"], [\"-0.7 m\", \"-0.7 m\"], [\"0.7 m\", \"-0.7 m\"]]",
        )
        .replace("    length = \"8 m\"", "    head = \"fixed\"\n    length = \"8 m\"");
    let run = |ground: &str| run(&raked, ground, &[all([0.0, 0.0, -300e3])]);
    let pi = std::f64::consts::PI;
    let ei = 200e9 * pi / 64.0 * (4.0 * 800e-6 / pi).powi(2);
    let by_hand = |k: f64| 2.0 * (ei * k * pi / 4.0 * 0.15).sqrt();
    let of = |r: &Results, foot: usize, symbol: &str| {
        let all = &method(r, foot, "pile-buckling").inputs;
        all.iter().find(|v| v.symbol == symbol).map(|v| v.value)
    };
    let about = |got: Option<f64>, right: f64, over: f64| {
        let share = got.unwrap() / right;
        assert!((0.98..over).contains(&share), "{got:?} against {right}");
    };
    // On the right the soft layer begins 12.7 − x deep: 9.7 m below the foot's
    // middle, 9.1 m deep there the piles end, and 5.8 m along the pile at the
    // right. On the left it lies deeper the way the piles go.
    let falls = "to = \"12.7 m\"\nslope = \"45 deg\"\nslope_direction = \"270 deg\"";
    let r = run(&ground("slope = \"0 deg\"", falls));
    about(of(&r, 1, "P_cr"), by_hand(5e6), 1.1);
    about(of(&r, 1, "P_cr,0"), by_hand(25e6), 1.0);
    about(of(&r, 0, "P_cr"), by_hand(25e6), 1.0);
    assert_eq!(of(&r, 0, "P_cr,0"), None);
    let says = |r: &Results| {
        (method(r, 1, "pile-buckling").assumptions.iter()).any(|a| a.text.contains("its own axis"))
    };
    assert!(says(&r));
    // The surface falls 2 in 5, the soft layer 9.2 m below it everywhere: a pile
    // raked uphill ends 9.1 + 0.4 (0.7 + 8 sin 20°) = 10.5 m deep. Nobody gave the
    // way: that can be any of them.
    let deg = 0.4f64.atan().to_degrees();
    let slope = format!("slope = \"{deg} deg\"");
    let way = format!("{slope}\nslope_direction = \"90 deg\"");
    let [open, right] = [&slope, &way].map(|s| run(&ground(s, "to = \"9.2 m\"")));
    let falls = |r: &Results, foot| Some(of(r, foot, "P_cr")? / of(r, foot, "P_cr,0")?);
    let uphill = falls(&right, 0).unwrap();
    assert!((0.2f64.sqrt()..0.7).contains(&uphill), "{uphill}");
    assert_eq!(falls(&right, 1), None);
    (0..4).for_each(|k| near(falls(&open, k).unwrap(), uphill, 1e-2));
    assert!(!says(&run(SAND)));
}

/// A pile that ends past the boreholes, and where they end less deep than
/// below the foot: both said.
#[test]
fn where_the_toes_stand_is_looked_at_too() {
    let hole = |x: f64, end: f64| {
        format!(
            "[[borehole]]\nname = \"at {x}\"\nat = [{x:?}, 0.0]\nno_water_to = \"20 m\"\nlayer = [{{ \
             name = \"Clay\", to = \"3 m\" }}, {{ name = \"Gravel\", to = \"{end} m\" }}]\n"
        )
    };
    let says = |x: f64, ends: [f64; 3], what: &str| {
        let ground =
            clay_over_gravel("", "") + &hole(-x, ends[0]) + &hole(3.1, ends[1]) + &hole(x, ends[2]);
        let r = run(RAKED, &ground, &[all([0.0, 0.0, -300e3])]);
        r.notes.iter().find(|n| n.contains(what)).cloned()
    };
    let deep = [20.0; 3];
    // The feet stand level with the boreholes' line but 3 m beside it.
    assert_eq!(says(9.0, deep, "piles end up to"), None);
    let past = says(4.0, deep, "piles end up to").unwrap();
    assert!(past.starts_with("NOT ON THE SAFE SIDE"), "{past}");
    assert_eq!(says(9.0, deep, "a weaker one can lie"), None);
    // The foot on the right is between the first two; its pile ends past them.
    let short = says(9.0, [20.0, 20.0, 5.0], "a weaker one can lie").unwrap();
    assert!(
        short.contains("ends 5.0 m deep") && short.contains("9.1 m"),
        "{short}"
    );
}

#[test]
fn a_footing_on_piles_settles_and_tilts_by_their_springs() {
    use ohl_foundation_calc::movement::FOOTING;
    // Pressed, and pulled by less than it weighs: as long as the pad presses
    // it is one row of springs, the pad's 25 MN/m³ × 4 m² and the piles'
    // 4 × 32 MN/m.
    let cases = [all([0.0, 40e3, -800e3]), all([0.0, 0.0, 100e3])];
    let r = run(PILED, SAND, &cases);
    let m = method(&r, 0, FOOTING);
    assert_eq!(m.missing, Vec::<String>::new());
    near(m.cases[0].value("s").unwrap(), 800e3 / 228e6, 1e-5);
    let turn = 40e3 * 1.9 / (25e6 * 2.0 * 8.0 / 12.0 + 128e6 * 0.49);
    near(m.cases[0].value("tan α").unwrap(), turn, 1e-5);
    near(m.cases[1].value("s").unwrap(), -100e3 / 228e6, 1e-5);
    // Every foot by the same: the structure stays upright.
    let leans = &r.movement.as_ref().unwrap().cases[0];
    assert!(leans.value("tan ω").unwrap() < 1e-9);
    assert!((m.assumptions.iter()).any(|a| a.text.contains("the group presses on it")));
}
