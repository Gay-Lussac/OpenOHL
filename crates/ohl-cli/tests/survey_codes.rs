// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Survey points with feature codes (O28, decided 2026-12-08: the same
//! classes and roles as the LiDAR points, one rule set for both): a
//! crossing wire surveyed under span T1–T2 of the example line, coded
//! `XW`. Without a class for its code it is ground — a bump the ground
//! rule meets; with the class scheme's survey code it leaves the terrain
//! surface and the point rule of its class checks it at its own height.

use std::process::Command;

mod common;
use common::root;
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

/// The lowest clearance of `rule` over span T1–T2 in the CSV `table`.
fn lowest(table: &str, rule: &str) -> f64 {
    table
        .lines()
        .map(|l| l.split(',').collect::<Vec<_>>())
        .filter(|f| f.get(1) == Some(&rule) && f[5] == "T1" && f[6] == "T2")
        .map(|f| f[11].parse::<f64>().unwrap())
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn a_coded_crossing_wire_is_a_target_not_a_bump() {
    let ex = root().join("examples/synthetic-line");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-survey-codes-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    // The example's survey with a crossing wire 8 m above the ground,
    // under span T1–T2 (between grid points).
    let mut survey = std::fs::read_to_string(ex.join("synthetic-survey.csv")).unwrap();
    survey.push_str("150.00,0.00,512.500,XW,\n");
    let survey_file = dir.join("survey.csv");
    std::fs::write(&survey_file, survey).unwrap();
    let scheme = dir.join("classes.ohlc");
    let base = "format = \"ohl-lidar-classes\"\nid = \"t\"\nname = \"T\"\n\
                [[class]]\ncode = 2\nname = \"Ground\"\nroles = [\"ground\"]\n\
                [[class]]\ncode = 64\nname = \"Crossed line\"\nroles = [\"other_line_conductor\"]\n";
    let rules = dir.join("rules.ohlr");
    std::fs::write(
        &rules,
        "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"test\"\n\n\
         [[rule]]\nname = \"ground\"\ntarget = \"ground\"\nvertical = \"100 m\"\n\n\
         [[rule]]\nname = \"crossed\"\ntarget = \"points\"\nroles = [\"other_line_conductor\"]\n\
         vertical = \"100 m\"\nvertical_band = \"5 m\"\n",
    )
    .unwrap();
    let run = |codes: bool| -> (String, String) {
        let text = if codes {
            format!("{base}[[survey_code]]\ncode = \"XW\"\nclass = 64\n")
        } else {
            base.to_owned()
        };
        std::fs::write(&scheme, text).unwrap();
        let csv = dir.join(format!("c-{codes}.csv"));
        let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
            .arg("line")
            .arg(ex.join("synthetic-line.ohl.json"))
            .arg("--weather")
            .arg(ex.join("weather-cases.ohlwc"))
            .args(["--case", "max temperature", "--rules"])
            .arg(&rules)
            .arg("--terrain")
            .arg(&survey_file)
            .arg("--lidar-classes")
            .arg(&scheme)
            .arg("--clearance-csv")
            .arg(&csv)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(
            out.status.code().is_some_and(|c| c <= 1),
            "{stdout}{}",
            String::from_utf8_lossy(&out.stderr)
        );
        (stdout, std::fs::read_to_string(&csv).unwrap())
    };
    // No class for XW: ground, as before, and said.
    let (text, plain) = run(false);
    assert!(
        text.contains("survey codes with no class in the class scheme, kept as ground"),
        "{text}"
    );
    assert!(text.contains("XW (1)"), "{text}");
    let bump = lowest(&plain, "ground");
    assert!(lowest(&plain, "crossed").is_infinite(), "{plain}");
    // Mapped: the ground no longer bumps there (the ground rule's lowest
    // over the span rises by most of the 8 m), the point rule finds the
    // wire at the clearance the bump had.
    let (text, coded) = run(true);
    assert!(text.contains("1 object point(s) are targets"), "{text}");
    assert!(
        text.contains("survey: 1 coded point(s) of the point rules' classes"),
        "{text}"
    );
    let ground = lowest(&coded, "ground");
    let crossed = lowest(&coded, "crossed");
    assert!(ground > bump + 5.0, "ground {ground} vs bump {bump}");
    // (The bump met by the ground rule straight below each wire is a
    // cone of the TIN; the point rule measures to the point itself within
    // its band: close, not the same.)
    assert!(
        (crossed - bump).abs() < 1.5 && crossed < ground - 4.0,
        "crossed {crossed} vs bump {bump}, ground {ground}"
    );
    std::fs::remove_dir_all(&dir).ok();
}
