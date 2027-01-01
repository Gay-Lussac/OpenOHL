// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The electric field's 2D profiles on ground that rises across the line: the
//! charges' images lie in level ground at its height under the line, the
//! points on the real ground. The largest field comes out too low, which is
//! said from 5° on, NOT ON THE SAFE SIDE (2027-01-01).

use std::path::Path;

use ohl_core::units::Temperature;
use ohl_electrical::cross_section::{self, Sources, StationAt};
use ohl_electrical::electric::{self, GroundModel, Settings};
use ohl_electrical::magnetic::{Model, StationSpec};
use ohl_line::Line;

/// The electrical example's double circuit, or (`flat`) its North circuit
/// alone with its phases side by side, 10 m apart.
fn example(flat: bool) -> (Line, ohl_cables::Library) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/electrical");
    let text = std::fs::read_to_string(dir.join("double-circuit.ohl.json")).unwrap();
    let mut line = Line::from_json(&text).unwrap();
    if flat {
        line.sections.retain(|s| !s.id.starts_with('S'));
        for s in &mut line.structures {
            let z = s.position[2] + 22.0;
            for (w, y) in s.wires.iter_mut().zip([10.0, 0.0, -10.0]) {
                w.position = [w.position[0], y, z];
            }
        }
    }
    let library = ohl_cables::Library::load(&dir.join("wires.ohlw")).unwrap();
    (line, library)
}

/// The largest field 1 m above the ground across the middle of T1–T2 in 2D
/// and in 3D on the plane (exact on evenly sloping ground), and the 2D
/// result's notes; the lowest phases `height` above the ground under the
/// line, which rises to the left by `degrees`.
fn largest(flat: bool, height: f64, degrees: f64) -> ([f64; 2], Vec<String>) {
    let (line, library) = example(flat);
    let at = Temperature::from_celsius(40.0);
    let case = ohl_weather::WeatherCase::still("still", at);
    let shapes: Vec<_> = ohl_line::solve::solve_line(&line, &library, &case)
        .into_iter()
        .map(Result::unwrap)
        .collect();
    let feet = electric::feet_ground(&line);
    let src = Sources {
        line: &line,
        library: &library,
        shapes: &shapes,
        temperature: at,
        ground: None,
        jumpers: &[],
    };
    let span = &cross_section::line_spans(&line)[0];
    let cs = cross_section::cross_section(&src, span, StationAt::Fraction(0.5)).unwrap();
    let phases = cs.wires.iter().filter(|w| w.phase.is_some());
    let up = phases.map(|w| w.height).fold(f64::INFINITY, f64::min) - height;
    // (A hair over, for "5° or more" not to hang on the rounding.)
    let slope = (degrees * 1.0001).to_radians().tan();
    let ground = |x: f64, y: f64| Some(feet(x, y) + up + y * slope);
    let src = Sources {
        ground: Some(&ground),
        ..src
    };
    let run = |model: Model| {
        let settings = Settings {
            model,
            stations: vec![StationSpec {
                from: "T1".into(),
                to: "T2".into(),
                fraction: Some(0.5),
            }],
            step: 0.5,
            ground_model: GroundModel::Plane,
            ..Default::default()
        };
        let e = electric::run(&src, &settings, None).unwrap();
        (e.profiles[0].max_kv_m, e.notes)
    };
    let ((two, notes), (three, _)) = (run(Model::TwoD), run(Model::ThreeD));
    ([two, three], notes)
}

const SAID: &str = "2D on ground that rises across the line";

/// How much too low, against the 3D model, beyond what 2D and 3D differ by on
/// level ground (the figures of the theory page), and where it is said.
#[test]
fn the_2d_profiles_are_too_low_on_ground_that_rises_across() {
    for flat in [true, false] {
        for height in [8.0, 13.0] {
            let ([two, three], notes) = largest(flat, height, 0.0);
            assert!(!notes.iter().any(|n| n.contains(SAID)), "{notes:?}");
            let level = two / three;
            for (degrees, low) in [(5.0, 0.5..8.5), (10.0, 2.5..15.5), (20.0, 11.5..24.5)] {
                let ([two, three], notes) = largest(flat, height, degrees);
                eprintln!(
                    "flat {flat}, {height} m, {degrees}°: 2D {two:.3}, 3D {three:.3} kV/m: {:+.1} %, beyond level ground's ({:+.1} %) {:+.1} %",
                    100.0 * (two / three - 1.0),
                    100.0 * (level - 1.0),
                    100.0 * (two / three / level - 1.0)
                );
                // The ranges the note and the theory page give.
                assert!(low.contains(&(100.0 * (1.0 - two / three / level))));
                let said: Vec<_> = notes.iter().filter(|n| n.contains(SAID)).collect();
                assert_eq!(said.len(), 1, "{notes:?}");
                let most = format!("1 of 1 places, the most at T1–T2 150.0 m: {degrees}°");
                assert!(said[0].starts_with("NOT ON THE SAFE SIDE"));
                assert!(said[0].contains(&most), "{said:?}");
            }
        }
    }
}
