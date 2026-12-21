// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Selecting many at once (2026-12-21): a box drawn with Shift adds what is
//! in it and leaves the view where it is; Edit › Select takes the whole
//! panel of a member. With `OHL_RENDER_PNG` set, the picture for the guide.

use eframe::egui;
use ohl_structure_edit::Handle;

use crate::navigation_tests::drag;

#[test]
fn a_box_with_shift_selects_and_edit_select_takes_the_panel() {
    let (mut h, dir) = crate::apply_ui_tests::open("select-more");
    h.run_steps(3);
    // No GPU: no view to draw in.
    if let Some(rect) = h.state().view_rect() {
        let before = h.state().view_camera().unwrap().yaw;
        h.state_mut().selected.clear();
        let shift = egui::Modifiers::SHIFT;
        let (a, b) = (rect.left_top() + egui::vec2(3.0, 40.0), rect.right_bottom());
        let by = b - a - egui::vec2(3.0, 3.0);
        drag(&mut h, a, by, egui::PointerButton::Primary, shift);
        // (All of it lies in the view.)
        let n = h.state().selected.len();
        assert_eq!(n, 16 + 12 + 24, "{:?}", h.state().message);
        assert_eq!(h.state().view_camera().unwrap().yaw, before);
    }
    h.state_mut().selected = vec![Handle::Member("D10".into())];
    h.run_steps(2);
    crate::tests::menu_path(&mut h, &["Edit", "Select", "This panel"]);
    let held = &h.state().selected;
    // Four legs and braces, the horizontals of both its levels, eight joints.
    assert_eq!(held.len(), 4 + 4 + 8 + 8, "{held:?}");
    crate::tool_window_tests::screen_shot(&mut h, "select-panel");
    std::fs::remove_dir_all(dir).ok();
}
