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
