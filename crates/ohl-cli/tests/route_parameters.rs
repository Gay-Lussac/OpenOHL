// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Parameters per route on the command line (2026-12-24): a section on
//! routes of different sets is computed under each, the worst kept and its
//! set named, in the structure loads and in the wire clearances, as
//! OHL-Design does. Before, both took the first route's set alone: on the
//! example line the wind from 45° loaded a tower with 5.3 kN where the
//! other route's set gives 7.5 kN.

use std::path::{Path, PathBuf};

mod common;
use common::root;
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;
use ohl_weather::ObliqueLaw::{self, CrossFlow, Projected};

/// The example line, every structure on both of its routes: the law of the
/// wind on wires at an angle to it `line`'s, `main`'s own on route "main".
fn example(dir: &Path, name: &str, line: ObliqueLaw, main: Option<ObliqueLaw>) -> PathBuf {
    let mut l =
        ohl_line::Line::load(&root().join("examples/synthetic-line/synthetic-line.ohl.json"))
            .unwrap();
    let both: Vec<String> = l.routes.iter().map(|r| r.id.clone()).collect();
    for s in &mut l.structures {
        s.routes = both.clone();
    }
    l.solver.wind.law = line;
    if let Some(law) = main {
        let mut p = l.parameters();
        p.solver.wind.law = law;
        l.routes
            .iter_mut()
            .find(|r| r.id == "main")
            .unwrap()
            .parameters = Some(p);
    }
    let path = dir.join(format!("{name}.ohl.json"));
    std::fs::write(&path, l.to_json()).unwrap();
    path
}

fn folder(name: &str) -> PathBuf {
    let dir = temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-route-sets-{name}-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("cases.ohlwc"),
        "format = \"ohl-weather-cases\"\nversion = 1\n\
         [[case]]\nname = \"oblique\"\ntemperature = \"5 °C\"\nwind_pressure = \"1200 Pa\"\n\
         wind_direction = 45\n",
    )
    .unwrap();
    dir
}

/// Column `k` of the rows of `table` that `keep` takes.
fn column(table: &str, k: usize, keep: &dyn Fn(&[&str]) -> bool) -> Vec<f64> {
    table
        .lines()
        .skip(1)
        .map(|l| l.split(',').collect::<Vec<_>>())
        .filter(|r| keep(r))
        .map(|r| r[k].parse().unwrap())
        .collect()
}

#[test]
fn the_structure_loads_keep_the_worst_set() {
    let dir = folder("loads");
    std::fs::write(
        dir.join("loads.ohllc"),
        "format = \"ohl-load-cases\"\nversion = 1\nname = \"invented\"\n\
         [[case]]\nname = \"oblique\"\nweather = \"oblique\"\ncondition = \"initial\"\n",
    )
    .unwrap();
    let run = |name: &str, line: ObliqueLaw, main: Option<ObliqueLaw>| {
        let file = example(&dir, name, line, main);
        let csv = dir.join(format!("{name}.csv"));
        let (_, out, err) = common::ohl_status(&[
            "line".as_ref(),
            file.as_os_str(),
            "--weather".as_ref(),
            dir.join("cases.ohlwc").as_os_str(),
            "--load-cases".as_ref(),
            dir.join("loads.ohllc").as_os_str(),
            "--loads-csv".as_ref(),
            csv.as_os_str(),
        ]);
        assert!(!err.contains("error:"), "{out}{err}");
        let table = std::fs::read_to_string(&csv).unwrap();
        let at = column(&table, 8, &|r| r[1] == "T2" && r[2] == "A1");
        assert_eq!(at.len(), 1, "{table}");
        (at[0].abs(), out)
    };
    let (projected, _) = run("projected", Projected, None);
    let (cross, _) = run("cross", CrossFlow, None);
    assert!(projected > 1.2 * cross, "{projected} N against {cross} N");
    // Route main's own set the milder one: the other route's governs, named.
    let (both, said) = run("both", Projected, Some(CrossFlow));
    assert!(
        (both - projected).abs() < 0.2,
        "{both} N, not {projected} N"
    );
    assert!(
        said.contains("computed again under each other set") && said.contains("route main's"),
        "{said}"
    );
    // The other way round: the first set governs and stays.
    let (both, _) = run("round", CrossFlow, Some(Projected));
    assert!(
        (both - projected).abs() < 0.2,
        "{both} N, not {projected} N"
    );
}

/// Each section at a tower under a set of its own (2026-12-25; before, all of
/// them under one at a time, where the two balance): the pull along the line
/// that is left with S1 under one route's set and S2 under the other's.
#[test]
fn the_structure_loads_take_each_section_under_its_own_set() {
    let dir = folder("each-section");
    std::fs::write(
        dir.join("loads.ohllc"),
        "format = \"ohl-load-cases\"\nversion = 1\nname = \"invented\"\n\
         [[case]]\nname = \"along\"\nweather = \"oblique\"\ncondition = \"initial\"\n\
         vertical = 0.0\ntransverse = 0.0\n",
    )
    .unwrap();
    let file = root().join("crates/ohl-loads/tests/data/two-sections-two-sets.ohl.json");
    let line = ohl_line::Line::load(&file).unwrap();
    let run = |name: &str, line: &ohl_line::Line| {
        let file = dir.join(format!("{name}.ohl.json"));
        std::fs::write(&file, line.to_json()).unwrap();
        let csv = dir.join(format!("{name}.csv"));
        let (_, out, err) = common::ohl_status(&[
            "line".as_ref(),
            file.as_os_str(),
            "--weather".as_ref(),
            dir.join("cases.ohlwc").as_os_str(),
            "--load-cases".as_ref(),
            dir.join("loads.ohllc").as_os_str(),
            "--loads-csv".as_ref(),
            csv.as_os_str(),
        ]);
        assert!(!err.contains("error:"), "{out}{err}");
        let table = std::fs::read_to_string(&csv).unwrap();
        let at = column(&table, 9, &|r| r[1] == "T2" && r[2] == "W1");
        assert_eq!(at.len(), 1, "{table}");
        (at[0].abs(), out)
    };
    let (mixed, said) = run("two", &line);
    assert!(mixed > 2_000.0, "{mixed} N");
    assert!(
        said.contains("T2 under ") && said.contains("(S1)") && said.contains("(S2)"),
        "{said}"
    );
    let (one, said) = run("one", &line.with_parameters(&line.parameters()));
    assert!(one < 1.0, "{one} N");
    assert!(!said.contains("Parameters per route"), "{said}");
}

#[test]
fn the_wire_clearances_keep_the_worst_set() {
    let dir = folder("clearances");
    std::fs::write(
        dir.join("rules.ohlr"),
        "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"invented\"\n\
         [[rule]]\nname = \"ground\"\ntarget = \"ground\"\nvertical = \"100 m\"\n",
    )
    .unwrap();
    let run = |name: &str, line: ObliqueLaw, main: Option<ObliqueLaw>| {
        let file = example(&dir, name, line, main);
        let csv = dir.join(format!("{name}.csv"));
        let (_, out, err) = common::ohl_status(&[
            "line".as_ref(),
            file.as_os_str(),
            "--weather".as_ref(),
            dir.join("cases.ohlwc").as_os_str(),
            "--case".as_ref(),
            "oblique".as_ref(),
            "--rules".as_ref(),
            dir.join("rules.ohlr").as_os_str(),
            "--terrain".as_ref(),
            root()
                .join("examples/synthetic-line/synthetic-survey.csv")
                .as_os_str(),
            "--clearance-csv".as_ref(),
            csv.as_os_str(),
        ]);
        assert!(!err.contains("error:"), "{out}{err}");
        let table = std::fs::read_to_string(&csv).unwrap();
        // (The case's name may hold the set, with a comma: quoted.)
        let table = table.replace("\"oblique, under", "\"oblique under");
        let of = |section: &str| {
            column(&table, 11, &|r| r[3] == section)
                .into_iter()
                .fold(f64::INFINITY, f64::min)
        };
        (["S1", "S2", "S3"].map(of), out + &table)
    };
    let (projected, _) = run("projected", Projected, None);
    let (cross, _) = run("cross", CrossFlow, None);
    let lower = |k: usize| projected[k].min(cross[k]);
    assert!((0..3).any(|k| (projected[k] - cross[k]).abs() > 0.05));
    for (name, line, main) in [
        ("both", Projected, CrossFlow),
        ("round", CrossFlow, Projected),
    ] {
        let (both, said) = run(name, line, Some(main));
        for k in 0..3 {
            assert!((both[k] - lower(k)).abs() < 2e-3, "{name} {k}: {both:?}");
        }
        assert!(said.contains(": checked again under "), "{said}");
        // The envelope names the set that governs.
        let lower: Vec<&str> = (said.lines())
            .filter(|l| l.starts_with("envelope,") && l.contains("\"oblique under "))
            .collect();
        assert_eq!(
            lower.is_empty(),
            name == "round",
            "{name}: under the set the wires are drawn with, or the other: {said}"
        );
    }
}

/// The wire tensions (2026-12-30; before, under the first route's set alone,
/// said to be not on the safe side): each span's largest share of what is
/// allowed under either set, whichever is the line's.
#[test]
fn the_wire_tensions_keep_the_worst_set() {
    let dir = folder("tensions");
    std::fs::write(
        dir.join("rules.ohlr"),
        "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"invented\"\n\
         [[tension_rule]]\nname = \"half\"\nfactor = 0.5\n",
    )
    .unwrap();
    let run = |name: &str, line: ObliqueLaw, main: Option<ObliqueLaw>| {
        let file = example(&dir, name, line, main);
        let csv = dir.join(format!("{name}.csv"));
        let (_, out, err) = common::ohl_status(&[
            "tensions".as_ref(),
            file.as_os_str(),
            "--weather".as_ref(),
            dir.join("cases.ohlwc").as_os_str(),
            "--rules".as_ref(),
            dir.join("rules.ohlr").as_os_str(),
            "--csv".as_ref(),
            csv.as_os_str(),
        ]);
        assert!(!err.contains("error:"), "{out}{err}");
        let table = std::fs::read_to_string(&csv).unwrap();
        let of = |section: &str| {
            column(&table, 8, &|r| r[2] == section)
                .into_iter()
                .fold(0.0, f64::max)
        };
        (["S1", "S2", "S3"].map(of), out)
    };
    let (projected, _) = run("projected", Projected, None);
    let (cross, said) = run("cross", CrossFlow, None);
    assert!(!said.contains("parameters"), "{said}");
    assert!((0..3).all(|k| projected[k] > 1.02 * cross[k]));
    for (name, line, main) in [
        ("both", Projected, CrossFlow),
        ("round", CrossFlow, Projected),
    ] {
        let (both, said) = run(name, line, Some(main));
        for k in 0..3 {
            assert!((both[k] - projected[k]).abs() < 0.2, "{name} {k}: {both:?}");
        }
        // The parameters that govern, on every row.
        let of = match name {
            "both" => ", under the line's parameters",
            _ => ", under route main's parameters",
        };
        assert!(
            said.lines().filter(|l| l.ends_with(of)).count() > 3,
            "{said}"
        );
        assert!(!said.contains("the first route's only"), "{said}");
    }
}

/// The string check (2026-12-31; before, under the first route's set alone,
/// said to be not on the safe side): each string's largest swing under either
/// set, whichever is the line's, with the set in the table and the file.
#[test]
fn the_string_check_keeps_the_worst_set() {
    let dir = folder("string-sets");
    std::fs::write(
        dir.join("rules.ohlr"),
        "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"invented\"\n\
         [[string_rule]]\nname = \"swing\"\nstrings = \"suspension\"\nload = false\n\
         max_swing_deg = 80\n",
    )
    .unwrap();
    let run = |name: &str, line: ObliqueLaw, main: Option<ObliqueLaw>| {
        let file = example(&dir, name, line, main);
        let csv = dir.join(format!("{name}.csv"));
        let (_, out, err) = common::ohl_status(&[
            "strings".as_ref(),
            file.as_os_str(),
            "--weather".as_ref(),
            dir.join("cases.ohlwc").as_os_str(),
            "--rules".as_ref(),
            dir.join("rules.ohlr").as_os_str(),
            "--csv".as_ref(),
            csv.as_os_str(),
        ]);
        assert!(!err.contains("error:"), "{out}{err}");
        let table = std::fs::read_to_string(&csv).unwrap();
        (column(&table, 10, &|r| r[7] == "swing"), table, out)
    };
    let sorted = |mut of: Vec<f64>| {
        of.sort_by(f64::total_cmp);
        of
    };
    let (projected, table, said) = run("projected", Projected, None);
    let (cross, _, _) = run("cross", CrossFlow, None);
    assert!(
        !said.contains("parameters") && !projected.is_empty(),
        "{said}"
    );
    let projected = sorted(projected);
    let more = projected.iter().zip(sorted(cross));
    assert!(more.clone().all(|(p, c)| *p > c + 0.5), "{table}");
    for (name, line, main, of) in [
        ("both", Projected, CrossFlow, "the line's parameters"),
        ("round", CrossFlow, Projected, "route main's parameters"),
    ] {
        let (both, table, said) = run(name, line, Some(main));
        assert_eq!(sorted(both), projected, "{name}");
        let named = |r: &&str| r.contains(",swing,") && r.ends_with(of);
        assert_eq!(
            table.lines().filter(named).count(),
            projected.len(),
            "{table}"
        );
        let words = format!(", under {of}");
        let rows = said.lines().filter(|l| l.ends_with(&words)).count();
        assert!(rows >= projected.len(), "{said}");
        assert!(!said.contains("the first route's only"), "{said}");
    }
}

/// `ohl internal`: every part under each of its section's sets (2027-01-01;
/// before, under the first route's alone): as near to the structure as under
/// the one that swings it nearer, its set named.
#[test]
fn the_internal_clearances_keep_the_worst_set() {
    let dir = folder("internal-worst");
    std::fs::write(
        dir.join("rules.ohlr"),
        "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"invented\"\n\
         [[internal_rule]]\nname = \"steel\"\ndistance = \"1 m\"\njumpers = false\n",
    )
    .unwrap();
    let types = root().join("examples/synthetic-line");
    let typed = std::fs::read_to_string(types.join("synthetic-line-typed.ohl.json")).unwrap();
    let typed = ohl_line::Line::from_json(&typed).unwrap();
    let run = |name: &str, law: ObliqueLaw, main: Option<ObliqueLaw>| {
        let mut l = typed.clone();
        let both: Vec<String> = l.routes.iter().map(|r| r.id.clone()).collect();
        for s in &mut l.structures {
            s.routes.clone_from(&both);
        }
        l.solver.wind.law = law;
        if let Some(law) = main {
            let mut p = l.parameters();
            p.solver.wind.law = law;
            (l.routes.iter_mut().find(|r| r.id == "main").unwrap()).parameters = Some(p);
        }
        let file = dir.join(format!("{name}.ohl.json"));
        std::fs::write(&file, l.to_json()).unwrap();
        let csv = dir.join(format!("{name}.csv"));
        let (_, out, err) = common::ohl_status(&[
            "internal".as_ref(),
            file.as_os_str(),
            "--structures".as_ref(),
            types.join("Structures").as_os_str(),
            "--weather".as_ref(),
            dir.join("cases.ohlwc").as_os_str(),
            "--rules".as_ref(),
            dir.join("rules.ohlr").as_os_str(),
            "--csv".as_ref(),
            csv.as_os_str(),
        ]);
        assert!(!err.contains("error:"), "{out}{err}");
        let table = std::fs::read_to_string(&csv).unwrap();
        // By structure and part, without the rows of what is not checked.
        let checked = (table.lines().skip(1)).filter(|l| !l.contains(",not checked,"));
        let of: std::collections::BTreeMap<(String, String), f64> = checked
            .map(|l| {
                let r: Vec<&str> = l.split(',').collect();
                ((r[2].into(), r[3].into()), r[5].parse().unwrap())
            })
            .collect();
        (of, table, out)
    };
    let (projected, ..) = run("projected", Projected, None);
    let (cross, _, said) = run("cross", CrossFlow, None);
    assert!(!said.contains("Parameters per route"), "{said}");
    let apart = |a: &f64, b: &f64| (a - b).abs() > 0.05;
    let differing = projected.iter().filter(|(k, d)| apart(d, &cross[*k]));
    assert!(differing.count() > 3, "{projected:?} {cross:?}");
    for (name, line, main) in [
        ("both", Projected, CrossFlow),
        ("round", CrossFlow, Projected),
    ] {
        let (both, table, said) = run(name, line, Some(main));
        assert_eq!(both.len(), projected.len(), "{name}: {table}");
        for (k, d) in &both {
            let least = projected[k].min(cross[k]);
            assert!((d - least).abs() < 0.0011, "{name} {k:?}: {d}, not {least}");
        }
        for of in [
            "under the line's parameters",
            "under route main's parameters",
        ] {
            assert!(table.lines().any(|l| l.ends_with(of)), "{table}");
            assert!(said.contains(&format!("oblique, {of}")), "{said}");
        }
        assert!(!said.contains("the first route's only"), "{said}");
    }
}

/// `ohl zones`, `ohl lidar vegetation` and `ohl clearance row` (2027-01-01;
/// before, under the first route's set alone): each span as near to the ground
/// and to the trees, and each wire as far out, as under the worse of the sets;
/// a column `parameters` on such a line only.
#[test]
fn the_zones_the_trees_and_the_right_of_way_keep_the_worst_set() {
    let dir = folder("zones-worst");
    std::fs::write(
        dir.join("rules.ohlr"),
        "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"invented\"\n\
         [[rule]]\nname = \"ground\"\ntarget = \"ground\"\nradial = \"60 m\"\n\n\
         [wind]\nsteps = false\n",
    )
    .unwrap();
    let survey = root().join("examples/synthetic-line/synthetic-survey.csv");
    let las = root().join("examples/synthetic-line/synthetic-lidar.las");
    let run = |name: &str, law: ObliqueLaw, main: Option<ObliqueLaw>| {
        let file = example(&dir, name, law, main);
        let one = |what: &str, args: &[&std::ffi::OsStr]| {
            let csv = dir.join(format!("{name}-{what}.csv"));
            let (weather, cases) = ("--weather".as_ref(), dir.join("cases.ohlwc"));
            let to = ["--csv".as_ref(), csv.as_os_str()];
            let all = [args, &[file.as_os_str(), weather, cases.as_os_str()], &to].concat();
            let (_, out, err) = common::ohl_status(&all);
            assert!(!err.contains("error:"), "{what}: {out}{err}");
            (std::fs::read_to_string(&csv).unwrap(), out)
        };
        let zones = one(
            "zones",
            &[
                "zones".as_ref(),
                "--measure".as_ref(),
                "radial".as_ref(),
                "--rules".as_ref(),
                dir.join("rules.ohlr").as_os_str(),
                "--terrain".as_ref(),
                survey.as_os_str(),
            ],
        );
        let trees = one(
            "trees",
            &[
                "lidar".as_ref(),
                "vegetation".as_ref(),
                "--lidar".as_ref(),
                las.as_os_str(),
                "--clearance".as_ref(),
                "40".as_ref(),
            ],
        );
        let row = one(
            "row",
            &[
                "clearance".as_ref(),
                "row".as_ref(),
                "--half-width".as_ref(),
                "10".as_ref(),
            ],
        );
        [zones, trees, row]
    };
    // By section and span, the worst of column `k`.
    let by_span = |table: &str, [section, span, k]: [usize; 3], worse: fn(f64, f64) -> f64| {
        let mut of = std::collections::BTreeMap::<(String, String), f64>::new();
        for r in (table.lines().skip(1)).map(|l| l.split(',').collect::<Vec<_>>()) {
            let Ok(v) = r[k].parse::<f64>() else { continue };
            let at = of.entry((r[section].into(), r[span].into())).or_insert(v);
            *at = worse(*at, v);
        }
        of
    };
    let columns = [[2, 3, 11], [0, 1, 13], [1, 2, 7]];
    let worse = [f64::min, f64::min, f64::max as fn(f64, f64) -> f64];
    let projected = run("projected", Projected, None);
    let cross = run("cross", CrossFlow, None);
    // (The one swings further out, the other hangs nearer to the ground.)
    let both = run("both", CrossFlow, Some(Projected));
    let round = run("round", Projected, Some(CrossFlow));
    let mut second = [0; 3];
    for (both, line) in [(both, &cross), (round, &projected)] {
        for k in 0..3 {
            let of = |t: &[(String, String); 3]| by_span(&t[k].0, columns[k], worse[k]);
            let (a, b, both_of) = (of(&projected), of(&cross), of(&both));
            let the_lines = of(line);
            let (table, said) = &both[k];
            assert!(!a.is_empty() && a.len() == both_of.len(), "{k}: {table}");
            for (at, v) in &both_of {
                let want = worse[k](a[at], b[at]);
                // (A jumper hangs also between its sections' different sets.)
                let past = worse[k](*v, want) == *v && at.0.starts_with("jumper");
                let same = (v - want).abs() < 0.0021;
                assert!(past || same, "{k} {at:?}: {v}, not {want}");
                second[k] += usize::from((want - the_lines[at]).abs() > 0.05);
            }
            assert!(!said.contains("the first route's only"), "{said}");
            let before = &line[k].0;
            assert!(!before.contains("parameters"), "{before}");
            if k != 1 {
                let header = table.lines().next().unwrap();
                // (A column `status` at the end stays there.)
                let was = before.lines().next().unwrap();
                let want = match was.strip_suffix(",status") {
                    Some(was) => format!("{was},parameters,status"),
                    None => format!("{was},parameters"),
                };
                assert_eq!(header, want);
                let wide = |l: &str| l.split(',').count();
                assert!(table.lines().all(|l| wide(l) == wide(header)), "{table}");
            }
            let other = both_of
                .iter()
                .any(|(at, v)| (v - the_lines[at]).abs() > 0.05);
            let named = table.contains("under route main's parameters");
            assert!(named || !other, "{k}: {table}");
        }
    }
    assert!(
        second.iter().all(|n| *n > 0),
        "no span worse under the other: {second:?}"
    );
}

/// Two wires each under its own route's set (2026-12-25; before, only said to
/// be left out): S1 and S2 beside each other on the same towers, the wind from
/// 45° swinging the one more under the projected area than the other under the
/// cross-flow law. The lowest distance of the run is that of the wires solved
/// here under one law each, below what either law gives for both.
#[test]
fn two_wires_each_under_its_own_set() {
    let dir = folder("each");
    std::fs::write(
        dir.join("rules.ohlr"),
        "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"invented\"\n\
         [[rule]]\nname = \"wires\"\ntarget = \"same_line\"\nradial = \"30 m\"\n\
         include_same_phase = true\n",
    )
    .unwrap();
    let run = |name: &str, line: ObliqueLaw, main: Option<ObliqueLaw>| {
        let file = example(&dir, name, line, main);
        let csv = dir.join(format!("{name}.csv"));
        let (_, out, err) = common::ohl_status(&[
            "line".as_ref(),
            file.as_os_str(),
            "--weather".as_ref(),
            dir.join("cases.ohlwc").as_os_str(),
            "--rules".as_ref(),
            dir.join("rules.ohlr").as_os_str(),
            "--clearance-csv".as_ref(),
            csv.as_os_str(),
        ]);
        assert!(!err.contains("error:"), "{out}{err}");
        // (A case's name may hold the set, with a comma: quoted.)
        let table = std::fs::read_to_string(&csv)
            .unwrap()
            .replace("oblique, under", "oblique under");
        // The lowest of S1 against S2, and its case.
        let low = (table.lines().skip(1))
            .map(|l| l.split(',').collect::<Vec<_>>())
            .filter(|r| r[0] != "envelope" && r[3] == "S1" && r[7] == "S2")
            .map(|r| (r[11].parse::<f64>().unwrap(), r[0].replace('"', "")))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .expect("a pair");
        (low, out)
    };
    let ((projected, _), alone) = run("projected", Projected, None);
    let ((cross, _), _) = run("cross", CrossFlow, None);
    assert!(!alone.contains("a set of its own"), "{alone}");
    let ((mixed, case), said) = run("both", CrossFlow, Some(Projected));
    // By hand: each section solved under its own law.
    let library = ohl_cables::Library::load(&root().join("libraries/cables")).unwrap();
    let weather = std::fs::read_to_string(dir.join("cases.ohlwc")).unwrap();
    let weather = ohl_weather::WeatherCases::parse(&weather)
        .unwrap()
        .cases
        .remove(0);
    let points = |law: ObliqueLaw, section: &str| -> Vec<[f64; 3]> {
        let line = ohl_line::Line::load(&example(&dir, "one", law, None)).unwrap();
        let k = line.sections.iter().position(|s| s.id == section).unwrap();
        let shape = ohl_line::solve::solve_line(&line, &library, &weather).remove(k);
        shape
            .unwrap()
            .spans
            .iter()
            .flat_map(|s| s.points.clone())
            .collect()
    };
    let nearest = |a: ObliqueLaw, b: ObliqueLaw| {
        let (a, b) = (points(a, "S1"), points(b, "S2"));
        let mut least = f64::INFINITY;
        for p in &a {
            for q in &b {
                let d: f64 = (0..3).map(|k| (p[k] - q[k]).powi(2)).sum();
                least = least.min(d.sqrt());
            }
        }
        least
    };
    let want = nearest(Projected, CrossFlow).min(nearest(CrossFlow, Projected));
    // (Less the two wires' radii, 28 mm, and the points' spacing.)
    assert!(
        (want - mixed - 0.028).abs() < 0.03,
        "{mixed} m, by hand {want} m"
    );
    assert!(
        mixed < projected.min(cross) - 0.1,
        "{mixed}, {projected}, {cross}"
    );
    assert!(
        case.contains(" × ") && case.contains("under route main's parameters"),
        "{case}"
    );
    assert!(said.contains("each wire under a set of its own"), "{said}");
    // The two that the jumper at T3 joins are said.
    assert!(said.contains("Left out: the two joined"), "{said}");
}

/// The example `from`, changed by `edit`, as two files: every structure on
/// route "branch" with the parameters `change` makes of the line's, and the
/// same with these as the line's own.
fn own_and_route(
    dir: &Path,
    from: &str,
    name: &str,
    edit: &dyn Fn(&mut serde_json::Value),
    change: &dyn Fn(&mut ohl_line::parameters::Parameters),
) -> [PathBuf; 2] {
    let read = |name: &str| std::fs::read_to_string(common::example(name)).unwrap();
    let mut p = ohl_line::Line::from_json(&read("synthetic-line.ohl.json"))
        .unwrap()
        .parameters();
    change(&mut p);
    let mut own: serde_json::Value = serde_json::from_str(&read(from)).unwrap();
    edit(&mut own);
    for s in own["structures"].as_array_mut().unwrap() {
        s["routes"] = serde_json::json!(["branch"]);
    }
    let mut on_route = own.clone();
    own["defaults"] = serde_json::to_value(p.defaults).unwrap();
    own["solver"] = serde_json::to_value(p.solver).unwrap();
    on_route["routes"][1]["parameters"] = serde_json::to_value(&p).unwrap();
    [("own", own), ("route", on_route)].map(|(which, v)| {
        let file = dir.join(format!("{which}-{name}.ohl.json"));
        std::fs::write(&file, v.to_string()).unwrap();
        file
    })
}

/// `ohl line --rules` takes a jumper as its route's parameters hang it
/// (2026-12-29; before, as the line's): to the ground.
#[test]
fn the_wire_clearances_take_a_routes_jumper_as_it_hangs() {
    let dir = folder("jumper");
    std::fs::write(
        dir.join("rules.ohlr"),
        "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"invented\"\n\
         [[rule]]\nname = \"ground\"\ntarget = \"ground\"\nvertical = \"100 m\"\n",
    )
    .unwrap();
    let files = own_and_route(&dir, "synthetic-line.ohl.json", "", &|_| (), &|p| {
        p.defaults.jumper_exit_angle_deg = 90.0;
    });
    let [own, route] = files.map(|file| {
        let csv = file.with_extension("csv");
        let (_, out, err) = common::ohl_status(&[
            "line".as_ref(),
            file.as_os_str(),
            "--weather".as_ref(),
            dir.join("cases.ohlwc").as_os_str(),
            "--case".as_ref(),
            "oblique".as_ref(),
            "--rules".as_ref(),
            dir.join("rules.ohlr").as_os_str(),
            "--terrain".as_ref(),
            common::example("synthetic-survey.csv").as_os_str(),
            "--clearance-csv".as_ref(),
            csv.as_os_str(),
        ]);
        assert!(!err.contains("error:"), "{out}{err}");
        let table = std::fs::read_to_string(&csv).unwrap();
        let at = column(&table, 11, &|r| r[3].starts_with("jumper:"));
        assert_eq!(at.len(), 1, "{table}");
        at[0]
    });
    println!("ohl line, jumper to the ground: {route} m; by the route's parameters {own} m");
    assert!((route - own).abs() < 1e-6, "{route} m, not {own} m");
}

/// `ohl internal` too: a jumper at T4 of the typed example line, from the
/// end of a section to a wire point fixed to the tower, to its members.
#[test]
fn the_internal_clearances_take_a_routes_jumper_as_it_hangs() {
    let dir = folder("internal");
    std::fs::write(
        dir.join("rules.ohlr"),
        "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"invented\"\n\
         [[internal_rule]]\nname = \"r\"\ncases = [\"oblique\", \"everyday\"]\n\
         distance = \"9 m\"\n",
    )
    .unwrap();
    let still = "[[case]]\nname = \"everyday\"\ntemperature = \"5 °C\"\n";
    let cases = std::fs::read_to_string(dir.join("cases.ohlwc")).unwrap() + still;
    std::fs::write(dir.join("cases.ohlwc"), cases).unwrap();
    // A section ending at T4 and a jumper from its end to a point fixed to
    // the tower.
    let edit = |v: &mut serde_json::Value| {
        v["structures"][3]["wires"] = serde_json::json!([
            {"label": "END", "set": 51, "position": [938.0, 49.0, 534.0]},
            {"label": "FIX", "set": 90, "position": [934.0, 50.5, 534.0]},
        ]);
        v["structures"][4]["wires"] = serde_json::json!([
            {"label": "END", "set": 51, "position": [1248.0, 104.0, 528.0]}
        ]);
        let mut s = v["sections"][0].clone();
        s.as_object_mut().unwrap().remove("span_points");
        s["id"] = "S4".into();
        s["points"] = serde_json::json!([
            {"structure": "T4", "set": 51}, {"structure": "T5", "set": 51}
        ]);
        v["sections"].as_array_mut().unwrap().push(s);
        let mut j = v["jumpers"][0].clone();
        j.as_object_mut().unwrap().remove("sag");
        j["length"] = 7.0.into();
        j["id"] = "J-T4".into();
        j["from"] = serde_json::json!({"structure": "T4", "set": 51});
        j["to"] = serde_json::json!({"structure": "T4", "set": 90});
        v["jumpers"].as_array_mut().unwrap().push(j);
    };
    let mut wrong = 0;
    for by in [0.0, 90.0] {
        let name = by.to_string();
        let files = own_and_route(&dir, "synthetic-line-typed.ohl.json", &name, &edit, &|p| {
            p.defaults.jumper_exit_angle_deg = by;
        });
        let [own, route] = files.map(|file| {
            let csv = file.with_extension("csv");
            let (_, out, err) = common::ohl_status(&[
                "internal".as_ref(),
                file.as_os_str(),
                "--structures".as_ref(),
                common::example("Structures").as_os_str(),
                "--weather".as_ref(),
                dir.join("cases.ohlwc").as_os_str(),
                "--rules".as_ref(),
                dir.join("rules.ohlr").as_os_str(),
                "--csv".as_ref(),
                csv.as_os_str(),
            ]);
            assert!(!err.contains("error:"), "{out}{err}");
            let table = std::fs::read_to_string(&csv).unwrap();
            let rows: Vec<String> = (table.lines().filter(|r| r.contains("J-T4")))
                .map(str::to_owned)
                .collect();
            assert!(!rows.is_empty(), "{table}");
            rows
        });
        assert_eq!(own.len(), route.len());
        for (a, b) in route.iter().zip(&own) {
            println!("ohl internal, leaving at {by}°: {a}\n  by the route's parameters: {b}");
            wrong += usize::from(a != b);
        }
    }
    assert_eq!(wrong, 0);
}

/// `ohl strings`: a post's ratings with the jumper that ends in its clamp as
/// the route's parameters hang it (2026-12-29; before, as the line's).
#[test]
fn the_string_check_takes_a_posts_jumper_as_it_hangs() {
    let dir = folder("strings");
    std::fs::write(
        dir.join("rules.ohlr"),
        "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"invented\"\n\
         [[string_rule]]\nname = \"own limits\"\n",
    )
    .unwrap();
    // At T3 a post (INVENTED) up from the pylon, and a jumper to its clamp from
    // the end of the branch's section.
    let edit = |v: &mut serde_json::Value| {
        let t3 = &mut v["structures"][2];
        assert_eq!(t3["id"], "T3");
        for (list, one) in [
            (
                "points",
                serde_json::json!({"label": "PB", "position": [640.0, 3.5, 521.0]}),
            ),
            (
                "wires",
                serde_json::json!({"label": "PW", "set": 90, "position": [640.0, 3.5, 522.5]}),
            ),
            (
                "strings",
                serde_json::json!({"label": "P90", "top": "PB", "wire": "PW", "post": true,
                    "length": 1.5, "weight": 300.0, "cantilever_load": 4000.0}),
            ),
        ] {
            t3[list].as_array_mut().unwrap().push(one);
        }
        let mut j = v["jumpers"][0].clone();
        j["id"] = "J-P90".into();
        j["to"] = serde_json::json!({"structure": "T3", "set": 90});
        j["sag"] = 0.8.into();
        v["jumpers"].as_array_mut().unwrap().push(j);
    };
    let files = own_and_route(&dir, "synthetic-line.ohl.json", "", &edit, &|p| {
        p.defaults.jumper_exit_angle_deg = 90.0;
    });
    let [own, route] = files.map(|file| {
        let csv = file.with_extension("csv");
        let (_, out, err) = common::ohl_status(&[
            "strings".as_ref(),
            file.as_os_str(),
            "--weather".as_ref(),
            dir.join("cases.ohlwc").as_os_str(),
            "--rules".as_ref(),
            dir.join("rules.ohlr").as_os_str(),
            "--csv".as_ref(),
            csv.as_os_str(),
        ]);
        assert!(!err.contains("error:"), "{out}{err}");
        let table = std::fs::read_to_string(&csv).unwrap();
        let rows: Vec<String> = (table.lines().filter(|r| r.contains("P90")))
            .map(str::to_owned)
            .collect();
        assert_eq!(rows.len(), 1, "{table}{out}");
        rows
    });
    println!("ohl strings: {route:?}\n  by the route's parameters: {own:?}");
    assert_eq!(route, own);
}
