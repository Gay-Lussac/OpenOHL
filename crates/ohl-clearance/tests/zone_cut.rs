// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The cross-sections at a zone check's findings (roadmap O24 item 3):
//! one per finding in the findings' order, each through the wire point
//! found, with the finding's own wire crossing there, the ground along it
//! and, on a swing arc, the band.

use std::path::Path;

use ohl_clearance::rules::{Requirement, WindSteps};
use ohl_clearance::zone::{Measure, Zone, ZoneCheckResult, ZoneRule, run_zone_check, wind_states};
use ohl_core::budget::Budget;
use ohl_core::units::{Stress, Temperature};
use ohl_line::Line;
use ohl_terrain::Terrain;
use ohl_weather::WeatherCase;

fn example() -> (Line, ohl_cables::Library, Terrain) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let line = Line::load(&root.join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap();
    let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
    let terrain =
        Terrain::load(&root.join("examples/synthetic-line/synthetic-survey.csv")).unwrap();
    (line, library, terrain)
}

/// `required` m to the ground.
fn ground_rule(required: f64) -> ZoneRule {
    ZoneRule {
        altitude: None,
        name: "ground".into(),
        voltages: Vec::new(),
        cases: Vec::new(),
        distance: Requirement::Fixed(required),
        classes: Vec::new(),
        ground: true,
        surface: None,
        wires: ohl_clearance::Wires::Sections,
        width: None,
        screen: false,
        to_ground: ohl_clearance::rules::ToGround::ByTerrain,
        calculation: None,
    }
}

fn run(measure: Measure, wind: &WindSteps, rules: Vec<ZoneRule>) -> ZoneCheckResult {
    let (line, library, terrain) = example();
    let mut c = WeatherCase::still("high wind", Temperature::from_celsius(15.0));
    c.wind_pressure = Stress::from_si(600.0);
    let states = wind_states(&[c], |_| true, wind);
    run_zone_check(
        &line,
        &library,
        Zone::new(measure),
        &Default::default(),
        rules,
        states,
        wind.arc.then_some(wind.margins()),
        None,
        Some(&terrain),
        &[],
        None,
        &Budget::new(),
        &ohl_clearance::zone_progress::ZoneProgress::new(),
        &Default::default(),
    )
    .unwrap()
}

fn close(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

#[test]
fn a_cut_per_finding_through_its_wire_point() {
    // 100 m: every span is below; 1 m: none is, the rule's lowest kept.
    for (required, below) in [(100.0, true), (1.0, false)] {
        let r = run(
            Measure::Vertical,
            &WindSteps::default(),
            vec![ground_rule(required)],
        );
        if below {
            assert!(!r.zone.findings.is_empty());
            assert_eq!(r.cuts.len(), r.zone.findings.len());
            for (c, f) in r.cuts.iter().zip(&r.zone.findings) {
                assert_eq!(&c.finding, f);
                assert!(c.below);
            }
        } else {
            assert!(r.zone.findings.is_empty());
            assert_eq!(r.cuts.len(), 1);
            assert!(!r.cuts[0].below);
            assert_eq!(Some(&r.cuts[0].finding), r.zone.lowest[0].as_ref());
        }
        for c in &r.cuts {
            let f = &c.finding;
            // The plane through the wire point, square to the span: the
            // finding's own wire crosses it there.
            assert!(
                c.wires.iter().any(|w| w.section == f.section
                    && w.span == f.span
                    && close(w.at, f.wire) < 1e-3),
                "{} {}",
                f.section,
                f.span
            );
            assert!(c.uz(f.wire)[0].abs() < 1e-9);
            assert!((c.along[0].hypot(c.along[1]) - 1.0).abs() < 1e-12);
            // The ground along it; the ground target within the slice
            // the wire was taken over (its depth along the line).
            assert!(!c.ground.is_empty());
            assert!(
                c.off(f.target).abs() <= ohl_clearance::zone::DEFAULT_DEPTH + 1e-9,
                "{}",
                c.off(f.target)
            );
            assert_eq!(c.zone_width, Some(ohl_clearance::zone::DEFAULT_WIDTH));
            assert!(c.band.is_none());
            assert!(c.half_width >= ohl_clearance::zone_cut::MIN_HALF_WIDTH);
            for w in &c.wires {
                assert!(c.uz(w.at)[0].abs() <= c.half_width + 1e-9);
            }
        }
        assert!(r.cutting.as_secs_f64() < 5.0);
    }
}

#[test]
fn a_cut_on_a_swing_arc_holds_the_band() {
    let wind = WindSteps {
        arc: true,
        ..WindSteps::default()
    };
    let mut rule = ground_rule(100.0);
    rule.cases = Vec::new();
    let r = run(Measure::Radial, &wind, vec![rule]);
    let on_arc: Vec<_> = r.cuts.iter().filter(|c| c.finding.arc.is_some()).collect();
    assert!(!on_arc.is_empty());
    for c in on_arc {
        let band = c.band.as_ref().unwrap();
        assert_eq!(band.outline.len(), 50);
        assert!(c.zone_width.is_none());
        // The wire point found lies in the band's plane, within its
        // radii about the axis (to the band's tolerance).
        let r_found = close(c.finding.wire, band.centre);
        let radii: Vec<f64> = band
            .outline
            .iter()
            .map(|p| close(*p, band.centre))
            .collect();
        let (lo, hi) = radii
            .iter()
            .fold((f64::INFINITY, 0.0f64), |(a, b), r| (a.min(*r), b.max(*r)));
        assert!(
            r_found >= lo - 0.5 && r_found <= hi + 0.5,
            "{r_found} {lo} {hi}"
        );
    }
}
