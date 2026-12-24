// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A clearance rule's own calculation (decided 2026-11-01: e.g. the ground
//! at max sag): `ohl line --rules` on the example line, the same ground
//! rule by each section's own calculation and by the ruling span, each
//! checked on the wires solved by its calculation.

use std::process::Command;

mod common;
use common::root;
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

#[test]
fn a_ground_rule_takes_its_own_calculation() {
    let ex = root().join("examples/synthetic-line");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-clearance-calc-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let rules = dir.join("rules.ohlr");
    std::fs::write(
        &rules,
        "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"test\"\n\n\
         [[rule]]\nname = \"own\"\ntarget = \"ground\"\nvertical = \"100 m\"\n\n\
         [[rule]]\nname = \"rs\"\ntarget = \"ground\"\nvertical = \"100 m\"\ncalculation = \"initial-rs\"\n",
    )
    .unwrap();
    let csv = dir.join("c.csv");
    let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .arg("line")
        .arg(ex.join("synthetic-line.ohl.json"))
        .arg("--weather")
        .arg(ex.join("weather-cases.ohlwc"))
        .args(["--case", "max temperature", "--rules"])
        .arg(&rules)
        .arg("--terrain")
        .arg(ex.join("synthetic-survey.csv"))
        .arg("--clearance-csv")
        .arg(&csv)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    // (100 m: every span below it, a row for each rule: status 1, as every
    // command that checks, since 2026-12-24.)
    assert_eq!(
        out.status.code(),
        Some(1),
        "{text}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    // Each rule checked once, the second on the ruling span's wires.
    assert_eq!(text.matches("rule \"own\" (").count(), 1, "{text}");
    assert_eq!(
        text.matches("rule \"rs\", wires by Initial RS (").count(),
        1,
        "{text}"
    );
    let table = std::fs::read_to_string(&csv).unwrap();
    // Each span's structures beside it (2026-12-02).
    assert!(
        table.starts_with(
            "case,rule,measure,section,span,from_structure,to_structure,other_section,\
             other_span,other_from_structure,other_to_structure,clearance_m,"
        ),
        "{table}"
    );
    let rows = |rule: &str| {
        table
            .lines()
            .filter(|l| l.split(',').nth(1) == Some(rule))
            .count()
    };
    assert!(rows("own") > 0 && rows("own") == rows("rs"), "{table}");
    // The ruling span's wires hang otherwise: another lowest clearance.
    let lowest = |rule: &str| -> f64 {
        table
            .lines()
            .filter(|l| l.split(',').nth(1) == Some(rule))
            .map(|l| l.split(',').nth(11).unwrap().parse::<f64>().unwrap())
            .fold(f64::INFINITY, f64::min)
    };
    assert!((lowest("own") - lowest("rs")).abs() > 0.01, "{table}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `--clearance-route` and `--clearance-alignment` (2026-12-15): an id
/// the line does not have is refused in the words of a rule file's
/// refusal (its wires would not be checked), with the line's ids.
#[test]
fn an_unknown_clearance_route_or_alignment_is_refused() {
    let ex = root().join("examples/synthetic-line");
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_ohl"))
            .arg("line")
            .arg(ex.join("synthetic-line.ohl.json"))
            .arg("--weather")
            .arg(ex.join("weather-cases.ohlwc"))
            .args(["--case", "max temperature"])
            .args(args)
            .output()
            .unwrap()
    };
    let route = run(&["--clearance-route", "main", "--clearance-route", "north"]);
    let said = String::from_utf8_lossy(&route.stderr);
    assert!(!route.status.success(), "{said}");
    assert!(
        said.contains(
            "--clearance-route: no route with the id \"north\" on the line (their wires would \
             not be checked); the line's routes: \"main\", \"branch\""
        ),
        "{said}"
    );
    let alignment = run(&["--clearance-alignment", "Main route"]);
    let said = String::from_utf8_lossy(&alignment.stderr);
    assert!(!alignment.status.success(), "{said}");
    assert!(
        said.contains("--clearance-alignment: no alignment with the id \"Main route\""),
        "{said}"
    );
    let known = run(&[
        "--clearance-route",
        "main",
        "--clearance-alignment",
        "branch",
    ]);
    assert!(
        known.status.success(),
        "{}",
        String::from_utf8_lossy(&known.stderr)
    );
}
