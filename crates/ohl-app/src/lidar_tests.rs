// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! LiDAR points: every point drawn can be clicked (and no other), fast;
//! the Edit tool's window changes a point's coordinates and class as one
//! undoable command, the views and the ground follow; viewers see it
//! read-only.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ohl_render::Camera;

use crate::app::{App, Ready};
use crate::model::{self, LidarPoint, Model, Sources};
use crate::scene::Layer;
use crate::selection::{LidarGroup, LidarPoints, LidarShown, Selection, Snap, Snaps};

fn lidar_only() -> Snaps {
    Snaps([Snap::LidarPoint].into_iter().collect())
}

/// A camera looking straight down at `target` from `distance` m.
fn above(target: [f64; 3], distance: f64) -> Camera {
    Camera {
        target,
        distance,
        yaw: 0.3,
        pitch: 89f64.to_radians(),
        fov_y: 45f64.to_radians(),
        exaggeration: 1.0,
        ortho: false,
    }
}

/// Columns of points: a grid of `n` × `n` points `step` m apart from
/// `(x0, y0)` m off the model's origin, `z` m above it, every 3rd class 5.
fn grid(n: i32, step: f64, x0: f64, y0: f64, z: f64) -> (Vec<[i32; 3]>, Vec<u8>) {
    let mut xyz = Vec::new();
    let mut class = Vec::new();
    for i in 0..n {
        for j in 0..n {
            let mm = |v: f64| (v * 1000.0).round() as i32;
            xyz.push([
                mm(x0 + f64::from(i) * step),
                mm(y0 + f64::from(j) * step),
                mm(z + 0.01 * f64::from((i * 7 + j * 3) % 5)),
            ]);
            class.push(if (i + j) % 3 == 0 { 5 } else { 2 });
        }
    }
    (xyz, class)
}

/// A group's points, classes and the bounds of its runs of
/// [`crate::selection::LIDAR_CELL`] points (as a node read keeps them).
type Part = (Vec<[i32; 3]>, Vec<u8>, Vec<[[f64; 3]; 2]>);

/// Bounds of points (project coordinates).
fn bounds_of(model: &Model, xyz: &[[i32; 3]]) -> [[f64; 3]; 2] {
    let at: Vec<[f64; 3]> = xyz
        .iter()
        .map(|q| crate::selection::lidar_xyz(model, q))
        .collect();
    [
        [0, 1, 2].map(|k| at.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min)),
        [0, 1, 2].map(|k| at.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max)),
    ]
}

/// The grids as drawn groups: with the bounds of their runs (`cells`) or
/// without (each looked at whole within its bounds).
fn parts(model: &Model, grids: Vec<(Vec<[i32; 3]>, Vec<u8>)>, cells: bool) -> Vec<Part> {
    grids
        .into_iter()
        .map(|(xyz, class)| {
            let runs = if cells {
                xyz.chunks(crate::selection::LIDAR_CELL)
                    .map(|run| bounds_of(model, run))
                    .collect()
            } else {
                Vec::new()
            };
            (xyz, class, runs)
        })
        .collect()
}

/// The points drawn, in groups of a grid each (bounds from their points).
fn groups<'a>(model: &Model, parts: &'a [Part]) -> LidarShown<'a> {
    LidarShown::Groups(
        parts
            .iter()
            .map(|(xyz, class, cells)| LidarGroup {
                bounds: Some(bounds_of(model, xyz)),
                points: LidarPoints::Columns(xyz, class),
                cells,
            })
            .collect(),
    )
}

/// Every point of three groups drawn is hit by a click at its projected
/// position; a point loaded but not drawn (thinned out) is not, nor one of
/// a group not drawn.
#[test]
fn every_point_drawn_is_picked_and_no_other() {
    let mut model = crate::bench::synthetic();
    let parts = parts(
        &model,
        vec![
            grid(20, 2.0, -20.0, -20.0, 5.0),
            grid(20, 2.0, 20.0, -20.0, 6.0),
            grid(20, 2.0, -20.0, 20.0, 7.0),
        ],
        false,
    );
    // Loaded but not drawn: between the grid's points.
    let thinned: LidarPoint = ([1000, 1000, 5000], 2);
    *model.points = vec![thinned];
    let size = [1200.0, 900.0];
    let cam = above(
        [
            model.origin[0] + 10.0,
            model.origin[1] + 10.0,
            model.origin[2],
        ],
        90.0,
    );
    let project = cam.projector(size);
    let shown = groups(&model, &parts);
    let snaps = lidar_only();
    let mut hits = 0;
    for (xyz, class, _) in &parts {
        for (q, c) in xyz.iter().zip(class) {
            let (at, _) = project(crate::selection::lidar_xyz(&model, q)).unwrap();
            let (picked, _) =
                crate::selection::pick_shown(&model, 0, &snaps, at, 14.0, &project, &shown);
            assert_eq!(picked, Selection::LidarPoint((*q, *c)), "at {at:?}");
            hits += 1;
        }
    }
    assert_eq!(hits, 1200);
    let (at, _) = project(crate::selection::lidar_xyz(&model, &thinned.0)).unwrap();
    let (picked, _) = crate::selection::pick_shown(&model, 0, &snaps, at, 10.0, &project, &shown);
    assert_ne!(
        picked,
        Selection::LidarPoint(thinned),
        "not drawn: not picked"
    );
    // Nothing drawn (the plan view, the layer hidden): nothing picked.
    let (picked, _) =
        crate::selection::pick_shown(&model, 0, &snaps, at, 10.0, &project, &LidarShown::Nothing);
    assert_eq!(picked, Selection::None);
}

/// Two points on one pixel: the one nearer the eye.
#[test]
fn of_points_on_one_pixel_the_nearer_is_picked() {
    let model = crate::bench::synthetic();
    let size = [1200.0, 900.0];
    let cam = above(model.origin, 50.0);
    let project = cam.projector(size);
    let low: LidarPoint = ([0, 0, 0], 2);
    let (at, _) = project(crate::selection::lidar_xyz(&model, &low.0)).unwrap();
    // 10 m nearer the eye along the ray through it.
    let (_, d) = cam.ray(at, size).unwrap();
    let high: LidarPoint = ([0, 1, 2].map(|k| (-10_000.0 * d[k]).round() as i32), 5);
    let parts = vec![(vec![low.0, high.0], vec![low.1, high.1], Vec::new())];
    let shown = groups(&model, &parts);
    let (on, _) = project(crate::selection::lidar_xyz(&model, &high.0)).unwrap();
    assert!((on[0] - at[0]).hypot(on[1] - at[1]) < 0.5, "{on:?} {at:?}");
    let (picked, _) =
        crate::selection::pick_shown(&model, 0, &lidar_only(), at, 14.0, &project, &shown);
    assert_eq!(picked, Selection::LidarPoint(high));
}

/// A click among 10 million points drawn (100 nodes of 10⁵, twice the
/// default point budget): the nodes away from the click are skipped by
/// their bounds. Under 50 ms in release (`cargo test --release -p
/// ohl-app click_among_ten_million -- --nocapture`); debug builds are
/// slower and only bounded loosely.
#[test]
fn a_click_among_ten_million_points_is_quick() {
    let model = crate::bench::synthetic();
    // 10 × 10 nodes, each 100 m square of 316 × 316 points (~0.32 m).
    let mut grids = Vec::new();
    for a in 0..10 {
        for b in 0..10 {
            grids.push(grid(
                316,
                0.316,
                -500.0 + 100.0 * f64::from(a),
                -500.0 + 100.0 * f64::from(b),
                5.0,
            ));
        }
    }
    let parts = parts(&model, grids, true);
    let total: usize = parts.iter().map(|p| p.0.len()).sum();
    assert!(total >= 9_900_000, "{total}");
    let shown = groups(&model, &parts);
    let size = [1400.0, 900.0];
    let snaps = lidar_only();
    let mut slowest = Duration::ZERO;
    for (k, cam) in [
        above(model.origin, 150.0),
        above(model.origin, 1500.0),
        Camera {
            yaw: 0.7,
            pitch: 15f64.to_radians(),
            ..above(model.origin, 400.0)
        },
    ]
    .iter()
    .enumerate()
    {
        let project = cam.projector(size);
        let at = [700.0, 450.0];
        let t = Instant::now();
        let (picked, _) =
            crate::selection::pick_shown(&model, 0, &snaps, at, 14.0, &project, &shown);
        let took = t.elapsed();
        slowest = slowest.max(took);
        println!("view {k}: click among {total} points drawn: {took:.1?}, {picked:?}");
        assert!(
            matches!(picked, Selection::LidarPoint(_)),
            "a point under the centre"
        );
    }
    let limit = if cfg!(debug_assertions) {
        Duration::from_secs(5)
    } else {
        Duration::from_millis(50)
    };
    assert!(slowest < limit, "slowest click {slowest:.1?}");
}

/// A project of the synthetic line with an invented cloud "c" around the
/// first structure: a grid of `n` × `n` points 1 m apart, 2 m above it,
/// classes 2 (ground) and every 3rd 5.
pub(crate) fn project_with_cloud(name: &str, n: u32) -> (PathBuf, [f64; 3]) {
    let first = crate::tests::synthetic_project(name);
    let file = first.sources.file.clone();
    let o = first.origin;
    drop(first);
    let half = f64::from(n) / 2.0;
    let points = (0..n).flat_map(move |i| {
        (0..n).map(move |j| ohl_lidar::LidarPoint {
            x: (o[0] - half + f64::from(i)).round(),
            y: (o[1] - half + f64::from(j)).round(),
            z: (o[2] + 2.0 + 0.1 * f64::from((i + 2 * j) % 4)).round(),
            class: if (i + j) % 3 == 0 { 5 } else { 2 },
            intensity: (i * n + j) as u16,
            return_number: 1,
            number_of_returns: 1,
        })
    });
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
    (file, o)
}

pub(crate) fn load(file: &Path) -> Model {
    load_with(file, None)
}

/// [`load`], the ground of a cloud of more points than `ground_later` left
/// to be made after the opening.
fn load_with(file: &Path, ground_later: Option<u64>) -> Model {
    load_budget(file, ground_later, 1_000_000)
}

/// [`load_with`] with `budget` points loaded at most.
fn load_budget(file: &Path, ground_later: Option<u64>, budget: usize) -> Model {
    load_sources(file, ground_later, budget, None)
}

/// [`load_budget`], none of a cloud of more points than `streamed_above`
/// read at the opening ([`Sources::streamed_above`]).
pub(crate) fn load_sources(
    file: &Path,
    ground_later: Option<u64>,
    budget: usize,
    streamed_above: Option<u64>,
) -> Model {
    let root = crate::tests::root();
    let ex = root.join("examples/synthetic-line");
    let mut m = model::load(
        Sources {
            file: file.to_path_buf(),
            library: Some(root.join("libraries/cables")),
            weather: Some(ex.join("weather-cases.ohlwc")),
            point_budget: budget,
            corridor: 60.0,
            user: Some("tester".into()),
            ground_later,
            streamed_above,
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap();
    for k in 0..m.cases.len() {
        m.ensure_solved(k);
    }
    m.points_percent = 100.0;
    m
}

/// The cloud's blocks and levels as stored, by what they are.
pub(crate) fn stored(file: &Path) -> Vec<String> {
    let conn = rusqlite::Connection::open(file).unwrap();
    conn.prepare(
        "SELECT cx || ',' || cy || ',' || class || ',' || count || ',' || z0 || ',' ||
                hex(xyz) || ',' || COALESCE(hex(intensity), '-') || ',' ||
                COALESCE(hex(returns), '-') || ',' ||
                COALESCE((SELECT group_concat(level || ':' || count || ':' || z1 || ':' ||
                hex(xyz), ';') FROM pointcloud_lod WHERE block = b.id), '')
         FROM pointcloud_block b ORDER BY cx, cy, class",
    )
    .unwrap()
    .query_map([], |r| r.get(0))
    .unwrap()
    .collect::<Result<Vec<String>, _>>()
    .unwrap()
}

/// The stored point at `at` (m), if any.
pub(crate) fn stored_at(file: &Path, at: [f64; 3]) -> Option<ohl_pointcloud::edit::StoredPoint> {
    ohl_pointcloud::Store::open(file)
        .unwrap()
        .find_point("c", at, None, 0.0005)
        .unwrap()
        .map(|p| p.0)
}

pub(crate) fn harness(model: Model, gpu: bool) -> Harness<'static, App> {
    let mut builder = Harness::builder().with_size(egui::vec2(1400.0, 900.0));
    if gpu {
        builder = builder.wgpu();
    }
    builder.build_eframe(|cc| App::with_model(model, cc.wgpu_render_state.clone()))
}

/// Steps until the cloud streamed into the 3D view is read (10 s at
/// most).
fn streamed(h: &mut Harness<'_, App>) {
    let started = Instant::now();
    loop {
        h.step();
        let s = h.state_mut().ready().unwrap().view3d.stream_stats();
        if s.is_some_and(|s| s.pending == 0 && s.drawn > 0) {
            h.step();
            return;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "{s:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The real 3D view with a project's cloud streamed by node: every point
/// drawn is picked by a click at its place on the screen, quickly; a class
/// hidden is not drawn and not picked.
#[test]
fn every_point_streamed_into_the_3d_view_is_clickable() {
    if ohl_render::headless_device().is_err() {
        assert!(
            ohl_core::env::var_os("OHL_REQUIRE_GPU_TESTS").is_none(),
            "no GPU"
        );
        return;
    }
    let (file, o) = project_with_cloud("lidar-click", 40);
    let mut h = harness(load(&file), true);
    h.state_mut().show_tab(crate::app::Tab::View3d);
    h.step();
    h.state_mut().ready().unwrap().view3d.camera = Some(above([o[0], o[1], o[2] + 2.0], 45.0));
    streamed(&mut h);
    let r = h.state_mut().ready().unwrap();
    let visible: HashSet<Layer> = r.visible.clone();
    let drawn = r.view3d.drawn_lidar(&r.model, &visible);
    assert_eq!(drawn.len(), 1600, "every point drawn (100 %)");
    let cam = r.view3d.camera.unwrap();
    let rect = r.view3d.rect.unwrap();
    let size = [f64::from(rect.width()), f64::from(rect.height())];
    let project = cam.projector(size);
    let snaps = lidar_only();
    let (mut tried, mut slowest) = (0, Duration::ZERO);
    for p in &drawn {
        let Some((at, _)) = project(crate::selection::lidar_xyz(&r.model, &p.0)) else {
            continue;
        };
        if at[0] < 0.0 || at[1] < 0.0 || at[0] > size[0] || at[1] > size[1] {
            continue;
        }
        let t = Instant::now();
        let (picked, _) = r
            .view3d
            .pick(&cam, size, &r.model, 0, &snaps, &visible, at, 14.0);
        slowest = slowest.max(t.elapsed());
        assert_eq!(picked, Selection::LidarPoint(*p));
        tried += 1;
    }
    assert!(tried > 1000, "{tried} points on the screen");
    println!("{tried} points clicked, slowest {slowest:.1?}");
    // Class 5 hidden: read again without it; its points are not picked.
    let hidden = *drawn.iter().find(|p| p.1 == 5).unwrap();
    r.model.hidden_classes.insert(5);
    streamed(&mut h);
    let r = h.state_mut().ready().unwrap();
    let now = r.view3d.drawn_lidar(&r.model, &visible);
    assert!(now.iter().all(|p| p.1 != 5) && !now.is_empty());
    let (at, _) = project(crate::selection::lidar_xyz(&r.model, &hidden.0)).unwrap();
    let (picked, _) = r
        .view3d
        .pick(&cam, size, &r.model, 0, &snaps, &visible, at, 10.0);
    assert_ne!(picked, Selection::LidarPoint(hidden));
    // The layer hidden: nothing.
    let mut none = visible.clone();
    none.remove(&Layer::Points);
    let (picked, _) = r
        .view3d
        .pick(&cam, size, &r.model, 0, &snaps, &none, at, 14.0);
    assert_eq!(picked, Selection::None);
}

/// The ground's pieces far from the routes worked on and from what the
/// profile shows let go beyond the budget (decided 2026-12-20): those near
/// either kept, the others read again from the folder of pieces made
/// before when asked about (none made anew), the whole the same points and
/// triangles to the last bit; within the budget, none let go.
#[test]
fn pieces_let_go_are_read_again_to_the_last_bit() {
    let (file, _) = project_with_cloud("lidar-let-go", 30);
    let spec = file.display().to_string();
    let line = load(&file).line.clone();
    let folder = file.parent().unwrap().join("grounds");
    let corridor = ohl_lidar::Corridor::along_spans(&line, 60.0);
    let maker = || {
        let source = ohl_pointcloud::open_source(&spec).unwrap();
        ohl_io::ground_pieces::Maker::new(
            source.as_ref(),
            &corridor,
            &[2],
            (Some(1.0), 50.0),
            Some(&folder),
        )
        .unwrap()
        .unwrap()
    };
    let plain = maker().ground(&|| true).unwrap().unwrap();
    let make = std::sync::Arc::new(maker());
    let ground = std::sync::Arc::new(ohl_terrain::Terrain::asked(
        make.pieces(),
        50.0,
        make.clone(),
        Vec::new(),
    ));
    let keys: Vec<_> = plain.pieces().iter().map(|p| p.key).collect();
    assert!(keys.len() > 2, "{keys:?}");
    ground.prepare(&keys, &|| true).unwrap();
    assert_eq!(make.counts(), (0, keys.len()), "all taken from the folder");
    let near = &keys[..1];
    let same = crate::lidar_edit::far_pieces_let_go(ground.clone(), near, &[], u64::MAX);
    assert!(std::sync::Arc::ptr_eq(&same, &ground), "within the budget");
    // (One more kept where the profile shows the ground.)
    let shown = crate::lidar_edit::far_pieces_let_go(ground.clone(), near, &keys[1..2], 0);
    assert_eq!(
        shown.pieces().iter().map(|p| p.key).collect::<Vec<_>>(),
        &keys[..2]
    );
    assert!(std::sync::Arc::ptr_eq(
        &shown.pieces()[1],
        &ground.pieces()[1]
    ));
    let some = crate::lidar_edit::far_pieces_let_go(ground.clone(), near, &[], 0);
    assert!(!std::sync::Arc::ptr_eq(&some, &ground));
    // The same ground: the clearances worked out on it are not stale (code
    // review 2026-12-20, M3).
    assert!(some.same_ground(&ground) && !some.same_ground(&plain));
    assert_eq!(
        some.pieces().iter().map(|p| p.key).collect::<Vec<_>>(),
        near
    );
    // (The near one kept: the same piece.)
    assert!(std::sync::Arc::ptr_eq(
        &some.pieces()[0],
        &ground.pieces()[0]
    ));
    assert_eq!(some.points(), plain.points());
    assert_eq!(some.triangles(), plain.triangles());
    assert_eq!(some.pieces().len(), keys.len());
    assert_eq!(
        make.counts(),
        (0, 2 * keys.len() - 1),
        "read again from the folder, none made anew"
    );
    // A ground check on a ground with its far pieces let go: the same
    // findings, to the last digit, as on the whole ground.
    let check = |g: std::sync::Arc<ohl_terrain::Terrain>| {
        let mut m = load(&file);
        m.ground = Some(g);
        let mut h = harness(m, false);
        h.run_steps(3);
        let until = |h: &mut Harness<'_, App>, what: &str, done: &dyn Fn(&mut Ready) -> bool| {
            let t = Instant::now();
            while !done(h.state_mut().ready().unwrap()) {
                assert!(t.elapsed() < Duration::from_secs(120), "{what}");
                h.step();
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        until(&mut h, "the ground", &|r| r.model.ground_waits().is_none());
        let ctx = h.ctx.clone();
        let r = h.state_mut().ready().unwrap();
        r.clearances.rules = Some(Ok(ohl_clearance::RuleSet::ground(100.0).rules));
        r.clearances.report = None;
        crate::app::start_clearance_check(&ctx, r);
        until(&mut h, "the check", &|r| r.clearances.report.is_some());
        let r = h.state_mut().ready().unwrap();
        let report = r.clearances.report.as_ref().unwrap().as_ref().unwrap();
        assert!(!report.findings.is_empty());
        format!("{:?}", report.findings)
    };
    let let_go = crate::lidar_edit::far_pieces_let_go(ground.clone(), near, &[], 0);
    assert_eq!(let_go.pieces().len(), 1);
    assert_eq!(check(let_go), check(std::sync::Arc::new(plain)));
}

/// Other routes worked on beyond the budget (2026-12-21): the pieces far
/// from them let go first, the ground without them handed over before
/// those near them are made; then those made, the same to the last bit
/// as the whole ground. Within the budget, nothing handed over first.
#[test]
fn far_pieces_are_let_go_before_those_near_are_made() {
    let (file, _) = project_with_cloud("lidar-let-go-first", 30);
    let spec = file.display().to_string();
    let line = load(&file).line.clone();
    let folder = file.parent().unwrap().join("grounds");
    let corridor = ohl_lidar::Corridor::along_spans(&line, 60.0);
    let maker = || {
        let source = ohl_pointcloud::open_source(&spec).unwrap();
        ohl_io::ground_pieces::Maker::new(
            source.as_ref(),
            &corridor,
            &[2],
            (Some(1.0), 50.0),
            Some(&folder),
        )
        .unwrap()
        .unwrap()
    };
    let plain = maker().ground(&|| true).unwrap().unwrap();
    let keys: Vec<_> = plain.pieces().iter().map(|p| p.key).collect();
    assert!(keys.len() > 3, "{keys:?}");
    let asked = |there: &[ohl_terrain::pieces::Key]| {
        let make = std::sync::Arc::new(maker());
        let g = std::sync::Arc::new(ohl_terrain::Terrain::asked(
            make.pieces(),
            50.0,
            make,
            Vec::new(),
        ));
        g.prepare(there, &|| true).unwrap();
        g
    };
    // The routes now worked on: near the last piece; the first two there.
    let side = ohl_terrain::pieces::SIDE;
    let last = keys[keys.len() - 1];
    let middle = [0, 1].map(|k| (if k == 0 { last.0 } else { last.1 } as f64 + 0.5) * side);
    let boxes = vec![(middle, middle)];
    let ground = asked(&keys[..2]);
    let near = ground.keys_near(&boxes);
    assert!(!near.contains(&keys[0]), "{near:?}");
    // (What is there when it is handed over: the same ground is made on
    // after it.)
    let firsts = std::cell::RefCell::new(Vec::new());
    let send = |m: crate::lidar_edit::GroundMade| {
        let w = m.tiles.as_ref().unwrap().whole.clone();
        let there: Vec<_> = w.pieces().iter().map(|p| p.key).collect();
        firsts.borrow_mut().push((w, there));
    };
    let made = crate::lidar_edit::ground_there(
        ground.clone(),
        &boxes,
        &[],
        Default::default(),
        crate::lidar_edit::Room {
            most: u64::MAX,
            kept: 0,
        },
        Some(&send),
        &Default::default(),
    )
    .unwrap();
    let firsts = firsts.into_inner();
    assert_eq!(firsts.len(), 1);
    let (first, there_first) = firsts[0].clone();
    // Only what was there and is near kept, nothing made yet.
    let kept: Vec<_> = keys[..2]
        .iter()
        .filter(|k| near.contains(k))
        .copied()
        .collect();
    assert_eq!(there_first, kept);
    assert!(first.same_ground(&ground));
    // Then those near made: the same as on the whole ground, to the bit.
    let whole = made.tiles.unwrap().whole.clone();
    assert!(std::sync::Arc::ptr_eq(&whole, &first) || whole.same_ground(&first));
    let there: Vec<_> = whole.pieces().iter().map(|p| p.key).collect();
    assert_eq!(there, near);
    for p in whole.pieces() {
        let q = plain.pieces().into_iter().find(|q| q.key == p.key).unwrap();
        assert!(*p == *q, "{:?}", p.key);
    }
    // Within the budget: none handed over first, every piece kept.
    let ground = asked(&keys[..2]);
    let firsts = std::cell::RefCell::new(0);
    let send = |_| *firsts.borrow_mut() += 1;
    let made = crate::lidar_edit::ground_there(
        ground,
        &boxes,
        &[],
        Default::default(),
        crate::lidar_edit::Room {
            most: u64::MAX,
            kept: u64::MAX,
        },
        Some(&send),
        &Default::default(),
    )
    .unwrap();
    assert_eq!(firsts.into_inner(), 0);
    let there = made.tiles.unwrap().whole.pieces().len();
    assert_eq!(
        there,
        keys[..2]
            .iter()
            .chain(&near)
            .collect::<std::collections::BTreeSet<_>>()
            .len()
    );
}

/// The ground of a cloud's points taken from the folder of pieces made
/// before: the same points and triangles to the last bit, and those of the
/// ground made at once; a damaged piece made again; a point raised: the
/// pieces near it made again, no other.
#[test]
fn a_ground_made_before_is_taken_to_the_last_bit() {
    let (file, _) = project_with_cloud("lidar-kept-ground", 30);
    let spec = file.display().to_string();
    let line = load(&file).line.clone();
    let folder = file.parent().unwrap().join("grounds");
    let corridor = ohl_lidar::Corridor::along_spans(&line, 60.0);
    // The ground, its pieces made and its pieces taken.
    let made = |kept: Option<&std::path::Path>| {
        let source = ohl_pointcloud::open_source(&spec).unwrap();
        let maker = ohl_io::ground_pieces::Maker::new(
            source.as_ref(),
            &corridor,
            &[2],
            (Some(1.0), 50.0),
            kept,
        )
        .unwrap()
        .unwrap();
        let g = maker.ground(&|| true).unwrap().unwrap();
        (g, maker.counts())
    };
    let files = || -> Vec<_> {
        std::fs::read_dir(&folder)
            .map(|d| d.map(|e| e.unwrap().path()).collect())
            .unwrap_or_default()
    };
    let (plain, counts) = made(None);
    let all = plain.pieces().len();
    assert!(all > 1 && counts == (all, 0), "{counts:?}");
    assert!(files().is_empty(), "no folder given: nothing kept");
    let mut cells = ohl_lidar::LowestPerCell::new(Some(1.0));
    ohl_pointcloud::open_source(&spec)
        .unwrap()
        .visit(
            Some(&corridor),
            Some(&[2]),
            &Default::default(),
            &mut |x, y, z, _| cells.add(x, y, z),
        )
        .unwrap();
    let same = |g: &ohl_terrain::Terrain| {
        assert_eq!(g.points(), plain.points());
        assert_eq!(g.triangles(), plain.triangles());
    };
    same(&cells.terrain(Some(50.0)).unwrap());
    let (first, counts) = made(Some(&folder));
    assert_eq!(counts, (all, 0));
    assert_eq!(files().len(), all);
    same(&first);
    let (again, counts) = made(Some(&folder));
    assert_eq!(counts, (0, all), "taken");
    same(&again);
    // One damaged: made again.
    let one = &files()[0];
    let mut bytes = std::fs::read(one).unwrap();
    let at = bytes.len() / 2;
    bytes[at] ^= 1;
    std::fs::write(one, bytes).unwrap();
    let (again, counts) = made(Some(&folder));
    assert_eq!(counts, (1, all - 1), "damaged");
    same(&again);
    // A ground point lowered: its own piece made again, and those beside it
    // that reach it.
    let store = ohl_pointcloud::Store::open(&file).unwrap();
    let cloud = store.cloud(None).unwrap();
    let p = *plain
        .points()
        .iter()
        .max_by(|a, b| a[0].total_cmp(&b[0]))
        .unwrap();
    let (from, i) = store
        .find_point(&cloud.name, p, Some(2), 0.01)
        .unwrap()
        .unwrap();
    let mut to = from;
    to.xyz[2] -= 1000;
    drop(store);
    ohl_pointcloud::Store::open(&file)
        .unwrap()
        .change_points(
            &cloud.name,
            &[ohl_pointcloud::edit::PointChange {
                from,
                from_index: Some(i),
                to,
                to_index: None,
            }],
        )
        .unwrap();
    let (lower, (new, taken)) = made(Some(&folder));
    // (A cloud of 30 m by 30 m: every piece whose border reaches it is
    // made again.)
    let reaching = plain
        .pieces()
        .iter()
        .filter(|a| {
            let (lo, hi) = ohl_terrain::pieces::reach(a.key, 50.0);
            (0..2).all(|k| p[k] >= lo[k] && p[k] <= hi[k])
        })
        .count();
    assert!(
        new >= reaching.max(1) && new + taken == all,
        "{new} {taken} {reaching}"
    );
    assert_ne!(lower.points(), plain.points());
    for (a, b) in lower.pieces().iter().zip(plain.pieces()) {
        let (lo, hi) = ohl_terrain::pieces::reach(a.key, 50.0 + 64.0 / 1.2);
        let near = (0..2).all(|k| p[k] >= lo[k] && p[k] <= hi[k]);
        assert!(
            near || **a == *b,
            "{:?}: far from the point, the same",
            a.key
        );
    }
}

/// The way from points to the ground, as [`ohl_io::ground_file::METHOD`]
/// names it: another point, triangle or order here is another method (the
/// grounds kept on this computer are taken by it). When this fails, raise
/// METHOD and put the new fingerprint here.
#[test]
fn the_ground_of_fixed_points_is_that_of_its_method() {
    let mut ground = ohl_lidar::LowestPerCell::new(Some(1.0));
    // Points of a pattern without a regular grid, several per cell.
    for k in 0..40_000u64 {
        let of = |m: u64, n: u64| (k * m + k * k % 97) % n;
        let (x, y) = (
            2_600_000.0 + of(7_919, 120_000) as f64 / 1000.0,
            1_200_000.0 + of(104_729, 90_000) as f64 / 1000.0,
        );
        ground.add(x, y, 500.0 + of(31, 4_000) as f64 / 1000.0);
    }
    let g = ground.terrain(Some(50.0)).unwrap();
    let mut h = ohl_line::reference::StableHash::default();
    for v in g.points().as_flattened() {
        h.bytes(&v.to_le_bytes());
    }
    for v in g.triangles().as_flattened() {
        h.bytes(&v.to_le_bytes());
    }
    assert_eq!(
        (ohl_io::ground_file::METHOD, h.hex().as_str()),
        (2, "787010745cf4e81c5d525c2ef6413609"),
        "{} points, {} triangles",
        g.num_points(),
        g.num_triangles()
    );
    // A regular grid across the border of two pieces, its heights with
    // many ties (four points on one circle in every cell: `joined`), and
    // one piece of it made alone, its points beyond its border asked
    // (`Elsewhere`): the same piece, and the method's (code review
    // 2026-12-20, C4: the pin did not reach either).
    let mut grid = ohl_lidar::LowestPerCell::new(Some(1.0));
    for i in 0..300u32 {
        for j in 0..100u32 {
            let z = 500.0 + f64::from((i * 7 + j * 13) % 50) / 10.0;
            grid.add(2_600_800.5 + f64::from(i), 1_200_000.5 + f64::from(j), z);
        }
    }
    let g = grid.terrain(Some(50.0)).unwrap();
    // (The piece beyond the border at 2 600 960 m, its points on both
    // sides of it.)
    let beyond = ohl_terrain::pieces::key_of(2_600_961.0, 1_200_050.0);
    assert_ne!(
        beyond,
        ohl_terrain::pieces::key_of(2_600_959.0, 1_200_050.0)
    );
    struct All(Vec<[f64; 3]>);
    impl ohl_terrain::pieces::Elsewhere for All {
        fn near(
            &mut self,
            _: &ohl_terrain::pieces::Circle,
            visit: &mut dyn FnMut([f64; 3]) -> bool,
        ) -> Result<(), String> {
            // (Every point: more than within the circle do no harm.)
            for p in &self.0 {
                if !visit(*p) {
                    break;
                }
            }
            Ok(())
        }
    }
    let all = g.points().to_vec();
    let whole = g.pieces().into_iter().find(|p| p.key == beyond).unwrap();
    assert!(whole.own() > 0 && whole.own() < whole.points().len());
    let alone = ohl_terrain::pieces::make(whole.key, all.clone(), 50.0, &mut All(all)).unwrap();
    assert!(
        alone == *whole,
        "a piece made alone is the one of the whole"
    );
    let mut h = ohl_line::reference::StableHash::default();
    for v in g.points().as_flattened() {
        h.bytes(&v.to_le_bytes());
    }
    for v in g.triangles().as_flattened() {
        h.bytes(&v.to_le_bytes());
    }
    for v in alone.points().as_flattened() {
        h.bytes(&v.to_le_bytes());
    }
    for v in alone.triangles().as_flattened() {
        h.bytes(&v.to_le_bytes());
    }
    assert_eq!(
        (ohl_io::ground_file::METHOD, h.hex().as_str()),
        (2, "ae61c9fa50633ef27515ab6d1de5f5fb"),
        "{} points, {} triangles",
        g.num_points(),
        g.num_triangles()
    );
}

/// LiDAR ground points beside every span of the synthetic project.
pub(crate) fn project_with_cloud_along(name: &str) -> PathBuf {
    let first = crate::tests::synthetic_project(name);
    let file = first.sources.file.clone();
    let along = ohl_lidar::Corridor::along_spans(&first.line, 30.0);
    let at: Vec<[f64; 3]> = first.line.structures.iter().map(|s| s.position).collect();
    drop(first);
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for p in &at {
        for k in 0..2 {
            lo[k] = lo[k].min(p[k] - 40.0);
            hi[k] = hi[k].max(p[k] + 40.0);
        }
    }
    let steps = |k: usize| ((hi[k] - lo[k]) / 4.0) as u32;
    let mut points = Vec::new();
    for i in 0..steps(0) {
        for j in 0..steps(1) {
            let (x, y) = (
                (lo[0] + 4.0 * f64::from(i)).round(),
                (lo[1] + 4.0 * f64::from(j)).round(),
            );
            if along.contains(x, y) {
                points.push(ohl_lidar::LidarPoint {
                    x,
                    y,
                    z: at[0][2] + 3.0 * (x / 90.0).sin() + 2.0 * (y / 70.0).cos(),
                    class: 2,
                    intensity: 0,
                    return_number: 1,
                    number_of_returns: 1,
                });
            }
        }
    }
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
    file
}

/// The ground of a large cloud is made near the routes worked on, and near
/// others when they are worked on: what needs it waits for its pieces. A
/// check gives the same numbers, to the last digit, as with the whole
/// ground made at the opening — whichever routes were worked on before,
/// whatever the camera looked at.
#[test]
fn a_check_waits_for_its_own_pieces_of_the_ground() {
    use std::collections::BTreeSet;
    let file = project_with_cloud_along("lidar-ground-pieces");
    let routes = |r: &[&str]| -> BTreeSet<String> { r.iter().map(|r| (*r).to_owned()).collect() };
    let main = {
        let m = load(&file);
        let r = m.line.routes.iter().find(|r| r.id != "branch").unwrap();
        r.id.clone()
    };
    let until = |h: &mut Harness<'_, App>, what: &str, done: &dyn Fn(&mut Ready) -> bool| {
        let t = Instant::now();
        while !done(h.state_mut().ready().unwrap()) {
            assert!(t.elapsed() < Duration::from_secs(120), "{what}");
            h.step();
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let check = |h: &mut Harness<'_, App>| {
        until(h, "the ground", &|r| r.model.ground_waits().is_none());
        let ctx = h.ctx.clone();
        let r = h.state_mut().ready().unwrap();
        r.clearances.rules = Some(Ok(ohl_clearance::RuleSet::ground(100.0).rules));
        r.clearances.report = None;
        crate::app::start_clearance_check(&ctx, r);
        until(h, "the check", &|r| r.clearances.report.is_some());
        let r = h.state_mut().ready().unwrap();
        let report = r.clearances.report.as_ref().unwrap().as_ref().unwrap();
        assert!(!report.findings.is_empty());
        format!("{:?}", report.findings)
    };
    let there = |h: &mut Harness<'_, App>| {
        let g = h.state_mut().ready().unwrap().model.ground.clone().unwrap();
        (g.pieces().len(), g.num_parts())
    };
    // With the whole ground: the numbers to have.
    let want = |on: &[&str]| {
        let mut m = load(&file);
        assert!(!m.ground.as_ref().unwrap().is_part());
        m.set_work_routes(routes(on));
        let mut h = harness(m, false);
        h.run_steps(3);
        check(&mut h)
    };
    let (of_branch, of_main) = (want(&["branch"]), want(&[&main]));
    // One after the other, in both orders, the camera elsewhere each time.
    for (k, order) in [["branch", &main], [&main, "branch"]]
        .into_iter()
        .enumerate()
    {
        let mut m = load_with(&file, Some(0));
        assert!(m.ground.is_none());
        m.set_work_routes(routes(&order[..1]));
        let mut h = harness(m, false);
        h.step();
        for (i, on) in order.iter().enumerate() {
            let r = h.state_mut().ready().unwrap();
            if i > 0 {
                r.model.set_work_routes(routes(&[on]));
                h.step();
            }
            let r = h.state_mut().ready().unwrap();
            if let Some(c) = &mut r.view3d.camera {
                c.target[0] += 400.0 * (k + i) as f64;
            }
            // Before the check: the pieces near the routes worked on.
            until(&mut h, "the ground", &|r| r.model.ground_waits().is_none());
            // Those near the spans of the routes worked on are there (on
            // this small line they are all of them).
            let r = h.state_mut().ready().unwrap();
            let g = r.model.ground.clone().unwrap();
            let scope = r.model.scope_kept();
            let boxes =
                crate::lidar_edit::span_boxes(&r.model.line, scope.as_deref().map(|s| &s.sections));
            let near = g.keys_near(&boxes);
            assert!(!near.is_empty() && g.missing(&near).is_empty());
            let (n, all) = there(&mut h);
            println!(
                "{order:?} {on}: {n} of {all} pieces before the check, {} near",
                near.len()
            );
            let got = check(&mut h);
            assert_eq!(
                got,
                if *on == "branch" {
                    &of_branch
                } else {
                    &of_main
                }[..]
            );
            let (n, all) = there(&mut h);
            println!("{order:?} {on}: {n} of {all} pieces after it");
        }
    }
}

/// A cloud loaded thinned: the profile draws the points near the line read
/// from the cloud by place, all of them where they are few: the very
/// points of a project with every point loaded; it says so while they are
/// read.
#[test]
fn the_profile_reads_its_points_by_place() {
    let (file, _) = project_with_cloud("lidar-by-place", 400);
    let drawn = |m: Model| {
        let mut h = harness(m, false);
        let t = Instant::now();
        loop {
            h.step();
            let r = h.state_mut().ready().unwrap();
            let (threads, said) = r.profile.placed_threads;
            if let Some((_, b)) = &r.profile.drawing
                && r.profile.points_note.is_none()
                && !b.lidar.is_empty()
            {
                let mut l: Vec<_> = b.lidar.iter().map(|p| (p.2, p.1)).collect();
                l.sort_unstable();
                // The line drawn: kept when the points came (2026-12-18),
                // the same.
                let line = format!("{:?} {:?}", b.drawing.wires, b.drawing.structures);
                return (l, (threads, said), line, r.profile.made_kept);
            }
            assert!(t.elapsed() < Duration::from_secs(60));
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let all = load(&file);
    assert!(all.points_by_place().is_none());
    let thin = load_budget(&file, None, 5_000);
    assert!(thin.points_by_place().is_some(), "{}", thin.points.len());
    let few = thin
        .points
        .iter()
        .filter(|(q, _)| q[0].abs() < 50_000 && q[1].abs() < 50_000)
        .count();
    let (want, _, line_want, _) = drawn(all);
    let (got, (threads, said), line, kept) = drawn(thin);
    assert!(
        threads > 0 && said,
        "read on a thread ({threads}), said meanwhile ({said})"
    );
    assert!(got.len() > 3 * few, "{} {few}", got.len());
    assert_eq!(got, want);
    assert!(kept > 0, "the line's drawings kept for the points read");
    assert_eq!(line, line_want);
}

/// A large cloud is not read at the opening (2026-12-18): no point is held
/// in memory, its classes are counted all the same; the profile draws the
/// very points of a project with every point loaded, read by place; a
/// clearance check of its points finds what it finds with every point
/// loaded (the checks read the cloud, whatever the views hold); the 3D
/// view streams it.
#[test]
fn a_cloud_not_read_at_the_opening_is_read_by_place() {
    let (file, o) = project_with_cloud("lidar-streamed", 400);
    let all = load(&file);
    let mut by_place = load_sources(&file, None, 1_000_000, Some(1_000));
    // (They are counted after the opening.)
    assert!(by_place.class_counts.is_empty() && by_place.counts_pending());
    assert_eq!(by_place.cloud_points, 160_000);
    assert!(
        by_place.points_by_place().is_some(),
        "known before they are"
    );
    by_place.read_counts_now();
    assert!(by_place.counts_wait.is_none());
    assert!(all.points.len() == 160_000 && all.points_by_place().is_none());
    assert!(by_place.points.is_empty());
    assert_eq!(by_place.class_counts, all.class_counts);
    assert_eq!(by_place.cloud, all.cloud);
    assert!(by_place.points_by_place().is_some());
    // A clearance check of the points of class 5, every one of them.
    let check = |m: &Model| {
        let rules = ohl_clearance::RuleSet::parse(
            "[[rule]]\nname = \"points\"\ntarget = \"points\"\nclasses = [5]\n\
             vertical = \"40 m\"\n",
        )
        .unwrap()
        .rules;
        let case = m.cases[0].case.clone();
        // Solved by the check, every section.
        let input = crate::clearance::Input {
            solved: None,
            sections: m.line.sections.iter().map(|s| s.id.clone()).collect(),
            ..crate::clearance::Input::one_case(m, &case, Vec::new(), Vec::new(), rules)
        };
        let report = crate::clearance::run(&input).unwrap();
        report
            .findings
            .iter()
            .map(|f| format!("{f:?}"))
            .collect::<Vec<_>>()
    };
    let want = check(&all);
    assert!(!want.is_empty(), "the rule finds points");
    assert_eq!(check(&by_place), want);
    // The profile: the points near the line, read by place, those of
    // every point loaded.
    let drawn = |m: Model| {
        let mut h = harness(m, false);
        let t = Instant::now();
        loop {
            h.step();
            let r = h.state_mut().ready().unwrap();
            if let Some((_, b)) = &r.profile.drawing
                && r.profile.points_note.is_none()
                && !b.lidar.is_empty()
            {
                let mut l: Vec<_> = b.lidar.iter().map(|p| (p.2, p.1)).collect();
                l.sort_unstable();
                return l;
            }
            assert!(t.elapsed() < Duration::from_secs(60));
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let (want, got) = (drawn(load(&file)), drawn(by_place));
    assert!(!want.is_empty());
    assert_eq!(got, want);
    // The 3D view: streamed, every point drawn there.
    if ohl_render::headless_device().is_err() {
        return;
    }
    let mut h = harness(load_sources(&file, None, 1_000_000, Some(1_000)), true);
    h.state_mut().show_tab(crate::app::Tab::View3d);
    h.step();
    h.state_mut().ready().unwrap().view3d.camera = Some(above([o[0], o[1], o[2] + 2.0], 45.0));
    streamed(&mut h);
    let r = h.state_mut().ready().unwrap();
    let visible: HashSet<Layer> = r.visible.clone();
    assert!(r.view3d.drawn_lidar(&r.model, &visible).len() > 1_000);
}

/// The corridor along a line's spans found by a table of the structures
/// (2026-12-18) is the one found by looking for each span point's
/// structure in the line, on a country of routes.
#[test]
fn the_corridor_along_the_spans_is_found_by_a_table() {
    let country = ohl_synth::country(&ohl_synth::Settings {
        pylons: 600,
        ..Default::default()
    })
    .unwrap();
    let line = &country.line;
    let polylines: Vec<Vec<[f64; 2]>> = line
        .sections
        .iter()
        .map(|s| {
            s.points
                .iter()
                .filter_map(|p| line.wire_point(p))
                .map(|w| [w.position[0], w.position[1]])
                .collect()
        })
        .collect();
    assert!(polylines.iter().map(Vec::len).sum::<usize>() > 1_000);
    assert_eq!(
        ohl_lidar::Corridor::along_spans(line, 60.0),
        ohl_lidar::Corridor::new(&polylines, 60.0)
    );
}

/// A cut's points read by place are those the index of the points loaded
/// finds when every point is loaded, to the millimetre.
#[test]
fn a_cut_reads_its_points_by_place() {
    let (file, o) = project_with_cloud("lidar-cut-place", 100);
    let m = load(&file);
    assert!(m.points_by_place().is_none());
    let plane = ohl_line::route::Plane {
        origin: [o[0] + 3.0, o[1] - 2.0],
        ahead: [0.6, 0.8],
    };
    let grid = crate::xsection::PointGrid::new(&m);
    let sorted = |mut v: Vec<crate::xsection::SlabPoint>| {
        v.sort_by_key(|p| p.2);
        v.into_iter().map(|p| (p.2, p.1)).collect::<Vec<_>>()
    };
    let loaded = crate::xsection::slab(&m, &grid, &plane, 3.0, 20.0);
    let spec = file.display().to_string();
    let (read, tested, share) =
        crate::xsection::read_slab(&spec, m.origin, &plane, 3.0, 20.0).unwrap();
    assert_eq!(share, 1.0);
    assert!(tested >= read.len() && read.len() > 50, "{}", read.len());
    assert_eq!(sorted(read), sorted(loaded.lidar));
}

/// The window opens before the ground of a large cloud is made; what needs
/// it waits: the clearance check asked for before runs once the ground is
/// there and gives the very numbers of a project opened with its ground;
/// edits, drawings, spotting and the staking table say why they wait; the
/// routes worked on do not wait. A ground that cannot be made leaves them
/// refused with the reason: no check runs without it.
#[test]
fn what_needs_the_ground_waits_until_it_is_made() {
    use crate::app::start_clearance_check;
    let (file, _) = project_with_cloud("lidar-ground-later", 30);
    let rules = || ohl_clearance::RuleSet::ground(100.0).rules;
    let ask = |app: &mut App, ctx: &egui::Context| {
        let r = app.ready().unwrap();
        r.clearances.rules = Some(Ok(rules()));
        start_clearance_check(ctx, r);
    };
    let until = |h: &mut Harness<'_, App>, what: &str, done: &dyn Fn(&mut Ready) -> bool| {
        let t = Instant::now();
        while !done(h.state_mut().ready().unwrap()) {
            assert!(t.elapsed() < Duration::from_secs(120), "{what}");
            h.step();
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let report = |h: &mut Harness<'_, App>| {
        until(h, "the check", &|r| r.clearances.report.is_some());
        let r = h.state_mut().ready().unwrap();
        let report = r.clearances.report.as_ref().unwrap().as_ref().unwrap();
        assert!(!report.findings.is_empty());
        (
            format!("{:?}", report.findings),
            report.rules.clone(),
            report.notes.clone(),
        )
    };
    // Opened with the ground: the numbers to have.
    let with = load(&file);
    let ground = with.ground.clone().unwrap();
    let mut h = Harness::builder().build_eframe(|cc| {
        let mut app = App::with_model(with, None);
        ask(&mut app, &cc.egui_ctx);
        app
    });
    let want = report(&mut h);
    drop(h);
    // Opened before it is made.
    let later = load_with(&file, Some(0));
    assert!(later.ground.is_none() && !later.points.is_empty());
    assert!(
        load_with(&file, Some(1_000_000)).ground.is_some(),
        "a small cloud: at the opening"
    );
    let why = later.ground_waits().unwrap();
    assert!(why.contains("still being made"), "{why}");
    assert_eq!(later.can_edit().unwrap_err(), why);
    later.may_write().unwrap();
    let w = crate::drawings::DrawingsWindow {
        out: Some(std::env::temp_dir()),
        ..Default::default()
    };
    assert!(
        crate::drawings::Input::new(&later, 0, &w)
            .err()
            .is_some_and(|e| e == why)
    );
    let mut h = Harness::builder().build_eframe(|cc| {
        let mut app = App::with_model(later, None);
        ask(&mut app, &cc.egui_ctx);
        let r = app.ready().unwrap();
        assert!(!r.clearances.running() && r.clearances.report.is_none());
        assert!(r.clearances.wanted_with_ground);
        r.staking.start(&r.model, &cc.egui_ctx);
        assert!(!r.staking.running(), "the staking table waits too");
        app
    });
    assert_eq!(report(&mut h), want, "the same numbers");
    {
        let r = h.state_mut().ready().unwrap();
        assert!(r.model.ground_waits().is_none() && r.model.can_edit().is_ok());
        assert!(r.model.ground_from_lidar && !r.clearances.wanted_with_ground);
        let made = r.model.ground.as_ref().unwrap();
        assert_eq!(made.points(), ground.points());
        assert_eq!(made.triangles(), ground.triangles());
    }
    drop(h);
    // It cannot be made: refused, with the reason.
    let mut broken = load_with(&file, Some(0));
    broken.cloud = Some(file.with_file_name("gone.ohl").display().to_string());
    let mut h = Harness::builder().build_eframe(|cc| {
        let mut app = App::with_model(broken, None);
        ask(&mut app, &cc.egui_ctx);
        app
    });
    until(&mut h, "said", &|r| {
        matches!(
            r.model.ground_wait,
            Some(crate::model::GroundWait::Failed(_))
        )
    });
    for _ in 0..5 {
        h.step();
    }
    let ctx = h.ctx.clone();
    let r = h.state_mut().ready().unwrap();
    let why = r.model.ground_waits().unwrap();
    assert!(why.contains("could not be made"), "{why}");
    assert_eq!(crate::check_ui::ground_waits(&ctx), Some(why.clone()));
    start_clearance_check(&ctx, r);
    assert!(!r.clearances.running() && r.clearances.report.is_none());
    assert_eq!(r.model.can_edit().unwrap_err(), why);
}

/// A check window holding a result while the project is read again and its
/// ground is still being made: Run again is grey and says why, and a run
/// started any other way is refused, the result kept; once the ground is
/// there, Run again gives the same findings. The measuring tools say that
/// the ground is being made, not that there is none.
#[test]
fn run_again_waits_for_the_ground_too() {
    let (file, _) = project_with_cloud("lidar-run-again", 30);
    let mut h = harness(load(&file), false);
    h.run();
    let findings = |h: &mut Harness<'_, App>| {
        let t = Instant::now();
        loop {
            h.step();
            let r = h.state_mut().ready().unwrap();
            if let (Some(report), false) = r.vertical_clearances.result() {
                let f = format!("{:?}", report.as_ref().unwrap().zone.findings);
                assert!(f.len() > 2, "findings to compare");
                return f;
            }
            assert!(t.elapsed() < Duration::from_secs(120));
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    {
        let ctx = h.ctx.clone();
        let r = h.state_mut().ready().unwrap();
        r.vertical_clearances.show(&r.model);
        r.vertical_clearances.rules = vec![ohl_clearance::zone::ZoneRule {
            name: "invented 100 m".into(),
            distance: ohl_clearance::rules::Requirement::Fixed(100.0),
            ..crate::clearance_zones::first_rule()
        }];
        r.vertical_clearances.start(&mut r.model, &ctx);
    }
    let want = findings(&mut h);
    // A structure moved and checked, then moved back: that result is out
    // of date. The ground is taken away as when the project is read again;
    // that it is made is held back.
    let (id, p) = {
        let s = &h.state_mut().ready().unwrap().model.line.structures[1];
        (s.id.clone(), s.position)
    };
    let move_to = |h: &mut Harness<'_, App>, x: f64| {
        assert!(
            h.state_mut()
                .ready()
                .unwrap()
                .perform(crate::edit::Action::Move {
                    id: id.clone(),
                    position: [x, p[1], p[2]],
                })
        );
    };
    move_to(&mut h, p[0] + 1.0);
    {
        let ctx = h.ctx.clone();
        let r = h.state_mut().ready().unwrap();
        r.vertical_clearances.start(&mut r.model, &ctx);
    }
    let moved = findings(&mut h);
    assert_ne!(moved, want, "another place, other findings");
    move_to(&mut h, p[0]);
    {
        let r = h.state_mut().ready().unwrap();
        r.model.ground = None;
        r.model.ground_wait = Some(crate::model::GroundWait::Making);
        r.lidar_ground_tried = Some((
            r.model.revisions.ground_points,
            r.model.scheme.codes_with_role("ground"),
        ));
    }
    h.run_steps(3);
    assert!(
        h.get_by_label("Run again").accesskit_node().is_disabled(),
        "grey while the ground is made"
    );
    h.get_by_label_contains("Before Run again: the ground is still being made");
    h.get_by_label("Run again").click();
    h.run_steps(2);
    {
        let ctx = h.ctx.clone();
        let r = h.state_mut().ready().unwrap();
        assert!(!r.vertical_clearances.result().1, "not run");
        r.vertical_clearances.start(&mut r.model, &ctx);
        let (report, running) = r.vertical_clearances.result();
        assert!(!running, "nor when started another way");
        assert_eq!(
            format!("{:?}", report.unwrap().as_ref().unwrap().zone.findings),
            moved,
            "its result kept"
        );
        // The windows that take the ground, started without a result: the
        // reason is their answer.
        r.lightning.start(&r.model, &ctx);
        assert!(!r.lightning.job.running());
        let said = r.lightning.job.result.as_ref().unwrap().as_ref().err();
        assert!(said.unwrap().contains("still being made"), "{said:?}");
        // Now it is made.
        r.lidar_ground_tried = None;
    }
    let t = Instant::now();
    while h.state_mut().ready().unwrap().model.ground.is_none() {
        assert!(t.elapsed() < Duration::from_secs(120));
        h.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    h.run_steps(3);
    h.get_by_label("Run again").click();
    h.run_steps(2);
    assert_eq!(findings(&mut h), want, "the same findings");
}

/// The Edit tool on a LiDAR point: its window, the height and class
/// changed and applied (one command, logged), read back exactly; the
/// ground built from the cloud follows; undo gives every stored byte
/// back.
#[test]
fn the_edit_tool_changes_a_lidar_point_and_undo_restores_it() {
    use crate::editors::Form;
    use crate::tools::Tool;
    let (file, _) = project_with_cloud("lidar-edit", 30);
    let before = stored(&file);
    let model = load(&file);
    assert!(model.ground_from_lidar, "no surface: the ground from LiDAR");
    let mut h = harness(model, false);
    h.run();
    // A ground point near the first structure.
    let (target, at) = {
        let r = h.state_mut().ready().unwrap();
        let p = *r
            .model
            .points
            .iter()
            .filter(|p| p.1 == 2)
            .min_by_key(|p| (p.0[0] - 3000).abs() + (p.0[1] - 2000).abs())
            .unwrap();
        (p, crate::selection::lidar_xyz(&r.model, &p.0))
    };
    let ground_before = h.state_mut().ready().unwrap().model.ground_at(at[0], at[1]);
    assert!(ground_before.is_some_and(|z| (z - at[2]).abs() < 0.2));
    let edit = |h: &mut Harness<'_, App>, p: LidarPoint| {
        let r = h.state_mut().ready().unwrap();
        r.hotbar.hold(Tool::Edit);
        r.use_tool(crate::selection::Use {
            target: Selection::LidarPoint(p),
            at: None,
            on: None,
        });
        h.run();
    };
    edit(&mut h, target);
    {
        let r = h.state_mut().ready().unwrap();
        let Some(Form::Points(f)) = &mut r.editor else {
            panic!("{:?} {:?}", r.editor, r.status);
        };
        assert!(f.read_only.is_none());
        assert_eq!(f.points.len(), 1);
        assert_eq!(f.points[0].xyz, at, "the stored point behind it");
        f.points[0].xyz[2] += 1.5;
    }
    h.run();
    assert!(
        h.query_all_by_label("LiDAR point").count() >= 1,
        "its window"
    );
    h.get_by_label("as stored");
    h.get_by_label("Apply").click();
    crate::tests::settle(&mut h);
    let raised = [at[0], at[1], at[2] + 1.5];
    {
        let r = h.state_mut().ready().unwrap();
        assert!(r.editor.is_none(), "{:?}", r.status);
        let p = stored_at(&file, raised).expect("read back where it was put");
        assert_eq!(p.class, 2);
        assert!(stored_at(&file, at).is_none());
        // The point in memory and the selection follow.
        let moved = ([target.0[0], target.0[1], target.0[2] + 1500], target.1);
        assert!(r.model.points.contains(&moved));
        assert_eq!(r.selection, Selection::LidarPoint(moved));
        let log = r.model.session().unwrap().log().unwrap();
        let last = log.last().unwrap();
        assert_eq!(
            last.objects,
            vec![(ohl_session::Kind::PointCloud, "c".to_owned())]
        );
    }
    // The ground built from the cloud follows (in the background).
    let started = Instant::now();
    loop {
        h.step();
        let z = h.state_mut().ready().unwrap().model.ground_at(at[0], at[1]);
        if z.is_some_and(|z| (z - raised[2]).abs() < 0.05) {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(20), "{z:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_ne!(stored(&file), before);
    // Undo: every stored byte back.
    h.state_mut()
        .ready()
        .unwrap()
        .perform(crate::edit::Action::Undo);
    crate::tests::settle(&mut h);
    assert_eq!(stored(&file), before);
    {
        let r = h.state_mut().ready().unwrap();
        assert!(r.model.points.contains(&target));
        // The selection follows the point back.
        assert_eq!(r.selection, Selection::LidarPoint(target));
    }
    // Its class: vegetation (5), counted.
    let n5 = |h: &mut Harness<'_, App>| {
        let r = h.state_mut().ready().unwrap();
        r.model
            .class_counts
            .iter()
            .find(|c| c.0 == 5)
            .map_or(0, |c| c.1)
    };
    let five = n5(&mut h);
    edit(&mut h, target);
    {
        let r = h.state_mut().ready().unwrap();
        let Some(Form::Points(f)) = &mut r.editor else {
            panic!("{:?}", r.editor);
        };
        f.points[0].class = 5;
    }
    crate::tests::press(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(stored_at(&file, at).map(|p| p.class), Some(5));
    assert_eq!(n5(&mut h), five + 1);
    assert_eq!(
        h.state_mut().ready().unwrap().selection,
        Selection::LidarPoint((target.0, 5))
    );
    h.state_mut()
        .ready()
        .unwrap()
        .perform(crate::edit::Action::Undo);
    crate::tests::settle(&mut h);
    assert_eq!(stored(&file), before);
    assert_eq!(n5(&mut h), five);
}

/// A viewer's Edit tool on a LiDAR point: the window, read-only — Apply
/// greyed, Enter changes nothing; the window closes.
#[test]
fn a_viewer_sees_the_lidar_point_read_only() {
    use crate::editors::Form;
    use crate::tools::Tool;
    let (file, _) = project_with_cloud("lidar-viewer", 10);
    let before = stored(&file);
    let mut model = load(&file);
    model.editing = Err("tester is a viewer of this project".into());
    let target = model.points[0];
    let mut h = harness(model, false);
    h.run();
    {
        let r = h.state_mut().ready().unwrap();
        r.hotbar.hold(Tool::Edit);
        r.use_tool(crate::selection::Use {
            target: Selection::LidarPoint(target),
            at: None,
            on: None,
        });
    }
    h.run();
    {
        let r = h.state_mut().ready().unwrap();
        let Some(Form::Points(f)) = &mut r.editor else {
            panic!("{:?} {:?}", r.editor, r.status);
        };
        assert!(f.read_only.as_deref().unwrap().contains("viewer"));
        f.points[0].xyz[2] += 3.0;
    }
    h.run();
    h.get_by_label_contains("Read-only: tester is a viewer");
    assert!(h.get_by_label("Apply").accesskit_node().is_disabled());
    crate::tests::press(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(stored(&file), before);
    {
        let r = h.state_mut().ready().unwrap();
        assert!(r.editor.is_some(), "the window stays, its reason shown");
        assert!(r.status.as_ref().is_some_and(|s| s.0.contains("read-only")));
    }
    // Closable: Cancel.
    h.get_by_label("Cancel").click();
    h.run();
    assert!(h.state_mut().ready().unwrap().editor.is_none());
}

/// What is drawn and clicked of the alignments, and turning about the
/// cursor, is draped on the pieces of the ground there: none is made for
/// it (2026-12-18: drawing the alignments of a country with the LiDAR of
/// ten routes made every piece under them, one frame of minutes), while a
/// height asked for by a calculation makes its piece.
#[test]
fn drawing_on_the_ground_makes_no_piece_of_it() {
    use ohl_terrain::pieces::{Make, Piece};
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Counting(AtomicUsize);
    impl Make for Counting {
        fn make(&self, key: ohl_terrain::pieces::Key) -> Result<std::sync::Arc<Piece>, String> {
            self.0.fetch_add(1, Ordering::SeqCst);
            // (Empty: none fails, which other tests would see.)
            Ok(std::sync::Arc::new(
                Piece::kept(key, Vec::new(), 0, Vec::new(), Vec::new()).unwrap(),
            ))
        }
    }
    let file = project_with_cloud_along("lidar-drawn-no-piece");
    let mut m = load(&file);
    assert!(!m.line.alignment_points.is_empty());
    let made = std::sync::Arc::new(Counting(AtomicUsize::new(0)));
    // A ground in pieces over the line, none of them there.
    let k = |v: f64| (v / ohl_terrain::pieces::SIDE).floor() as i64;
    let at = m.line.structures.iter().map(|s| s.position);
    let at = at.chain(m.line.alignment_points.iter().map(|p| p.position));
    let (lo, hi) = at.fold(([i64::MAX; 2], [i64::MIN; 2]), |(lo, hi), p| {
        (
            [0, 1].map(|i| lo[i].min(k(p[i]) - 1)),
            [0, 1].map(|i| hi[i].max(k(p[i]) + 1)),
        )
    });
    let keys = (lo[0]..=hi[0])
        .flat_map(|x| (lo[1]..=hi[1]).map(move |y| (x, y)))
        .collect();
    m.ground = Some(std::sync::Arc::new(ohl_terrain::Terrain::asked(
        keys,
        60.0,
        made.clone(),
        Vec::new(),
    )));
    m.ground_tiles = None;
    let _ = crate::scene::layer(&m, Layer::Alignment, 0, &Selection::None);
    let snaps = Snaps([Snap::AlignmentPoint].into_iter().collect());
    assert!(!crate::selection::candidates(&m, 0, &snaps).is_empty());
    let _ = crate::selection::pick_set(&m, 0, &snaps);
    let id = m.line.alignment_points[0].id.clone();
    assert!(crate::selection::alignment_point(&m, &id).is_some());
    let p = m.line.alignment_points[0].position;
    let eye = [p[0], p[1], p[2] + 500.0];
    let drawn = m.ground_drawn();
    let _ = crate::edit::ground_hit_on(drawn.as_deref(), eye, [0.0, 0.6, -0.8], p[2]);
    // What follows the pointer (a measuring tool's hover, in first person
    // every frame): no piece either; the ground not known there, no point
    // on it, rather than one at another height.
    let ray = |from: [f64; 3]| crate::edit::GroundRay {
        from,
        along: [0.0, 0.6, -0.8],
        fallback_z: p[2],
        clip: None,
    };
    assert_eq!(m.ground_hit_there(&ray(eye)), (None, false));
    // Past every piece: certain that there is no ground, no point at a
    // height made up; without any ground in the project the height of what
    // the view looks at.
    let far = ray([p[0] + 1e6, p[1], p[2] + 500.0]);
    assert_eq!(m.ground_hit_there(&far), (None, true));
    assert_eq!(far.meets(m.ground.as_deref(), &|| false), None);
    assert!(far.level().is_some_and(|q| (q[2] - p[2]).abs() < 1e-6));
    assert_eq!(far.meets(None, &|| false), far.level());
    assert_eq!(made.0.load(Ordering::SeqCst), 0, "pieces made for drawing");
    // A calculation's height makes its piece (here: an empty one).
    assert!(m.ground_at(p[0], p[1]).is_none());
    assert!(made.0.load(Ordering::SeqCst) > 0);
}

/// On a ground that is there, what follows the pointer finds the point a
/// click finds, to the bit; so where some pieces are there, on those.
#[test]
fn the_pointer_meets_the_ground_where_a_click_does() {
    let mut m = load(&project_with_cloud_along("lidar-pointer-ground"));
    let p = m.line.structures[0].position;
    let points: Vec<[f64; 3]> = (0..120 * 120)
        .map(|k| {
            let (x, y) = (f64::from(k % 120) * 40.0, f64::from(k / 120) * 40.0);
            [
                p[0] - 2400.0 + x,
                p[1] - 2400.0 + y,
                p[2] + 20.0 * (x / 150.0).sin() * (y / 190.0).cos(),
            ]
        })
        .collect();
    let pieces = ohl_terrain::pieces::of_points(&points, 100.0).unwrap();
    m.ground = Some(std::sync::Arc::new(
        ohl_terrain::Terrain::of_pieces(pieces).unwrap(),
    ));
    m.ground_tiles = None;
    let mut met = 0;
    for k in 0..60 {
        let (yaw, pitch) = (f64::from(k) * 0.7, 0.05 + 0.02 * f64::from(k));
        let d = [
            pitch.cos() * yaw.cos(),
            pitch.cos() * yaw.sin(),
            -pitch.sin(),
        ];
        let eye = [p[0], p[1], p[2] + 300.0];
        let ray = crate::edit::GroundRay {
            from: eye,
            along: d,
            fallback_z: p[2],
            clip: None,
        };
        let click = ray.meets(m.ground.as_deref(), &|| false);
        // (The view's own turning takes the plane where there is none.)
        let turned = crate::edit::ground_hit_on(m.ground.as_deref(), eye, d, p[2]);
        assert_eq!(click.or_else(|| ray.level()), turned);
        assert_eq!(m.ground_hit_there(&ray), (click, true));
        met += usize::from(click.is_some());
    }
    assert!(met > 50, "{met}");
}

/// Along one ray the ground is met at the same point from any height of
/// the eye on it (2026-12-21: from farther than 20 km the point was at the
/// height of what the view looks at, without a word); a ray that comes down
/// where there is no ground meets none, nor the edge of the ground from
/// below.
#[test]
fn a_ray_meets_the_same_ground_from_any_height() {
    // 6 km × 6 km of hills, 40 m between the points.
    let height = |x: f64, y: f64| 600.0 + 80.0 * (x / 400.0).sin() * (y / 500.0).cos();
    let points: Vec<[f64; 3]> = (0..150 * 150)
        .map(|k| {
            let (x, y) = (f64::from(k % 150) * 40.0, f64::from(k / 150) * 40.0);
            [x, y, height(x, y)]
        })
        .collect();
    let g =
        ohl_terrain::Terrain::of_pieces(ohl_terrain::pieces::of_points(&points, 100.0).unwrap())
            .unwrap();
    let ray = |to: [f64; 3], yaw: f64, pitch: f64, up: f64| {
        let along = [
            pitch.cos() * yaw.cos(),
            pitch.cos() * yaw.sin(),
            -pitch.sin(),
        ];
        crate::edit::GroundRay {
            from: [0, 1, 2].map(|k| to[k] - up / pitch.sin() * along[k]),
            along,
            fallback_z: 5_000.0,
            clip: None,
        }
    };
    for k in 0..40 {
        let k = f64::from(k);
        let to = [1500.0 + 70.0 * k, 4300.0 - 60.0 * k];
        let to = [to[0], to[1], height(to[0], to[1])];
        let pitch = (15.0 + 1.8 * k).to_radians();
        let low = ray(to, k, pitch, 500.0).meets(Some(&g), &|| false).unwrap();
        for up in [3e3, 8e3, 12e3, 25e3, 100e3, 480e3] {
            let r = ray(to, k, pitch, up);
            let high = r.meets(Some(&g), &|| false).unwrap();
            let off = (0..3)
                .map(|i| (high[i] - low[i]).powi(2))
                .sum::<f64>()
                .sqrt();
            assert!(off < 0.05, "{k} from {up}: {off} m");
            assert!((high[2] - g.height(high[0], high[1]).unwrap()).abs() < 1e-9);
        }
    }
    // Down 300 m beside the ground, then under it.
    let beside = ray([-300.0, 3000.0, 600.0], 0.0, 0.5, 30e3);
    assert_eq!(beside.meets(Some(&g), &|| false), None);
    // Past it, and up into the sky.
    let past = ray([60e3, 0.0, 600.0], 0.0, 1.0, 30e3);
    assert_eq!(past.meets(Some(&g), &|| false), None);
    let up = crate::edit::GroundRay {
        along: [0.0, 0.6, 0.8],
        ..beside
    };
    assert_eq!(up.meets(Some(&g), &|| false), None);
    assert_eq!(up.level(), None);
}

/// Flying high over a country with a measuring tool held makes no piece of
/// the ground under the crosshair (2026-12-21: up to 3.9 s in a frame above
/// 10 km), nor does a click with the Select tool; a click of the measuring
/// tool makes those its ray crosses.
#[test]
fn flying_with_a_measuring_tool_makes_no_ground() {
    use ohl_terrain::pieces::{Make, Piece};
    use std::sync::atomic::{AtomicUsize, Ordering};
    if ohl_render::headless_device().is_err() {
        assert!(
            ohl_core::env::var_os("OHL_REQUIRE_GPU_TESTS").is_none(),
            "no GPU"
        );
        return;
    }
    struct Counting(AtomicUsize, f64);
    impl Make for Counting {
        fn make(&self, key: ohl_terrain::pieces::Key) -> Result<std::sync::Arc<Piece>, String> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(std::sync::Arc::new(flat_piece(key, self.1)))
        }
    }
    let mut m = load(&project_with_cloud_along("lidar-fly-measuring"));
    let p = m.line.structures[0].position;
    let made = std::sync::Arc::new(Counting(AtomicUsize::new(0), p[2]));
    let (x, y) = ohl_terrain::pieces::key_of(p[0], p[1]);
    let keys = (x - 14..=x + 14)
        .flat_map(|x| (y - 14..=y + 14).map(move |y| (x, y)))
        .collect();
    m.ground = Some(std::sync::Arc::new(ohl_terrain::Terrain::asked(
        keys,
        60.0,
        made.clone(),
        Vec::new(),
    )));
    m.ground_tiles = None;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .wgpu()
        .build_eframe(|cc| App::with_model(m, cc.wgpu_render_state.clone()));
    let steps = |h: &mut Harness<'static, App>, n: usize| (0..n).for_each(|_| h.step());
    steps(&mut h, 4);
    h.state_mut().show_tab(crate::app::Tab::View3d);
    let look = |h: &mut Harness<'static, App>, yaw: f64| {
        let r = h.state_mut().ready().unwrap();
        r.view3d.controls = crate::controls::Controls::by_name("minecraft").unwrap();
        r.view3d.captured = true;
        // (Beside the line: nothing of it under the crosshair.)
        let mut c = above([p[0] + 2_500.0, p[1] + 2_500.0, p[2]], 9_000.0);
        c.pitch = 50f64.to_radians();
        c.yaw = yaw;
        r.view3d.camera = Some(c);
    };
    look(&mut h, 0.0);
    steps(&mut h, 10);
    let count = || made.0.load(Ordering::SeqCst);
    let hold = |h: &mut Harness<'static, App>, tool| {
        h.state_mut().ready().unwrap().hotbar.hold(tool);
    };
    hold(&mut h, crate::tools::Tool::MeasureDistance);
    let before = count();
    for k in 0..12 {
        look(&mut h, f64::from(k) * 0.5);
        steps(&mut h, 1);
    }
    assert!(h.state_mut().ready().unwrap().view3d.measuring);
    assert_eq!(count(), before, "pieces made under the crosshair");
    let click = |h: &mut Harness<'static, App>, button, yaw| {
        look(h, yaw);
        for pressed in [true, false] {
            let pos = h.state_mut().ready().unwrap().view3d.rect.unwrap().center();
            h.input_mut().events.push(egui::Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
            h.step();
        }
    };
    // (Its thread makes them; the click waits, the window goes on.)
    let waits = |h: &mut Harness<'static, App>| h.state_mut().ready().unwrap().click_waits();
    let used = |h: &mut Harness<'static, App>| {
        let r = h.state_mut().ready().unwrap();
        r.measuring.picks.iter().map(|p| p.at).collect::<Vec<_>>()
    };
    let there = |h: &mut Harness<'static, App>| {
        let t = Instant::now();
        while waits(h) {
            assert!(t.elapsed() < Duration::from_secs(60), "the ground not made");
            std::thread::sleep(Duration::from_millis(2));
            h.step();
        }
    };
    click(&mut h, egui::PointerButton::Primary, 0.0);
    there(&mut h);
    assert!(count() > before, "the click's own ground");
    // The point a click found at once before.
    let ray = {
        let r = h.state_mut().ready().unwrap();
        let c = r.view3d.camera.unwrap();
        let s = r.view3d.rect.unwrap().size();
        let size = [f64::from(s.x), f64::from(s.y)];
        let (a, d) = c.ray([0.5 * size[0], 0.5 * size[1]], size).unwrap();
        crate::edit::ground_hit_on(r.model.ground.as_deref(), a, d, c.target[2])
    };
    assert_eq!(used(&mut h), Vec::from_iter(ray));
    // The Select tool's click wants the object there, no ground.
    let before = count();
    hold(&mut h, crate::tools::Tool::Select);
    click(&mut h, egui::PointerButton::Secondary, 3.0);
    assert_eq!(count(), before, "pieces made for a click that selects");
}

/// A click that waits for its ground: Escape gives it up, the mouse still
/// held; a newer click replaces it; another tool drops it; a line changed
/// meanwhile, not used and said; a ground that cannot be made refuses it.
#[test]
fn a_click_waiting_for_its_ground_is_given_up_or_replaced() {
    if in_a_process_of_its_own("a_click_waiting_for_its_ground_is_given_up_or_replaced") {
        return;
    }
    use ohl_terrain::pieces::{Make, Piece};
    use std::sync::{Arc, Mutex};
    /// Makes a piece, flat ground at a height, only while the test does not
    /// hold it.
    struct Held(Mutex<()>, std::sync::atomic::AtomicBool, f64);
    impl Make for Held {
        fn make(&self, key: ohl_terrain::pieces::Key) -> Result<Arc<Piece>, String> {
            let _held = self.0.lock().unwrap_or_else(|e| e.into_inner());
            if self.1.load(std::sync::atomic::Ordering::SeqCst) {
                return Err("the project's file could not be read (a test)".into());
            }
            Ok(Arc::new(flat_piece(key, self.2)))
        }
    }
    let mut m = load(&project_with_cloud_along("lidar-click-waits"));
    let p = m.line.structures[0].position;
    let make = Arc::new(Held(Mutex::new(()), false.into(), p[2]));
    let ground = |m: &Model| Some(Arc::new(asked_over(m, make.clone())));
    m.ground = ground(&m);
    m.ground_tiles = None;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(m, None));
    (0..4).for_each(|_| h.step());
    // (The project's own ground, made from its points beside the window,
    // would take the place of the test's: there first.)
    let quiet = |h: &mut Harness<'static, App>| {
        let t = Instant::now();
        loop {
            let r = h.state_mut().ready().unwrap();
            if !r.lidar_ground.running() && !r.lidar_ground_again {
                break;
            }
            assert!(t.elapsed() < Duration::from_secs(60), "the ground not made");
            std::thread::sleep(Duration::from_millis(2));
            h.step();
        }
    };
    quiet(&mut h);
    // (Down to the ground at the first structure, `x` beside it.)
    let click_from = |h: &mut Harness<'static, App>, x: f64, up: f64| {
        let ctx = h.ctx.clone();
        let r = h.state_mut().ready().unwrap();
        // (A ground of which no piece is there.)
        r.model.ground = ground(&r.model);
        r.hotbar.hold(crate::tools::Tool::MeasureDistance);
        let used = crate::selection::Use {
            target: Selection::None,
            at: None,
            on: None,
        };
        let ray = crate::edit::GroundRay {
            from: [p[0] + x, p[1] - 0.75 * up, p[2] + up],
            along: [0.0, 0.6, -0.8],
            fallback_z: p[2] + 7.0,
            clip: None,
        };
        assert!(r.click_on_ground(&ctx, used, None, ray).is_none(), "used");
        assert!(r.click_waits());
    };
    let click = |h: &mut Harness<'static, App>, x: f64| click_from(h, x, 500.0);
    let there = |h: &mut Harness<'static, App>| {
        let t = Instant::now();
        while h.state_mut().ready().unwrap().click_waits() {
            assert!(t.elapsed() < Duration::from_secs(60), "the ground not made");
            std::thread::sleep(Duration::from_millis(2));
            h.step();
        }
    };
    let picks = |h: &mut Harness<'static, App>| {
        let r = h.state_mut().ready().unwrap();
        r.measuring
            .picks
            .iter()
            .map(|p| p.at[0])
            .collect::<Vec<_>>()
    };
    let said = |h: &mut Harness<'static, App>| {
        let r = h.state_mut().ready().unwrap();
        r.status.clone().map_or(String::new(), |s| s.0)
    };
    // Escape.
    let held = make.0.lock().unwrap();
    click(&mut h, 0.0);
    h.state_mut().ready().unwrap().view3d.captured = true;
    std::thread::sleep(Duration::from_millis(200));
    h.step();
    h.get_by_label_contains("Making the ground under the click");
    h.input_mut().events.push(egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    h.step();
    {
        let r = h.state_mut().ready().unwrap();
        assert!(!r.click_waits() && r.view3d.captured);
        r.view3d.captured = false;
    }
    drop(held);
    (0..5).for_each(|_| h.step());
    assert!(picks(&mut h).is_empty(), "used after Escape");
    // A newer click.
    let held = make.0.lock().unwrap();
    click(&mut h, 0.0);
    click(&mut h, 40.0);
    drop(held);
    there(&mut h);
    assert_eq!(picks(&mut h), [p[0] + 40.0]);
    // From 60 km up: its ground made beside the window, the point on it.
    h.state_mut().ready().unwrap().measuring.cancel();
    let held = make.0.lock().unwrap();
    click_from(&mut h, 20.0, 60_000.0);
    drop(held);
    there(&mut h);
    let r = h.state_mut().ready().unwrap();
    assert_eq!(r.measuring.picks.len(), 1);
    assert_eq!(r.measuring.picks[0].at[2], p[2]);
    // Another tool.
    let held = make.0.lock().unwrap();
    click(&mut h, 0.0);
    let r = h.state_mut().ready().unwrap();
    r.hotbar.hold(crate::tools::Tool::Select);
    h.step();
    assert!(!h.state_mut().ready().unwrap().click_waits());
    // The line changed.
    click(&mut h, 0.0);
    h.state_mut().ready().unwrap().model.line_version += 1;
    h.step();
    assert!(said(&mut h).contains("line changed"), "{}", said(&mut h));
    // A ground that cannot be made. (What the change of the line set off
    // may need the pieces held: let go, and there first.)
    drop(held);
    quiet(&mut h);
    let held = make.0.lock().unwrap();
    make.1.store(true, std::sync::atomic::Ordering::SeqCst);
    click(&mut h, 0.0);
    drop(held);
    there(&mut h);
    assert!(
        said(&mut h).contains("could not be made"),
        "{}",
        said(&mut h)
    );
    assert!(picks(&mut h).is_empty());
}

/// Where the project's ground does not reach under the click, a measuring
/// tool takes no point and says so; a tool that places something takes the
/// height of what the view looks at and says it. Without any ground every
/// click takes that height, nothing said, as before.
#[test]
fn a_click_on_no_ground_is_said() {
    use crate::tools::Tool;
    let mut m = load(&project_with_cloud_along("lidar-click-no-ground"));
    let p = m.line.structures[0].position;
    let key = ohl_terrain::pieces::key_of(p[0], p[1]);
    let piece = std::sync::Arc::new(flat_piece(key, p[2]));
    m.ground = Some(std::sync::Arc::new(
        ohl_terrain::Terrain::of_pieces(vec![piece]).unwrap(),
    ));
    m.ground_tiles = None;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(m, None));
    (0..4).for_each(|_| h.step());
    let ctx = h.ctx.clone();
    let r = h.state_mut().ready().unwrap();
    let click = |r: &mut crate::app::Ready, tool, x: f64| {
        r.status = None;
        r.hotbar.hold(tool);
        let used = crate::selection::Use {
            target: Selection::None,
            at: None,
            on: None,
        };
        let ray = crate::edit::GroundRay {
            from: [p[0] + x, p[1], p[2] + 30_000.0],
            along: [0.0, 0.0, -1.0],
            fallback_z: 7.0,
            clip: None,
        };
        let used = r.click_on_ground(&ctx, used, None, ray).map(|u| u.0.at);
        r.say_no_ground();
        (used, r.status.take().map(|s| s.0).unwrap_or_default())
    };
    let (at, said) = click(r, Tool::MeasureDistance, 0.0);
    assert_eq!(at.flatten().unwrap()[2], p[2]);
    assert_eq!(said, "");
    for tool in [Tool::MeasureDistance, Tool::MeasureHeight, Tool::Note] {
        let (at, said) = click(r, tool, 50e3);
        assert_eq!(at, None, "{tool:?}");
        assert!(
            said.contains("there is no ground under the click"),
            "{said}"
        );
    }
    for tool in [Tool::AddStructure, Tool::LidarEdit] {
        let (at, said) = click(r, tool, 50e3);
        assert_eq!(at.flatten().unwrap()[2], 7.0, "{tool:?}");
        assert!(
            said.contains("7.0 m, the height of what the view looks"),
            "{said}"
        );
    }
    // An alignment point's window takes the E and N; it says of the height.
    let (at, said) = click(r, Tool::NewAlignment, 50e3);
    assert_eq!(at.flatten().unwrap()[..2], [p[0] + 50e3, p[1]]);
    assert_eq!(said, "");
    r.model.ground = None;
    let (at, said) = click(r, Tool::MeasureDistance, 50e3);
    assert_eq!(at.flatten().unwrap()[2], 7.0);
    assert_eq!(said, "");
}

/// The height offered in the coordinates window where the ground there is
/// not made yet: it is made beside the window, which says so meanwhile.
#[test]
fn the_height_offered_waits_for_its_ground() {
    use ohl_terrain::pieces::{Make, Piece};
    use std::sync::atomic::Ordering::Relaxed;
    // (Held at most 20 s, should somebody wait for it here.)
    struct Held(std::sync::atomic::AtomicBool, f64);
    impl Make for Held {
        fn make(&self, key: ohl_terrain::pieces::Key) -> Result<std::sync::Arc<Piece>, String> {
            let t = Instant::now();
            while self.0.load(Relaxed) && t.elapsed() < Duration::from_secs(20) {
                std::thread::sleep(Duration::from_millis(2));
            }
            Ok(std::sync::Arc::new(flat_piece(key, self.1)))
        }
    }
    let m = load(&project_with_cloud_along("lidar-height-offered"));
    let p = m.line.structures[0].position;
    let make = std::sync::Arc::new(Held(true.into(), 612.5));
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(m, None));
    (0..4).for_each(|_| h.step());
    let t = Instant::now();
    loop {
        let r = h.state_mut().ready().unwrap();
        if !r.lidar_ground.running() && !r.lidar_ground_again {
            // (None of its pieces there yet.)
            let ground = asked_over(&r.model, make.clone());
            r.model.ground = Some(std::sync::Arc::new(ground));
            r.model.ground_tiles = None;
            break;
        }
        assert!(t.elapsed() < Duration::from_secs(60), "the ground not made");
        std::thread::sleep(Duration::from_millis(2));
        h.step();
    }
    let r = h.state_mut().ready().unwrap();
    r.hotbar.hold(crate::tools::Tool::NewAlignment);
    r.use_tool(crate::selection::Use {
        target: Selection::None,
        at: Some([p[0], p[1], 1.0]),
        on: None,
    });
    (0..3).for_each(|_| h.step());
    h.get_by_label_contains("Making the ground there");
    make.0.store(false, Relaxed);
    let t = Instant::now();
    let height = |h: &mut Harness<'static, App>| {
        let r = h.state_mut().ready().unwrap();
        r.coord_dialog.as_ref().unwrap().text[2].clone()
    };
    while height(&mut h).is_empty() {
        assert!(t.elapsed() < Duration::from_secs(60), "no height");
        std::thread::sleep(Duration::from_millis(2));
        h.step();
    }
    assert_eq!(height(&mut h), "612.500");
}

/// The piece of the ground at `key`, flat at the height `z`.
fn flat_piece(key: ohl_terrain::pieces::Key, z: f64) -> ohl_terrain::pieces::Piece {
    let side = ohl_terrain::pieces::SIDE;
    let at = |i: i64, j: i64| [(key.0 + i) as f64 * side, (key.1 + j) as f64 * side, z];
    ohl_terrain::pieces::Piece::kept(
        key,
        vec![at(0, 0), at(1, 0), at(1, 1), at(0, 1)],
        1,
        vec![[0, 1, 2], [0, 2, 3]],
        Vec::new(),
    )
    .unwrap()
}

/// A ground in pieces over the line of `m`, none of them there, made by
/// `make` when asked.
fn asked_over(
    m: &Model,
    make: std::sync::Arc<dyn ohl_terrain::pieces::Make>,
) -> ohl_terrain::Terrain {
    let k = |v: f64| (v / ohl_terrain::pieces::SIDE).floor() as i64;
    let at = m.line.structures.iter().map(|s| s.position);
    let (lo, hi) = at.fold(([i64::MAX; 2], [i64::MIN; 2]), |(lo, hi), p| {
        (
            [0, 1].map(|i| lo[i].min(k(p[i]) - 1)),
            [0, 1].map(|i| hi[i].max(k(p[i]) + 1)),
        )
    });
    let keys = (lo[0]..=hi[0])
        .flat_map(|x| (lo[1]..=hi[1]).map(move |y| (x, y)))
        .collect();
    ohl_terrain::Terrain::asked(keys, 60.0, make, Vec::new())
}

/// Runs the test `name` of this file in a process of its own, and fails
/// where it fails; false in that process, where the test is to go on.
///
/// For a test whose ground cannot be made on purpose: the count of such
/// pieces is the program's ([`crate::job::GroundWatch`]), so every run of
/// the tests beside it in the same process would be refused as well
/// (`cargo test`; under nextest each test has its own process anyway).
pub(crate) fn in_a_process_of_its_own(name: &str) -> bool {
    const IN_IT: &str = "OHL_TEST_PROCESS_OF_ITS_OWN";
    if std::env::var_os(IN_IT).is_some() {
        return false;
    }
    let test = if name.contains("::") {
        name.to_owned()
    } else {
        format!("lidar_tests::{name}")
    };
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([test.as_str(), "--exact", "--nocapture"])
        .env(IN_IT, "1")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success() && said.contains("1 passed"),
        "{said}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    true
}

/// Pieces that cannot be made (the project file gone, say).
struct Gone;

impl ohl_terrain::pieces::Make for Gone {
    fn make(
        &self,
        _: ohl_terrain::pieces::Key,
    ) -> Result<std::sync::Arc<ohl_terrain::pieces::Piece>, String> {
        Err("the project's file could not be read (a test)".into())
    }
}

/// Every run that takes a ground refuses its answer where a piece of the
/// ground it asked about could not be made, as the theory promises (code
/// review 2026-12-20, I1): the vertical and radial clearances, the
/// thermal limits, the staking table, the runs of the Checks menu and
/// the exports (the drawings) — never a place taken for one without
/// ground. Here every piece fails after the run was let start (the
/// failure not yet seen by the window).
#[test]
fn every_run_on_a_ground_that_cannot_be_made_is_refused() {
    if in_a_process_of_its_own("every_run_on_a_ground_that_cannot_be_made_is_refused") {
        return;
    }
    let mut m = crate::tests::synthetic_project_on_ground("ground-refused");
    m.ground = Some(std::sync::Arc::new(asked_over(
        &m,
        std::sync::Arc::new(Gone),
    )));
    m.ground_tiles = None;
    m.check_surface = None;
    assert!(m.ground_waits().is_none());
    let ctx = egui::Context::default();
    fn refused<T>(r: Option<&Result<T, String>>, what: &str) {
        match r {
            Some(Err(e)) if e.contains("the ground could not be made") => {}
            Some(Err(e)) => panic!("{what}: another reason: {e}"),
            Some(Ok(_)) => panic!("{what}: taken without its ground"),
            None => panic!("{what}: no answer"),
        }
    }
    let wait = |done: &mut dyn FnMut() -> bool, what: &str| {
        let t = Instant::now();
        while !done() {
            assert!(t.elapsed() < Duration::from_secs(300), "{what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    // The vertical and radial clearances (a thread of their own).
    for measure in [
        ohl_clearance::Measure::Vertical,
        ohl_clearance::Measure::Radial,
    ] {
        let mut w = crate::clearance_zones::ZoneWindow::new(measure);
        w.show(&m);
        w.rules = vec![ohl_clearance::zone::ZoneRule {
            name: "invented 12 m".into(),
            distance: ohl_clearance::rules::Requirement::Fixed(12.0),
            ..crate::clearance_zones::first_rule()
        }];
        w.start(&mut m, &ctx);
        wait(
            &mut || {
                w.poll();
                matches!(w.result(), (Some(_), false))
            },
            "the clearances",
        );
        refused(w.result().0, &format!("{measure:?} clearances"));
    }
    // The thermal limits (a thread of their own).
    let mut w = crate::thermal::ThermalWindow::default();
    w.start(&m, ohl_clearance::RuleSet::ground(6.0).rules, &ctx);
    wait(
        &mut || {
            w.poll();
            w.limits.is_some()
        },
        "the thermal limits",
    );
    refused(w.limits.as_ref(), "the thermal limits");
    // The staking table (a thread of its own).
    let mut w = crate::staking::StakingWindow::default();
    w.start(&m, &ctx);
    wait(
        &mut || {
            w.poll();
            w.result.is_some()
        },
        "the staking table",
    );
    refused(w.result.as_ref(), "the staking table");
    // A run of the Checks menu, and an export.
    let ground = m.ground_for_checks();
    let mut job = crate::job::Job::<Option<f64>>::default();
    job.start(&ctx, move || Ok(ground.and_then(|g| g.height(0.0, 0.0))));
    wait(
        &mut || {
            job.poll();
            job.result.is_some()
        },
        "a run",
    );
    refused(job.result.as_ref(), "a run of the Checks menu");
    let ground = m.ground_for_checks().unwrap();
    let p = m.line.structures[0].position;
    let mut export = crate::survey_io::Job::start("export".into(), false, &ctx, move |_| {
        Ok(format!("{:?}", ground.height(p[0], p[1])))
    });
    wait(
        &mut || {
            export.poll();
            export.done.is_some()
        },
        "an export",
    );
    refused(export.done.as_ref(), "an export");
    // What watches says it; a ground made whole answers.
    let watch = crate::job::GroundWatch::begin();
    assert!(watch.failed().is_none());
    assert!(m.ground_at(p[0], p[1]).is_none());
    assert!(watch.failed().is_some());
}

/// A ground of the project's place, 50 m over its first structure: whole,
/// or in pieces of which none is there and none has a triangle.
fn of_before(m: &Model, whole: bool) -> std::sync::Arc<ohl_terrain::Terrain> {
    use ohl_terrain::pieces::{Key, Make, Piece};
    struct Empty;
    impl Make for Empty {
        fn make(&self, key: Key) -> Result<std::sync::Arc<Piece>, String> {
            Ok(std::sync::Arc::new(
                Piece::kept(key, Vec::new(), 0, Vec::new(), Vec::new()).unwrap(),
            ))
        }
    }
    std::sync::Arc::new(if whole {
        let [x, y, z] = m.line.structures[0].position;
        let corner = |a: f64, b: f64| [x + a, y + b, z + 50.0];
        ohl_terrain::Terrain::from_mesh(
            vec![
                corner(-500.0, -500.0),
                corner(500.0, -500.0),
                corner(500.0, 500.0),
                corner(-500.0, 500.0),
            ],
            vec![[0, 1, 2], [0, 2, 3]],
        )
        .unwrap()
    } else {
        asked_over(m, std::sync::Arc::new(Empty))
    })
}

/// The LiDAR ground points edited while the ground is one in pieces still
/// to be made: what needs the ground waits for the new one (Run greyed,
/// with the reason), as at the opening, never run on the old one, which
/// makes no piece any more (code review 2026-12-20, I1).
#[test]
fn a_ground_being_made_again_after_an_edit_is_waited_for() {
    let (file, _) = project_with_cloud("lidar-edit-waits", 30);
    let mut m = load(&file);
    assert!(m.ground_from_lidar && m.ground_source.is_empty());
    let old = of_before(&m, false);
    assert!(old.is_part());
    m.ground = Some(old.clone());
    m.ground_tiles = None;
    let mut h = harness(m, false);
    let until_there = |h: &mut Harness<'_, App>| {
        let t = Instant::now();
        while h
            .state_mut()
            .ready()
            .unwrap()
            .model
            .ground_waits()
            .is_some()
        {
            assert!(t.elapsed() < Duration::from_secs(120));
            h.step();
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    until_there(&mut h);
    {
        let r = h.state_mut().ready().unwrap();
        assert!(r.model.ground.as_ref().unwrap().same_ground(&old));
        assert!(r.model.ground.as_ref().unwrap().is_part());
        r.clearances.rules = Some(Ok(ohl_clearance::RuleSet::ground(100.0).rules));
    }
    h.state_mut().ready().unwrap().model.points_changed = Some(crate::lidar_edit::PointsChanged {
        classes: [2].into_iter().collect(),
        ..Default::default()
    });
    h.step();
    let ctx = h.ctx.clone();
    {
        let r = h.state_mut().ready().unwrap();
        // (The new one of so few points can be there within the frame.)
        if r.model.ground.as_ref().unwrap().same_ground(&old) {
            let why = r.model.ground_waits().expect("waits for the new ground");
            assert!(why.contains("still being made"), "{why}");
            assert_eq!(crate::check_ui::ground_waits(&ctx), Some(why));
            crate::app::start_clearance_check(&ctx, r);
            assert!(!r.clearances.running(), "not run on the old ground");
        }
    }
    // The new one: nothing waits any more.
    until_there(&mut h);
    let r = h.state_mut().ready().unwrap();
    assert!(!r.model.ground.as_ref().unwrap().same_ground(&old));
}

/// How the points a ground is made of come to change while one is made.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// Another class scheme is chosen.
    Scheme,
    /// The point cloud is read again after an import.
    Import,
    /// An edit of points undone (or somebody else's arriving: the same
    /// [`Model::take_point_changes`]).
    Undo,
}

/// The LiDAR points a ground is made of change while a ground is still being
/// made (for other routes, or at the opening): what needs the ground waits
/// for the one of the points now. The answer begun before the change ends no
/// wait; before 2026-12-28 it did, and checks ran on the ground of before
/// until the second was there. A result of before is out of date from the
/// change on, not only once the new ground is there.
fn never_computed_with_the_ground_of_before(way: Way) {
    use crate::revision::Uses;
    for opening in [false, true] {
        let mut wrong: std::collections::BTreeSet<&str> = Default::default();
        let (file, _) = project_with_cloud(&format!("ground-meanwhile-{way:?}-{opening}"), 30);
        let mut h = harness(load(&file), false);
        let ctx = h.ctx.clone();
        let until = |h: &mut Harness<'_, App>, done: &mut dyn FnMut(&mut Ready) -> bool| {
            let t = Instant::now();
            while !done(h.state_mut().ready().unwrap()) {
                assert!(t.elapsed() < Duration::from_secs(120), "{way:?}");
                h.step();
                std::thread::sleep(Duration::from_millis(2));
            }
        };
        let settled = |r: &mut Ready| {
            r.model.checks_wait().is_none() && !r.lidar_ground.running() && !r.lidar_ground_again
        };
        if way == Way::Undo {
            // A ground point put 1.5 m higher, to be undone below.
            let r = h.state_mut().ready().unwrap();
            let p = *r.model.points.iter().find(|p| p.1 == 2).unwrap();
            let mut form = crate::lidar_edit::PointsForm::of(&r.model, &[p]).unwrap();
            form.points[0].xyz[2] += 1.5;
            r.editor = Some(crate::editors::Form::Points(form));
            h.run_steps(2);
            h.get_by_label("Apply").click();
            h.run_steps(3);
        }
        until(&mut h, &mut { settled });
        // A ground is being made, its answer held back: at the opening the
        // first one, else that of other routes (one in pieces is there).
        let (go, held) = std::sync::mpsc::channel::<()>();
        let (old, revision) = {
            let r = h.state_mut().ready().unwrap();
            let old = of_before(&r.model, opening);
            let of = old.clone();
            r.lidar_ground.start(&ctx, move || {
                let _ = held.recv();
                Ok(crate::lidar_edit::GroundMade::of(of))
            });
            r.model.ground = (!opening).then(|| of_before(&r.model, false));
            r.model.ground_tiles = None;
            r.model.ground_from_lidar = !opening;
            r.lidar_ground_tried = Some((
                r.model.revisions.ground_points,
                r.model.scheme.codes_with_role("ground"),
            ));
            r.model.ground_wait = Some(crate::model::GroundWait::Making);
            r.clearances.rules = Some(Ok(ohl_clearance::RuleSet::ground(100.0).rules));
            (old, r.model.revision())
        };
        h.step();
        // The points change.
        let before = {
            let r = h.state_mut().ready().unwrap();
            assert!(r.model.ground_waits().is_some(), "{way:?} {opening}");
            match way {
                Way::Scheme => {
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
                    r.model.use_class_scheme(Some(chosen)).unwrap();
                    crate::lidar_edit::scheme_changed(r, &was);
                }
                Way::Import => crate::cloud_reload::start(&ctx, r),
                Way::Undo => {
                    r.model.can_edit().expect_err("no edit meanwhile");
                    assert!(r.perform(crate::edit::Action::Undo), "{:?}", r.status);
                }
            }
            r.model.revisions.ground_points
        };
        if way == Way::Import {
            until(&mut h, &mut |r| !r.cloud_reload.running());
            let r = h.state_mut().ready().unwrap();
            assert_ne!(r.model.revisions.ground_points, before);
        }
        let out_of_date = |r: &mut Ready| {
            let changed = revision.changed(&r.model.revision(), Uses::LINE_GROUND);
            changed.as_deref() == Some("the ground")
        };
        if !out_of_date(h.state_mut().ready().unwrap()) {
            wrong.insert("a result of before is current after the change");
        }
        h.step();
        assert!(h.state_mut().ready().unwrap().lidar_ground_again);
        // The one begun before arrives, then the one of the points now: no
        // frame between where anything could compute with the first.
        go.send(()).unwrap();
        let mut look = |r: &mut Ready| {
            let came = (r.model.ground.as_ref()).is_some_and(|g| std::sync::Arc::ptr_eq(g, &old));
            if came || r.lidar_ground_again {
                match r.model.checks_wait() {
                    Some(why) => {
                        assert!(why.contains("still being made"), "{why}");
                        assert_eq!(r.model.can_edit().unwrap_err(), why);
                    }
                    None => {
                        wrong.insert("nothing waits, on the ground of before");
                    }
                }
                crate::app::start_clearance_check(&ctx, r);
                if r.clearances.running() {
                    wrong.insert("a check runs on the ground of before");
                }
            }
            came
        };
        until(&mut h, &mut look);
        until(&mut h, &mut |r| {
            look(r);
            settled(r)
        });
        // It is that of the project opened anew, but for the scheme, which
        // is the user's.
        let r = h.state_mut().ready().unwrap();
        let mut anew = load(&file);
        if way == Way::Scheme {
            let mut sources = anew.sources.clone();
            sources.class_scheme = Some(file.with_file_name("chosen.ohlc"));
            anew = model::load(sources, &|_| {}).unwrap();
        }
        let (now, anew) = (r.model.ground.as_ref().unwrap(), anew.ground.unwrap());
        assert_eq!(now.points(), anew.points(), "{way:?} {opening}");
        if !out_of_date(r) {
            wrong.insert("a result of before is current on the new ground");
        }
        assert!(
            wrong.is_empty(),
            "{way:?}, at the opening: {opening}: {wrong:?}"
        );
    }
}

/// From the end of an import on what needs the points or their ground waits:
/// they are of before it until they are read again.
#[test]
fn nothing_runs_between_an_import_and_its_points() {
    let (file, _) = project_with_cloud("after-import", 30);
    let mut h = harness(load(&file), false);
    h.run_steps(3);
    let ctx = h.ctx.clone();
    let r = h.state_mut().ready().unwrap();
    assert_eq!(r.model.checks_wait(), None);
    crate::cloud_reload::start(&ctx, r);
    let why = r.model.checks_wait().expect("waits");
    assert!(why.contains("read again after the import"), "{why}");
    assert_eq!(r.model.can_edit().unwrap_err(), why);
}

#[test]
fn a_class_scheme_chosen_while_the_ground_is_made() {
    never_computed_with_the_ground_of_before(Way::Scheme);
}

#[test]
fn points_imported_while_the_ground_is_made() {
    never_computed_with_the_ground_of_before(Way::Import);
}

#[test]
fn an_edit_undone_while_the_ground_is_made() {
    never_computed_with_the_ground_of_before(Way::Undo);
}

/// Every ground point given another class: no ground any more, and the one
/// of before is not computed with (until 2026-12-28 it stayed the ground).
#[test]
fn a_ground_without_points_any_more_goes() {
    let (file, _) = project_with_cloud("ground-goes", 30);
    let mut h = harness(load(&file), false);
    h.run_steps(3);
    {
        let r = h.state_mut().ready().unwrap();
        assert!(r.model.ground.is_some());
        let mut scheme = r.model.scheme.clone();
        for c in &mut scheme.classes {
            c.roles.retain(|r| r != "ground");
            if c.code == 6 {
                c.roles.push("ground".into());
            }
        }
        let chosen = file.with_file_name("chosen.ohlc");
        std::fs::write(&chosen, scheme.to_toml()).unwrap();
        let was = r.model.scheme.codes_with_role("ground");
        r.model.use_class_scheme(Some(chosen)).unwrap();
        crate::lidar_edit::scheme_changed(r, &was);
        assert!(r.model.checks_wait().is_some());
    }
    let t = Instant::now();
    loop {
        h.step();
        let r = h.state_mut().ready().unwrap();
        if r.model.checks_wait().is_none() {
            break;
        }
        assert!(t.elapsed() < Duration::from_secs(120));
    }
    h.run_steps(5);
    let r = h.state_mut().ready().unwrap();
    assert!(r.model.ground.is_none() && r.model.ground_waits().is_none());
    assert!(!r.lidar_ground.running() && !r.lidar_ground_again);
}

/// A second import ends while the points of the first are still being read
/// again: those of the second are read (its reading was not begun).
#[test]
fn the_points_of_a_second_import_are_read_too() {
    let (file, _) = project_with_cloud("second-import", 30);
    let mut h = harness(load(&file), false);
    h.run_steps(2);
    let ctx = h.ctx.clone();
    let (go, held) = std::sync::mpsc::channel::<()>();
    {
        let r = h.state_mut().ready().unwrap();
        r.cloud_reload.start(&ctx, move || {
            let _ = held.recv();
            Err("of the first import".into())
        });
        crate::cloud_reload::start(&ctx, r);
    }
    go.send(()).ok();
    let revision = h.state_mut().ready().unwrap().model.revisions.points;
    let t = Instant::now();
    while h.state_mut().ready().unwrap().cloud_reload.running() {
        assert!(t.elapsed() < Duration::from_secs(120));
        h.step();
    }
    let r = h.state_mut().ready().unwrap();
    assert_ne!(r.model.revisions.points, revision, "{:?}", r.status);
    assert!(r.model.counts_wait.is_none(), "{:?}", r.status);
}

/// How long what needs the ground waits on a long line: 20 km, 5 points a
/// square metre within 100 m of it, all invented. The ground made the first
/// time (as after another choice of ground classes), then after one point
/// was put higher, the other pieces taken from the folder of those kept.
///
/// ```text
/// cargo test -p ohl-app the_wait_on_a_long_line -- --ignored --nocapture
/// ```
#[test]
#[ignore = "timing: by hand, some minutes"]
fn the_wait_on_a_long_line() {
    let first = crate::tests::synthetic_project("ground-wait-long");
    let file = first.sources.file.clone();
    ohl_io::ground_file::begin(Some(&file.with_file_name("grounds")));
    let mut line = first.line.clone();
    drop(first);
    for s in &mut line.structures {
        let p = s.position;
        *s = s.moved_to([p[0] * 16.0, p[1] * 16.0, p[2]]);
    }
    let at: Vec<[f64; 3]> = line.structures[..5].iter().map(|s| s.position).collect();
    let mut points = Vec::new();
    for w in at.windows(2) {
        let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
        let long = d[0].hypot(d[1]);
        let step = 0.45;
        for i in 0..(long / step) as u32 {
            for j in 0..(200.0 / step) as u32 {
                let (a, b) = (f64::from(i) * step, f64::from(j) * step - 100.0);
                let x = w[0][0] + (d[0] * a - d[1] * b) / long;
                let y = w[0][1] + (d[1] * a + d[0] * b) / long;
                points.push(ohl_lidar::LidarPoint {
                    x,
                    y,
                    z: 500.0 + 3.0 * (x / 90.0).sin() + f64::from((i * 7 + j * 13) % 10) / 100.0,
                    class: 2,
                    intensity: 0,
                    return_number: 1,
                    number_of_returns: 1,
                });
            }
        }
    }
    let n = points.len();
    let budget = ohl_core::budget::Budget::new();
    ohl_pointcloud::Store::open(&file)
        .unwrap()
        .import_points("c", "", None, 64.0, 0.001, points, &budget)
        .unwrap();
    let mut m = load_budget(&file, Some(0), 100_000);
    // (Longer in memory only: the project's own is put back for its edit.)
    let own = std::mem::replace(&mut m.line, line.clone());
    assert!(m.ground.is_none() && m.ground_waits().is_some());
    let mut h = harness(m, false);
    let waited = |h: &mut Harness<'_, App>| {
        let t = Instant::now();
        while h
            .state_mut()
            .ready()
            .unwrap()
            .model
            .ground_waits()
            .is_some()
        {
            assert!(t.elapsed() < Duration::from_secs(1200));
            h.step();
            std::thread::sleep(Duration::from_millis(5));
        }
        t.elapsed()
    };
    let all = waited(&mut h);
    let r = h.state_mut().ready().unwrap();
    let g = r.model.ground.clone().expect("the ground");
    println!(
        "{n} points, {} pieces, {} triangles: {all:.1?}",
        g.pieces().len(),
        g.num_triangles()
    );
    let p = *r.model.points.iter().find(|p| p.1 == 2).unwrap();
    let mut form = crate::lidar_edit::PointsForm::of(&r.model, &[p]).unwrap();
    form.points[0].xyz[2] += 1.5;
    let (what, command) = form.command().unwrap();
    r.model.line = own;
    assert!(r.perform(crate::edit::Action::Command { what, command }));
    r.model.line = line;
    h.step();
    let one = waited(&mut h);
    let r = h.state_mut().ready().unwrap();
    assert!(!r.model.ground.as_ref().unwrap().same_ground(&g));
    println!("after one point changed: {one:.1?}");
}
