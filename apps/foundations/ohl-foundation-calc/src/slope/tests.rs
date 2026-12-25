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
    let tasks = strips.tasks(&loads);
    // What the time is estimated by is near what is done.
    let size = size(&foundation, &ground, 4, 3) / ground.layers.len() as f64;
    let share = size / tasks.len() as f64;
    assert!((0.8..1.25).contains(&share), "{size}, {}", tasks.len());
    let first: Vec<_> = (tasks.iter())
        .take_while(|t| strips.all[t.strip].foot.is_none() || t.case != Some(0))
        .filter(|t| strips.all[t.strip].foot == Some(0))
        .map(|t| t.case)
        .collect();
    assert!(
        first.contains(&Some(1)) && first.contains(&Some(2)),
        "{first:?}"
    );
    for foot in 0..4 {
        for case in [None, Some(0), Some(1), Some(2)] {
            let ways =
                (tasks.iter()).filter(|t| strips.all[t.strip].foot == Some(foot) && t.case == case);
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
    // For a plugin: 1 / F, the worse of with and without the loads.
    let m = out.method(0, &loads);
    assert_eq!((m.id, m.cases.len()), (ID, 3));
    let without = a.without.factor().unwrap();
    assert!((m.cases[2].ratio.unwrap() - 1.0 / of(2).min(without)).abs() < 1e-12);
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
        .tasks(&loads)
        .iter()
        .find(|t| t.case.is_some())
        .unwrap();
    let found = strips.search(&task, &loads, &COARSE, &mut Room::default(), &|| true);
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
