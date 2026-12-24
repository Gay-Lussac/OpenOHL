// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl line --rules` with a jumper that can rest in two shapes without
//! wind (2026-12-17): checked in both, against the ground, this line's
//! wires and another line's jumper of two shapes (all four pairs), and in
//! the report; said in a note, what is left out in the wind as not on the
//! safe side.

use std::path::{Path, PathBuf};
use std::process::Command;

mod common;
use common::root;
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

const RULES: &str = "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"test\"\n\n\
    [[rule]]\nname = \"ground\"\ntarget = \"ground\"\nvertical = \"100 m\"\nwires = \"jumpers\"\n\n\
    [[rule]]\nname = \"own\"\ntarget = \"same_line\"\nradial = \"30 m\"\nwires = \"both\"\n\n\
    [[rule]]\nname = \"others\"\ntarget = \"other_lines\"\nradial = \"30 m\"\nwires = \"jumpers\"\n";

/// The example line with its jumper made INVENTED: stiff, 18 m long, two
/// shapes without wind some 7 m apart (`two`), moved by `dx` m along x.
fn line_file(dir: &Path, name: &str, two: bool, dx: f64) -> PathBuf {
    let text =
        std::fs::read_to_string(root().join("examples/synthetic-line/synthetic-line.ohl.json"))
            .unwrap();
    let mut d: serde_json::Value = serde_json::from_str(&text).unwrap();
    d["name"] = name.into();
    if two {
        let j = d["jumpers"][0].as_object_mut().unwrap();
        j.remove("sag");
        j.insert("length".into(), 18.0.into());
        j.insert("bending_stiffness".into(), 900.0.into());
        j.insert("angle_from_deg".into(), (-80.0).into());
    }
    let shift = |p: &mut serde_json::Value| p[0] = (p[0].as_f64().unwrap() + dx).into();
    if dx != 0.0 {
        for s in d["structures"].as_array_mut().unwrap() {
            shift(&mut s["position"]);
            for k in ["points", "wires"] {
                for p in s[k].as_array_mut().into_iter().flatten() {
                    shift(&mut p["position"]);
                }
            }
        }
        for p in d["alignment_points"].as_array_mut().into_iter().flatten() {
            if p["position"].is_array() {
                shift(&mut p["position"]);
            }
        }
    }
    let path = dir.join(format!("{name}.ohl.json"));
    std::fs::write(&path, serde_json::to_string(&d).unwrap()).unwrap();
    path
}

/// `ohl line` on `file` with `other`, in `cases`: what it prints and its
/// clearance rows.
fn check(dir: &Path, file: &Path, other: &Path, cases: &[&str]) -> (String, Vec<Vec<String>>) {
    let ex = root().join("examples/synthetic-line");
    let rules = dir.join("rules.ohlr");
    std::fs::write(&rules, RULES).unwrap();
    let csv = dir.join("c.csv");
    let mut command = Command::new(env!("CARGO_BIN_EXE_ohl"));
    command.arg("line").arg(file).arg("--library");
    command
        .arg(root().join("libraries/cables"))
        .arg("--weather");
    command.arg(ex.join("weather-cases.ohlwc"));
    for c in cases {
        command.args(["--case", c]);
    }
    let out = command
        .arg("--rules")
        .arg(&rules)
        .arg("--other-line")
        .arg(other)
        .arg("--terrain")
        .arg(ex.join("synthetic-survey.csv"))
        .arg("--clearance-csv")
        .arg(&csv)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.code().is_some_and(|c| c <= 1),
        "{text}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let table = std::fs::read_to_string(&csv).unwrap();
    (text, table.lines().skip(1).map(fields).collect())
}

/// A CSV row's fields (a quoted one holds commas).
fn fields(row: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut quoted = false;
    for c in row.chars() {
        match c {
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(String::new()),
            c => out.last_mut().unwrap().push(c),
        }
    }
    out
}

const JUMPER: &str = "jumper:J-T3-branch";
const OTHER: &str = "jumper:J-T3-branch, other shape";

#[test]
fn a_jumper_of_two_still_shapes_is_checked_in_both() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-both-shapes-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let line = line_file(&dir, "two", true, 0.0);
    let beside = line_file(&dir, "beside", true, 4.0);
    let (text, rows) = check(&dir, &line, &beside, &["everyday"]);
    // (rule, wire, other wire) → the clearance found.
    let found = |rows: &[Vec<String>], rule: &str, a: &str, b: &str| -> Option<f64> {
        rows.iter()
            .find(|r| r[0] != "envelope" && r[1] == rule && r[3] == a && r[7] == b)
            .map(|r| r[11].parse().unwrap())
    };
    // The ground: both shapes.
    let (g, go) = (
        found(&rows, "ground", JUMPER, "").expect("the jumper"),
        found(&rows, "ground", OTHER, "").expect("its other shape"),
    );
    // (They lie to either side: nearly as high as each other.)
    assert!((g - go).abs() > 0.01, "{g} {go}");
    // This line's wires: the other shape too, never the jumper's two
    // shapes nor the wires it hangs on.
    let own: Vec<&Vec<String>> = rows.iter().filter(|r| r[1] == "own").collect();
    assert!(own.iter().any(|r| r[3] == OTHER || r[7] == OTHER), "{text}");
    for r in &own {
        assert!(
            !(r[3].starts_with(JUMPER) && r[7].starts_with(JUMPER)),
            "{r:?}"
        );
    }
    // Another line's jumper: all four pairs, of different distances.
    let mut four = Vec::new();
    for a in [JUMPER, OTHER] {
        for b in [JUMPER, OTHER] {
            let b = format!("beside:{b}");
            four.push(found(&rows, "others", a, &b).unwrap_or_else(|| panic!("{a} {b}: {text}")));
        }
    }
    let least = four.iter().copied().fold(f64::INFINITY, f64::min);
    assert!(least < four[0] - 0.1, "{four:?}");
    assert!(
        text.contains(&format!("lowest radial {least:.2} m")),
        "{text}"
    );
    assert!(
        text.contains("note: 2 jumper(s) can rest in two shapes without wind (J-T3-branch, up to")
            && text.contains("beside:J-T3-branch, up to"),
        "{text}"
    );
    assert!(
        !text.contains("note: NOT ON THE SAFE SIDE: 2 jumper"),
        "{text}"
    );

    // In the wind only blown from the one of lowest energy: said.
    let (text, rows) = check(&dir, &line, &beside, &["high wind"]);
    assert!(rows.iter().all(|r| !r[3].ends_with("other shape")));
    assert!(
        text.contains(
            "note: NOT ON THE SAFE SIDE: 2 jumper(s) can rest in two shapes without wind"
        ),
        "{text}"
    );

    // Jumpers of one shape: nothing more, no note.
    let plain = line_file(&dir, "plain", false, 0.0);
    let plain_beside = line_file(&dir, "plain-beside", false, 4.0);
    let (text, rows) = check(&dir, &plain, &plain_beside, &["everyday", "high wind"]);
    assert!(rows.iter().all(|r| !r[3].ends_with("other shape")));
    assert!(!text.contains("two shapes without wind"), "{text}");

    // The report: the other shape's findings, and the note.
    let html = dir.join("w.html");
    let ex = root().join("examples/synthetic-line");
    let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .args(["report", "wires"])
        .arg(&line)
        .arg("--library")
        .arg(root().join("libraries/cables"))
        .arg("--rules")
        .arg(dir.join("rules.ohlr"))
        .arg("--weather")
        .arg(ex.join("weather-cases.ohlwc"))
        .args(["--case", "everyday", "--html"])
        .arg(&html)
        .output()
        .unwrap();
    assert!(
        out.status.code().is_some_and(|c| c <= 1),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let page = std::fs::read_to_string(&html).unwrap();
    assert!(page.contains("jumper J-T3-branch, other shape"));
    assert!(page.contains("1 jumper(s) can rest in two shapes without wind"));
    let _ = std::fs::remove_dir_all(&dir);
}
