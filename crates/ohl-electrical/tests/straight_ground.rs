// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The fields without a terrain: the ground is then straight between the
//! structures' feet. Over ground that rises in between, both fields come out
//! too low; over a hollow too high. So the result says NOT ON THE SAFE SIDE
//! (2026-12-31).

use std::path::Path;

use ohl_core::units::Temperature;
use ohl_electrical::cross_section::Sources;
use ohl_electrical::electric;
use ohl_electrical::magnetic::{self, CircuitCurrent, GivenPoint, StationSpec};
use ohl_line::Line;

type Ground<'a> = &'a (dyn Fn(f64, f64) -> Option<f64> + Sync);

const SAID: &str = "NOT ON THE SAFE SIDE: no terrain is given";

fn example() -> (Line, ohl_cables::Library) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/electrical");
    let line =
        Line::from_json(&std::fs::read_to_string(dir.join("double-circuit.ohl.json")).unwrap())
            .unwrap();
    let library = ohl_cables::Library::load(&dir.join("wires.ohlw")).unwrap();
    (line, library)
}

/// The largest electric field, kV/m, and flux density, µT, 1 m above the
/// ground across mid-span T1–T2, and whether each result says that it has no
/// terrain.
fn fields(ground: Option<Ground<'_>>) -> ([f64; 2], [bool; 2]) {
    let (line, library) = example();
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
        ground,
        jumpers: &[],
    };
    let mid = StationSpec {
        from: "T1".into(),
        to: "T2".into(),
        fraction: Some(0.5),
    };
    let current = |circuit: &str| CircuitCurrent {
        circuit: circuit.into(),
        amps: 1000.0,
        reverse: false,
    };
    let e = electric::Settings {
        stations: vec![mid.clone()],
        ground_model: electric::GroundModel::Plane,
        ..Default::default()
    };
    let e = electric::run(&src, &e, None).unwrap();
    let b = magnetic::Settings {
        stations: vec![mid],
        currents: vec![current("North"), current("South")],
        ..Default::default()
    };
    let b = magnetic::run(&src, &b, None).unwrap();
    let said = |notes: &[String]| notes.iter().any(|n| n.starts_with(SAID));
    (
        [e.profiles[0].max_kv_m, b.profiles[0].max_ut],
        [said(&e.notes), said(&b.notes)],
    )
}

#[test]
fn ground_rising_between_the_feet_gives_more_than_the_straight_one() {
    let (line, _) = example();
    let feet = electric::feet_ground(&line);
    let place = |id: &str| line.structure(id).unwrap().position;
    let (a, b) = (place("T1"), place("T2"));
    let length = (b[0] - a[0]).hypot(b[1] - a[1]);
    // The ground `h` m above the straight one at mid-span.
    let with = |h: f64| {
        let along = |x: f64, y: f64| {
            ((x - a[0]) * (b[0] - a[0]) + (y - a[1]) * (b[1] - a[1])) / (length * length)
        };
        let ground = |x: f64, y: f64| {
            let t = along(x, y).clamp(0.0, 1.0);
            Some(feet(x, y) + h * (std::f64::consts::PI * t).sin())
        };
        fields(Some(&ground))
    };
    let (straight, said) = fields(None);
    assert_eq!(said, [true; 2]);
    let (level, said) = with(0.0);
    assert_eq!(said, [false; 2]);
    let (rising, _) = with(5.0);
    let (hollow, _) = with(-5.0);
    eprintln!("E kV/m, B µT: straight {straight:.3?}, 5 m up {rising:.3?}, 5 m down {hollow:.3?}");
    for k in 0..2 {
        assert!((level[k] - straight[k]).abs() < 1e-6 * straight[k]);
        assert!(rising[k] > 1.2 * straight[k], "{rising:?} {straight:?}");
        assert!(hollow[k] < straight[k], "{hollow:?} {straight:?}");
    }
}

/// A point given by its elevation needs no ground for the magnetic field:
/// nothing said; one given by its height above the ground does.
#[test]
fn a_given_point_with_its_elevation_needs_no_ground() {
    let (line, library) = example();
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
    let [x, y, z] = line.structure("T1").unwrap().position;
    for (z, height) in [(Some(z + 1.0), None), (None, Some(1.0))] {
        let point = GivenPoint {
            name: "house".into(),
            x,
            y,
            z,
            height,
        };
        let s = magnetic::Settings {
            profiles: false,
            points: vec![point],
            ..Default::default()
        };
        let b = magnetic::run(&src, &s, None).unwrap();
        assert_eq!(b.points.len(), 1);
        let said = b.notes.iter().any(|n| n.starts_with(SAID));
        assert_eq!(said, z.is_none(), "{:?}", b.notes);
    }
}

/// A wire in the ground at a part of its span only, its mean height above it,
/// has no charge there: said, NOT ALL CHECKED, once for the wire, in 3D (its
/// stretches) and in 2D (the profile there); not where every wire is clear
/// (2027-01-01; before, only by its mean height, in a plain note).
#[test]
fn a_wire_in_the_ground_at_a_part_of_its_span_is_said() {
    let (line, library) = example();
    let at = Temperature::from_celsius(40.0);
    let case = ohl_weather::WeatherCase::still("still", at);
    let shapes: Vec<_> = ohl_line::solve::solve_line(&line, &library, &case)
        .into_iter()
        .map(Result::unwrap)
        .collect();
    let feet = electric::feet_ground(&line);
    // A ridge across the line at the middle of T1–T2, over the lowest wires.
    let ridge = |x: f64, y: f64| {
        let up = 20.0 * (1.0 - (x - 150.0).abs() / 30.0).max(0.0);
        Some(feet(x, y) + up)
    };
    let level = |x: f64, y: f64| Some(feet(x, y));
    let notes = |ground: Ground<'_>, model: magnetic::Model| {
        let src = Sources {
            line: &line,
            library: &library,
            shapes: &shapes,
            temperature: at,
            ground: Some(ground),
            jumpers: &[],
        };
        let settings = electric::Settings {
            model,
            stations: vec![StationSpec {
                from: "T1".into(),
                to: "T2".into(),
                fraction: Some(0.5),
            }],
            ground_model: electric::GroundModel::Plane,
            ..Default::default()
        };
        electric::run(&src, &settings, None).unwrap().notes
    };
    for model in [magnetic::Model::TwoD, magnetic::Model::ThreeD] {
        let of = |notes: Vec<String>| {
            let of = notes
                .into_iter()
                .filter(|n| n.contains("lies at or below the ground"));
            of.collect::<Vec<_>>()
        };
        assert!(of(notes(&level, model)).is_empty());
        let said = of(notes(&ridge, model));
        for s in ["NL1", "SL1"] {
            let start = format!("NOT ALL CHECKED: {s} span 1 ");
            let n = said.iter().filter(|n| n.starts_with(&start)).count();
            assert_eq!(n, 1, "{said:?}");
        }
    }
}
