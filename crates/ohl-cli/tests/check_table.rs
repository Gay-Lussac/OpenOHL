// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the commands do with a rule file's `[check]` (2026-12-28; before,
//! most dropped it without a word): `ohl line`, `ohl thermal` and the wire
//! clearance report take its method for their clearance rules; a check that takes neither its method nor its scope says
//! so, the method as something not checked (status 3).

use std::process::{Command, Output};

mod common;
use common::root;
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

/// `command` on the example line with the rules `text`, its other arguments
/// `more`.
fn run(command: &str, text: &str, more: &[&str]) -> Output {
    let ex = root().join("examples/synthetic-line");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-check-table-{}-{command}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let rules = dir.join("rules.ohlr");
    std::fs::write(
        &rules,
        format!("format = \"ohl-clearance-rules\"\nversion = 1\n{text}"),
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .arg(command)
        .arg(ex.join("synthetic-line.ohl.json"))
        .arg("--weather")
        .arg(ex.join("weather-cases.ohlwc"))
        .args(["--case", "max temperature", "--rules"])
        .arg(&rules)
        .args(more)
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    out
}

#[test]
fn ohl_line_takes_the_method_for_its_clearance_rules() {
    let survey = root().join("examples/synthetic-line/synthetic-survey.csv");
    let survey = survey.to_str().unwrap();
    let rule = "[[rule]]\nname = \"g\"\ntarget = \"ground\"\nvertical = \"100 m\"\n";
    let of = |check: &str| {
        let out = run("line", &format!("{check}{rule}"), &["--terrain", survey]);
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        assert_eq!(out.status.code(), Some(1), "{text}");
        text
    };
    let findings = |t: &str| -> Vec<String> {
        let of_rule = t.lines().skip_while(|l| !l.contains("rule \"g\""));
        of_rule.map(str::to_owned).collect()
    };
    let (own, rs) = (of(""), of("[check]\nmethod = \"rs\"\n"));
    assert_ne!(findings(&own), findings(&rs), "the method dropped");
    assert!(rs.contains("every section solved by ruling span"), "{rs}");
    // What limits the check: more is checked than asked, said.
    let more = of("[check]\nsections = [\"S1\"]\n");
    assert!(
        more.contains("[check] sections (S1): not taken by this check"),
        "{more}"
    );
}

#[test]
fn a_check_that_does_not_take_the_method_says_so() {
    let tension = "[[tension_rule]]\nname = \"t\"\nfactor = 1.0\n";
    let of = |check: &str| {
        let out = run("tensions", &format!("{check}{tension}"), &[]);
        let text = String::from_utf8_lossy(&out.stdout).into_owned()
            + &String::from_utf8_lossy(&out.stderr);
        (out.status.code(), text)
    };
    assert_eq!(of("").0, Some(0), "{}", of("").1);
    let (status, text) = of("[check]\nmethod = \"rs\"\nsections = [\"S1\"]\n");
    assert_eq!(status, Some(3), "{text}");
    assert!(
        text.contains("NOT CHECKED") && text.contains("by ruling span"),
        "{text}"
    );
    assert!(text.contains("sections (S1): not taken"), "{text}");
    // The method each section has already: nothing left out.
    assert_eq!(of("[check]\nmethod = \"fe\"\n").0, Some(0));
}

/// `args` in the example line's folder.
fn ohl(args: &[&str]) -> (Option<i32>, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .current_dir(root().join("examples/synthetic-line"))
        .args(args)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    (
        out.status.code(),
        text + &String::from_utf8_lossy(&out.stderr),
    )
}

/// An empty folder for `what`.
fn folder(what: &str) -> std::path::PathBuf {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-check-table-{}-{what}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Both thermal commands solve by the file's method; the limits are those of
/// the table the window's test reads too.
#[test]
fn ohl_thermal_takes_the_method() {
    let dir = folder("thermal");
    let data = root().join("crates/ohl-cli/tests/data");
    let with = data.join("thermal-check.ohlr");
    let text = std::fs::read_to_string(&with).unwrap();
    let without = dir.join("own.ohlr");
    std::fs::write(&without, text.replace("method = \"rs\"\n", "")).unwrap();
    let csv = dir.join("t.csv");
    let run = |command: &str, rules: &std::path::Path, more: &[&str]| {
        let mut args = vec!["thermal", command, "synthetic-line.ohl.json"];
        args.extend(["--terrain", "synthetic-survey.csv"]);
        args.extend([
            "--weather",
            "weather-cases.ohlwc",
            "--case",
            "max temperature",
        ]);
        args.extend([
            "--rules",
            rules.to_str().unwrap(),
            "--csv",
            csv.to_str().unwrap(),
        ]);
        args.extend(more);
        let (status, said) = ohl(&args);
        assert!(matches!(status, Some(0 | 1)), "{status:?} {said}");
        (std::fs::read_to_string(&csv).unwrap(), said)
    };
    let (own, own_said) = run("clearance-limit", &without, &[]);
    let (rs, said) = run("clearance-limit", &with, &[]);
    assert_ne!(own, rs, "the method dropped");
    assert_eq!(
        rs,
        std::fs::read_to_string(data.join("thermal-check.csv")).unwrap()
    );
    let solved = "every section solved by ruling span";
    assert!(
        said.contains(solved) && !own_said.contains(solved),
        "{said}"
    );
    assert!(said.contains("[check] sections (S1): not taken"), "{said}");
    assert!(said.contains("point loads (L1"), "{said}");
    let at = ["--current", "900", "--ambient", "thermal-ambient.ohlta"];
    let (own, _) = run("clearance-check", &without, &at);
    let (rs, said) = run("clearance-check", &with, &at);
    assert_ne!(own, rs, "the method dropped");
    assert!(said.contains(solved), "{said}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The wire clearance report's clearances are `ohl line`'s, by each
/// section's own calculation and by the file's method.
#[test]
fn the_wire_clearance_report_takes_the_method() {
    let dir = folder("report");
    let rules = dir.join("r.ohlr");
    let (report, line) = (dir.join("r.csv"), dir.join("l.csv"));
    // The clearances of a table (its column `named`), in order.
    let clearances = |path: &std::path::Path, named: &str| -> Vec<f64> {
        let text = std::fs::read_to_string(path).unwrap();
        let mut rows = text.lines().map(|l| l.split(',').collect::<Vec<_>>());
        let head = rows.next().unwrap();
        let k = (head.iter().position(|c| *c == named)).unwrap_or_else(|| panic!("{head:?}"));
        let mut all: Vec<f64> = rows.map(|r| r[k].parse().unwrap()).collect();
        all.sort_by(f64::total_cmp);
        all
    };
    let mut found = Vec::new();
    for check in ["", "[check]\nmethod = \"rs\"\n"] {
        std::fs::write(
            &rules,
            format!(
                "format = \"ohl-clearance-rules\"\nversion = 1\n{check}[[rule]]\nname = \"g\"\n\
                 target = \"ground\"\nvertical = \"100 m\"\n"
            ),
        )
        .unwrap();
        let common = [
            "synthetic-line.ohl.json",
            "--terrain",
            "synthetic-survey.csv",
            "--weather",
            "weather-cases.ohlwc",
            "--case",
            "max temperature",
            "--rules",
            rules.to_str().unwrap(),
        ];
        let mut args = vec!["report", "wires"];
        args.extend(common);
        args.extend(["--csv", report.to_str().unwrap()]);
        let (_, said) = ohl(&args);
        assert_eq!(
            said.contains("every section solved by ruling span"),
            !check.is_empty(),
            "{said}"
        );
        // What the ruling span leaves out.
        assert_eq!(
            said.contains("point loads (L1"),
            !check.is_empty(),
            "{said}"
        );
        let mut args = vec!["line"];
        args.extend(common);
        args.extend(["--clearance-csv", line.to_str().unwrap()]);
        let (_, said) = ohl(&args);
        let r = clearances(&report, "Found (m)");
        let l = clearances(&line, "clearance_m");
        assert!(!r.is_empty(), "{said}");
        // (The report's to the centimetre.)
        assert_eq!(r.len(), l.len());
        assert!(
            r.iter().zip(&l).all(|(r, l)| (r - l).abs() < 0.0051),
            "{r:?} {l:?}"
        );
        found.push(r);
    }
    assert_ne!(found[0], found[1], "the method dropped");
    let _ = std::fs::remove_dir_all(&dir);
}
