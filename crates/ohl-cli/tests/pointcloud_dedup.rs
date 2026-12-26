// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl pointcloud dedup` (O41 phase 3, C1): the counts per kind and
//! class printed, `--report-only` changing nothing, the exact copies
//! withheld as one undo step of the project's log (the first imported
//! kept), none found after.

use std::path::{Path, PathBuf};

use ohl_core::budget::Budget;
use ohl_lidar::LidarPoint;

mod common;
use common::{example, ohl, ok};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

const X0: f64 = 2_600_100.0;
const Y0: f64 = 1_200_100.0;

fn point(x: f64, y: f64, z: f64, class: u8, intensity: u16) -> LidarPoint {
    LidarPoint {
        x,
        y,
        z,
        class,
        intensity,
        return_number: 1,
        number_of_returns: 1,
    }
}

/// A project of the example line with a cloud of 20 × 20 points (1 m
/// apart) and, imported after, 2 exact copies (class 2), a class-5 copy
/// of a class-2 point and a point 3 mm from another.
fn project(name: &str) -> (PathBuf, PathBuf) {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-cli-dedup-{name}-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("p.ohl");
    ok(&ohl(&[
        "project".as_ref(),
        "import".as_ref(),
        example("synthetic-line.ohl.json").as_os_str(),
        "--into".as_ref(),
        file.as_os_str(),
        "--user".as_ref(),
        "tester".as_ref(),
    ]));
    let grid: Vec<LidarPoint> = (0..20)
        .flat_map(|i| {
            (0..20).map(move |j| point(X0 + f64::from(i), Y0 + f64::from(j), 400.0, 2, 7))
        })
        .collect();
    let extra = vec![
        point(X0 + 3.0, Y0 + 4.0, 400.0, 2, 900),
        point(X0 + 3.0, Y0 + 4.0, 400.0, 2, 901),
        point(X0 + 5.0, Y0 + 5.0, 400.0, 5, 902),
        point(X0 + 8.0, Y0 + 8.003, 400.0, 2, 903),
    ];
    let mut store = ohl_pointcloud::Store::open(&file).unwrap();
    for pts in [grid, extra] {
        store
            .import_points("scan", "", None, 64.0, 0.001, pts, &Budget::new())
            .unwrap();
    }
    (dir, file)
}

fn dedup(file: &Path, extra: &[&str]) -> String {
    let mut args = vec!["pointcloud", "dedup", file.to_str().unwrap()];
    args.extend_from_slice(extra);
    ok(&ohl(&args))
}

#[test]
fn duplicates_reported_then_withheld_as_one_undo_step() {
    let (_dir, file) = project("cli");
    let out = dedup(&file, &["--report-only"]);
    assert!(out.contains("404 points looked at"), "{out}");
    assert!(
        out.contains("exact duplicates: 2 copies at 1 places (the first imported of each kept)"),
        "{out}"
    );
    assert!(out.contains("same place, another class: 2 points"), "{out}");
    assert!(
        out.contains("near (same class) within 5 mm: 2 points"),
        "{out}"
    );
    assert!(out.contains("nothing withheld (--report-only)"), "{out}");
    assert!(out.contains("3.0 mm"), "a pair to look at: {out}");
    let store = ohl_pointcloud::Store::open(&file).unwrap();
    let cloud = store.cloud(Some("scan")).unwrap();
    assert_eq!(store.withheld(&cloud).unwrap(), 0);
    drop(store);
    // Withheld: logged as one undo step; the first imported kept.
    let out = dedup(&file, &["--user", "tester"]);
    assert!(
        out.contains("withheld 2 exact duplicate LiDAR points"),
        "{out}"
    );
    assert!(out.contains("one undo step"), "{out}");
    let store = ohl_pointcloud::Store::open(&file).unwrap();
    let cloud = store.cloud(Some("scan")).unwrap();
    assert_eq!(store.withheld_counts(&cloud).unwrap(), vec![(2, 2)]);
    let (cx, cy) = ((X0 / 64.0).floor() as i64, (Y0 / 64.0).floor() as i64);
    let mut withheld = store
        .withheld_block_points("scan", &[(cx, cy, 2)])
        .unwrap()
        .concat()
        .into_iter()
        .map(|p| p.intensity)
        .collect::<Vec<_>>();
    withheld.sort_unstable();
    assert_eq!(withheld, vec![900, 901], "the first imported (7) kept");
    drop(store);
    let out = dedup(&file, &[]);
    assert!(out.contains("exact duplicates: 0 copies"), "{out}");
    // The project's undo restores them.
    let mut s = ohl_session::Session::open(&file).unwrap();
    s.undo("tester").unwrap();
    drop(s);
    let store = ohl_pointcloud::Store::open(&file).unwrap();
    let cloud = store.cloud(Some("scan")).unwrap();
    assert_eq!(store.withheld(&cloud).unwrap(), 0);
    assert_eq!(cloud.points, 404);
}

/// A check of the project says how many withheld points of the classes it
/// reads it leaves out, not on the safe side (2026-12-26).
#[test]
fn the_checks_say_the_withheld_points_left_out() {
    const RULES: &str = r#"format = "ohl-clearance-rules"
version = 1
name = "Withheld"

[[rule]]
name = "Bare earth"
target = "points"
classes = [CLASS]
vertical = "5 m"
vertical_band = "2 m"
"#;
    let (dir, file) = project("said");
    let rules = |class: &str| {
        let path = dir.join(format!("class-{class}.ohlr"));
        std::fs::write(&path, RULES.replace("CLASS", class)).unwrap();
        path
    };
    let (two, five) = (rules("2"), rules("5"));
    let spec = file.display().to_string();
    let weather = example("weather-cases.ohlwc");
    let run = |rules: &Path| {
        let of = |args: &[&std::ffi::OsStr]| common::text(&ohl(args));
        let zones = of(&[
            "zones".as_ref(),
            file.as_os_str(),
            "--rules".as_ref(),
            rules.as_os_str(),
            "--weather".as_ref(),
            weather.as_os_str(),
        ]);
        let line = of(&[
            "line".as_ref(),
            file.as_os_str(),
            "--rules".as_ref(),
            rules.as_os_str(),
            "--weather".as_ref(),
            weather.as_os_str(),
            "--pointcloud".as_ref(),
            spec.as_ref(),
        ]);
        [zones, line]
    };
    let said = "NOT ON THE SAFE SIDE: 2 withheld LiDAR point(s)";
    for out in run(&two) {
        assert!(!out.contains("withheld LiDAR"), "none yet: {out}");
    }
    dedup(&file, &["--user", "tester"]);
    for out in run(&two) {
        assert!(out.contains(said), "{out}");
    }
    // Withheld points of another class than the rule's: `ohl zones` reads
    // none of them (`ohl line` makes its ground of class 2).
    let [zones, line] = run(&five);
    assert!(!zones.contains("withheld LiDAR"), "{zones}");
    assert!(line.contains(said), "{line}");
}

/// O41 C5: the cloud exported and imported into itself again — the
/// overlap said before; `--overlap skip-duplicates` adds none of its
/// points, `--overlap replace` withholds the stored ones first.
#[test]
fn a_tile_over_the_cloud_imported_each_way() {
    let (dir, file) = project("overlap");
    let laz = dir.join("again.laz");
    ok(&ohl(&[
        "pointcloud".as_ref(),
        "export".as_ref(),
        file.as_os_str(),
        "--out".as_ref(),
        laz.as_os_str(),
    ]));
    let import = |way: &str| {
        let out = ohl(&[
            "pointcloud".as_ref(),
            "import".as_ref(),
            laz.as_os_str(),
            "--into".as_ref(),
            file.as_os_str(),
            "--name".as_ref(),
            "scan".as_ref(),
            "--overlap".as_ref(),
            way.as_ref(),
        ]);
        let stdout = ok(&out);
        format!("{stdout}\n{}", String::from_utf8_lossy(&out.stderr))
    };
    let out = import("skip-duplicates");
    assert!(
        out.contains("overlap: 404 points of \"scan\" lie in the files' footprints"),
        "{out}"
    );
    // Every exported point is already stored (its own copies too).
    assert!(
        out.contains("skipped 404 points already stored exactly"),
        "{out}"
    );
    assert!(out.contains("cloud now 404 points"), "{out}");
    let out = import("replace");
    assert!(out.contains("withheld 404 stored points"), "{out}");
    assert!(out.contains("cloud now 404 points"), "{out}");
    let store = ohl_pointcloud::Store::open(&file).unwrap();
    let cloud = store.cloud(Some("scan")).unwrap();
    assert_eq!(store.withheld(&cloud).unwrap(), 404);
    drop(store);
    let bad = ohl(&[
        "pointcloud".as_ref(),
        "import".as_ref(),
        laz.as_os_str(),
        "--into".as_ref(),
        file.as_os_str(),
        "--overlap".as_ref(),
        "all".as_ref(),
    ]);
    assert!(!bad.status.success());
}
