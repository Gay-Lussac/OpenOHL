// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl line --clearance-route` reads the point cloud along the sections of
//! the routes chosen alone (2026-12-29); before, along the whole line. The
//! clearances found are the same. The synthetic example line, its branch
//! starting at the second structure, over an invented forest.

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
"#;

/// The points kept for the rules and all those read, as printed first.
fn counts(said: &str) -> (usize, usize) {
    let l = said.lines().find(|l| l.starts_with("points: ")).unwrap();
    let before = |w: &str| {
        let head = l.split(w).next().unwrap();
        head.rsplit([' ', '—']).next().unwrap().parse().unwrap()
    };
    let rules = l.rsplit("for point rules: ").next().unwrap();
    (
        rules.split(' ').next().unwrap().parse().unwrap(),
        before(" read, "),
    )
}

#[test]
fn a_route_chosen_reads_its_own_points_and_finds_the_same() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-route-points-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    let mut line = ohl_line::Line::load(&example("synthetic-line.ohl.json")).unwrap();
    let survey = ohl_terrain::Terrain::load(&example("synthetic-survey.csv")).unwrap();
    // Points scattered 75 m to each side of every span, more than are read.
    let near = ohl_lidar::Corridor::along_spans(&line, 75.0);
    let (lo, hi) = near.bounds().unwrap();
    let part = |k: usize, by: usize, of: usize| (k * by % of) as f64 / of as f64;
    let mut points = Vec::new();
    for k in 0..220_000usize {
        let x = lo[0] + part(k, 104_729, 1_299_709) * (hi[0] - lo[0]);
        let y = lo[1] + part(k, 611_953, 999_983) * (hi[1] - lo[1]);
        let Some(z) = survey.height(x, y).filter(|_| near.contains(x, y)) else {
            continue;
        };
        let (class, up) = if k % 3 == 0 {
            (2, 0.0)
        } else {
            (5, part(k, 31, 997) * 25.0)
        };
        points.push(ohl_lidar::LidarPoint {
            x,
            y,
            z: z + up,
            class,
            intensity: 0,
            return_number: 1,
            number_of_returns: 1,
        });
    }
    // The branch from T6 on: the main route's sections do not hold it.
    let s3 = line.sections.iter_mut().find(|s| s.id == "S3").unwrap();
    s3.points.retain(|p| p.structure != "T3");
    line.jumpers.clear();
    let at = |n: &str| dir.join(n).display().to_string();
    std::fs::write(at("l.ohl.json"), line.to_json()).unwrap();
    std::fs::write(at("r.ohlr"), RULES).unwrap();
    ohl_pointcloud::Store::open(std::path::Path::new(&at("scan.ohl")))
        .unwrap()
        .import_points("scan", "", None, 64.0, 0.001, points, &Budget::new())
        .unwrap();
    let shown = |p: std::path::PathBuf| p.display().to_string();
    let run = |more: &[&str]| -> (String, Vec<String>) {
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
            &shown(example("weather-cases.ohlwc")),
            "--rules",
            &at("r.ohlr"),
            "--pointcloud",
            &format!("{}#scan", at("scan.ohl")),
            "--clearance-csv",
            &at("c.csv"),
        ]
        .map(str::to_owned);
        let args: Vec<String> = (args.into_iter())
            .chain(more.iter().map(|m| (*m).to_owned()))
            .collect();
        let out = ohl(&args);
        let said = String::from_utf8(out.stdout).unwrap();
        // Trees too near: status 1.
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{said}\n{err}");
        // Each case's rows of the main route's sections.
        let rows = std::fs::read_to_string(at("c.csv")).unwrap();
        let of = |r: &str| {
            let section = r.split(',').nth(3).unwrap();
            !r.starts_with("envelope,") && ["S1", "S2"].contains(&section)
        };
        (
            said,
            rows.lines().filter(|r| of(r)).map(str::to_owned).collect(),
        )
    };
    let (said, whole) = run(&[]);
    let (all, read) = counts(&said);
    assert!(whole.len() > 100 && whole.iter().any(|r| r.contains(",Trees,")));
    assert!(!said.contains("read along"), "{said}");

    let (said, own) = run(&["--clearance-route", "main"]);
    let words = "read along 2 of 3 sections, those checked and those their jumpers hang from\n";
    assert!(said.contains(words), "{said}");
    assert_eq!(own, whole);
    let (points, less) = counts(&said);
    println!("main: {points} points for the rules of {all}, {less} read of {read}");
    assert!(0 < points && points < all && less < read);

    // Drawn too: the ground of the whole line, the rules' points as before.
    let page = at("v.html");
    let (said, drawn) = run(&["--clearance-route", "main", "--html", &page]);
    assert!(said.contains("which is drawn, along all of them"), "{said}");
    assert_eq!(drawn, whole);
    let (same, more) = counts(&said);
    assert_eq!(same, points);
    assert!(more > less);

    // Every section on the routes chosen: as without them.
    let (said, every) = run(&["--clearance-route", "main", "--clearance-route", "branch"]);
    assert!(!said.contains("read along"), "{said}");
    assert_eq!(every, whole);
    assert_eq!(counts(&said), (all, read));
}
