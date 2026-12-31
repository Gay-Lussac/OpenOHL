// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl network check-offline` ends as the other commands that check
//! something (2026-12-30; before, with 0 whatever it found): 0 everything
//! checked and kept, 1 something not kept, 3 something NOT CHECKED, 2 an
//! error. The offline working set is written here without a network: two
//! invented lines on the same three towers, one wire each, 8 m apart.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use ohl_session::offline::{NEIGHBOURS_KEY, NeighbourLine, OfflineMeta};
use ohl_session::working_set::{Pick, WorkingSetSpec};
use ohl_session::{Role, Session};
use serde_json::{Value, json};

mod common;
use common::{ohl_in, root, text};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

const WIRES: &str = "acsr-examples.ohlw";

/// Towers at 0, 300 and 600 m with a wire `across` from their middle.
fn line(dir: &Path, tower: &str, section: &str, across: f64) -> ohl_line::Line {
    let id = |k: usize| format!("{tower}{}", k + 1);
    let structures: Vec<Value> = (0..3)
        .map(|k| {
            let x = 300.0 * k as f64;
            json!({
                "id": id(k), "position": [x, 0.0, 0.0], "orientation_deg": -90.0, "routes": ["main"],
                "wires": [{"label": "W", "position": [x, across, 30.0], "set": 1}]
            })
        })
        .collect();
    let points: Vec<Value> = (0..3)
        .map(|k| json!({"structure": id(k), "set": 1}))
        .collect();
    let line = json!({
        "format": "ohl-line", "version": 6, "name": "invented", "crs": "local",
        "routes": [{"id": "main", "name": "main"}],
        "structures": structures,
        "sections": [{
            "id": section, "cable": "acsr-drake-26-7", "bundle": 1, "points": points,
            "circuit_name": "C", "phase_label": "L1", "system": "s",
            "stringing": {"kind": "tension", "horizontal_tension": 25000.0, "temperature": 10.0}
        }],
        "systems": [{
            "id": "s", "name": "110", "kind": "ac", "voltage_kv": 110.0, "frequency_hz": 50.0,
            "phases": [{"label": "L1", "angle_deg": 0.0}]
        }]
    });
    let file = dir.join(format!("{section}.ohl.json"));
    std::fs::write(&file, line.to_string()).unwrap();
    ohl_line::Line::load(&file).unwrap()
}

/// The offline working set of line A with the neighbours of line B, whose
/// routes read what of it in library versions of their own (`own`).
fn exported(dir: &Path, own: Option<BTreeMap<String, BTreeSet<String>>>) -> PathBuf {
    let wires = std::fs::read_to_string(root().join("libraries/cables").join(WIRES)).unwrap();
    let mut whole = Session::open(&dir.join("whole.ohl")).unwrap();
    whole.import(&line(dir, "T", "S1", 4.0), "ana").unwrap();
    whole
        .put_library_file("ana", "cables", WIRES, &wires)
        .unwrap();
    whole.set_user("ana", "ben", Role::Designer).unwrap();
    let picks = vec![Pick::Route {
        route: "main".into(),
    }];
    let extent = whole.pick_extent(&picks).unwrap();
    let neighbours = vec![NeighbourLine {
        model: "B".into(),
        line: line(dir, "U", "R1", -4.0),
        libraries: BTreeMap::from([("cables".into(), BTreeMap::from([(WIRES.into(), wires)]))]),
        type_versions: BTreeMap::new(),
        own_versions: own,
    }];
    let meta = OfflineMeta {
        network: "test".into(),
        model: "A".into(),
        user: "ben".into(),
        time: String::new(),
        base: "0".repeat(64),
        export: String::new(),
        spec: WorkingSetSpec {
            name: String::new(),
            model: "A".into(),
            picks,
        },
        routes: vec!["main".into()],
        reach_m: 500.0,
        area: [-5000.0, -5000.0, 5000.0, 5000.0],
        max_margin: 0.0,
        library_pins: BTreeMap::new(),
        left_out: Default::default(),
        neighbour_lines: 1,
        neighbour_sections: 1,
        route_revisions: BTreeMap::new(),
        perimeter_m: 0.0,
    };
    let held = (
        NEIGHBOURS_KEY.to_owned(),
        serde_json::to_string(&neighbours).unwrap(),
    );
    let path = dir.join("ws.ohl");
    let replica = whole.replica_of(&extent);
    Session::write_offline(replica, &path, "ben", &[held], meta, "exported").unwrap();
    path
}

#[test]
fn the_check_of_an_offline_file_ends_with_what_it_found() {
    let dir = temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-check-offline-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    exported(&dir, Some(BTreeMap::new()));
    for (name, m) in [("near", 4), ("far", 12)] {
        let rule = format!(
            "[[rule]]\nname = \"other lines\"\ntarget = \"other_lines\"\nradial = \"{m} m\"\n"
        );
        std::fs::write(dir.join(format!("{name}.ohlr")), rule).unwrap();
    }
    let run = |args: &[&str]| {
        let out = ohl_in(&dir, &[&["network", "check-offline"], args].concat());
        let report: Option<Value> = serde_json::from_slice(&out.stdout).ok();
        (out.status.code().unwrap(), report, text(&out))
    };
    let clearances = |rules: &str| {
        let case = ["--check", "clearances", "--case", "10 °C"];
        run(&[&["ws.ohl"], &case[..], &["--rules", rules]].concat())
    };
    // The wires hang 8 m apart: 4 m are kept, 12 m are not.
    let (code, report, said) = clearances("near.ohlr");
    assert_eq!(report.unwrap()["status"], "every part checked", "{said}");
    assert_eq!(code, 0, "{said}");
    let (code, report, said) = clearances("far.ohlr");
    assert!(report.unwrap()["violations"].as_u64() > Some(0), "{said}");
    assert_eq!(code, 1, "{said}");
    // The shared towers have no type: their loads are there, their usage is
    // NOT CHECKED, and that alone takes "every part checked" away.
    let (code, report, said) = run(&["ws.ohl", "--check", "loads"]);
    let report = report.unwrap();
    assert_eq!(report["not_all_checked"], json!([]), "{said}");
    assert!(
        said.contains("NOT CHECKED: its usage on every line's loads"),
        "{said}"
    );
    assert_eq!(report["status"], "NOT ALL CHECKED", "{said}");
    assert_eq!(code, 3, "{said}");
    // An error: no such file's record, no such check.
    assert_eq!(run(&["whole.ohl", "--check", "loads"]).0, 2);
    assert_eq!(run(&["ws.ohl", "--check", "nothing"]).0, 2);
}

/// A neighbour whose route holds a wire version of its own, and a file of
/// before 2026-12-31 that does not tell: every check of it is not all checked,
/// with why (before, the line's version was taken without a word).
#[test]
fn a_neighbours_own_versions_leave_the_check_unfinished() {
    let of_route = BTreeMap::from([("section".to_owned(), BTreeSet::from(["R1".to_owned()]))]);
    for (name, own, why) in [
        (
            "own",
            Some(of_route),
            "line B: the routes of 1 section(s) (R1) hold library versions of their own",
        ),
        (
            "before",
            None,
            "line B: an export by a program of before 2026-12-31",
        ),
    ] {
        let dir = temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-check-{name}-{}", std::process::id())),
        );
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        exported(&dir, own);
        let rule = "[[rule]]\nname = \"other lines\"\ntarget = \"other_lines\"\nradial = \"4 m\"\n";
        std::fs::write(dir.join("near.ohlr"), rule).unwrap();
        for check in [
            &["clearances", "--case", "10 °C", "--rules", "near.ohlr"][..],
            &["fields", "--case", "10 °C", "--amps", "100"],
            &["electric", "--case", "10 °C"],
            &["loads"],
        ] {
            let args = [&["network", "check-offline", "ws.ohl", "--check"], check].concat();
            let out = ohl_in(&dir, &args);
            let said = text(&out);
            let report: Value = serde_json::from_slice(&out.stdout).expect(&said);
            assert_eq!(report["status"], "NOT ALL CHECKED", "{said}");
            let reasons = report["not_all_checked"].as_array().unwrap();
            let told = |r: &Value| r.as_str().unwrap().starts_with(why);
            assert_eq!(reasons.iter().filter(|r| told(r)).count(), 1, "{said}");
            assert_eq!(out.status.code(), Some(3), "{said}");
        }
    }
}
