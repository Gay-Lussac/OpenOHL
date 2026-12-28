// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the commands do with a rule file's `[check]` (2026-12-28; before,
//! most dropped it without a word): `ohl line` takes its method for its
//! clearance rules; a check that takes neither its method nor its scope says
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
