// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The surface taken from the line's terrain: invented ones whose right
//! surface is known.

use std::sync::Arc;

use ohl_foundation_model::boreholes::Site;
use ohl_foundation_model::relief::Relief;

use super::*;

/// 60 m to each side, a point every metre, with this height right of the
/// structure's middle and ahead of it.
fn relief(height: impl Fn(f64, f64) -> Option<f64>) -> Relief {
    let at = (-60..=60).flat_map(|y| (-60..=60).map(move |x| (f64::from(x), f64::from(y))));
    #[allow(clippy::cast_possible_truncation)]
    let cm = at.map(|(x, y)| height(x, y).map(|z| (100.0 * z).round() as i32));
    Relief::new(1.0, 60, [1.0, 2.0], Arc::new(cm.collect())).unwrap()
}

/// [`ground`] on this terrain, as a line hands it over.
fn on(ground: &GroundProfile, height: impl Fn(f64, f64) -> Option<f64>) -> GroundProfile {
    ground.on_relief(relief(height), &Site::default())
}

/// 8° down to 9 m from the middle, then a bank 5 m high at 30°, 3° below it.
fn bank_line() -> Vec<[f64; 2]> {
    let mut at = [-60.0, 60.0 * 8f64.to_radians().tan()];
    let mut out = vec![at];
    for (long, falls) in [(69.0, 8.0_f64), (8.66, 30.0), (100.0, 3.0)] {
        at = [at[0] + long, at[1] - long * falls.to_radians().tan()];
        out.push(at);
    }
    out
}

fn typed() -> String {
    let points: Vec<String> = (bank_line().iter())
        .map(|p| format!("[\"{} m\", \"{} m\"]", p[0], p[1]))
        .collect();
    format!("surface = {{ points = [{}] }}", points.join(", "))
}

fn said(s: &Slope, what: &str) -> bool {
    s.notes.iter().any(|n| n.contains(what))
}

/// The bank typed as points along its fall, and the same as a terrain: the
/// same F and the same way, whichever way the structure looks.
#[test]
fn a_bank_in_the_terrain_is_the_one_typed() {
    let line = bank_line();
    let slope = |way: f64, surface: &str| {
        ground(
            &format!("slope = \"8 deg\"\nslope_direction = \"{way} deg\"\n{surface}"),
            17.0,
        )
    };
    // Falling 90° from the line ahead, then with the structure turned.
    let push = |way: f64| {
        let (sin, cos) = way.to_radians().sin_cos();
        loads(&[&[[30.0 * sin, 30.0 * cos, -80.0]]])
    };
    let by_hand = run(&slope(90.0, &typed()), &push(90.0));
    let want = by_hand.lowest().unwrap().2.factor;
    for way in [90.0_f64, 53.0] {
        let (sin, cos) = way.to_radians().sin_cos();
        let there = on(&slope(way, ""), |x, y| {
            Some(height_on(&line, x * sin + y * cos))
        });
        let out = run(&there, &push(way));
        let (_, _, body) = out.lowest().unwrap();
        assert!(
            (body.factor / want - 1.0).abs() < 0.03,
            "{way}: {} {want}",
            body.factor
        );
        let off = (body.way.to_degrees() - way + 540.0).rem_euclid(360.0) - 180.0;
        assert!(off.abs() < 40.0, "{off}");
        assert!(said(&out, "the surface is the line's terrain"));
        assert!(said(&out, "The ways") || said(&out, "all round"));
        // Every direction was looked at beside each foot.
        assert_eq!(out.feet[0].beside.open, None);
    }
}

/// Level where the feet stand, a bank behind: no slope at the structure says
/// so, and it is found all the same.
#[test]
fn a_bank_behind_level_ground_is_found() {
    let level = ground("slope = \"0 deg\"", 17.0);
    let loads = loads(&[&[[10.0, 0.0, -80.0]]]);
    let bank = |x: f64, y: f64| {
        let far = (-0.8 * x - 0.6 * y - 8.0).clamp(0.0, 8.0);
        Some(-0.8 * far)
    };
    let out = run(&on(&level, bank), &loads);
    let (_, under, body) = out.lowest().unwrap();
    assert_eq!(under, Under::Nothing);
    // (Right −0.8 and ahead −0.6: 233° clockwise from ahead.)
    let off = (body.way.to_degrees() - 233.13_f64).abs();
    assert!(off < 25.0, "{}", body.way.to_degrees());
    // The same bank typed, along its fall.
    let points = "slope = \"0 deg\"\nslope_direction = \"233.13 deg\"\nsurface = { points = \
                  [[\"-60 m\", \"0 m\"], [\"8 m\", \"0 m\"], [\"16 m\", \"-6.4 m\"], [\"60 m\", \"-6.4 m\"]] }";
    let typed = run(&ground(points, 17.0), &loads);
    let want = typed.lowest().unwrap().2.factor;
    assert!(
        (body.factor / want - 1.0).abs() < 0.03,
        "{} {want}",
        body.factor
    );
    assert!(said(&out, "right below a foot") == said(&typed, "right below a foot"));
}

/// Nothing is put where the terrain has a hole: near a foot it stays open and
/// no code can call it kept, farther away it is said, under a foot there is no
/// result.
#[test]
fn a_hole_in_the_terrain_is_never_filled() {
    let bare = ground("slope = \"8 deg\"\nslope_direction = \"90 deg\"", 17.0);
    let loads = loads(&[&[[10.0, 0.0, -80.0]]]);
    let even = |x: f64| -x * 8f64.to_radians().tan();
    let hole = |from: f64| {
        on(&bare, move |x, _| {
            (x < from || x > from + 6.0).then(|| even(x))
        })
    };
    let whole = run(&on(&bare, |x, _| Some(even(x))), &loads);
    assert!(whole.open().next().is_none() && !said(&whole, "has a hole"));
    let near = run(&hole(12.0), &loads);
    let (foot, _, why) = near.open().next().unwrap();
    // (The last height known 11 m from the middle; 75° from the line ahead the
    // square pad reaches 1.7 m that way.)
    assert!(foot == "A" && why.contains("has a hole 9 m from"), "{why}");
    let c = &near.method(0, &loads).cases[0];
    assert!(c.ratio.is_none() && c.open.is_some());
    assert!(
        near.beside_the_verdict()
            .unwrap()
            .contains("NOT ON THE SAFE SIDE")
    );
    let far = run(&hole(40.0), &loads);
    assert!(far.open().next().is_none());
    assert!(
        (far.notes.iter()).any(|n| n.starts_with("NOT ON THE SAFE SIDE: the terrain has a hole")),
        "{:?}",
        far.notes
    );
    // None under the foundation, though under the structure's middle.
    let out = run_with(&hole(1.0), &loads, &Budget::new());
    assert!(
        out.missing[0].contains("under the foundation of foot A"),
        "{:?}",
        out.missing
    );
}

/// A surface typed counts, to the last digit as without a terrain, and which
/// one was used is said.
#[test]
fn a_surface_typed_wins() {
    let typed = ground(
        &format!(
            "slope = \"8 deg\"\nslope_direction = \"90 deg\"\n{}",
            typed()
        ),
        17.0,
    );
    let loads = loads(&[&[[10.0, 0.0, -80.0]]]);
    let alone = run(&typed, &loads);
    let beside = run(&on(&typed, |x, _| Some(-x)), &loads);
    assert_eq!(alone.feet, beside.feet);
    assert_eq!(alone.by_itself, beside.by_itself);
    assert!(said(&beside, "not the line's terrain") && !said(&alone, "terrain"));
}

/// What the strips miss is said: a short cut beside the foot, whose sides run
/// towards it, and what the terrain cannot show.
#[test]
fn a_cut_between_the_strips_is_said() {
    let bare = ground("slope = \"0 deg\"", 17.0);
    let loads = loads(&[&[[10.0, 0.0, -80.0]]]);
    // 8 m deep between 14 m and 26 m to the right; its sides fall along the
    // line, across every way that meets them.
    let cut = |x: f64, y: f64| {
        let in_it = (14.0..=26.0).contains(&x);
        Some(if in_it {
            -(4.0 - (y - 3.0).abs()).max(0.0) * 1.5
        } else {
            0.0
        })
    };
    let out = run_with(&on(&bare, cut), &loads, &Budget::new());
    assert!(
        said(&out, "right and") && said(&out, "what slides there is missed"),
        "{:?}",
        out.notes
    );
    assert!(said(&out, "short one, or one that runs towards the foot"));
    assert!(said(&out, "the terrain is known about every 1.4 m"));
}

/// The time estimated for a terrain is near what is searched.
#[test]
fn the_time_on_a_terrain() {
    let line = bank_line();
    let there = on(
        &ground("slope = \"8 deg\"\nslope_direction = \"90 deg\"", 17.0),
        |x, _| Some(height_on(&line, x)),
    );
    let quiet = [[5.0, 0.0, -80.0]; 4];
    let loads = loads(&[&quiet, &[[6.0, 0.0, -80.0]; 4]]);
    let foundation = FoundationType::parse(PAD).unwrap();
    let input = Input {
        foundation: &foundation,
        ground: &there,
        loads: &loads,
        rotation_limit: None,
        software: "test",
    };
    let strips = strips(&input).unwrap();
    let tasks = strips.tasks(&loads, &Once::of(&loads));
    let banks: usize = (tasks.iter().filter(|t| t.under == Under::Nothing))
        .map(|t| strips.all[t.strip].banks.len())
        .sum();
    let done = tasks.len() + banks;
    let share = size_of(&input) / there.layers.len() as f64 / done as f64;
    assert!((0.8..1.25).contains(&share), "{share}: {done}");
}

/// Between boreholes with heights a layer lies at its height too: under the
/// foot of a bank the weak one is nearer to the surface than along with it.
#[test]
fn boreholes_with_heights_under_a_terrain() {
    let text = r#"
        id = "G"
        version = 2
        origin = "test"
        [[layer]]
        name = "Loam"
        weight = "19 kN/m3"
        weight_saturated = "20 kN/m3"
        friction_angle = "30 deg"
        [[layer]]
        name = "Clay"
        weight = "18 kN/m3"
        weight_saturated = "18 kN/m3"
        friction_angle = "12 deg"
        [[layer]]
        name = "Gravel"
        weight = "21 kN/m3"
        weight_saturated = "22 kN/m3"
        friction_angle = "36 deg"
        [[borehole]]
        name = "B1"
        at = [0.0, 0.0]
        surface = "450 m"
        no_water_to = "12 m"
        [[borehole.layer]]
        name = "Loam"
        to = "6 m"
        [[borehole.layer]]
        name = "Clay"
        to = "7 m"
        [[borehole.layer]]
        name = "Gravel"
        to = "12 m"
    "#;
    let bare = GroundProfile::parse(text).unwrap();
    let site = |z: f64| Site {
        at: [0.0, 0.0, z],
        ..Site::default()
    };
    let falls = |x: f64, _: f64| Some(-(x - 10.0).clamp(0.0, 5.0));
    let there = bare.on_relief(relief(falls), &site(450.0));
    assert!(there.relief.as_ref().unwrap().notes.is_empty());
    let clay = |rise: f64| {
        let g = there.under_at([20.0, 0.0], rise).unwrap();
        g.layers[0].to.unwrap().si()
    };
    // 5 m lower: the clay begins 1 m deep there.
    assert!((clay(-5.0) - 1.0).abs() < 1e-6, "{}", clay(-5.0));
    assert!((clay(0.0) - 6.0).abs() < 1e-6);
    // Heights of another system are said.
    let other = bare.on_relief(relief(falls), &site(448.0));
    let notes = &other.relief.as_ref().unwrap().notes;
    assert!(
        notes.len() == 1 && notes[0].contains("borehole B1 is given 2.0 m higher"),
        "{notes:?}"
    );
}

/// A flown survey is off by some centimetres from point to point: level ground
/// stays level, and a bank keeps its F.
#[test]
fn the_noise_of_a_survey_makes_no_slides() {
    // (Up to 8 cm either way, another one at each metre.)
    let noise = |x: f64, y: f64| {
        let wild = (x * 12.9898 + y * 78.233).sin() * 43_758.545_3;
        0.16 * (wild - wild.floor()) - 0.08
    };
    let loads = loads(&[&[[60.0, 0.0, -80.0]]]);
    let level = ground("slope = \"0 deg\"", 17.0);
    let alone = run(&level, &loads);
    let rough = run(&on(&level, |x, y| Some(noise(x, y))), &loads);
    assert!(rough.open().next().is_none());
    let of = |s: &Slope| s.feet[0].cases[0].factor().unwrap();
    // (Far from sliding, F about 10, a surface that leans by some centimetres
    // shows: a little lower, never higher.)
    let share = of(&rough) / of(&alone);
    assert!((0.8..1.02).contains(&share), "{share}");
    let free = [&rough.feet[0].beside, &rough.by_itself];
    assert!(
        free.iter().all(|o| o.factor().is_none_or(|f| f > 5.0)),
        "{free:?}"
    );

    let line = bank_line();
    let falls = ground("slope = \"8 deg\"\nslope_direction = \"90 deg\"", 17.0);
    let bank = |rough: f64| {
        let there = on(&falls, |x, y| {
            Some(height_on(&line, x) + rough * noise(x, y))
        });
        run(&there, &loads).lowest().unwrap().2.factor
    };
    let (even, rough) = (bank(0.0), bank(1.0));
    assert!((rough / even - 1.0).abs() < 0.05, "{rough} {even}");
}

/// What a terrain costs: the estimate, made as a window is drawn, and a run
/// for four feet beside the same bank typed.
#[test]
#[ignore = "measures time"]
fn time_on_a_terrain_measured() {
    let line = bank_line();
    let slope = "slope = \"8 deg\"\nslope_direction = \"90 deg\"";
    let there = on(&ground(slope, 17.0), |x, _| Some(height_on(&line, x)));
    let beside = ground(&format!("{slope}\n{}", typed()), 17.0);
    let four = |k: f64| [[5.0 + k, 0.0, -80.0]; 4];
    let loads = loads(&[&four(0.0), &four(1.0), &four(2.0), &four(3.0)]);
    let foundation = FoundationType::parse(PAD).unwrap();
    let begun = std::time::Instant::now();
    let estimate = (0..100)
        .map(|_| size(&foundation, &there, 4, 4))
        .sum::<f64>()
        / 100.0;
    println!("estimate {estimate}: {:?} each", begun.elapsed() / 100);
    for (name, g) in [("terrain", &there), ("typed", &beside)] {
        let begun = std::time::Instant::now();
        let out = run_by(&USED, &foundation, g, &loads);
        let f = out.lowest().unwrap().2.factor;
        println!(
            "{name}: {:?}, {} bodies, F {f}",
            begun.elapsed(),
            out.tally.bodies
        );
    }
}
