// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What chimney, pad, block and beams take, against calculations by hand
//! (invented numbers).

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, FRAC_PI_8, PI};

use ohl_foundation_calc::report::{document, summary};
use ohl_foundation_calc::result::{Assumption, CaseResult, Kind, MethodResult, OnBase, OnHead};
use ohl_foundation_calc::sections::{
    BEAM, BEAM_ENDS, BEAM_LAPS, BLOCK, BLOCK_ENDS, BLOCK_HEADS, BLOCK_LAPS, BLOCK_SHEAR, CHIMNEY,
    CHIMNEY_ENDS, CHIMNEY_HEADS, CHIMNEY_LAP, CHIMNEY_PRESSED, CHIMNEY_SHEAR, PAD_ABOVE,
    PAD_ABOVE_ENDS, PAD_AROUND, PAD_BELOW, PAD_BELOW_ENDS, PAD_BELOW_LAPS, PAD_PILES, PAD_SHEAR,
};
use ohl_foundation_calc::{Input, Results, calculate, within};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::inside::{Profiles, What};
use ohl_foundation_model::loads::{CaseLoads, Foot, FootLoad, SupportLoads};

const SAND: &str = r#"
    id = "sand"
    origin = "test"
    slope = "0 deg"
    [water]
    none_down_to = "9 m"
    [[layer]]
    name = "Sand"
    weight = "20 kN/m3"
    friction_angle = "35 deg"
    stiffness = "60 MPa"
    stiffness_upper = "120 MPa"
    poisson_ratio = 0.3
    subgrade_constant = "25 MN/m3"
    bond_strength = "150 kPa"
"#;

/// A pad of 3 × 3 × 0.5 m, a chimney of 0.7 m to 0.3 m above the ground: 2.3 m
/// high. Its eight bars lie 80 mm inside its faces, three on each side; the
/// pad's 20 lower bars each way 60 and 80 mm above its underside.
const PAD: &str = r#"
    id = "pad"
    version = 2
    format = "ohl-foundation"
    [footing]
    length = "3 m"
    width = "3 m"
    pad_height = "0.5 m"
    chimney_width = "0.7 m"
    depth = "2.5 m"
    above_ground = "0.3 m"
    [footing.chimney_bars]
    cover = "60 mm"
    grade = "B"
    number = 8
    diameter = "20 mm"
    foot = "300 mm"
    links = { diameter = "10 mm", spacing = "200 mm" }
    [footing.pad_bars]
    cover = "50 mm"
    grade = "B"
    below_along = { diameter = "20 mm", number = 20 }
    below_across = { diameter = "20 mm", number = 20 }
    [concrete]
    density = "2400 kg/m3"
    elasticity = "20 GPa"
    [steel]
    elasticity = "200 GPa"
"#;

/// A block of 1 × 1 × 3 m with four bars.
const BLOCK_OF_4: &str = r#"
    id = "block"
    version = 2
    format = "ohl-foundation"
    [block]
    length = "1 m"
    width = "1 m"
    depth = "3 m"
    [block.bars]
    cover = "50 mm"
    grade = "B"
    number = 4
    diameter = "20 mm"
    [concrete]
    density = "2400 kg/m3"
    elasticity = "20 GPa"
    [steel]
    elasticity = "200 GPa"
"#;

/// The weight of a cubic metre of concrete, N.
const HEAVY: f64 = 2400.0 * 9.80665;
/// A bar of 20 mm, m².
const D20: f64 = FRAC_PI_4 * 0.02 * 0.02;

fn load(force: [f64; 3], moment: [f64; 3]) -> FootLoad {
    FootLoad { force, moment }
}

fn case(k: usize, load: FootLoad, feet: usize) -> CaseLoads {
    CaseLoads {
        stands: None,
        case: format!("case {k}"),
        solve: String::new(),
        clause: String::new(),
        own_factor: None,
        feet: vec![load; feet],
        of_weight: Vec::new(),
        incomplete: Vec::new(),
        notes: Vec::new(),
    }
}

/// `text` with laps along its bars, which a file has from version 4 on.
fn lapped(text: &str, before: &str, pieces: &str) -> String {
    let with = format!("{pieces}\n    {before}");
    (text.replace("version = 2", "version = 4")).replace(before, &with)
}

fn run_with(foundation: &str, cases: &[FootLoad], at_limit: &[FootLoad]) -> Results {
    let foundation = FoundationType::parse(foundation).unwrap();
    let ground = GroundProfile::parse(SAND).unwrap();
    let at: &[[f64; 2]] = if foundation.footing.is_some() {
        &[[-3.0, -3.0], [3.0, -3.0], [3.0, 3.0], [-3.0, 3.0]]
    } else {
        &[[0.0, 0.0]]
    };
    let high = foundation.above_ground();
    let loads = SupportLoads {
        format: "ohl-support-loads".into(),
        version: 1,
        software: "test".into(),
        structure: "T1".into(),
        feet: (at.iter().enumerate())
            .map(|(k, [x, y])| Foot {
                id: format!("F{k}"),
                position: [*x, *y, high],
                diameter: Some(0.4),
                bending_stiffness: None,
            })
            .collect(),
        cases: (cases.iter().enumerate())
            .map(|(k, l)| case(k, *l, at.len()))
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
    let at_limit: Vec<CaseLoads> = (at_limit.iter())
        .map(|l| CaseLoads {
            solve: "foot F0 at its resistance".into(),
            ..case(9, *l, at.len())
        })
        .collect();
    within::add(&mut r, &input, &Profiles::default(), &at_limit);
    let html = document(&input, &r, "2026-12-23").html();
    assert!(!html.contains("NaN") && !html.contains(" inf "), "{html}");
    for verdict in ["passed", "failed", "fulfilled", "adequate", "OK"] {
        assert!(!html.contains(verdict), "{verdict}");
    }
    serde_json::to_string(&r).unwrap();
    r
}

fn run(foundation: &str, cases: &[FootLoad]) -> Results {
    run_with(foundation, cases, &[])
}

fn method<'a>(r: &'a Results, id: &str) -> &'a MethodResult {
    (r.inside[0].methods.iter()).find(|m| m.id == id).unwrap()
}

fn of(c: &CaseResult, symbol: &str) -> f64 {
    c.value(symbol)
        .unwrap_or_else(|| panic!("no {symbol} in {:?} {:?}", c.values, c.open))
}

#[track_caller]
fn near(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs(), "{a} is not {b}");
}

/// 200 kN pull eight bars of 20 mm by 79.58 MPa each, and nothing presses;
/// 200 kN of push with the chimney's own 0.49·2.3 m³ go into 0.49 m² and nine
/// times the bars more.
#[test]
fn a_chimney_pulled_and_pushed_straight() {
    let r = run(
        PAD,
        &[
            load([0.0, 0.0, 200e3], [0.0; 3]),
            load([0.0, 0.0, -200e3], [0.0; 3]),
        ],
    );
    let m = method(&r, CHIMNEY);
    assert_eq!(m.kind, Kind::Forces);
    assert_eq!(m.governing, Some(0));
    let c = &m.cases[0];
    near(of(c, "σ_s"), 200e3 / (8.0 * D20), 1e-9);
    assert_eq!(c.parts.len(), 8);
    assert!(c.parts.iter().all(|p| p.what == What::Upright && p.governs));
    near(c.parts[0].pull, 25e3, 1e-9);
    assert_eq!(of(&m.cases[1], "σ_s"), 0.0);
    let m = method(&r, CHIMNEY_PRESSED);
    assert_eq!(m.governing, Some(1));
    let pushes = 200e3 + 0.49 * 2.3 * HEAVY;
    near(of(&m.cases[1], "σ_c"), pushes / (0.49 + 80.0 * D20), 1e-9);
}

/// 60 kN at the top bend it by 138 kN·m at its foot. Three bars 80 mm from
/// each face, two in the middle, ten times as stiff: the pressed part x from
/// 0.35·x² + 10·Σ A·(x − d) = 0; the stress is n·M·(d − x)/I. Its links, 200 mm
/// from each other, bridge 0.54 m with two legs of 10 mm.
#[test]
fn a_chimney_bent() {
    let r = run(PAD, &[load([60e3, 0.0, 0.0], [0.0; 3])]);
    let c = &method(&r, CHIMNEY).cases[0];
    near(of(c, "M"), 138e3, 1e-9);
    near(of(c, "z"), 2.3, 1e-9);
    let rows = [(3.0, 0.08), (2.0, 0.35), (3.0, 0.62)];
    // 0.35·x² + b·x − k = 0.
    let b: f64 = rows.iter().map(|(n, _)| 10.0 * n * D20).sum();
    let k: f64 = rows.iter().map(|(n, d)| 10.0 * n * D20 * d).sum();
    let x = (-b + (b * b + 4.0 * 0.35 * k).sqrt()) / 0.7;
    let i = 0.7 * x.powi(3) / 3.0
        + rows
            .iter()
            .map(|(n, d)| 10.0 * n * D20 * (d - x).powi(2))
            .sum::<f64>();
    near(of(c, "σ_s"), 10.0 * 138e3 * (0.62 - x) / i, 1e-6);
    assert_eq!(c.parts.iter().filter(|p| p.governs).count(), 3);
    assert_eq!(c.along.len(), 2);
    assert_eq!((c.along[0].moment, c.along[0].shear), (0.0, 60e3));
    let c = &method(&r, CHIMNEY_SHEAR).cases[0];
    near(
        of(c, "σ_w"),
        60e3 * 0.2 / (2.0 * FRAC_PI_4 * 1e-4 * 0.54),
        1e-9,
    );
    near(of(c, "τ"), 60e3 / 0.49, 1e-9);
}

/// The weight of the pad and of the ground on it, Pa; and what the whole
/// footing weighs, N.
fn weights() -> (f64, f64) {
    let over = 2.0 * 20e3 + 0.5 * HEAVY;
    (
        over,
        9.0 * 0.5 * HEAVY + 0.49 * 2.3 * HEAVY + (9.0 - 0.49) * 40e3,
    )
}

/// 900 kN straight down: under the 1.15 m that stick out the even pressure,
/// less the weights there. The moment is held by 0.7 + 2·0.5 = 1.7 m with
/// the bars in it; the arm of a section with bars below only follows from
/// x²·b/2 = n·A·(d − x).
#[test]
fn a_pad_pressed_evenly() {
    let r = run(PAD, &[load([0.0, 0.0, -900e3], [0.0; 3])]);
    let (over, all) = weights();
    let up = (900e3 + all) / 9.0 - over;
    let m = method(&r, PAD_BELOW);
    let c = &m.cases[0];
    let moment = up * 3.0 * 1.15 * 1.15 / 2.0;
    near(of(c, "M"), moment, 1e-9);
    near(of(c, "b"), 1.7, 1e-9);
    // 20 bars over 2 × (1.5 − 0.05 − 0.01) m: every 0.1516 m, 12 of them
    // within ± 0.85 m (the outermost of those at 0.8337 m).
    assert_eq!(c.parts.len(), 12);
    let (a, d) = (12.0 * D20, [0.42, 0.44]);
    let stress = d.map(|d| {
        let x = (-10.0 * a + (100.0 * a * a + 2.0 * 1.7 * 10.0 * a * d).sqrt()) / 1.7;
        moment / (a * (d - x / 3.0))
    });
    // (The worse of the two ways, the bars that lie higher.)
    near(of(c, "σ_s"), stress[0], 1e-6);
    assert_eq!(c.along.len(), 5);
    near(c.along[2].moment, moment / 4.0, 1e-9);
    assert!(c.along[4].moment.abs() < 1e-6 && c.along[4].shear.abs() < 1e-6);
    // Nothing bends it the other way.
    assert_eq!(method(&r, PAD_ABOVE).governing, None);
    let c = &method(&r, PAD_SHEAR).cases[0];
    near(of(c, "V"), up * 3.0 * 1.15, 1e-9);
    near(of(c, "τ"), up * 3.0 * 1.15 / 1.7 / 0.42, 1e-9);
    let c = &method(&r, PAD_AROUND).cases[0];
    // The section that ends at two edges has two sides of 1.85 m, their middle
    // 0.1125 m beside the chimney's each way: 0.467 P per metre; all round the
    // chimney 0.357 P.
    let push = 900e3 + 0.49 * 2.3 * HEAVY;
    let q = push * (1.0 / 3.7 + 6.0 * 0.1125 / (1.85 * 1.85));
    near(of(c, "τ"), q / 0.42, 1e-9);
    near(of(c, "u"), 3.7, 1e-9);
    near(of(c, "e"), 0.1125 * 2_f64.sqrt(), 1e-9);
    let m = method(&r, PAD_AROUND);
    assert!(m.cases[0].notes.iter().any(|n| n.contains("pad's edges")));
}

/// Where the pad is hardly wider than its chimney, what holds it under a section
/// that ends at its edges takes most of the force: by hand for those that end at
/// two edges, 1.05 m of a pad of 1.4 m each way, x + y straight along them,
/// q = F / 2l ± 6·E / l². Pushed straight down, then with a moment to a corner,
/// where one of the two sections has less with nothing under it counted; and
/// pulled, held by the weights and by its sides at the edges.
#[test]
fn what_is_under_a_section_that_ends_at_the_edges() {
    let narrow = PAD.replace("\"3 m\"", "\"1.4 m\"");
    let (half, face) = (0.7_f64, 0.35);
    let (l, m, area) = (half + face, (half - face) / 2.0, 4.0 * half * half);
    let over = weights().0;
    let chimney = 0.49 * 2.3 * HEAVY;
    let most = |force: f64, tips: f64, [under, turns]: [f64; 2]| {
        let beyond = force - under;
        let about = tips - turns - beyond * (m - face) / 2.0;
        beyond.abs() / (2.0 * l) + 6.0 * about.abs() / (l * l)
    };
    let round = |force: [f64; 3], tips: f64| {
        let r = run(&narrow, &[load(force, [-tips, tips, 0.0])]);
        let c = &method(&r, PAD_AROUND).cases[0];
        near(of(c, "u"), 2.0 * l, 1e-9);
        of(c, "τ") * of(c, "d")
    };
    let push = 300e3 + chimney;
    // (What presses beyond what lies on it.)
    let even = (push - 0.49 * 40e3) / area;
    for tips in [0.0, 20e3] {
        let [a, b] = [1.0, -1.0].map(|way| {
            let more = way * tips / (area * half * half / 3.0);
            let under = [
                l * l * (even + 2.0 * more * m),
                l * l * (even * m + more * (2.0 * m * m + l * l / 12.0)),
            ];
            most(push, way * tips, under).min(most(push, way * tips, [0.0; 2]))
        });
        near(round([0.0, 0.0, -300e3], tips), a.max(b), 1e-6);
        assert!(a.max(b) > 1.4 * push / 2.8);
    }
    let all = area * over + chimney - 0.49 * 40e3;
    let edges = (all - 200e3) / (8.0 * half);
    let under = [
        edges * 2.0 * l - over * l * l,
        edges * l * (half + m) - over * l * l * m,
    ];
    near(
        round([0.0, 0.0, 200e3], 0.0),
        most(-200e3, 0.0, under),
        1e-6,
    );
}

/// A push far off the middle: a triangle over 3·d with 2·N/(3·d) at the edge,
/// in the section 1.15 m from it N·c²/(3·d)·(1 − c/(9·d)); never less than
/// the same push even over 2·d. The base rubs 1.15/3 of the horizontal force
/// beyond the section.
#[test]
fn a_pad_pressed_off_its_middle() {
    let (over, all) = weights();
    let down = 400e3 + all;
    let less = over * 3.0 * 1.15 * 1.15 / 2.0;
    for off in [0.55, 0.7, 0.85, 1.0] {
        let h = off * down / 2.8;
        let r = run(PAD, &[load([h, 0.0, -400e3], [0.0; 3])]);
        let c = &method(&r, PAD_BELOW).cases[0];
        let d = 1.5 - off;
        let plane = if 3.0 * d >= 1.15 {
            down * 1.15 * 1.15 / (3.0 * d) * (1.0 - 1.15 / (9.0 * d))
        } else {
            down * (1.15 - d)
        };
        near(of(c, "M"), plane - less, 1e-6);
        near(of(c, "N"), h * 1.15 / 3.0, 1e-9);
        let even = if 2.0 * d >= 1.15 {
            down * 1.15 * 1.15 / (4.0 * d)
        } else {
            down * (1.15 - d)
        };
        assert!(plane >= even * (1.0 - 1e-9), "{off}: {plane} {even}");
        assert!(c.notes.iter().any(|n| n.contains("right of the chimney")));
        // On the other side the weights bend it down.
        assert!(of(&method(&r, PAD_ABOVE).cases[0], "M") > 0.0);
    }
}

/// Pulled by less than it weighs the ground still presses a little; by 100
/// kN more those are along the 12 m of its edges, 8.33 kN/m: over the end of
/// 3 m 1.15 m away, and over 1.15 m of both sides. There are no upper bars:
/// the concrete's own pull is given.
#[test]
fn a_pad_pulled_up() {
    let (over, all) = weights();
    let r = run(
        PAD,
        &[
            load([0.0, 0.0, all - 90e3], [0.0; 3]),
            load([0.0, 0.0, all + 100e3], [0.0; 3]),
        ],
    );
    let m = method(&r, PAD_ABOVE);
    let half = 3.0 * 1.15 * 1.15 / 2.0;
    near(of(&m.cases[0], "M"), (over - 10e3) * half, 1e-9);
    let line = 100e3 / 12.0;
    let moment = over * half + line * (3.0 * 1.15 + 1.15 * 1.15);
    let c = &m.cases[1];
    near(of(c, "M"), moment, 1e-9);
    near(of(c, "σ_ct"), moment / (1.7 * 0.25 / 6.0), 1e-9);
    assert!(c.notes.iter().any(|n| n.contains("along the pad's edges")));
    assert_eq!(m.governing, Some(1));
    assert!(
        m.assumptions
            .iter()
            .any(|a| a.text.contains("no bars are given"))
    );
}

/// The largest moment in a block: the ground presses in the proportion of the
/// load. At its limit the sand pushes with q·z² down to z and holds 9·q about the
/// toe, against 20·3 + 60 = 120 kN·m: λ = 9·q/120. There is no shear where
/// q·z²/λ = 20, at z² = 3/2 whatever its strength, with two thirds of 20·z there. (With the force behind the
/// toe at the depth it needs it would be 73.44 kN·m, by the source's formula 65.67.)
/// Its four bars lie 60 mm inside.
#[test]
fn a_block_is_bent_where_the_ground_says() {
    let r = run(BLOCK_OF_4, &[load([20e3, 0.0, 0.0], [0.0, 60e3, 0.0])]);
    let largest = 60e3 + 20e3 * 1.5f64.sqrt() * 2.0 / 3.0;
    let most = (r.feet[0].methods.iter())
        .filter_map(|m| m.cases.first()?.value("M_max"))
        .fold(0.0, f64::max);
    near(most, largest, 1e-9);
    let c = &method(&r, BLOCK).cases[0];
    near(of(c, "M"), largest, 1e-9);
    let most = of(c, "M");
    // Two bars at 0.94 m, two at 0.06 m.
    let a = 20.0 * D20;
    let x = -2.0 * a + (4.0 * a * a + 2.0 * a).sqrt();
    let i = x.powi(3) / 3.0 + a * ((x - 0.06).powi(2) + (0.94 - x).powi(2));
    near(of(c, "σ_s"), 10.0 * most * (0.94 - x) / i, 1e-6);
}

/// A block's shear below its largest moment, its links by it, and its bars held
/// below: against the same block without links.
#[test]
fn a_block_is_sheared_below_its_largest_moment() {
    let links = "links = { diameter = \"10 mm\", spacing = \"200 mm\" }\n    [concrete]";
    let with = BLOCK_OF_4.replace("[concrete]", links);
    let force = [load([20e3, 0.0, 0.0], [0.0, 60e3, 0.0])];
    let (r, bare) = (run(&with, &force), run(BLOCK_OF_4, &force));
    let c = &method(&r, BLOCK_SHEAR).cases[0];
    let v = of(c, "V");
    near(
        of(c, "V"),
        of(&method(&bare, BLOCK_SHEAR).cases[0], "V"),
        1e-9,
    );
    // More than the force at its top, below the largest moment.
    let m = &method(&r, BLOCK).cases[0];
    assert!(v > 20e3 && of(c, "z") > of(m, "z"), "{v}");
    near(of(c, "τ"), v, 1e-9);
    // The bars 70 mm inside now: an arm of 0.86 m, two legs of 10 mm.
    let legs = 2.0 * D20 / 4.0;
    near(of(c, "σ_w"), v * 0.2 / (legs * 0.86), 1e-6);
    assert_eq!(method(&bare, BLOCK_SHEAR).cases[0].value("σ_w"), None);
    // Straight bars: the pull there over what is left of them, and without
    // links they pull more.
    let held = &method(&r, BLOCK_ENDS).cases[0];
    let (pull, long) = (of(held, "F"), of(held, "l"));
    near(
        of(held, "τ_b"),
        pull / (std::f64::consts::PI * 0.02 * long),
        1e-9,
    );
    let said = |a: &Assumption| a.here && a.text.contains("nothing is said of laps");
    assert!(method(&bare, BLOCK_ENDS).assumptions.iter().any(said));
    let more = &method(&bare, BLOCK_ENDS).cases[0];
    assert!(of(more, "τ_b") > of(held, "τ_b"));
    // More than the ground holds: no answer, and why.
    let r = run(&with, &[load([2e6, 0.0, 0.0], [0.0; 3])]);
    let c = &method(&r, BLOCK_SHEAR).cases[0];
    assert!(
        c.open
            .as_ref()
            .unwrap()
            .contains("above the ground's resistance")
    );
}

/// Without a modulus the forces are there, and why the stresses are not.
#[test]
fn without_moduli_there_are_forces_only() {
    let bare = PAD.replace("elasticity = \"20 GPa\"", "");
    let r = run(&bare, &[load([30e3, 10e3, -300e3], [0.0; 3])]);
    let m = method(&r, CHIMNEY);
    let c = &m.cases[0];
    assert_eq!(c.value("σ_s"), None);
    near(of(c, "M"), 2.3 * 30e3_f64.hypot(10e3), 1e-9);
    assert_eq!(m.governing, Some(0));
    assert!(
        m.assumptions
            .iter()
            .any(|a| a.text.contains("elasticity`) and of the concrete"))
    );
}

/// [`PAD`] counted on for nothing, on four piles 1 m from the middle each way.
fn piled(more: &str) -> String {
    let piles = r#"pad_carries = false
    [[footing.pile]]
    at = [["1 m", "1 m"], ["-1 m", "1 m"], ["-1 m", "-1 m"], ["1 m", "-1 m"]]
    length = "8 m"
    bond_length = "6 m"
    diameter = "150 mm"
    bar_area = "800 mm2"
    bar_yield = "500 MPa"
    casing = { diameter = "140 mm", wall = "8 mm", length = "2 m", yield = "240 MPa", threaded = true }
    elasticity = "200 GPa"
    MORE
    [footing.chimney_bars]"#;
    PAD.replace("[footing.chimney_bars]", &piles.replace("MORE", more))
}

/// Each has a quarter of the push and of the footing's weight, two of them
/// 0.65 m beyond the chimney's face; pushed straight down no head turns.
#[test]
fn a_pad_on_piles() {
    let r = run(&piled(""), &[load([0.0, 0.0, -900e3], [0.0; 3])]);
    let (over, all) = weights();
    let c = &method(&r, PAD_BELOW).cases[0];
    let moment = 2.0 * (900e3 + all) / 4.0 * 0.65 - over * 3.0 * 1.15 * 1.15 / 2.0;
    near(of(c, "M"), moment, 1e-4);
}

/// Pushed sideways the heads hand their moments to the pad. All that the piles
/// hold is in equilibrium with the load, the heads' moments with it; the pad's
/// bars get what the heads add and nothing off for what they relieve. Heads
/// that turn freely add nothing.
#[test]
fn heads_held_in_the_pad_bend_it() {
    let bent = |r: &Results| -> Vec<OnBase> {
        let m = (r.feet[0].methods.iter()).find(|m| m.id == "pile-bending");
        let m = m.unwrap();
        assert!(m.missing.is_empty() && !m.cases[0].no_resistance, "{m:?}");
        m.cases[0].base.clone()
    };
    let wind = [load([12e3, 0.0, -900e3], [0.0; 3])];
    let (over, all) = weights();
    let fixed = run(&piled("head = \"fixed\""), &wind);
    let states = bent(&fixed);
    assert!(!states.is_empty());
    let mut most = [0.0_f64; 2];
    for b in &states {
        // 12 kN at 0.3 m above the ground, 2.8 m above the pad's underside.
        let sum = |f: &dyn Fn(&OnHead) -> f64| b.piles.iter().map(f).sum::<f64>();
        near(sum(&|p| p.up), 900e3 + all, 1e-3);
        near(sum(&|p| p.up * p.at[0] + p.turns[0]), 12e3 * 2.8, 1e-3);
        near(sum(&|p| p.aside[0]), -12e3, 1e-3);
        assert!(sum(&|p| p.turns[1].abs()) < 1.0);
        let weight = over * 3.0 * 1.15 * 1.15 / 2.0;
        for (k, side) in [1.0, -1.0].into_iter().enumerate() {
            let beyond = b.piles.iter().filter(|p| side * p.at[0] > 0.35);
            let up: f64 = beyond.clone().map(|p| p.up * 0.65).sum();
            let turns: f64 = beyond.map(|p| side * p.turns[0]).sum();
            most[k] = most[k].max(up + turns.max(0.0) - weight);
        }
    }
    let c = &method(&fixed, PAD_BELOW).cases[0];
    near(of(c, "M"), most[0].max(most[1]), 1e-6);
    // Under the side it tips to the heads relieve the lower bars: given, and not
    // counted. With them the bars would have no more than with free heads, for
    // the piles push more there only to hold these moments.
    let relief = of(c, "M_r");
    assert!(c.value("M_h").is_none() && relief > 0.0);
    let free = run(&piled("head = \"hinged\""), &wind);
    let turned = |b: &OnBase| b.piles.iter().any(|p| p.turns[0].abs() > 1.0);
    assert!(states.iter().all(turned) && !bent(&free).iter().any(turned));
    let m = of(&method(&free, PAD_BELOW).cases[0], "M");
    assert!(of(c, "M") > m && of(c, "M") - relief < m * (1.0 + 1e-3));
    // Not said: both are looked at, so no less than either.
    let open = run(&piled(""), &wind);
    let m = |r: &Results| of(&method(r, PAD_BELOW).cases[0], "M");
    assert!(m(&open) >= m(&fixed).max(m(&free)) * (1.0 - 1e-9));
    let says = |r: &Results, words: &str| {
        let all = &method(r, PAD_BELOW).assumptions;
        all.iter().any(|a| a.text.contains(words))
    };
    assert!(says(&open, "hands its moment over") && !says(&open, "is not known"));
    // Without what the bending needs it is said, and why.
    let bare = piled("").replace("bar_yield = \"500 MPa\"", "");
    let r = run(&bare, &wind);
    assert!(says(
        &r,
        "what their heads hand over by bending is not known"
    ));
}

/// Raked piles pull a pad apart that is lifted: outwards on every side, more
/// than the friction of a load straight up, which is none.
#[test]
fn raked_piles_pull_the_pad_apart() {
    let raked = |k: usize, at: &str| {
        let towards = [45, 135, 225, 315][k];
        format!(
            r#"[[footing.pile]]
    at = [[{at}]]
    rake = "15 deg"
    towards = "{towards} deg"
    length = "8 m"
    bond_length = "6 m"
    diameter = "150 mm"
    bar_area = "800 mm2"
    bar_yield = "500 MPa"
    elasticity = "200 GPa"
    "#
        )
    };
    let all: String = [
        "\"1 m\", \"1 m\"",
        "\"1 m\", \"-1 m\"",
        "\"-1 m\", \"-1 m\"",
        "\"-1 m\", \"1 m\"",
    ]
    .iter()
    .enumerate()
    .map(|(k, at)| raked(k, at))
    .collect();
    let with = format!("pad_carries = false\n    {all}[footing.chimney_bars]");
    let text = PAD.replace("[footing.chimney_bars]", &with);
    let r = run(&text, &[load([0.0, 0.0, 600e3], [0.0; 3])]);
    let axial = r.feet[0].methods.iter().find(|m| m.id == "pile-bond");
    let base = &axial.unwrap().cases[0].base[0];
    // Two of four piles beyond the section, each outwards by tan 15° · sin 45°
    // of what it pulls down with.
    let part = 15_f64.to_radians().tan() * FRAC_PI_4.sin();
    for p in &base.piles {
        assert!(p.up < 0.0);
        near(p.aside[0] * p.at[0].signum(), -p.up * part, 1e-6);
    }
    let c = &method(&r, PAD_ABOVE).cases[0];
    let least = base.piles.iter().map(|p| -p.up * part).sum::<f64>() / 2.0;
    // (Where they bend, their heads hold a little of it across their axes.)
    assert!(of(c, "N") >= 0.9 * least, "{} {least}", of(c, "N"));
}

/// A foot at its resistance pulls more than any judged case: it governs what
/// is inside, and leaves the ground's results as they are.
#[test]
fn a_foot_at_its_resistance_is_in_it() {
    let judged = [load([0.0, 0.0, 100e3], [0.0; 3])];
    let at_limit = [load([0.0, 0.0, 300e3], [0.0; 3])];
    let r = run_with(PAD, &judged, &at_limit);
    assert_eq!(r.feet[0].methods[0].cases.len(), 1);
    let m = method(&r, CHIMNEY);
    assert_eq!(m.cases.len(), 2);
    assert_eq!(m.governing, Some(1));
    assert_eq!(m.cases[1].case, 1);
    assert!(m.cases[1].title.contains("at its resistance"));
    near(of(&m.cases[1], "σ_s"), 300e3 / (8.0 * D20), 1e-9);
    let said = summary(&r).join("\n");
    assert!(
        said.contains("chimney: its upright bars: case 9 (foot F0 at its resistance)"),
        "{said}"
    );
    assert!(
        r.notes
            .iter()
            .any(|n| n.contains("The ground is not judged by those"))
    );
    // What is said of the strength has shrunk to what is left.
    assert!(
        !r.not_calculated
            .iter()
            .any(|n| n.contains("strength of the pad"))
    );
    assert!(
        r.not_calculated
            .iter()
            .any(|n| n.contains("the bond the bars need at their ends"))
    );
}

/// Without bars nothing of it is there, and the old words are.
#[test]
fn without_bars_nothing_changes() {
    let bare = PAD
        .split("[footing.chimney_bars]")
        .next()
        .unwrap()
        .to_owned()
        + "[concrete]\ndensity = \"2400 kg/m3\"\n";
    let r = run(&bare, &[load([0.0, 0.0, -900e3], [0.0; 3])]);
    assert!(r.inside.is_empty());
    assert!(
        r.not_calculated
            .iter()
            .any(|n| n.contains("strength of the pad"))
    );
}

/// A beam wider than it is long between its feet, 3 m by 2.5 m, is cut across
/// the way it runs: with its own width, and with its bars.
#[test]
fn a_beam_wider_than_long_has_its_bars() {
    let framed = PAD.replace("\"3 m\"", "\"3.5 m\"")
        + r#"
    [frame]
    width = "3 m"
    height = "0.5 m"
    underside = "2.5 m"
    on_ground = true
    origin = "assumed"
    elasticity = "20 GPa"
    cracked_share = 0.4
    [frame.bars]
    cover = "40 mm"
    grade = "B"
    higher = "along"
    above = { number = 9, diameter = "20 mm" }
    below = { number = 9, diameter = "20 mm" }
"#;
    let r = run(&framed, &[load([20e3, 5e3, -300e3], [0.0; 3])]);
    let m = r.frame.iter().find(|m| m.id == BEAM).unwrap();
    let given = |name: &str| m.inputs.iter().find(|v| v.name == name).unwrap().value;
    near(given("width of a beam"), 3.0, 1e-9);
    near(given("bars along a beam"), 18.0, 1e-9);
    assert!(m.cases[0].value("σ_s").is_some());
}

/// The beams of a frame: a bar's pull and a link's from the forces the frame
/// has there. 0.4 × 0.6 m, three bars above and below 60 mm inside, links of
/// 10 mm every 150 mm, 45 mm inside: 0.31 × 0.51 m.
#[test]
fn the_beams_of_a_frame() {
    let framed = PAD.to_owned()
        + r#"
    [frame]
    width = "0.4 m"
    height = "0.6 m"
    underside = "2.5 m"
    on_ground = false
    origin = "assumed"
    elasticity = "20 GPa"
    cracked_share = 0.4
    [frame.bars]
    cover = "40 mm"
    grade = "B"
    above = { number = 3, diameter = "20 mm" }
    below = { number = 3, diameter = "20 mm" }
    links = { diameter = "10 mm", spacing = "150 mm" }
"#;
    let r = run(&framed, &[load([20e3, 5e3, -300e3], [0.0; 3])]);
    let m = |id: &str| r.frame.iter().find(|m| m.id == id).unwrap();
    let c = &m(BEAM).cases[0];
    let (bending, level, axial, twist) = (of(c, "M"), of(c, "M_h"), of(c, "N"), of(c, "T"));
    assert!(bending.abs() > 1e3);
    assert!(c.parts.len() == 6 && c.parts.iter().any(|p| p.governs));
    // A pull at most what the steel alone would need, and more than that of a
    // section bent up and down only with the whole height as its arm.
    let pull = axial + twist * 2.0 * (0.31 + 0.51) / (2.0 * 0.31 * 0.51);
    let at_least = bending.abs() / 0.54 / (3.0 * D20) + pull.min(0.0) / (6.0 * D20);
    let at_most = bending.abs() / 0.48 / (3.0 * D20)
        + level / 0.28 / (4.0 * D20) * 2.0
        + pull.max(0.0) / (6.0 * D20) * 2.0;
    let stress = of(c, "σ_s");
    assert!(
        stress > at_least && stress < at_most,
        "{at_least} {stress} {at_most}"
    );
    let c = &m("section-beam-shear").cases[0];
    let by_twist = of(c, "T") / (2.0 * 0.31 * 0.51);
    // (The arm from the outermost bars on one side to those on the other,
    // 0.6 − 2·0.06 and 0.4 − 2·0.06 m; before 2026-12-24 the links' own
    // height, 0.51 m: 6 % too little pull.)
    let most = (of(c, "V") / (2.0 * 0.48)).max(of(c, "V_h") / (2.0 * 0.28));
    near(
        of(c, "σ_w"),
        (most + by_twist) * 0.15 / (2.0 * FRAC_PI_8 * 1e-4),
        1e-9,
    );
    assert!(
        !r.not_calculated
            .iter()
            .any(|n| n.contains("strength of the frame's beams"))
    );
    assert!(
        r.not_calculated
            .iter()
            .any(|n| n.contains("the frame's beams' too"))
    );
    // Its bars end where it does; 0.5 m into the footings they need the bond
    // of their pull there over that.
    let c = &m(BEAM_ENDS).cases[0];
    assert!(c.open.as_deref().unwrap().contains("[frame.bars] into"));
    let into = framed.replace(
        "above = { number = 3",
        "into = \"0.5 m\"\n    above = { number = 3",
    );
    let r = run(&into, &[load([20e3, 5e3, -300e3], [0.0; 3])]);
    let c = &r.frame.iter().find(|m| m.id == BEAM_ENDS).unwrap().cases[0];
    near(of(c, "l"), 0.5, 1e-9);
    let ends = r.frame.iter().find(|m| m.id == BEAM_ENDS).unwrap();
    let laps = ends
        .assumptions
        .iter()
        .find(|a| a.text.contains("nothing is said of laps"));
    assert!(laps.unwrap().here);
    near(of(c, "τ_b"), of(c, "F") / (PI * 0.02 * 0.5), 1e-9);
    // Along laps: the most anywhere along the beams, so never less.
    let l = run(
        &lapped(&into, "into = ", "piece_lap = \"1 m\""),
        &[load([20e3, 5e3, -300e3], [0.0; 3])],
    );
    let l = &l.frame.iter().find(|m| m.id == BEAM_LAPS).unwrap().cases[0];
    near(of(l, "τ_b"), of(l, "F") / (PI * 0.02), 1e-9);
    assert!(of(l, "F") >= of(c, "F") * (1.0 - 1e-9));
    // The shear up and down and the level one pull on six bars, more on those
    // that are pulled already.
    let shear = of(c, "V") + of(c, "V_h");
    let more = of(c, "F") - of(c, "F_0");
    assert!(
        more > 0.95 * shear / 6.0 && more <= shear / 2.0,
        "{more} {shear}"
    );
    // One pair's bars over the other's: the same forces, and in each beam
    // three bars 20 mm further in, so more of a pull.
    let over = framed.replace(
        "cover = \"40 mm\"\n",
        "cover = \"40 mm\"\n    higher = \"along\"\n",
    );
    let r = run(&over, &[load([20e3, 5e3, -300e3], [0.0; 3])]);
    let c = &r.frame.iter().find(|m| m.id == BEAM).unwrap().cases[0];
    near(of(c, "M").abs(), bending.abs(), 1e-9);
    let more = of(c, "σ_s") / stress;
    assert!((1.0..1.1).contains(&more), "{more}");
}

/// 200 kN pull eight bars by 25 kN. They go 0.5 − 0.05 − 0.04 − 0.01 m
/// straight into the pad onto its lower bars, then 0.3 m out.
#[test]
fn the_bond_of_a_chimneys_bars_in_the_pad() {
    let r = run(
        PAD,
        &[
            load([0.0, 0.0, 200e3], [0.0; 3]),
            load([20e3, 0.0, 800e3], [0.0; 3]),
            load([0.0, 0.0, -900e3], [0.0; 3]),
        ],
    );
    let m = method(&r, CHIMNEY_ENDS);
    let c = &m.cases[0];
    near(of(c, "F"), 25e3, 1e-9);
    near(of(c, "l"), 0.4, 1e-9);
    near(of(c, "l_e"), 0.3, 1e-9);
    near(of(c, "τ_b"), 25e3 / (PI * 0.02 * 0.4), 1e-9);
    near(of(c, "τ_b,all"), 25e3 / (PI * 0.02 * 0.7), 1e-9);
    // Pulled all over, bent by 20 · 2.3 kN·m: six bars 0.27 m off the middle.
    // The shear adds 20/8 kN to each with links, twice that without.
    let c = &m.cases[1];
    let by_hand = 100e3 + 46e3 * 0.27 / (6.0 * 0.27 * 0.27);
    near(of(c, "F_0"), by_hand, 1e-6);
    near(of(c, "F"), by_hand + 20e3 / 8.0, 1e-6);
    // Pushed only: nothing pulls.
    assert!(m.cases[2].values.is_empty() && m.cases[2].open.is_none());
    assert_eq!(m.governing, Some(1));
    let links = "links = { diameter = \"10 mm\", spacing = \"200 mm\" }";
    let r = run(
        // (As far in as with links.)
        &PAD.replace(links, "")
            .replacen("cover = \"60 mm\"", "cover = \"70 mm\"", 1),
        &[load([20e3, 0.0, 800e3], [0.0; 3])],
    );
    near(
        of(&method(&r, CHIMNEY_ENDS).cases[0], "F"),
        by_hand + 2.0 * 20e3 / 8.0,
        1e-6,
    );
    assert!(r.inside[0].methods.iter().all(|m| m.id != CHIMNEY_LAP));
}

/// The same with starter bars 20 mm further in, 0.8 m out of the pad: their
/// lap is held by 0.8 m, their other end by the 0.4 m in the pad.
#[test]
fn the_bond_of_starter_bars() {
    let lapped = PAD.replace(
        "foot = \"300 mm\"",
        "foot = \"300 mm\"\n    lap = \"800 mm\"",
    );
    let r = run(&lapped, &[load([20e3, 0.0, 800e3], [0.0; 3])]);
    let by_hand = 100e3 + 46e3 * 0.25 / (6.0 * 0.25 * 0.25) + 2.5e3;
    for (id, long) in [(CHIMNEY_ENDS, 0.4), (CHIMNEY_LAP, 0.8)] {
        let c = &method(&r, id).cases[0];
        near(of(c, "F"), by_hand, 1e-6);
        near(of(c, "l"), long, 1e-9);
        assert!(c.parts.iter().all(|p| p.what == What::Starter));
    }
    // The chimney's bars at its foot are the starters.
    let c = &method(&r, CHIMNEY).cases[0];
    near(of(c, "σ_s"), (by_hand - 2.5e3) / D20, 1e-6);
}

/// Four anchor bolts at ± 0.1 m, their plates 100 mm wide: a corner bar at
/// ± 0.27 m lies 0.12·√2 m outside their edge, so much further up the cone
/// meets it; from there it has what is left up to 60 mm under the top.
#[test]
fn the_bond_of_uprights_beside_anchor_bolts() {
    let bolts = r#"
    [footing.base_plate]
    length = "400 mm"
    width = "400 mm"
    thickness = "30 mm"
    [footing.base_plate.bolts]
    along = 2
    across = 2
    spacing_along = "200 mm"
    spacing_across = "200 mm"
    diameter = "30 mm"
    length = "900 mm"
    end = "plate"
    end_size = "100 mm"
    end_thickness = "20 mm"
"#;
    let pulled = [load([0.0, 0.0, 200e3], [0.0; 3])];
    let r = run(&(PAD.to_owned() + bolts), &pulled);
    let deep = of(&method(&r, "hold-cone").cases[0], "d");
    assert!((0.85..=0.9).contains(&deep), "{deep}");
    let c = &method(&r, CHIMNEY_HEADS).cases[0];
    near(of(c, "F"), 25e3, 1e-9);
    near(of(c, "l"), deep - 0.12 * 2f64.sqrt() - 0.06, 1e-9);
    // Short ones: the cone goes out over the bars.
    let short = bolts.replace("900 mm", "230 mm");
    let r = run(&(PAD.to_owned() + &short), &pulled);
    let c = &method(&r, CHIMNEY_HEADS).cases[0];
    assert!(c.open.as_deref().unwrap().contains("above the upper ends"));
    // A block's bars, 60 mm inside a metre: 0.44 − 0.15 m outside both ways.
    let r = run(
        &(BLOCK_OF_4.to_owned() + &bolts.replace("[footing.", "[block.")),
        &pulled,
    );
    let c = &method(&r, BLOCK_HEADS).cases[0];
    near(of(c, "F"), 50e3, 1e-9);
    near(of(c, "l"), deep - 0.29 * 2f64.sqrt() - 0.05, 1e-9);
}

/// Under an even pressure: at s beyond the chimney's face p·3·c²/2 and p·3·c
/// with c = 1.15 − s, the shear's V·d more as a moment; the bars have c − 0.05 m
/// left. x from the bars' and the concrete's areas about the axis.
#[test]
fn the_bond_of_a_pads_bars() {
    let r = run(PAD, &[load([0.0, 0.0, -900e3], [0.0; 3])]);
    let (over, all) = weights();
    let up = ((900e3 + all) / 9.0 - over) * 3.0;
    let (a, b) = (12.0 * D20, 1.7);
    let needs = |s: f64, d: f64| {
        let c = 1.15 - s;
        let m = up * c * c / 2.0 + up * c * d;
        // b·x²/2 = 10·A·(d − x).
        let x = (-10.0 * a + (100.0 * a * a + 20.0 * a * b * d).sqrt()) / b;
        let f = m / (d - x / 3.0) / 12.0;
        [f / (PI * 0.02 * (c - 0.05)), f, s]
    };
    let mut worst = [0.0; 3];
    for k in 0..5 {
        for d in [0.42, 0.44] {
            let n = needs(0.65 * f64::from(k) / 4.0, d);
            if n[0] > worst[0] {
                worst = n;
            }
        }
    }
    let c = &method(&r, PAD_BELOW_ENDS).cases[0];
    near(of(c, "τ_b"), worst[0], 1e-6);
    near(of(c, "F"), worst[1], 1e-6);
    assert!((of(c, "s") - worst[2]).abs() < 1e-9);
    // Calculated as one piece each: said, once for all of them.
    let m = method(&r, PAD_BELOW_ENDS);
    let laps = |m: &MethodResult| {
        let of = |a: &&Assumption| a.here && a.text.contains("nothing is said of laps");
        m.assumptions.iter().filter(of).count()
    };
    assert_eq!(laps(m), 1, "{:#?}", m.assumptions);
    // No upper bars, no such method.
    assert!(r.inside[0].methods.iter().all(|m| m.id != PAD_ABOVE_ENDS));
}

/// What the laps along the bars need: nothing given, no method; a lap given,
/// the largest pull of any section over it, wherever the lap is planned.
#[test]
fn the_bond_along_laps() {
    let pushed = [load([0.0, 0.0, -900e3], [0.0; 3])];
    let ends = |r: &Results| method(r, PAD_BELOW_ENDS).assumptions.clone();
    let says = |r: &Results, words: &str| ends(r).iter().any(|a| a.text.contains(words));
    let none = |r: &Results| r.inside[0].methods.iter().all(|m| m.id != PAD_BELOW_LAPS);
    let given = |pieces: &str| run(&lapped(PAD, "below_along =", pieces), &pushed);
    // Their most is at the chimney's face: M + V·d as in the test above.
    let (over, all) = weights();
    let up = ((900e3 + all) / 9.0 - over) * 3.0;
    let (a, b) = (12.0 * D20, 1.7);
    let most = [0.42, 0.44].map(|d: f64| {
        let m = up * 1.15 * 1.15 / 2.0 + up * 1.15 * d;
        let x = (-10.0 * a + (100.0 * a * a + 20.0 * a * b * d).sqrt()) / b;
        m / (d - x / 3.0) / 12.0
    });
    let most = most[0].max(most[1]);
    // The bars are 2.9 m: pieces of 2 m, half a metre beside each other.
    let r = given("piece = \"2 m\"\n    piece_lap = \"500 mm\"");
    let m = method(&r, PAD_BELOW_LAPS);
    let c = &m.cases[0];
    near(of(c, "F"), most, 1e-6);
    near(of(c, "τ_b"), most / (PI * 0.02 * 0.5), 1e-6);
    near(of(c, "l_p"), 0.5, 1e-12);
    near(of(c, "s"), 0.0, 1e-12);
    assert!(c.ratio.is_none() && c.parts.iter().filter(|p| p.governs).count() == 1);
    // It stays not on the safe side until a design code has judged it.
    let open = |a: &Assumption| a.here && a.text.contains("no design code has judged it");
    assert!(m.assumptions.iter().any(open));
    assert!(says(&r, "looked at by themselves") && !says(&r, "nothing is said of laps"));
    // Without the longest piece every bar is taken as lapped.
    let r = given("piece_lap = \"500 mm\"");
    near(of(&method(&r, PAD_BELOW_LAPS).cases[0], "F"), most, 1e-6);
    // Long enough: none is lapped. Too short, and no lap given: said.
    let r = given("piece = \"6 m\"\n    piece_lap = \"500 mm\"");
    assert!(none(&r) && says(&r, "none of these bars is lapped"));
    assert!(!ends(&r).iter().any(|a| a.here && a.text.contains("lap")));
    let r = given("piece = \"2 m\"");
    assert!(none(&r) && says(&r, "how far two pieces lie beside each other is not given"));
    let r = run(PAD, &pushed);
    assert!(none(&r) && says(&r, "nothing is said of laps"));

    // A block: the most its bars pull with anywhere, never less than where
    // their ends are looked at.
    let pieces = "piece = \"1.5 m\"\n    piece_lap = \"400 mm\"";
    let turned = [load([20e3, 0.0, 0.0], [0.0, 60e3, 0.0])];
    let r = run(&lapped(BLOCK_OF_4, "number = 4", pieces), &turned);
    let c = &method(&r, BLOCK_LAPS).cases[0];
    near(of(c, "τ_b"), of(c, "F") / (PI * 0.02 * 0.4), 1e-9);
    assert!(of(c, "F") >= of(&method(&r, BLOCK_ENDS).cases[0], "F"));
}

/// The way round the casing of 140 mm of a pile of [`piled`], m: a polygon of 48
/// corners on it.
fn way_round() -> f64 {
    48.0 * 0.14 * (PI / 48.0).sin()
}

/// [`piled`] with its heads at `at`.
fn piled_at(at: &str) -> String {
    let text = piled("head = \"hinged\"");
    let from = text.find("at = [[").unwrap();
    let to = from + text[from..].find('\n').unwrap();
    format!("{}at = [{at}]{}", &text[..from], &text[to..])
}

/// The section `r` round the middle of a head `a` from two edges that goes to
/// both of them: `a` to either and a quarter of the way round it, by hand along the diagonal of
/// the corner, to which it is alike on both sides. Its length, how far the head
/// is beside its middle, and the largest shear per metre of a force of 1:
/// 1/u + e·s/I.
fn to_a_corner(a: f64, r: f64) -> [f64; 3] {
    // (Pieces of it: how far along the diagonal from the corner, how long.)
    let part = |k: i32| (f64::from(k) + 0.5) / 1000.0;
    let straight = (0..1000).map(|k| ((a * part(k) + a + r) / 2_f64.sqrt(), a / 1000.0));
    let bend = (0..1000).map(|k| {
        let (sin, cos) = (PI / 2.0 * part(k)).sin_cos();
        (
            (2.0 * a + r * (cos + sin)) / 2_f64.sqrt(),
            PI / 2.0 * r / 1000.0,
        )
    });
    let all: Vec<(f64, f64)> = straight.clone().chain(straight).chain(bend).collect();
    let u: f64 = all.iter().map(|(_, l)| l).sum();
    let middle = all.iter().map(|(s, l)| s * l).sum::<f64>() / u;
    let i: f64 = all.iter().map(|(s, l)| (s - middle).powi(2) * l).sum();
    let e = 2_f64.sqrt() * a - middle;
    let ends = [(a + r) / 2_f64.sqrt(), 2_f64.sqrt() * a + r];
    let most = ends.map(|s| (1.0 / u + e * (s - middle) / i).abs());
    [u, e.abs(), most[0].max(most[1])]
}

/// Four piles with 0.5 m of concrete above them, its bars below only, the upper
/// of them 420 mm under its top; 1 m from the edges. The way all round a head,
/// 0.44 m, is the weakest through the pad.
#[test]
fn a_pile_through_its_pad() {
    let all = weights().1;
    let through = |r: &Results| method(r, PAD_PILES).cases[0].clone();
    for (force, deep) in [(-900e3, 0.5), (6000e3, 0.42)] {
        let load = [load([0.0, 0.0, force], [0.0; 3])];
        let each = (all - force) / 4.0;
        let inner =
            r#"["0.5 m", "0.5 m"], ["-0.5 m", "0.5 m"], ["-0.5 m", "-0.5 m"], ["0.5 m", "-0.5 m"]"#;
        let c = through(&run(&piled_at(inner), &load));
        near(of(&c, "P"), each, 1e-4);
        near(of(&c, "u"), way_round(), 1e-9);
        near(of(&c, "q"), each.abs() / way_round(), 1e-4);
        near(of(&c, "d"), deep, 1e-9);
        near(of(&c, "τ"), each.abs() / way_round() / deep, 1e-4);
        assert!(of(&c, "e") < 1e-9 && of(&c, "M") < 1.0);
        assert!(c.notes[0].starts_with("largest all round pile "), "{c:?}");
    }
    // It needs no bars, and what is left out is then only those there.
    let text = piled("");
    let bare = format!(
        "{}[concrete]{}",
        text.split("[footing.chimney_bars]").next().unwrap(),
        text.split("[concrete]").nth(1).unwrap()
    );
    let r = run(&bare, &[load([0.0, 0.0, 600e3], [0.0; 3])]);
    assert_eq!(r.inside[0].methods.len(), 1);
    near(of(&through(&r), "d"), 0.5, 1e-9);
    let heads = (r.not_calculated.iter()).find(|t| t.contains("round the piles' heads"));
    assert!(!heads.unwrap().contains("goes through"));
    // A pad without piles has none.
    let r = run(PAD, &[load([0.0, 0.0, -900e3], [0.0; 3])]);
    assert!(r.inside[0].methods.iter().all(|m| m.id != PAD_PILES));
}

/// Piles 0.3 m from two edges of a pad of 5.8 m each way, far from each other:
/// the weakest way through goes out to both edges, half the pad's height out
/// from the head, 0.32 m from its middle, where it is longer than at the head's
/// face and the force farther beside its middle.
#[test]
fn a_pile_near_a_corner_of_its_pad() {
    let at =
        r#"["2.6 m", "2.6 m"], ["-2.6 m", "2.6 m"], ["-2.6 m", "-2.6 m"], ["2.6 m", "-2.6 m"]"#;
    let wide = piled_at(at).replace("\"3 m\"", "\"5.8 m\"");
    let r = run(&wide, &[load([0.0, 0.0, -900e3], [0.0; 3])]);
    let c = &method(&r, PAD_PILES).cases[0];
    let [[_, _, face], [u, e, q]] = [0.07, 0.32].map(|r| to_a_corner(0.3, r));
    near(of(c, "u"), u, 2e-3);
    near(of(c, "e"), e, 2e-2);
    near(of(c, "q"), of(c, "P") * q, 5e-3);
    assert!(q > 1.2 * face && q > 1.2 / way_round());
    let said = &c.notes[0];
    assert!(said.contains("pad's edges") && said.contains("half the pad's height out"));
}

/// A pile under the chimney pushes into it, and its pull goes down round it.
#[test]
fn a_pile_under_the_chimney() {
    let one = piled_at(r#"["0 m", "0 m"]"#).replace("pad_carries = false", "");
    let push = run(&one, &[load([0.0, 0.0, -900e3], [0.0; 3])]);
    let c = &method(&push, PAD_PILES).cases[0];
    assert!(of(c, "τ") == 0.0 && c.notes[0].contains("stands under the chimney"));
    let pull = run(&one, &[load([0.0, 0.0, 900e3], [0.0; 3])]);
    let c = &method(&pull, PAD_PILES).cases[0];
    near(of(c, "q"), -of(c, "P") / way_round(), 1e-9);
}

/// Two heads 0.2 m apart, far from the edges: once round both is less than
/// twice round one, 2 P over 0.84 m against P over 0.44 m.
#[test]
fn piles_near_each_other_go_through_together() {
    let at =
        r#"["0.9 m", "0.1 m"], ["0.9 m", "-0.1 m"], ["-0.9 m", "0.1 m"], ["-0.9 m", "-0.1 m"]"#;
    let wide = piled_at(at).replace("\"3 m\"", "\"5.8 m\"");
    let r = run(&wide, &[load([0.0, 0.0, 6000e3], [0.0; 3])]);
    let c = &method(&r, PAD_PILES).cases[0];
    near(of(c, "u"), way_round() + 0.4, 1e-9);
    // (With what lies on the pad between them, which pushes it the same way.)
    let on_it = (FRAC_PI_4 * 0.14 * 0.14 + 0.2 * 0.14) * weights().0;
    let q = (on_it - of(c, "P")) / (way_round() + 0.4);
    near(of(c, "q"), q, 1e-5);
    assert!(q > 0.5 * -of(c, "P") / way_round());
    assert!(c.notes[0].contains("2 piles together"), "{:?}", c.notes);
}

/// A head held in the pad turns the way round it: M / (π r²) per metre at its
/// edge, by the moments the piles' bending finds.
#[test]
fn a_held_head_turns_the_way_round_it() {
    let r = run(
        &piled("head = \"fixed\""),
        &[load([90e3, 0.0, -900e3], [0.0; 3])],
    );
    let c = &method(&r, PAD_PILES).cases[0];
    let states = r.feet[0].methods.iter().flat_map(|m| &m.cases[0].base);
    let most = (states.flat_map(|b| &b.piles))
        .map(|p| p.up.abs() / (PI * 0.14) + p.turns[0].hypot(p.turns[1]) / (PI * 0.07 * 0.07))
        .fold(0.0, f64::max);
    near(of(c, "q"), most, 1e-2);
    assert!(of(c, "M") > 1e3 && most > 1.2 * of(c, "P") / (PI * 0.14));
}

/// Two piles 0.2 m apart of which one pushes and one pulls, far from the edges
/// and from the others: round both at once their forces nearly cancel, and what
/// turns that section is all shear, by hand F/u + M·c/I with the lines' second
/// moment I, two straight ones and two half circles. It says so, and gives its
/// mean.
#[test]
fn piles_that_push_and_pull_in_one_section() {
    let at =
        r#"["0.9 m", "0.1 m"], ["0.9 m", "-0.1 m"], ["-0.9 m", "0.1 m"], ["-0.9 m", "-0.1 m"]"#;
    let wide = piled_at(at).replace("\"3 m\"", "\"5.8 m\"");
    let r = run(&wide, &[load([0.0, 0.0, 1700e3], [100e3, 0.0, 0.0])]);
    let c = &method(&r, PAD_PILES).cases[0];
    assert!(c.notes[0].contains("2 piles together"), "{:?}", c.notes);
    let u = way_round() + 0.4;
    let i = 4.0 * 0.1_f64.powi(3) / 3.0
        + 2.0 * 0.07 * (0.01 * PI + 4.0 * 0.1 * 0.07 + 0.0049 * FRAC_PI_2);
    let by_hand = |p: &[OnHead]| {
        let push: f64 = p.iter().map(|p| p.up).sum();
        let turn: f64 = p.iter().map(|p| p.up * p.at[1]).sum();
        push.abs() / u + turn.abs() * 0.17 / i
    };
    let most = (r.feet[0].methods.iter().flat_map(|m| &m.cases[0].base))
        .flat_map(|b| b.piles.chunks(2))
        .map(by_hand)
        .fold(0.0, f64::max);
    near(of(c, "q"), most, 2e-2);
    near(of(c, "u"), u, 1e-9);
    // Its mean is a small part of it, and both stand there with why.
    let through = c.value("V").unwrap_or(of(c, "P")).abs();
    near(of(c, "τ_m"), through / (u * of(c, "d")), 1e-9);
    assert!(of(c, "τ") > 5.0 * of(c, "τ_m"));
    assert!(c.values[0].symbol == "τ" && c.values[1].symbol == "τ_m");
    let why = "some of these piles push and others pull";
    assert!(c.notes.iter().any(|n| n.starts_with(why)), "{:?}", c.notes);
    let said = summary(&r);
    let line = (said.iter())
        .find(|l| l.contains("a pile through it"))
        .unwrap();
    assert!(
        line.ends_with("some of its piles push, others pull"),
        "{line}"
    );
    // Piles that all pull say nothing of it.
    let r = run(&wide, &[load([0.0, 0.0, 6000e3], [0.0; 3])]);
    let c = &method(&r, PAD_PILES).cases[0];
    assert!(!c.notes.iter().any(|n| n.starts_with(why)), "{:?}", c.notes);
    near(of(c, "τ_m"), of(c, "τ"), 0.05);
}

/// Two piles in a row hold no moment about it: no force of theirs is known
/// then, and the load case has that as its reason. Without one a design code
/// would be told that nothing acts there.
#[test]
fn piles_that_do_not_hold_the_pad_give_no_stress_but_the_reason() {
    let row = piled_at(r#"["0.9 m", "0 m"], ["-0.9 m", "0 m"]"#);
    let down = [0.0, 0.0, -300e3];
    let r = run(&row, &[load(down, [0.0; 3]), load(down, [900e3, 0.0, 0.0])]);
    let [held, not] = &method(&r, PAD_PILES).cases[..] else {
        panic!()
    };
    assert!(held.open.is_none() && of(held, "τ") > 0.0);
    assert!(not.values.is_empty());
    let why = not.open.as_ref().unwrap();
    assert!(why.contains("holds no moment about itself"), "{why}");
}
