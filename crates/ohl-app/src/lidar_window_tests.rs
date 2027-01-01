// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The LiDAR editing window (O41 phase 2): the tool taken (the camera
//! left where it is, nothing opened), an area's corners clicked, Enter
//! opening the window with it, the preview, withhold, restore, class
//! change and crop applied as one undo step each, a split into actions.

use std::time::{Duration, Instant};

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use ohl_pointcloud::select::{Filter, Op, Picked, Step};

use crate::app::App;
use crate::lidar_tests::{harness, load, project_with_cloud, stored};
use crate::lidar_window::{Action, LidarWindow, split_changes};
use crate::selection::Selection;
use crate::tools::Tool;

/// Frames stepped until the window's job is done and its answer taken.
fn wait(h: &mut Harness<'_, App>) {
    let t = Instant::now();
    loop {
        let r = h.state_mut().ready().unwrap();
        let busy =
            r.lidar_window.as_ref().is_some_and(|w| w.job.is_some()) || r.points_run.is_some();
        if !busy {
            break;
        }
        assert!(t.elapsed() < Duration::from_secs(60), "the job ends");
        std::thread::sleep(Duration::from_millis(20));
        h.run_steps(1);
    }
    h.run_steps(2);
}

fn window<'a>(h: &'a mut Harness<'_, App>) -> &'a mut LidarWindow {
    h.state_mut()
        .ready()
        .unwrap()
        .lidar_window
        .as_mut()
        .unwrap()
}

/// Preview, then Apply, of the window as it is; the points changed.
fn preview_and_apply(h: &mut Harness<'_, App>) -> u64 {
    {
        let r = h.state_mut().ready().unwrap();
        let w = r.lidar_window.as_mut().unwrap();
        w.start(&r.model, true).unwrap();
    }
    wait(h);
    let n = {
        let w = window(h);
        let p = w.current_preview().expect("previewed");
        p.counts.total()
    };
    {
        let r = h.state_mut().ready().unwrap();
        let w = r.lidar_window.as_mut().unwrap();
        w.start(&r.model, false).unwrap();
    }
    wait(h);
    n
}

#[test]
fn the_lidar_window_selects_by_area_and_class_and_acts_as_one_undo_step() {
    let (file, o) = project_with_cloud("lidar-window", 30);
    let before = stored(&file);
    let mut h = harness(load(&file), false);
    h.run();
    // Taking the tool opens nothing (2026-12-15).
    h.state_mut().ready().unwrap().hotbar.hold(Tool::LidarEdit);
    h.run();
    assert!(h.state_mut().ready().unwrap().lidar_window.is_none());
    // Four corners clicked, closed: the points with x < o.x (15 columns
    // of 30, the rounding of the cloud's coordinates aside) and of class
    // 5.
    let corners = [
        [o[0] - 40.0, o[1] - 40.0, o[2]],
        [o[0] - 0.5, o[1] - 40.0, o[2]],
        [o[0] - 0.5, o[1] + 40.0, o[2]],
        [o[0] - 40.0, o[1] + 40.0, o[2]],
    ];
    for c in corners {
        let r = h.state_mut().ready().unwrap();
        r.use_tool(crate::selection::Use {
            target: Selection::None,
            at: Some(c),
            on: None,
        });
    }
    h.run();
    assert_eq!(window(&mut h).corners.len(), 4);
    assert!(!window(&mut h).open, "no window before Enter");
    assert_eq!(
        h.state_mut().ready().unwrap().view3d.draft.len(),
        5,
        "drawn closed"
    );
    // Enter: the area closed, the window open with it.
    crate::tests::press(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    {
        let w = window(&mut h);
        assert!(w.open && w.drawing.is_none() && w.corners.is_empty());
        assert_eq!(
            w.selection.steps[0]
                .filter
                .area
                .as_ref()
                .unwrap()
                .corners
                .len(),
            4
        );
    }
    window(&mut h).selection.steps[0].filter.classes = Some(vec![5]);
    // The expected points, from the store's own points.
    let all: Vec<_> = {
        let store = ohl_pointcloud::Store::open(&file).unwrap();
        let cloud = store.cloud(Some("c")).unwrap();
        let mut v = Vec::new();
        store
            .visit(
                &cloud,
                None,
                None,
                &ohl_core::budget::Budget::new(),
                &mut |x, y, z, c| v.push((x, y, z, c)),
            )
            .unwrap();
        v
    };
    let want = all.iter().filter(|p| p.0 <= o[0] - 0.5 && p.3 == 5).count() as u64;
    assert!(want > 50, "{want}");
    // Apply needs a preview first.
    {
        let r = h.state_mut().ready().unwrap();
        let w = r.lidar_window.as_mut().unwrap();
        assert!(w.current_preview().is_none());
    }
    let n = preview_and_apply(&mut h);
    assert_eq!(n, want);
    {
        let r = h.state_mut().ready().unwrap();
        assert_eq!(r.model.withheld_counts, vec![(5, want)], "{:?}", r.status);
        assert!(
            r.lidar_window.as_ref().unwrap().preview.is_none(),
            "out of date"
        );
    }
    // Restore the withheld points of the area: all of them back.
    window(&mut h).action = Some(Action::Restore);
    let n = preview_and_apply(&mut h);
    assert_eq!(n, want);
    assert!(
        h.state_mut()
            .ready()
            .unwrap()
            .model
            .withheld_counts
            .is_empty()
    );
    // Undo twice (the restore, the withhold): every stored byte back.
    for _ in 0..2 {
        h.state_mut()
            .ready()
            .unwrap()
            .perform(crate::edit::Action::Undo);
        crate::tests::settle(&mut h);
    }
    assert_eq!(stored(&file), before, "every stored byte back");
    // A class change: class 5 in the area to 7 (those of class 7 already
    // stay); undone in one step.
    window(&mut h).action = Some(Action::ChangeClass(7));
    let n = preview_and_apply(&mut h);
    assert_eq!(n, want);
    {
        let r = h.state_mut().ready().unwrap();
        assert!(
            r.model.class_counts.contains(&(7, want)),
            "{:?}",
            r.model.class_counts
        );
        r.perform(crate::edit::Action::Undo);
    }
    crate::tests::settle(&mut h);
    assert_eq!(stored(&file), before);
    // Crop to the area's class 5 points: every other point withheld.
    window(&mut h).action = Some(Action::Crop);
    let n = preview_and_apply(&mut h);
    assert_eq!(n, all.len() as u64 - want);
    {
        let r = h.state_mut().ready().unwrap();
        let kept: u64 = r.model.class_counts.iter().map(|c| c.1).sum();
        assert_eq!(kept, want);
        r.perform(crate::edit::Action::Undo);
    }
    crate::tests::settle(&mut h);
    assert_eq!(stored(&file), before);
    // An inverted empty selection holds every point; Escape closes the
    // window, nothing changed, the tool given up.
    {
        let w = window(&mut h);
        w.selection.steps.clear();
        w.selection.invert = true;
        w.action = Some(Action::Withhold);
    }
    {
        let r = h.state_mut().ready().unwrap();
        let w = r.lidar_window.as_mut().unwrap();
        w.start(&r.model, true).unwrap();
    }
    wait(&mut h);
    assert_eq!(
        window(&mut h).current_preview().unwrap().counts.total(),
        all.len() as u64
    );
    h.key_press(eframe::egui::Key::Escape);
    h.run();
    {
        let r = h.state_mut().ready().unwrap();
        assert!(r.lidar_window.is_none(), "Escape cancels");
        assert_eq!(r.hotbar.tool(), Tool::LidarEdit, "the tool stays held");
    }
    h.key_press(eframe::egui::Key::Escape);
    h.run();
    assert_eq!(
        h.state_mut().ready().unwrap().hotbar.tool(),
        Tool::Select,
        "the next Escape leaves it"
    );
    assert_eq!(stored(&file), before);
}

/// A selection larger than one action takes is split block by block into
/// actions of at most that many points, each block's points from the
/// highest index down; nothing to change gives no action.
#[test]
fn a_large_selection_splits_by_area() {
    use ohl_pointcloud::edit::StoredPoint;
    let p = |x: i64, class: u8| StoredPoint {
        xyz: [x, 0, 0],
        class,
        intensity: 0,
        returns: 0,
        withheld: false,
    };
    let picked = vec![
        Picked {
            block: (0, 0, 2),
            points: (0..5).map(|i| (i, p(i as i64, 2))).collect(),
        },
        Picked {
            block: (1, 0, 2),
            points: (0..4).map(|i| (i, p(100 + i as i64, 2))).collect(),
        },
    ];
    let actions = split_changes(&picked, Action::Withhold, 3);
    assert_eq!(actions.iter().map(Vec::len).collect::<Vec<_>>(), [3, 3, 3]);
    let order: Vec<(i64, u64)> = actions
        .iter()
        .flatten()
        .map(|c| (c.from.xyz[0], c.from.index.unwrap()))
        .collect();
    assert_eq!(
        order,
        [
            (4, 4),
            (3, 3),
            (2, 2),
            (1, 1),
            (0, 0),
            (103, 3),
            (102, 2),
            (101, 1),
            (100, 0)
        ]
    );
    assert!(actions.iter().flatten().all(|c| c.to.withheld));
    // Already of the new class: nothing.
    assert!(split_changes(&picked, Action::ChangeClass(2), 3).is_empty());
    // A step of the window's own.
    let w = LidarWindow::new();
    assert_eq!(
        w.selection.steps,
        vec![Step {
            op: Op::Add,
            filter: Filter::default()
        }]
    );
}

/// Measured (O41 phase 2): the selection's evaluation (the preview's
/// count, Apply's reading) for areas of about 10⁵ and 10⁶ points with a
/// height band, on the synthetic country's sample cloud (4 tiles of
/// 256 m, 16 points/m²); the window's frame time while a preview runs.
/// Run by hand: `cargo test --release -p ohl-app measure_lidar_selection
/// -- --ignored --nocapture`.
#[test]
#[ignore]
fn measure_lidar_selection() {
    use ohl_pointcloud::select::{Area, Band, Of, Selection, Surface};
    let (file, _) = project_with_cloud("measure-selection", 4);
    let mut store = ohl_pointcloud::Store::open(&file).unwrap();
    store.delete_cloud("c").unwrap();
    let o = load(&file).origin;
    let corners = [[0.0, 0.0], [256.0, 0.0], [0.0, 256.0], [256.0, 256.0]];
    let points: Vec<ohl_lidar::LidarPoint> = corners
        .iter()
        .flat_map(|c| ohl_synth::lidar_tile(1, *c, 16.0))
        .map(|mut p| {
            p.x += o[0] - 256.0;
            p.y += o[1] - 256.0;
            p
        })
        .collect();
    let budget = ohl_core::budget::Budget::new();
    store
        .import_points("c", "", None, 64.0, 0.001, points, &budget)
        .unwrap();
    let cloud = store.cloud(Some("c")).unwrap();
    store.build_lod(&cloud, &budget, |_, _| {}).unwrap();
    // The ground: the lowest point per cell of class 2, as the project
    // builds it.
    let build = crate::surfaces::LidarBuild::default();
    let mut lowest = ohl_lidar::LowestPerCell::new(Some(build.cell));
    store
        .visit(&cloud, None, Some(&[2]), &budget, &mut |x, y, z, _| {
            lowest.add(x, y, z)
        })
        .unwrap();
    let ground = std::sync::Arc::new(lowest.terrain(Some(build.max_edge)).unwrap());
    let g = ground.clone();
    let surface = move |x: f64, y: f64| g.height(x, y);
    let surfaces: [(&str, &dyn Surface); 1] = [("ground", &surface)];
    println!("cloud: {} points", cloud.points);
    for half in [40.0, 125.0] {
        // A diamond (edges across the blocks) round the cloud's centre,
        // −2 to 60 m above the ground (the ground points in it too).
        let diamond = Area {
            corners: vec![
                [o[0] - half * 1.4, o[1]],
                [o[0], o[1] - half * 1.4],
                [o[0] + half * 1.4, o[1]],
                [o[0], o[1] + half * 1.4],
            ],
            inside: true,
        };
        let one = |band: Option<Band>| Selection {
            steps: vec![Step {
                op: Op::Add,
                filter: Filter {
                    area: Some(diamond.clone()),
                    band,
                    ..Filter::default()
                },
            }],
            invert: false,
        };
        let area = one(None);
        let sel = one(Some(Band {
            surface: "ground".into(),
            from: -2.0,
            to: 60.0,
        }));
        let t = Instant::now();
        let (c0, _) = store
            .select("c", &area, &surfaces, Of::Points, false, None)
            .unwrap();
        let count_area = t.elapsed();
        let t = Instant::now();
        let (c1, _) = store
            .select("c", &sel, &surfaces, Of::Points, false, None)
            .unwrap();
        let count_band = t.elapsed();
        let t = Instant::now();
        let (c2, picked) = store
            .select("c", &sel, &surfaces, Of::Points, true, None)
            .unwrap();
        let collect = t.elapsed();
        let t = Instant::now();
        let actions = split_changes(&picked, Action::Withhold, ohl_session::points::MAX_ACTION);
        let changes = t.elapsed();
        assert_eq!(c1.total(), c2.total());
        println!(
            "area {} points: count {count_area:.3?} ({} read, {} whole, {} skipped); with the \
             band {} points: count {count_band:.3?}, read for Apply {collect:.3?}, changes made \
             {changes:.3?} ({} action)",
            c0.total(),
            c0.blocks_read,
            c0.blocks_whole,
            c0.blocks_skipped,
            c1.total(),
            actions.len()
        );
    }
    drop(store);
    // The window's frame time while a preview of the whole cloud with
    // the band runs.
    let mut h = harness(load(&file), false);
    h.run();
    h.state_mut().ready().unwrap().hotbar.hold(Tool::LidarEdit);
    h.run();
    {
        let r = h.state_mut().ready().unwrap();
        let w = r.lidar_window.as_mut().unwrap();
        w.drawing = None;
        w.selection.steps[0].filter.band = Some(Band {
            surface: crate::lidar_window::GROUND.into(),
            from: 0.2,
            to: 60.0,
        });
        w.start(&r.model, true).unwrap();
    }
    let mut frames = Vec::new();
    let t = Instant::now();
    while window(&mut h).job.is_some() {
        assert!(t.elapsed() < Duration::from_secs(120));
        let f = Instant::now();
        h.run_steps(1);
        frames.push(f.elapsed());
        std::thread::sleep(Duration::from_millis(10));
    }
    frames.sort();
    let p = window(&mut h).preview.clone().unwrap();
    println!(
        "preview of the whole cloud with the band: {} points in {:.3?}; {} frames meanwhile, \
         median {:.2?}, slowest {:.2?}",
        p.counts.total(),
        p.took,
        frames.len(),
        frames.get(frames.len() / 2).copied().unwrap_or_default(),
        frames.last().copied().unwrap_or_default()
    );
}

/// The Clean section (O41 phase 3): duplicates planted in the project's
/// cloud found per kind and class, a pair gone to (both points selected),
/// the exact copies withheld as one undo step with the first imported
/// kept, the result then out of date, a new search finding none; undone:
/// every stored byte back.
#[test]
fn duplicates_found_checked_and_withheld_as_one_undo_step() {
    use ohl_pointcloud::dedup::Kind;
    let (file, o) = project_with_cloud("lidar-dedup", 30);
    plant_duplicates(&file);
    let before = stored(&file);
    let mut h = harness(load(&file), false);
    h.run();
    // The tool taken, an area's three corners and Enter: the window open.
    h.state_mut().ready().unwrap().hotbar.hold(Tool::LidarEdit);
    h.run();
    for c in [[-10.0, -10.0], [10.0, -10.0], [10.0, 10.0]] {
        corner(&mut h, [o[0] + c[0], o[1] + c[1], o[2]]);
    }
    crate::tests::press(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(window(&mut h).open);
    {
        let r = h.state_mut().ready().unwrap();
        let w = r.lidar_window.as_mut().unwrap();
        w.clean.start(&r.model).unwrap();
    }
    let t = Instant::now();
    while window(&mut h).clean.search.is_some() {
        assert!(t.elapsed() < Duration::from_secs(60), "the search ends");
        std::thread::sleep(Duration::from_millis(20));
        h.run_steps(1);
    }
    h.run_steps(2);
    let found = window(&mut h).clean.found.clone().expect("found");
    let r = &found.report;
    let map = |v: &[(u8, u64)]| {
        v.iter()
            .copied()
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    assert_eq!(r.exact, map(&[(2, 3)]));
    assert_eq!(r.other_class, map(&[(5, 1), (6, 1)]));
    assert_eq!(r.near, map(&[(2, 2)]));
    assert_eq!(r.points, 30 * 30 + 5);
    // A pair gone to: both points selected, the camera close.
    {
        let ready = h.state_mut().ready().unwrap();
        let e = r.examples.iter().find(|e| e.kind == Kind::Near).unwrap();
        let pair = crate::lidar_clean::pair(&ready.model, &found.cloud, e);
        ready.go_to_all(pair.clone());
        assert_eq!(ready.selection, pair[0]);
        assert_eq!(ready.model.selected_also, vec![pair[1].clone()]);
        for (s, p) in pair.iter().zip([e.a, e.b]) {
            let Selection::LidarPoint((q, c)) = s else {
                panic!("a LiDAR point")
            };
            let at = crate::selection::lidar_xyz(&ready.model, q);
            let want = p.position(&found.cloud);
            assert!(
                (0..3).all(|k| (at[k] - want[k]).abs() < 0.0006),
                "{at:?} {want:?}"
            );
            assert_eq!(*c, p.class);
        }
    }
    // Withheld: one action, the copies of the later intensity.
    let actions = window(&mut h).clean.actions().unwrap();
    assert_eq!(actions.len(), 1);
    {
        let ready = h.state_mut().ready().unwrap();
        for (what, command) in actions {
            assert!(what.contains("first imported"));
            assert!(ready.perform(crate::edit::Action::Command { what, command }));
        }
    }
    crate::tests::settle(&mut h);
    {
        let ready = h.state_mut().ready().unwrap();
        assert_eq!(ready.model.withheld_counts, vec![(2, 3)]);
        let w = ready.lidar_window.as_ref().unwrap();
        assert!(!w.clean.current(&ready.model), "out of date");
    }
    let store = ohl_pointcloud::Store::open(&file).unwrap();
    let kept = store.withheld_block_points("c", &[]).unwrap();
    assert!(kept.is_empty());
    let (again, none) = store.duplicates("c", 0.005, true, None).unwrap();
    assert_eq!(again.total(Kind::Exact), 0);
    assert!(none.is_empty());
    assert_eq!(again.near, r.near, "near points stay");
    // Every withheld point is a copy of the later intensity.
    let cloud = store.cloud(Some("c")).unwrap();
    let blocks: Vec<(i64, i64, u8)> = store
        .withheld_blocks(&cloud)
        .unwrap()
        .into_iter()
        .map(|b| (b.0, b.1, b.2))
        .collect();
    let withheld: Vec<_> = store
        .withheld_block_points("c", &blocks)
        .unwrap()
        .into_iter()
        .flatten()
        .collect();
    assert_eq!(withheld.len(), 3);
    assert!(withheld.iter().all(|p| p.intensity == 999));
    drop(store);
    h.state_mut()
        .ready()
        .unwrap()
        .perform(crate::edit::Action::Undo);
    crate::tests::settle(&mut h);
    assert_eq!(stored(&file), before, "every stored byte back");
}

/// Writes the measurement cloud of O41 phase 3 into the project file
/// `$OHL_MEASURE_CLOUD` (made): the synthetic country's LiDAR sample (four
/// tiles of 256 m at 16 points per m², 4 194 304 points, as phase 2
/// measured on), then planted, imported after it: an exact copy of every
/// 1000th point, a copy of every 3001st of another class, a point 3 mm
/// above every 2003rd. Measured with the release `ohl pointcloud dedup`
/// and `ohl pointcloud import --overlap` (docs/development/performance.md).
#[test]
#[ignore = "makes the measurement cloud: OHL_MEASURE_CLOUD=FILE cargo test … --ignored"]
fn make_measure_duplicates_cloud() {
    let Ok(out) = std::env::var("OHL_MEASURE_CLOUD") else {
        return;
    };
    let out = std::path::PathBuf::from(out);
    std::fs::remove_file(&out).ok();
    let corners = [[0.0, 0.0], [256.0, 0.0], [0.0, 256.0], [256.0, 256.0]];
    let points: Vec<ohl_lidar::LidarPoint> = corners
        .iter()
        .flat_map(|c| ohl_synth::lidar_tile(1, *c, 16.0))
        .map(|mut p| {
            p.x += 2_600_000.0;
            p.y += 1_200_000.0;
            p
        })
        .collect();
    let mut extra = Vec::new();
    for (k, p) in points.iter().enumerate() {
        if k % 1000 == 0 {
            extra.push(ohl_lidar::LidarPoint {
                intensity: p.intensity ^ 1,
                ..*p
            });
        }
        if k % 3001 == 0 {
            extra.push(ohl_lidar::LidarPoint {
                class: if p.class == 6 { 7 } else { 6 },
                ..*p
            });
        }
        if k % 2003 == 0 {
            extra.push(ohl_lidar::LidarPoint {
                z: p.z + 0.003,
                ..*p
            });
        }
    }
    let budget = ohl_core::budget::Budget::new();
    let mut store = ohl_pointcloud::Store::open(&out).unwrap();
    for pts in [points, extra] {
        store
            .import_points("c", "", None, 64.0, 0.001, pts, &budget)
            .unwrap();
    }
    println!(
        "{}: {} points",
        out.display(),
        store.cloud(Some("c")).unwrap().points
    );
}

/// Plants duplicates in cloud "c" of `file` (imported after its points):
/// three exact copies (class 2, another intensity), a class-5 point copied
/// as class 6, a class-2 point 4 mm above another.
pub(crate) fn plant_duplicates(file: &std::path::Path) {
    let mut ours: Vec<ohl_lidar::LidarPoint> = Vec::new();
    {
        let store = ohl_pointcloud::Store::open(file).unwrap();
        let cloud = store.cloud(Some("c")).unwrap();
        store
            .visit(
                &cloud,
                None,
                None,
                &ohl_core::budget::Budget::new(),
                &mut |x, y, z, c| {
                    ours.push(ohl_lidar::LidarPoint {
                        x,
                        y,
                        z,
                        class: c,
                        intensity: 0,
                        return_number: 1,
                        number_of_returns: 1,
                    })
                },
            )
            .unwrap();
    }
    let twos: Vec<_> = ours.iter().filter(|p| p.class == 2).copied().collect();
    let five = *ours.iter().find(|p| p.class == 5).unwrap();
    let mut extra: Vec<ohl_lidar::LidarPoint> = twos[..3]
        .iter()
        .map(|p| ohl_lidar::LidarPoint {
            intensity: 999,
            ..*p
        })
        .collect();
    extra.push(ohl_lidar::LidarPoint { class: 6, ..five });
    extra.push(ohl_lidar::LidarPoint {
        z: twos[10].z + 0.004,
        ..twos[10]
    });
    ohl_pointcloud::Store::open(file)
        .unwrap()
        .import_points(
            "c",
            "",
            None,
            64.0,
            0.001,
            extra,
            &ohl_core::budget::Budget::new(),
        )
        .unwrap();
}

/// A click of the tool at `at` (the ground there).
fn corner(h: &mut Harness<'_, App>, at: [f64; 3]) {
    let r = h.state_mut().ready().unwrap();
    r.use_tool(crate::selection::Use {
        target: Selection::None,
        at: Some(at),
        on: None,
    });
    h.run();
}

/// Escape steps back one level at a time (2026-12-14, the window opened
/// by Enter since 2026-12-15): the corners being clicked before the
/// window opens, a box being drawn, the LiDAR points window over the
/// tool's, the corners of an area drawn again, the window (the tool stays
/// held; corners and Enter open it again), the tool.
#[test]
fn escape_steps_back_one_level_at_a_time() {
    use crate::tests::press;
    let (file, o) = project_with_cloud("lidar-escape", 30);
    let mut h = harness(load(&file), false);
    h.run();
    h.state_mut().show_tab(crate::app::Tab::Profile);
    h.run();
    h.state_mut().ready().unwrap().hotbar.hold(Tool::LidarEdit);
    h.run();
    let esc = |h: &mut Harness<'_, App>| press(h, egui::Key::Escape, egui::Modifiers::NONE);
    let enter = |h: &mut Harness<'_, App>| press(h, egui::Key::Enter, egui::Modifiers::NONE);
    // (tool, the window: shown, drawing, corners; an object's window
    // open; the mouse not captured)
    let state = |h: &mut Harness<'_, App>| {
        let r = h.state_mut().ready().unwrap();
        (
            r.hotbar.tool(),
            r.lidar_window
                .as_ref()
                .map(|w| (w.open, w.drawing, w.corners.len())),
            r.editor.is_some(),
            r.view3d.no_capture,
        )
    };
    assert_eq!(
        state(&mut h),
        (Tool::LidarEdit, None, false, true),
        "nothing open; no capture while the tool is held"
    );
    // The corners being clicked, no window: given up only.
    corner(&mut h, [o[0] - 10.0, o[1] - 10.0, o[2]]);
    corner(&mut h, [o[0] + 10.0, o[1] - 10.0, o[2]]);
    assert_eq!(state(&mut h).1, Some((false, Some(0), 2)));
    esc(&mut h);
    assert_eq!(state(&mut h), (Tool::LidarEdit, None, false, true));
    assert!(
        h.state_mut().ready().unwrap().view3d.draft.is_empty(),
        "no longer drawn"
    );
    // Three corners and Enter: the window open.
    for c in [[-10.0, -10.0], [10.0, -10.0], [10.0, 10.0]] {
        corner(&mut h, [o[0] + c[0], o[1] + c[1], o[2]]);
    }
    enter(&mut h);
    assert_eq!(state(&mut h).1, Some((true, None, 0)));
    // The LiDAR points window of a box over the tool's, a box being drawn
    // in the profile: the box first, then that window.
    {
        let r = h.state_mut().ready().unwrap();
        let drawn: Vec<_> = r.model.points.iter().take(20).copied().collect();
        let f = crate::lidar_edit::PointsForm::of(&r.model, &drawn).unwrap();
        r.editor = Some(crate::editors::Form::Points(f));
    }
    h.run();
    {
        let r = h.state_mut().ready().unwrap();
        let at = r.profile.rect.unwrap().center();
        r.profile.area = Some(crate::area::AreaDrag {
            lasso: false,
            points: vec![at, at + egui::vec2(40.0, 30.0)],
        });
        r.status = None;
    }
    esc(&mut h);
    {
        let r = h.state_mut().ready().unwrap();
        assert!(r.profile.area.is_none(), "the box given up");
        assert!(
            !r.status
                .as_ref()
                .is_some_and(|s| s.0.contains("in the box")),
            "and not taken: {:?}",
            r.status
        );
    }
    assert_eq!(
        state(&mut h),
        (Tool::LidarEdit, Some((true, None, 0)), true, true)
    );
    esc(&mut h);
    assert_eq!(
        state(&mut h),
        (Tool::LidarEdit, Some((true, None, 0)), false, true),
        "the LiDAR points window closed, the tool's stays"
    );
    // The area drawn again (Draw again), a corner clicked: Escape gives
    // up that drawing only, the area drawn before stays.
    window(&mut h).drawing = Some(0);
    corner(&mut h, [o[0], o[1], o[2]]);
    assert!(window(&mut h).drawing_to_give_up());
    esc(&mut h);
    assert_eq!(state(&mut h).1, Some((true, None, 0)));
    assert_eq!(
        window(&mut h).selection.steps[0]
            .filter
            .area
            .as_ref()
            .unwrap()
            .corners
            .len(),
        3,
        "the area drawn before stays"
    );
    // The window: closed as Cancel, the tool held.
    esc(&mut h);
    assert_eq!(state(&mut h), (Tool::LidarEdit, None, false, true));
    // A click: the first corner of a new area, no window; Escape: the
    // corner, then the tool.
    corner(&mut h, [o[0], o[1], o[2]]);
    assert_eq!(state(&mut h).1, Some((false, Some(0), 1)));
    esc(&mut h);
    assert_eq!(state(&mut h), (Tool::LidarEdit, None, false, true));
    esc(&mut h);
    assert_eq!(state(&mut h), (Tool::Select, None, false, false), "Select");
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// Clicks add corners without opening the window; Enter with fewer than
/// three opens nothing and says why (the corners kept); the third and
/// Enter open it with that area. Backspace takes corners back (the last
/// one gone, nothing is left); the tool left, the corners go. Enter with
/// no corner says what it needs.
#[test]
fn clicks_add_corners_and_enter_opens_the_window() {
    use crate::tests::press;
    let (file, o) = project_with_cloud("lidar-enter", 30);
    let mut h = harness(load(&file), false);
    h.run();
    h.state_mut().ready().unwrap().hotbar.hold(Tool::LidarEdit);
    h.run();
    let enter = |h: &mut Harness<'_, App>| press(h, egui::Key::Enter, egui::Modifiers::NONE);
    // (Its intro sentence: the window drawn.)
    let shown = |h: &mut Harness<'_, App>| {
        h.query_by_label_contains("Select points of the whole cloud")
            .is_some()
    };
    let status = |h: &mut Harness<'_, App>| {
        h.state_mut()
            .ready()
            .unwrap()
            .status
            .clone()
            .unwrap_or_default()
    };
    assert!(status(&mut h).0.contains("then Enter opens the window"));
    // Enter with no corner: nothing opens, said.
    enter(&mut h);
    assert!(h.state_mut().ready().unwrap().lidar_window.is_none());
    let s = status(&mut h);
    assert!(s.1 && s.0.contains("no corner clicked"), "{s:?}");
    // Two corners: kept, drawn, no window.
    corner(&mut h, [o[0] - 10.0, o[1] - 10.0, o[2]]);
    corner(&mut h, [o[0] + 10.0, o[1] - 10.0, o[2]]);
    assert!(!window(&mut h).open);
    assert!(!shown(&mut h), "no window while the corners are clicked");
    assert_eq!(h.state_mut().ready().unwrap().view3d.draft.len(), 2);
    // Enter with two: nothing opens, said; the corners stay.
    enter(&mut h);
    {
        let w = window(&mut h);
        assert!(!w.open);
        assert_eq!(w.corners.len(), 2);
    }
    assert!(!shown(&mut h));
    let s = status(&mut h);
    assert!(
        s.1 && s.0.contains("at least three corners (2 clicked)"),
        "{s:?}"
    );
    // The third and Enter: the window open with the area.
    corner(&mut h, [o[0] + 10.0, o[1] + 10.0, o[2]]);
    assert!(!shown(&mut h));
    enter(&mut h);
    {
        let w = window(&mut h);
        assert!(w.open);
        assert_eq!(w.drawing, None);
        let a = w.selection.steps[0].filter.area.as_ref().unwrap();
        assert_eq!(a.corners.len(), 3);
        assert!(a.inside);
    }
    assert!(shown(&mut h), "the window shown");
    assert!(status(&mut h).0.contains("the area closed"));
    // Closed (Escape): corners, Backspace twice — the last one gone,
    // nothing is left, no window.
    press(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(h.state_mut().ready().unwrap().lidar_window.is_none());
    corner(&mut h, [o[0], o[1], o[2]]);
    corner(&mut h, [o[0] + 5.0, o[1], o[2]]);
    press(&mut h, egui::Key::Backspace, egui::Modifiers::NONE);
    assert_eq!(window(&mut h).corners.len(), 1);
    press(&mut h, egui::Key::Backspace, egui::Modifiers::NONE);
    {
        let r = h.state_mut().ready().unwrap();
        assert!(r.lidar_window.is_none());
        assert!(r.view3d.draft.is_empty());
        assert_eq!(r.hotbar.tool(), Tool::LidarEdit);
    }
    // Corners, then another tool: they go.
    corner(&mut h, [o[0], o[1], o[2]]);
    h.state_mut().ready().unwrap().hotbar.hold(Tool::Select);
    h.run();
    {
        let r = h.state_mut().ready().unwrap();
        assert!(r.lidar_window.is_none());
        assert!(r.view3d.draft.is_empty());
    }
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// Taking the tool — by its method, its hotbar key, Edit › Tools (the
/// only menu with it: Project › Terrain no longer has it, 2026-12-15) —
/// moves no camera and opens no window (2026-12-15: the view turned
/// straight down and the window opened).
/// Look down in the hotbar's hint, clicked, turns the view straight down;
/// nothing else of the camera changes.
#[test]
fn taking_the_tool_moves_no_camera_and_opens_nothing() {
    let gpu = ohl_render::headless_device().is_ok();
    assert!(
        gpu || ohl_core::env::var_os("OHL_REQUIRE_GPU_TESTS").is_none(),
        "no GPU"
    );
    let (file, _) = project_with_cloud("lidar-take", 30);
    let mut h = harness(load(&file), gpu);
    run_settled(&mut h);
    let cam = |h: &mut Harness<'_, App>| h.state_mut().ready().unwrap().view3d.camera;
    let before = cam(&mut h);
    assert_eq!(before.is_some(), gpu, "a camera with a GPU");
    let check = |h: &mut Harness<'_, App>, how: &str| {
        run_settled(h);
        let r = h.state_mut().ready().unwrap();
        assert_eq!(r.hotbar.tool(), Tool::LidarEdit, "{how}");
        assert!(r.lidar_window.is_none(), "{how}: no window");
        assert_eq!(r.view3d.camera, before, "{how}: the camera stays");
        assert!(
            r.status
                .as_ref()
                .is_some_and(|s| s.0.contains("then Enter opens the window")),
            "{how}: said what to do: {:?}",
            r.status
        );
    };
    let leave = |h: &mut Harness<'_, App>| {
        let r = h.state_mut().ready().unwrap();
        r.hotbar.hold(Tool::Select);
        r.status = None;
        run_settled(h);
    };
    // Its method (a window's or a menu's way).
    h.state_mut().ready().unwrap().hotbar.hold(Tool::LidarEdit);
    check(&mut h, "held");
    leave(&mut h);
    // Its key: the slot it went to.
    let slot = {
        let r = h.state_mut().ready().unwrap();
        r.hotbar
            .slots
            .iter()
            .position(|s| *s == Some(Tool::LidarEdit))
            .unwrap()
    };
    let key = egui::Key::from_name(&(slot + 1).to_string()).unwrap();
    crate::tests::press(&mut h, key, egui::Modifiers::NONE);
    check(&mut h, "its key");
    leave(&mut h);
    // The Tools menu; Project › Terrain has no entry taking it.
    crate::tests::line_menu(&mut h, "Terrain");
    assert!(
        h.query_by_label("Edit LiDAR points…").is_none(),
        "not in Project › Terrain"
    );
    h.get_by_label("Find duplicate LiDAR points…");
    h.key_press(egui::Key::Escape);
    run_settled(&mut h);
    crate::tests::submenu(&mut h, "Edit", "Tools");
    h.run();
    // (The last: the hotbar's slot has the name too.)
    h.query_all_by_label("Edit LiDAR points")
        .last()
        .expect("in Edit › Tools")
        .click();
    check(&mut h, "the Tools menu");
    // Look down: straight down, the rest of the camera kept.
    if gpu {
        h.get_by_label(crate::tools::LOOK_DOWN.0).click();
        run_settled(&mut h);
        let after = cam(&mut h).unwrap();
        let mut want = before.unwrap();
        want.pitch = crate::lidar_window::STRAIGHT_DOWN;
        assert_eq!(after, want, "straight down, nothing else moved");
    }
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// Project › Terrain › Find duplicate LiDAR points… (2026-12-15): the
/// LiDAR points window opens at once at its Clean section, "in an area"
/// unticked and no area to draw; the tool is not taken and the camera
/// does not move. Find duplicates there finds the planted copies; Escape
/// and Cancel close the window.
#[test]
fn find_duplicates_opens_the_window_at_clean_without_the_tool() {
    let gpu = ohl_render::headless_device().is_ok();
    assert!(
        gpu || ohl_core::env::var_os("OHL_REQUIRE_GPU_TESTS").is_none(),
        "no GPU"
    );
    let (file, _) = project_with_cloud("lidar-find-duplicates", 30);
    plant_duplicates(&file);
    let mut h = harness(load(&file), gpu);
    run_settled(&mut h);
    let cam = |h: &mut Harness<'_, App>| h.state_mut().ready().unwrap().view3d.camera;
    let before = cam(&mut h);
    let tool = h.state_mut().ready().unwrap().hotbar.tool();
    assert_ne!(tool, Tool::LidarEdit);
    let open = |h: &mut Harness<'_, App>| {
        crate::tests::line_menu(h, "Terrain");
        h.get_by_label("Find duplicate LiDAR points…").click();
        run_settled(h);
    };
    open(&mut h);
    {
        let r = h.state_mut().ready().unwrap();
        let w = r.lidar_window.as_ref().expect("the window");
        assert!(w.open, "shown at once");
        assert_eq!(w.drawing, None, "no area to draw");
        assert!(w.corners.is_empty());
        assert!(w.selection.steps.iter().all(|s| s.filter.area.is_none()));
        assert_eq!(r.hotbar.tool(), tool, "the tool not taken");
        assert_eq!(r.view3d.camera, before, "the camera stays");
    }
    // At Clean: its button shown; "in an area" unticked.
    let area = h.get_by_label("in an area");
    assert_eq!(
        area.accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::False)
    );
    h.get_by_label("Find duplicates").click();
    h.run_steps(2);
    let t = Instant::now();
    while window(&mut h).clean.search.is_some() {
        assert!(t.elapsed() < Duration::from_secs(60), "the search ends");
        std::thread::sleep(Duration::from_millis(20));
        h.run_steps(1);
    }
    h.run_steps(2);
    let found = window(&mut h).clean.found.clone().expect("found");
    assert_eq!(
        found.report.exact,
        std::collections::BTreeMap::from([(2, 3)]),
        "the planted copies"
    );
    assert_eq!(cam(&mut h), before, "the camera stays");
    // Escape closes it, nothing changed, no tool held.
    crate::tests::press(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    run_settled(&mut h);
    {
        let r = h.state_mut().ready().unwrap();
        assert!(r.lidar_window.is_none(), "closed by Escape");
        assert_eq!(r.hotbar.tool(), tool);
    }
    // Cancel too.
    open(&mut h);
    assert!(window(&mut h).open);
    h.get_by_label("Cancel").click();
    run_settled(&mut h);
    assert!(h.state_mut().ready().unwrap().lidar_window.is_none());
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// `Harness::run` once the 3D view's streamed points have arrived: under
/// load the readers may still be busy after the few frames `run` allows,
/// and their pending nodes keep the view repainting.
pub(crate) fn run_settled(h: &mut Harness<'_, App>) {
    let t = Instant::now();
    while h.state_mut().ready().unwrap().view3d.pending() > 0 {
        assert!(t.elapsed() < Duration::from_secs(600), "the points arrive");
        std::thread::sleep(Duration::from_millis(20));
        h.run_steps(1);
    }
    h.run();
}

/// The first-person scheme with the tool held: a click is a corner where
/// the pointer is — the mouse is not captured (it was: its first click
/// made no corner, the next went to the crosshair, and Escape left the
/// tool while the mouse stayed captured); the view pans, zooms and turns
/// while the corners are clicked, kept; a mouse captured before is
/// freed.
#[test]
fn the_lidar_tool_never_captures_the_mouse_and_the_view_moves() {
    if ohl_render::headless_device().is_err() {
        assert!(
            ohl_core::env::var_os("OHL_REQUIRE_GPU_TESTS").is_none(),
            "no GPU"
        );
        return;
    }
    let (file, _) = project_with_cloud("lidar-capture", 30);
    let mut h = harness(load(&file), true);
    run_settled(&mut h);
    {
        let r = h.state_mut().ready().unwrap();
        r.view3d.controls = crate::controls::Controls::presets()
            .into_iter()
            .find(|c| c.capture)
            .unwrap();
        // Flying, then the tool taken: the mouse freed.
        r.view3d.captured = true;
        r.hotbar.hold(Tool::LidarEdit);
    }
    run_settled(&mut h);
    assert!(!h.state_mut().ready().unwrap().view3d.captured, "freed");
    let rect = h.state_mut().ready().unwrap().view3d.rect.unwrap();
    let button = |h: &mut Harness<'_, App>, b, pos, pressed| {
        h.input_mut().events.push(egui::Event::PointerButton {
            pos,
            button: b,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    };
    let click = |h: &mut Harness<'_, App>, pos: egui::Pos2| {
        h.input_mut().events.push(egui::Event::PointerMoved(pos));
        run_settled(h);
        button(h, egui::PointerButton::Primary, pos, true);
        button(h, egui::PointerButton::Primary, pos, false);
        run_settled(h);
    };
    let drag = |h: &mut Harness<'_, App>, b, from: egui::Pos2| {
        h.input_mut().events.push(egui::Event::PointerMoved(from));
        h.step();
        button(h, b, from, true);
        h.step();
        for k in 1..=6 {
            h.input_mut().events.push(egui::Event::PointerMoved(
                from + egui::vec2(10.0 * k as f32, 0.0),
            ));
            h.step();
        }
        button(h, b, from + egui::vec2(60.0, 0.0), false);
        run_settled(h);
    };
    let p = rect.right_bottom() - egui::vec2(200.0, 200.0);
    click(&mut h, p);
    click(&mut h, p + egui::vec2(60.0, 0.0));
    {
        let r = h.state_mut().ready().unwrap();
        assert!(!r.view3d.captured, "not captured");
        let w = r.lidar_window.as_ref().unwrap();
        assert_eq!(w.corners.len(), 2, "each click a corner: {:?}", r.status);
        assert!(!w.open, "no window before Enter");
        let (a, b) = (w.corners[0], w.corners[1]);
        assert!(
            (a[0] - b[0]).hypot(a[1] - b[1]) > 1.0,
            "where the pointer is, not at the crosshair: {a:?} {b:?}"
        );
    }
    let cam = |h: &mut Harness<'_, App>| h.state_mut().ready().unwrap().view3d.camera.unwrap();
    // A right drag pans.
    let before = cam(&mut h);
    let q = p - egui::vec2(100.0, 100.0);
    drag(&mut h, egui::PointerButton::Secondary, q);
    let panned = cam(&mut h);
    assert_ne!(panned.target, before.target, "panned");
    // The wheel zooms.
    h.input_mut().events.push(egui::Event::PointerMoved(q));
    h.input_mut().events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, 3.0),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
    });
    run_settled(&mut h);
    assert!(cam(&mut h).distance < panned.distance, "zoomed in");
    // A left drag turns the view (the scheme's look), not captured.
    let before = cam(&mut h);
    drag(&mut h, egui::PointerButton::Primary, q);
    {
        let r = h.state_mut().ready().unwrap();
        let after = r.view3d.camera.unwrap();
        assert!(
            after.yaw != before.yaw || after.pitch != before.pitch,
            "turned"
        );
        assert!(!r.view3d.captured);
        assert_eq!(r.lidar_window.as_ref().unwrap().corners.len(), 2, "kept");
    }
    // Escape: the corners given up, the tool held.
    crate::tests::press(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    let r = h.state_mut().ready().unwrap();
    assert_eq!(r.hotbar.tool(), Tool::LidarEdit);
    assert!(r.lidar_window.is_none());
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}
