// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The points per class of a large cloud read after the opening: what
//! needs them waits and says so, gives the numbers of a cloud counted at
//! the opening, and nothing is left when the project is closed meanwhile.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::app::{App, Ready};
use crate::cloud_counts::{CountsWait, HOLD};
use crate::lidar_edit::PointsForm;
use crate::lidar_tests::{harness, load, load_sources, project_with_cloud};
use crate::model::Model;

/// The project with a cloud not read at the opening.
fn later(file: &Path) -> Model {
    load_sources(file, None, 1_000_000, Some(100))
}

/// Steps until `done` (60 s at most).
fn until(h: &mut Harness<'_, App>, what: &str, done: &dyn Fn(&mut Ready) -> bool) {
    let t = Instant::now();
    while !done(h.state_mut().ready().unwrap()) {
        assert!(t.elapsed() < Duration::from_secs(60), "{what}");
        h.step();
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Withholds `n` points of class 5 of the project.
fn withhold(file: &Path, n: usize) {
    let mut m = load(file);
    let some: Vec<_> = m
        .points
        .iter()
        .filter(|p| p.1 == 5)
        .take(n)
        .copied()
        .collect();
    let mut f = PointsForm::of(&m, &some).unwrap();
    f.withhold = true;
    let (what, command) = f.command().unwrap();
    m.apply(&what, command).unwrap();
}

/// The vertical clearance check asked for: points of class 5 within 100 m
/// under the wires.
fn ask(h: &mut Harness<'_, App>) {
    let ctx = h.ctx.clone();
    let r = h.state_mut().ready().unwrap();
    r.vertical_clearances.show(&r.model);
    r.vertical_clearances.rules = vec![ohl_clearance::zone::ZoneRule {
        name: "invented 100 m".into(),
        distance: ohl_clearance::rules::Requirement::Fixed(100.0),
        classes: vec![5],
        ground: false,
        ..crate::clearance_zones::first_rule()
    }];
    r.vertical_clearances.start(&mut r.model, &ctx);
}

/// What it found, and its notes on the points withheld.
fn answer(h: &mut Harness<'_, App>) -> (String, Vec<String>) {
    until(h, "the check", &|r| {
        matches!(r.vertical_clearances.result(), (Some(_), false))
    });
    let r = h.state_mut().ready().unwrap();
    let report = r.vertical_clearances.result().0.unwrap().as_ref().unwrap();
    assert!(!report.zone.findings.is_empty(), "findings to compare");
    let notes: Vec<String> = format!("{report:?}")
        .split('"')
        .filter(|s| s.contains("withheld"))
        .map(str::to_owned)
        .collect();
    (format!("{:?}", report.zone.findings), notes)
}

/// A check asked for while the points are being counted does not run: Run
/// is grey with the reason, the status bar says what is read. Once they
/// are counted it gives the findings and the notes on withheld points of a
/// cloud counted at the opening.
#[test]
fn a_check_waits_for_the_points_per_class() {
    let (file, _) = project_with_cloud("counts-check", 40);
    withhold(&file, 25);
    let whole = load(&file);
    let (classes, withheld) = (whole.class_counts.clone(), whole.withheld_counts.clone());
    assert_eq!(withheld.iter().map(|c| c.1).sum::<u64>(), 25);
    let mut h = harness(whole, false);
    h.run();
    ask(&mut h);
    let want = answer(&mut h);
    assert!(!want.1.is_empty(), "the withheld points are said");
    drop(h);

    HOLD.set(true);
    let mut h = harness(later(&file), false);
    h.run_steps(3);
    ask(&mut h);
    h.run_steps(3);
    {
        let r = h.state_mut().ready().unwrap();
        assert_eq!(r.model.counts_wait, Some(CountsWait::Counting));
        assert!(r.model.class_counts.is_empty() && r.model.withheld_counts.is_empty());
        let (said, running) = r.vertical_clearances.result();
        assert!(!running, "not run");
        let said = said.map(|s| s.as_ref().err().cloned());
        assert!(
            said.iter()
                .flatten()
                .all(|s| s.contains("still being counted")),
            "{said:?}"
        );
        // Nothing else is held up: editing, the routes worked on.
        r.model.can_edit().unwrap();
        assert!(crate::cloud_counts::known(&r.model).is_err());
    }
    assert!(
        crate::check_ui::ground_waits(&h.ctx).is_some_and(|w| w.contains("still being counted"))
    );
    h.get_by_label("counting the LiDAR points…");
    assert!(
        h.get_all_by_label("Run")
            .all(|b| b.accesskit_node().is_disabled()),
        "grey"
    );
    HOLD.set(false);
    until(&mut h, "counted", &|r| r.model.counts_wait.is_none());
    {
        let r = h.state_mut().ready().unwrap();
        assert_eq!(r.model.class_counts, classes);
        assert_eq!(r.model.withheld_counts, withheld);
        assert!(!r.cloud_counts.running());
    }
    ask(&mut h);
    assert_eq!(answer(&mut h), want, "the same numbers and notes");
}

/// The windows that list the classes say that they are being counted, not
/// that the cloud has none; the LiDAR menu is not grey on a cloud read by
/// place.
#[test]
fn the_lists_of_the_classes_say_that_they_are_counted() {
    let (file, _) = project_with_cloud("counts-words", 30);
    HOLD.set(true);
    let mut h = harness(later(&file), false);
    crate::lidar_window::LidarWindow::show_clean(h.state_mut().ready().unwrap());
    h.run_steps(3);
    let said = "the LiDAR points are still being counted by class…";
    assert!(h.query_all_by_label(said).count() > 0, "Edit LiDAR points");
    assert!(
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Preview")
            .accesskit_node()
            .is_disabled(),
        "no preview before"
    );
    HOLD.set(false);
    until(&mut h, "counted", &|r| r.model.counts_wait.is_none());
    h.run_steps(2);
    assert_eq!(h.query_all_by_label(said).count(), 0);
}

/// Points changed while they are counted: the counts are those of the file
/// after the change, however the two fall together.
#[test]
fn points_changed_meanwhile_are_counted_again() {
    let (file, _) = project_with_cloud("counts-edit", 40);
    let all = load(&file);
    let some: Vec<_> = all.points.iter().take(30).copied().collect();
    let mut f = PointsForm::of(&all, &some).unwrap();
    drop(all);
    f.withhold = true;
    let (what, command) = f.command().unwrap();
    let mut h = harness(later(&file), false);
    // (Begun, and its answer not taken yet.)
    h.step();
    {
        let r = h.state_mut().ready().unwrap();
        r.model.apply(&what, command).unwrap();
        assert!(
            r.model.counts_wait.is_none() || r.model.class_counts.is_empty(),
            "none made up from the change alone"
        );
    }
    until(&mut h, "counted", &|r| r.model.counts_wait.is_none());
    let want = load(&file);
    let r = h.state_mut().ready().unwrap();
    assert_eq!(r.model.class_counts, want.class_counts);
    assert_eq!(r.model.withheld_counts, want.withheld_counts);
    assert_eq!(want.withheld_counts.iter().map(|c| c.1).sum::<u64>(), 30);
}

/// Whether every connection to the project `file` is closed, `most` waited
/// for it. The last one to close takes the file's `-wal` away; where two
/// close at the same moment each may find the other still there, and the
/// file stays with nobody connected (some 600 of 3 000 pairs closed at once
/// in a trial, each gone after the next connection alone was closed). So a
/// connection of our own is opened and closed: alone, it takes the `-wal`
/// away; beside another one it cannot.
fn let_go(file: &Path, most: Duration) -> bool {
    let wal = PathBuf::from(format!("{}-wal", file.display()));
    let t = Instant::now();
    while wal.exists() {
        if t.elapsed() > most {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
        let own = rusqlite::Connection::open(file).unwrap();
        own.query_row("SELECT COUNT(*) FROM sqlite_master", [], |_| Ok(()))
            .unwrap();
    }
    true
}

/// A connection left open is told from a `-wal` left behind.
#[test]
fn a_connection_left_open_is_seen() {
    let (file, _) = project_with_cloud("counts-left-open", 5);
    let left = ohl_pointcloud::Store::open(&file).unwrap();
    left.clouds().unwrap();
    assert!(!let_go(&file, Duration::from_millis(300)));
    drop(left);
    assert!(let_go(&file, Duration::from_secs(20)));
}

/// A file of an earlier build: its index is made after the opening, once;
/// nothing is written to the project meanwhile, with the reason. Closed at
/// any moment of it, the reading has ended, the file has no other
/// connection left, and it opens again.
#[test]
fn a_project_closed_while_its_points_are_counted_is_let_go() {
    let (file, _) = project_with_cloud("counts-close", 60);
    let without = || {
        rusqlite::Connection::open(&file)
            .unwrap()
            .execute_batch(
                "DROP INDEX IF EXISTS pointcloud_block_place;
                 DROP INDEX IF EXISTS pointcloud_lod_count;",
            )
            .unwrap();
    };
    let has = || {
        ohl_pointcloud::Store::open(&file)
            .unwrap()
            .has_index()
            .unwrap()
    };
    without();
    let mut m = later(&file);
    assert!(!has(), "not at the opening");
    assert_eq!(m.counts_wait, Some(CountsWait::Indexing));
    let why = m.can_edit().unwrap_err();
    assert!(why.contains("index"), "{why}");
    assert!(m.set_working_set(None).is_err());
    drop(m);
    for steps in [0, 1, 2, 5] {
        without();
        let mut h = harness(later(&file), false);
        h.run_steps(steps);
        let t = Instant::now();
        h.state_mut().close();
        assert!(t.elapsed() < Duration::from_secs(5), "{:?}", t.elapsed());
        drop(h);
        // (The reading's thread was waited for; the profile's and the
        // ground's readers, if begun, end by themselves.)
        assert!(
            let_go(&file, Duration::from_secs(20)),
            "{steps} steps: a connection left"
        );
    }
    without();
    let mut h = harness(later(&file), false);
    until(&mut h, "counted", &|r| r.model.counts_wait.is_none());
    let r = h.state_mut().ready().unwrap();
    r.model.can_edit().unwrap();
    assert_eq!(r.model.class_counts, load(&file).class_counts);
    assert!(
        r.model
            .log
            .iter()
            .any(|l| l.contains("index of blocks made"))
    );
    drop(h);
    assert!(has(), "made");
}

/// Points that cannot be counted: every check refused with the reason, in
/// the status bar *Read again*.
#[test]
fn points_that_cannot_be_counted_are_said() {
    let (file, _) = project_with_cloud("counts-failed", 30);
    let mut m = later(&file);
    let cloud = m
        .cloud
        .replace(file.with_file_name("gone.ohl").display().to_string());
    let mut h = harness(m, false);
    until(&mut h, "failed", &|r| {
        matches!(r.model.counts_wait, Some(CountsWait::Failed(_)))
    });
    h.run_steps(2);
    ask(&mut h);
    {
        let r = h.state_mut().ready().unwrap();
        assert!(!r.vertical_clearances.result().1);
        let why = r.model.checks_wait().unwrap();
        assert!(why.contains("could not be counted"), "{why}");
        r.model.cloud = cloud;
    }
    assert!(!file.with_file_name("gone.ohl").exists(), "none made");
    h.get_by_label("Read again").click();
    until(&mut h, "counted", &|r| r.model.counts_wait.is_none());
    ask(&mut h);
    answer(&mut h);
}

/// Withheld points that cannot be read are not none (2026-12-26): a small
/// cloud's, read at the opening, keep every check from running until they
/// are read; a check that reads them itself ends with the reason.
#[test]
fn withheld_points_that_do_not_read_are_said() {
    let (file, _) = project_with_cloud("withheld-unread", 30);
    withhold(&file, 7);
    let spoilt = |yes: bool| {
        let (from, to) = if yes {
            ("class", "gone")
        } else {
            ("gone", "class")
        };
        rusqlite::Connection::open(&file)
            .unwrap()
            .execute_batch(&format!(
                "ALTER TABLE pointcloud_withheld RENAME COLUMN {from} TO {to}"
            ))
            .unwrap();
    };
    // Read by the check itself, on its own thread.
    let model = load(&file);
    assert_eq!(model.withheld_counts, vec![(5, 7)]);
    let mut h = harness(model, false);
    h.run_steps(2);
    spoilt(true);
    {
        let ctx = h.ctx.clone();
        let r = h.state_mut().ready().unwrap();
        r.vegetation.show(0);
        r.vegetation.start(&r.model, &ctx);
    }
    until(&mut h, "the tree check", &|r| {
        matches!(r.vegetation.result(), (Some(_), false))
    });
    {
        let r = h.state_mut().ready().unwrap();
        let e = r.vegetation.result().0.unwrap().as_ref();
        let e = e.expect_err("not checked");
        assert!(e.starts_with("NOT CHECKED: the withheld"), "{e}");
    }
    drop(h);
    // Read at the opening: the project opens, no check runs.
    let mut h = harness(load(&file), false);
    h.run_steps(2);
    ask(&mut h);
    let r = h.state_mut().ready().unwrap();
    assert!(!r.vertical_clearances.result().1);
    let why = r.model.checks_wait().unwrap();
    assert!(
        why.contains("the withheld LiDAR points could not be read"),
        "{why}"
    );
    spoilt(false);
    h.get_by_label("Read again").click();
    until(&mut h, "read", &|r| r.model.counts_wait.is_none());
    ask(&mut h);
    let (_, notes) = answer(&mut h);
    assert!(notes.iter().any(|n| n.contains("7 withheld")), "{notes:?}");
}

/// A class scheme that does not read (2026-12-26): the project opens with
/// the standard classes, no check runs by them; with a scheme chosen they
/// run, and the ground is that of its ground classes.
#[test]
fn a_class_scheme_that_does_not_read_keeps_the_checks_waiting() {
    let (file, _) = project_with_cloud("scheme-unread", 30);
    rusqlite::Connection::open(&file)
        .unwrap()
        .execute("UPDATE pointcloud SET class_scheme = 'no scheme'", [])
        .unwrap();
    let mut h = harness(load(&file), false);
    until(&mut h, "the ground", &|r| {
        r.model.ground.is_some() && !r.lidar_ground.running()
    });
    ask(&mut h);
    let r = h.state_mut().ready().unwrap();
    assert!(!r.vertical_clearances.result().1);
    let why = r.model.checks_wait().unwrap();
    assert!(why.contains("class scheme is not used"), "{why}");
    assert!(why.contains("Class colours"), "{why}");
    // The standard classes chosen, but class 5 the ground instead of 2.
    let mut scheme = ohl_lidar::ClassScheme::asprs();
    for c in &mut scheme.classes {
        c.roles.retain(|r| r != "ground");
        if c.code == 5 {
            c.roles.push("ground".into());
        }
    }
    let chosen = file.with_file_name("chosen.ohlc");
    std::fs::write(&chosen, scheme.to_toml()).unwrap();
    let was = r.model.scheme.codes_with_role("ground");
    let before = r.model.ground.clone().unwrap();
    r.model.use_class_scheme(Some(chosen)).unwrap();
    crate::lidar_edit::scheme_changed(r, &was);
    until(&mut h, "the ground of class 5", &|r| {
        !r.lidar_ground_again
            && !r.lidar_ground.running()
            && r.model
                .ground
                .as_ref()
                .is_some_and(|g| !std::sync::Arc::ptr_eq(g, &before))
    });
    let r = h.state_mut().ready().unwrap();
    assert_eq!(r.model.checks_wait(), None);
    ask(&mut h);
    answer(&mut h);
}

/// The 3D view of a cloud being counted says that its points are coming,
/// and draws them once they are.
#[test]
fn the_3d_view_draws_the_points_once_counted() {
    if ohl_render::headless_device().is_err() {
        return;
    }
    let (file, o) = project_with_cloud("counts-3d", 60);
    HOLD.set(true);
    let mut h = harness(later(&file), true);
    h.state_mut().show_tab(crate::app::Tab::View3d);
    h.step();
    h.state_mut().ready().unwrap().view3d.camera = Some(ohl_render::Camera {
        target: [o[0], o[1], o[2] + 2.0],
        distance: 60.0,
        yaw: 0.3,
        pitch: 1.5,
        fov_y: 0.8,
        exaggeration: 1.0,
        ortho: false,
    });
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(500) {
        h.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    let drawn = |h: &mut Harness<'_, App>| {
        let r = h.state_mut().ready().unwrap();
        r.view3d
            .stream_stats()
            .map_or((0, 1), |s| (s.drawn, s.pending))
    };
    assert_eq!(drawn(&mut h).0, 0);
    HOLD.set(false);
    let t = Instant::now();
    loop {
        h.step();
        let (n, pending) = drawn(&mut h);
        if n > 0 && pending == 0 {
            break;
        }
        assert!(t.elapsed() < Duration::from_secs(30));
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// What the opening of a country with many LiDAR blocks no longer waits
/// for: an invented network of `OHL_BENCH_PYLONS` pylons (12 000) with
/// invented points in 64 m squares around each, `OHL_BENCH_CELLS` squares
/// a side (5: some 600 000 blocks). The opening with the counts read after
/// it, then with them read before the window opens (as until 2026-12-25);
/// on a file with its index of the blocks and on one without. The file
/// goes into the temporary folder and is deleted; `OHL_BENCH_KEEP` names
/// where a copy of it stays.
///
/// ```bash
/// cargo test --profile bench-fast -p ohl-app opening_with_many_lidar_blocks -- --ignored --nocapture
/// ```
#[test]
#[ignore = "benchmark: run optimised with --ignored --nocapture"]
fn opening_with_many_lidar_blocks() {
    use crate::country_bench::{load as load_average, memory};
    let of = |name: &str, default: usize| -> usize {
        ohl_core::env::var(name)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    };
    let (pylons, side) = (of("OHL_BENCH_PYLONS", 12_000), of("OHL_BENCH_CELLS", 5));
    let country = ohl_synth::country(&ohl_synth::Settings {
        pylons,
        ..Default::default()
    })
    .unwrap();
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-many-blocks-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("country.ohl");
    let _ = std::fs::remove_file(&file);
    ohl_synth::project::write_project(&country, &file, "tester").unwrap();
    // The squares, each once; 40 points of class 2 and 40 of class 5 in
    // each (few: the lists of the blocks are what is measured).
    let cells: std::collections::BTreeSet<[i64; 2]> = country
        .line
        .structures
        .iter()
        .flat_map(|s| {
            let at = [0, 1].map(|k| (s.position[k] / 64.0).floor() as i64);
            let half = side as i64 / 2;
            (0..side as i64).flat_map(move |i| {
                (0..side as i64).map(move |j| [at[0] + i - half, at[1] + j - half])
            })
        })
        .collect();
    let points = cells.iter().flat_map(|c| {
        let z = ohl_synth::ground(1, c[0] as f64 * 64.0, c[1] as f64 * 64.0);
        (0..80u32).map(move |k| ohl_lidar::LidarPoint {
            x: c[0] as f64 * 64.0 + 0.5 + f64::from(k * 37 % 63),
            y: c[1] as f64 * 64.0 + 0.5 + f64::from(k * 11 % 63),
            z: z + 0.01 * f64::from(k % 7),
            class: if k % 2 == 0 { 2 } else { 5 },
            intensity: 0,
            return_number: 1,
            number_of_returns: 1,
        })
    });
    let t = Instant::now();
    ohl_pointcloud::Store::open(&file)
        .unwrap()
        .import_points(
            "c",
            "",
            None,
            64.0,
            0.001,
            points,
            &ohl_core::budget::Budget::new(),
        )
        .unwrap();
    println!(
        "{pylons} pylons, {} blocks, {} points, {:.0} MB, imported in {:.0?}",
        cells.len() * 2,
        cells.len() * 80,
        std::fs::metadata(&file).unwrap().len() as f64 / 1e6,
        t.elapsed()
    );
    println!("route {}", country.line.routes[0].id);
    let open = || {
        let t = Instant::now();
        let m = crate::model::load(
            crate::model::Sources {
                file: file.clone(),
                library: Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables")),
                point_budget: 2_000_000,
                view: Some(crate::model::ViewPrefs {
                    work_routes: [country.line.routes[0].id.clone()].into(),
                    ..Default::default()
                }),
                corridor: 60.0,
                ground_later: Some(1_000_000),
                streamed_above: Some(1_000_000),
                ..Default::default()
            },
            &|_| {},
        )
        .unwrap();
        (m, t.elapsed())
    };
    for index in [true, false] {
        println!(
            "the index of the blocks {}",
            if index { "there" } else { "not there" }
        );
        for round in 0..3 {
            for before in [false, true] {
                if !index {
                    rusqlite::Connection::open(&file)
                        .unwrap()
                        .execute_batch(
                            "DROP INDEX IF EXISTS pointcloud_block_place;
                             DROP INDEX IF EXISTS pointcloud_lod_count;",
                        )
                        .unwrap();
                }
                let (mut m, opened) = open();
                if before {
                    let t = Instant::now();
                    m.read_counts_now();
                    println!(
                        "  {round}: counted before the window opens: {:.2} s + {:.2} s = {:.2} s; load {}",
                        opened.as_secs_f64(),
                        t.elapsed().as_secs_f64(),
                        (opened + t.elapsed()).as_secs_f64(),
                        load_average()
                    );
                    continue;
                }
                // The window's frames until they are counted.
                let t = Instant::now();
                crate::perf::enable(true);
                // (One frame: more are drawn while anything moves.)
                let mut h = Harness::builder()
                    .with_size(egui::vec2(1500.0, 950.0))
                    .with_max_steps(1)
                    .build_eframe(|cc| App::with_model(m, cc.wgpu_render_state.clone()));
                let first = t.elapsed();
                let (mut n, mut worst) = (0, Duration::ZERO);
                let mut parts = Vec::new();
                while h.state_mut().ready().unwrap().model.counts_wait.is_some() {
                    let _ = crate::perf::take();
                    let one = Instant::now();
                    h.step();
                    if one.elapsed() > worst {
                        worst = one.elapsed();
                        parts = crate::perf::take();
                    }
                    n += 1;
                    std::thread::sleep(Duration::from_millis(2));
                }
                let counted = t.elapsed();
                println!(
                    "  {round}: counted after it: {:.2} s, the first picture {:.2} s later, the \
                     counts {:.2} s ({n} frames, the slowest {:.0} ms: {}), memory {:.0} MB; \
                     load {}",
                    opened.as_secs_f64(),
                    first.as_secs_f64(),
                    counted.as_secs_f64(),
                    worst.as_secs_f64() * 1e3,
                    parts
                        .iter()
                        .filter(|p| p.1.as_millis() >= 10)
                        .map(|p| format!("{} {}", p.0, p.1.as_millis()))
                        .collect::<Vec<_>>()
                        .join(", "),
                    memory(),
                    load_average()
                );
            }
        }
    }
    // Closed while the index is made.
    rusqlite::Connection::open(&file)
        .unwrap()
        .execute_batch("DROP INDEX pointcloud_block_place; DROP INDEX pointcloud_lod_count;")
        .unwrap();
    let (m, _) = open();
    let mut h = harness(m, false);
    h.step();
    std::thread::sleep(Duration::from_millis(200));
    let t = Instant::now();
    h.state_mut().close();
    println!("closed while the index is made: {:.0?}", t.elapsed());
    drop(h);
    // Kept for the other benchmarks (`OHL_BENCH_FILE`).
    if let Some(to) = ohl_core::env::var_os("OHL_BENCH_KEEP") {
        std::fs::copy(&file, to).unwrap();
    }
    let _ = std::fs::remove_dir_all(&dir);
}
