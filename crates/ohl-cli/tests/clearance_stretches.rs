// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl line` with more LiDAR points of its rules than it holds at once
//! (2026-12-30): read a stretch at a time, everything found and printed is
//! that of every point held; ended at its time limit it says so. The
//! synthetic example line, with its jumper and its angle at T3 where the
//! branch leaves, every structure on both routes and one of them with
//! parameters of its own, over an invented forest. The temperature limits of
//! `ohl thermal` along each section likewise (2026-12-31).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use ohl_core::budget::Budget;

mod common;
use common::{example, ohl, root};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

const RULES: &str = r#"
format = "ohl-clearance-rules"
version = 1
name = "Invented"

[[rule]]
name = "Ground"
target = "ground"
vertical = "7 m"
radial = "6.5 m"

[[rule]]
name = "Trees"
target = "points"
roles = ["vegetation"]
radial = "14 m"

[[rule]]
name = "Trees by FE"
target = "points"
roles = ["vegetation"]
calculation = "Initial FE"
vertical = "9 m"
exclude_near_ends = "15 m"

[[rule]]
name = "Wires"
target = "same_line"
radial = "4 m"

[[rule]]
name = "Other"
target = "other_lines"
radial = "3 m"
"#;

const CASES: &str = r#"
format = "ohl-weather-cases"
version = 1
name = "Invented"

[[case]]
name = "hot"
temperature = "80 °C"

[[case]]
name = "wind"
temperature = "15 °C"
wind_pressure = "600 Pa"
wind_direction = 45
"#;

/// The line, the rules, the weather and the points in `dir`.
fn scene(dir: &Path) {
    let mut line = ohl_line::Line::load(&example("synthetic-line.ohl.json")).unwrap();
    let both: Vec<String> = line.routes.iter().map(|r| r.id.clone()).collect();
    line.structures
        .iter_mut()
        .for_each(|s| s.routes = both.clone());
    line.solver.wind.law = ohl_weather::ObliqueLaw::CrossFlow;
    let mut own = line.parameters();
    own.solver.wind.law = ohl_weather::ObliqueLaw::Projected;
    let main = line.routes.iter_mut().find(|r| r.id == "main").unwrap();
    main.parameters = Some(own);
    std::fs::write(dir.join("l.ohl.json"), line.to_json()).unwrap();
    std::fs::write(dir.join("r.ohlr"), RULES).unwrap();
    std::fs::write(dir.join("w.ohlwc"), CASES).unwrap();
    let survey = ohl_terrain::Terrain::load(&example("synthetic-survey.csv")).unwrap();
    let near = ohl_lidar::Corridor::along_spans(&line, 75.0);
    let (lo, hi) = near.bounds().unwrap();
    let part = |k: usize, by: usize, of: usize| (k * by % of) as f64 / of as f64;
    let points = (0..220_000usize).filter_map(|k| {
        let x = lo[0] + part(k, 104_729, 1_299_709) * (hi[0] - lo[0]);
        let y = lo[1] + part(k, 611_953, 999_983) * (hi[1] - lo[1]);
        let z = survey.height(x, y).filter(|_| near.contains(x, y))?;
        let (class, up) = if k % 3 == 0 {
            (2, 0.0)
        } else {
            (5, part(k, 31, 997) * 7.0)
        };
        Some(ohl_lidar::LidarPoint {
            x,
            y,
            z: z + up,
            class,
            intensity: 0,
            return_number: 1,
            number_of_returns: 1,
        })
    });
    // One bare trunk beside the angle's structure: nearest to both of its
    // spans.
    let trunk = |k: usize| ohl_lidar::LidarPoint {
        x: 640.0,
        y: -5.0,
        z: 500.125 + 0.5 * k as f64,
        class: 5,
        intensity: 0,
        return_number: 1,
        number_of_returns: 1,
    };
    let bare = |p: &ohl_lidar::LidarPoint| p.class == 2 || (p.x - 640.0).hypot(p.y + 5.0) > 12.0;
    let points: Vec<_> = points.filter(bare).chain((0..80).map(trunk)).collect();
    ohl_pointcloud::Store::open(&dir.join("scan.ohl"))
        .unwrap()
        .import_points("scan", "", None, 64.0, 0.001, points, &Budget::new())
        .unwrap();
}

fn folder(name: &str) -> PathBuf {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-stretches-{name}-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    scene(&dir);
    dir
}

/// The exit status, what was printed but for the times, the clearances' CSV.
fn run(dir: &Path, points: &[&str], held: usize, more: &[&str]) -> (i32, String, String) {
    let at = |n: &str| dir.join(n).display().to_string();
    let shown = |p: PathBuf| p.display().to_string();
    let args = [
        "line",
        &at("l.ohl.json"),
        "--structures",
        &shown(example("Structures")),
        "--insulators",
        &shown(example("Insulators")),
        "--library",
        &shown(root().join("libraries/cables")),
        "--weather",
        &at("w.ohlwc"),
        "--rules",
        &at("r.ohlr"),
        "--other-line",
        &shown(example("synthetic-line.ohl.json")),
        "--clearance-csv",
        &at("c.csv"),
        "--held-points",
        &held.to_string(),
    ]
    .map(str::to_owned);
    let args: Vec<String> = (args.into_iter())
        .chain(points.iter().chain(more).map(|m| (*m).to_owned()))
        .collect();
    let out = ohl(&args);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!err.contains("error:"), "{err}");
    let said: Vec<String> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| {
            let timed = [("solved ", " in "), ("ground: ", " (")];
            let cut = timed.iter().find(|(from, _)| l.starts_with(from));
            cut.and_then(|(_, at)| l.rsplit_once(at))
                .map_or(l, |(head, _)| head)
                .to_owned()
        })
        .collect();
    let rows = std::fs::read_to_string(dir.join("c.csv")).unwrap();
    (out.status.code().unwrap(), said.join("\n"), rows)
}

/// With every weather case, calculation and set of parameters, along the
/// whole line and one route, its ground drawn or not, and from a LAS tile:
/// everything printed and every row are the same whether the points are held
/// or read in stretches of a few hundred. Among them a jumper, both sides of
/// the angle, and a point that is the nearest one of two spans.
#[test]
fn stretches_print_and_find_what_the_points_held_do() {
    let dir = folder("same");
    let scan = format!("{}#scan", dir.join("scan.ohl").display());
    let cloud = ["--pointcloud", &scan];
    let (status, said, rows) = run(&dir, &cloud, usize::MAX, &[]);
    assert_eq!(status, 1, "{said}");
    let trees: Vec<Vec<&str>> = (rows.lines())
        .filter(|r| r.contains(",Trees"))
        .map(|r| r.split(',').collect())
        .collect();
    let of = |section: &str, span: &str| trees.iter().any(|r| r[3] == section && r[4] == span);
    // S1 bends at T3, between its spans 1 and 2.
    assert!(of("S1", "1") && of("S1", "2") && of("jumper:J-T3-branch", "0"));
    assert!(rows.contains("Trees by FE") && said.contains("checked again under route main's"));
    let mut nearest: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    for r in trees.iter().filter(|r| r[0] == "hot" && r[3] == "S1") {
        nearest.entry(r[17..20].join(",")).or_default().insert(r[4]);
    }
    assert!(nearest.values().any(|spans| spans.len() > 1), "{nearest:?}");

    for held in [400, 9_000] {
        let got = run(&dir, &cloud, held, &[]);
        assert!(got.1 == said && got.2 == rows, "{held}: {}", got.1);
        assert_eq!(got.0, status);
    }
    let page = dir.join("v.html").display().to_string();
    for more in [
        &["--clearance-route", "branch"][..],
        &["--clearance-route", "branch", "--html", &page],
        // Read again farther out.
        &["--corridor", "12"],
    ] {
        let want = run(&dir, &cloud, usize::MAX, more);
        assert!(want.2.contains(",Trees,"), "{more:?}");
        let got = run(&dir, &cloud, 400, more);
        assert!(got == want, "{more:?}: {}", got.1);
    }
    let tile = example("synthetic-lidar.las").display().to_string();
    let tile = ["--lidar", &tile];
    let want = run(&dir, &tile, usize::MAX, &[]);
    assert!(want.2.contains(",Trees,"));
    assert!(run(&dir, &tile, 400, &[]) == want);
}

/// `ohl thermal` with `more` (its command first): the exit status, what was
/// printed but for the times, the CSV.
fn thermal(dir: &Path, points: [&str; 2], held: usize, more: &[&str]) -> (i32, String, String) {
    let at = |n: &str| dir.join(n).display().to_string();
    let args = [
        more[0],
        &at("l.ohl.json"),
        "--structures",
        &example("Structures").display().to_string(),
        "--insulators",
        &example("Insulators").display().to_string(),
        "--library",
        &root().join("libraries/cables").display().to_string(),
        "--weather",
        &at("w.ohlwc"),
        "--ambient",
        &example("thermal-ambient.ohlta").display().to_string(),
        "--rules",
        &at("r.ohlr"),
        "--csv",
        &at("t.csv"),
        "--held-points",
        &held.to_string(),
    ]
    .map(str::to_owned);
    let given = ["thermal".to_owned()].into_iter().chain(args);
    let rest = points.iter().chain(&more[1..]).map(|m| (*m).to_owned());
    let out = ohl(&given.chain(rest).collect::<Vec<_>>());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!err.contains("error:"), "{more:?}: {err}");
    // (But for the times.)
    let said: Vec<String> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| match l.rsplit_once(['(', ';']) {
            Some((head, t)) if t.ends_with("s)") || t.ends_with("s):") => head.to_owned(),
            _ => l.to_owned(),
        })
        .collect();
    let rows = std::fs::read_to_string(dir.join("t.csv")).unwrap();
    (out.status.code().unwrap(), said.join("\n"), rows)
}

/// The rules of one calculation: `ohl thermal` takes no others.
fn one_calculation(dir: &Path) {
    let rules = RULES.split("[[rule]]\nname = \"Trees by FE\"").next();
    std::fs::write(dir.join("r.ohlr"), rules.unwrap()).unwrap();
}

/// `ohl thermal`: the limits, the checks at a current, what is printed and
/// every row of the CSV are the same whether the points are held or read again
/// along each section, in still air and in wind, read farther out than asked
/// for too, from a project and from a LAS tile.
#[test]
fn the_temperature_limits_are_those_of_the_points_held() {
    let dir = folder("thermal");
    one_calculation(&dir);
    let scan = format!("{}#scan", dir.join("scan.ohl").display());
    let cloud = ["--pointcloud", &scan];
    let limit = ["clearance-limit", "--max-temp", "120", "--case"];
    let check = ["clearance-check", "--current", "900", "--case"];
    for (of, case) in [(limit, "hot"), (limit, "wind"), (check, "hot")] {
        let more = [&of[..], &[case]].concat();
        let want = thermal(&dir, cloud, usize::MAX, &more);
        assert!(want.2.contains(",Trees,"), "{more:?}: {}", want.1);
        for held in [100, 9_000] {
            let got = thermal(&dir, cloud, held, &more);
            assert!(got == want, "{more:?}, {held}: {}", got.1);
        }
        let more = [&more[..], &["--corridor", "12"]].concat();
        let want = thermal(&dir, cloud, usize::MAX, &more);
        assert!(want.1.contains("as far as the check looks"), "{}", want.1);
        assert!(thermal(&dir, cloud, 100, &more) == want, "{more:?}");
    }
    let tile = example("synthetic-lidar.las").display().to_string();
    let tile = ["--lidar", tile.as_str()];
    let more = [&limit[..], &["hot"]].concat();
    let want = thermal(&dir, tile, usize::MAX, &more);
    assert!(thermal(&dir, tile, 100, &more) == want);
}

/// `ohl thermal` with routes or alignments chosen: the rows of the sections on
/// them are those of the whole line, whether the points are held or read along
/// each section, and nothing is found of the others.
#[test]
fn the_routes_chosen_have_the_whole_lines_temperature_limits() {
    let dir = folder("thermal-routes");
    one_calculation(&dir);
    // The branch from its second tower on, on a route of its own and with a
    // system of its own; and a route without a wire.
    let file = dir.join("l.ohl.json");
    let mut line = ohl_line::Line::load(&file).unwrap();
    let as_made = ohl_line::Line::load(&example("synthetic-line.ohl.json")).unwrap();
    for (s, was) in line.structures.iter_mut().zip(&as_made.structures) {
        s.routes.clone_from(&was.routes);
        if s.id == "T3" {
            s.routes = vec!["main".into()];
        }
    }
    line.jumpers.clear();
    let system = line.sections[0].system.clone();
    let s3 = line.sections.iter_mut().find(|s| s.id == "S3").unwrap();
    s3.points.remove(0);
    s3.system = system;
    let mut spare = line.routes[0].clone();
    spare.id = "spare".into();
    line.routes.push(spare);
    std::fs::write(&file, line.to_json()).unwrap();

    let scan = format!("{}#scan", dir.join("scan.ohl").display());
    let cloud = ["--pointcloud", &scan];
    let limit = ["clearance-limit", "--max-temp", "120", "--case"];
    let check = ["clearance-check", "--current", "900", "--case"];
    for (of, case) in [(limit, "hot"), (limit, "wind"), (check, "hot")] {
        let more = [&of[..], &[case]].concat();
        let whole = thermal(&dir, cloud, usize::MAX, &more).2;
        for (choice, sections) in [
            (&["--route", "branch"][..], &["S3"][..]),
            (&["--route", "main"], &["S1", "S2"]),
            (&["--alignment", "main"], &["S1", "S2"]),
            (
                &["--route", "branch", "--alignment", "main"],
                &["S1", "S2", "S3"],
            ),
        ] {
            let more = [&more[..], choice].concat();
            let (status, said, rows) = thermal(&dir, cloud, usize::MAX, &more);
            let mut its = whole.lines();
            let header = its.next().unwrap();
            let of = |r: &&str| sections.contains(&r.split(',').next().unwrap());
            let its: Vec<&str> = [header].into_iter().chain(its.filter(of)).collect();
            assert_eq!(rows.lines().collect::<Vec<_>>(), its, "{more:?}: {said}");
            assert_eq!(rows.lines().count(), sections.len() + 1, "{more:?}");
            let left = "only the routes and alignments chosen are solved: ";
            assert_eq!(said.contains(left), sections.len() < 3, "{more:?}: {said}");
            assert_eq!(said.contains("  S3 "), sections.contains(&"S3"), "{said}");
            let read = thermal(&dir, cloud, 100, &more);
            assert!(read == (status, said, rows), "{more:?}: {}", read.1);
        }
    }

    let refused = |route: &str| {
        let shown = |p: PathBuf| p.display().to_string();
        let args = [
            "thermal",
            "clearance-limit",
            &shown(file.clone()),
            "--structures",
            &shown(example("Structures")),
            "--insulators",
            &shown(example("Insulators")),
            "--clearance",
            "5",
            "--route",
            route,
        ]
        .map(str::to_owned);
        let out = ohl(&args);
        assert_eq!(out.status.code(), Some(2));
        String::from_utf8(out.stderr).unwrap()
    };
    let words = refused("north");
    assert!(words.contains("--route: no route with the id \"north\""));
    let words = refused("spare");
    assert!(words.contains("no section is on the routes"), "{words}");
}

/// Ended at its time limit the points not compared are said, in the CSV too,
/// and the status is not that of a check that kept everything.
#[test]
fn ended_at_its_time_limit_it_is_not_all_checked() {
    let dir = folder("ended");
    // Kept, as far as it goes.
    let kept = RULES.replace("\"7 m\"", "\"0.1 m\"");
    let kept = kept.replace("\"6.5 m\"", "\"0.1 m\"");
    let kept = kept.split("[[rule]]\nname = \"Wires\"").next().unwrap();
    std::fs::write(dir.join("r.ohlr"), kept).unwrap();
    let scan = format!("{}#scan", dir.join("scan.ohl").display());
    let cloud = ["--pointcloud", &scan];
    let (status, said, rows) = run(&dir, &cloud, 400, &["--time-limit", "0"]);
    assert_eq!(status, 3, "{said}");
    assert!(said.contains("\nNOT ALL CHECKED: "), "{said}");
    assert!(said.contains("points of the rules were compared with the wires"));
    assert!(rows.contains("points of the rules were compared"), "{rows}");
    // Held, there is nothing to end.
    let (status, said, _) = run(&dir, &cloud, usize::MAX, &["--time-limit", "0"]);
    assert_eq!(status, 1, "{said}");
    assert!(!said.contains("were compared with the wires"));
}

/// What was printed without how the ground was made ("…, 2 pieces of 1 km, …").
fn but_the_ground((status, said, rows): (i32, String, String)) -> (i32, String, String) {
    let line = |l: &str| match l
        .strip_prefix("ground: ")
        .and_then(|g| g.split_once(" points, "))
    {
        Some((points, _)) => format!("ground: {points} points"),
        None => l.to_owned(),
    };
    let said: Vec<String> = said.lines().map(line).collect();
    (status, said.join("\n"), rows)
}

/// The ground made piece by piece along the line, every piece kept or let go
/// as soon as it is not needed, gives what the ground made at once gives:
/// everything printed but how it was made, and every row; with every ground
/// point and thinned, in several weather cases, calculations and sets of
/// parameters and in one, along one route, read again farther out, and with
/// the points of the rules read in stretches too.
#[test]
fn the_ground_in_pieces_gives_what_the_ground_made_at_once_does() {
    let dir = folder("pieces");
    let scan = format!("{}#scan", dir.join("scan.ohl").display());
    let cloud = ["--pointcloud", &scan];
    let at_once = usize::MAX.to_string();
    for more in [
        &[][..],
        &["--thin", "1"],
        &["--case", "wind"],
        &["--clearance-route", "branch"],
        &["--corridor", "12"],
    ] {
        let with = |held: &str, points: usize| {
            run(
                &dir,
                &cloud,
                points,
                &[more, &["--held-ground", held]].concat(),
            )
        };
        let want = with(&at_once, usize::MAX);
        assert!(want.1.contains(" triangles") && want.2.contains(",Ground,vertical,"));
        let want = but_the_ground(want);
        for (held, points) in [("0", usize::MAX), ("1500000000", usize::MAX), ("0", 400)] {
            let got = with(held, points);
            let pieces = (got
                .1
                .split_once(" points, ")
                .unwrap()
                .1
                .split_once(" pieces of 1 km"))
            .map(|(n, _)| n.parse::<usize>().unwrap());
            assert!(pieces.is_some_and(|n| n > 1), "{}", got.1);
            let got = but_the_ground(got);
            assert!(got == want, "{more:?}, {held}, {points}: {}", got.1);
        }
    }
}

/// `ohl thermal` likewise: each section against the ground along it, the
/// sections searched in the order of a walk and given in the line's; with the
/// trees governing, and the ground alone.
#[test]
fn the_temperature_limits_are_those_of_the_ground_made_at_once() {
    let dir = folder("thermal-pieces");
    let scan = format!("{}#scan", dir.join("scan.ohl").display());
    let cloud = ["--pointcloud", &scan];
    let limit = ["clearance-limit", "--max-temp", "120", "--case"];
    let check = ["clearance-check", "--current", "900", "--case"];
    let at_once = usize::MAX.to_string();
    for (until, governs) in [("Trees by FE", ",Trees,"), ("Trees", ",Ground,")] {
        let rules = RULES.split(&format!("[[rule]]\nname = \"{until}\"")).next();
        std::fs::write(dir.join("r.ohlr"), rules.unwrap()).unwrap();
        for (of, case) in [(limit, "hot"), (limit, "wind"), (check, "hot")] {
            for choice in [&[][..], &["--thin", "1"], &["--corridor", "12"]] {
                let with = |held: &str, points: usize| {
                    let more = [&of[..], &[case], choice, &["--held-ground", held]].concat();
                    thermal(&dir, cloud, points, &more)
                };
                let want = with(&at_once, usize::MAX);
                assert!(want.1.contains(" triangles"), "{}", want.1);
                assert!(want.2.contains(governs), "{}", want.2);
                let want = but_the_ground(want);
                for (held, points) in [("0", usize::MAX), ("1500000000", 100)] {
                    let got = with(held, points);
                    assert!(got.1.contains(" pieces of 1 km"), "{}", got.1);
                    let got = but_the_ground(got);
                    assert!(got == want, "{case}, {choice:?}, {held}: {}", got.1);
                }
            }
        }
    }
}
