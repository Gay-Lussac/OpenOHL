// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The conductor surface gradient of the synthetic double circuit
//! (`examples/electrical`) in its 2D cross-sections: where, the earth
//! wires, the voltage given, the symmetric circuits, against
//! Markt–Mengele.

use std::path::Path;

use ohl_core::units::Temperature;
use ohl_electrical::cross_section::Sources;
use ohl_electrical::electric::CircuitVoltage;
use ohl_electrical::magnetic::StationSpec;
use ohl_electrical::surface_gradient::{self, Settings, SurfaceGradients};
use ohl_line::Line;

type Ground<'a> = &'a (dyn Fn(f64, f64) -> Option<f64> + Sync);

fn example() -> (Line, ohl_cables::Library) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/electrical");
    let line =
        Line::from_json(&std::fs::read_to_string(dir.join("double-circuit.ohl.json")).unwrap())
            .unwrap();
    let library = ohl_cables::Library::load(&dir.join("wires.ohlw")).unwrap();
    (line, library)
}

fn gradients(settings: &Settings) -> SurfaceGradients {
    let (line, library) = example();
    let case = ohl_weather::WeatherCase::still("still", Temperature::from_celsius(40.0));
    let shapes: Vec<_> = ohl_line::solve::solve_line(&line, &library, &case)
        .into_iter()
        .map(Result::unwrap)
        .collect();
    let src = Sources {
        line: &line,
        library: &library,
        shapes: &shapes,
        temperature: Temperature::from_celsius(40.0),
        ground: None,
        jumpers: &[],
    };
    surface_gradient::run(&src, settings).unwrap()
}

/// The gradients of `line` at mid-span T1–T2 over `ground`.
fn at_mid_span(line: &Line, ground: Option<Ground<'_>>) -> SurfaceGradients {
    let (_, library) = example();
    let at = Temperature::from_celsius(40.0);
    let case = ohl_weather::WeatherCase::still("still", at);
    let shapes: Vec<_> = ohl_line::solve::solve_line(line, &library, &case)
        .into_iter()
        .map(Result::unwrap)
        .collect();
    let src = Sources {
        line,
        library: &library,
        shapes: &shapes,
        temperature: at,
        ground,
        jumpers: &[],
    };
    let settings = Settings {
        stations: vec![StationSpec {
            from: "T1".into(),
            to: "T2".into(),
            fraction: Some(0.5),
        }],
        ends: false,
        ..Settings::default()
    };
    surface_gradient::run(&src, &settings).unwrap()
}

/// Without a terrain the ground is straight between the feet. Over ground
/// 5 m higher at mid-span the lowest phases' gradient comes out too low: NOT
/// ON THE SAFE SIDE, in the electric field's words; with a terrain not said
/// (2027-01-01).
#[test]
fn the_straight_ground_is_said() {
    let (line, _) = example();
    let feet = ohl_electrical::electric::feet_ground(&line);
    let lowest = |g: &SurfaceGradients| {
        let b = g.cuts[0].bundles.iter().find(|b| b.section == "NL1");
        b.unwrap().average_max_kv_cm
    };
    let said = |g: &SurfaceGradients| {
        let mark = "NOT ON THE SAFE SIDE: no terrain is given: the ground is taken straight";
        g.notes.iter().filter(|n| n.starts_with(mark)).count()
    };
    let straight = at_mid_span(&line, None);
    assert_eq!(said(&straight), 1, "{:?}", straight.notes);
    let plain = |n: &String| n.contains("(no terrain)");
    assert!(!straight.notes.iter().any(plain), "{:?}", straight.notes);
    for (h, higher) in [(0.0, false), (5.0, true)] {
        let ground = |x: f64, y: f64| Some(feet(x, y) + h);
        let g = at_mid_span(&line, Some(&ground));
        assert_eq!(said(&g), 0, "{:?}", g.notes);
        let more = lowest(&g) / lowest(&straight) - 1.0;
        eprintln!("ground {h} m up: {:.2} %", 100.0 * more);
        assert_eq!(more > 0.005, higher, "{more}");
    }
}

/// Across a valley the straight ground passes over the wires: no value, said
/// as NOT CHECKED in the notes and in each place of the CSV, the
/// cross-section kept (2027-01-01; before, it was missing from the list and
/// a plain note named its span).
#[test]
fn wires_under_the_straight_ground_are_not_checked() {
    let (mut line, _) = example();
    for s in &mut line.structures {
        s.position[2] += 18.0;
    }
    let g = at_mid_span(&line, None);
    assert_eq!(g.cuts.len(), 1);
    assert!(g.cuts[0].bundles.is_empty());
    let why = g.cuts[0].no_value.as_deref();
    assert_eq!(why, Some("the wires lie under the straight ground"));
    let said = |n: &&String| n.starts_with("NOT CHECKED: no surface gradient at T1–T2 150.0 m (");
    assert_eq!(g.notes.iter().filter(said).count(), 1, "{:?}", g.notes);
    let csv = surface_gradient::csv(&g);
    let row = csv.lines().nth(1).unwrap();
    assert!(row.starts_with("T1,T2,150.00,given,"), "{row}");
    assert_eq!(row.matches("NOT CHECKED").count(), 5, "{row}");
    let columns = |l: &str| l.split(',').count();
    assert_eq!(columns(row), columns(csv.lines().next().unwrap()));
    assert!(
        csv.contains("\n# NOT CHECKED: no surface gradient"),
        "{csv}"
    );
    // With the valley known there is one.
    let real = |x: f64, y: f64| Some(ohl_electrical::electric::feet_ground(&line)(x, y) - 18.0);
    let g = at_mid_span(&line, Some(&real));
    assert_eq!(g.cuts[0].no_value, None);
    assert!(!g.cuts[0].bundles.is_empty());
}

/// The ground is taken level at its height under the line: where it rises by
/// 5° or more to under an outer phase that is said, with the slope and the
/// place; not where it is flatter or falls away on both sides; the values are
/// those over the level ground (2027-01-01).
#[test]
fn ground_rising_across_the_line_is_said() {
    let (line, _) = example();
    let feet = ohl_electrical::electric::feet_ground(&line);
    let y0 = line.structure("T1").unwrap().position[1];
    // (The example's line runs along x: across is y.)
    let over = |rise: &(dyn Fn(f64) -> f64 + Sync)| {
        let ground = |x: f64, y: f64| Some(feet(x, y) + rise(y - y0));
        at_mid_span(&line, Some(&ground))
    };
    let said = |g: &SurfaceGradients| {
        let steep = |n: &&String| n.contains("the ground rises across the line");
        g.notes.iter().filter(steep).cloned().collect::<Vec<_>>()
    };
    let slope = |deg: f64| deg.to_radians().tan();
    let level = over(&|_| 0.0);
    assert!(said(&level).is_empty());
    for (rise, degrees) in [
        (
            &(|y: f64| y * slope(4.9)) as &(dyn Fn(f64) -> f64 + Sync),
            None,
        ),
        (&|y| y * slope(12.0), Some("12°")),
        (&|y| -y * slope(12.0), Some("12°")),
        // A trough along the line, and a ridge.
        (&|y| y.abs() * slope(20.0), Some("20°")),
        (&|y| -y.abs() * slope(20.0), None),
    ] {
        let g = over(rise);
        let notes = said(&g);
        assert_eq!(notes.len(), usize::from(degrees.is_some()), "{notes:?}");
        if let (Some(d), [n]) = (degrees, &notes[..]) {
            assert!(n.starts_with("NOT ON THE SAFE SIDE"), "{n}");
            assert!(n.contains("at 1 of 1 cross-sections"), "{n}");
            assert!(
                n.contains(&format!("the most at T1–T2 150.0 m: {d}")),
                "{n}"
            );
        }
        for (a, b) in g.cuts[0].bundles.iter().zip(&level.cuts[0].bundles) {
            assert!((a.average_max_kv_cm / b.average_max_kv_cm - 1.0).abs() < 1e-9);
            // The cross-check over the same level ground (before, over the
            // ground under each wire).
            assert!((a.markt_mengele_kv_cm / b.markt_mengele_kv_cm - 1.0).abs() < 1e-9);
        }
    }
}

/// Every span at its lowest point and both ends; the phases at some
/// kV/cm, the earth wires lower but not zero (their induced charge); the
/// average maximum between the subconductors' mean and the maximum, near
/// Markt–Mengele's; the voltage not given said.
#[test]
fn every_span_three_cross_sections() {
    let g = gradients(&Settings::default());
    let spans = ohl_line::Line::from_json(
        &std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../examples/electrical/double-circuit.ohl.json"),
        )
        .unwrap(),
    )
    .map(|l| ohl_electrical::cross_section::line_spans(&l).len())
    .unwrap();
    assert_eq!(g.cuts.len(), 3 * spans, "{:?}", g.notes);
    for place in ["start", "lowest", "end"] {
        assert!(g.cuts.iter().any(|c| c.place == place));
    }
    assert!(
        g.notes.iter().any(|n| n.contains("nominal")),
        "{:?}",
        g.notes
    );
    // Not on the safe side, and which voltage was used (2026-11-11).
    assert!(
        g.notes.iter().any(
            |n| n.starts_with("NOT ON THE SAFE SIDE: nominal voltage used for ")
                && n.contains("gives a higher surface gradient")
        ),
        "{:?}",
        g.notes
    );
    assert!(
        g.notes
            .iter()
            .any(|n| n.starts_with("voltages used, between phases: "))
    );
    for c in &g.cuts {
        assert!(c.potential_error < 1e-4, "{}", c.potential_error);
        let phases: Vec<_> = c.bundles.iter().filter(|b| b.kv > 0.0).collect();
        let earth: Vec<_> = c.bundles.iter().filter(|b| b.kv == 0.0).collect();
        assert!(!phases.is_empty() && !earth.is_empty());
        for b in &phases {
            assert!(
                b.average_max_kv_cm > 3.0 && b.average_max_kv_cm < 25.0,
                "{}",
                b.average_max_kv_cm
            );
            assert!(b.max_kv_cm >= b.average_max_kv_cm);
            for s in &b.subconductors {
                assert!(s.max_kv_cm > s.mean_kv_cm);
            }
            // Markt–Mengele within a few per cent of the simulation.
            let r = b.markt_mengele_kv_cm / b.average_max_kv_cm;
            assert!((r - 1.0).abs() < 0.03, "Markt–Mengele {r}");
        }
        for b in &earth {
            assert!(b.average_max_kv_cm > 0.0);
            assert!(
                b.average_max_kv_cm
                    < phases
                        .iter()
                        .map(|p| p.average_max_kv_cm)
                        .fold(f64::INFINITY, f64::min)
            );
        }
    }
    let csv = surface_gradient::csv(&g);
    assert!(csv.lines().count() > 3 * spans);
}

/// The gradient goes with the voltage, and the two circuits of the
/// symmetric double circuit have alike gradients at mid-span.
#[test]
fn proportional_and_symmetric() {
    let at = |kv: Option<f64>| {
        gradients(&Settings {
            stations: vec![StationSpec {
                from: "T1".into(),
                to: "T2".into(),
                fraction: Some(0.5),
            }],
            ends: false,
            voltages: kv
                .map(|kv| CircuitVoltage {
                    circuit: "*".into(),
                    kv,
                })
                .into_iter()
                .collect(),
            ..Settings::default()
        })
    };
    let a = at(Some(200.0));
    let b = at(Some(400.0));
    assert_eq!(a.cuts.len(), 1);
    for (x, y) in a.cuts[0].bundles.iter().zip(&b.cuts[0].bundles) {
        assert!((y.average_max_kv_cm / x.average_max_kv_cm - 2.0).abs() < 1e-9);
    }
    // Mirror pairs: a bundle at offset s and one at −s at the same
    // height have the same average maximum (the circuits symmetric).
    let c = &a.cuts[0];
    let centre = |b: &surface_gradient::BundleGradient| {
        let n = b.subconductors.len() as f64;
        (
            b.subconductors.iter().map(|s| s.offset).sum::<f64>() / n,
            b.subconductors.iter().map(|s| s.height).sum::<f64>() / n,
        )
    };
    let mut pairs = 0;
    for x in &c.bundles {
        let (sx, hx) = centre(x);
        if sx.abs() < 0.1 {
            continue;
        }
        if let Some(y) = c.bundles.iter().find(|y| {
            let (sy, hy) = centre(y);
            (sy + sx).abs() < 1e-6 && (hy - hx).abs() < 1e-6
        }) {
            pairs += 1;
            let r = y.average_max_kv_cm / x.average_max_kv_cm;
            assert!((r - 1.0).abs() < 0.05, "{} {} {r}", x.section, y.section);
        }
    }
    assert!(pairs >= 2, "no mirror pairs");
}
