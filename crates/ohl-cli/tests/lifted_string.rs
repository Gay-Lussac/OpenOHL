// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A suspension string the wire lifts (decision 2026-12-17) as the command
//! line says it: in the solve, in a clearance run and in the structure
//! loads, on an invented section.

mod common;
use common::{ohl, root};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

/// `ohl line` on the invented section, with these arguments.
fn line(args: &[&str]) -> String {
    let data = root().join("crates/ohl-line/tests/data");
    let file = data.join("lifted-string-steep.ohl.json");
    let wires = data.join("lifted-string.ohlw");
    let insulators = root().join("libraries/insulators");
    let mut all = vec![
        "line",
        file.to_str().unwrap(),
        "--library",
        wires.to_str().unwrap(),
        "--insulators",
        insulators.to_str().unwrap(),
    ];
    all.extend(args);
    let out = ohl(&all);
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn the_solve_names_the_string_and_the_force() {
    // At 15 °C the passes did not settle before.
    for t in ["--temperature=15", "--temperature=-10"] {
        let said = line(&[t]);
        let flag = said
            .lines()
            .find(|l| l.contains("M2 string S1: the wire lifts this suspension string, "))
            .unwrap_or_else(|| panic!("{said}"));
        assert!(flag.contains(" kN to keep it hanging)") && flag.contains("NOT ON THE SAFE SIDE"));
    }
}

#[test]
fn a_run_of_several_cases_says_it_once() {
    let dir = temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-lifted-string-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let write = |name: &str, text: &str| {
        let p = dir.join(name);
        std::fs::write(&p, text).unwrap();
        p.to_str().unwrap().to_owned()
    };
    let weather = write(
        "w.ohlwc",
        "format = \"ohl-weather-cases\"\nversion = 1\nname = \"test\"\n\n\
         [[case]]\nname = \"cold\"\ntemperature = \"-10 °C\"\n\n\
         [[case]]\nname = \"mild\"\ntemperature = \"15 °C\"\n\n\
         [[case]]\nname = \"warm\"\ntemperature = \"40 °C\"\n",
    );
    let rules = write(
        "r.ohlr",
        "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"test\"\n\n\
         [[rule]]\nname = \"own\"\ntarget = \"same_line\"\nradial = \"3 m\"\nwires = \"both\"\n",
    );
    let loads = write(
        "l.ohllc",
        "format = \"ohl-load-cases\"\nversion = 1\nname = \"test\"\n\n\
         [[case]]\nname = \"A\"\nweather = \"cold\"\n\n\
         [[case]]\nname = \"B\"\nweather = \"mild\"\n",
    );
    let csv = write("l.csv", "");
    let said = line(&[
        "--weather",
        &weather,
        "--rules",
        &rules,
        "--load-cases",
        &loads,
        "--loads-csv",
        &csv,
    ]);
    // The run's note: the string once, its worst case and the others'
    // number; once for the clearances, once for the loads.
    let notes: Vec<&str> = said
        .lines()
        .filter(|l| l.contains("the wire lifts 1 suspension string(s): M2 S1 "))
        .collect();
    assert_eq!(notes.len(), 2, "{said}");
    assert!(
        notes
            .iter()
            .any(|n| n.contains("in \"cold\" and 2 more case(s)")),
        "{said}"
    );
    assert!(
        notes
            .iter()
            .any(|n| n.contains("in \"A\" and 1 more case(s)")),
        "{said}"
    );
    assert_eq!(
        said.matches("see the note of case \"A\"").count(),
        1,
        "{said}"
    );
}
