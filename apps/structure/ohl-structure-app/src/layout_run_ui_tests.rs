// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The Lay out joints window's way of working (decided 2026-12-11): nothing
//! runs before Run, the run's progress and Cancel, a result out of date.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::app::StructureApp;
use crate::layout_ui_tests::{open, wait_apply};
use crate::tests::{copy_of, harness};

/// An invented tapered lattice body: `panels` X-braced panels of 3 m with a
/// horizontal in each face at every level; every member's roll as `roll`
/// says (none: not given, as the generators write it).
pub(crate) fn body(panels: usize, roll: Option<&str>) -> String {
    use std::fmt::Write as _;
    let mut s = String::from(
        "format = \"ohl-structure\"\nid = \"body\"\nname = \"Tapered body example\"\n\
         kind = \"lattice\"\n",
    );
    for k in 0..=panels {
        let (z, w) = (3.0 * k as f64, 1.8 - 0.12 * k as f64);
        for (c, x, y) in [(1, -w, -w), (2, w, -w), (3, w, w), (4, -w, w)] {
            write!(
                s,
                "\n[[node]]\nid = \"L{k}-{c}\"\npoint = [\"{x:.3} m\", \"{y:.3} m\", \"{z:.3} m\"]\n{}",
                if k == 0 { "support = \"fixed\"\n" } else { "" }
            )
            .unwrap();
        }
    }
    let mut n = 0;
    let mut member = |a: (usize, usize), b: (usize, usize), section, class, group: &str| {
        n += 1;
        write!(
            s,
            "\n[[member]]\nid = \"M{n}\"\nnodes = [\"L{}-{}\", \"L{}-{}\"]\nsection = \
             \"{section}\"\ngroup = \"{group}\"\n{}design = {{ class = \"{class}\", bolts = {{ \
             diameter = \"16 mm\", count = {} }} }}\n",
            a.0,
            a.1,
            b.0,
            b.1,
            roll.map_or(String::new(), |r| format!("roll = \"{r}\"\n")),
            if class == "leg" { 4 } else { 1 }
        )
        .unwrap();
    };
    for k in 0..panels {
        for c in 1..=4 {
            let d = c % 4 + 1;
            member((k, c), (k + 1, c), "EA-120x12", "leg", "legs");
            member((k, c), (k + 1, d), "EA-61x7", "bracing", "bracing");
            member((k, d), (k + 1, c), "EA-61x7", "bracing", "bracing");
            member((k + 1, c), (k + 1, d), "EA-61x7", "bracing", "horizontals");
        }
    }
    s
}

/// [`body`] open, with the example sections (and an invented leg angle) and
/// bolts beside it.
pub(crate) fn open_body(
    tag: &str,
    panels: usize,
    roll: Option<&str>,
) -> (Harness<'static, StructureApp>, std::path::PathBuf) {
    let path = copy_of("type-02.ohls", tag);
    let dir = path.parent().unwrap().to_path_buf();
    let lib = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries");
    std::fs::create_dir_all(dir.join("Sections")).unwrap();
    std::fs::create_dir_all(dir.join("Bolts")).unwrap();
    let sections = std::fs::read_to_string(lib.join("sections/example-sections.ohlsec")).unwrap();
    std::fs::write(
        dir.join("Sections/example-sections.ohlsec"),
        format!(
            "{sections}\n[[section]]\nid = \"EA-120x12\"\nname = \"Equal angle 120 × 12 (invented)\"\n\
             shape = \"equal_angle\"\nh = \"120 mm\"\nt = \"12 mm\"\nr = \"13 mm\"\n"
        ),
    )
    .unwrap();
    std::fs::copy(
        lib.join("bolts/example-bolts.ohlb"),
        dir.join("Bolts/example-bolts.ohlb"),
    )
    .unwrap();
    let tower = dir.join("body.ohls");
    std::fs::write(&tower, body(panels, roll)).unwrap();
    let mut h = harness(&tower);
    h.run_steps(3);
    (h, dir)
}

/// Decided 2026-12-11: nothing is worked out when the window opens; *Run*
/// works it out, its time is kept and is the next estimate; a setting
/// changed after the run is said, and the run made again before Apply.
#[test]
fn nothing_runs_before_run_is_pressed_and_a_change_asks_to_run_again() {
    let (mut h, dir) = open("layout-run");
    h.state_mut().open_layout_window(None);
    h.run_steps(5);
    let w = h.state().layout_window.as_ref().unwrap();
    assert!(w.running.is_none() && w.preview.is_none());
    assert!(
        h.query_by_label_contains("not known yet on this computer")
            .is_some()
    );
    assert!(h.query_by_label_contains("Apply (").is_none());
    h.get_by_label("Run").click();
    h.run_steps(2);
    let w = h.state().layout_window.as_ref().unwrap();
    assert!(w.running.is_some() || w.preview.is_some());
    wait_apply(&mut h);
    let w = h.state().layout_window.as_ref().unwrap();
    assert!(w.preview.as_ref().unwrap().seconds > 0.0);
    assert_eq!(h.state().layout_times.runs.len(), 1);
    // Another gap: the result stays, said out of date; no run by itself.
    h.state_mut().layout_window.as_mut().unwrap().gap_mm += 2.0;
    h.run_steps(5);
    let w = h.state().layout_window.as_ref().unwrap();
    assert!(w.running.is_none() && w.preview.is_some());
    assert!(
        h.query_by_label_contains("changed after this run")
            .is_some()
    );
    assert!(h.query_by_label_contains("Apply (").is_none());
    // The estimate is the run's own time now.
    assert!(h.query_by_label_contains("on this computer.").is_some());
    h.get_by_label("Run again").click();
    h.run_steps(2);
    wait_apply(&mut h);
    assert_eq!(h.state().layout_times.runs.len(), 2);
    std::fs::remove_dir_all(dir).ok();
}

/// Cancel stops the run and keeps nothing (decided 2026-12-11); Escape is
/// the same button, and only a second one closes the window.
#[test]
fn a_run_is_cancelled_and_keeps_nothing() {
    let (mut h, dir) = open("layout-cancel");
    let before = h.state().file.as_ref().unwrap().text();
    h.state_mut().open_layout_window(None);
    h.step();
    // One frame starts the run; its end is only read in the next one, after
    // the keys.
    h.state_mut().layout_window.as_mut().unwrap().ask_run = true;
    h.step();
    assert!(h.state().layout_window.as_ref().unwrap().running.is_some());
    h.key_press(eframe::egui::Key::Escape);
    let mut n = 0;
    while h.state().layout_window.as_ref().unwrap().note.is_none() {
        h.step();
        n += 1;
        assert!(n < 600, "the run did not stop");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let w = h.state().layout_window.as_ref().unwrap();
    assert!(w.note.as_ref().unwrap().contains("cancelled"));
    assert!(w.preview.is_none() && w.running.is_none());
    assert!(h.state().layout_times.runs.is_empty());
    assert_eq!(h.state().file.as_ref().unwrap().text(), before);
    h.run_steps(2);
    h.get_by_label("Run");
    // The window closed: a run still working stops too.
    h.state_mut().layout_window.as_mut().unwrap().ask_run = true;
    h.step();
    let progress = std::sync::Arc::clone(
        &h.state()
            .layout_window
            .as_ref()
            .unwrap()
            .running
            .as_ref()
            .unwrap()
            .progress,
    );
    h.state_mut().layout_window = None;
    assert!(progress.cancelled());
    std::fs::remove_dir_all(dir).ok();
}

/// The window while a run works, for the user guide (`OHL_RENDER_PNG`).
#[test]
fn a_run_at_work_rendered_for_review() {
    if ohl_core::env::var_os("OHL_RENDER_PNG").is_none() {
        return;
    }
    let (mut h, dir) = open_body("layout-running", 6, None);
    // (As if a run of it had been made before: an estimate is there.)
    h.state_mut()
        .layout_times
        .add(crate::layout_estimate::TimedRun {
            joints: 28,
            nodes: 28,
            solve_left: false,
            by_checks: false,
            seconds: 25.0,
        });
    h.state_mut().open_layout_window(None);
    h.run_steps(3);
    crate::layout_ui_tests::press_run(&mut h);
    for _ in 0..2000 {
        h.step();
        let w = h.state().layout_window.as_ref().unwrap();
        let Some(r) = &w.running else { break };
        let now = r.progress.now();
        if now.seconds > 6.0 && now.planned > 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    crate::tool_window_tests::window_shot(&mut h, "Lay out joints", "lay-out-joints-running");
    h.state_mut().layout_window = None;
    std::fs::remove_dir_all(dir).ok();
}

/// The joints ticked are what is laid out (2026-12-21): all when nothing is
/// picked, the ones picked otherwise; None and All act on the rows a search
/// shows, and those like them are added.
#[test]
fn the_joints_are_ticked_in_a_list() {
    let (mut h, dir) = open_body("layout-list", 2, None);
    h.state_mut().open_layout_window(None);
    h.run_steps(3);
    let ticked = |h: &Harness<'static, StructureApp>| {
        let w = h.state().layout_window.as_ref().unwrap();
        w.ticked.iter().cloned().collect::<Vec<_>>()
    };
    assert_eq!(ticked(&h).len(), 12);
    // None: nothing to run, and why.
    h.get_by_label("None").click();
    h.run_steps(2);
    assert!(ticked(&h).is_empty());
    {
        use egui_kittest::kittest::NodeT;
        assert!(h.get_by_label("Run").accesskit_node().is_disabled());
    }
    // A search, then All: only the rows it shows.
    h.state_mut()
        .layout_window
        .as_mut()
        .unwrap()
        .shown_rows
        .search = "l1-1".into();
    h.run_steps(2);
    h.get_by_label("All").click();
    h.run_steps(2);
    assert_eq!(ticked(&h), ["L1-1"]);
    // The other three corners of that level are like it.
    h.get_by_label("+ those like them").click();
    h.run_steps(2);
    let like = ticked(&h);
    for c in 1..=4 {
        assert!(like.contains(&format!("L1-{c}")), "{like:?}");
    }
    assert!(!like.contains(&"L0-1".to_owned()), "{like:?}");
    // Opened again with two joints picked: those.
    h.state_mut().layout_window = None;
    h.state_mut().selected = vec![
        ohl_structure_edit::Handle::Joint("L2-3".into()),
        ohl_structure_edit::Handle::Joint("L2-4".into()),
    ];
    h.run_steps(1);
    crate::tests::menu(&mut h, "Design", "Lay out joints…");
    h.run_steps(2);
    assert_eq!(ticked(&h), ["L2-3", "L2-4"]);
    h.get_by_label("Only the 2 picked");
    h.state_mut().layout_window = None;
    std::fs::remove_dir_all(dir).ok();
}

/// Each joint says where it stands, from the file's record: laid out whole,
/// left with why, by hand, not yet.
#[test]
fn a_row_says_where_its_joint_stands() {
    use crate::layout_joints::{Stands, rows, rows_of};
    let (h, dir) = open_body("layout-stands", 2, None);
    let f = h.state().file.as_ref().unwrap();
    let t = f.structure();
    assert!(rows(t).iter().all(|r| r.kind == Stands::NotYet as usize));
    let mut rec = ohl_structure_link::LayoutRecord::default();
    rec.joints.insert("L1-1".into());
    rec.joints.insert("L1-2".into());
    rec.hand.insert("L1-2".into(), "M4: too short".into());
    rec.hand.insert("L1-3".into(), "M5: a clash".into());
    let all = rows_of(t, &rec);
    let of = |j: &str| all.iter().find(|r| r.key == j).unwrap();
    assert_eq!(of("L1-1").kind, Stands::Whole as usize);
    assert_eq!(of("L1-2").kind, Stands::ByHand as usize);
    assert_eq!(of("L1-2").why, "M4: too short");
    assert_eq!(of("L1-3").kind, Stands::ByHand as usize);
    assert_eq!(of("L2-1").kind, Stands::NotYet as usize);
    // Found by its group too.
    assert!(of("L1-1").search.contains("bracing"));
    std::fs::remove_dir_all(dir).ok();
}

/// The list with joints in each state, for the user guide
/// (`OHL_RENDER_PNG`): the lower part of an invented body laid out, its
/// angles oriented first.
#[test]
fn the_list_of_joints_rendered_for_review() {
    if ohl_core::env::var_os("OHL_RENDER_PNG").is_none() {
        return;
    }
    let (h, dir) = open_body("layout-list-shot", 4, None);
    let text = h.state().file.as_ref().unwrap().text();
    let lib = h.state().loads.sections.clone();
    drop(h);
    let turned = ohl_structure_link::orient_angles(&text, &lib, &Default::default()).unwrap();
    let laid = ohl_structure_link::lay_out(
        &turned.text,
        &ohl_structure_link::RunAsk {
            library: &lib,
            bolts: &Default::default(),
            settings: &Default::default(),
            preset_fields: Default::default(),
            joints: Some(
                ["L0", "L1", "L2"]
                    .iter()
                    .flat_map(|l| (1..=4).map(move |c| format!("{l}-{c}")))
                    .collect(),
            ),
            replace_hand: false,
        },
    )
    .unwrap();
    std::fs::write(dir.join("body.ohls"), &laid.text).unwrap();
    let mut h = harness(&dir.join("body.ohls"));
    h.state_mut().open_layout_window(None);
    h.run_steps(4);
    crate::tool_window_tests::window_shot(&mut h, "Lay out joints", "lay-out-joints-list");
    h.state_mut().layout_window = None;
    std::fs::remove_dir_all(dir).ok();
}
