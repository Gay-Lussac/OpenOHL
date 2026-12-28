// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Box and lasso selection of LiDAR points: Alt + drag (box) and
//! Alt + Shift + drag (lasso) in the profile select the points dotted
//! inside, the Edit window changes their class as one command, undone bit
//! for bit; viewers see it read-only; 10⁶ points selected and changed in
//! seconds.

use std::time::{Duration, Instant};

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::app::App;
use crate::editors::Form;
use crate::lidar_tests::{harness, load, project_with_cloud, stored};

/// The profile shown, its dots drawn.
fn profile(h: &mut Harness<'_, App>) {
    h.state_mut().show_tab(crate::app::Tab::Profile);
    h.run();
    // Near the first structure, where the cloud is: a point a dot.
    h.state_mut()
        .ready()
        .unwrap()
        .profile
        .set_range([-25.0, 25.0]);
    h.run();
    h.run();
    assert!(
        !h.state_mut()
            .ready()
            .unwrap()
            .profile
            .lidar_dots()
            .is_empty(),
        "LiDAR points dotted in the profile"
    );
}

/// A drag of the left button along `path` with `modifiers` held.
fn drag(h: &mut Harness<'_, App>, path: &[egui::Pos2], modifiers: egui::Modifiers) {
    h.event(egui::Event::PointerMoved(path[0]));
    h.step();
    h.event(egui::Event::ModifiersChanged(modifiers));
    h.event(egui::Event::PointerButton {
        pos: path[0],
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers,
    });
    h.step();
    for p in &path[1..] {
        h.event(egui::Event::PointerMoved(*p));
        h.step();
    }
    let last = *path.last().unwrap();
    h.event(egui::Event::PointerButton {
        pos: last,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers,
    });
    h.step();
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    // A background job may still repaint (under load): a few steps, not
    // `run` (which fails when the frames keep coming).
    for _ in 0..8 {
        h.step();
    }
}

/// The dots of the profile inside `area` (pixels from the view's top
/// left).
fn dots_in(h: &mut Harness<'_, App>, area: &crate::area::Area) -> Vec<crate::model::LidarPoint> {
    let r = h.state_mut().ready().unwrap();
    let o = r.profile.rect.unwrap().min;
    r.profile
        .lidar_dots()
        .iter()
        .filter(|(q, _)| area.contains([f64::from(q.x - o.x), f64::from(q.y - o.y)]))
        .map(|d| d.1)
        .collect()
}

/// The points in the Edit window (as drawn, sorted).
fn in_window(h: &mut Harness<'_, App>) -> Vec<crate::model::LidarPoint> {
    let r = h.state_mut().ready().unwrap();
    let Some(Form::Points(f)) = &r.editor else {
        panic!("{:?} {:?}", r.editor, r.status);
    };
    let o = r.model.origin;
    let mut v: Vec<_> = f
        .points
        .iter()
        .map(|p| {
            (
                [0, 1, 2].map(|k| ((p.xyz[k] - o[k]) * 1000.0).round() as i32),
                p.stored.class,
            )
        })
        .collect();
    v.sort_unstable();
    v
}

fn sorted(mut v: Vec<crate::model::LidarPoint>) -> Vec<crate::model::LidarPoint> {
    v.sort_unstable();
    v
}

#[test]
fn box_and_lasso_select_the_points_drawn_and_change_their_class_in_one_step() {
    let (file, _) = project_with_cloud("area", 30);
    let before = stored(&file);
    let mut h = harness(load(&file), false);
    h.run();
    profile(&mut h);
    let (rect, dots) = {
        let r = h.state_mut().ready().unwrap();
        (r.profile.rect.unwrap(), r.profile.lidar_dots().to_vec())
    };
    // A box around the dots (a margin of 6 px).
    let (mut lo, mut hi) = (dots[0].0, dots[0].0);
    for (q, _) in &dots {
        lo = lo.min(*q);
        hi = hi.max(*q);
    }
    let inner = rect.shrink(1.0);
    let (a, b) = (
        inner.clamp(lo - egui::vec2(6.0, 6.0)),
        inner.clamp(hi + egui::vec2(6.0, 6.0)),
    );
    let local = |p: egui::Pos2| [f64::from(p.x - rect.min.x), f64::from(p.y - rect.min.y)];
    let area = crate::area::Area::Box(local(a), local(b));
    let expected = sorted(dots_in(&mut h, &area));
    assert!(
        expected.len() * 2 > dots.len(),
        "{} of {}",
        expected.len(),
        dots.len()
    );
    let camera_range = h.state_mut().ready().unwrap().profile.rect;
    drag(
        &mut h,
        &[a, a + (b - a) * 0.3, a + (b - a) * 0.7, b],
        egui::Modifiers::ALT,
    );
    // The view did not move; the window lists exactly the dots inside.
    assert_eq!(h.state_mut().ready().unwrap().profile.rect, camera_range);
    assert_eq!(in_window(&mut h), expected);
    h.get_by_label_contains("points selected — new class");
    h.get_by_label_contains("change the points of class:");
    // Class 5 left out (filter), the others to 6, applied: one command.
    // The class filter: the first point's class left out — the points of
    // other classes only (none: nothing to apply).
    let c0 = expected[0].1;
    let mut others = expected.iter().filter(|p| p.1 != c0).count();
    let entries = |h: &mut Harness<'_, App>| {
        h.state_mut()
            .ready()
            .unwrap()
            .model
            .session()
            .unwrap()
            .log()
            .unwrap()
            .len()
    };
    let n0 = entries(&mut h);
    {
        let r = h.state_mut().ready().unwrap();
        let Some(Form::Points(f)) = &mut r.editor else {
            panic!()
        };
        f.skip.insert(c0);
        for p in &mut f.points {
            p.class = 6;
        }
        if others == 0 {
            assert_eq!(f.command().unwrap_err(), "nothing changed");
        }
    }
    h.run();
    h.get_by_label_contains(&format!("{others} points change class"));
    if others == 0 {
        let r = h.state_mut().ready().unwrap();
        let Some(Form::Points(f)) = &mut r.editor else {
            panic!()
        };
        f.skip.clear();
        others = expected.len();
    }
    h.run();
    h.get_by_label_contains(&format!("{others} points change class"));
    assert!(!h.get_by_label("Apply").accesskit_node().is_disabled());
    crate::tests::press(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    h.run();
    assert_eq!(entries(&mut h), n0 + 1, "one command");
    let count = |h: &mut Harness<'_, App>, c: u8| {
        let r = h.state_mut().ready().unwrap();
        r.model
            .class_counts
            .iter()
            .find(|n| n.0 == c)
            .map_or(0, |n| n.1)
    };
    assert_eq!(count(&mut h, 6) as usize, others);
    assert_ne!(stored(&file), before);
    // One undo step: every stored byte back.
    h.state_mut()
        .ready()
        .unwrap()
        .perform(crate::edit::Action::Undo);
    crate::tests::settle(&mut h);
    assert_eq!(stored(&file), before);
    assert_eq!(count(&mut h, 6), 0);

    // A lasso: a triangle over the left half of the dots.
    h.state_mut().ready().unwrap().editor = None;
    h.run();
    let mid = egui::pos2(0.5 * (a.x + b.x), b.y);
    let tri = [a, egui::pos2(mid.x, a.y), mid, a + egui::vec2(0.0, 1.0)];
    let path: Vec<egui::Pos2> = (0..=30)
        .map(|k| {
            let t = f32::from(k as u8) / 30.0 * 3.0;
            let (i, f) = (t.floor() as usize % 3, t.fract());
            let (p, q) = (tri[i], tri[(i + 1) % 3]);
            p + (q - p) * f
        })
        .collect();
    let lasso = crate::area::Area::Lasso(path.iter().map(|p| local(*p)).collect());
    let expected = sorted(dots_in(&mut h, &lasso));
    drag(&mut h, &path, egui::Modifiers::ALT | egui::Modifiers::SHIFT);
    if expected.is_empty() {
        assert!(h.state_mut().ready().unwrap().editor.is_none());
    } else {
        assert_eq!(in_window(&mut h), expected);
    }
    assert!(expected.len() < dots.len(), "a part only");
    let _ = &dots;

    // Without Alt a drag moves the view and selects nothing.
    h.state_mut().ready().unwrap().editor = None;
    drag(&mut h, &[a, b], egui::Modifiers::NONE);
    assert!(h.state_mut().ready().unwrap().editor.is_none());
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// A viewer's box: the window, read-only (Apply greyed).
#[test]
fn a_viewer_sees_the_points_of_a_box_read_only() {
    let (file, _) = project_with_cloud("area-viewer", 12);
    let before = stored(&file);
    let mut model = load(&file);
    model.editing = Err("tester is a viewer of this project".into());
    let mut h = harness(model, false);
    h.run();
    profile(&mut h);
    let rect = h.state_mut().ready().unwrap().profile.rect.unwrap();
    drag(
        &mut h,
        &[
            rect.min + egui::vec2(2.0, 2.0),
            rect.max - egui::vec2(2.0, 2.0),
        ],
        egui::Modifiers::ALT,
    );
    assert!(!in_window(&mut h).is_empty());
    h.get_by_label_contains("Read-only: tester is a viewer");
    assert!(h.get_by_label("Apply").accesskit_node().is_disabled());
    assert_eq!(stored(&file), before);
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// 10⁶ points (10⁵ in a debug build) of a 1 km square seen from above,
/// all selected by a box (as drawn), found as stored, given another class
/// by one command and undone bit for bit; each step timed.
#[test]
fn a_million_points_are_selected_and_changed_in_seconds() {
    let n: u32 = if cfg!(debug_assertions) { 316 } else { 1000 };
    let (file, o) = project_with_cloud("area-million", n);
    let before = stored(&file);
    let mut model = load(&file);
    let total = (n * n) as usize;
    assert!(
        model.points.len() >= total * 9 / 10,
        "{}",
        model.points.len()
    );
    let camera = ohl_render::Camera {
        target: [o[0], o[1], o[2]],
        distance: 4.0 * f64::from(n),
        yaw: 0.0,
        pitch: 89.9f64.to_radians(),
        fov_y: 45f64.to_radians(),
        exaggeration: 1.0,
        ortho: false,
    };
    let size = [1400.0, 900.0];
    let project = camera.projector(size);
    let area = crate::area::Area::Box([0.0, 0.0], size);
    let t = Instant::now();
    let (picked, inside) = crate::selection::lidar_in_area(
        &model,
        &crate::selection::LidarShown::Loaded,
        &area,
        &project,
        None,
        ohl_session::points::MAX_POINTS + 1,
    );
    let select = t.elapsed();
    assert_eq!(inside, model.points.len(), "every point drawn");
    let t = Instant::now();
    let mut f = crate::lidar_edit::PointsForm::of(&model, &picked).unwrap();
    let find = t.elapsed();
    assert_eq!(f.points.len(), picked.len());
    for p in &mut f.points {
        p.class = 7;
    }
    let (what, command) = f.command().unwrap();
    let t = Instant::now();
    model.apply(&what, command).unwrap();
    let apply = t.elapsed();
    let t = Instant::now();
    model.undo().unwrap();
    let undo = t.elapsed();
    println!(
        "{} points: selected in {select:.1?}, found as stored in {find:.1?}, class changed \
         (one command) in {apply:.1?}, undone in {undo:.1?}",
        picked.len()
    );
    assert_eq!(stored(&file), before, "undo gives every byte back");
    let limit = if cfg!(debug_assertions) {
        Duration::from_secs(120)
    } else {
        Duration::from_secs(30)
    };
    assert!(select + find + apply + undo < limit);
    drop(model);
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// LiDAR points withheld from the Edit window (O41, decided 2026-12-08:
/// delete as *withheld*): one log entry, gone from the points drawn and
/// counted as withheld, said by a check's note; one undo restores every
/// stored byte. The same action run in the background (as from
/// [`crate::lidar_edit::BACKGROUND`] points on): its window, the session
/// back after it, its undo in the background too.
#[test]
fn points_withheld_from_the_window_and_restored() {
    use crate::lidar_edit::{PointsForm, RunKind};
    let (file, _) = project_with_cloud("withhold", 40);
    let before = stored(&file);
    let mut h = harness(load(&file), false);
    h.run();
    let drawn: Vec<crate::model::LidarPoint> = {
        let r = h.state_mut().ready().unwrap();
        r.model.points.iter().take(30).copied().collect()
    };
    let (n_drawn, kept) = {
        let r = h.state_mut().ready().unwrap();
        let total: u64 = r.model.class_counts.iter().map(|c| c.1).sum();
        (r.model.points.len(), total)
    };
    let entries = |h: &mut Harness<'_, App>| {
        let r = h.state_mut().ready().unwrap();
        r.model.session().unwrap().log().unwrap().len()
    };
    let n0 = entries(&mut h);
    {
        let r = h.state_mut().ready().unwrap();
        let mut f = PointsForm::of(&r.model, &drawn).unwrap();
        f.withhold = true;
        r.editor = Some(Form::Points(f));
    }
    h.run();
    h.get_by_label_contains("30 points are withheld");
    crate::tests::press(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    h.run();
    assert_eq!(entries(&mut h), n0 + 1, "one log entry");
    {
        let r = h.state_mut().ready().unwrap();
        assert_eq!(r.model.points.len(), n_drawn - 30, "no longer drawn");
        let held: u64 = r.model.withheld_counts.iter().map(|c| c.1).sum();
        assert_eq!(held, 30);
        let total: u64 = r.model.class_counts.iter().map(|c| c.1).sum();
        assert_eq!(total, kept - 30);
        assert_eq!(
            crate::lidar_edit::withheld_of(r.model.cloud.as_deref().unwrap()).unwrap(),
            r.model.withheld_counts
        );
        let note = crate::lidar_edit::withheld_note(&r.model.withheld_counts, |_| true).unwrap();
        assert!(
            note.starts_with("NOT ON THE SAFE SIDE: 30 withheld"),
            "{note}"
        );
        assert!(crate::lidar_edit::withheld_note(&r.model.withheld_counts, |_| false).is_none());
    }
    assert_ne!(stored(&file), before);
    h.state_mut()
        .ready()
        .unwrap()
        .perform(crate::edit::Action::Undo);
    crate::tests::settle(&mut h);
    assert_eq!(stored(&file), before, "every stored byte back");
    {
        let r = h.state_mut().ready().unwrap();
        assert!(r.model.withheld_counts.is_empty());
        assert_eq!(r.model.points.len(), n_drawn, "drawn again");
    }
    // In the background: its window while it runs, nothing else editable;
    // the session back after it.
    let what = "withheld 30 LiDAR points".to_owned();
    {
        let r = h.state_mut().ready().unwrap();
        let mut f = PointsForm::of(&r.model, &drawn).unwrap();
        f.withhold = true;
        let (_, command) = f.command().unwrap();
        crate::lidar_edit::start(r, what, RunKind::Do(command), 30).unwrap();
        assert!(r.model.can_edit().is_err(), "editing waits");
        assert!(crate::lidar_edit::start(r, String::new(), RunKind::Undo, 30).is_err());
    }
    let wait = |h: &mut Harness<'_, App>| {
        let t = Instant::now();
        while h.state_mut().ready().unwrap().points_run.is_some() {
            assert!(t.elapsed() < Duration::from_secs(60), "the run ends");
            // The run's window asks for a frame every 100 ms: frames
            // stepped, not run until still.
            std::thread::sleep(Duration::from_millis(20));
            h.run_steps(1);
        }
    };
    wait(&mut h);
    // (Ground points were withheld: their ground is waited for too.)
    crate::tests::settle(&mut h);
    {
        let r = h.state_mut().ready().unwrap();
        assert!(r.model.can_edit().is_ok(), "the session is back");
        assert_eq!(r.model.points.len(), n_drawn - 30);
        // (The status line then says the ground was built again: ground
        // points were withheld.)
        let held: u64 = r.model.withheld_counts.iter().map(|c| c.1).sum();
        assert_eq!(held, 30);
    }
    {
        // Its undo in the background too (as an action of many points).
        let r = h.state_mut().ready().unwrap();
        let seq = r
            .model
            .session()
            .unwrap()
            .log()
            .unwrap()
            .last()
            .unwrap()
            .seq;
        r.model.point_entries.insert(seq, 30);
        r.perform(crate::edit::Action::Undo);
        assert!(r.points_run.is_some(), "the undo in the background");
        // Nothing is computed from points being written.
        let why = r.model.checks_wait().expect("the checks wait");
        assert!(why.contains("still being applied"), "{why}");
        assert_eq!(r.model.ground_waits(), Some(why));
    }
    wait(&mut h);
    crate::tests::settle(&mut h);
    assert_eq!(stored(&file), before);
    assert!(
        h.state_mut()
            .ready()
            .unwrap()
            .model
            .withheld_counts
            .is_empty()
    );
}

/// The window of several points: All / None over the class ticks;
/// Withhold all (delete) gives the same as withhold, every class ticked
/// and Apply — one log entry, one undo step restoring every stored byte.
#[test]
fn all_none_and_withhold_all() {
    use crate::lidar_edit::PointsForm;
    let (file, _) = project_with_cloud("withhold-all", 40);
    let before = stored(&file);
    let mut h = harness(load(&file), false);
    h.run();
    // Points of at least two classes.
    let drawn: Vec<crate::model::LidarPoint> = {
        let r = h.state_mut().ready().unwrap();
        let mut v: Vec<_> = r.model.points.iter().take(30).copied().collect();
        let c0 = v[0].1;
        let more: Vec<_> = r
            .model
            .points
            .iter()
            .skip(30)
            .filter(|p| p.1 != c0)
            .take(10)
            .copied()
            .collect();
        v.extend(more);
        v
    };
    let classes: std::collections::BTreeSet<u8> = drawn.iter().map(|p| p.1).collect();
    assert!(classes.len() > 1, "{classes:?}");
    let n = drawn.len();
    let entries = |h: &mut Harness<'_, App>| {
        let r = h.state_mut().ready().unwrap();
        r.model.session().unwrap().log().unwrap().len()
    };
    let form = |h: &mut Harness<'_, App>| {
        let r = h.state_mut().ready().unwrap();
        let mut f = PointsForm::of(&r.model, &drawn).unwrap();
        // A class left out, the action change: as a user may leave it.
        f.skip.insert(*classes.iter().next().unwrap());
        r.editor = Some(Form::Points(f));
        h.run();
    };
    let skip = |h: &mut Harness<'_, App>| {
        let r = h.state_mut().ready().unwrap();
        let Some(Form::Points(f)) = &r.editor else {
            panic!("{:?}", r.status)
        };
        f.skip.clone()
    };
    form(&mut h);
    h.get_by_label("None").click();
    h.run();
    assert_eq!(skip(&mut h), classes, "None: every class unticked");
    h.get_by_label("All").click();
    h.run();
    assert!(skip(&mut h).is_empty(), "All: every class ticked");
    // By hand: withhold, every class, Apply.
    let n0 = entries(&mut h);
    {
        let r = h.state_mut().ready().unwrap();
        let Some(Form::Points(f)) = &mut r.editor else {
            panic!()
        };
        f.withhold = true;
    }
    h.run();
    h.get_by_label_contains(&format!("{n} points are withheld"));
    crate::tests::press(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    h.run();
    assert_eq!(entries(&mut h), n0 + 1);
    let by_hand = stored(&file);
    let held = |h: &mut Harness<'_, App>| {
        let r = h.state_mut().ready().unwrap();
        r.model.withheld_counts.iter().map(|c| c.1).sum::<u64>()
    };
    assert_eq!(held(&mut h), n as u64);
    h.state_mut()
        .ready()
        .unwrap()
        .perform(crate::edit::Action::Undo);
    crate::tests::settle(&mut h);
    assert_eq!(stored(&file), before);
    // Withhold all (delete): one click, the same.
    form(&mut h);
    let n1 = entries(&mut h);
    h.get_by_label("Withhold all (delete)").click();
    crate::tests::settle(&mut h);
    assert!(h.state_mut().ready().unwrap().editor.is_none(), "applied");
    assert_eq!(entries(&mut h), n1 + 1, "one log entry");
    assert_eq!(held(&mut h), n as u64);
    assert_eq!(stored(&file), by_hand, "as by hand");
    // One undo step: every point back.
    h.state_mut()
        .ready()
        .unwrap()
        .perform(crate::edit::Action::Undo);
    crate::tests::settle(&mut h);
    assert_eq!(stored(&file), before);
    assert_eq!(held(&mut h), 0);
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}

/// Measures (O41) withhold, restore and class change of 10⁵ and 10⁶ LiDAR
/// points on the synthetic country's sample cloud (its four sample tiles,
/// 16 points/m²), the log entry's size, the project open (the model,
/// cloud read) before and after, and the cloud read whole (as a check
/// reads it) with points withheld. `cargo test --release -p ohl-app --
/// --ignored measure_points_withheld --nocapture`.
#[test]
#[ignore = "a measurement: several million points, about a minute"]
fn measure_points_withheld() {
    use ohl_session::points::{PointChange, action};
    let (file, _) = project_with_cloud("measure-withheld", 4);
    let mut store = ohl_pointcloud::Store::open(&file).unwrap();
    store.delete_cloud("c").unwrap();
    let corners = [[0.0, 0.0], [256.0, 0.0], [0.0, 256.0], [256.0, 256.0]];
    let o = load(&file).origin;
    let points: Vec<ohl_lidar::LidarPoint> = corners
        .iter()
        .flat_map(|c| ohl_synth::lidar_tile(1, *c, 16.0))
        .map(|mut p| {
            p.x += o[0] - 256.0;
            p.y += o[1] - 256.0;
            p
        })
        .collect();
    let total = points.len();
    let budget = ohl_core::budget::Budget::new();
    store
        .import_points("c", "", None, 64.0, 0.001, points, &budget)
        .unwrap();
    let cloud = store.cloud(Some("c")).unwrap();
    store.build_lod(&cloud, &budget, |_, _| {}).unwrap();
    drop(store);
    let open = || {
        let t = Instant::now();
        let m = load(&file);
        (t.elapsed(), m)
    };
    let read_all = || {
        let store = ohl_pointcloud::Store::open(&file).unwrap();
        let cloud = store.cloud(Some("c")).unwrap();
        let t = Instant::now();
        let mut n = 0u64;
        store
            .visit(&cloud, None, None, &budget, &mut |_, _, _, _| n += 1)
            .unwrap();
        (t.elapsed(), n, store.withheld(&cloud).unwrap())
    };
    let (open0, mut m) = open();
    let read0 = read_all();
    println!("cloud: {total} points; project open {open0:.2?}; read whole {read0:?}");
    // Ground points block by block, from the highest index down.
    let conn = rusqlite::Connection::open(&file).unwrap();
    let keys: Vec<(i64, i64, u8)> = conn
        .prepare("SELECT cx, cy, class FROM pointcloud_block ORDER BY count DESC")
        .unwrap()
        .query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)? as u8))
        })
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    drop(conn);
    let store = ohl_pointcloud::Store::open(&file).unwrap();
    let blocks = store.block_points("c", &keys).unwrap();
    drop(store);
    let indexed = |n: usize| -> Vec<(ohl_pointcloud::edit::StoredPoint, u64)> {
        let mut out = Vec::new();
        'all: for b in &blocks {
            for i in (0..b.len()).rev() {
                if out.len() == n {
                    break 'all;
                }
                out.push((b[i], i as u64));
            }
        }
        out
    };
    let session = |m: &mut crate::model::Model| -> (ohl_session::Session, String) {
        let e = std::mem::replace(&mut m.editing, Err("measuring".into())).unwrap();
        (e.session, e.user)
    };
    let (mut s, user) = session(&mut m);
    for n in [100_000usize, 1_000_000] {
        let pts = indexed(n);
        let withhold: Vec<PointChange> = pts
            .iter()
            .map(|(p, i)| PointChange::withhold(p, Some(*i)))
            .collect();
        let t = Instant::now();
        s.apply(&user, action("c", withhold).unwrap()).unwrap();
        let w = t.elapsed();
        let entry = s.log().unwrap().pop().unwrap();
        let bytes = serde_json::to_string(&entry.command).unwrap().len();
        let read = read_all();
        let t = Instant::now();
        s.undo(&user).unwrap();
        let r = t.elapsed();
        let class: Vec<PointChange> = pts
            .iter()
            .map(|(p, i)| PointChange {
                from: ohl_session::points::CloudPoint::of(p, Some(*i)),
                to: ohl_session::points::CloudPoint::of(
                    &ohl_pointcloud::edit::StoredPoint { class: 7, ..*p },
                    None,
                ),
            })
            .collect();
        let t = Instant::now();
        s.apply(&user, action("c", class).unwrap()).unwrap();
        let c = t.elapsed();
        let t = Instant::now();
        s.undo(&user).unwrap();
        let cu = t.elapsed();
        println!(
            "{n} points: withhold {w:.2?} (log entry {bytes} bytes, {:.1} a point), read whole \
             with them withheld {read:?}, restore (undo) {r:.2?}; class change {c:.2?}, its \
             undo {cu:.2?}",
            bytes as f64 / n as f64
        );
    }
    // Withheld left in place: the project opened again.
    let pts = indexed(1_000_000);
    let withhold: Vec<PointChange> = pts
        .iter()
        .map(|(p, i)| PointChange::withhold(p, Some(*i)))
        .collect();
    s.apply(&user, action("c", withhold).unwrap()).unwrap();
    drop(s);
    let (open1, m1) = open();
    let held: u64 = m1.withheld_counts.iter().map(|c| c.1).sum();
    println!("project open with {held} points withheld {open1:.2?} (before {open0:.2?})");
    assert_eq!(held, 1_000_000);
}

/// With the tool Edit LiDAR points held, a box (Alt + drag) and a lasso
/// (Alt + Shift + drag) are areas finished already: their points open in
/// the LiDAR points window at once, as Enter opens the tool's window for
/// clicked corners (2026-12-15); the corners being clicked stay.
#[test]
fn with_the_lidar_tool_held_a_box_or_lasso_opens_the_points_window_at_once() {
    use crate::tools::Tool;
    let (file, o) = project_with_cloud("area-lidar-tool", 30);
    let mut h = harness(load(&file), false);
    h.run();
    profile(&mut h);
    h.state_mut().ready().unwrap().hotbar.hold(Tool::LidarEdit);
    h.run();
    // Two corners clicked in the 3D view, no window yet.
    for c in [[-10.0, -10.0], [10.0, -10.0]] {
        let r = h.state_mut().ready().unwrap();
        r.use_tool(crate::selection::Use {
            target: crate::selection::Selection::None,
            at: Some([o[0] + c[0], o[1] + c[1], o[2]]),
            on: None,
        });
        h.run();
    }
    let (rect, dots) = {
        let r = h.state_mut().ready().unwrap();
        (r.profile.rect.unwrap(), r.profile.lidar_dots().to_vec())
    };
    let (mut lo, mut hi) = (dots[0].0, dots[0].0);
    for (q, _) in &dots {
        lo = lo.min(*q);
        hi = hi.max(*q);
    }
    let inner = rect.shrink(1.0);
    let (a, b) = (
        inner.clamp(lo - egui::vec2(6.0, 6.0)),
        inner.clamp(hi + egui::vec2(6.0, 6.0)),
    );
    let local = |p: egui::Pos2| [f64::from(p.x - rect.min.x), f64::from(p.y - rect.min.y)];
    let corners = |h: &mut Harness<'_, App>| {
        let r = h.state_mut().ready().unwrap();
        r.lidar_window.as_ref().map(|w| (w.open, w.corners.len()))
    };
    // The box: its points in the LiDAR points window, the tool's window
    // still closed, its corners kept.
    let boxed = sorted(dots_in(&mut h, &crate::area::Area::Box(local(a), local(b))));
    assert!(!boxed.is_empty());
    drag(&mut h, &[a, a + (b - a) * 0.5, b], egui::Modifiers::ALT);
    assert_eq!(in_window(&mut h), boxed);
    assert_eq!(corners(&mut h), Some((false, 2)));
    assert_eq!(
        h.state_mut().ready().unwrap().hotbar.tool(),
        Tool::LidarEdit
    );
    // The lasso: a triangle over the left half.
    h.state_mut().ready().unwrap().editor = None;
    h.run();
    let mid = egui::pos2(0.5 * (a.x + b.x), b.y);
    let tri = [a, egui::pos2(mid.x, a.y), mid];
    let path: Vec<egui::Pos2> = (0..=30)
        .map(|k| {
            let t = f32::from(k as u8) / 30.0 * 3.0;
            let (i, f) = (t.floor() as usize % 3, t.fract());
            let (p, q) = (tri[i], tri[(i + 1) % 3]);
            p + (q - p) * f
        })
        .collect();
    let lassoed = sorted(dots_in(
        &mut h,
        &crate::area::Area::Lasso(path.iter().map(|p| local(*p)).collect()),
    ));
    assert!(!lassoed.is_empty() && lassoed.len() < boxed.len());
    drag(&mut h, &path, egui::Modifiers::ALT | egui::Modifiers::SHIFT);
    assert_eq!(in_window(&mut h), lassoed);
    assert_eq!(corners(&mut h), Some((false, 2)));
    std::fs::remove_dir_all(file.parent().unwrap()).ok();
}
