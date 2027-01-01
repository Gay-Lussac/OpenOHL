// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The line parameters on ground that slopes across the line: every wire
//! stands at its own height above the ground under it in level ground. On an
//! evenly sloping plane the matrices of the same wires square to it are exact
//! (2027-01-01).

use std::path::Path;

use ohl_core::units::Temperature;
use ohl_electrical::cross_section::{CrossSection, LineSpan, Sources, span_cross_sections};
use ohl_electrical::parameters::{Sequence, line_parameters};
use ohl_line::Line;
use ohl_line::electrical::EarthReturn;

/// The electrical example's double circuit, or (`flat`) its North circuit
/// alone with its phases side by side, 10 m apart; `earth`: its earth wire
/// kept.
fn example(flat: bool, earth: bool) -> (Line, ohl_cables::Library) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/electrical");
    let text = std::fs::read_to_string(dir.join("double-circuit.ohl.json")).unwrap();
    let mut line = Line::from_json(&text).unwrap();
    line.sections
        .retain(|s| (earth || s.system.is_some()) && !(flat && s.id.starts_with('S')));
    if flat {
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

/// The first span's cross-section over ground that rises to the left by
/// `degrees`, the lowest phases at their mean height `height` above it under
/// the line.
fn section(flat: bool, earth: bool, height: f64, degrees: f64) -> (LineSpan, CrossSection) {
    let (line, library) = example(flat, earth);
    let at = Temperature::from_celsius(40.0);
    let case = ohl_weather::WeatherCase::still("still", at);
    let shapes: Vec<_> = ohl_line::solve::solve_line(&line, &library, &case)
        .into_iter()
        .map(Result::unwrap)
        .collect();
    let feet = ohl_electrical::electric::feet_ground(&line);
    let of = |ground: Option<&(dyn Fn(f64, f64) -> Option<f64> + Sync)>| {
        let src = Sources {
            line: &line,
            library: &library,
            shapes: &shapes,
            temperature: at,
            ground,
            jumpers: &[],
        };
        let (spans, _) = span_cross_sections(&src, line.electrical.mean_height);
        spans.into_iter().next().unwrap()
    };
    let level = of(None).1;
    let phases = level.wires.iter().filter(|w| w.phase.is_some());
    let up = phases.map(|w| w.height).fold(f64::INFINITY, f64::min) - height;
    let slope = degrees.to_radians().tan();
    of(Some(&|x, y| Some(feet(x, y) + up + y * slope)))
}

/// `cs` seen square to the ground that rises to the left by `degrees`.
fn square_to_the_ground(mut cs: CrossSection, degrees: f64) -> CrossSection {
    let (sin, cos) = degrees.to_radians().sin_cos();
    for w in &mut cs.wires {
        // Above the ground under the line; the ground rises to the left.
        let up = w.height - w.offset * sin / cos;
        (w.offset, w.height) = (w.offset * cos - up * sin, w.offset * sin + up * cos);
    }
    cs
}

/// The circuits' sequence values of one cross-section.
fn sequences(span: &LineSpan, cs: CrossSection) -> Vec<Sequence> {
    let p = line_parameters(vec![(span.clone(), cs)], EarthReturn::default(), Vec::new());
    (p.circuits.iter()).map(|c| c.sequence().unwrap()).collect()
}

/// The figures of the note and the theory page: how far R0, X0 and B0, and X1
/// and B1, are off against the exact ones, %, the most of the examples.
#[test]
fn the_line_parameters_on_ground_that_slopes_across() {
    for (degrees, zero, positive) in [
        (0.0, 0.0..1e-6, 0.0..1e-6),
        (5.0, 0.3..0.5, 0.03..0.1),
        (10.0, 0.8..1.0, 0.2..0.3),
        (20.0, 2.0..2.3, 0.9..1.0),
        (30.0, 4.3..4.55, 2.2..2.3),
    ] {
        let mut most = [0.0_f64; 5];
        for (flat, earth, height) in [
            (true, false, 8.0),
            (true, false, 13.0),
            (true, true, 8.0),
            (true, true, 13.0),
            (false, false, 8.0),
            (false, false, 13.0),
            (false, true, 8.0),
            (false, true, 13.0),
        ] {
            let (span, cs) = section(flat, earth, height, degrees);
            let exact = sequences(&span, square_to_the_ground(cs.clone(), degrees));
            for (a, b) in sequences(&span, cs).iter().zip(&exact) {
                let of = |s: &Sequence| {
                    let (z0, z1) = (s.z0_transposed, s.z1_transposed);
                    [z0.re, z0.im, s.c0_transposed, z1.im, s.c1_transposed]
                };
                for (m, (a, b)) in most.iter_mut().zip(of(a).into_iter().zip(of(b))) {
                    *m = m.max(100.0 * (a / b - 1.0).abs());
                }
            }
        }
        eprintln!(
            "{degrees}°: R0 {:.2} X0 {:.2} B0 {:.2} X1 {:.2} B1 {:.2} %",
            most[0], most[1], most[2], most[3], most[4]
        );
        let of = |m: &[f64]| m.iter().copied().fold(0.0, f64::max);
        assert!(zero.contains(&of(&most[..3])), "{degrees}°: {most:?}");
        assert!(positive.contains(&of(&most[3..])), "{degrees}°: {most:?}");
    }
}

/// Said from 10° on, up or down, once, with the spans and the steepest.
#[test]
fn ground_sloping_across_the_line_is_said() {
    let (line, library) = example(false, true);
    let at = Temperature::from_celsius(40.0);
    let case = ohl_weather::WeatherCase::still("still", at);
    let shapes: Vec<_> = ohl_line::solve::solve_line(&line, &library, &case)
        .into_iter()
        .map(Result::unwrap)
        .collect();
    let feet = ohl_electrical::electric::feet_ground(&line);
    let said = |across: &(dyn Fn(f64, f64) -> f64 + Sync)| -> Vec<String> {
        let ground = |x: f64, y: f64| Some(feet(x, y) + across(x, y));
        let p = ohl_electrical::run(&line, &library, &shapes, at, Some(&ground));
        let note = "NOT ON THE SAFE SIDE: line parameters on ground that slopes across the line";
        p.notes
            .into_iter()
            .filter(|n| n.starts_with(note))
            .collect()
    };
    let slope = |degrees: f64| f64::to_radians(degrees).tan();
    assert!(said(&|_, y| y * slope(9.0)).is_empty());
    let n = said(&|_, y| -y * slope(12.0));
    assert!(
        n.len() == 1 && n[0].contains("2 of 2 spans") && n[0].contains(": 12°"),
        "{n:?}"
    );
    // A ridge along the line, falling to both sides, on the second span only.
    let n = said(&|x, y| {
        if x > 300.0 {
            -y.abs() * slope(20.0)
        } else {
            0.0
        }
    });
    assert!(
        n.len() == 1 && n[0].contains("1 of 2 spans, the most T2–T3: 20°"),
        "{n:?}"
    );
}
