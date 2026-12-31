// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Where windows open: under the menus, inside the screen (2026-12-31: a
//! window without a place of its own opened over the File menu, and the
//! operation log was wider than the screen).

use super::*;

const SIZE: egui::Vec2 = egui::vec2(1500.0, 950.0);

fn harness(name: &str) -> Harness<'static, App> {
    let model = synthetic_project(name);
    let mut h = Harness::builder()
        .with_size(SIZE)
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    h
}

/// The bottom of the bar of the menus: under **File**, and the row of the
/// selection.
fn bar(h: &Harness<'_, App>) -> f32 {
    crate::menu::under_the_bar(&h.ctx).min.y
}

#[test]
fn a_window_opens_under_the_menus() {
    let mut h = harness("windows-under-the-menus");
    let file = h.get_by_label("File").rect();
    assert!(bar(&h) >= file.max.y, "{} {file:?}", bar(&h));
    h.state_mut().file_action = Some(crate::files::FileAction::Host);
    h.run_steps(5);
    let title = h
        .query_all_by_label("Host this project")
        .map(|n| n.rect())
        .collect::<Vec<_>>();
    assert!(!title.is_empty());
    assert!(title.iter().all(|r| r.min.y >= bar(&h)), "{title:?}");
    // The menu is there to be opened.
    h.get_by_label("File").click();
    h.run_steps(3);
    h.get_by_label("Host this project…");
}

#[test]
fn the_operation_log_is_inside_the_screen() {
    let mut h = harness("log-inside-the-screen");
    let r = h.state_mut().ready().unwrap();
    // An entry of many words: four library files of long names.
    let files: Vec<_> = (0..4)
        .map(|k| {
            let name = format!("{}{k}.ohlw", "a long name ".repeat(9));
            ("cables".to_owned(), name, Some(String::new()))
        })
        .collect();
    let session = &mut r.model.editing.as_mut().unwrap().session;
    session.keep_library_files("tester", &files).unwrap();
    r.history_open = true;
    h.run_steps(5);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE);
    let back: Vec<_> = (h.query_all_by_label("Back to here"))
        .map(|n| n.rect())
        .collect();
    assert!(!back.is_empty());
    // Whole in the window, not only under its edge.
    let window = crate::tests::tool_shots::window_rect(&h, "Operation log").unwrap();
    assert!(screen.contains_rect(window), "{window:?}");
    assert!(
        back.iter().all(|r| r.max.x <= window.max.x),
        "{window:?} {back:?}"
    );
}
