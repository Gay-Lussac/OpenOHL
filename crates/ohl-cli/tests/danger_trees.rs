// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl lidar vegetation` with the danger-tree options on the synthetic
//! example line and an invented point cloud: the ground of the example
//! survey on a 2 m grid along S1's first span, a tree under its middle and
//! a tall tree beside it.

use std::process::Command;

use ohl_core::budget::Budget;
use ohl_weather::WeatherCases;

mod common;
use common::{example, root};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

#[test]
fn danger_trees_with_swing_arc_ice_and_isoclearance_lines() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-danger-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    let line = ohl_line::Line::load(&example("synthetic-line.ohl.json")).unwrap();
    let library = ohl_cables::Library::load(&root().join("libraries/cables")).unwrap();
    let hot = WeatherCases::load(&example("weather-cases.ohlwc"))
        .unwrap()
        .cases
        .into_iter()
        .find(|c| c.name == "max temperature")
        .unwrap();
    let shapes = ohl_line::solve::solve_line(&line, &library, &hot);
    let s1 = shapes.iter().flatten().find(|s| s.section == "S1").unwrap();
    let span = &s1.spans[0];
    let (a, b) = (span.points[0], *span.points.last().unwrap());
    let mid = span.mid_point;
    let survey = ohl_terrain::Terrain::load(&example("synthetic-survey.csv")).unwrap();
    let point = |p: [f64; 3], class: u8| ohl_lidar::LidarPoint {
        x: p[0],
        y: p[1],
        z: p[2],
        class,
        intensity: 0,
        return_number: 1,
        number_of_returns: 1,
    };
    let mut points = Vec::new();
    // Ground on a 2 m grid around the span's chord, ±40 m.
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx.hypot(dy);
    let (ux, uy) = (dx / len, dy / len);
    let mut s = -10.0;
    while s <= len + 10.0 {
        let mut o = -40.0;
        while o <= 40.0 {
            let (x, y) = (a[0] + s * ux - o * uy, a[1] + s * uy + o * ux);
            if let Some(z) = survey.height(x, y) {
                points.push(point([x, y, z], 2));
            }
            o += 2.0;
        }
        s += 2.0;
    }
    // A tree top 3 m under the middle of the span; a tall tree 12 m
    // beside it, as tall as the wire is high plus 5 m.
    points.push(point([mid[0], mid[1], mid[2] - 3.0], 5));
    let (tx, ty) = (mid[0] - 12.0 * uy, mid[1] + 12.0 * ux);
    let g = survey.height(tx, ty).unwrap();
    points.push(point([tx, ty, mid[2].max(g + 10.0) + 5.0], 5));
    let file = dir.join("scan.ohl");
    ohl_pointcloud::Store::open(&file)
        .unwrap()
        .import_points("scan", "", None, 64.0, 0.001, points, &Budget::new())
        .unwrap();
    let cloud = format!("{}#scan", file.display());
    let (csv, geojson, dxf, lines_csv) = (
        dir.join("danger.csv"),
        dir.join("iso.geojson"),
        dir.join("iso.dxf"),
        dir.join("iso.csv"),
    );
    let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .args(["lidar", "vegetation"])
        .arg(example("synthetic-line.ohl.json"))
        .args(["--pointcloud", &cloud, "--weather"])
        .arg(example("weather-cases.ohlwc"))
        .args([
            "--case",
            "max temperature",
            "--case",
            "high wind",
            "--case",
            "glaze ice",
            "--clearance",
            "4",
            "--fall-in",
            "--root-ball",
            "0.1",
            "--fall-allowance",
            "1",
            "--swing-arc",
            "--unbalanced-ice",
            "case",
            "--csv",
        ])
        .arg(&csv)
        .arg("--isoclearance")
        .arg(&geojson)
        .arg("--isoclearance")
        .arg(&dxf)
        .arg("--isoclearance")
        .arg(&lines_csv)
        .args(["--iso-interval", "5", "--iso-max", "30"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        out.status.code(),
        Some(1),
        "{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    // Against S1's first span: the tree under it grows in, both trees
    // can fall in (the one under it too); the arcs of the windy case and
    // the unbalanced ice of the iced case solved.
    assert!(stdout.contains("swing arcs"), "{stdout}");
    assert!(
        stdout.contains("(band margin 0.15 m, band levels every 200 Pa)"),
        "{stdout}"
    );
    assert!(stdout.contains("unbalanced ice:"), "{stdout}");
    let row = stdout
        .lines()
        .find(|l| l.trim_start().starts_with("S1 span 0"))
        .unwrap_or_else(|| panic!("{stdout}"));
    let cols: Vec<&str> = row.split_whitespace().collect();
    assert_eq!((cols[3], cols[4]), ("1", "2"), "{row}");
    println!("{stdout}");
    let table = std::fs::read_to_string(&csv).unwrap();
    assert!(table.starts_with(ohl_clearance::vegetation::DANGER_CSV_HEADER));
    assert!(
        table
            .lines()
            .any(|l| l.starts_with("S1,0,") && l.contains(",worst_fall,"))
    );
    let gj = std::fs::read_to_string(&geojson).unwrap();
    assert!(gj.contains("\"FeatureCollection\"") && gj.contains("OHL_ISOCLEARANCE"));
    assert!(
        std::fs::read_to_string(&dxf)
            .unwrap()
            .contains("OHL_ISOCLEARANCE")
    );
    assert!(
        std::fs::read_to_string(&lines_csv)
            .unwrap()
            .starts_with(ohl_clearance::isoclearance::CSV_HEADER)
    );
    // The same by voltage (one row up to 1000 kV: the same distances),
    // the vegetation class by number, the wind stepped: the same span
    // found, and the steps solved.
    let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .args(["lidar", "vegetation"])
        .arg(example("synthetic-line.ohl.json"))
        .args(["--pointcloud", &cloud, "--weather"])
        .arg(example("weather-cases.ohlwc"))
        .args([
            "--case",
            "max temperature",
            "--case",
            "high wind",
            "--clearance",
            "{ by_voltage = [[1000, \"4 m\"]] }",
            "--classes",
            "5",
            "--fall-in",
            "--root-ball",
            "0.1",
            "--fall-allowance",
            "{ by_voltage = [[1000, 1]] }",
            "--wind-step",
            "200",
        ])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        out.status.code(),
        Some(1),
        "{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let steps = stdout
        .lines()
        .find(|l| l.starts_with("positions:"))
        .and_then(|l| l.split(" swing arcs, ").nth(1))
        .and_then(|l| l.split_whitespace().next())
        .and_then(|n| n.parse::<usize>().ok())
        .unwrap_or_else(|| panic!("{stdout}"));
    assert!(steps > 0, "{stdout}");
    let row = stdout
        .lines()
        .find(|l| l.trim_start().starts_with("S1 span 0"))
        .unwrap_or_else(|| panic!("{stdout}"));
    let cols: Vec<&str> = row.split_whitespace().collect();
    // Without the iced case: the tree under the span and one falling.
    assert_eq!((cols[3], cols[4]), ("1", "1"), "{row}");
    // By a rectangle: 2 m across and 4 m up. The tree 3 m under the span's
    // middle grows in; the one 12 m beside it does not. The CSV has the two
    // distances. One of the two alone, or with --clearance: refused.
    let rectangle = |more: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
            .args(["lidar", "vegetation"])
            .arg(example("synthetic-line.ohl.json"))
            .args(["--pointcloud", &cloud, "--weather"])
            .arg(example("weather-cases.ohlwc"))
            .args(["--case", "max temperature", "--clearance-across", "2"])
            .args(more)
            .arg("--csv")
            .arg(&csv)
            .output()
            .unwrap();
        (
            out.status.code() == Some(1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    };
    let (ok, stdout) = rectangle(&["--clearance-up", "\"4 m\""]);
    assert!(ok, "{stdout}");
    assert!(
        stdout.contains("1 points within the rectangle of 2.00 m across and 4.00 m up"),
        "{stdout}"
    );
    let table = std::fs::read_to_string(&csv).unwrap();
    let mut rows = table.lines();
    assert!(rows.next().unwrap().ends_with(",margin_m,across_m,up_m"));
    let nearest = rows
        .find(|l| l.starts_with("S1,0,") && l.contains(",nearest,"))
        .unwrap_or_else(|| panic!("{table}"));
    let cells: Vec<f64> = nearest
        .rsplit(',')
        .take(3)
        .map(|c| c.parse().unwrap())
        .collect();
    // 3 m below the wire's middle: about 1 m inside. The wire slopes a
    // little, so the deepest is not straight above but where both
    // distances are as far inside: a metre along the wire, 2 cm lower.
    let [up, across, margin] = cells[..] else {
        panic!("{nearest}")
    };
    assert!(up > 2.95 && up <= 3.0 && across < 1.0, "{nearest}");
    let inside = (across - 2.0).max(up - 4.0);
    assert!((margin - inside).abs() < 0.0011, "{nearest}");
    assert!(!rectangle(&[]).0);
    assert!(!rectangle(&["--clearance-up", "4", "--clearance", "5"]).0);
    // The findings in work sites: the two trees 12 m apart, one site each
    // at 10 m, one at 15 m; every finding written once.
    let (sites, site_points) = (dir.join("sites.csv"), dir.join("site-points.csv"));
    let page = dir.join("trees.html");
    for (distance, n) in [("10", 2), ("15", 1)] {
        let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
            .args(["lidar", "vegetation"])
            .arg(example("synthetic-line.ohl.json"))
            .args(["--pointcloud", &cloud, "--weather"])
            .arg(example("weather-cases.ohlwc"))
            .args(["--case", "max temperature", "--clearance", "4"])
            .args(["--fall-in", "--max-base-ground-distance", "3"])
            .args(["--site-distance", distance, "--sites"])
            .arg(&sites)
            .arg("--site-points")
            .arg(&site_points)
            .arg("--report")
            .arg(&page)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert_eq!(out.status.code(), Some(1), "{stdout}");
        assert!(stdout.contains(&format!("work sites: {n} of ")), "{stdout}");
        assert!(stdout.contains("  site 1: "), "{stdout}");
        let table = std::fs::read_to_string(&sites).unwrap();
        assert!(table.starts_with(ohl_clearance::work_sites::SITES_CSV_HEADER));
        assert_eq!(table.lines().count(), 1 + n, "{table}");
        assert!(table.contains("(S1 span 1)"), "{table}");
        let table = std::fs::read_to_string(&site_points).unwrap();
        let rows: std::collections::BTreeSet<&str> = table.lines().skip(1).collect();
        assert_eq!(rows.len(), table.lines().count() - 1, "none twice");
        // The same sites as a page, each drawn, the questionable trees
        // with their own heading, and what the run left out.
        let html = std::fs::read_to_string(&page).unwrap();
        assert!(
            stdout.contains(&format!("report: {n} work site")),
            "{stdout}"
        );
        assert_eq!(html.matches("<svg ").count(), n);
        assert!(html.contains("Questionable trees"));
        assert!(!html.contains("http"), "no address outside the page");
        // What the command says is left out stands on the page too.
        let left_out: Vec<&str> = (stdout.lines())
            .filter(|l| !l.starts_with("report:"))
            .filter_map(|l| l.find("NOT ").map(|k| &l[k..]))
            .filter(|l| l.starts_with("NOT ON") || l.starts_with("NOT CHECKED"))
            .collect();
        assert!(left_out.len() >= 2, "{stdout}");
        for l in left_out {
            let plain = l.split(['"', '&', '<', '>', '\'']).next().unwrap();
            assert!(html.contains(plain), "{plain}");
        }
    }
    // For maps: the shapefiles in the line's coordinates; the synthetic
    // line's are invented, so the KML is refused, and why.
    let (zip, kml) = (dir.join("trees.zip"), dir.join("trees.kml"));
    let maps = |flag: &str, file: &std::path::Path| {
        Command::new(env!("CARGO_BIN_EXE_ohl"))
            .args(["lidar", "vegetation"])
            .arg(example("synthetic-line.ohl.json"))
            .args(["--pointcloud", &cloud, "--weather"])
            .arg(example("weather-cases.ohlwc"))
            .args(["--case", "max temperature", "--clearance", "4", flag])
            .arg(file)
            .output()
            .unwrap()
    };
    let out = maps("--shapefile", &zip);
    assert_eq!(
        out.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(std::fs::read(&zip).unwrap().starts_with(b"PK"));
    let out = maps("--kml", &kml);
    let e = String::from_utf8_lossy(&out.stderr).into_owned();
    assert_eq!(out.status.code(), Some(2));
    assert!(
        e.contains("--kml: ") && e.contains("coordinate system"),
        "{e}"
    );
    assert!(!kml.exists());
    // Points are read as far as the distance at the wires' voltage goes
    // (2026-12-25), whatever the search distance: 5 m + 0.04 m/kV is
    // 13.8 m at 220 kV, and the top of the tree 12 m beside the span, 5 m
    // above the wire, 13 m away. It grows in, and with an allowance by
    // voltage of the same size it falls in, as with 13.8 m for every
    // wire. Before, it lay outside the 5 m read and was not looked at.
    let reach = |distance: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
            .args(["lidar", "vegetation"])
            .arg(example("synthetic-line.ohl.json"))
            .args(["--pointcloud", &cloud, "--weather"])
            .arg(example("weather-cases.ohlwc"))
            .args(["--case", "max temperature", "--corridor", "5", "--fall-in"])
            .args(["--clearance", distance, "--fall-allowance", distance])
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{stdout}\n{stderr}");
        let row = stdout
            .lines()
            .find(|l| l.trim_start().starts_with("S1 span 0"))
            .unwrap_or_else(|| panic!("{stdout}"))
            .to_owned();
        (row, stdout)
    };
    let (row, stdout) = reach("{ base = \"5 m\", per_kv = 0.04 }");
    let cols: Vec<&str> = row.split_whitespace().collect();
    assert_eq!((cols[3], cols[4]), ("2", "2"), "{stdout}");
    assert_eq!(row, reach("13.8").0);
    assert!(stdout.contains("(--corridor 5 m)"), "{stdout}");
    assert!(stdout.contains("(clearance 13.80 + "), "{stdout}");
    // A requirement that does not read: refused with the reason.
    let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .args(["lidar", "vegetation"])
        .arg(example("synthetic-line.ohl.json"))
        .args(["--pointcloud", &cloud, "--weather"])
        .arg(example("weather-cases.ohlwc"))
        .args(["--case", "max temperature"])
        .args(["--clearance", "{ by_voltage = [] }"])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        stderr.contains("--clearance") && stderr.contains("by_voltage needs at least one row"),
        "{stderr}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// More vegetation points than are held are read again and checked a batch
/// at a time (2026-12-28): everything said and every file is the same to
/// the letter, but for the times — an invented forest of 9 000 points on
/// and beside S1's first span, over ground with a hole in it, with the
/// unbalanced ice that reads the points a second time.
#[test]
fn points_checked_a_batch_at_a_time_give_the_same() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-danger-batches-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    let line = ohl_line::Line::load(&example("synthetic-line.ohl.json")).unwrap();
    let survey = ohl_terrain::Terrain::load(&example("synthetic-survey.csv")).unwrap();
    let place = |id: &str| {
        line.structures
            .iter()
            .find(|s| s.id == id)
            .unwrap()
            .position
    };
    let (a, b) = (place("T1"), place("T2"));
    let mut points = Vec::new();
    for k in 0..12_000usize {
        let (s, o) = (
            (k * 7919 % 12_007) as f64 / 12_007.0,
            (k * 104_729 % 6_007) as f64 / 6_007.0 * 60.0 - 30.0,
        );
        let (x, y) = (a[0] + s * (b[0] - a[0]), a[1] + s * (b[1] - a[1]) + o);
        let Some(z) = survey.height(x, y) else {
            continue;
        };
        let (class, up) = if k % 4 == 0 {
            (2, 0.0)
        } else {
            (5, (k * 31 % 997) as f64 / 997.0 * 25.0)
        };
        if class == 2 && (0.6..0.75).contains(&s) {
            continue;
        }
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
    let file = dir.join("scan.ohl");
    ohl_pointcloud::Store::open(&file)
        .unwrap()
        .import_points("scan", "", None, 64.0, 0.001, points, &Budget::new())
        .unwrap();
    let files = ["d.csv", "s.csv", "p.csv", "r.html", "z.zip"].map(|n| dir.join(n));
    let run = |more: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
            .args(["lidar", "vegetation"])
            .arg(example("synthetic-line.ohl.json"))
            .args(["--pointcloud", &format!("{}#scan", file.display())])
            .arg("--weather")
            .arg(example("weather-cases.ohlwc"))
            .args(["--case", "high wind", "--case", "glaze ice", "--swing-arc"])
            .args(["--unbalanced-ice", "case", "--fall-in", "--csv"])
            .arg(&files[0])
            .arg("--sites")
            .arg(&files[1])
            .arg("--site-points")
            .arg(&files[2])
            .arg("--report")
            .arg(&files[3])
            .arg("--shapefile")
            .arg(&files[4])
            .args(more)
            .output()
            .unwrap();
        let stdout = String::from_utf8(out.stdout).unwrap();
        // Trees too near: status 1.
        assert_eq!(
            out.status.code(),
            Some(1),
            "{stdout}\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        // Without the times ("12.3ms", "0.42 µs a point") and the work done,
        // which depends on which core takes which points, run by run.
        let time = |w: &str| {
            let w = w.trim_matches(|c| "(),".contains(c));
            w.starts_with(|c: char| c.is_ascii_digit()) && w.ends_with('s')
        };
        let lines = || (stdout.lines()).filter(|l| !l.starts_with("  work: "));
        let words: Vec<String> = lines()
            .map(|l| {
                let l = l.rsplit_once(", ").filter(|l| l.1.contains("µs a point"));
                l.map_or("", |l| l.0).to_owned()
            })
            .zip(lines())
            .flat_map(|(cut, l)| {
                let l = if cut.is_empty() { l } else { &cut };
                (l.split_whitespace().filter(|w| !time(w)).map(str::to_owned))
                    .chain(["\n".to_owned()])
                    .collect::<Vec<_>>()
            })
            .collect();
        (
            words.join(" "),
            files.clone().map(|f| std::fs::read(f).unwrap()),
        )
    };
    let (held, whole) = run(&[]);
    assert!(held.contains("unbalanced ice:"), "{held}");
    assert!(held.contains("questionable: class 5"), "{held}");
    assert!(whole[2].iter().filter(|&&b| b == b'\n').count() > 1000);
    let (batches, written) = run(&["--held-points", "1000"]);
    assert_eq!(held, batches);
    for ((a, b), f) in whole.iter().zip(&written).zip(&files) {
        assert!(a == b, "{}", f.display());
    }
}
