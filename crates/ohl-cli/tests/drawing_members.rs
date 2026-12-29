// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl drawing` on the typed example: the structures of type-02 (level
//! 3, 178 members) are drawn with their members on the layer
//! `OHL_MEMBERS` in the DXF and SVG; the others with their symbol.

use std::process::Command;

mod common;
use common::example;
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

#[test]
fn level_3_structures_are_drawn_with_their_members() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-drawing-members-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .arg("drawing")
        .arg(example("synthetic-line-typed.ohl.json"))
        .arg("--structures")
        .arg(example("Structures"))
        .arg("--route")
        .arg("main")
        .arg("--format")
        .arg("svg,dxf")
        .arg("--out")
        .arg(&dir)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{stderr}");
    let svg = std::fs::read_to_string(dir.join("main.svg")).unwrap();
    let dxf = std::fs::read_to_string(dir.join("main.dxf")).unwrap();
    // T2 and T4 (type-02) on the main route: 178 members each, in the
    // plan and the profile.
    let members = svg.matches(r#"class="OHL_MEMBERS""#).count();
    assert_eq!(members, 2 * 2 * 178, "{members}");
    let entities = dxf.matches("\n  8\nOHL_MEMBERS\n").count();
    assert!(entities >= members, "{entities}");
    // No elevations unless asked for.
    assert!(!svg.contains("OHL_ELEVATIONS"));
    std::fs::remove_dir_all(&dir).ok();
}

/// T6 (type-05) names the example's `.ohlp` pole (level 3): on the branch
/// it is drawn with its outline on OHL_MEMBERS (the silhouette in the
/// profile, the outlines at the ground line and the top in the plan);
/// `--elevations above` adds every structure's elevation on
/// OHL_ELEVATIONS.
#[test]
fn a_pole_is_drawn_with_its_outline_and_elevations_on_request() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-drawing-pole-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .arg("drawing")
        .arg(example("synthetic-line-typed.ohl.json"))
        .arg("--structures")
        .arg(example("Structures"))
        .arg("--route")
        .arg("branch")
        .arg("--format")
        .arg("svg,dxf")
        .arg("--elevations")
        .arg("above")
        .arg("--elevation-offset")
        .arg("8")
        .arg("--out")
        .arg(&dir)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{stderr}");
    let svg = std::fs::read_to_string(dir.join("branch.svg")).unwrap();
    let dxf = std::fs::read_to_string(dir.join("branch.dxf")).unwrap();
    // The pole: its silhouette titled T6 and two outlines in the plan.
    let pole = svg
        .lines()
        .filter(|l| l.contains(r#"class="OHL_MEMBERS""#))
        .count();
    assert!(pole >= 3, "{pole}");
    assert!(svg.contains("<title>T6</title>"));
    // Elevations: one per structure of the route, titled.
    assert!(
        svg.contains("<title>T6 elevation</title>"),
        "no T6 elevation"
    );
    assert!(dxf.contains("\n  8\nOHL_ELEVATIONS\n"));
    // A bad place is refused.
    let bad = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .arg("drawing")
        .arg(example("synthetic-line-typed.ohl.json"))
        .arg("--elevations")
        .arg("sideways")
        .arg("--out")
        .arg(&dir)
        .output()
        .unwrap();
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("off, above or below"));
    std::fs::remove_dir_all(&dir).ok();
}

/// `--isoclearance-interval` draws the ground's isoclearance lines over
/// the line width on OHL_ISOCLEARANCE (the example's survey as the
/// ground, the hot and the windy case).
#[test]
fn isoclearance_lines_on_the_drawing() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-drawing-iso-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .arg("drawing")
        .arg(example("synthetic-line.ohl.json"))
        .arg("--terrain")
        .arg(example("synthetic-survey.csv"))
        .arg("--weather")
        .arg(example("weather-cases.ohlwc"))
        .args(["--case", "max temperature", "--case", "high wind"])
        .args(["--route", "main", "--format", "svg,dxf"])
        .args(["--isoclearance-interval", "5", "--isoclearance-max", "25"])
        .arg("--out")
        .arg(&dir)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{stdout}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(stdout.contains("isoclearance:"), "{stdout}");
    let svg = std::fs::read_to_string(dir.join("main.svg")).unwrap();
    let dxf = std::fs::read_to_string(dir.join("main.dxf")).unwrap();
    assert!(svg.contains(r#"class="OHL_ISOCLEARANCE""#));
    assert!(dxf.contains("\n  8\nOHL_ISOCLEARANCE\n"));
    std::fs::remove_dir_all(&dir).ok();
}

/// The isoclearance lines on a drawing are made without a section that does
/// not solve: said under them, not only for its wires (2026-12-29).
#[test]
fn isoclearance_lines_say_what_they_leave_out() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-drawing-iso-left-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let text = std::fs::read_to_string(example("synthetic-line.ohl.json")).unwrap();
    let mut line: serde_json::Value = serde_json::from_str(&text).unwrap();
    // So slack that it does not solve.
    line["sections"][0]["stringing"]["horizontal_tension"] = 100.0.into();
    let file = dir.join("slack.ohl.json");
    std::fs::write(&file, line.to_string()).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .arg("drawing")
        .arg(&file)
        .arg("--library")
        .arg(root.join("libraries/cables"))
        .arg("--terrain")
        .arg(example("synthetic-survey.csv"))
        .arg("--weather")
        .arg(example("weather-cases.ohlwc"))
        .args(["--case", "max temperature", "--route", "main"])
        .args(["--format", "svg", "--isoclearance-interval", "5"])
        .args(["--isoclearance-max", "25", "--out"])
        .arg(dir.join("sheets"))
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    let below = (said.lines().skip_while(|l| !l.starts_with("isoclearance:"))).skip(1);
    assert!(
        below
            .take_while(|l| l.starts_with("  "))
            .any(|l| l.contains("NOT CHECKED, NOT ON THE SAFE SIDE") && l.contains("S1")),
        "{said}{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
