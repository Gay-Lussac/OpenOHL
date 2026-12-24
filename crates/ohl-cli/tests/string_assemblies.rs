// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The insulator assembly a string names, on a line without structure
//! types (2026-12-24): every command reads it, so that the string has its
//! weight, wind area and stiffness (several read the insulator library only
//! for a line with a typed structure). One the library does not have: what
//! the string holds is refused, by name.

use std::path::{Path, PathBuf};
use std::process::Command;

mod common;
use common::root;
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

/// The example line (no structure types) with the values `set` puts on
/// T2's string S1, whose own weight is left out; the folder of the file.
fn line(tag: &str, set: &[(&str, serde_json::Value)]) -> PathBuf {
    let dir = temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-assembly-{}-{tag}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let file = root().join("examples/synthetic-line/synthetic-line.ohl.json");
    let mut line: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let string = &mut line["structures"][1]["strings"][0];
    assert_eq!(string["label"], "S1");
    string.as_object_mut().unwrap().remove("weight");
    for (key, value) in set {
        string[*key] = value.clone();
    }
    std::fs::write(dir.join("l.ohl.json"), line.to_string()).unwrap();
    dir
}

/// S1 naming the shipped assembly, and with that assembly's values written
/// at the string itself.
fn named_and_written(tag: &str) -> [PathBuf; 2] {
    [
        line(
            &format!("{tag}-named"),
            &[("insulator", "example-220-i".into())],
        ),
        line(
            &format!("{tag}-written"),
            &[
                ("weight", 450.0.into()),
                ("wind_area", 0.25.into()),
                ("stiffness", 5e7.into()),
            ],
        ),
    ]
}

/// `ohl` with `args` in `dir`: its exit status and what it says.
fn run(dir: &Path, args: &[&str]) -> (Option<i32>, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .current_dir(dir)
        .args(args)
        .args(["--jumper-cuts-file", "off"])
        .output()
        .unwrap();
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr),
    )
}

/// The table `args` write to `out.csv` in `dir`.
fn table(dir: &Path, args: &[&str]) -> String {
    let (code, text) = run(dir, args);
    assert!(code.is_some_and(|c| c != 2), "{args:?}: {text}");
    assert!(!text.contains("not in the library"), "{args:?}: {text}");
    std::fs::read_to_string(dir.join("out.csv")).unwrap_or_else(|e| panic!("{args:?}: {e}: {text}"))
}

/// Every command that solves a line gives the string that names an
/// assembly exactly what the same values written at the string give, and
/// not what a string of no weight and wind gives.
#[test]
fn an_assembly_is_read_without_structure_types() {
    let ex = root().join("examples/synthetic-line");
    let path = |name: &str| ex.join(name).to_str().unwrap().to_owned();
    let weather = path("weather-cases.ohlwc");
    let [named, written] = named_and_written("read");
    let bare = line("read-bare", &[("stiffness", 5e7.into())]);
    let rules = |what: &str| {
        let text = format!(
            "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"invented\"\n\n{what}\n"
        );
        for dir in [&named, &written, &bare] {
            std::fs::write(dir.join("r.ohlr"), &text).unwrap();
        }
    };
    let common = ["l.ohl.json", "--weather", &weather];
    let compare = |start: &[&str], end: &[&str], differs: bool| {
        let args: Vec<&str> = [start, &common, end].concat();
        let read = table(&named, &args);
        assert_eq!(read, table(&written, &args), "{args:?}");
        if differs {
            assert_ne!(read, table(&bare, &args), "{args:?}");
        }
    };
    compare(
        &["line"],
        &[
            "--load-cases",
            &path("load-cases.ohllc"),
            "--loads-csv",
            "out.csv",
        ],
        true,
    );
    compare(
        &["tensions"],
        &["--rules", &path("tension-rules.ohlr"), "--csv", "out.csv"],
        true,
    );
    compare(
        &["ice-shedding"],
        &[
            "--rules",
            &path("ice-shedding-rules.ohlr"),
            "--csv",
            "out.csv",
        ],
        true,
    );
    compare(
        &["thermal", "clearance-check", "--current", "1500"],
        &[
            "--case",
            "max temperature",
            "--terrain",
            &path("synthetic-survey.csv"),
            "--clearance",
            "5",
            "--ambient",
            &path("thermal-ambient.ohlta"),
            "--csv",
            "out.csv",
        ],
        false,
    );
    rules("[[string_rule]]\nname = \"swing\"\ncases = [\"high wind\"]\nmax_swing_deg = 40.0");
    compare(
        &["strings"],
        &["--rules", "r.ohlr", "--csv", "out.csv"],
        true,
    );
    rules(
        "[[lightning_rule]]\nname = \"angle\"\ncases = [\"max temperature\"]\n\
         method = \"angle\"\nouter_angle = 30.0\ninner_angle = 45.0",
    );
    compare(
        &["lightning"],
        &["--rules", "r.ohlr", "--csv", "out.csv"],
        false,
    );
    rules("[[internal_rule]]\nname = \"0.5 m\"\ncases = [\"everyday\"]\ndistance = \"0.5 m\"");
    compare(
        &["internal"],
        &["--rules", "r.ohlr", "--csv", "out.csv"],
        false,
    );
    // The bill's wire lengths; the parts' bill names the assembly.
    let bill = ["bom", "l.ohl.json", "--wires-csv", "out.csv"];
    assert_eq!(table(&named, &bill), table(&written, &bill));
    let parts = table(&named, &["parts", "l.ohl.json", "--csv", "out.csv"]);
    assert!(!parts.is_empty());
}

/// An assembly the library does not have: only the section on the string is
/// refused, in the command's words with how to mend it.
#[test]
fn only_what_hangs_on_a_string_without_its_assembly_is_refused() {
    let ex = root().join("examples/synthetic-line");
    let weather = ex.join("weather-cases.ohlwc");
    let dir = line("missing", &[("insulator", "nowhere".into())]);
    let args = ["line", "l.ohl.json", "--weather", weather.to_str().unwrap()];
    let (code, text) = run(&dir, &args);
    assert!(text.contains("solved 2 of 3 sections"), "{text}");
    assert!(
        text.contains(
            "string S1 of structure T2 names the insulator assembly \"nowhere\", which is not in \
             the insulator library"
        ),
        "{text}"
    );
    assert_ne!(code, Some(0), "{text}");
}
