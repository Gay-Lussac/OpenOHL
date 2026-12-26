// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The memory for the ground and the LiDAR points of the views (roadmap
//! O52): it changes what is drawn and what is kept, never a number; where
//! the ground of the routes worked on does not fit, nothing is checked
//! without it, and it says why.

use std::time::{Duration, Instant};

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::app::{App, Ready, Tab};
use crate::lidar_edit::PIECE_BYTES;
use crate::lidar_tests::{harness, load_sources, project_with_cloud, project_with_cloud_along};
use crate::memory_limit::{POINTS_LEAST, VIEWS_OF_TEST, ground_most, views};
use crate::model::GroundWait;

fn until(h: &mut Harness<'_, App>, what: &str, done: &dyn Fn(&mut Ready) -> bool) {
    let t = Instant::now();
    while !done(h.state_mut().ready().unwrap()) {
        assert!(t.elapsed() < Duration::from_secs(120), "{what}");
        h.step();
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Sets the limit of this test so that `pieces` of the ground fit.
fn room_for(pieces: usize) {
    VIEWS_OF_TEST.set(Some(0));
    let mut all = pieces as u64 * PIECE_BYTES;
    VIEWS_OF_TEST.set(Some(all));
    while ground_most() < pieces as u64 * PIECE_BYTES {
        all += 1_000_000;
        VIEWS_OF_TEST.set(Some(all));
    }
    assert!(ground_most() < (pieces as u64 + 1) * PIECE_BYTES);
}

/// A check on the ground and on every point near the wires, started.
fn start(h: &mut Harness<'_, App>) {
    let ctx = h.ctx.clone();
    let r = h.state_mut().ready().unwrap();
    let rules = ohl_clearance::RuleSet::parse(
        "[[rule]]\nname = \"ground\"\ntarget = \"ground\"\nvertical = \"100 m\"\n\
         [[rule]]\nname = \"points\"\ntarget = \"points\"\nclasses = [2]\nvertical = \"40 m\"\n",
    )
    .unwrap()
    .rules;
    r.clearances.rules = Some(Ok(rules));
    r.clearances.report = None;
    crate::app::start_clearance_check(&ctx, r);
}

/// What the check says: every finding and note, to the last digit.
fn check(h: &mut Harness<'_, App>) -> String {
    until(h, "nothing waited for", &|r| {
        r.model.checks_wait().is_none()
    });
    start(h);
    until(h, "the check", &|r| r.clearances.report.is_some());
    let r = h.state_mut().ready().unwrap();
    let report = r.clearances.report.as_ref().unwrap().as_ref().unwrap();
    assert!(!report.findings.is_empty());
    format!("{:?} {:?}", report.findings, report.notes)
}

/// The same check at several limits gives the same numbers, to the last
/// bit. One piece less than the routes worked on need: their ground is
/// refused, with the amounts and where the limit is set, and nothing is
/// checked; the limit raised, it is made and the numbers are the same.
#[test]
fn a_check_gives_the_same_numbers_at_any_limit() {
    // (A ground refused counts for the whole process.)
    let name = "memory_limit_tests::a_check_gives_the_same_numbers_at_any_limit";
    if crate::lidar_tests::in_a_process_of_its_own(name) {
        return;
    }
    let file = project_with_cloud_along("memory-limit");
    let open = || harness(load_sources(&file, Some(0), 1_000_000, Some(100)), false);
    VIEWS_OF_TEST.set(Some(u64::MAX / 4));
    let mut h = open();
    let want = check(&mut h);
    let pieces = {
        let r = h.state_mut().ready().unwrap();
        let g = r.model.ground.clone().unwrap();
        let on = r.model.scope_kept();
        let sections = on.as_deref().map(|s| &s.sections);
        let boxes = crate::lidar_edit::span_boxes(&r.model.line, sections);
        g.keys_near(&boxes).len()
    };
    assert!(pieces > 1, "{pieces}");
    drop(h);
    for n in [pieces, pieces + 1, 4 * pieces] {
        room_for(n);
        assert_eq!(check(&mut open()), want, "room for {n} pieces of {pieces}");
    }
    // Too little for the ground of the routes worked on.
    room_for(pieces - 1);
    let mut h = open();
    until(&mut h, "refused", &|r| {
        matches!(r.model.ground_wait, Some(GroundWait::Failed(_))) && r.model.counts_wait.is_none()
    });
    start(&mut h);
    h.run_steps(3);
    {
        let r = h.state_mut().ready().unwrap();
        assert!(!r.clearances.running() && r.clearances.report.is_none());
        let why = r.model.checks_wait().unwrap();
        for said in [
            "pieces of 1 km",
            "GB set for the ground",
            "Calculation options",
        ] {
            assert!(why.contains(said), "{why}");
        }
        assert!(r.model.ground.as_ref().unwrap().pieces().is_empty());
    }
    // More set: made, no new opening.
    room_for(pieces);
    until(&mut h, "made", &|r| r.model.ground_wait.is_none());
    assert_eq!(check(&mut h), want);
    // Less again, the ground there: let go, and said.
    room_for(pieces - 1);
    until(&mut h, "refused again", &|r| {
        matches!(r.model.ground_wait, Some(GroundWait::Failed(_)))
    });
    let r = h.state_mut().ready().unwrap();
    assert!(r.model.ground.as_ref().unwrap().pieces().is_empty());
}

/// The 3D view draws the points that fit beside the ground, at least
/// [`POINTS_LEAST`], and says that they are fewer than set; with room, the
/// budget set decides and nothing is said.
#[test]
fn the_view_says_that_the_memory_makes_its_points_coarser() {
    if ohl_render::headless_device().is_err() {
        return;
    }
    let (file, o) = project_with_cloud("memory-points", 900);
    let mut m = load_sources(&file, None, 1_000_000, Some(100));
    m.points_percent = 100.0;
    let mut h = harness(m, true);
    let limit = |h: &mut Harness<'_, App>, bytes: u64| {
        VIEWS_OF_TEST.set(Some(bytes));
        let t = Instant::now();
        loop {
            h.step();
            let s = h.state_mut().ready().unwrap().view3d.stream_stats();
            if let Some(s) = s.filter(|s| s.pending == 0 && s.drawn > 0) {
                h.step();
                return s;
            }
            assert!(t.elapsed() < Duration::from_secs(60), "{s:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    h.state_mut().lod.points.max_error = 0.1;
    h.state_mut().show_tab(Tab::View3d);
    VIEWS_OF_TEST.set(Some(0));
    h.step();
    h.state_mut().ready().unwrap().view3d.camera = Some(ohl_render::Camera {
        target: o,
        distance: 1_200.0,
        yaw: 0.3,
        pitch: 1.5,
        fov_y: 0.9,
        exaggeration: 1.0,
        ortho: false,
    });
    let few = limit(&mut h, 0);
    assert_eq!(few.memory, Some(POINTS_LEAST), "{few:?}");
    assert!(few.points <= POINTS_LEAST && few.points > 0, "{few:?}");
    assert!(few.cached.1 <= POINTS_LEAST * 3 / 2, "{few:?}");
    // (A look by eye: images into the folder `OHL_SHOTS` names.)
    let shot = |h: &mut Harness<'_, App>, name: &str| {
        if let Some(dir) = ohl_core::env::var_os("OHL_SHOTS") {
            let at = std::path::Path::new(&dir).join(name);
            h.render().unwrap().save(at).unwrap();
        }
    };
    shot(&mut h, "memory-points-3d.png");
    let all = limit(&mut h, u64::MAX / 4);
    assert_eq!((all.memory, all.points), (None, 810_000), "{all:?}");
    // Said where the budget is set, too.
    limit(&mut h, 0);
    h.state_mut().ready().unwrap().open_page = Some((Tab::Lod, None));
    h.run_steps(3);
    h.get_by_label_contains("a coarser share than set");
    h.get_by_label("Memory for the ground and the LiDAR points");
    shot(&mut h, "memory-points-page.png");
}

/// The limit is kept with the application; the default follows the
/// computer and is not written.
#[test]
fn the_default_is_half_of_the_computers_memory() {
    VIEWS_OF_TEST.set(None);
    let has = ohl_core::memory::system_bytes().unwrap_or(8 << 30);
    assert_eq!(views(), has / 2);
}

/// What the views take at several limits, on an invented country: the
/// ground of a route, dense invented points around one tower; one limit
/// (`OHL_BENCH_GB`) for a process of its own, its memory as macOS counts it
/// with the graphics card's.
///
/// ```bash
/// OHL_BENCH_GB=2 cargo test --profile bench-fast -p ohl-app the_views_memory_at_several_limits -- --ignored --nocapture
/// ```
#[test]
#[ignore = "benchmark: run optimised with --ignored --nocapture"]
fn the_views_memory_at_several_limits() {
    use crate::country_bench::{load as load_average, memory};
    if ohl_render::headless_device().is_err() {
        return;
    }
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-memory-limit-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("country.ohl");
    let country = ohl_synth::country(&ohl_synth::Settings {
        pylons: 300,
        ..Default::default()
    })
    .unwrap();
    ohl_synth::project::write_project(&country, &file, "tester").unwrap();
    // 1.5 km × 1.5 km of 16 points/m² around the middle tower of the first
    // route, and the ground, a point per 4 m², along every span.
    let route = country.line.routes[0].id.clone();
    let towers = &country.line.structures;
    let mid = towers[towers.len() / 2].position;
    let corners = (0..6).flat_map(|i| {
        (0..6).map(move |j| {
            [
                mid[0] + 256.0 * (f64::from(i) - 3.0),
                mid[1] + 256.0 * (f64::from(j) - 3.0),
            ]
        })
    });
    let dense = corners.flat_map(|c| ohl_synth::lidar_tile(1, c, 16.0));
    let along = ohl_lidar::Corridor::along_spans(&country.line, 60.0);
    let cells: std::collections::BTreeSet<[i64; 2]> = towers
        .iter()
        .flat_map(|s| {
            let at = [0, 1].map(|k| (s.position[k] / 2.0) as i64);
            (-250..250).flat_map(move |i| (-250..250).map(move |j| [at[0] + i, at[1] + j]))
        })
        .filter(|c| along.contains(c[0] as f64 * 2.0, c[1] as f64 * 2.0))
        .collect();
    let sparse = cells.iter().map(|c| {
        let (x, y) = (c[0] as f64 * 2.0, c[1] as f64 * 2.0);
        ohl_lidar::LidarPoint {
            x,
            y,
            z: ohl_synth::ground(1, x, y),
            class: 2,
            intensity: 0,
            return_number: 1,
            number_of_returns: 1,
        }
    });
    ohl_pointcloud::Store::open(&file)
        .unwrap()
        .import_points(
            "c",
            "",
            None,
            64.0,
            0.001,
            dense.chain(sparse),
            &ohl_core::budget::Budget::new(),
        )
        .unwrap();
    let held = || {
        let out = std::process::Command::new("footprint")
            .arg(std::process::id().to_string())
            .output();
        let said = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
        let said = said.unwrap_or_default();
        let line = said.lines().find(|l| l.contains("Footprint:"));
        line.and_then(|l| l.split("Footprint:").nth(1))
            .map_or(String::new(), |l| l.trim().chars().take(9).collect())
    };
    let set = ohl_core::env::var("OHL_BENCH_GB").ok();
    let set: Option<f64> = set.and_then(|v| v.parse().ok());
    for gb in set.map_or(vec![0.5, 1.0, 2.0, 4.0, 8.0], |g| vec![g]) {
        VIEWS_OF_TEST.set(Some((gb * 1e9) as u64));
        let m = crate::model::load(
            crate::model::Sources {
                file: file.clone(),
                library: Some(
                    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"),
                ),
                point_budget: 1_000_000,
                corridor: 60.0,
                ground_later: Some(1_000),
                streamed_above: Some(1_000),
                view: Some(crate::model::ViewPrefs {
                    work_routes: [route.clone()].into(),
                    ..Default::default()
                }),
                ..Default::default()
            },
            &|_| {},
        )
        .unwrap();
        let (before, held_before) = (memory(), held());
        let mut h = harness(m, true);
        // (A budget of 60 million points: more than there are in view.)
        h.state_mut().lod.points.budget = 60_000_000;
        h.state_mut().lod.points.max_error = 0.2;
        h.state_mut().show_tab(Tab::View3d);
        h.step();
        let t = Instant::now();
        until(&mut h, "the ground", &|r| {
            !matches!(r.model.ground_wait, Some(GroundWait::Making)) && !r.model.counts_pending()
        });
        h.state_mut().ready().unwrap().view3d.camera =
            Some(crate::country_bench::camera(mid, 1_500.0));
        crate::country_bench::settle(&mut h, 200.0);
        let r = h.state_mut().ready().unwrap();
        let s = r.view3d.stream_stats().unwrap();
        let pieces = r.model.ground.as_ref().map_or(0, |g| g.pieces().len());
        println!(
            "{gb} GB: {pieces} pieces of the ground, {:.1} M points drawn of {:.1} M wanted \
             ({:.1} M kept), said {:?}; memory {before:.0} -> {:.0} MB, in all {held_before} \
             -> {} after {:.0?}; {:?}; load {}",
            s.points as f64 / 1e6,
            s.wanted as f64 / 1e6,
            s.cached.1 as f64 / 1e6,
            s.memory,
            memory(),
            held(),
            t.elapsed(),
            r.model.ground_wait,
            load_average()
        );
    }
}
