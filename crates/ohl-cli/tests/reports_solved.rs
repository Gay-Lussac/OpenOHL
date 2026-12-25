// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl report spans|departure|usage|alignments` on the example line: the
//! files written, the sum of the weight span's parts, the usage equal to
//! `ohl tensions`', and what is not checked said.

mod common;
use common::{example, ohl, ok, text};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

struct Dir(std::path::PathBuf);

impl Dir {
    fn file(&self, name: &str) -> String {
        self.0.join(name).display().to_string()
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.0.join(name)).unwrap()
    }
}

fn dir(name: &str) -> Dir {
    let d = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-report-{name}-{}", std::process::id())),
    );
    std::fs::create_dir_all(&d).unwrap();
    Dir(d)
}

/// The rows of a CSV table without quoted cells.
fn rows(csv: &str) -> Vec<Vec<String>> {
    csv.lines()
        .skip(1)
        .map(|l| l.split(',').map(str::to_owned).collect())
        .collect()
}

fn line() -> String {
    example("synthetic-line-typed.ohl.json")
        .display()
        .to_string()
}

fn weather() -> String {
    example("weather-cases.ohlwc").display().to_string()
}

#[test]
fn the_wind_and_weight_spans_add_up() {
    let d = dir("spans");
    let (html, csv, shapes) = (d.file("s.html"), d.file("s.csv"), d.file("s.zip"));
    let out = ok(&ohl(&[
        "report",
        "spans",
        &line(),
        "--weather",
        &weather(),
        "--case",
        "*ice*",
        "--condition",
        "initial",
        "--condition",
        "creep",
        "--html",
        &html,
        "--csv",
        &csv,
        "--shapefile",
        &shapes,
    ]));
    assert!(out.contains("NOT ON THE SAFE SIDE"), "{out}");
    let table = rows(&d.read("s.csv"));
    assert!(!table.is_empty());
    let mut conditions: Vec<&str> = table.iter().map(|r| r[7].as_str()).collect();
    conditions.sort_unstable();
    conditions.dedup();
    assert_eq!(conditions, ["after creep", "as strung"]);
    for r in &table {
        assert!(r[6].contains("ice"), "{r:?}");
        // (Empty: no span on that side.)
        let v = |k: usize| r[k].parse::<f64>().unwrap_or(0.0);
        assert!((v(8) + v(9) - v(10)).abs() < 0.011, "{r:?}");
        assert!((v(11) + v(12) + v(13) - v(15)).abs() < 0.16, "{r:?}");
        assert!((v(11) + v(12) + v(14) - v(16)).abs() < 0.16, "{r:?}");
    }
    assert!(d.read("s-structures.csv").contains("T2"));
    assert!(d.read("s.html").contains("Weight span"));
    assert!(std::fs::metadata(&shapes).unwrap().len() > 100);
    // A condition or a case there is none of: refused.
    let bad = ohl(&[
        "report",
        "spans",
        &line(),
        "--weather",
        &weather(),
        "--condition",
        "warm",
    ]);
    assert_eq!(bad.status.code(), Some(2), "{}", text(&bad));
    let bad = ohl(&[
        "report",
        "spans",
        &line(),
        "--weather",
        &weather(),
        "--case",
        "none",
    ]);
    assert!(
        text(&bad).contains("no weather case to take"),
        "{}",
        text(&bad)
    );
}

#[test]
fn the_departure_angles_and_the_alignment_points_are_written() {
    let d = dir("departure");
    let (html, csv) = (d.file("d.html"), d.file("d.csv"));
    let out = ok(&ohl(&[
        "report",
        "departure",
        &line(),
        "--weather",
        &weather(),
        "--html",
        &html,
        "--csv",
        &csv,
    ]));
    assert!(
        out.contains("NOT CHECKED — the angles against a limit"),
        "{out}"
    );
    for name in ["d-blowout.csv", "d-every-case.csv"] {
        assert!(d.read(name).lines().count() > 3, "{name}");
    }
    let csv = d.file("a.csv");
    ok(&ohl(&["report", "alignments", &line(), "--csv", &csv]));
    let a = d.read("a.csv");
    assert!(a.contains("T3") && a.contains("10.00° L"), "{a}");
    let bad = ohl(&["report", "alignments", &line(), "--alignment", "none"]);
    assert!(text(&bad).contains("no alignment none"));
}

/// The usage: the largest is the one `ohl tensions` gives; without string
/// rules the strings are said not checked first; no points to draw.
#[test]
fn the_usage_is_the_checks_own() {
    let d = dir("usage");
    let (rules, cases) = (
        example("tension-rules.ohlr").display().to_string(),
        example("load-cases.ohllc").display().to_string(),
    );
    let (html, csv, own) = (d.file("u.html"), d.file("u.csv"), d.file("t.csv"));
    let (line, weather) = (line(), weather());
    let out = ok(&ohl(&[
        "report",
        "usage",
        &line,
        "--weather",
        &weather,
        "--rules",
        &rules,
        "--load-cases",
        &cases,
        "--html",
        &html,
        "--csv",
        &csv,
    ]));
    assert!(out.contains("NOT CHECKED — the strings"), "{out}");
    let page = d.read("u.html");
    assert!(page.contains("The checks were run for this report."));
    assert!(page.find("NOT CHECKED").unwrap() < page.find("<table").unwrap());
    // (Its exit status says that a wire is over.)
    ohl(&[
        "tensions",
        &line,
        "--weather",
        &weather,
        "--rules",
        &rules,
        "--csv",
        &own,
    ]);
    let most = rows(&d.read("t.csv"))
        .iter()
        .map(|r| r[12].parse::<f64>().unwrap())
        .fold(0.0, f64::max);
    let wires = d.read("u-wires.csv");
    let first: f64 = rows(&wires)[0][3].parse().unwrap();
    assert!((first - most).abs() < 0.06, "{first} {most}\n{wires}");
    assert!(d.read("u-structures.csv").contains("T2"));
    let bad = ohl(&[
        "report",
        "usage",
        &line,
        "--weather",
        &weather,
        "--rules",
        &rules,
        "--load-cases",
        &cases,
        "--kml",
        &d.file("u.kml"),
    ]);
    assert!(
        text(&bad).contains("the usage report has no points"),
        "{}",
        text(&bad)
    );
}
