// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The line angle the fields' 2D profiles are warned of, where two routes
//! share a structure, run side by side, branch or cross (2027-01-01).

use std::path::Path;

use ohl_core::units::Temperature;
use ohl_electrical::cross_section::Sources;
use ohl_electrical::electric::{self, GroundModel};
use ohl_electrical::magnetic::{self, CircuitCurrent, Model, StationSpec};
use ohl_line::Line;
use serde_json::json;

/// A wire: its circuit and the ways from structure J of the structures it
/// runs over, degrees ([`J`]: J itself).
type Wire = (&'static str, &'static [f64]);

/// J among the ways from it.
const J: f64 = f64::INFINITY;

/// How far the other structures are from J, m.
const FAR: f64 = 200.0;

/// J with `wires`, each a section of phase L1 on its own clamps 20 m up.
fn line(folder: &Path, wires: &[Wire]) -> Line {
    let text = std::fs::read_to_string(folder.join("double-circuit.ohl.json")).unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
    let name = |way: &f64| {
        if *way == J {
            "J".to_owned()
        } else {
            format!("at {way}")
        }
    };
    let mut structures = std::collections::BTreeMap::new();
    let mut sections = Vec::new();
    for (k, (circuit, ways)) in wires.iter().enumerate() {
        for way in *ways {
            let far = if *way == J { 0.0 } else { FAR };
            let way_rad = if *way == J { 0.0 } else { way.to_radians() };
            let (x, y) = (far * way_rad.cos(), far * way_rad.sin());
            let clamp = json!({"label": format!("W{k}"), "set": k + 1,
                "position": [x, y, 420.0 + 2.0 * k as f64]});
            let of: &mut (f64, f64, Vec<_>) =
                structures.entry(name(way)).or_insert((x, y, Vec::new()));
            of.2.push(clamp);
        }
        let points: Vec<_> = (ways.iter())
            .map(|w| json!({"structure": name(w), "set": k + 1}))
            .collect();
        sections.push(json!({"id": format!("S{k}"), "cable": "acsr-drake-26-7",
            "circuit_name": circuit, "phase_label": "L1", "system": "sysA", "bundle": 1,
            "points": points, "stringing": {"kind": "tension",
                "horizontal_tension": 25000.0, "temperature": 15.0}}));
    }
    let first = name(&wires[0].1[0]);
    let at = |id: &str| [structures[id].0, structures[id].1, 400.0];
    v["alignment_points"] = json!([
        {"id": "P1", "position": at(&first), "structure": first},
        {"id": "P2", "position": at("J"), "structure": "J"},
    ]);
    v["alignments"][0]["points"] = json!(["P1", "P2"]);
    v["structures"] = (structures.iter())
        .map(|(id, (x, y, clamps))| {
            json!({"id": id, "position": [x, y, 400.0], "orientation_deg": 0.0, "wires": clamps})
        })
        .collect();
    v["sections"] = sections.into();
    Line::from_json(&v.to_string()).unwrap()
}

/// The line angle at J that the electric and the magnetic field's 2D
/// profile 10 m from it say, degrees (none: no note).
#[track_caller]
fn said(wires: &[Wire]) -> [Option<f64>; 2] {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/electrical");
    let line = line(&folder, wires);
    let library = ohl_cables::Library::load(&folder.join("wires.ohlw")).unwrap();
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
    let first = format!("at {}", wires[0].1[0]);
    let stations = vec![StationSpec {
        from: first,
        to: "J".into(),
        fraction: Some(1.0 - 10.0 / FAR),
    }];
    let e = electric::run(
        &src,
        &electric::Settings {
            model: Model::TwoD,
            stations: stations.clone(),
            ground_model: GroundModel::Plane,
            ..Default::default()
        },
        None,
    )
    .unwrap();
    let mut circuits: Vec<&str> = wires.iter().map(|w| w.0).collect();
    circuits.sort_unstable();
    circuits.dedup();
    let m = magnetic::run(
        &src,
        &magnetic::Settings {
            model: Model::TwoD,
            stations,
            currents: (circuits.iter())
                .map(|c| CircuitCurrent {
                    circuit: (*c).into(),
                    amps: 500.0,
                    reverse: false,
                })
                .collect(),
            ..Default::default()
        },
        None,
    )
    .unwrap();
    [e.notes, m.notes].map(|notes| {
        let of: Vec<f64> = (notes.iter())
            .filter(|n| n.starts_with("NOT ON THE SAFE SIDE: 2D near a line angle"))
            .map(|n| {
                let (_, angle) = n.split_once("from structure J: ").expect(n);
                angle[..angle.find('°').unwrap()].parse().unwrap()
            })
            .collect();
        assert!(of.len() < 2, "{notes:#?}");
        of.first().copied()
    })
}

/// Two routes side by side on both sides of the structure they share: their
/// angle is said, whether the wires run through it, end there, or are of
/// circuits that do not go on by their names.
#[test]
fn two_routes_side_by_side_on_both_sides() {
    let through: &[Wire] = &[("one", &[180.0, J, 30.0]), ("two", &[182.0, J, 32.0])];
    let ending: &[Wire] = &[
        ("one", &[180.0, J]),
        ("one", &[J, 30.0]),
        ("two", &[182.0, J]),
        ("two", &[J, 32.0]),
    ];
    let unnamed: &[Wire] = &[
        ("a", &[180.0, J]),
        ("b", &[J, 30.0]),
        ("c", &[182.0, J]),
        ("d", &[J, 32.0]),
    ];
    assert_eq!(said(through), [Some(30.0); 2]);
    assert_eq!(said(ending), [Some(30.0); 2]);
    // (The least of the turns between the four: 182° to 30° is 28°, and the
    // most of these over the spans, 180° to 30°.)
    assert_eq!(said(unnamed), [Some(30.0); 2]);
    let straight: &[Wire] = &[("one", &[180.0, J, 0.0]), ("two", &[182.0, J, 2.0])];
    assert_eq!(said(straight), [None; 2]);
}

/// Two routes that cross at a structure, each with a bend: by the spans'
/// directions alone two straight lines.
#[test]
fn two_routes_that_cross_with_a_bend() {
    let through: &[Wire] = &[("one", &[180.0, J, 30.0]), ("two", &[210.0, J, 0.0])];
    let ending: &[Wire] = &[
        ("one", &[180.0, J]),
        ("one", &[J, 30.0]),
        ("two", &[210.0, J]),
        ("two", &[J, 0.0]),
    ];
    assert_eq!(said(through), [Some(30.0); 2]);
    assert_eq!(said(ending), [Some(30.0); 2]);
}

/// Where a line ends, branches off, or has a second one beside it on one
/// side only.
#[test]
fn a_dead_end_a_tee_and_one_side_side_by_side() {
    let cases: [(&str, &[Wire], Option<f64>); 8] = [
        ("dead end", &[("one", &[180.0, J])], None),
        (
            "dead end of two side by side",
            &[("one", &[180.0, J]), ("one", &[182.0, J])],
            None,
        ),
        (
            "tee",
            &[("one", &[180.0, J, 0.0]), ("one", &[J, 90.0])],
            Some(90.0),
        ),
        (
            "a leg within 5° of the through line",
            &[("one", &[180.0, J, 0.0]), ("one", &[J, 3.0])],
            None,
        ),
        (
            "such a leg where the line turns",
            &[("one", &[180.0, J, 30.0]), ("one", &[J, 33.0])],
            Some(33.0),
        ),
        (
            "two side by side on one side, straight on",
            &[("one", &[180.0, J, 0.0]), ("two", &[J, 2.0])],
            None,
        ),
        (
            "two side by side on one side, with an angle",
            &[("one", &[180.0, J, 30.0]), ("two", &[J, 28.0])],
            Some(30.0),
        ),
        (
            "a wire that turns back beside itself",
            &[("one", &[180.0, J, 183.0])],
            Some(177.0),
        ),
    ];
    for (what, wires, want) in cases {
        assert_eq!(said(wires), [want; 2], "{what}");
    }
}
