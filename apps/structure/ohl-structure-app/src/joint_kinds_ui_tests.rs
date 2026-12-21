// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The Joints panel's *Joints to detail* (2026-12-21): the kinds of a
//! tapering body with how many joints of each are detailed; a kind with a
//! detail opens the window that uses it at the others, one without opens a
//! joint. With `OHL_RENDER_PNG` set, the panel's picture for the user guide.

use egui_kittest::kittest::Queryable;

use crate::layout::Panel;

#[test]
fn the_joints_are_listed_by_kind_with_the_next_step_of_each() {
    let (mut h, dir) = crate::apply_ui_tests::open("joints-to-detail");
    h.state_mut().focus(Panel::Joints);
    h.run_steps(3);
    // Folded: nothing worked out.
    h.get_by_label("Joints to detail").click();
    h.run_steps(12);
    // The feet, the two levels between, the top.
    assert!(
        h.query_by_label_contains("3 kinds, 16 joints").is_some(),
        "no summary"
    );
    crate::tool_window_tests::screen_shot(&mut h, "joint-kinds");
    let use_it = "Use J10's at the others…";
    assert!(h.query_by_label_contains("Open J00").is_some());
    h.get_by_label(use_it).click();
    h.step();
    assert_eq!(h.state().apply_window.as_ref().unwrap().joint, "J10");
    h.state_mut().apply_window = None;
    h.run_steps(2);
    h.get_by_label("Open J00").click();
    h.run_steps(3);
    assert_eq!(
        h.state().selected,
        [ohl_structure_edit::Handle::Joint("J00".into())]
    );
    std::fs::remove_dir_all(dir).ok();
}
