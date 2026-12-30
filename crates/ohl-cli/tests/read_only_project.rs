// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Commands that only read or compute open a project file read-only
//! (decided 2026-11-15): its bytes and modification time stay as they were
//! and no `-wal` or `-shm` file is made beside it; a command that writes
//! still writes.

use std::ffi::OsStr;
use std::path::Path;

mod common;
use common::{example, ohl_status as ohl};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

fn sidecars(path: &Path) -> Vec<&'static str> {
    ["-wal", "-shm", "-journal"]
        .into_iter()
        .filter(|s| {
            let mut p = path.as_os_str().to_owned();
            p.push(s);
            Path::new(&p).exists()
        })
        .collect()
}

#[test]
fn computing_commands_leave_the_project_file_unchanged() {
    let d = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-cli-read-only-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&d).ok();
    std::fs::create_dir_all(&d).unwrap();
    let project = d.join("p.ohl");
    let (ok, out, err) = ohl(&[
        "project".as_ref(),
        "import".as_ref(),
        example("synthetic-line.ohl.json").as_os_str(),
        "--into".as_ref(),
        project.as_os_str(),
        "--user".as_ref(),
        "ana".as_ref(),
    ]);
    assert!(ok, "{out}\n{err}");
    assert!(sidecars(&project).is_empty(), "{:?}", sidecars(&project));
    let bytes = std::fs::read(&project).unwrap();
    let modified = std::fs::metadata(&project).unwrap().modified().unwrap();
    let csv = d.join("loads.csv");
    let line = d.join("line.ohl.json");
    let weather = example("weather-cases.ohlwc");
    let cases = example("load-cases.ohllc");
    let runs: [Vec<&OsStr>; 4] = [
        vec![
            "line".as_ref(),
            project.as_os_str(),
            "--weather".as_ref(),
            weather.as_os_str(),
            "--load-cases".as_ref(),
            cases.as_os_str(),
            "--loads-csv".as_ref(),
            csv.as_os_str(),
        ],
        vec![
            "project".as_ref(),
            "export".as_ref(),
            project.as_os_str(),
            "--out".as_ref(),
            line.as_os_str(),
        ],
        vec!["project".as_ref(), "log".as_ref(), project.as_os_str()],
        vec!["project".as_ref(), "status".as_ref(), project.as_os_str()],
    ];
    for args in &runs {
        let (ok, out, err) = ohl(args);
        assert!(ok, "{args:?}\n{out}\n{err}");
        assert_eq!(std::fs::read(&project).unwrap(), bytes, "{args:?}");
        assert_eq!(
            std::fs::metadata(&project).unwrap().modified().unwrap(),
            modified,
            "{args:?}"
        );
        assert!(
            sidecars(&project).is_empty(),
            "{args:?}: {:?}",
            sidecars(&project)
        );
    }
    assert!(std::fs::metadata(&csv).unwrap().len() > 0);
    // A writing command writes as before.
    let (ok, out, err) = ohl(&[
        "project".as_ref(),
        "apply".as_ref(),
        project.as_os_str(),
        "--user".as_ref(),
        "ana".as_ref(),
        r#"{"op": "set_wind_factor", "section": "S1", "spans": [1, 2], "factor": 1.3}"#.as_ref(),
    ]);
    assert!(ok, "{out}\n{err}");
    assert_ne!(std::fs::read(&project).unwrap(), bytes);
    std::fs::remove_dir_all(&d).ok();
}

/// `ohl line` reads the points of the project's own cloud (2026-12-30; before,
/// it opened the file to write it): of a file and a folder that cannot be
/// written, of a build before the tables and the index it would have made.
#[cfg(unix)]
#[test]
fn a_line_is_checked_against_a_cloud_that_cannot_be_written() {
    use std::os::unix::fs::PermissionsExt;
    let d = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-cli-read-only-points-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&d).ok();
    let inside = d.join("project");
    std::fs::create_dir_all(&inside).unwrap();
    let project = inside.join("p.ohl");
    let line = example("synthetic-line.ohl.json");
    let into: [&OsStr; 7] = [
        "project".as_ref(),
        "import".as_ref(),
        line.as_os_str(),
        "--into".as_ref(),
        project.as_os_str(),
        "--user".as_ref(),
        "ana".as_ref(),
    ];
    let (ok, out, err) = ohl(&into);
    assert!(ok, "{out}\n{err}");
    // Ground, and trees 12 m high, below the first spans.
    let at = |k: u32| ohl_lidar::LidarPoint {
        x: f64::from(k % 320) * 2.0,
        y: f64::from(k / 320) * 2.0 - 30.0,
        z: 498.0 + if k.is_multiple_of(5) { 12.0 } else { 0.0 },
        class: if k.is_multiple_of(5) { 5 } else { 2 },
        intensity: 0,
        return_number: 1,
        number_of_returns: 1,
    };
    let budget = ohl_core::budget::Budget::new();
    ohl_pointcloud::Store::open(&project)
        .unwrap()
        .import_points("scan", "", None, 64.0, 0.001, (0..9600).map(at), &budget)
        .unwrap();
    let conn = ohl_project_file::open(&project).unwrap();
    conn.execute_batch("DROP TABLE pointcloud_lod; DROP INDEX pointcloud_block_place;")
        .unwrap();
    drop(conn);
    let rules = d.join("r.ohlr");
    std::fs::write(
        &rules,
        "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"test\"\n\n\
         [[rule]]\nname = \"Ground\"\ntarget = \"ground\"\nvertical = \"7 m\"\n\n\
         [[rule]]\nname = \"Trees\"\ntarget = \"points\"\nclasses = [5]\nradial = \"8 m\"\n",
    )
    .unwrap();
    let mode = |p: &Path, mode: u32| {
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    let before = std::fs::read(&project).unwrap();
    let changed = || std::fs::metadata(&project).unwrap().modified().unwrap();
    let time = changed();
    let cloud = format!("{}#scan", project.display());
    let table = d.join("c.csv");
    let mut tables = Vec::new();
    // Held, and a stretch at a time.
    for held in ["1000000", "100"] {
        mode(&project, 0o444);
        mode(&inside, 0o555);
        let (_, out, err) = ohl(&[
            "line".as_ref(),
            project.as_os_str(),
            "--weather".as_ref(),
            example("weather-cases.ohlwc").as_os_str(),
            "--case".as_ref(),
            "everyday".as_ref(),
            "--pointcloud".as_ref(),
            cloud.as_ref(),
            "--rules".as_ref(),
            rules.as_os_str(),
            "--held-points".as_ref(),
            held.as_ref(),
            "--clearance-csv".as_ref(),
            table.as_os_str(),
        ]);
        mode(&inside, 0o755);
        mode(&project, 0o644);
        let rows = std::fs::read_to_string(&table).unwrap_or_else(|e| panic!("{e}: {out}\n{err}"));
        assert!(rows.contains(",Trees,"), "{out}\n{err}");
        std::fs::remove_file(&table).unwrap();
        tables.push(rows);
        assert_eq!(std::fs::read_dir(&inside).unwrap().count(), 1);
        assert!(std::fs::read(&project).unwrap() == before && changed() == time);
    }
    assert_eq!(tables[0], tables[1]);
}
