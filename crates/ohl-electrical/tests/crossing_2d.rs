// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The fields' 2D profiles near wires of the line's other spans, which the 2D
//! method does not take: a line that crosses or runs beside, against the
//! program's 3D model (2027-01-01).

use std::path::Path;

use ohl_core::units::Temperature;
use ohl_electrical::cross_section::Sources;
use ohl_electrical::electric::{self, GroundModel};
use ohl_electrical::magnetic::{self, CircuitCurrent, GivenPoint, Model, StationSpec};
use ohl_line::Line;
use serde_json::json;

/// Another line of three phases side by side, 5 m apart: where its structures
/// stand, and how high above the ground its wires hang there, m.
type Other = (Vec<[f64; 2]>, f64);

/// T1–T2–T3, 300 m each along x over level ground, three phases 10 m apart
/// and `up` m above it at the structures, and the other lines X1, X2…
fn line(up: f64, others: &[Other]) -> (Line, ohl_cables::Library) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/electrical");
    let text = std::fs::read_to_string(folder.join("double-circuit.ohl.json")).unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
    let (mut structures, mut sections) = (Vec::new(), Vec::new());
    let mut add = |name: &str, at: &[[f64; 2]], up: f64, apart: f64| {
        let (a, b) = (at[0], at[1]);
        let long = (b[0] - a[0]).hypot(b[1] - a[1]);
        let left = [-(b[1] - a[1]) / long, (b[0] - a[0]) / long];
        for (k, p) in at.iter().enumerate() {
            let clamp = |i: i32| {
                let s = apart * f64::from(i - 1);
                json!({"label": format!("W{i}"), "set": i + 1,
                    "position": [p[0] + s * left[0], p[1] + s * left[1], 400.0 + up]})
            };
            structures.push(json!({"id": format!("{name}{}", k + 1),
                "position": [p[0], p[1], 400.0], "orientation_deg": 0.0,
                "wires": (0..3).map(clamp).collect::<Vec<_>>()}));
        }
        for i in 1..=3 {
            let points: Vec<_> = (1..=at.len())
                .map(|k| json!({"structure": format!("{name}{k}"), "set": i}))
                .collect();
            sections.push(
                json!({"id": format!("{name}-L{i}"), "cable": "acsr-drake-26-7",
                "circuit_name": name, "phase_label": format!("L{i}"), "system": "sysA",
                "bundle": 1, "points": points, "stringing": {"kind": "tension",
                    "horizontal_tension": 25000.0, "temperature": 15.0}}),
            );
        }
    };
    add("T", &[[0.0, 0.0], [300.0, 0.0], [600.0, 0.0]], up, 10.0);
    for (k, (at, up)) in others.iter().enumerate() {
        add(&format!("X{}-", k + 1), at, *up, 5.0);
    }
    v["alignment_points"] = json!([
        {"id": "P1", "position": [0.0, 0.0, 400.0], "structure": "T1"},
        {"id": "P2", "position": [300.0, 0.0, 400.0], "structure": "T2"},
        {"id": "P3", "position": [600.0, 0.0, 400.0], "structure": "T3"},
    ]);
    v["structures"] = structures.into();
    v["sections"] = sections.into();
    let library = ohl_cables::Library::load(&folder.join("wires.ohlw")).unwrap();
    (Line::from_json(&v.to_string()).unwrap(), library)
}

/// What a run of each field gives: the largest value of each profile in 2D
/// and in 3D, and the 2D runs' notes.
struct Both {
    largest: [Vec<[f64; 2]>; 2],
    notes: [Vec<String>; 2],
    warnings: Vec<Vec<String>>,
}

/// The profiles across T1–T2 at `stations` m along it, 50 m to either side,
/// and the given `points`.
fn both(line: &Line, library: &ohl_cables::Library, stations: &[f64], points: &[[f64; 2]]) -> Both {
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
    let stations: Vec<StationSpec> = (stations.iter())
        .map(|t| StationSpec {
            from: "T1".into(),
            to: "T2".into(),
            fraction: Some(t / 300.0),
        })
        .collect();
    let points: Vec<GivenPoint> = (points.iter().enumerate())
        .map(|(k, p)| GivenPoint {
            name: format!("P{k}"),
            x: p[0],
            y: p[1],
            z: None,
            height: None,
        })
        .collect();
    let electric = |model: Model| {
        let settings = electric::Settings {
            model,
            stations: stations.clone(),
            points: points.clone(),
            width: 50.0,
            ground_model: GroundModel::Plane,
            ..Default::default()
        };
        electric::run(&src, &settings, None).unwrap()
    };
    let mut circuits: Vec<&str> = (line.sections.iter())
        .map(|s| s.circuit_name.as_str())
        .collect();
    circuits.sort_unstable();
    circuits.dedup();
    let magnetic = |model: Model| {
        let settings = magnetic::Settings {
            model,
            stations: stations.clone(),
            points: points.clone(),
            width: 50.0,
            currents: (circuits.iter())
                .map(|c| CircuitCurrent {
                    circuit: (*c).into(),
                    amps: 500.0,
                    reverse: false,
                })
                .collect(),
            ..Default::default()
        };
        magnetic::run(&src, &settings, None).unwrap()
    };
    let (e2, e3) = (electric(Model::TwoD), electric(Model::ThreeD));
    let (m2, m3) = (magnetic(Model::TwoD), magnetic(Model::ThreeD));
    let of = |a: Vec<f64>, b: Vec<f64>| a.into_iter().zip(b).map(|(a, b)| [a, b]).collect();
    let e = |f: &electric::ElectricField| f.profiles.iter().map(|p| p.max_kv_m).collect();
    let m = |f: &magnetic::MagneticField| f.profiles.iter().map(|p| p.max_ut).collect();
    Both {
        largest: [of(e(&e2), e(&e3)), of(m(&m2), m(&m3))],
        notes: [e2.notes, m2.notes],
        warnings: m2.profiles.into_iter().map(|p| p.warnings).collect(),
    }
}

/// By how much the largest electric and magnetic field of a profile are too
/// low in 2D, %, the most over the heights of both lines and over the order
/// and the turn of the other's phases; beyond what 2D and 3D differ by without
/// it. `other`: its structures, `t`: the profile's place.
fn most(other: &[[f64; 2]], t: f64) -> [f64; 2] {
    let mut most = [f64::NEG_INFINITY; 2];
    for up in [16.0, 22.0] {
        let (alone, library) = line(up, &[]);
        let alone = both(&alone, &library, &[t], &[]);
        for high in [10.0, 14.0, up + 8.0] {
            let (l, library) = line(up, &[(other.to_vec(), high)]);
            for labels in [
                [1, 2, 3],
                [2, 3, 1],
                [3, 1, 2],
                [3, 2, 1],
                [2, 1, 3],
                [1, 3, 2],
            ] {
                let mut l = l.clone();
                let phases = l.sections.iter_mut().filter(|s| s.id.starts_with('X'));
                for (s, k) in phases.zip(labels) {
                    s.phase_label = format!("L{k}");
                }
                let b = both(&l, &library, &[t], &[]);
                for (f, m) in most.iter_mut().enumerate() {
                    let r = |b: &Both| b.largest[f][0][0] / b.largest[f][0][1];
                    *m = m.max(100.0 * (1.0 - r(&b) / r(&alone)));
                }
            }
        }
    }
    most
}

/// The figures of the note and the theory pages.
#[test]
fn the_2d_profiles_are_too_low_near_another_line() {
    let check = |what: &str, apart: f64, m: [f64; 2], range: std::ops::Range<f64>| {
        eprintln!("{what} {apart} m: E {:.1} %, B {:.1} %", m[0], m[1]);
        let most = m[0].max(m[1]);
        assert!(range.contains(&most), "{what} {apart} m: {m:?}");
    };
    // Across T1–T2 at a right angle, its nearest wire this far from the
    // profile (below 0: the profile between its wires).
    for (apart, range) in [
        (-5.0, 60.0..73.5),
        (0.0, 60.0..73.5),
        (10.0, 36.0..41.5),
        (30.0, 8.0..10.5),
        (50.0, 4.0..5.1),
        (100.0, 1.0..2.0),
    ] {
        let m = most(&[[145.0, -100.0], [145.0, 100.0]], 140.0 - apart);
        check("crossing", apart, m, range);
    }
    // Beside it, its nearest wire this far from the profile's end.
    for (apart, range) in [
        (-5.0, 90.0..95.0),
        (0.0, 90.0..95.0),
        (10.0, 3.0..5.0),
        (30.0, 1.0..2.2),
        (50.0, 0.0..1.2),
    ] {
        let y = 55.0 + apart;
        let m = most(&[[0.0, y], [300.0, y], [600.0, y]], 150.0);
        check("beside", apart, m, range);
    }
}

const OTHERS: &str = "NOT ON THE SAFE SIDE: 2D near wires of other spans, crossing or running \
                      beside: ";

/// What both fields say of the other lines near `stations` and `points`:
/// (places, of them all, the text from there on); nothing: none.
#[track_caller]
fn said(others: &[Other], stations: &[f64], points: &[[f64; 2]]) -> Option<String> {
    let (l, library) = line(20.0, others);
    let b = both(&l, &library, stations, points);
    let [e, m] = b.notes.map(|notes| {
        let of: Vec<_> = notes
            .iter()
            .filter_map(|n| n.strip_prefix(OTHERS))
            .collect();
        assert!(of.len() < 2, "{of:?}");
        (of.first()).map(|n| n.split_once(". The 2D").unwrap().0.to_owned())
    });
    assert_eq!(e, m);
    // (Of the magnetic field each profile says it too.)
    let warned = (b.warnings.iter().flatten()).any(|w| w.contains("not in this cross-section"));
    assert!(!warned || m.is_some());
    e
}

/// One note, with how many places and the nearest; a line farther away, and
/// the line's own next spans, are none.
#[test]
fn other_lines_near_a_2d_profile_are_said_once() {
    let crossing = (vec![[150.0, -100.0], [150.0, 100.0]], 30.0);
    let n = said(std::slice::from_ref(&crossing), &[10.0, 100.0, 150.0], &[]);
    assert_eq!(
        n.as_deref(),
        Some(
            "2 of 3 places, the nearest at T1–T2 150.0 m, where wires of span X1-1–X1-2 pass \
             over or under it"
        )
    );
    let n = said(
        std::slice::from_ref(&crossing),
        &[60.0],
        &[[50.0, -20.0], [100.0, 30.0]],
    );
    assert_eq!(
        n.as_deref(),
        Some("3 of 3 places, the nearest at point P1, 45 m from wires of span X1-1–X1-2")
    );
    assert_eq!(said(&[crossing], &[20.0], &[]), None);
    let beside = |y: f64| (vec![[0.0, y], [300.0, y], [600.0, y]], 20.0);
    let n = said(&[beside(300.0), beside(75.0)], &[150.0], &[]);
    assert_eq!(
        n.as_deref(),
        Some("1 of 1 places, the nearest at T1–T2 150.0 m, 20 m from wires of span X2-1–X2-2")
    );
    assert_eq!(said(&[beside(110.0)], &[150.0], &[]), None);
    assert_eq!(said(&[], &[0.0, 150.0, 300.0], &[]), None);
}
