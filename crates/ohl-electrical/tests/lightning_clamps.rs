// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The lightning check of a phase whose strings reach past the cuts next to
//! a structure: looked at at its clamp, never left out (2027-01-01).

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize};

use ohl_clearance::lightning::{LightningRule, Method, StrikingDistance};
use ohl_core::units::Temperature;
use ohl_electrical::cross_section::Sources;
use ohl_electrical::lightning::{self, Report, Row};
use ohl_line::Line;

/// The shielded example, its clamps at T1 5 m into the span.
fn example() -> serde_json::Value {
    let file = "../../examples/lightning/shielded-line.ohl.json";
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
    serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap()
}

/// The report of `line` under `method` with a step of `step` m.
fn checked(line: &serde_json::Value, method: Method, step: f64) -> (Report, LightningRule) {
    let line = Line::from_json(&line.to_string()).unwrap();
    let cables = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables");
    let library = ohl_cables::Library::load(&cables).unwrap();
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
    let rule = LightningRule {
        method,
        step,
        ..LightningRule::blank("rule")
    };
    let (done, cancel) = (AtomicUsize::new(0), AtomicBool::new(false));
    let report = lightning::check(&src, &rule, 0, "still", &done, &cancel);
    (report, rule)
}

fn angle(of: f64) -> Method {
    Method::Angle {
        outer: of,
        inner: of,
    }
}

/// The row of S1 from T1 to T2.
#[track_caller]
fn first(report: &Report) -> &Row {
    let mut rows = report.rows.iter().filter(|r| r.section == "S1");
    rows.find(|r| r.from == "T1").expect("no row")
}

/// With the shielding wires low over the phases at T1 and high at T2, S1
/// needs the largest angle at its clamp at T1, which no cut of a 4 m step
/// looks at: found there.
#[test]
fn a_phase_exposed_at_its_clamp_only() {
    let mut line = example();
    for (k, up) in [(0, -5.0), (1, 10.0)] {
        for w in line["structures"][k]["wires"].as_array_mut().unwrap() {
            if w["label"].as_str().unwrap().starts_with('G') {
                w["position"][2] = (w["position"][2].as_f64().unwrap() + up).into();
            }
        }
    }
    let (report, _) = checked(&line, angle(1.0), 4.0);
    let angles: Vec<(f64, f64)> = (report.cuts.iter().filter(|c| c.from == "T1"))
        .flat_map(|c| c.phases.iter().map(|p| (c.along, p)))
        .filter(|(_, p)| p.section == "S1")
        .map(|(along, p)| (along, p.margin.unwrap()))
        .collect();
    // Its first cut is at the clamp.
    let (clamp, rest) = angles.split_first().unwrap();
    assert!((clamp.0 - 5.0).abs() < 0.1, "{clamp:?}");
    let other = rest.iter().map(|a| a.1).fold(0.0, f64::max);
    assert!(clamp.1 > other + 0.01, "{clamp:?} {other}");
    let (report, rule) = checked(&line, angle(0.5 * (clamp.1 + other)), 4.0);
    let row = first(&report);
    assert!(!row.passes());
    // It stands for the string and half the way to the next cut.
    let want = 0.5 * (clamp.0 + rest[0].0);
    assert!((row.exposed - want).abs() < 1e-9, "{} {want}", row.exposed);
    assert!((row.worst_along - clamp.0).abs() < 1e-9);
    assert!(!row.exposed_parts.is_empty());
    let csv = lightning::csv(&report.rows, &[rule], &report.notes);
    assert!(
        csv.lines()
            .any(|l| l.contains(",S1,1,T1,") && l.ends_with(",exposed"))
    );
}

/// The theory page's example: the phase under the others, covered in every
/// cut of a 10 m step but the one at its clamp at the dead end.
#[test]
fn the_theory_pages_example() {
    let distance = StrikingDistance::Typed(24.6);
    let sphere = Method::Sphere {
        distance,
        ground_factor: 1.0,
    };
    let (report, _) = checked(&example(), sphere, 10.0);
    let mut rows = report.rows.iter();
    let row = rows.find(|r| r.section == "S4" && r.to == "T5").unwrap();
    assert!(!row.passes());
    assert!((row.margin.unwrap() - 25.2).abs() < 0.05, "{row:?}");
    let exposed: Vec<f64> = (report.cuts.iter().filter(|c| c.to == "T5"))
        .filter(|c| c.phases.iter().any(|p| p.section == "S4" && p.exposed))
        .map(|c| c.along)
        .collect();
    assert_eq!(exposed, [row.worst_along]);
    assert!((314.9..315.1).contains(&row.worst_along), "{row:?}");
}

/// A span so short that no cut meets its wires: the phases have their rows.
/// (Before, none, and nothing said so but a grey note.)
#[test]
fn a_span_shorter_than_its_strings_and_a_step_has_its_rows() {
    let mut line = example();
    let structures = line["structures"].as_array_mut().unwrap();
    structures.truncate(2);
    structures[1]["position"][0] = 12.0.into();
    // (Its clamps fixed in place: the strings are drawn to T2 310 m away.)
    for s in structures.iter_mut() {
        let s = s.as_object_mut().unwrap();
        s.remove("points");
        s.remove("strings");
    }
    for w in structures[1]["wires"].as_array_mut().unwrap() {
        w["position"][0] = 7.0.into();
    }
    let stringing = line["sections"][0]["stringing"].clone();
    for s in line["sections"].as_array_mut().unwrap() {
        s["stringing"] = stringing.clone();
        s["points"].as_array_mut().unwrap().truncate(2);
    }
    line["alignments"][0]["points"] = serde_json::json!(["P1", "P2"]);
    line["alignment_points"] = serde_json::json!([
        {"id": "P1", "position": [0.0, 0.0, 500.0], "structure": "T1"},
        {"id": "P2", "position": [12.0, 0.0, 505.0], "structure": "T2"},
    ]);
    let distance = StrikingDistance::Typed(30.0);
    let sphere = Method::Sphere {
        distance,
        ground_factor: 1.0,
    };
    for method in [angle(30.0), sphere] {
        let (report, _) = checked(&line, method, 3.0);
        assert_eq!(report.rows.len(), 3, "{:#?}", report.notes);
        for r in &report.rows {
            assert!((4.9..7.1).contains(&r.worst_along), "{r:?}");
            assert!(r.margin.is_some(), "{r:?}");
        }
    }
}

/// The note of the wires left out counts the shielding wires only.
#[test]
fn only_shielding_wires_are_left_out_of_a_cut() {
    let (report, _) = checked(&example(), angle(30.0), 4.0);
    let of: Vec<&String> = (report.notes.iter())
        .filter(|n| n.contains("do not reach the cross-sections"))
        .collect();
    assert_eq!(of.len(), 1, "{:#?}", report.notes);
    assert!(of[0].starts_with("4 span(s) of shielding wires "), "{of:?}");
    assert!(!of[0].contains("section S"), "{of:?}");
}
