// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests: a window that opens frees a captured mouse in the frame it
//! opens, whichever window it is; Escape while the mouse is captured only
//! frees it (decided 2026-12-15).

use super::*;
use crate::tools::Tool;

fn harness(name: &str) -> Harness<'static, App> {
    let model = synthetic_project(name);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    h
}

/// A jumper from S1 (L1) to S2 (L2) at T5: two different conductor paths.
/// Made with Add jumper, its window closed unapplied.
fn jumper_across_paths(h: &mut Harness<'_, App>) -> ohl_line::Jumper {
    use_tool(h, Tool::AddJumper, string_at("T5", 1), None);
    use_tool(h, Tool::AddJumper, string_at("T5", 11), None);
    let r = h.state_mut().ready().unwrap();
    let Some(crate::editors::Form::Jumper(f)) = r.editor.take() else {
        panic!("its window: {:?}", r.status)
    };
    let j = f.jumper.clone();
    h.run();
    j
}

/// Adds `j` as a tap's second click does (the warning opens, no window
/// before it), with the mouse `captured` or not.
fn add(h: &mut Harness<'_, App>, j: ohl_line::Jumper, captured: bool) {
    let r = h.state_mut().ready().unwrap();
    r.view3d.captured = captured;
    r.add_jumper(j, "added a jumper".into(), true);
}

fn captured(h: &mut Harness<'_, App>) -> bool {
    h.state_mut().ready().unwrap().view3d.captured
}

fn warned(h: &mut Harness<'_, App>) -> bool {
    h.state_mut()
        .ready()
        .unwrap()
        .circuit_join
        .as_ref()
        .is_some_and(|j| j.step == crate::circuit_join::Step::Warn)
}

/// The warning "Different conductor paths" opens in first person: the
/// mouse is freed in the frame it opens (it stayed captured: its Continue
/// could only be reached by Escape, which also closed it), and Continue
/// then works.
#[test]
fn the_circuit_warning_frees_a_captured_mouse_as_it_opens() {
    let mut h = harness("free-mouse-warning");
    let j = jumper_across_paths(&mut h);
    add(&mut h, j, true);
    h.step();
    assert!(warned(&mut h), "the warning is open");
    assert!(!captured(&mut h), "freed in the frame it opens");
    h.run();
    h.get_by_label("Continue").click();
    h.run();
    let r = h.state_mut().ready().unwrap();
    assert_eq!(
        r.circuit_join.as_ref().map(|j| j.step),
        Some(crate::circuit_join::Step::Choose)
    );
}

/// The warning open and the mouse captured again (a click in the view):
/// one Escape frees the mouse and leaves the warning open; the second
/// cancels it, as without the mouse held.
#[test]
fn escape_while_captured_only_frees_the_mouse() {
    let mut h = harness("free-mouse-escape");
    let j = jumper_across_paths(&mut h);
    add(&mut h, j, false);
    h.run();
    assert!(warned(&mut h));
    h.state_mut().ready().unwrap().view3d.captured = true;
    h.run();
    assert!(captured(&mut h), "a window already open keeps it captured");
    press(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!captured(&mut h), "freed");
    assert!(warned(&mut h), "the warning stays open");
    press(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(h.state_mut().ready().unwrap().circuit_join.is_none());
}

/// Opened while the mouse is free: nothing changes — the mouse stays
/// free and one Escape cancels the warning, as before.
#[test]
fn a_window_opening_with_the_mouse_free_changes_nothing() {
    let mut h = harness("free-mouse-not-captured");
    let j = jumper_across_paths(&mut h);
    add(&mut h, j, false);
    h.step();
    assert!(warned(&mut h));
    assert!(!captured(&mut h));
    h.run();
    press(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(h.state_mut().ready().unwrap().circuit_join.is_none());
}

/// An error window (OHL-Structure stopped) coming up in first person
/// frees the mouse in the frame it opens; captured again, Escape frees it
/// and leaves the window open.
#[test]
fn an_error_window_frees_a_captured_mouse() {
    let mut h = harness("free-mouse-error");
    {
        let r = h.state_mut().ready().unwrap();
        r.view3d.captured = true;
        r.structure_apps.reports.push(crate::structure_app::Report {
            title: "OHL-Structure stopped with an error".into(),
            text: "test".into(),
            error: true,
        });
    }
    h.step();
    assert!(!captured(&mut h), "freed in the frame it opens");
    h.run();
    h.get_by_label("OHL-Structure stopped with an error");
    h.state_mut().ready().unwrap().view3d.captured = true;
    press(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!captured(&mut h));
    assert_eq!(
        h.state_mut().ready().unwrap().structure_apps.reports.len(),
        1
    );
    h.get_by_label("Close").click();
    h.run();
    assert!(
        h.state_mut()
            .ready()
            .unwrap()
            .structure_apps
            .reports
            .is_empty()
    );
}

/// A tool's window (Move) opened by a click in first person frees the
/// mouse in the frame it opens; captured again, Escape frees it and
/// leaves the window open (and the tool held); the second Escape cancels
/// the window.
#[test]
fn a_tool_window_frees_a_captured_mouse() {
    let mut h = harness("free-mouse-tool");
    {
        let r = h.state_mut().ready().unwrap();
        r.hotbar.hold(Tool::Move);
        r.view3d.captured = true;
        r.use_tool(crate::selection::Use {
            target: Selection::Structure("T3".into()),
            at: None,
            on: None,
        });
    }
    h.step();
    {
        let r = h.state_mut().ready().unwrap();
        assert!(r.move_dialog.is_some(), "{:?}", r.status);
        assert!(!r.view3d.captured, "freed in the frame it opens");
    }
    h.run();
    h.state_mut().ready().unwrap().view3d.captured = true;
    press(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    {
        let r = h.state_mut().ready().unwrap();
        assert!(!r.view3d.captured);
        assert!(r.move_dialog.is_some(), "the window stays open");
        assert_eq!(r.hotbar.tool(), Tool::Move);
    }
    press(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    let r = h.state_mut().ready().unwrap();
    assert!(r.move_dialog.is_none());
    assert_eq!(r.hotbar.tool(), Tool::Move, "the window only");
}

/// Taking any tool in first person (the hotbar's wheel) keeps the mouse:
/// what a held tool shows over the view (the panel of Follow and snap)
/// asks nothing. Edit LiDAR points frees it in the view itself (its
/// clicks are where the pointer is).
#[test]
fn taking_a_tool_in_first_person_keeps_the_mouse() {
    let mut h = harness("free-mouse-tools");
    for tool in Tool::ALL {
        if tool == Tool::LidarEdit {
            continue;
        }
        {
            let r = h.state_mut().ready().unwrap();
            r.hotbar.hold(tool);
            r.view3d.captured = true;
        }
        h.run();
        assert!(captured(&mut h), "{tool:?}");
    }
}
