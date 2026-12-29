// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl structures fe`, `ohl structures pole` and `ohl stringing` end with
//! the status of what they found (2026-12-29), as the other checks do: 0
//! everything checked and kept, 1 something not kept, 2 an error, 3 not
//! everything checked. Before, a member at 500 % ended with 0.

use std::path::{Path, PathBuf};

mod common;
use common::{example, ohl, root, text};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

fn folder(name: &str) -> PathBuf {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-status-{name}-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The status of `ohl args` and everything it says.
fn run(args: &[&str]) -> (i32, String) {
    let out = ohl(args);
    (out.status.code().unwrap(), text(&out))
}

/// A bar of 1.5 m pressed with `force`, its steel with the yield strength
/// `strength` (a line of the file, or nothing).
fn bar(force: &str, strength: &str) -> String {
    format!(
        r#"[analysis]
nonlinear = false
capacity = "simple"
[[material]]
id = "steel"
elasticity = "210 GPa"
{strength}
[[section]]
id = "s"
material = "steel"
area = "10 cm2"
iy = "50 cm4"
iz = "50 cm4"
i_min = "20 cm4"
[[node]]
id = "a"
point = ["0 m", "0 m", "0 m"]
support = "pinned"
[[node]]
id = "b"
point = ["1.5 m", "0 m", "0 m"]
support = ["y", "z"]
[[member]]
id = "m"
nodes = ["a", "b"]
section = "s"
[[load]]
node = "b"
force = ["{force}", "0 kN", "0 kN"]
"#
    )
}

#[test]
fn a_structure_model_ends_with_a_status() {
    let dir = folder("fe");
    let file = dir.join("bar.ohlfe");
    let given = file.display().to_string();
    let steel = "yield = \"355 MPa\"";
    // (Euler's load of the bar: 184 kN.)
    for (force, steel, status, words) in [
        ("-20 kN", steel, 0, "no member over 100 %"),
        (
            "-900 kN",
            steel,
            1,
            "NOT KEPT: 1 time(s) a member over 100 %",
        ),
        ("20 kN", "", 3, "NOT ALL CHECKED: see the note"),
    ] {
        std::fs::write(&file, bar(force, steel)).unwrap();
        let (code, said) = run(&["structures", "fe", &given]);
        assert_eq!(code, status, "{force} {steel}: {said}");
        assert!(said.contains(words), "{force} {steel}: {said}");
    }
    let (code, said) = run(&[
        "structures",
        "fe",
        &dir.join("none.ohlfe").display().to_string(),
    ]);
    assert_eq!(code, 2, "{said}");
}

#[test]
fn a_pole_ends_with_a_status() {
    let dir = folder("pole");
    let loads = dir.join("loads.csv");
    let file = |p: &str| example("Structures").join(p).display().to_string();
    let (kind, pole) = (file("type-05.ohls"), file("steel-pole-30m.ohlp"));
    for (transverse, status, words) in [
        (1_000.0, 0, "no load case over 100 %"),
        (60_000.0, 1, "NOT KEPT: 1 load case(s) over 100 %"),
    ] {
        let csv = format!(
            "case,structure,point,label,sets,x,y,z,transverse,longitudinal,vertical,\
             factored_transverse,factored_longitudinal,factored_vertical\n\
             wind,T6,A1,,1,0,0,0,0,0,0,{transverse},0,1000\n"
        );
        std::fs::write(&loads, csv).unwrap();
        let given = loads.display().to_string();
        let (code, said) = run(&[
            "structures",
            "pole",
            &pole,
            "--type",
            &kind,
            "--loads",
            &given,
            "--structure",
            "T6",
        ]);
        assert_eq!(code, status, "{transverse}: {said}");
        assert!(said.contains(words), "{transverse}: {said}");
    }
}

/// A section so slack that it does not solve is not in the chart; the others
/// are, and are what is counted as made.
#[test]
fn a_stringing_chart_ends_with_a_status() {
    let dir = folder("stringing");
    let cables = root().join("libraries/cables").display().to_string();
    let chart = |line: &Path| {
        let line = line.display().to_string();
        let args = [
            "stringing",
            &line,
            "--library",
            &cables,
            "--temperatures",
            "15",
            "--quiet",
        ];
        run(&args)
    };
    let good = example("synthetic-line.ohl.json");
    let (code, said) = chart(&good);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("3 sections made in"), "{said}");
    let mut line: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&good).unwrap()).unwrap();
    line["sections"][0]["stringing"]["horizontal_tension"] = 100.0.into();
    let bad = dir.join("slack.ohl.json");
    std::fs::write(&bad, line.to_string()).unwrap();
    let (code, said) = chart(&bad);
    assert_eq!(code, 3, "{said}");
    assert!(
        said.contains("2 sections made in") && said.contains("  NOT MADE: section S1"),
        "{said}"
    );
}
