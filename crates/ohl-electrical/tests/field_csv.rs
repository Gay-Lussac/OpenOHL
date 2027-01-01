// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The CSV files of the electric and the magnetic field against a limit
//! (2027-01-01): each row's status, and the digits of what is just over.

use std::path::Path;

use ohl_core::units::Temperature;
use ohl_electrical::cross_section::Sources;
use ohl_electrical::limit::Limited;
use ohl_electrical::magnetic::{self, CircuitCurrent, CutAt, CutSpec, GivenPoint, StationSpec};
use ohl_electrical::{electric, limit};
use ohl_line::Line;

/// Both fields of the example, with a profile, a cut and a given point (the
/// magnetic one with a grid too); `terrain`: with a ground known everywhere
/// (the same the run takes without one).
fn fields(terrain: bool) -> (electric::ElectricField, magnetic::MagneticField) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/electrical");
    let text = std::fs::read_to_string(dir.join("double-circuit.ohl.json")).unwrap();
    let line = Line::from_json(&text).unwrap();
    let library = ohl_cables::Library::load(&dir.join("wires.ohlw")).unwrap();
    let temperature = Temperature::from_celsius(40.0);
    let case = ohl_weather::WeatherCase::still("still", temperature);
    let shapes: Vec<_> = ohl_line::solve::solve_line(&line, &library, &case)
        .into_iter()
        .map(Result::unwrap)
        .collect();
    let feet = electric::feet_ground(&line);
    let ground = |x: f64, y: f64| Some(feet(x, y));
    let src = Sources {
        line: &line,
        library: &library,
        shapes: &shapes,
        temperature,
        ground: terrain.then_some(&ground as _),
        jumpers: &[],
    };
    let stations = vec![StationSpec {
        from: "T1".into(),
        to: "T2".into(),
        fraction: Some(0.5),
    }];
    let cuts = vec![CutSpec {
        at: CutAt::Station {
            alignment: "main".into(),
            station: 150.0,
        },
        width: 20.0,
        above: 2.0,
        step: 1.0,
        label: Some("house, A".into()),
    }];
    let points = vec![GivenPoint {
        name: "house".into(),
        x: 150.0,
        y: 5.0,
        z: None,
        height: Some(1.0),
    }];
    let e = electric::Settings {
        stations: stations.clone(),
        cuts: cuts.clone(),
        points: points.clone(),
        ground_model: electric::GroundModel::Plane,
        ..electric::Settings::default()
    };
    let current = |circuit: &str| CircuitCurrent {
        circuit: circuit.into(),
        amps: 1000.0,
        reverse: false,
    };
    let m = magnetic::Settings {
        currents: vec![current("North"), current("South")],
        stations,
        cuts,
        points,
        grids: vec![("T1".into(), "T2".into())],
        step: 10.0,
        ..magnetic::Settings::default()
    };
    (
        electric::run(&src, &e, None).unwrap(),
        magnetic::run(&src, &m, None).unwrap(),
    )
}

/// (kind, value, limit, margin, status) of each row, the first three cells as
/// written.
fn rows(csv: &str) -> Vec<(String, [String; 3], String)> {
    let head: Vec<&str> = csv.lines().next().unwrap().split(',').collect();
    assert_eq!(head[head.len() - 2..], ["label", "status"]);
    // (From the end: a label in quotes may hold a comma.)
    let magnetic = head.contains(&"b_ut");
    csv.lines()
        .skip(1)
        .map(|l| {
            let c: Vec<&str> = l.split(',').collect();
            let value = c[10].to_owned();
            let at = if magnetic { 12 } else { 11 };
            let cells = [value, c[at].to_owned(), c[at + 1].to_owned()];
            (c[0].to_owned(), cells, (*c.last().unwrap()).to_owned())
        })
        .collect()
}

/// What the rows of `csv` must say with this limit: `passes` the status of a
/// profile's, a grid's or a given point's row that holds.
fn check(csv: &str, passes: &str, judged: &limit::Judged) {
    let mut over_in_cut = 0;
    for (kind, [value, limit, margin], status) in rows(csv) {
        let number = |t: &str| t.parse::<f64>().unwrap();
        let over = number(&value) > number(&limit);
        let said = format!("{kind} {value} {limit} {margin} {status}");
        assert_eq!(over, number(&margin) < 0.0, "{said}");
        if kind == "cut" {
            assert!(["fail", "not checked"].contains(&status.as_str()), "{said}");
            assert!(status != "fail" || over, "{said}");
            over_in_cut += usize::from(status == "fail");
        } else {
            assert_eq!(status, if over { "fail" } else { passes }, "{said}");
        }
    }
    let cut = judged.over(limit::Kind::Cut, 0).is_some();
    assert_eq!(cut, over_in_cut > 0);
}

/// Limits at the largest value of the profile and a little under it, at the
/// largest of the cut at 1 m and a little under that.
#[test]
fn a_row_passes_only_what_was_compared_and_holds() {
    for terrain in [true, false] {
        let passes = if terrain { "pass" } else { "not all checked" };
        let (mut e, mut m) = fields(terrain);
        // Without a limit: nothing is said.
        for csv in [electric::csv(&e), magnetic::csv(&m)] {
            assert!(
                rows(&csv)
                    .iter()
                    .all(|r| r.1[1].is_empty() && r.2.is_empty())
            );
        }
        let cut = |c: &magnetic::FieldCut| limit::at_height(&c.values, 1.0).unwrap();
        for most in [e.profiles[0].max_kv_m, cut(&e.cuts[0])] {
            for (less, fails) in [(0.0, false), (1e-6, true)] {
                e.limit_kv_m = Some(most - less);
                e.judge();
                let csv = electric::csv(&e);
                check(&csv, passes, &e.judged().unwrap());
                if most == e.profiles[0].max_kv_m {
                    let failed = |r: &(String, _, String)| r.0 == "profile" && r.2 == "fail";
                    assert_eq!(rows(&csv).iter().any(failed), fails);
                }
            }
        }
        for most in [m.profiles[0].max_ut, cut(&m.cuts[0])] {
            for (less, fails) in [(0.0, false), (1e-6, true)] {
                m.limit_ut = Some(most - less);
                m.judge();
                let csv = magnetic::csv(&m);
                check(&csv, passes, &m.judged().unwrap());
                if most == m.profiles[0].max_ut {
                    let failed = |r: &(String, _, String)| r.0 == "profile" && r.2 == "fail";
                    assert_eq!(rows(&csv).iter().any(failed), fails);
                }
            }
        }
        // A part left out: no row passes, one over the limit still fails.
        e.notes.push("NOT ALL CHECKED: S1 span 1".into());
        check(&electric::csv(&e), "not all checked", &e.judged().unwrap());
    }
}
