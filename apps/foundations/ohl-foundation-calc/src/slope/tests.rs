// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Published examples, slopes by hand, and what must not change F.

use std::time::Duration;

use ohl_core::budget::Budget;
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::{GroundProfile, height_on};
use ohl_foundation_model::loads::{CaseLoads, Foot, FootLoad, SupportLoads};

use super::section::{Section, Soil, Stands, Station};
use super::slices::{Pull, Solver};
use super::worst::{FINE, Found, Grid, Look, Room, USED};
use super::*;

/// c in kPa, φ in degrees, γ in kN/m³.
fn soil([cohesion, angle, weight]: [f64; 3]) -> Soil {
    Soil {
        dry: weight * 1e3,
        wet: weight * 1e3,
        cohesion: cohesion * 1e3,
        friction: angle.to_radians().tan(),
    }
}

/// From points of the surface, the undersides and the water, downhill to the
/// right.
fn section(
    top: &[[f64; 2]],
    under: &[&[[f64; 2]]],
    soils: &[[f64; 3]],
    water: Option<f64>,
) -> Section {
    let mut at: Vec<f64> = (top.iter())
        .chain(under.iter().copied().flatten())
        .map(|p| p[0])
        .collect();
    at.sort_by(f64::total_cmp);
    at.dedup();
    let at = (at.into_iter())
        .map(|s| {
            let surface = height_on(top, s);
            let mut above = surface;
            Station {
                s,
                surface,
                water: water.map_or(-1e6, |deep| surface - deep),
                under: (under.iter())
                    .map(|u| {
                        above = height_on(u, s).min(above);
                        above
                    })
                    .collect(),
            }
        })
        .collect();
    Section {
        at,
        soils: soils.iter().map(|s| soil(*s)).collect(),
    }
}

/// The lowest of the round bodies and of those along each underside.
fn lowest(look: &Look, grid: &Grid) -> Found {
    let mut room = Room::default();
    let mut out = Found::default();
    let layers = look.section.at[0].under.len();
    for along in std::iter::once(None).chain((0..layers).map(Some)) {
        out.take(look.worst(grid, along, &mut room, &|| true));
    }
    out
}

fn factor(look: &Look, grid: &Grid) -> f64 {
    lowest(look, grid).worst.unwrap().solved.factor
}

const TWICE: Grid = Grid {
    ends: 48,
    deep: 24,
    ..USED
};

/// The 1 in 2 slope of the ACADS examples 1(a) and 1(c), 10 m high: P. S. K.
/// Giam and I. B. Donald, 1989. Downhill to the right.
const SLOPE: [[f64; 2]; 4] = [[-70.0, 35.0], [-50.0, 35.0], [-30.0, 25.0], [-20.0, 25.0]];

fn published(section: &Section) -> Look<'_> {
    Look {
        section,
        begins: [-40.0, -70.0],
        ends: [-40.0, -20.0],
        lowest: 20.0,
        stands: &[],
        holds: None,
        under: None,
        before: None,
        pull: Pull::Counted,
    }
}

fn three_soils() -> Section {
    section(
        &SLOPE,
        &[
            &[
                [-70.0, 31.0],
                [-54.0, 31.0],
                [-50.0, 29.0],
                [-40.0, 27.0],
                [-30.0, 25.0],
            ],
            &[[-70.0, 24.0], [-52.0, 24.0], [-40.0, 27.0], [-30.0, 25.0]],
        ],
        &[[0.0, 38.0, 19.5], [5.3, 23.0, 19.5], [7.2, 20.0, 19.5]],
        None,
    )
}

#[test]
fn published_slopes_lie_between_their_bounds() {
    // (The bounds: limit analysis with finite elements, printed with the same
    // examples in two verification manuals. Above the upper one is the
    // unsafe direction.)
    let one = section(&SLOPE, &[], &[[3.0, 19.6, 20.0]], None);
    for (section, [low, high]) in [(one, [0.978, 0.984]), (three_soils(), [1.352, 1.365])] {
        let look = published(&section);
        let f = factor(&look, &USED);
        assert!(f < high && f > low, "{f} between {low} and {high}");
        // As calculated here, the head cracked: not above either.
        let cracks = Look {
            pull: Pull::CracksFull,
            ..look
        };
        assert!(factor(&cracks, &USED) <= f * 1.001);
        // A grid twice as fine changes it by less than it is stopped at.
        let fine = factor(&look, &TWICE);
        assert!((fine / f - 1.0).abs() < FOUND_TO, "{f}, {fine}");
    }
}

/// The manual's hand formula for a slope without end, γ d the ground above
/// the base and u the water's pressure on it.
fn without_end([cohesion, angle, weight]: [f64; 3], slope: f64, deep: f64, water: f64) -> f64 {
    let (sin, cos) = slope.sin_cos();
    let above = weight * 1e3 * deep;
    (cohesion * 1e3 + (above * cos * cos - water) * angle.to_radians().tan()) / (above * sin * cos)
}

#[test]
fn a_slope_without_end_by_hand_dry_and_wet() {
    // FHWA NHI-06-088, section 6.2: a sheet of ground sliding along the
    // slope. 2 m thick here and 2 km long, its ends do not matter much.
    let slope = 20f64.to_radians();
    let of = |s: f64, deep: f64| [s, -s * slope.tan() - deep];
    let top = [of(-50.0, 0.0), of(2050.0, 0.0)];
    let sheet = [
        of(0.0, 0.0),
        of(10.0, 2.0),
        of(1990.0, 2.0),
        of(2000.0, 0.0),
    ];
    let solve = |values: [f64; 3], water: Option<f64>| {
        let section = section(&top, &[], &[values], water);
        let (mut cuts, mut slices) = (Vec::new(), Vec::new());
        assert!(section.cut(&sheet, FINE as f64, &[], &mut cuts, &mut slices));
        Solver::default()
            .spencer(&mut slices, Pull::Counted)
            .unwrap()
            .factor
    };
    for (values, water, pressure) in [
        ([0.0, 34.0, 19.0], None, 0.0),
        ([6.0, 25.0, 19.0], None, 0.0),
        // Water 0.5 m deep, and at the surface: its full depth presses.
        ([0.0, 34.0, 19.0], Some(0.5), 1.5),
        ([6.0, 25.0, 19.0], Some(0.0), 2.0),
    ] {
        let hand = without_end(values, slope, 2.0, pressure * 9806.65);
        let f = solve(values, water);
        assert!(
            (f / hand - 1.0).abs() < 0.005,
            "{values:?} {water:?}: {f}, by hand {hand}"
        );
    }
    // Dry and without cohesion: tan φ / tan θ, whatever its depth.
    let hand = 34f64.to_radians().tan() / slope.tan();
    assert!((without_end([0.0, 34.0, 19.0], slope, 2.0, 0.0) - hand).abs() < 1e-12);
}

#[test]
fn a_block_between_two_wedges_by_hand() {
    // The bank of FHWA NHI-06-088, example 6-3: 20 ft high, 1 in 2, on 10 ft of
    // the same sand and 1 ft of soft clay. The manual divides forces, (16.0 +
    // 16.5) / 16.5 = 1.97; here F divides every strength. Three blocks, each
    // in equilibrium of forces, the forces between them with one slope: what
    // each asks of the others, and they come to nothing at F.
    let sand = 30f64.to_radians().tan();
    const LEVEL: f64 = 1.458_976;
    let steep = (45f64.to_radians() + 0.5 * (sand / LEVEL).atan()).tan();
    let gap = |f: f64, lean: f64| {
        let of = |down: f64, base: f64, grips: f64, friction: f64| {
            let (s, c) = (base - lean).sin_cos();
            (down * base.sin() - grips / f - down * base.cos() * friction / f)
                / (c + s * friction / f)
        };
        // (Kip and ft: the wedge that drives, the clay below the bank, the
        // wedge at the foot.)
        of(0.11 * 450.0 / steep, steep.atan(), 0.0, sand)
            + of(1.0, 0.0, 0.4 * 40.0, 0.0)
            + of(0.11 * 50.0 * steep, -(1.0 / steep).atan(), 0.0, sand)
    };
    // With level forces: Rankine's pressures, K_p γ 10² / 2 + 0.4 · 40 / F =
    // K_a γ 30² / 2.
    let rankine = |f: f64| {
        let k = (45f64.to_radians() + 0.5 * (sand / f).atan()).tan().powi(2);
        k * 0.11 * 50.0 + 16.0 / f - 0.11 * 450.0 / k
    };
    assert!(rankine(LEVEL).abs() < 1e-4 && gap(LEVEL, 0.0).abs() < 1e-4);
    // The same body in slices, in kip and ft as if they were N and m.
    let top = [[-90.0, 30.0], [-40.0, 30.0], [0.0, 10.0], [90.0, 10.0]];
    let mut section = section(
        &top,
        &[&[[-90.0, 0.0], [90.0, 0.0]]],
        &[[0.0, 30.0, 0.11e-3], [0.4e-3, 0.0, 0.11e-3]],
        None,
    );
    section.at.iter_mut().for_each(|a| a.water = -1e6);
    let base = [
        [-40.0 - 30.0 / steep, 30.0],
        [-40.0, 0.0],
        [0.0, 0.0],
        [10.0 * steep, 10.0],
    ];
    let (mut cuts, mut slices) = (Vec::new(), Vec::new());
    assert!(section.cut(&base, 96.0, &[], &mut cuts, &mut slices));
    let solved = Solver::default()
        .spencer(&mut slices, Pull::Counted)
        .unwrap();
    // Moments in equilibrium too give the forces a slope: the block holds more.
    assert!(solved.factor > LEVEL && solved.inclination > 0.0);
    let off = gap(solved.factor, solved.inclination);
    assert!(off.abs() < 1e-4, "{off} {solved:?}");
}

/// A slope with a weak layer in it, and room for a foundation in the middle.
fn layered() -> Section {
    let of = |deep: f64| {
        [
            [-60.0, 14.0 - deep],
            [-35.0, 14.0 - deep],
            [35.0, -14.0 - deep],
            [60.0, -14.0 - deep],
        ]
    };
    section(
        &of(0.0),
        &[&of(4.0), &of(5.0)],
        &[[4.0, 30.0, 19.0], [6.0, 17.0, 18.0], [5.0, 34.0, 21.0]],
        Some(3.0),
    )
}

/// A second underside all but on each, nothing changing between them: a body
/// is cut into slices along the slope, not across the layers, so there is
/// nothing to use up the digits.
#[test]
fn undersides_close_together_change_nothing() {
    let once = factor(&with(&layered(), &[]), &USED);
    for thick in [1e-2, 1e-3, 1e-4, 1e-5, 1e-6, 1e-9] {
        let mut twice = layered();
        for at in &mut twice.at {
            let [a, b] = at.under[..] else { unreachable!() };
            at.under = vec![a, a - thick, b, b - thick];
        }
        let [a, b, c] = twice.soils[..] else {
            unreachable!()
        };
        twice.soils = vec![a, b, b, c, c];
        let f = factor(&with(&twice, &[]), &USED);
        assert!((f / once - 1.0).abs() < 1e-3, "{thick} m: {f}, {once}");
    }
}

fn stand(from: f64, load: [f64; 3]) -> Stands {
    Stands {
        from,
        to: from + 3.0,
        base: -2.5 - 0.4 * (from + 1.5),
        load,
    }
}

fn with<'a>(section: &'a Section, stands: &'a [Stands]) -> Look<'a> {
    Look {
        section,
        begins: [-1.5, -55.0],
        ends: [1.5, 55.0],
        lowest: -1e6,
        stands,
        holds: (!stands.is_empty()).then_some(0),
        under: None,
        before: None,
        pull: Pull::CracksFull,
    }
}

#[test]
fn a_load_off_the_slope_changes_nothing_one_on_it_does() {
    let section = layered();
    let own = [stand(-1.5, [60e3, 20e3, 40e3])];
    let f = factor(&with(&section, &own), &USED);
    // On level ground far below, no worst body reaches it.
    let far = Stands {
        from: 56.0,
        to: 59.0,
        base: -16.5,
        load: [900e3, 300e3, 0.0],
    };
    assert_eq!(
        factor(&with(&section, &[own[0], far]), &USED).to_bits(),
        f.to_bits()
    );
    let more = [stand(-1.5, [60e3, 220e3, 40e3])];
    let pushed = factor(&with(&section, &more), &USED);
    assert!(pushed < 0.98 * f, "{pushed} against {f}");
    // Twice as fine with a foundation on it.
    let fine = factor(&with(&section, &more), &TWICE);
    assert!((fine / pushed - 1.0).abs() < FOUND_TO, "{pushed}, {fine}");
}

#[test]
fn a_wide_strip_is_never_worse_than_the_narrow_ones_in_it() {
    // Two feet beside each other, the ground between them as wide as one:
    // one pulled up almost out of the ground and pushed downhill, one pressed
    // and pushed uphill, and others. The three narrow strips, and the wide one
    // with the mean loads, each with its own worst body.
    let section = layered();
    let f = |load: [f64; 3]| {
        let stands = [stand(-1.5, load)];
        factor(&with(&section, &stands), &USED)
    };
    let none = f([0.0; 3]);
    for (a, b) in [
        ([-120e3, -30e3, -80e3], [400e3, 90e3, 200e3]),
        ([-116e3, 149e3, 120e3], [-55e3, 3e3, 276e3]),
        ([200e3, 0.0, 300e3], [200e3, 150e3, -300e3]),
        ([0.0, 0.0, 0.0], [700e3, 250e3, 0.0]),
    ] {
        let wide = f([0, 1, 2].map(|i| (a[i] + b[i]) / 3.0));
        let narrow = f(a).min(f(b)).min(none);
        assert!(wide > narrow * (1.0 - FOUND_TO), "{wide} {narrow}");
    }
}

const PAD: &str = r#"
    id = "pad"
    [footing]
    length = "2.8 m"
    width = "2.8 m"
    pad_height = "0.5 m"
    chimney_width = "0.6 m"
    depth = "2.5 m"
    above_ground = "0.3 m"
    [footing.fill]
    origin = "assumed"
    weight = "18 kN/m3"
    weight_saturated = "20 kN/m3"
    friction_angle = "30 deg"
    [concrete]
    density = "2400 kg/m3"
"#;

/// Loam, a weak clay and gravel, all along with the surface.
fn ground(surface: &str, weak: f64) -> GroundProfile {
    GroundProfile::parse(&format!(
        r#"
        id = "G"
        version = 2
        origin = "assumed"
        {surface}
        [water]
        depth = "3 m"
        [[layer]]
        name = "Loam"
        to = "4 m"
        weight = "19 kN/m3"
        weight_saturated = "20 kN/m3"
        friction_angle = "30 deg"
        cohesion = "4 kPa"
        [[layer]]
        name = "Clay"
        to = "5 m"
        weight = "18 kN/m3"
        weight_saturated = "18 kN/m3"
        friction_angle = "{weak} deg"
        [[layer]]
        name = "Gravel"
        weight = "21 kN/m3"
        weight_saturated = "22 kN/m3"
        friction_angle = "36 deg"
        "#
    ))
    .unwrap()
}

/// Force right, ahead and up, kN, per foot and case; four legs, or one foot.
fn loads(cases: &[&[[f64; 3]]]) -> SupportLoads {
    let at: &[[f64; 3]] = match cases[0].len() {
        1 => &[[0.0; 3]],
        _ => &[
            [3.0, 3.0, 0.0],
            [-3.0, 3.0, 0.0],
            [-3.0, -3.0, 0.0],
            [3.0, -3.0, 0.0],
        ],
    };
    SupportLoads {
        format: "ohl-support-loads".into(),
        version: 1,
        software: "test".into(),
        structure: "T1".into(),
        feet: (at.iter().zip(["A", "B", "C", "D"]))
            .map(|(p, id)| Foot {
                id: id.into(),
                position: *p,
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
                feet: (feet.iter())
                    .map(|f| FootLoad {
                        force: f.map(|v| 1e3 * v),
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
    }
}

/// A coarse grid, where only what is done with it matters.
const COARSE: Grid = Grid {
    ends: 10,
    deep: 5,
    apart: 2,
    until: 0.05,
    moved: 1,
};

fn run_with(ground: &GroundProfile, loads: &SupportLoads, budget: &Budget) -> Slope {
    let foundation = FoundationType::parse(PAD).unwrap();
    let input = Input {
        foundation: &foundation,
        ground,
        loads,
        rotation_limit: None,
        software: "test",
    };
    let run = Run {
        budget,
        slower: None,
        progress: &|done, of| assert!(done <= of),
    };
    calculate_on(&input, run, &COARSE)
}

fn run(ground: &GroundProfile, loads: &SupportLoads) -> Slope {
    let out = run_with(
        ground,
        loads,
        &Budget::new().time_limit(Duration::from_secs(300)),
    );
    assert!(out.finished(), "{:?} {:?}", out.missing, out.stopped);
    out
}

const LENGTHS: &str = r#"surface = { downhill = "30 m", uphill = "20 m" }"#;

#[test]
fn the_same_slope_turned_round_has_the_same_factor() {
    // Falling right, ahead and left, the loads turned with it.
    let mut all = Vec::new();
    for (way, push) in [
        (90, [40.0, 0.0, -100.0]),
        (0, [0.0, 40.0, -100.0]),
        (270, [-40.0, 0.0, -100.0]),
    ] {
        let ground = ground(
            &format!("slope = \"18 deg\"\nslope_direction = \"{way} deg\"\n{LENGTHS}"),
            17.0,
        );
        let out = run(&ground, &loads(&[&[push]]));
        let (_, _, body) = out.lowest().unwrap();
        all.push((body.factor, out.by_itself.factor().unwrap()));
        let off = (body.way.to_degrees() - f64::from(way) + 540.0).rem_euclid(360.0) - 180.0;
        assert!(off.abs() < 40.0, "{off}");
    }
    for f in &all[1..] {
        assert!(
            (f.0 / all[0].0 - 1.0).abs() < 1e-6 && (f.1 / all[0].1 - 1.0).abs() < 1e-6,
            "{all:?}"
        );
    }
}

#[test]
fn every_foot_and_load_case_is_looked_at_the_worst_pull_and_push_first() {
    let slope = format!("slope = \"18 deg\"\nslope_direction = \"90 deg\"\n{LENGTHS}");
    let ground = ground(&slope, 17.0);
    let quiet = [[5.0, 0.0, -80.0]; 4];
    // Foot A is pulled up most in case 1, pushed downhill most in case 2.
    let mut pulled = quiet;
    pulled[0] = [-20.0, 0.0, 150.0];
    let mut pushed = quiet;
    pushed[0] = [90.0, 0.0, -50.0];
    let loads = loads(&[&quiet, &pulled, &pushed]);
    let foundation = FoundationType::parse(PAD).unwrap();
    let input = Input {
        foundation: &foundation,
        ground: &ground,
        loads: &loads,
        rotation_limit: None,
        software: "test",
    };
    let strips = strips(&input).unwrap();
    let tasks = strips.tasks(&loads, &Once::of(&loads));
    // What the time is estimated by is near what is done.
    let size = size(&foundation, &ground, 4, 3) / ground.layers.len() as f64;
    let share = size / tasks.len() as f64;
    assert!((0.8..1.25).contains(&share), "{size}, {}", tasks.len());
    let first: Vec<_> = (tasks.iter())
        .take_while(|t| strips.all[t.strip].foot.is_none() || t.under != Under::Case(0))
        .filter(|t| strips.all[t.strip].foot == Some(0))
        .map(|t| t.under)
        .collect();
    assert!(
        first.contains(&Under::Case(1)) && first.contains(&Under::Case(2)),
        "{first:?}"
    );
    for foot in 0..4 {
        for under in [
            Under::Nothing,
            Under::Foundation,
            Under::Case(0),
            Under::Case(1),
            Under::Case(2),
        ] {
            let ways = (tasks.iter())
                .filter(|t| strips.all[t.strip].foot == Some(foot) && t.under == under);
            assert!(ways.count() >= 11);
        }
    }
    let out = run(&ground, &loads);
    let a = &out.feet[0];
    let of = |k: usize| a.cases[k].factor().unwrap();
    assert!(
        of(2) < of(0),
        "pushed downhill: {} against {}",
        of(2),
        of(0)
    );
    // The body names who stands on it, and can be drawn.
    let body = a.cases[2].body.as_ref().unwrap();
    assert!(
        body.feet.contains(&"A".to_owned()) && body.drawn.slices.len() > 12,
        "{body:?}"
    );
    assert!(body.words().contains("2.8 m wide") || body.width > 2.8);
    // For a plugin: 1 / F, the worst of with and without the loads and beside.
    let m = out.method(0, &loads);
    assert_eq!((m.id, m.cases.len()), (ID, 3));
    let [without, beside] = [&a.without, &a.beside].map(|o| o.factor().unwrap());
    let least = of(2).min(without).min(beside);
    assert!((m.cases[2].ratio.unwrap() - 1.0 / least).abs() < 1e-12);
}

#[test]
fn over_a_weak_layer_on_level_ground_it_goes_where_it_is_pushed() {
    // 100 kN down and 180 kN to one side, on 30° sand over clay with 6°.
    let ground = ground("slope = \"0 deg\"", 6.0);
    let out = run(
        &ground,
        &loads(&[&[[180.0, 0.0, -100.0]], &[[0.0, -180.0, -100.0]]]),
    );
    for (case, way) in [(0, 90.0), (1, 180.0)] {
        let body = out.feet[0].cases[case].body.as_ref().unwrap();
        assert!((body.way.to_degrees() - way).abs() < 1e-6, "{body:?}");
    }
    // Nothing pushes it without the loads, nor the ground by itself.
    assert_eq!(
        (out.feet[0].without.factor(), out.by_itself.factor()),
        (None, None)
    );
    assert_eq!(out.feet[0].without.open, None);
}

#[test]
fn stopped_or_not_given_there_is_no_result() {
    let slope = format!("slope = \"18 deg\"\nslope_direction = \"90 deg\"\n{LENGTHS}");
    let loads = loads(&[&[[40.0, 0.0, -100.0]]]);
    let out = run_with(
        &ground(&slope, 17.0),
        &loads,
        &Budget::new().time_limit(Duration::ZERO),
    );
    assert!(!out.finished());
    let said = out.beside_the_verdict().unwrap();
    assert!(
        said.contains("NOT ON THE SAFE SIDE") && said.contains("not finished"),
        "{said}"
    );
    let m = out.method(0, &loads);
    assert!(m.cases.is_empty() && m.missing[0].contains("not finished"));
    // What is missing in the ground, each by its name.
    for (surface, says) in [
        ("", "slope of the surface"),
        ("slope = \"18 deg\"", "`surface`"),
        (LENGTHS, "slope of the surface"),
        (
            &format!("slope = \"18 deg\"\n{LENGTHS}"),
            "`slope_direction`",
        ),
    ] {
        let out = run_with(&ground(surface, 17.0), &loads, &Budget::new());
        assert!(
            out.missing[0].contains(says),
            "{surface}: {:?}",
            out.missing
        );
        assert!(out.beside_the_verdict().unwrap().contains(says));
    }
    let mut dry = ground(&slope, 17.0);
    dry.layers[1].weight_saturated = None;
    let out = run_with(&dry, &loads, &Budget::new());
    assert!(out.missing[0].contains("layer 2 (Clay)") && out.missing[0].contains("full of water"));
}

#[test]
fn a_slope_that_moves_stands_beside_the_verdict() {
    // Steeper than its weak layer holds.
    let slope = format!("slope = \"25 deg\"\nslope_direction = \"90 deg\"\n{LENGTHS}");
    let loads = loads(&[&[[40.0, 0.0, -100.0]]]);
    let out = run(&ground(&slope, 17.0), &loads);
    assert!(out.lowest().unwrap().2.factor < 1.0);
    let said = out.beside_the_verdict().unwrap();
    assert!(said.starts_with("THE SLOPE SLIDES"), "{said}");
    // An edge below the foundation is worse than the same slope going on.
    let with = |surface: &str| {
        let slope = format!("slope = \"15 deg\"\nslope_direction = \"90 deg\"\n{surface}");
        run(&ground(&slope, 25.0), &loads)
    };
    let even = with(LENGTHS);
    let edge = with(
        r#"surface = { points = [["-20 m", "5.36 m"], ["0 m", "0 m"], ["6 m", "-1.61 m"], ["11 m", "-7 m"], ["30 m", "-12.1 m"]] }"#,
    );
    assert!(edge.lowest().unwrap().2.factor < 0.95 * even.lowest().unwrap().2.factor);
    let evenly = |s: &Slope| {
        s.assumptions
            .iter()
            .any(|a| a.text.contains("taken as even"))
    };
    assert!(evenly(&even) && !evenly(&edge));
}

#[test]
fn bodies_without_an_answer_are_counted_and_never_hidden() {
    let slope = format!("slope = \"18 deg\"\nslope_direction = \"90 deg\"\n{LENGTHS}");
    let (ground, loads) = (ground(&slope, 17.0), loads(&[&[[40.0, 0.0, -100.0]]]));
    let foundation = FoundationType::parse(PAD).unwrap();
    let input = Input {
        foundation: &foundation,
        ground: &ground,
        loads: &loads,
        rotation_limit: None,
        software: "test",
    };
    let strips = strips(&input).unwrap();
    let task = *strips
        .tasks(&loads, &Once::of(&loads))
        .iter()
        .find(|t| matches!(t.under, Under::Case(_)))
        .unwrap();
    let found = strips.search(
        &strips.all[task.strip],
        &task,
        &loads.cases,
        &COARSE,
        &mut Room::default(),
        &|| true,
    );
    assert!(found.tally.bodies > 100 && found.tally.bodies >= found.tally.open());
    let of = |f: &Found| strips.outcome(std::iter::once((&task, f)), &input);
    let own = of(&found);
    let f = own.factor().unwrap();
    // The worst without a neighbour that has an answer: open, no F.
    let mut alone = found.clone();
    alone.worst.as_mut().unwrap().beside = [0, 6];
    let alone = of(&alone);
    assert_eq!(alone.factor(), None);
    assert!(alone.open.unwrap().contains("none beside it"));
    // One without an answer, lower by Bishop's formula: that counts.
    let mut lower = found.clone();
    let lower_doubt = Some(super::worst::Doubt {
        factor: 0.9 * f,
        base: found.worst.as_ref().unwrap().base.clone(),
    });
    lower.doubt.clone_from(&lower_doubt);
    let lower = of(&lower);
    assert!(lower.body.as_ref().unwrap().by_bishop);
    assert!((lower.factor().unwrap() - 0.9 * f).abs() < 1e-12);
    // Bishop's number alone is none.
    let mut alone = found.clone();
    alone.doubt.clone_from(&lower_doubt);
    alone.worst = None;
    let alone = of(&alone);
    assert_eq!(alone.factor(), None);
    assert!(alone.open.unwrap().contains("by Bishop's formula"));
    // None has an answer, and some could slide.
    let mut none = found.clone();
    (none.worst, none.doubt) = (None, None);
    none.tally.unsolved[Unsolved::Pulls as usize] = 7;
    assert!(of(&none).open.unwrap().contains("7 too much of the base"));
}

#[test]
fn the_ground_a_foundation_needs_is_taken_long() {
    // Coulomb's wedge in front of a wall 1 m deep pushed level, the surface
    // falling away from it: the base that gives the least resistance, and how
    // far it goes. Up to 3° below the friction angle.
    for angle in [17.0_f64, 27.0, 36.0] {
        let wedge = |slope: f64| {
            let falls = slope.to_radians().tan();
            let bases = (0..10_000).map(|i| (-slope + 0.01 * f64::from(i)).to_radians());
            (bases.skip(1))
                .take_while(|t| t + angle.to_radians() < PI / 2.0 - 0.01)
                .filter(|t| t + angle.to_radians() > 0.0)
                .map(|t| {
                    let far = 1.0 / (t.tan() + falls);
                    ((t + angle.to_radians()).tan() * far, far)
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .unwrap()
                .1
        };
        let friction = angle.to_radians();
        // On level ground Rankine's: tan(45° + φ/2).
        let level = (PI / 4.0 + friction / 2.0).tan();
        assert!((wedge(0.0) / level - 1.0).abs() < 1e-3);
        let twice = strips::needs(1.0, 0.0, friction);
        assert!((twice / (2.0 * level) - 1.0).abs() < 1e-12);
        assert!(wedge(angle - 3.0) < twice && wedge(angle - 3.0) > level);
    }
    // Prandtl's figure beside a base 1 m wide, without friction as wide as it.
    assert!((strips::needs(0.0, 1.0, 0.0) - 1.0).abs() < 1e-12);
    let by_hand = 60f64.to_radians().tan() * (PI / 2.0 * 30f64.to_radians().tan()).exp();
    assert!((strips::needs(0.0, 1.0, PI / 6.0) - by_hand).abs() < 1e-12);
}

#[test]
fn sand_that_slides_beside_the_foot_by_hand() {
    // Dry, without cohesion: tan φ / tan θ however thin the sheet, and lower
    // than with a foot in it, whose base lies deep in the slope's ground.
    let ground = GroundProfile::parse(&format!(
        r#"
        id = "S"
        version = 2
        origin = "assumed"
        slope = "20 deg"
        slope_direction = "90 deg"
        {LENGTHS}
        water = {{ none_down_to = "40 m" }}
        [[layer]]
        name = "Sand"
        weight = "19 kN/m3"
        weight_saturated = "20 kN/m3"
        friction_angle = "34 deg"
        "#
    ))
    .unwrap();
    let loads = loads(&[&[[0.0, 0.0, -50.0]]]);
    let out = run(&ground, &loads);
    let hand = 34f64.to_radians().tan() / 20f64.to_radians().tan();
    let (foot, under, body) = out.lowest().unwrap();
    assert_eq!((foot, under), (0, Under::Nothing));
    assert!(
        body.factor > 0.995 * hand && body.factor < 1.02 * hand,
        "{} {hand}",
        body.factor
    );
    assert!(out.lowest_on().unwrap().2.factor > body.factor);
    let m = out.method(0, &loads);
    assert!((m.cases[0].ratio.unwrap() - 1.0 / body.factor).abs() < 1e-12);
}

/// The bank of a stream among the examples, and the block.
fn bank() -> (FoundationType, GroundProfile) {
    let block = include_str!("../../../../../examples/foundations/block.ohlfo");
    let bank = include_str!("../../../../../examples/foundations/stream-bank.ohlgr");
    (
        FoundationType::parse(block).unwrap(),
        GroundProfile::parse(bank).unwrap(),
    )
}

fn run_on(foundation: &FoundationType, ground: &GroundProfile, loads: &SupportLoads) -> Slope {
    run_by(&COARSE, foundation, ground, loads)
}

fn run_by(
    grid: &Grid,
    foundation: &FoundationType,
    ground: &GroundProfile,
    loads: &SupportLoads,
) -> Slope {
    let input = Input {
        foundation,
        ground,
        loads,
        rotation_limit: None,
        software: "test",
    };
    let run = Run {
        budget: &Budget::new(),
        slower: None,
        progress: &|_, _| (),
    };
    let out = calculate_on(&input, run, grid);
    assert!(out.finished(), "{:?}", out.missing);
    out
}

#[test]
fn a_bank_that_slides_in_front_of_the_foot_counts() {
    let (block, bank) = bank();
    let loads = loads(&[&[[10.0, 0.0, -60.0]]]);
    let out = run_on(&block, &bank, &loads);
    let (_, under, body) = out.lowest().unwrap();
    let (_, _, on) = out.lowest_on().unwrap();
    assert_eq!(under, Under::Nothing);
    assert!(body.factor < 0.99 * on.factor);
    assert!(body.feet.is_empty() && body.near.as_ref().is_some_and(|n| n.foot == "A"));
    // A code whose limit lies between the two is not kept: its ratio is the
    // lower one's, and the other stands beside it.
    let m = out.method(0, &loads);
    let limit = 0.5 * (body.factor + on.factor);
    let c = &m.cases[0];
    assert!(c.ratio.unwrap() * limit > 1.0 && limit / on.factor < 1.0);
    let of = |symbol: &str| c.values.iter().find(|v| v.symbol == symbol).unwrap().value;
    assert_eq!((of("F"), of("F₁")), (body.factor, on.factor));
    assert!(out.farther().is_none(), "{:?}", out.notes);
    let said = out.in_short(&loads);
    let first = format!("F = {:.2} at its lowest, ", body.factor);
    let second = format!("{:.2} with foot A on it", on.factor);
    assert!(said.contains(&first) && said.contains(&second), "{said}");
}

#[test]
fn a_bank_far_away_is_only_said() {
    // Hardly falling at the foot; 60 m farther on a bank 6 m high.
    let ground = |foot: f64| {
        let points = format!(
            r#"points = [["-20 m", "0.7 m"], ["0 m", "0 m"], ["60 m", "-2.1 m"], ["{foot} m", "-8.1 m"], ["90 m", "-8.1 m"]]"#
        );
        let slope = "slope = \"2 deg\"\nslope_direction = \"90 deg\"";
        ground(&format!("{slope}\nsurface = {{ {points} }}"), 17.0)
    };
    let loads = loads(&[&[[10.0, 0.0, -100.0]]]);
    let bank = run(&ground(72.0), &loads);
    let far = bank.farther().unwrap();
    let (_, _, near) = bank.lowest().unwrap();
    // (What counts is a body from the foot down to the bank: that much ground
    // on level goes along only at a higher F.)
    assert!(far.factor > 1.0 && far.factor < 0.95 * near.factor);
    assert!(far.base[0][0] > 40.0, "{:?}", far.base);
    // Not in the ratio; said, with where it is.
    let m = bank.method(0, &loads);
    assert!((m.cases[0].ratio.unwrap() - 1.0 / near.factor).abs() < 1e-12);
    let note = bank.notes.iter().find(|n| n.contains("work its way back"));
    assert!(note.is_some_and(|n| n.contains("NOT ON THE SAFE SIDE") && n.contains("downhill")));
    assert!(
        !bank
            .beside_the_verdict()
            .is_some_and(|w| w.contains("SLIDES"))
    );
    // Below 1 it stands before everything.
    let steep = run(&ground(63.0), &loads);
    // (So short a bank lies between the steps of the grid over all of the slope,
    // which finds 0.70 there: the search round the bank finds a lower one.)
    assert!(steep.by_itself.factor().unwrap() < 0.68);
    // What counts slides within the ground the foot needs, also where the base
    // cracks farther down than it begins.
    let pad = FoundationType::parse(PAD).unwrap();
    for ground in [ground(72.0), ground(63.0)] {
        let input = Input {
            foundation: &pad,
            ground: &ground,
            loads: &loads,
            rotation_limit: None,
            software: "test",
        };
        let all = strips(&input).unwrap();
        let out = run(&ground, &loads);
        let body = out.feet[0].beside.body.as_ref().unwrap();
        let mut own = all.all.iter().filter(|s| s.foot == Some(0));
        let own = own
            .find(|s| s.way.rem_euclid(2.0 * PI) == body.way)
            .unwrap();
        let to = own.near(&all).unwrap()[1];
        assert!(
            body.crack.unwrap_or(body.base[0][0]) < to + 1e-6,
            "{body:?}"
        );
    }
    assert!(steep.farther().unwrap().factor < 1.0 && steep.lowest().unwrap().2.factor > 1.0);
    let said = steep.beside_the_verdict().unwrap();
    assert!(
        said.starts_with("THE SLOPE SLIDES away from the feet"),
        "{said}"
    );
}

#[test]
fn a_body_moved_across_the_slope_has_the_same_factor() {
    // Found through the structure's middle, put into the strip of each foot
    // where the surface is as high.
    let slope = format!("slope = \"18 deg\"\nslope_direction = \"60 deg\"\n{LENGTHS}");
    let (ground, loads) = (ground(&slope, 17.0), loads(&[&[[5.0, 0.0, -80.0]; 4]]));
    let pad = FoundationType::parse(PAD).unwrap();
    let input = Input {
        foundation: &pad,
        ground: &ground,
        loads: &loads,
        rotation_limit: None,
        software: "test",
    };
    let strips = strips(&input).unwrap();
    let solve = |strip: &Strip, base: &[[f64; 2]]| {
        let (mut cuts, mut slices) = (Vec::new(), Vec::new());
        assert!(strip.sections[0].cut(base, FINE as f64, &[], &mut cuts, &mut slices));
        let solved = Solver::default().spencer(&mut slices, Pull::CracksFull);
        solved.unwrap().factor
    };
    let itself = run(&ground, &loads).by_itself;
    let body = itself.body.as_ref().unwrap();
    let of = |foot: Option<usize>| {
        let mut all = strips.all.iter();
        all.find(|s| s.foot == foot && s.way.rem_euclid(2.0 * PI) == body.way)
            .unwrap()
    };
    let f = solve(of(None), &body.base);
    for foot in 0..4 {
        let mut beside = Outcome::default();
        strips.found_elsewhere(&mut beside, &itself, foot, &input);
        let moved = beside.body.unwrap();
        assert_eq!(moved.near.as_ref().unwrap().foot, loads.feet[foot].id);
        let again = solve(of(Some(foot)), &moved.base);
        assert!((again / f - 1.0).abs() < 1e-6, "{again} {f}");
    }
}

#[test]
fn ground_not_counted_on_weighs_on_a_body_beside_the_foot() {
    // Taken as having no strength it would slide by itself, at F = 0.
    let (block, bank) = bank();
    let top = include_str!("../../../../../examples/foundations/stream-bank.ohlgr")
        .replace("[surface]", "not_counted_to = \"0.8 m\"\n[surface]");
    let top = GroundProfile::parse(&top).unwrap();
    let loads = loads(&[&[[10.0, 0.0, -60.0]]]);
    let [all, less] = [&bank, &top].map(|g| run_on(&block, g, &loads));
    let of = |s: &Slope| s.feet[0].beside.factor().unwrap();
    assert!(
        of(&less) < of(&all) && of(&less) > 0.6 * of(&all),
        "{} {}",
        of(&less),
        of(&all)
    );
}

#[test]
fn a_long_body_held_together_as_no_ground_is_can_be_a_false_alarm() {
    // A bank 6 m high 40 m from the foot, at 63° and at 27°, and an even slope.
    let ground = |to: f64| {
        let points = format!(
            r#"points = [["-20 m", "0.7 m"], ["0 m", "0 m"], ["40 m", "-1.4 m"], ["{to} m", "-7.4 m"], ["90 m", "-7.4 m"]]"#
        );
        let slope = "slope = \"2 deg\"\nslope_direction = \"90 deg\"";
        ground(&format!("{slope}\nsurface = {{ {points} }}"), 17.0)
    };
    let loads = loads(&[&[[10.0, 0.0, -100.0]]]);
    let pad = FoundationType::parse(PAD).unwrap();
    // (The coarse grid does not find it.)
    let run = |ground: &GroundProfile| run_by(&USED, &pad, ground, &loads);
    let said = |s: &Slope| s.notes.iter().any(|n| n.contains("false alarm"));
    let steep = run(&ground(43.0));
    let (_, _, b) = steep.lowest().unwrap();
    let falls = b
        .too_steep
        .unwrap_or_else(|| panic!("{b:?} {:?}", steep.farther()));
    assert!(said(&steep) && b.inclination > falls + 0.17, "{b:?}");
    assert!(steep.in_short(&loads).contains("can be a false alarm"));
    // It counts all the same.
    assert!((steep.method(0, &loads).cases[0].ratio.unwrap() - 1.0 / b.factor).abs() < 1e-12);
    assert!(!said(&run(&ground(52.0))));
}

/// Four different load cases and two of them again under other names, at four
/// feet: every load case is listed, and all numbers are those of a run that
/// searches each one by itself, to the last digit.
#[test]
fn the_same_loads_are_searched_once_and_nothing_changes() {
    let ground = ground(
        &format!("slope = \"18 deg\"\nslope_direction = \"90 deg\"\n{LENGTHS}"),
        17.0,
    );
    // (The third as the first but for a fraction of a newton at one foot.)
    let of = |a: f64, last: f64| {
        [
            [10.0, 0.0, a],
            [10.0, 0.0, 40.0],
            [-5.0, 3.0, -90.0],
            [0.0, 0.0, last],
        ]
    };
    let [a, b, c, d] = [
        of(-60.0, 30.0),
        of(30.0, -60.0),
        of(-60.0, 30.000_001),
        of(0.0, 0.0),
    ];
    let twice = loads(&[&a, &b, &a, &c, &d, &b, &a]);
    // Each told apart by its weight's part, which this method does not read.
    let mut each = twice.clone();
    for (k, c) in each.cases.iter_mut().enumerate() {
        c.of_weight = c.feet.clone();
        c.of_weight[0].force[2] = -(k as f64);
    }
    let [once, each_out] = [&twice, &each].map(|l| run(&ground, l));
    let named: Vec<(&str, &str)> = (once.same_loads.iter())
        .map(|s| (s.case.as_str(), s.as_in.as_str()))
        .collect();
    let name = |k: usize| twice.cases[k].case.as_str();
    let own = [(name(2), name(0)), (name(5), name(1)), (name(6), name(0))];
    assert_eq!(named, own);
    assert!(each_out.same_loads.is_empty());
    let text = |s: &Slope| {
        serde_json::to_string(&(&s.feet, &s.by_itself, &s.tally, &s.assumptions)).unwrap()
    };
    assert_eq!(text(&once), text(&each_out));
    // What it takes to draw them is in no file.
    assert_eq!(once.feet, each_out.feet);
    let (m, n) = (once.method(1, &twice), each_out.method(1, &each));
    assert_eq!(m.cases.len(), 7);
    for (k, (x, y)) in m.cases.iter().zip(&n.cases).enumerate() {
        assert_eq!(x.title, name(k));
        assert_eq!(x.ratio.map(f64::to_bits), y.ratio.map(f64::to_bits));
        let says = x
            .notes
            .iter()
            .any(|n| n.starts_with("the same loads as load case"));
        assert_eq!(says, [2, 5, 6].contains(&k), "{:?}", x.notes);
        assert_eq!(x.notes.len(), y.notes.len() + usize::from(says));
    }
    assert!(
        (once.notes.iter()).any(|n| n.contains("searched once")),
        "{:?}",
        once.notes
    );
    // Without them: the same again.
    let few = run(&ground, &loads(&[&a, &b, &c, &d]));
    for (k, at) in [0, 1, 0, 2, 3, 1, 0].into_iter().enumerate() {
        for (x, y) in once.feet.iter().zip(&few.feet) {
            assert!(x.cases[k] == y.cases[at], "{k}");
        }
    }
}

/// So many load cases, so many of them the same, take as long as those that
/// differ; and one that differs in its weight's part alone counts by itself.
#[test]
fn the_time_goes_with_the_load_cases_that_differ() {
    let foundation = FoundationType::parse(PAD).unwrap();
    let ground = ground(
        &format!("slope = \"18 deg\"\nslope_direction = \"90 deg\"\n{LENGTHS}"),
        17.0,
    );
    let own = [[10.0, 0.0, -60.0]];
    let of = |l: &SupportLoads| {
        size_of(&Input {
            foundation: &foundation,
            ground: &ground,
            loads: l,
            rotation_limit: None,
            software: "test",
        })
    };
    let mut five = loads(&[&own, &own, &own, &own, &own]);
    assert_eq!(of(&five), size(&foundation, &ground, 1, 1));
    five.cases[3].of_weight = vec![FootLoad::default()];
    assert_eq!(of(&five), size(&foundation, &ground, 1, 2));
    // The limit: four times as long, never under 5 minutes.
    assert_eq!(allowed(10.0), Duration::from_secs(300));
    assert_eq!(allowed(1000.0), Duration::from_secs(4000));
}

/// The limit by the estimate is the one a search is cut short by, and what was
/// done says how long the whole takes.
#[test]
fn a_limit_by_the_estimate() {
    let ground = ground(
        &format!("slope = \"18 deg\"\nslope_direction = \"90 deg\"\n{LENGTHS}"),
        17.0,
    );
    let loads = loads(&[&[[10.0, 0.0, -60.0]]]);
    let foundation = FoundationType::parse(PAD).unwrap();
    let input = Input {
        foundation: &foundation,
        ground: &ground,
        loads: &loads,
        rotation_limit: None,
        software: "test",
    };
    // (Its own limit does not count beside it.)
    let budget = Budget::new().time_limit(Duration::ZERO);
    let of = |slower| {
        let run = Run {
            budget: &budget,
            slower,
            progress: &|_, _| (),
        };
        calculate_on(&input, run, &COARSE)
    };
    let done = of(Some(1.0));
    assert!(done.finished(), "{:?}", done.stopped);
    assert!((done.worked - size_of(&input)).abs() < 1e-9);
    let cut = of(None);
    assert!(!cut.finished() && cut.worked == 0.0);
    assert!(cut.method(0, &loads).cases.is_empty());
}

// The surface from the line's terrain.
mod terrain;

/// A cut `high` m high at `steep`, in one soil, its foot at 0.
fn cut_at(steep: f64, high: f64, soil: [f64; 3]) -> Section {
    let back = high / steep.tan();
    section(
        &[[-80.0, high], [-back, high], [0.0, 0.0], [60.0, 0.0]],
        &[],
        &[soil],
        None,
    )
}

/// A wedge on a plane from the foot of a cut, `strong` its cohesion (Pa) and
/// friction: K. Culmann's, here by its two balances of forces and the
/// flattest to the steepest plane.
fn wedge(steep: f64, high: f64, [cohesion, angle, weight]: [f64; 3]) -> (f64, f64) {
    let friction = angle.to_radians().tan();
    (1..4000)
        .map(|k| {
            let plane = steep * f64::from(k) / 4000.0;
            let (sin, cos) = plane.sin_cos();
            let long = high / sin;
            // (Its area: the triangle over the plane less the one before the
            // cut.)
            let down = weight * 1e3 * high * high / 2.0 * (1.0 / plane.tan() - 1.0 / steep.tan());
            let f = (cohesion * 1e3 * long + down * cos * friction) / (down * sin);
            (f, plane)
        })
        .fold((f64::INFINITY, 0.0), |a, b| if b.0 < a.0 { b } else { a })
}

/// A strip load on clay by the worst circle through its edge, over c.
fn by_circles() -> f64 {
    // Its middle right of the uphill edge by a, up by h, for a strip 1 wide
    // that turns downhill: q · (1/2 − a)… = c R² 2 θ.
    let mut least = f64::INFINITY;
    for i in 0..=400 {
        for j in 1..=400 {
            let (a, h) = (f64::from(i) * 5e-3, f64::from(j) * 5e-3);
            let r2 = a * a + h * h;
            let half = (r2.sqrt().recip() * h).acos();
            // (The load turns it about its middle over the lever a − 1/2,
            // the other way round.)
            let lever = a - 0.5;
            if lever > 0.0 {
                least = least.min(2.0 * half * r2 / lever);
            }
        }
    }
    least
}

/// The search from the edge of `cut`, or under a strip load.
fn seen(section: &Section, stands: &[Stands], pull: Pull, grid: &Grid) -> Found {
    let (begins, ends, lowest_at) = if stands.is_empty() {
        ([-0.02, -40.0], [-0.01, 20.0], -20.0)
    } else {
        ([-1.5, -20.0], [1.5, 20.0], -40.0)
    };
    lowest(
        &Look {
            section,
            begins,
            ends,
            lowest: lowest_at,
            stands,
            holds: (!stands.is_empty()).then_some(0),
            under: None,
            before: None,
            pull,
        },
        grid,
    )
}

/// What the program counts: the lowest with an answer, or one lower still by
/// Bishop's formula alone.
fn counts(found: &Found) -> f64 {
    let own = found.worst.as_ref().map(|w| w.solved.factor);
    let doubt = found.doubt.as_ref().map(|d| d.factor);
    own.into_iter().chain(doubt).fold(f64::INFINITY, f64::min)
}

/// Ground falling at `slope` from 1.5 m beside the middle of a strip load 3 m
/// wide of so many times c, clay of 50 kPa and `weight`, kN/m³.
fn strip_on(slope: f64, weight: f64, over: f64) -> (Section, [Stands; 1]) {
    let c = 50.0;
    let low = -30.0 * slope.tan();
    let top = [[-60.0, 0.0], [1.5, 0.0], [31.5, low], [60.0, low]];
    let load = [over * c * 1e3 * 3.0, 0.0, 0.0];
    let stands = Stands {
        from: -1.5,
        to: 1.5,
        base: 0.0,
        load,
    };
    (section(&top, &[], &[[c, 0.0, weight]], None), [stands])
}

/// A steep cut slides on a plane from its foot: K. Culmann 1866. No body
/// found may ask for more than that plane does. Without cracks, as he has it;
/// and as the program counts them, which is lower still.
#[test]
fn a_steep_cut_slides_no_later_than_on_culmanns_plane() {
    for (steep, soil, least) in [
        (60.0_f64, [10.0, 25.0, 19.0], 0.70),
        (75.0, [20.0, 0.0, 19.0], 0.82),
        (85.0, [10.0, 25.0, 19.0], 0.92),
    ] {
        let steep = steep.to_radians();
        let (plane, at) = wedge(steep, 5.0, soil);
        // By hand the lowest plane lies half way between the cut and the
        // friction called on, tan φ / F.
        let called = (soil[1].to_radians().tan() / plane).atan();
        assert!((at - 0.5 * (steep + called)).abs() < 1e-3, "{at}");
        let cut = cut_at(steep, 5.0, soil);
        let f = counts(&seen(&cut, &[], Pull::Counted, &USED)) / plane;
        assert!(f < 1.0 && f > least, "{f} of the plane's");
        let cracked = counts(&seen(&cut, &[], Pull::CracksFull, &USED)) / plane;
        assert!(cracked <= f * 1.001, "{cracked} {f}");
    }
}

/// A long strip load breaks level clay at (π + 2) c, L. Prandtl 1920; circles
/// alone say 5.52 c. Beside ground falling at β, without weight, his fan is
/// smaller by β: (π + 2 − 2 β) c. F must not be above 1 under those loads.
#[test]
fn a_load_alone_breaks_the_clay_under_it() {
    assert!((by_circles() - 5.52).abs() < 0.01, "{}", by_circles());
    for (fall, weight, least) in [(0.0_f64, 19.0, 0.8), (30.0, 0.01, 0.85)] {
        let slope = fall.to_radians();
        let known = PI + 2.0 - 2.0 * slope;
        let (section, stands) = strip_on(slope, weight, known);
        let found = seen(&section, &stands, Pull::Counted, &USED);
        let f = counts(&found);
        assert!(f < 1.0 && f > least, "falls {fall}°: {f}");
        if fall == 0.0 {
            // The round ones before their corners are moved.
            let round = found.worst.unwrap().steps[1] * known;
            assert!((5.4..5.65).contains(&round), "{round}");
        }
    }
}

#[test]
#[ignore = "a study: minutes, run in release"]
fn study_of_cuts() {
    for steep in [45.0_f64, 60.0, 75.0, 80.0, 85.0, 87.0, 89.0] {
        for soil in [[20.0, 0.0, 19.0], [10.0, 25.0, 19.0], [5.0, 38.0, 19.0]] {
            let steep = steep.to_radians();
            let (plane, at) = wedge(steep, 5.0, soil);
            let cut = cut_at(steep, 5.0, soil);
            for (name, pull, grid) in [
                ("no cracks", Pull::Counted, &USED),
                ("no cracks, twice as fine", Pull::Counted, &TWICE),
                ("as the program", Pull::CracksFull, &USED),
            ] {
                let took = std::time::Instant::now();
                let f = seen(&cut, &[], pull, grid);
                println!(
                    "{:.0}°, {soil:?}, {name}: over the plane's {plane:.4} (at {:.1}°) what counts \
                     {:.4}, with an answer {:.4}, by Bishop alone {:.4}; {:?}; {:.1} s",
                    steep.to_degrees(),
                    at.to_degrees(),
                    counts(&f) / plane,
                    f.worst
                        .as_ref()
                        .map_or(f64::NAN, |w| w.solved.factor / plane),
                    f.doubt.as_ref().map_or(f64::NAN, |d| d.factor / plane),
                    f.tally,
                    took.elapsed().as_secs_f64()
                );
            }
        }
    }
}

#[test]
#[ignore = "a study: minutes, run in release"]
fn study_of_strips() {
    println!("circles: {}", by_circles());
    for fall in [0.0_f64, 15.0, 30.0, 45.0] {
        let slope = fall.to_radians();
        let known = PI + 2.0 - 2.0 * slope;
        for weight in [0.01, 19.0] {
            for (name, pull, grid) in [
                ("no cracks", Pull::Counted, &USED),
                ("no cracks, twice as fine", Pull::Counted, &TWICE),
                ("as the program", Pull::CracksFull, &USED),
            ] {
                let took = std::time::Instant::now();
                let (section, stands) = strip_on(slope, weight, known);
                let f = seen(&section, &stands, pull, grid);
                let round = f.worst.as_ref().map_or(f64::NAN, |w| w.steps[1]);
                println!(
                    "falls {fall}°, {weight} kN/m³, {name}: under {known:.3} c F {:.4}, before \
                     its corners moved {round:.4}; {:.1} s",
                    counts(&f),
                    took.elapsed().as_secs_f64()
                );
            }
        }
    }
}
