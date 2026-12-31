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

/// A project with a cloud, a drawing and an orthophoto in a folder of its own,
/// neither of which can be written while a command runs.
#[cfg(unix)]
struct Unwritable {
    dir: std::path::PathBuf,
    project: std::path::PathBuf,
    before: (Vec<u8>, std::time::SystemTime),
}

#[cfg(unix)]
impl Unwritable {
    fn new(name: &str) -> Self {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-cli-read-only-{name}-{}", std::process::id())),
        );
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(dir.join("project")).unwrap();
        let project = dir.join("project/p.ohl");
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
        // (Of a build before the tables and the index that opening it to
        // write would make.)
        ohl_project_file::open(&project)
            .unwrap()
            .execute_batch("DROP TABLE pointcloud_lod; DROP INDEX pointcloud_block_place;")
            .unwrap();
        std::fs::write(
            dir.join("r.ohlr"),
            "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"test\"\n\n\
             [[rule]]\nname = \"Ground\"\ntarget = \"ground\"\nvertical = \"7 m\"\n\n\
             [[rule]]\nname = \"Trees\"\ntarget = \"points\"\nclasses = [5]\nradial = \"8 m\"\n",
        )
        .unwrap();
        let mut made = Self {
            dir,
            project,
            before: (Vec::new(), std::time::SystemTime::UNIX_EPOCH),
        };
        made.before = made.now();
        made
    }

    fn now(&self) -> (Vec<u8>, std::time::SystemTime) {
        let changed = std::fs::metadata(&self.project).unwrap().modified();
        (std::fs::read(&self.project).unwrap(), changed.unwrap())
    }

    fn at(&self, name: &str) -> String {
        self.dir.join(name).display().to_string()
    }

    /// Runs `ohl` with `args` (`P`: the project, `C`: its cloud, `R`: the
    /// rules, `W`: the weather cases, `E/…`: a file of the invented line,
    /// `OUT`: the file `out`, looked for afterwards where one is named); what
    /// it said.
    fn run(&self, args: &str, out: &str) -> String {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path, mode: u32| {
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        let project = self.project.display().to_string();
        let args: Vec<String> = (args.split(' '))
            .map(|a| match a {
                "P" => project.clone(),
                "C" => format!("{project}#scan"),
                "R" => self.at("r.ohlr"),
                "W" => example("weather-cases.ohlwc").display().to_string(),
                "OUT" => self.at(out),
                a => (a.strip_prefix("E/"))
                    .map_or_else(|| a.to_owned(), |e| example(e).display().to_string()),
            })
            .collect();
        let args: Vec<&OsStr> = args.iter().map(OsStr::new).collect();
        let inside = self.project.parent().unwrap();
        mode(&self.project, 0o444);
        mode(inside, 0o555);
        let (_, said, err) = ohl(&args);
        mode(inside, 0o755);
        mode(&self.project, 0o644);
        assert!(!err.contains("error"), "{args:?}: {said}\n{err}");
        assert!(self.dir.join(out).exists(), "{args:?}: {said}\n{err}");
        assert_eq!(std::fs::read_dir(inside).unwrap().count(), 1, "{args:?}");
        assert!(self.now() == self.before, "{args:?}: the project changed");
        said
    }
}

/// `ohl line` reads the points of the project's own cloud (2026-12-30; before,
/// it opened the file to write it): of a file and a folder that cannot be
/// written, of a build before the tables and the index it would have made.
#[cfg(unix)]
#[test]
fn a_line_is_checked_against_a_cloud_that_cannot_be_written() {
    let p = Unwritable::new("points");
    let mut tables = Vec::new();
    // Held, and a stretch at a time.
    for held in ["1000000", "100"] {
        let out = format!("c{held}.csv");
        let said = p.run(
            &format!(
                "line P --weather W --case everyday --pointcloud C --rules R --held-points {held} \
                 --clearance-csv OUT"
            ),
            &out,
        );
        let rows = std::fs::read_to_string(p.at(&out)).unwrap();
        assert!(rows.contains(",Trees,"), "{said}");
        tables.push(rows);
    }
    assert_eq!(tables[0], tables[1]);
}

/// The temperature limits, the zones and the reports made from them as well
/// (2026-12-31).
#[cfg(unix)]
#[test]
fn the_temperature_limits_the_zones_and_the_reports_only_read_the_project() {
    let p = Unwritable::new("reports");
    for held in ["1000000", "100"] {
        let out = format!("t{held}.csv");
        p.run(
            &format!(
                "thermal clearance-limit P --pointcloud C --rules R --held-points {held} --csv OUT"
            ),
            &out,
        );
        let rows = std::fs::read_to_string(p.at(&out)).unwrap();
        assert!(rows.contains(",Trees,"), "{rows}");
    }
    p.run(
        "zones P --cloud C --rules R --weather W --measure radial --csv OUT",
        "z.csv",
    );
    for (kind, more) in [
        ("thermal-limit", "--case everyday"),
        ("wires", "--case everyday"),
        ("clearances", "--case everyday --measure radial"),
    ] {
        let given = "--rules R --weather W --cloud C --html OUT";
        p.run(
            &format!("report {kind} P {given} {more}"),
            &format!("{kind}.html"),
        );
    }
}

/// What looks at the points or writes them elsewhere (2026-12-31; before, it
/// opened the project to write it).
#[cfg(unix)]
#[test]
fn a_look_at_the_points_and_their_export_only_read_the_project() {
    let p = Unwritable::new("look");
    let said = p.run("project tiles P", "");
    assert!(said.contains("  scan: "), "{said}");
    let said = p.run("pointcloud info P", "");
    assert!(said.contains("\"scan\": 9600 points"), "{said}");
    assert!(said.contains("levels of detail: missing"), "{said}");
    let said = p.run("pointcloud dedup P --report-only", "");
    assert!(said.contains("9600 points looked at"), "{said}");
    assert!(said.contains("nothing withheld (--report-only)"), "{said}");
    for out in ["all.las", "all.laz", "all.copc.laz"] {
        let said = p.run("pointcloud export P --out OUT", out);
        assert!(said.contains("9600 points of \"scan\""), "{said}");
    }
}

/// A project without points: `ohl project tiles` made it tables for them.
#[cfg(unix)]
#[test]
fn the_tiles_of_a_project_without_points_leave_it_without() {
    let mut p = Unwritable::new("no-points");
    std::fs::remove_file(&p.project).unwrap();
    let project = p.project.display().to_string();
    let line = example("synthetic-line.ohl.json").display().to_string();
    let import = [
        "project", "import", &line, "--into", &project, "--user", "ana",
    ];
    let (ok, said, err) = ohl(&import.map(OsStr::new));
    assert!(ok, "{said}\n{err}");
    p.before = p.now();
    let said = p.run("project tiles P", "");
    assert!(!said.contains("  points"), "{said}");
    assert_eq!(p.run("pointcloud info P", ""), "");
    // (Nor is a file made that is not there.)
    let none = p.at("none.ohl");
    let (ok, said, err) = ohl(&["pointcloud", "info", &none].map(OsStr::new));
    assert!(!ok && err.contains("error"), "{said}\n{err}");
    assert!(!Path::new(&none).exists());
}

/// The fields over the ground of the project's own points, the spotting and
/// the analyses of the points (2026-12-31).
#[cfg(unix)]
#[test]
fn the_fields_the_spotting_and_the_analyses_of_points_only_read_the_project() {
    let p = Unwritable::new("analyses");
    let said = p.run(
        "electrical electric P --plane --profile T1:T2 --width 20 --step 5 --lidar-ground --csv OUT",
        "e.csv",
    );
    assert!(said.contains("LiDAR ground cells of 1 m"), "{said}");
    let said = p.run(
        "spot P --route main --terrain E/synthetic-survey.csv --types E/Structures \
         --cost E/unit-costs.ohlcost --wire-type acsr-drake-26-7 --tension 20 --clearance 7 \
         --step 20 --max-span 450 --rules R --pointcloud C --report OUT",
        "s.csv",
    );
    assert!(said.contains("Trees"), "{said}");
    let said = p.run(
        "lidar vegetation P --weather W --case everyday --pointcloud C --classes 5 --csv OUT",
        "v.csv",
    );
    assert!(said.contains("1920 vegetation points"), "{said}");
    p.run("lidar classify C --out OUT", "c.las");
    let said = p.run(
        "lidar fit-wires P --pointcloud C --role vegetation --vertical 9 --no-temperature --csv OUT",
        "f.csv",
    );
    assert!(said.contains("fitted "), "{said}");
}

/// A plan's drawings and orthophotos from a project that cannot be written
/// (2026-12-31; before, it was opened to write it), and none from one that
/// keeps none.
#[cfg(unix)]
#[test]
fn the_backgrounds_of_a_plan_are_only_read() {
    let sheets = "drawing P --route main --format svg --page A3 --plan-drawings \
                  --plan-orthophoto --out OUT";
    let mut p = Unwritable::new("sheets");
    let said = p.run(sheets, "none");
    assert!(said.contains("0 drawing(s) under the plan"), "{said}");
    assert!(said.contains("the project has no orthophoto"), "{said}");
    let png = p.dir.join("photo.png");
    image::RgbImage::from_fn(700, 400, |x, y| {
        image::Rgb([(x % 251) as u8, (y % 241) as u8, 90])
    })
    .save(&png)
    .unwrap();
    std::fs::write(p.dir.join("photo.pgw"), "1\n0\n0\n-1\n0\n200\n").unwrap();
    let mut store = ohl_background::Store::open(&p.project).unwrap();
    let survey = ohl_background::Drawing {
        layers: vec![ohl_background::dxf::DrawingLayer {
            name: "survey".into(),
            color: [180, 60, 0],
            off: false,
        }],
        lines: vec![ohl_background::dxf::Polyline {
            layer: 0,
            color: [180, 60, 0],
            points: vec![[0.0, 0.0, 0.0], [640.0, 0.0, 0.0]],
            closed: false,
        }],
        ..Default::default()
    };
    store.put_drawing("survey", "", "", &survey).unwrap();
    let budget = ohl_core::budget::Budget::new();
    store
        .import_image("Ortho", "photo", &png, "", "", None, &budget, |_| {})
        .unwrap();
    drop(store);
    p.before = p.now();
    let said = p.run(sheets, "some");
    assert!(said.contains("1 drawing(s) under the plan"), "{said}");
    let svg = std::fs::read_to_string(p.dir.join("some/main-sheet-01.svg")).unwrap();
    assert!(svg.contains(r#"class="OHL_BACKGROUND_DRAWINGS""#));
    assert!(svg.contains(r#"class="OHL_BACKGROUND_PHOTO""#));
}
