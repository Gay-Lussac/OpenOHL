// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A section (and the jumper on it) that does not solve is named with why
//! in what is made of the line — the heights report, the summary, another
//! version on the sheets, the fields, the wire clearance report — never
//! left out in silence.

use std::path::PathBuf;

mod common;
use common::{example, ohl, root, text};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

const JUMPER: &str = "J-T3-branch";

/// Part of why S1 does not solve.
const WHY: &str = "rolling over the sheaves";

/// A folder with the example line whose section S1 is strung so slack that
/// it does not solve.
fn bad_line(name: &str) -> (PathBuf, String) {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-not-solved-{name}-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let line = std::fs::read_to_string(example("synthetic-line.ohl.json")).unwrap();
    let mut line: serde_json::Value = serde_json::from_str(&line).unwrap();
    line["name"] = "beside".into();
    line["sections"][0]["stringing"]["horizontal_tension"] = 100.0.into();
    let file = dir.join("beside.ohl.json");
    std::fs::write(&file, line.to_string()).unwrap();
    let file = file.display().to_string();
    (dir, file)
}

/// `ohl` with `args` and the example's libraries, weather cases and survey.
fn run(args: &[&str]) -> String {
    let shipped = |p: &str| root().join(p).display().to_string();
    let (cables, weather, survey) = (
        shipped("libraries/cables"),
        example("weather-cases.ohlwc").display().to_string(),
        example("synthetic-survey.csv").display().to_string(),
    );
    let given = [
        "--library",
        &cables,
        "--weather",
        &weather,
        "--terrain",
        &survey,
    ];
    let out = ohl(&[args, &given].concat());
    let said = text(&out);
    // (0 or 1: a check not all kept; 2: an error.)
    assert!(out.status.code().is_some_and(|c| c <= 1), "{said}");
    said
}

#[test]
fn the_reports_name_the_section_not_solved() {
    let (dir, line) = bad_line("reports");
    for kind in ["heights", "summary"] {
        let html = dir.join(format!("{kind}.html"));
        let page = html.display().to_string();
        let said = run(&["report", kind, &line, "--html", &page]);
        assert!(
            said.lines().any(|l| {
                l.starts_with("NOT CHECKED, NOT ON THE SAFE SIDE: section S1 not solved in")
                    && l.contains(WHY)
            }),
            "{kind}: {said}"
        );
        let page = std::fs::read_to_string(html).unwrap();
        assert!(
            page.contains("1 section(s) not solved in") && page.contains("S1: "),
            "{kind}"
        );
    }
}

#[test]
fn another_version_not_solved_is_said_on_the_sheet() {
    let (dir, line) = bad_line("version");
    let good = example("synthetic-line.ohl.json").display().to_string();
    let version = format!("{line}=other:{{name}}");
    let out = dir.join("sheets").display().to_string();
    let said = run(&[
        "drawing",
        &good,
        "--case",
        "everyday",
        "--route",
        "main",
        "--format",
        "svg",
        "--version",
        &version,
        "--out",
        &out,
    ]);
    let note = format!("NOT ALL DRAWN: beside, wires not solved in everyday: S1, {JUMPER}");
    assert!(
        said.lines().any(|l| l.contains(&note) && l.contains(WHY)),
        "{said}"
    );
    let drawn = std::fs::read_dir(&out).unwrap().any(|f| {
        std::fs::read_to_string(f.unwrap().path())
            .is_ok_and(|t| t.contains("NOT ALL DRAWN: beside"))
    });
    assert!(drawn, "not on the sheet");
}

#[test]
fn a_jumper_not_solved_is_named() {
    let (_dir, line) = bad_line("jumper");
    let said = run(&[
        "electrical",
        "magnetic",
        &line,
        "--case",
        "everyday",
        "--current",
        "*=500",
    ]);
    assert!(
        said.contains(&format!("jumper {JUMPER} not solved in everyday")),
        "{said}"
    );
    let rules = example("clearance-rules.ohlr").display().to_string();
    let said = run(&["report", "wires", &line, "--rules", &rules]);
    assert!(
        said.contains(&format!("jumper {JUMPER} not solved")),
        "{said}"
    );
}
