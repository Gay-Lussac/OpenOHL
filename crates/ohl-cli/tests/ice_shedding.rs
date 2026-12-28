// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl ice-shedding` on the example line with the example's ice shedding
//! rules (invented factors and distances): a row per pair, case and rule,
//! the smallest margin first, the CSV written, exit status 0 when every
//! clearance is kept; a distance no pair keeps gives status 1; a rule file
//! without ice shedding rules is refused.

use std::path::Path;
use std::process::Command;

mod common;
use common::root;
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

fn run(rules: &Path, csv: Option<&Path>) -> std::process::Output {
    let ex = root().join("examples/synthetic-line");
    let mut c = Command::new(env!("CARGO_BIN_EXE_ohl"));
    c.arg("ice-shedding")
        .arg(ex.join("synthetic-line.ohl.json"))
        .arg("--weather")
        .arg(ex.join("weather-cases.ohlwc"))
        .arg("--rules")
        .arg(rules);
    if let Some(p) = csv {
        c.arg("--csv").arg(p);
    }
    c.output().unwrap()
}

#[test]
fn ohl_ice_shedding_writes_every_pair_and_says_which_fail() {
    let ex = root().join("examples/synthetic-line");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-ice-shedding-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let csv = dir.join("i.csv");
    let out = run(&ex.join("ice-shedding-rules.ohlr"), Some(&csv));
    let text = String::from_utf8_lossy(&out.stdout);
    // S1 and S2 hang side by side 11 m apart: their clearances kept;
    // the branch S3 leaves T3 1.2 m from S2's wire, so its first span
    // against S2's next to T3 (a neighbouring span, since 2026-12-06) is
    // below 2 m already as iced and the jump brings it closer: status 1.
    assert_eq!(out.status.code(), Some(1), "{text}");
    let table = std::fs::read_to_string(&csv).unwrap();
    let rows: Vec<Vec<&str>> = table
        .lines()
        .skip(1)
        .map(|r| r.split(',').collect())
        .collect();
    // Four spans of S1 and S2, each against the other, by two rules (16),
    // and the neighbouring spans' wires the jump brings closer (14).
    assert_eq!(rows.len(), 30, "{table}");
    let fails: Vec<&Vec<&str>> = rows.iter().filter(|r| r[18] == "fail").collect();
    assert_eq!(fails.len(), 4, "{table}");
    assert!(
        fails.iter().all(|r| r[3] == "S3" && r[7] == "S2"),
        "{table}"
    );
    // The smallest margin first.
    let margin = |r: &Vec<&str>| r[17].parse::<f64>().unwrap();
    assert!(rows.windows(2).all(|w| margin(&w[0]) <= margin(&w[1])));
    // A span shedding alone rises more than every span shedding (the
    // tension held: the largest rise at rest), the jump 2 × the rise (the
    // default rebound factor: the example gives none).
    let rise = |rule: &str, section: &str, span: &str| -> f64 {
        rows.iter()
            .find(|r| r[0].starts_with(rule) && r[3] == section && r[4] == span)
            .unwrap()[12]
            .parse()
            .unwrap()
    };
    assert!(rise("One span", "S1", "1") > rise("Every span", "S1", "1"));
    for r in &rows {
        let (rise, jump): (f64, f64) = (r[12].parse().unwrap(), r[13].parse().unwrap());
        assert!((jump - 2.0 * rise).abs() < 2e-3, "{r:?}");
        assert_eq!(r[2], "glaze ice without ice");
    }
    // A distance no pair keeps: status 1.
    let tight = dir.join("tight.ohlr");
    std::fs::write(
        &tight,
        "format = \"ohl-clearance-rules\"\nversion = 1\n[[ice_shedding_rule]]\nname = \"t\"\n\
         cases = [\"glaze ice\"]\nfactor = 1.0\ndistance = \"50 m\"\n",
    )
    .unwrap();
    let out = run(&tight, None);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(text.contains("FAIL"), "{text}");
    // A distance table that stops below the line's 220 kV: not checked,
    // status 3 (before 2026-12-24 every pair passed at the 20 kV row's).
    let low = dir.join("low.ohlr");
    std::fs::write(
        &low,
        "format = \"ohl-clearance-rules\"\nversion = 1\n[[ice_shedding_rule]]\nname = \"t\"\n\
         cases = [\"glaze ice\"]\nfactor = 1.0\ndistance = { by_voltage = [[20, \"0.3 m\"]] }\n",
    )
    .unwrap();
    let out = run(&low, None);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(3), "{text}");
    assert!(
        text.contains("NOT CHECKED") && text.contains("up to 220 kV"),
        "{text}"
    );
    // A bare case that is not there, and nothing to measure: not checked,
    // status 3 (0 before 2026-12-28).
    for (more, said) in [
        ("bare = \"no such case\"", "is not a weather case"),
        (
            "targets = { circuits = [\"no such circuit\"] }",
            "nothing to measure",
        ),
    ] {
        std::fs::write(
            &low,
            format!(
                "format = \"ohl-clearance-rules\"\nversion = 1\n[[ice_shedding_rule]]\n\
                 name = \"t\"\ncases = [\"glaze ice\"]\ndistance = \"0.3 m\"\n{more}\n"
            ),
        )
        .unwrap();
        let out = run(&low, None);
        let text = String::from_utf8_lossy(&out.stdout);
        assert_eq!(out.status.code(), Some(3), "{text}");
        assert!(
            text.contains("NOT CHECKED") && text.contains(said),
            "{text}"
        );
    }
    // A rule file without ice shedding rules: refused (status 2).
    let out = run(&ex.join("clearance-rules.ohlr"), None);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("no [[ice_shedding_rule]]"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// `method = "dynamic"`: the time it takes told before, the spans that shed
/// and the moment with each row, the heights and pulls below; the columns of
/// the CSV as before, and two more. A section it does not take: NOT ALL
/// CHECKED, status 3, though no row fails.
#[test]
fn ohl_ice_shedding_over_time() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-ice-over-time-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let (file, csv) = (dir.join("d.ohlr"), dir.join("d.csv"));
    let rules = |more: &str| {
        std::fs::write(
            &file,
            format!(
                "format = \"ohl-clearance-rules\"\nversion = 1\n[[ice_shedding_rule]]\n\
                 name = \"d\"\ncases = [\"glaze ice\"]\nmethod = \"dynamic\"\n\
                 distance = \"0.01 m\"\ntargets = {{ circuits = [\"Branch\"] }}\n{more}"
            ),
        )
        .unwrap();
        run(&file, Some(&csv))
    };
    let out = rules("");
    let text = String::from_utf8_lossy(&out.stdout);
    let told = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{text}\n{told}");
    assert!(
        told.contains("3 jumps over time (each span alone, and every span) in 1 section: about"),
        "{told}"
    );
    assert!(
        text.contains("S3 followed over time") && text.contains("m higher"),
        "{text}"
    );
    assert!(text.contains("on the structure"), "{text}");
    let table = std::fs::read_to_string(&csv).unwrap();
    assert!(table.lines().next().unwrap().ends_with(",shed,time_s"));
    let rows: Vec<Vec<&str>> = table
        .lines()
        .skip(1)
        .map(|r| r.split(',').collect())
        .collect();
    assert!(!rows.is_empty());
    for r in &rows {
        assert_eq!((r.len(), r[3], r[11]), (28, "S3", ""), "{table}");
        assert!(r[26].contains("span"), "{table}");
    }
    let out = rules("calculation = \"initial_rs\"\n");
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(3), "{text}");
    assert!(
        text.contains("section S3") && text.contains("ruling span"),
        "{text}"
    );
    assert!(text.contains("NOT ALL CHECKED"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}
