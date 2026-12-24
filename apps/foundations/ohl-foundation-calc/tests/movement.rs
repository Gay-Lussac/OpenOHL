// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! How far footings settle, rise and tilt, against calculations by hand
//! (invented numbers).

use ohl_foundation_calc::movement::{FOOTING, HalfSpace, STRUCTURE, gaping, plane, rise};
use ohl_foundation_calc::report::{document, summary};
use ohl_foundation_calc::result::{CaseResult, MethodResult};
use ohl_foundation_calc::{Input, Results, RotationLimit, calculate};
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

/// 54 MPa and 0.25: E / (1 − ν²) is 48 MPa.
const SAND: &str = r#"
    id = "sand"
    origin = "test"
    slope = "0 deg"
    dug_away_to = "0 m"
    [water]
    none_down_to = "8 m"
    [[layer]]
    name = "Sand"
    weight = "20 kN/m3"
    friction_angle = "30 deg"
    stiffness = "54 MPa"
    poisson_ratio = 0.25
    subgrade_constant = "20 MN/m3"
"#;
const PLANE: f64 = 48e6;

const AT: [[f64; 2]; 4] = [[-3.0, -3.0], [3.0, -3.0], [3.0, 3.0], [-3.0, 3.0]];

/// The feet at ± 3 m, the force and the moment on each, N and N·m.
fn run(pad: &str, ground: &str, feet: [([f64; 3], [f64; 3]); 4], limit: Option<f64>) -> Results {
    let loads = SupportLoads {
        format: "ohl-support-loads".into(),
        version: 1,
        software: "test".into(),
        structure: "T1".into(),
        feet: (AT.iter().enumerate())
            .map(|(k, [x, y])| Foot {
                id: format!("F{k}"),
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
                .map(|(force, moment)| FootLoad { force, moment })
                .to_vec(),
            of_weight: Vec::new(),
            incomplete: Vec::new(),
            notes: Vec::new(),
        }],
        failed: Vec::new(),
        notes: Vec::new(),
    };
    let (foundation, ground) = (
        FoundationType::parse(pad).unwrap(),
        GroundProfile::parse(ground).unwrap(),
    );
    let limit = limit.map(|tan| RotationLimit {
        tan,
        source: "invented".into(),
    });
    let input = Input {
        foundation: &foundation,
        ground: &ground,
        loads: &loads,
        rotation_limit: limit.as_ref(),
        software: "test",
    };
    let r = calculate(&input).unwrap();
    let html = document(&input, &r, "2026-12-23").html();
    assert!(html.contains("Settlement, rise and tilt") && !html.contains("NaN"));
    for verdict in ["passed", "failed", "fulfilled", "adequate", "OK"] {
        assert!(!html.contains(verdict), "{verdict}");
    }
    r
}

/// The same force on every foot, without a moment.
fn force(f: [[f64; 3]; 4]) -> [([f64; 3], [f64; 3]); 4] {
    f.map(|f| (f, [0.0; 3]))
}

fn method(r: &Results, foot: usize) -> &MethodResult {
    (r.feet[foot].methods.iter())
        .find(|m| m.id == FOOTING)
        .unwrap()
}

fn of(r: &Results, foot: usize) -> &CaseResult {
    &method(r, foot).cases[0]
}

fn near(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs(), "{a} is not {b}");
}

/// Concrete, and the ground on the pad (see `footings.rs`).
const WEIGHT: f64 = 140_556.753 + 334_400.0;
/// What it holds against a pull: with the friction on its sides.
const HOLDS: f64 = WEIGHT + 216_506.351;
/// A 3 m square: 48 MPa × 3 m × 1.08; and 24 MPa × 1.5³ × 4.
const K_Z: f64 = PLANE * 3.0 * 1.08;
const K_R: f64 = 0.5 * PLANE * 1.5 * 1.5 * 1.5 * 4.0;

#[test]
fn the_ground_as_an_elastic_body() {
    let g = HalfSpace::new(54e6, 0.25);
    // E = M (1 + ν) (1 − 2ν) / (1 − ν) = 45 MPa.
    near(g.shear, 45e6 / 2.5, 1e-12);
    near(g.bulk, 45e6 / 1.5, 1e-12);
    near(g.plane(), PLANE, 1e-12);
    near(g.upright([3.0, 3.0]), K_Z, 1e-12);
    near(g.turning([3.0, 3.0])[0], K_R, 1e-12);
    // Softer in shear in one, in compression in the other: below both.
    let clay = HalfSpace::new(60e6, 0.4);
    let both = g.softer(clay);
    assert!(both.plane() < g.plane().min(clay.plane()));
    // The sides in either order.
    let ([a, b], [c, d]) = (g.turning([2.0, 5.0]), g.turning([5.0, 2.0]));
    assert!(a == d && b == c && b > a);
}

#[test]
fn four_pressed_feet_by_hand() {
    let down = [400e3, 400e3, 800e3, 800e3];
    let r = run(PAD, SAND, force(down.map(|n| [0.0, 0.0, -n])), None);
    let beside = |own: usize| -> f64 {
        (0..4)
            .filter(|k| *k != own)
            .map(|k| {
                let away = (AT[k][0] - AT[own][0]).hypot(AT[k][1] - AT[own][1]);
                down[k] / (std::f64::consts::PI * PLANE * away)
            })
            .sum()
    };
    let s: Vec<f64> = (0..4).map(|k| down[k] / K_Z + beside(k)).collect();
    for (k, s) in s.iter().enumerate() {
        near(of(&r, k).value("s").unwrap(), *s, 1e-10);
        assert_eq!(of(&r, k).value("tan α"), Some(0.0));
        assert_eq!(of(&r, k).ratio, None);
    }
    // The two feet ahead go down by the same more: the structure leans
    // ahead, and no foot leaves the plane of the others. The feet settle
    // each other the other way here: without it the difference is larger.
    let own = (down[2] - down[0]) / K_Z;
    assert!(own > s[2] - s[0]);
    let m = r.movement.as_ref().unwrap();
    assert_eq!(m.id, STRUCTURE);
    let c = &m.cases[0];
    near(c.value("tan ω").unwrap(), own / 6.0, 1e-9);
    near(c.value("Δs").unwrap(), own, 1e-9);
    near(c.value("Δs/l").unwrap(), own / 6.0, 1e-9);
    assert!(c.value("Δt").unwrap() < 1e-12);
    // 800 kN more on the two feet ahead, 3 m from the middle.
    near(c.demand.moment, 800e3 * 3.0, 1e-12);
    let said = summary(&r).join("\n");
    for text in ["tan ω", "largest difference between two feet", "settles by"] {
        assert!(said.contains(text), "{said}");
    }
    assert!(!said.contains("rises"), "{said}");
}

#[test]
fn one_foot_out_of_the_plane_of_the_others() {
    let one = [-900e3, 0.0, 0.0, 0.0].map(|n| [0.0, 0.0, n]);
    let r = run(PAD, SAND, force(one), None);
    let own = 900e3 / K_Z;
    near(of(&r, 0).value("s").unwrap(), own, 1e-12);
    assert!(of(&r, 1).value("s").unwrap() > 0.0);
    // Three feet stay, one goes down: by all of it out of their plane. The
    // nearest plane leans by half of it over each side.
    let c = &r.movement.as_ref().unwrap().cases[0];
    near(c.value("Δt").unwrap(), own, 1e-9);
    near(c.value("tan ω").unwrap(), own / 12.0 * 2f64.sqrt(), 1e-9);
    // Two feet: along the line between them; the sign with the lower one.
    let two = plane(&[[0.0, 0.0], [3.0, 4.0]], &[0.0, 0.05]);
    near(two[0], 0.006, 1e-12);
    near(two[1], 0.008, 1e-12);
}

#[test]
fn a_moment_tilts_a_pressed_footing_and_more_where_it_gapes() {
    // 100 kN along the line 2.8 m above the base, and a moment that tips it
    // the same way (about x: below 0).
    let push = |n: f64| [([0.0, 50e3, -n], [-60e3, 0.0, 0.0]); 4];
    let moment = 50e3 * 2.8 + 60e3;
    let r = run(PAD, SAND, push(600e3), Some(0.004));
    let c = of(&r, 0);
    near(c.value("tan α").unwrap(), moment / K_R, 1e-9);
    near(c.ratio.unwrap(), moment / K_R / 0.004, 1e-9);
    // Its own weight alone against twice the moment: it gapes. On springs a
    // strip of 3 (b/2 − e) presses, the edge by twice its mean, and the turn
    // is the edge's settlement over the strip: b³ / (54 e (b/2 − e)²) times
    // the one without a gap.
    let twice = push(0.0).map(|(f, m)| (f.map(|x| 2.0 * x), m.map(|x| 2.0 * x)));
    let r = run(PAD, SAND, twice, None);
    let e = 2.0 * moment / WEIGHT / 3.0;
    assert!(e > 1.0 / 6.0);
    let more = 1.0 / (54.0 * e * (0.5 - e) * (0.5 - e));
    near(
        of(&r, 0).value("tan α").unwrap(),
        2.0 * moment / K_R * more,
        1e-5,
    );
}

/// The bed of springs against the elastic body itself, the same square and
/// push, solved apart from the program (24 × 24 pieces that cannot pull).
#[test]
fn a_gaping_base_tilts_more_than_on_the_elastic_body() {
    for (off, springs, body) in [
        ([0.1, 0.0], 1.0, 1.0),
        ([0.2, 0.0], 1.029, 1.0),
        ([0.25, 0.0], 1.185, 1.014),
        ([0.3, 0.0], 1.543, 1.106),
        ([1.0 / 3.0, 0.0], 2.0, 1.233),
        ([0.4, 0.0], 4.630, 1.854),
        ([0.15, 0.15], 1.123, 1.012),
        ([0.25, 0.25], 2.0, 1.416),
        ([0.35, 0.35], 6.614, 2.917),
    ] {
        let [x, y] = gaping([1.0, 1.0], off).unwrap();
        near(x, springs, 5e-3);
        assert!(x >= body, "{off:?}: {x}");
        near(y, if off[1] == 0.0 { 1.0 } else { springs }, 5e-3);
    }
    assert_eq!(gaping([1.0, 1.0], [0.5, 0.0]), None);
    // The sides in either order, off along the long one.
    let (a, b) = (
        gaping([2.0, 5.0], [0.0, 1.5]),
        gaping([5.0, 2.0], [1.5, 0.0]),
    );
    near(a.unwrap()[1], b.unwrap()[0], 1e-9);
}

#[test]
fn a_pull_lifts_by_the_measured_limit() {
    // Half the resistance: 1 % of the depth; the whole: 6 % (EL-6965).
    near(rise(0.5).unwrap(), 0.01, 1e-12);
    near(rise(1.0).unwrap(), 0.06, 1e-12);
    assert_eq!(rise(1.001), None);
    let up = |n: f64| force([n, n, -n, -n].map(|n| [0.0, 0.0, n]));
    let r = run(PAD, SAND, up(300e3), None);
    let q = 300e3 / HOLDS;
    let lifts = 2.5 * 0.012 * q / (1.0 - 0.8 * q);
    near(of(&r, 0).value("s").unwrap(), -lifts, 1e-7);
    assert!(of(&r, 2).value("s").unwrap() > 0.0);
    assert!(summary(&r).iter().any(|l| l.contains("rises by")));
    assert!(
        (method(&r, 0).assumptions.iter())
            .any(|a| a.text.contains("NOT ON THE SAFE SIDE") && a.text.contains("clay"))
    );
    // More than it holds: no rise, and nothing said of the structure.
    let r = run(PAD, SAND, up(1.01 * HOLDS), Some(0.01));
    let c = of(&r, 0);
    assert!(c.open.as_ref().unwrap().contains("comes out"));
    assert!(c.ratio.is_none() && c.value("s").is_none());
    let c = &r.movement.as_ref().unwrap().cases[0];
    assert!(c.open.as_ref().unwrap().starts_with("foot F0"));
    assert!(c.ratio.is_none());
    assert!(summary(&r).iter().any(|l| l.contains("no answer")));
}

#[test]
fn a_pulled_footing_that_does_not_press_tilts_between_the_ground_beside() {
    // Above the weight, below the resistance; 30 kN along the line.
    let pull = [([0.0, 30e3, WEIGHT + 50e3], [0.0; 3]); 4];
    let r = run(PAD, SAND, pull, None);
    let c = of(&r, 0);
    // Shift and turn on the chimney's (0.8 m wide, 2 m) and the pad's (3 m
    // wide, 0.5 m) springs, 20 MN/m³, about the surface.
    let (a, b) = (20e6 * 0.8, 20e6 * 3.0);
    let k = |n: i32| {
        let of = |from: f64, to: f64| (to.powi(n) - from.powi(n)) / f64::from(n);
        a * of(0.0, 2.0) + b * of(2.0, 2.5)
    };
    let (force, moment) = (30e3, 30e3 * 0.3);
    // p = k (u − θ z): the force pushes at the head, 0.3 m up.
    let det = k(1) * k(3) - k(2) * k(2);
    let turn = (moment * k(1) + force * k(2)) / det;
    near(c.value("tan α").unwrap(), turn, 1e-9);
    assert!(c.value("p/p_p").is_some());
    assert!(
        c.notes
            .iter()
            .any(|n| n.contains("the base holds no moment"))
    );
    // Without the modulus, or where the ground may be dug away: open.
    for ground in [
        SAND.replace("subgrade_constant", "# "),
        SAND.replace("dug_away_to = \"0 m\"", "dug_away_to = \"3 m\""),
        SAND.replace("dug_away_to = \"0 m\"\n", "\n"),
    ] {
        let r = run(PAD, &ground, pull, None);
        let why = of(&r, 0).open.clone().unwrap();
        assert!(why.starts_with("NOT ON THE SAFE SIDE"), "{why}");
        // It rises by the same all the same.
        assert!(of(&r, 0).value("s").unwrap() < 0.0);
    }
    // Dug away to half: it tilts more.
    let half = SAND.replace("dug_away_to = \"0 m\"", "dug_away_to = \"1.2 m\"");
    let half = run(PAD, &half, pull, None);
    assert!(of(&half, 0).value("tan α") > c.value("tan α"));
}

#[test]
fn what_is_missing_is_named_and_the_softest_layer_counts() {
    let down = force([[0.0, 0.0, -400e3]; 4]);
    for (gone, name) in [
        ("poisson_ratio = 0.25", "Poisson's ratio"),
        ("stiffness = \"54 MPa\"", "stiffness"),
    ] {
        let r = run(PAD, &SAND.replace(gone, ""), down, Some(0.01));
        for m in [method(&r, 0), r.movement.as_ref().unwrap()] {
            assert!(m.missing[0].contains(name), "{:?}", m.missing);
            assert!(m.cases.is_empty());
        }
        assert!(
            summary(&r)
                .iter()
                .any(|l| l.contains("not calculated") && l.contains(name))
        );
    }
    let s = |ground: &str| of(&run(PAD, ground, down, None), 0).value("s").unwrap();
    // A softer layer 6 m down counts for all of it, one above the base not.
    let below = SAND
        .to_owned()
        .replace("name = \"Sand\"", "name = \"Sand\"\nto = \"6 m\"")
        + "[[layer]]\nname = \"Clay\"\nweight = \"20 kN/m3\"\nfriction_angle = \"30 deg\"\n\
           stiffness = \"5.4 MPa\"\npoisson_ratio = 0.25\nsubgrade_constant = \"5 MN/m3\"\n";
    near(s(&below), 10.0 * s(SAND), 1e-9);
    let above = SAND.replace(
        "[[layer]]",
        "[[layer]]\nname = \"Top\"\nto = \"1 m\"\nweight = \"20 kN/m3\"\n\
         friction_angle = \"30 deg\"\nsubgrade_constant = \"5 MN/m3\"\n[[layer]]",
    );
    near(s(&above), s(SAND), 1e-9);
}

#[test]
fn the_worse_state_of_the_groundwater_counts() {
    // High water takes weight off the footing: it gapes earlier and holds
    // less against a pull.
    let wet = SAND
        .replace("none_down_to = \"8 m\"", "depth = \"0.5 m\"")
        .replace(
            "friction_angle",
            "weight_saturated = \"21 kN/m3\"\nfriction_angle",
        );
    let tips = [([0.0, 130e3, 0.0], [0.0; 3]); 4];
    let tan = |g: &str| of(&run(PAD, g, tips, None), 0).value("tan α").unwrap();
    assert!(tan(&wet) > tan(SAND));
    let pull = force([[0.0, 0.0, 250e3]; 4]);
    let s = |g: &str| of(&run(PAD, g, pull, None), 0).value("s").unwrap();
    assert!(s(&wet) < s(SAND));
    // Above what it holds with the water high, below what it holds dry: it
    // comes out, for the structure too.
    let pull = force([[0.0, 0.0, 0.95 * HOLDS]; 4]);
    assert!(of(&run(PAD, SAND, pull, None), 0).value("s").is_some());
    let r = run(PAD, &wet, pull, None);
    assert!(of(&r, 0).open.is_some() && of(&r, 0).value("s").is_none());
    assert!(r.movement.unwrap().cases[0].open.is_some());
}
