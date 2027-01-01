// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A section (and the jumper on it) that does not solve is named with why
//! in what is made of the line — the heights report, the summary, another
//! version on the sheets, the fields, the wire clearance report, the written
//! results of the galloping, the right of way and the wire fit — never left
//! out in silence.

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
    strung_with(name, 100.0)
}

/// A folder with the example line whose section S1 is strung with `tension`,
/// N.
fn strung_with(name: &str, tension: f64) -> (PathBuf, String) {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-not-solved-{name}-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let line = std::fs::read_to_string(example("synthetic-line.ohl.json")).unwrap();
    let mut line: serde_json::Value = serde_json::from_str(&line).unwrap();
    line["name"] = "beside".into();
    line["sections"][0]["stringing"]["horizontal_tension"] = tension.into();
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

/// A limit of a field with a section not solved: 3 where nothing is above it,
/// 1 where something is; without a limit nothing is judged.
#[test]
fn a_field_s_limit_is_not_kept_with_a_section_not_solved() {
    let (dir, line) = bad_line("limit");
    let cables = root().join("libraries/cables").display().to_string();
    let _ = &dir;
    let run = |kind: &str, more: &[&str]| {
        let amps = ["--current", "*=500"];
        let amps = if kind == "electric" { &[][..] } else { &amps };
        let given = ["electrical", kind, &line, "--library", &cables];
        let out = ohl(&[&given[..], amps, &["--width", "20"], more].concat());
        (out.status.code().unwrap(), text(&out))
    };
    for (kind, high, low) in [
        (
            "magnetic",
            &["--limit", "100000"][..],
            &["--limit", "0.001"][..],
        ),
        ("electric", &["--limit", "100000"], &["--limit", "0.001"]),
        (
            "fields",
            &["--limit-ut", "100000"],
            &["--limit-kv-m", "0.001"],
        ),
    ] {
        let (code, said) = run(kind, high);
        assert_eq!(code, 3, "{said}");
        assert!(said.contains("NOT ALL CHECKED: see the note"), "{said}");
        let (code, said) = run(kind, low);
        assert_eq!(code, 1, "{said}");
        let (code, said) = run(kind, &[]);
        assert_eq!(code, 0, "{said}");
        assert!(!said.contains("NOT ALL CHECKED"), "{said}");
    }
}

/// The written result of the galloping, the right of way and the wire fit
/// names the section too: a row "not checked" with as many columns as the
/// others.
#[test]
fn the_written_results_name_the_section_not_solved() {
    let (dir, line) = bad_line("written");
    let params = example("galloping-example.ohlg").display().to_string();
    let cloud = example("synthetic-lidar.las").display().to_string();
    let cables = root().join("libraries/cables").display().to_string();
    let weather = example("weather-cases.ohlwc").display().to_string();
    let runs: [&[&str]; 3] = [
        &[
            "clearance",
            "galloping",
            "--params",
            &params,
            "--weather",
            &weather,
        ],
        &[
            "clearance",
            "row",
            "--half-width",
            "20",
            "--weather",
            &weather,
        ],
        &["lidar", "fit-wires", "--lidar", &cloud, "--no-temperature"],
    ];
    for args in runs {
        let csv = dir.join(format!("{}.csv", args[1]));
        let out = csv.display().to_string();
        let given = [&line, "--library", &cables, "--csv", &out];
        let run = ohl(&[&args[..2], &given, &args[2..]].concat());
        // (A measurement has no status of its own for it.)
        let status = if args[1] == "fit-wires" { 0 } else { 3 };
        assert_eq!(run.status.code(), Some(status), "{args:?}: {}", text(&run));
        let marked = text(&run).contains("  NOT CHECKED, NOT ON THE SAFE SIDE: 1 section(s) not");
        assert_eq!(marked, args[1] == "row", "{args:?}: {}", text(&run));
        let written = std::fs::read_to_string(csv).unwrap();
        let columns = written.lines().next().unwrap().matches(',').count();
        let row = written
            .lines()
            .find(|l| l.starts_with("\"not checked: "))
            .unwrap_or_else(|| panic!("{args:?}: {written}"));
        assert!(row.contains("section S1 not solved: "), "{row}");
        let (_, rest) = row.rsplit_once('"').unwrap();
        // Galloping and the right of way say last whether a row holds: none
        // passes in a case with a section not solved.
        let last = if args[1] != "fit-wires" {
            assert!(!written.contains(",pass\n"), "{written}");
            "not checked"
        } else {
            ""
        };
        assert_eq!(rest, ",".repeat(columns) + last, "{row}");
        if args[1] == "fit-wires" {
            let said = "NOT ALL CHECKED: 1 section(s) not solved, their spans not counted";
            assert!(text(&run).contains(said), "{}", text(&run));
        }
    }
}

/// The written clearances name the section and the jumper on it in every case
/// (2027-01-01: those of `ohl line` and `ohl internal` left them out, and the
/// list of what is not checked did too): a row each with as many columns as
/// the others, and a place in the list.
#[test]
fn the_written_clearances_name_the_wire_not_solved() {
    let (dir, line) = bad_line("clearances");
    let rules = dir.join("r.ohlr");
    let text_of = |rule: &str| {
        format!("format = \"ohl-clearance-rules\"\nversion = 1\nname = \"Invented\"\n\n{rule}")
    };
    let ground = "[[rule]]\nname = \"Ground\"\ntarget = \"ground\"\nvertical = \"3 m\"\n";
    std::fs::write(&rules, text_of(ground)).unwrap();
    let rules = rules.display().to_string();
    let written = |args: &[&str], csv: &str| -> (Option<i32>, String, Vec<String>) {
        let file = dir.join(format!("{}.csv", args[0]));
        std::fs::remove_file(&file).ok();
        let out = file.display().to_string();
        let shipped = [
            root().join("libraries/cables").display().to_string(),
            example("weather-cases.ohlwc").display().to_string(),
        ];
        let given = [
            "--library",
            &shipped[0],
            "--weather",
            &shipped[1],
            csv,
            &out,
        ];
        let ran = ohl(&[args, &given].concat());
        let said = text(&ran);
        let table = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{e}: {said}"));
        (
            ran.status.code(),
            said,
            table.lines().map(str::to_owned).collect(),
        )
    };
    let columns = |row: &str| {
        let mut quoted = false;
        row.chars()
            .filter(|c| {
                quoted ^= *c == '"';
                *c == ',' && !quoted
            })
            .count()
    };
    let survey = example("synthetic-survey.csv").display().to_string();
    let of_wires = ["--terrain", &survey, "--rules", &rules];
    for scope in [&[][..], &["--clearance-route", "main"]] {
        let args = [&["line", &line][..], &of_wires, scope].concat();
        let (code, said, rows) = written(&args, "--clearance-csv");
        // (As before: an error, a section it was to solve did not.)
        assert_eq!(code, Some(2), "{said}");
        assert!(
            said.contains("\nNOT ALL CHECKED: 10 more not checked"),
            "{said}"
        );
        for case in [
            "everyday",
            "max temperature",
            "glaze ice",
            "rime ice + wind",
            "high wind",
        ] {
            for wire in ["section S1".to_owned(), format!("jumper {JUMPER}")] {
                let why = format!("\"{case}\": {wire} not solved: ");
                let listed = |l: &&str| {
                    l.starts_with("  NOT CHECKED, NOT ON THE SAFE SIDE: ")
                        && l.contains(&why)
                        // (Under ice its solve ends at another step.)
                        && l.contains("rolling")
                };
                assert_eq!(said.lines().filter(listed).count(), 1, "{why} {said}");
                let why = why.replace('"', "\"\"");
                let of = |r: &&String| r.starts_with("not checked,,") && r.contains(&why);
                let found: Vec<&String> = rows.iter().filter(of).collect();
                assert_eq!(found.len(), 1, "{why}: {rows:?}");
                assert_eq!(columns(found[0]), columns(&rows[0]), "{}", found[0]);
            }
        }
    }
    // Without a rule too, where the lowest ground clearances are written.
    let (_, said, rows) = written(&["line", &line, "--terrain", &survey], "--clearance-csv");
    let of = |r: &&String| r.starts_with("not checked,,") && r.contains("section S1 not solved: ");
    assert_eq!(rows.iter().filter(of).count(), 5, "{said}");

    // (Once over the cases, as `ohl zones` says it.)
    let (_, said, rows) = written(&[&["zones", &line][..], &of_wires].concat(), "--csv");
    for wire in ["S1", JUMPER] {
        let of = |r: &&String| r.starts_with("not checked,") && r.contains(wire) && r.contains(WHY);
        assert!(rows.iter().any(|r| of(&r)), "{wire}: {rows:?} {said}");
    }

    // Inside the pylons: what the notes say is not checked, and the
    // structures without a body.
    let internal = "[[internal_rule]]\nname = \"invented 0.5 m\"\ncases = [\"everyday\"]\n\
                    distance = \"0.5 m\"\n";
    let inside = dir.join("i.ohlr");
    std::fs::write(&inside, text_of(internal)).unwrap();
    let inside = inside.display().to_string();
    let typed = std::fs::read_to_string(example("synthetic-line-typed.ohl.json")).unwrap();
    let mut typed: serde_json::Value = serde_json::from_str(&typed).unwrap();
    typed["sections"][0]["stringing"]["horizontal_tension"] = 100.0.into();
    std::fs::write(&line, typed.to_string()).unwrap();
    let types = example("Structures").display().to_string();
    let args = [
        "internal",
        &line,
        "--structures",
        &types,
        "--rules",
        &inside,
    ];
    let (_, said, rows) = written(&args, "--csv");
    for (why, structure) in [
        ("\"\"everyday\"\": section S1 not solved: ".to_owned(), ""),
        (
            format!("\"\"everyday\"\": jumper {JUMPER} not solved: "),
            "",
        ),
        (String::new(), ",T1,"),
    ] {
        let of = |r: &&String| {
            let head = ["not checked: ", "\"not checked: "];
            head.iter().any(|h| r.starts_with(h))
                && r.contains(&why)
                && r.contains(structure)
                && r.contains(",not checked,")
        };
        let found: Vec<&String> = rows.iter().filter(of).collect();
        assert!(!found.is_empty(), "{why}{structure}: {rows:?} {said}");
        for r in found {
            assert_eq!(columns(r), columns(&rows[0]), "{r}");
        }
    }
    let marked = said.matches("NOT CHECKED, NOT ON THE SAFE SIDE: ").count();
    let not = rows.iter().filter(|r| r.contains("not checked: ")).count();
    assert_eq!(not, marked, "{rows:?} {said}");
}

/// `ohl report summary` prints what the solve of the wires leaves out, each
/// note once, as they stand on its page.
#[test]
fn the_summary_prints_what_the_solve_leaves_out() {
    let line = example("synthetic-line.ohl.json").display().to_string();
    let said = run(&["report", "summary", &line]);
    let notes: Vec<&str> = said.lines().filter(|l| l.starts_with("note: ")).collect();
    for words in [
        "NOT ON THE SAFE SIDE for the sags, heights and tensions of the wires",
        "NOT ON THE SAFE SIDE — one weather case",
    ] {
        let n = notes.iter().filter(|l| l.contains(words)).count();
        assert_eq!(n, 1, "{words}: {said}");
    }
}

/// S1 strung with 1 000 N solves, with some 3 300 N and without half of its
/// wire (2026-12-29): `ohl line`, the heights and the summary name it as not
/// solved, with what was typed; the summary gives neither its sags nor its
/// wire length. The sections beside it are solved as before.
#[test]
fn a_section_that_lost_wire_is_named_by_the_line_and_its_reports() {
    let (dir, line) = strung_with("lost-wire", 1000.0);
    let cables = root().join("libraries/cables").display().to_string();
    let weather = example("weather-cases.ohlwc").display().to_string();
    let out = ohl(&["line", &line, "--library", &cables, "--weather", &weather]);
    let said = text(&out);
    let named = |l: &str| {
        l.contains("S1")
            && l.contains(" m of its 3")
            && l.contains("hangs higher than with the 1000 N at 15 °C typed")
    };
    assert_eq!(out.status.code(), Some(2), "{said}");
    assert!(said.lines().any(named), "{said}");
    assert!(said.contains("solved 2 of 3 sections"), "{said}");
    for kind in ["heights", "summary"] {
        let html = dir.join(format!("{kind}.html"));
        let said = run(&["report", kind, &line, "--html", &html.display().to_string()]);
        let marked = "NOT CHECKED, NOT ON THE SAFE SIDE: section S1 not solved in";
        assert!(
            said.lines().any(|l| l.starts_with(marked) && named(l)),
            "{kind}: {said}"
        );
        let page = std::fs::read_to_string(html).unwrap();
        assert!(page.contains("1 section(s) not solved in"), "{kind}");
        let not_made = "Not made: NOT CHECKED, NOT ON THE SAFE SIDE: no usable solution";
        assert_eq!(page.contains(not_made), kind == "summary", "{kind}");
    }
}

/// `ohl thermal`: the written limits and clearances say why a section has
/// none, in their last column; the others' rows leave it empty.
#[test]
fn the_written_temperature_limits_say_why_there_is_none() {
    let (dir, line) = bad_line("thermal");
    let csv = dir.join("t.csv");
    let file = csv.display().to_string();
    let ambient = example("thermal-ambient.ohlta").display().to_string();
    for (of, more) in [
        ("clearance-limit", &[][..]),
        ("clearance-check", &["--current", "900"]),
    ] {
        let args = [
            "thermal",
            of,
            &line,
            "--clearance",
            "5",
            "--case",
            "max temperature",
            "--ambient",
            &ambient,
            "--csv",
            &file,
        ];
        let given = [
            "--library".to_owned(),
            root().join("libraries/cables").display().to_string(),
            "--weather".to_owned(),
            example("weather-cases.ohlwc").display().to_string(),
            "--terrain".to_owned(),
            example("synthetic-survey.csv").display().to_string(),
        ];
        let given: Vec<&str> = given.iter().map(String::as_str).collect();
        let said = text(&ohl(&[&args[..], more, &given].concat()));
        let rows = std::fs::read_to_string(&csv).unwrap();
        let mut rows = rows.lines();
        let columns = rows.next().unwrap();
        assert!(columns.ends_with(",reason"), "{columns}");
        let mut seen = 0;
        for row in rows {
            if row.starts_with("S1,") {
                assert!(row.contains(",error,"), "{row}");
                let why = row.rsplit_once(",,").unwrap().1;
                assert!(why.contains("rolling"), "{row}\n{said}");
                seen += 1;
            } else {
                assert!(row.ends_with(','), "{row}");
                assert_eq!(row.split(',').count(), columns.split(',').count());
            }
        }
        assert_eq!(seen, 1, "{said}");
    }
}
