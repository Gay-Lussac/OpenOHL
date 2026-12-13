// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The LiDAR editing window (O41 phase 2): the tool taken, an area drawn
//! from above, the preview, withhold, restore, class change and crop
//! applied as one undo step each, a split into actions.

use std::time::{Duration, Instant};

use egui_kittest::Harness;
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
    // Taking the tool opens the window and turns the camera straight
    // down.
    h.state_mut().ready().unwrap().hotbar.hold(Tool::LidarEdit);
    h.run();
    {
        let r = h.state_mut().ready().unwrap();
        assert!(r.lidar_window.is_some(), "the window opens");
        let w = r.lidar_window.as_ref().unwrap();
        // Without a GPU the view has no camera: turned once it has one.
        assert!(
            r.view3d.camera.map_or(w.look_down, |c| c.pitch
                == crate::lidar_window::STRAIGHT_DOWN),
            "straight down"
        );
        assert_eq!(r.lidar_window.as_ref().unwrap().drawing, Some(0));
    }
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
    assert_eq!(
        h.state_mut().ready().unwrap().view3d.draft.len(),
        5,
        "drawn closed"
    );
    window(&mut h).close_area().unwrap();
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
        h.run();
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
    h.run();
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
    h.run();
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
        assert_eq!(r.hotbar.tool(), Tool::Select);
    }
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
