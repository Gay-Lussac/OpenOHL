// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What an electrical result goes without is said with a mark (NOT ALL
//! CHECKED, NOT ON THE SAFE SIDE), not in grey and not left unsaid: a wire, a
//! circuit, a jumper, a span, a line angle where a line branches (2027-01-01).

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize};

use ohl_clearance::lightning::{LightningRule, Method};
use ohl_core::units::Temperature;
use ohl_electrical::cross_section::Sources;
use ohl_electrical::electric::{self, GroundModel};
use ohl_electrical::magnetic::{self, CircuitCurrent, GivenPoint, Model, StationSpec};
use ohl_electrical::{joint, lightning, surface_gradient};
use ohl_line::Line;
use ohl_line::jumper::JumperShape;
use ohl_line::solve::SectionShape;

const OPEN: &str = "NOT ALL CHECKED: ";

fn folder() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/electrical")
}

/// The double circuit as JSON, to change before it is read.
fn json() -> serde_json::Value {
    let text = std::fs::read_to_string(folder().join("double-circuit.ohl.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn read(v: &serde_json::Value) -> Line {
    Line::from_json(&v.to_string()).unwrap()
}

/// The example's wire library, changed in its text.
fn library(change: impl Fn(String) -> String) -> ohl_cables::Library {
    let path = folder().join("wires.ohlw");
    let text = change(std::fs::read_to_string(&path).unwrap());
    let mut library = ohl_cables::Library::default();
    library.add_toml(&path, &text).unwrap();
    library
}

fn whole() -> ohl_cables::Library {
    library(|t| t)
}

/// The library without the earth wire's type.
fn without_the_earth_wire() -> ohl_cables::Library {
    library(|t| t[..t.rfind("[[cable]]").unwrap()].to_owned())
}

fn shapes(line: &Line) -> Vec<SectionShape> {
    let case = ohl_weather::WeatherCase::still("still", Temperature::from_celsius(40.0));
    ohl_line::solve::solve_line(line, &whole(), &case)
        .into_iter()
        .map(Result::unwrap)
        .collect()
}

fn sources<'a>(
    line: &'a Line,
    library: &'a ohl_cables::Library,
    shapes: &'a [SectionShape],
    jumpers: &'a [JumperShape],
) -> Sources<'a> {
    Sources {
        line,
        library,
        shapes,
        temperature: Temperature::from_celsius(40.0),
        ground: None,
        jumpers,
    }
}

/// How many notes start with `start`.
#[track_caller]
fn once(notes: &[String], start: &str) {
    let n = notes.iter().filter(|n| n.starts_with(start)).count();
    assert_eq!(n, 1, "{start}: {notes:#?}");
}

fn station(fraction: f64) -> StationSpec {
    StationSpec {
        from: "T1".into(),
        to: "T2".into(),
        fraction: Some(fraction),
    }
}

fn amps(circuit: &str, amps: f64) -> CircuitCurrent {
    CircuitCurrent {
        circuit: circuit.into(),
        amps,
        reverse: false,
    }
}

fn electric_settings() -> electric::Settings {
    electric::Settings {
        stations: vec![station(0.5)],
        ground_model: GroundModel::Plane,
        ..Default::default()
    }
}

/// A wire type the library has not: in the line's own field, its parameters
/// and the lines' joint system.
#[test]
fn a_wire_type_missing_from_the_library() {
    let line = read(&json());
    let (shapes, library) = (shapes(&line), without_the_earth_wire());
    let start = format!("{OPEN}section EW: its wire type ew-synthetic-16 is not in the wire");
    let src = sources(&line, &library, &shapes, &[]);
    let e = electric::run(&src, &electric_settings(), None).unwrap();
    once(&e.notes, &start);
    let m = magnetic::run(&src, &magnetic::Settings::default(), None).unwrap();
    once(&m.notes, &start);
    let p = ohl_electrical::run(&line, &library, &shapes, src.temperature, None);
    once(&p.notes, &start);
    let mut notes = Vec::new();
    joint::line_wires(&line, &library, &shapes, &[], &[], "line B", &mut notes);
    once(&notes, &format!("{OPEN}line B: section EW: its wire type"));
}

/// Phases that cannot be read: the whole line is missing from the lines'
/// joint system.
#[test]
fn a_line_without_readable_phases_in_the_joint_system() {
    let mut line = read(&json());
    let shapes = shapes(&line);
    line.sections[0].system = Some("none such".into());
    let mut notes = Vec::new();
    let wires = joint::line_wires(&line, &whole(), &shapes, &[], &[], "line B", &mut notes);
    assert!(wires.is_empty());
    once(
        &notes,
        &format!("{OPEN}line B: its phases could not be read"),
    );
}

/// A circuit without a current: its field is missing. 0 A given is an answer,
/// and no note.
#[test]
fn a_circuit_without_a_current() {
    let line = read(&json());
    let (shapes, library) = (shapes(&line), whole());
    let src = sources(&line, &library, &shapes, &[]);
    let notes = |currents: Vec<CircuitCurrent>| {
        let settings = magnetic::Settings {
            currents,
            stations: vec![station(0.5)],
            ..Default::default()
        };
        magnetic::run(&src, &settings, None).unwrap().notes
    };
    let start = "NOT ON THE SAFE SIDE: circuit South: no current given, 0 A taken";
    once(&notes(vec![amps("North", 500.0)]), start);
    let both = notes(vec![amps("North", 500.0), amps("South", 0.0)]);
    assert!(!both.iter().any(|n| n.contains("no current given")));
}

/// An earth wire without a resistance has no induced current: one note for
/// its spans, by both ways to work them out.
#[test]
fn earth_wires_without_currents() {
    let line = read(&json());
    let shapes = shapes(&line);
    let library = library(|t| {
        let given = "ac_resistance = [{ temperature = \"20 °C\", resistance = \"0.30 Ω/km\" }]";
        assert!(t.contains(given));
        t.replace(given, "")
    });
    let src = sources(&line, &library, &shapes, &[]);
    for towers in [true, false] {
        let settings = magnetic::Settings {
            currents: vec![amps("*", 500.0)],
            stations: vec![station(0.5)],
            earth_wires: true,
            towers,
            ..Default::default()
        };
        let m = magnetic::run(&src, &settings, None).unwrap();
        once(
            &m.notes,
            &format!(
                "{OPEN}no earth wire currents in 2 span(s) (T1–T2, T2–T3): earth wire EW has no \
                 resistance"
            ),
        );
    }
    let p = ohl_electrical::run(&line, &library, &shapes, src.temperature, None);
    once(
        &p.notes,
        &format!("{OPEN}wire type ew-synthetic-16: no resistance"),
    );
}

/// North's L1 cut at T2 and joined by a jumper.
fn with_a_jumper() -> (Line, Vec<SectionShape>, Vec<JumperShape>) {
    let mut v = json();
    let t2 = &mut v["structures"][1];
    t2["wires"].as_array_mut().unwrap().push(serde_json::json!(
        {"label": "W11", "position": [300.4, 5.0, 424.0], "set": 11}
    ));
    let sections = v["sections"].as_array_mut().unwrap();
    let mut b = sections[0].clone();
    sections[0]["points"] =
        serde_json::json!([{"structure": "T1", "set": 1}, {"structure": "T2", "set": 1}]);
    b["id"] = "NL1b".into();
    b["points"] =
        serde_json::json!([{"structure": "T2", "set": 11}, {"structure": "T3", "set": 1}]);
    sections.push(b);
    v["jumpers"] = serde_json::json!([{
        "id": "J1", "cable": "acsr-drake-26-7",
        "from": {"structure": "T2", "set": 1}, "to": {"structure": "T2", "set": 11},
        "sag": 1.0, "temperature": 15.0
    }]);
    let line = read(&v);
    let shapes = shapes(&line);
    let case = ohl_weather::WeatherCase::still("still", Temperature::from_celsius(40.0));
    let jumpers = ohl_line::jumper::solve_jumpers(&line, &whole(), &case, &shapes)
        .into_iter()
        .map(Result::unwrap)
        .collect();
    (line, shapes, jumpers)
}

/// A jumper at no section's end has no current and no voltage of its own; one
/// between two ends of its phase has both, and no note.
#[test]
fn a_jumper_at_no_sections_end() {
    let (mut line, shapes, jumpers) = with_a_jumper();
    let library = whole();
    let notes = |line: &Line| {
        let src = sources(line, &library, &shapes, &jumpers);
        let settings = magnetic::Settings {
            currents: vec![amps("*", 500.0)],
            stations: vec![station(0.5)],
            ..Default::default()
        };
        let m = magnetic::run(&src, &settings, None).unwrap().notes;
        (
            m,
            electric::run(&src, &electric_settings(), None)
                .unwrap()
                .notes,
        )
    };
    let of_current = "NOT ON THE SAFE SIDE: jumpers without a current of their own: J1 (not at a";
    let of_voltage = "NOT ON THE SAFE SIDE: jumper(s) J1 end at no section's end";
    let (m, e) = notes(&line);
    assert!(!m.iter().any(|n| n.starts_with(of_current)), "{m:?}");
    assert!(!e.iter().any(|n| n.starts_with(of_voltage)), "{e:?}");
    // Both its ends on the second wire, which runs through at T2.
    let middle = line.sections[1].points[1].clone();
    line.jumpers[0].from = middle.clone().into();
    line.jumpers[0].to = middle.into();
    let (m, e) = notes(&line);
    once(&m, of_current);
    once(&e, of_voltage);
}

/// Two wires of one phase: the second is left out of the matrices.
#[test]
fn two_wires_of_one_phase_in_the_parameters() {
    let mut line = read(&json());
    let shapes = shapes(&line);
    let second = line.sections.iter_mut().find(|s| s.id == "NL2").unwrap();
    second.phase_label = "L1".into();
    let at = Temperature::from_celsius(40.0);
    let p = ohl_electrical::run(&line, &whole(), &shapes, at, None);
    once(
        &p.notes,
        &format!("{OPEN}span T1–T2: two wires of sysA phase 1, and section NL2"),
    );
}

/// A span without a cross-section (its structures at one place): missing from
/// the field, the parameters and the lightning check.
#[test]
fn a_span_without_a_cross_section() {
    let mut line = read(&json());
    let (shapes, library) = (shapes(&line), whole());
    line.structures[1].position = line.structures[0].position;
    let start = format!("{OPEN}span T1–T2 has no cross-section");
    let src = sources(&line, &library, &shapes, &[]);
    let settings = electric::Settings {
        stations: Vec::new(),
        ..electric_settings()
    };
    let e = electric::run(&src, &settings, None).unwrap();
    assert_eq!(e.profiles.len(), 1);
    once(&e.notes, &start);
    let g = surface_gradient::run(&src, &surface_gradient::Settings::default()).unwrap();
    once(&g.notes, &start);
    let p = ohl_electrical::run(&line, &library, &shapes, src.temperature, None);
    once(&p.notes, &start);
    let rule = LightningRule {
        method: Method::Angle {
            outer: 30.0,
            inner: 45.0,
        },
        ..LightningRule::blank("angle")
    };
    let (done, cancel) = (AtomicUsize::new(0), AtomicBool::new(false));
    let report = lightning::check(&src, &rule, 0, "still", &done, &cancel);
    assert!(!report.rows.is_empty());
    once(
        &report.notes,
        "NOT CHECKED, NOT ON THE SAFE SIDE: the phases of span T1–T2 are not looked at",
    );
}

/// The earth wire starting 20 m from T1, its strings reaching that far.
fn on_long_strings(shapes: &[SectionShape]) -> Vec<SectionShape> {
    let mut shapes = shapes.to_vec();
    let ew = shapes.iter_mut().find(|s| s.section == "EW").unwrap();
    let points = &mut ew.spans[0].points;
    points.retain(|p| p[0] >= 20.0);
    assert!(points[0][0] < 30.0);
    shapes
}

/// Where one wire's strings reach past the middle of a stretch, the other
/// wires there keep the charges of their own place. (Before, all of them took
/// the span's mean charges: where the ground rises towards the structure, far
/// too little.)
#[test]
fn the_charges_beside_long_strings() {
    let line = read(&json());
    let (shapes, library) = (shapes(&line), whole());
    let short = on_long_strings(&shapes);
    let feet = electric::feet_ground(&line);
    // A bank at T1, 14 m high, down to nothing 25 m from it.
    let ground = |x: f64, y: f64| Some(feet(x, y) + 14.0 * ((25.0 - x) / 15.0).clamp(0.0, 1.0));
    let field = |shapes: &[SectionShape], stretches: usize| {
        let src = Sources {
            ground: Some(&ground),
            ..sources(&line, &library, shapes, &[])
        };
        let settings = electric::Settings {
            stretches,
            stations: vec![station(0.03)],
            ..electric_settings()
        };
        electric::run(&src, &settings, None).unwrap().profiles[0].max_kv_m
    };
    let (full, strings, mean) = (field(&shapes, 24), field(&short, 24), field(&short, 1));
    eprintln!(
        "9 m from T1: {full:.3} kV/m; on long strings {strings:.3}, at the mean charges {mean:.3}"
    );
    assert!((strings / full - 1.0).abs() < 0.03, "{strings} {full}");
    assert!(mean < 0.95 * full, "{mean} {full}");
}

/// A station under a wire's strings: no surface gradient of that wire there.
#[test]
fn a_wire_that_does_not_reach_the_station_of_the_gradient() {
    let line = read(&json());
    let (shapes, library) = (on_long_strings(&shapes(&line)), whole());
    let src = sources(&line, &library, &shapes, &[]);
    let settings = surface_gradient::Settings {
        stations: vec![station(0.03)],
        ends: false,
        ..Default::default()
    };
    let g = surface_gradient::run(&src, &settings).unwrap();
    once(
        &g.notes,
        &format!("{OPEN}no surface gradient at T1–T2 9.0 m of section EW span 1"),
    );
}

/// The angle where a line branches is seen, and the magnetic field's 2D
/// points and grids are looked at as its profiles are.
#[test]
fn the_angle_of_a_branch() {
    let mut v = json();
    let structures = v["structures"].as_array_mut().unwrap();
    let wire = |x: f64, y: f64, set: u32| serde_json::json!({"label": format!("W{set}"), "position": [x, y, 424.0], "set": set});
    (structures[1]["wires"].as_array_mut().unwrap()).push(wire(300.0, 7.0, 12));
    structures.push(serde_json::json!({
        "id": "T4", "position": [300.0, 250.0, 402.0], "wires": [wire(300.0, 250.0, 12)]
    }));
    let sections = v["sections"].as_array_mut().unwrap();
    let mut branch = sections[0].clone();
    branch["id"] = "B1".into();
    branch["circuit_name"] = "Branch".into();
    branch["points"] =
        serde_json::json!([{"structure": "T2", "set": 12}, {"structure": "T4", "set": 12}]);
    sections.push(branch);
    let line = read(&v);
    let (shapes, library) = (shapes(&line), whole());
    let src = sources(&line, &library, &shapes, &[]);
    let angle = "NOT ON THE SAFE SIDE: 2D near a line angle of more than 5°: ";
    let settings = electric::Settings {
        model: Model::TwoD,
        stations: vec![station(0.5), station(0.95)],
        ..electric_settings()
    };
    let e = electric::run(&src, &settings, None).unwrap();
    once(
        &e.notes,
        &format!("{angle}1 of 2 places, the largest at T1–T2 285.0 m, 15 m"),
    );
    assert!(e.notes.iter().any(|n| n.contains("from structure T2: 90°")));
    let point = |name: &str, x: f64| GivenPoint {
        name: name.into(),
        x,
        y: 0.0,
        z: None,
        height: None,
    };
    let settings = magnetic::Settings {
        model: Model::TwoD,
        currents: vec![amps("*", 500.0)],
        stations: vec![station(0.95)],
        points: vec![point("far", 100.0), point("near", 290.0)],
        grids: vec![("T1".into(), "T2".into())],
        grid_step: Some(25.0),
        width: 50.0,
        ..Default::default()
    };
    let m = magnetic::run(&src, &settings, None).unwrap();
    // The profile, the near point and the grid's rows at 250, 275 and 300 m.
    once(&m.notes, &format!("{angle}5 of 16 places, the largest at "));
    assert!(
        m.profiles[0]
            .warnings
            .iter()
            .any(|w| w.contains("line angle of 90.0° at structure T2"))
    );
}
