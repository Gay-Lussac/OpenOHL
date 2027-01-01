// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The electric field's 2D profiles near a line angle and between
//! differently arranged structures, against the program's 3D model.

use std::path::Path;

use ohl_core::units::Temperature;
use ohl_electrical::cross_section::Sources;
use ohl_electrical::electric::{self, GroundModel, Settings};
use ohl_electrical::magnetic::{GivenPoint, Model, StationSpec};
use ohl_line::Line;

/// The electrical example's double circuit over level ground, or (`flat`)
/// its North circuit alone with its phases side by side, 10 m apart; every
/// wire `lower` m lower.
fn example(flat: bool, lower: f64) -> (Line, ohl_cables::Library) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/electrical");
    let text = std::fs::read_to_string(dir.join("double-circuit.ohl.json")).unwrap();
    let mut line = Line::from_json(&text).unwrap();
    for s in &mut line.structures {
        let up = s.position[2] - 400.0;
        s.position[2] = 400.0;
        for w in &mut s.wires {
            w.position[2] -= up + lower;
        }
    }
    if flat {
        line.sections.retain(|s| !s.id.starts_with('S'));
        for s in &mut line.structures {
            for (w, y) in s.wires.iter_mut().zip([10.0, 0.0, -10.0]) {
                w.position = [w.position[0], y, 422.0 - lower];
            }
        }
    }
    let library = ohl_cables::Library::load(&dir.join("wires.ohlw")).unwrap();
    (line, library)
}

/// `line` turned by `degrees` at T2: T3 about it, T2's own wires by half.
fn turned(mut line: Line, degrees: f64) -> Line {
    let about = line.structure("T2").unwrap().position;
    for s in &mut line.structures {
        let a = match s.id.as_str() {
            "T2" => degrees / 2.0,
            "T3" => degrees,
            _ => continue,
        };
        let (sin, cos) = a.to_radians().sin_cos();
        let turn = |p: &mut [f64; 3]| {
            let (x, y) = (p[0] - about[0], p[1] - about[1]);
            p[0] = about[0] + x * cos - y * sin;
            p[1] = about[1] + x * sin + y * cos;
        };
        turn(&mut s.position);
        s.wires.iter_mut().for_each(|w| turn(&mut w.position));
    }
    line
}

/// The profiles 1 m above the ground across T1–T2 at `stations` m along it
/// in 2D and in 3D, and the 2D result's notes.
fn both(
    line: &Line,
    library: &ohl_cables::Library,
    stations: &[f64],
) -> (Vec<[Vec<f64>; 2]>, Vec<String>) {
    let at = Temperature::from_celsius(40.0);
    let case = ohl_weather::WeatherCase::still("still", at);
    let shapes: Vec<_> = ohl_line::solve::solve_line(line, library, &case)
        .into_iter()
        .map(Result::unwrap)
        .collect();
    let src = Sources {
        line,
        library,
        shapes: &shapes,
        temperature: at,
        ground: None,
        jumpers: &[],
    };
    let run = |model: Model| {
        let settings = Settings {
            model,
            stations: stations
                .iter()
                .map(|t| StationSpec {
                    from: "T1".into(),
                    to: "T2".into(),
                    fraction: Some(t / 300.0),
                })
                .collect(),
            ground_model: GroundModel::Plane,
            ..Default::default()
        };
        electric::run(&src, &settings, None).unwrap()
    };
    let (two, three) = (run(Model::TwoD), run(Model::ThreeD));
    let kv = |p: &electric::Profile| p.points.iter().map(|q| q.e_kv_m).collect::<Vec<_>>();
    let pairs = two.profiles.iter().zip(&three.profiles);
    (pairs.map(|(a, b)| [kv(a), kv(b)]).collect(), two.notes)
}

fn largest(e: &[f64]) -> f64 {
    e.iter().copied().fold(0.0, f64::max)
}

/// By how much the largest field of each 2D profile is below the 3D one, %.
fn low(e: &[[Vec<f64>; 2]]) -> Vec<f64> {
    e.iter()
        .map(|[two, three]| 100.0 * (1.0 - largest(two) / largest(three)))
        .collect()
}

/// The examples: the phases side by side or the double circuit, the lowest
/// 22 and 16 m up at the structures.
const EXAMPLES: [(bool, f64); 4] = [(true, 0.0), (true, 6.0), (false, 0.0), (false, 6.0)];

const ANGLE: &str = "NOT ON THE SAFE SIDE: 2D near a line angle of more than 5°: ";
const REARRANGED: &str = "NOT ON THE SAFE SIDE: 2D between differently arranged structures: ";

fn said<'a>(notes: &'a [String], start: &str) -> Vec<&'a String> {
    notes.iter().filter(|n| n.starts_with(start)).collect()
}

/// The figures of the note and the theory page: the most of the four
/// examples, 10 m and 50 m from the structure.
#[test]
fn the_2d_profiles_are_too_low_near_a_line_angle() {
    for (degrees, near, far) in [
        (0.0, 1.0..1.6, 0.4),
        (10.0, 2.5..3.0, 0.4),
        (30.0, 6.0..7.0, 0.7),
        (60.0, 13.5..14.5, 1.2),
    ] {
        let mut most = [0.0_f64; 2];
        for (flat, lower) in EXAMPLES {
            let (line, library) = example(flat, lower);
            let (e, _) = both(&turned(line, degrees), &library, &[290.0, 250.0]);
            for (m, l) in most.iter_mut().zip(low(&e)) {
                *m = m.max(l);
            }
        }
        eprintln!(
            "{degrees}°: too low by up to {:.1} % at 10 m, {:.1} % at 50 m",
            most[0], most[1]
        );
        assert!(near.contains(&most[0]), "{degrees}°: {most:?}");
        assert!(most[1] < far, "{degrees}°: {most:?}");
    }
}

/// One note: how many places lie near it, the nearest structure named, the
/// largest angle; none at 5° or less, nor for a straight line.
#[test]
fn a_line_angle_near_a_2d_profile_is_said_once() {
    let notes = |degrees: f64| {
        let (line, library) = example(true, 0.0);
        both(&turned(line, degrees), &library, &[100.0, 260.0, 290.0]).1
    };
    let of_30 = notes(30.0);
    let n = said(&of_30, ANGLE);
    assert_eq!(n.len(), 1, "{of_30:?}");
    assert!(
        n[0].contains("2 of 3 places, the largest at T1–T2"),
        "{n:?}"
    );
    assert!(n[0].contains("from structure T2: 30°"), "{n:?}");
    assert!(said(&notes(4.0), ANGLE).is_empty());
    assert!(said(&notes(0.0), REARRANGED).is_empty());
}

/// `line` with T2's phases placed otherwise: one above the other instead of
/// side by side, or the double circuit's side by side.
fn rearranged(mut line: Line, flat: bool, lower: f64) -> Line {
    let t2 = line.structures.iter_mut().find(|s| s.id == "T2").unwrap();
    let places: &[[f64; 2]] = if flat {
        &[[5.0, 0.0], [5.0, 5.0], [5.0, 10.0]]
    } else {
        &[
            [5.0, 0.0],
            [10.0, 0.0],
            [15.0, 0.0],
            [-5.0, 0.0],
            [-10.0, 0.0],
            [-15.0, 0.0],
        ]
    };
    for (w, [y, up]) in t2.wires.iter_mut().zip(places) {
        w.position = [w.position[0], *y, 422.0 - lower + up];
    }
    line
}

/// The figure of the note and the theory page: 30 m and more from both
/// structures, and the note itself.
#[test]
fn the_2d_profiles_between_differently_arranged_structures() {
    let mut most = 0.0_f64;
    for (flat, lower) in EXAMPLES {
        let (line, library) = example(flat, lower);
        let line = rearranged(line, flat, lower);
        let at = [30.0, 50.0, 75.0, 100.0, 150.0, 200.0, 250.0, 270.0];
        let (e, notes) = both(&line, &library, &at);
        most = low(&e).into_iter().fold(most, f64::max);
        let n = said(&notes, REARRANGED);
        assert_eq!(n.len(), 1, "{notes:?}");
        assert!(n[0].contains("8 of 8 places"), "{n:?}");
        assert!(said(&notes, ANGLE).is_empty(), "{notes:?}");
    }
    eprintln!("rearranged: too low by up to {most:.1} %");
    assert!((1.4..1.65).contains(&most), "{most}");
}

/// A given point in 2D is looked at as a profile is.
#[test]
fn a_given_point_near_a_line_angle_in_2d_is_said() {
    let (line, library) = example(true, 0.0);
    let line = turned(line, 30.0);
    let at = Temperature::from_celsius(40.0);
    let case = ohl_weather::WeatherCase::still("still", at);
    let shapes: Vec<_> = ohl_line::solve::solve_line(&line, &library, &case)
        .into_iter()
        .map(Result::unwrap)
        .collect();
    let src = Sources {
        line: &line,
        library: &library,
        shapes: &shapes,
        temperature: at,
        ground: None,
        jumpers: &[],
    };
    let point = |name: &str, x: f64| GivenPoint {
        name: name.into(),
        x,
        y: -5.0,
        z: None,
        height: None,
    };
    for model in [Model::TwoD, Model::ThreeD] {
        let settings = Settings {
            model,
            profiles: false,
            points: vec![point("far", 100.0), point("near", 285.0)],
            ground_model: GroundModel::Plane,
            ..Default::default()
        };
        let e = electric::run(&src, &settings, None).unwrap();
        let n = said(&e.notes, ANGLE);
        if model == Model::ThreeD {
            assert!(n.is_empty(), "{n:?}");
            continue;
        }
        assert_eq!(n.len(), 1, "{:?}", e.notes);
        assert!(n[0].contains("1 of 2 places, the largest at point near, "));
    }
}
