// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl report galloping|thermal-limit|spans|departure|structure-loads|usage|alignments|material|wire-data` on the
//! example line: the files written, the sum of the weight span's parts, the usage
//! equal to `ohl tensions`', the material to `ohl parts`', and what is not
//! checked said.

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

/// The rows of a CSV table (no line break in a cell; comments at its end
/// left out).
fn rows(csv: &str) -> Vec<Vec<String>> {
    csv.lines()
        .skip(1)
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            let (mut cells, mut quoted) = (vec![String::new()], false);
            for c in l.chars() {
                match c {
                    '"' => quoted = !quoted,
                    ',' if !quoted => cells.push(String::new()),
                    c => cells.last_mut().unwrap().push(c),
                }
            }
            cells
        })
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

/// The material is the bill of `ohl parts`: its totals, and the structures
/// of a section only; what the parts library lacks is said.
#[test]
fn the_material_is_the_bill_of_parts() {
    let d = dir("material");
    let (html, csv, totals) = (d.file("m.html"), d.file("m.csv"), d.file("bill.csv"));
    let out = ok(&ohl(&[
        "report",
        "material",
        &line(),
        "--page-each",
        "--html",
        &html,
        "--csv",
        &csv,
    ]));
    assert!(out.contains("result: NOT ALL CHECKED"), "{out}");
    assert!(
        out.contains("NOT COUNTED — T7: structure type type-06 not in the parts library"),
        "{out}"
    );
    ok(&ohl(&["parts", &line(), "--totals-csv", &totals]));
    let sums = |text: &str, part: usize, quantity: usize| {
        let mut out = std::collections::BTreeMap::new();
        for r in rows(text) {
            *out.entry(r[part].clone()).or_insert(0.0) += r[quantity].parse::<f64>().unwrap();
        }
        out
    };
    let bill = sums(&d.read("bill.csv"), 0, 3);
    assert_eq!(sums(&d.read("m-totals.csv"), 0, 2), bill);
    let per = sums(&d.read("m.csv"), 4, 6);
    assert_eq!(per, bill);
    assert!(d.read("m.html").contains("<h3>T7</h3>"));
    // One section: its structures only.
    let one = d.file("one.csv");
    ok(&ohl(&[
        "report",
        "material",
        &line(),
        "--section",
        "S1",
        "--csv",
        &one,
    ]));
    let held = rows(&d.read("one-structures.csv")).len();
    assert!(held > 0 && held < rows(&d.read("m-structures.csv")).len());
}

/// The wire data: every wire type of the line with its source, its curve
/// drawn, the points of the curves as a table; a section's wire alone.
#[test]
fn the_wire_data_with_their_curves() {
    let d = dir("wire-data");
    let (html, csv) = (d.file("w.html"), d.file("w.csv"));
    let out = ok(&ohl(&[
        "report",
        "wire-data",
        &line(),
        "--html",
        &html,
        "--csv",
        &csv,
    ]));
    assert!(out.contains("result: Values only, nothing judged"), "{out}");
    let page = d.read("w.html");
    assert!(page.contains("<svg") && page.contains("rated tensile strength"));
    let fields = rows(&d.read("w.csv"));
    let types: std::collections::BTreeSet<&str> = fields.iter().map(|r| r[0].as_str()).collect();
    for id in &types {
        let source = fields
            .iter()
            .find(|r| r[0] == **id && r[1] == "Source")
            .unwrap();
        assert!(!source[2].is_empty());
    }
    let curves = rows(&d.read("w-curves.csv"));
    assert!(
        types
            .iter()
            .all(|id| curves.iter().any(|r| r[0] == **id && r[1] == "initial"))
    );
    let one = d.file("one.csv");
    ok(&ohl(&[
        "report",
        "wire-data",
        &line(),
        "--section",
        "S1",
        "--csv",
        &one,
    ]));
    let of_one: std::collections::BTreeSet<String> = rows(&d.read("one.csv"))
        .into_iter()
        .map(|r| r[0].clone())
        .collect();
    assert!(of_one.iter().all(|id| types.contains(id.as_str())));
}

/// The project's notes on the first page: from the file beside a line, the
/// one given, the project's own; one undo takes them back.
#[test]
fn the_projects_notes_are_on_the_first_page() {
    let d = dir("notes");
    let copy = d.file("l.ohl.json");
    std::fs::copy(example("synthetic-line.ohl.json"), &copy).unwrap();
    let html = d.file("a.html");
    let page = |args: &[&str]| {
        ok(&ohl(
            &[&["report", "alignments"], args, &["--html", &html]].concat()
        ));
        d.read("a.html")
    };
    assert!(!page(&[&copy]).contains("Project notes"));
    let file =
        |text: &str| format!("format = \"ohl-project-notes\"\nversion = 1\ntext = \"{text}\"\n");
    std::fs::write(d.0.join("l.ohlnotes"), file("beside <it>")).unwrap();
    assert!(page(&[&copy]).contains("<p>beside &lt;it&gt;</p>"));
    assert!(!page(&[&copy, "--no-notes"]).contains("beside"));
    std::fs::write(d.0.join("other.ohlnotes"), file("given")).unwrap();
    let given = d.file("other.ohlnotes");
    assert!(page(&[&copy, "--notes", &given]).contains("<p>given</p>"));
    // A file that does not read: said, the page made.
    std::fs::write(d.0.join("l.ohlnotes"), "text = 1").unwrap();
    let out = ohl(&["report", "alignments", &copy, "--html", &html]);
    assert!(text(&out).contains("without notes"), "{}", text(&out));
    // A project's own.
    let project = d.file("p.ohl");
    ok(&ohl(&[
        "project", "import", &copy, "--into", &project, "--user", "tester",
    ]));
    assert!(ok(&ohl(&["project", "notes", &project])).contains("no notes"));
    std::fs::write(d.0.join("n.txt"), "The client\n\n- a basis\n").unwrap();
    let n = d.file("n.txt");
    ok(&ohl(&[
        "project", "notes", &project, "--set", &n, "--user", "tester",
    ]));
    assert!(ok(&ohl(&["project", "notes", &project])).contains("- a basis"));
    let h = page(&[&project]);
    assert!(h.contains("<p>The client</p>") && h.contains("<li>a basis</li>"));
    ok(&ohl(&["project", "undo", &project, "--user", "tester"]));
    assert!(!page(&[&project]).contains("Project notes"));
}

/// Several reports in one page: its contents first, each as it is alone,
/// the notes once; one of them not made: nothing written.
#[test]
fn several_reports_go_into_one_page() {
    let d = dir("several");
    let copy = d.file("l.ohl.json");
    std::fs::copy(example("synthetic-line.ohl.json"), &copy).unwrap();
    std::fs::write(
        d.0.join("l.ohlnotes"),
        "format = \"ohl-project-notes\"\nversion = 1\ntext = \"the client\"\n",
    )
    .unwrap();
    let html = d.file("all.html");
    let w = weather();
    let base = ["--weather", w.as_str(), "--case", "*ice*", "--no-notes"];
    let all = [
        &[
            "report",
            "alignments",
            &copy,
            "--also",
            "spans",
            "--also",
            "wire-data",
        ],
        &base[..4],
        &["--html", &html],
    ]
    .concat();
    let out = ok(&ohl(&all));
    assert!(out.contains("result of all:"), "{out}");
    let page = d.read("all.html");
    assert!(page.contains("<h2>Contents</h2>") && page.contains("3 reports: "));
    assert_eq!(page.matches("the client").count(), 1);
    for k in 1..=3 {
        assert!(page.contains(&format!("<a href=\"#part-{k}\">")));
        assert!(page.contains(&format!("id=\"part-{k}\"")));
    }
    let alone = d.file("spans.html");
    ok(&ohl(&[
        &["report", "spans", &copy],
        &base[..],
        &["--html", &alone],
    ]
    .concat()));
    let alone = d.read("spans.html");
    let body = &alone[alone.find("<p class=\"judged").unwrap()..alone.find("</body>").unwrap()];
    assert!(page.contains(body), "the spans as they are alone");
    // The second cannot be made: said, no page.
    let bad = d.file("bad.html");
    let out = ohl(&[
        "report",
        "alignments",
        &copy,
        "--also",
        "spans",
        "--html",
        &bad,
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(text(&out).contains("spans: "), "{}", text(&out));
    assert!(!std::path::Path::new(&bad).exists());
    // Without a page there is nothing to put them in.
    assert!(
        !ohl(&["report", "alignments", &copy, "--also", "spans"])
            .status
            .success()
    );
}

/// Columns left out by name: of the page, which says it, and the CSV; one
/// there is none of is refused with those there are.
#[test]
fn columns_are_left_out_by_name() {
    let d = dir("without");
    let (html, csv) = (d.file("h.html"), d.file("h.csv"));
    let l = line();
    let w = |name: &str| {
        ohl(&[
            "report",
            "heights",
            &l,
            "--height-limit",
            "1",
            "--without",
            name,
            "--html",
            &html,
            "--csv",
            &csv,
        ])
    };
    ok(&w("Extension"));
    assert!(d.read("h.html").contains("Columns left out: Extension"));
    let head = |csv: &str| csv.lines().next().unwrap().to_owned();
    assert!(head(&d.read("h.csv")).starts_with("Structure,Type,X (m),"));
    let out = w("Extensions");
    assert_eq!(out.status.code(), Some(1));
    assert!(text(&out).contains("no such column") && text(&out).contains("Extension;"));
    assert!(text(&w("Structure")).contains("always stays"));
}

/// The structure loads are those of `ohl line --load-cases`: every row of its
/// file, factored; the page with its drawings, the points as KML and
/// shapefiles; one load case and one section's structures alone.
#[test]
fn the_structure_loads_are_the_lines_own() {
    let d = dir("structure-loads");
    let cases = example("load-cases.ohllc").display().to_string();
    let (line, weather) = (line(), weather());
    let own = d.file("own.csv");
    ok(&ohl(&[
        "line",
        &line,
        "--weather",
        &weather,
        "--load-cases",
        &cases,
        "--loads-csv",
        &own,
    ]));
    let (html, csv, zip) = (d.file("l.html"), d.file("l.csv"), d.file("l.zip"));
    let base = [
        "report",
        "structure-loads",
        &line,
        "--weather",
        &weather,
        "--load-cases",
        &cases,
    ];
    let with = |more: &[&str]| ohl(&[&base[..], more].concat());
    let out = ok(&with(&[
        "--html",
        &html,
        "--csv",
        &csv,
        "--shapefile",
        &zip,
        "--page-each",
    ]));
    assert!(out.contains("structure-loads: "), "{out}");
    let main = d.read("l.csv");
    let head: Vec<&str> = main.lines().next().unwrap().split(',').collect();
    // (The headings with a comma are quoted: found by their row's cells.)
    assert_eq!(head[..3], ["Structure", "Load case", "No"]);
    let (own, mine) = (rows(&d.read("own.csv")), rows(&main));
    assert_eq!(own.len(), mine.len());
    let key = |structure: &str, case: &str, f: [f64; 3]| {
        // (N as written in one, kN with two decimals in the other.)
        (structure.to_owned(), case.to_owned(), f)
    };
    let kn = |t: &str| t.parse::<f64>().unwrap();
    let mut left: Vec<_> = own
        .iter()
        .map(|r| key(&r[1], &r[0], [11, 12, 13].map(|k| kn(&r[k]) / 1000.0)))
        .collect();
    for r in &mine {
        let m = key(&r[0], &r[1], [6, 7, 8].map(|k| kn(&r[k])));
        let k = left
            .iter()
            .position(|o| {
                (&o.0, &o.1) == (&m.0, &m.1) && (0..3).all(|k| (o.2[k] - m.2[k]).abs() < 0.0051)
            })
            .unwrap_or_else(|| panic!("{r:?}"));
        left.swap_remove(k);
    }
    let page = d.read("l.html");
    assert!(page.contains("computed for this report"));
    assert!(page.contains("<svg ") && !page.contains("http"));
    assert!(d.read("l-largest.csv").contains("T2"));
    assert!(d.read("l-load-cases.csv").contains("glaze ice"));
    assert!(std::fs::metadata(&zip).unwrap().len() > 0);

    let one = d.file("one.csv");
    ok(&with(&["--case", "wi*", "--section", "S1", "--csv", &one]));
    let one = rows(&d.read("one.csv"));
    assert!(!one.is_empty() && one.len() < mine.len());
    assert!(one.iter().all(|r| r[1] == "wind"));
    let bad = with(&["--case", "storm"]);
    assert!(text(&bad).contains("no such load case"), "{}", text(&bad));
}

/// `ohl report galloping`: every pair of `ohl clearance galloping`, with
/// its numbers, and a cross-section to scale.
#[test]
fn the_galloping_report_is_the_checks_own() {
    let d = dir("galloping");
    let params = example("galloping-example.ohlg").display().to_string();
    let (line, weather) = (line(), weather());
    let own = d.file("own.csv");
    let with = ["--weather", &weather, "--params", &params, "--csv"];
    // (The check says pairs below by its exit status.)
    ohl(&[&["clearance", "galloping", &line][..], &with[..], &[&own]].concat());
    let (html, csv, zip) = (d.file("g.html"), d.file("g.csv"), d.file("g.zip"));
    let files = [csv.as_str(), "--html", &html, "--shapefile", &zip];
    let out = ok(&ohl(&[
        &["report", "galloping", &line][..],
        &with[..],
        &files[..],
    ]
    .concat()));
    assert!(out.contains("galloping: "), "{out}");
    let every = rows(&d.read("g-every-pair.csv"));
    let own = rows(&d.read("own.csv"));
    assert!(!own.is_empty());
    assert_eq!(every.len(), own.len());
    assert!(d.read("g.html").contains("<svg "));
    assert!(!d.read("g.html").contains("http"));
}

/// `ohl report thermal-limit`: the limits of `ohl thermal clearance-limit`,
/// a section a row, the ampacities at them too.
#[test]
fn the_thermal_limits_are_the_searchs_own() {
    let d = dir("thermal-limit");
    let rules = example("clearance-rules.ohlr").display().to_string();
    let survey = example("synthetic-survey.csv").display().to_string();
    let ambient = example("thermal-ambient.ohlta").display().to_string();
    let line = line();
    let own = d.file("own.csv");
    let with = [
        "--rules",
        &rules,
        "--terrain",
        &survey,
        "--ambient",
        &ambient,
        "--csv",
    ];
    ohl(&[
        &["thermal", "clearance-limit", &line][..],
        &with[..],
        &[&own],
    ]
    .concat());
    let (html, csv) = (d.file("t.html"), d.file("t.csv"));
    let out = ok(&ohl(&[
        &["report", "thermal-limit", &line][..],
        &with[..],
        &[&csv, "--html", &html],
    ]
    .concat()));
    assert!(out.contains("thermal-limit: "), "{out}");
    let (own, mine) = (rows(&d.read("own.csv")), rows(&d.read("t.csv")));
    assert!(!own.is_empty());
    assert_eq!(own.len(), mine.len());
    let near = |a: &str, b: &str, by: f64| {
        let v = |t: &str| t.trim_start_matches("at least ").parse::<f64>().unwrap();
        assert!((v(a) - v(b)).abs() <= by, "{a} {b}");
    };
    for (o, m) in own.iter().zip(&mine) {
        assert_eq!(o[0], m[0]);
        if o[3] == "limited" {
            near(&o[2], &m[5], 0.051);
            assert_eq!((&o[4], &o[5]), (&m[6], &m[7]), "the rule and the span");
            near(&o[9], &m[11], 0.0051);
            near(&o[11], &m[14], 0.51);
        }
    }
    assert!(d.read("t.html").contains("NOT ON THE SAFE SIDE"));
    // What the search does not take is refused, not left out unsaid.
    let no = ohl(&[
        "report",
        "thermal-limit",
        &line,
        "--rules",
        &rules,
        "--local",
    ]);
    assert!(!no.status.success());
}

/// An option no report asked takes is refused, with who takes it; one that
/// only another report of the same page takes is said; the wires' report
/// checks one rule file, never the first of several unsaid.
#[test]
fn options_a_report_does_not_take_are_refused() {
    let d = dir("options");
    let (line, weather) = (line(), weather());
    let rules = example("clearance-rules.ohlr").display().to_string();
    let refused = |args: &[&str], words: &str| {
        let out = ohl(&[&["report"][..], args].concat());
        assert!(!out.status.success(), "{args:?}: {}", text(&out));
        assert!(text(&out).contains(words), "{args:?}: {}", text(&out));
    };
    let wires = ["wires", &line, "--rules", &rules, "--weather", &weather];
    refused(
        &[&wires[..], &["--surface", "ground"]].concat(),
        "wires: --surface is not taken (the reports that take it: summary, heights, clearances)",
    );
    refused(
        &[&wires[..], &["--rules", &rules]].concat(),
        "wires: --rules: the one rule file checked",
    );
    for (kind, option) in [
        ("alignments", &["--section", "S1"][..]),
        ("wire-data", &["--weather", &weather]),
        ("spans", &["--terrain", "none.csv"]),
        ("spans", &["--min-temp", "20"]),
        ("material", &["--local"]),
        ("clearances", &["--structures-as", "linear"]),
        ("criteria", &["--threads", "2"]),
    ] {
        let words = format!("{kind}: {} is not taken", option[0]);
        refused(&[&[kind, &line][..], option].concat(), &words);
    }
    let html = d.file("both.html");
    let out = ok(&ohl(&[
        "report",
        "alignments",
        &line,
        "--also",
        "wire-data",
        "--section",
        "S1",
        "--html",
        &html,
    ]));
    assert!(
        out.contains("note: --section is not taken by: alignments"),
        "{out}"
    );
}
