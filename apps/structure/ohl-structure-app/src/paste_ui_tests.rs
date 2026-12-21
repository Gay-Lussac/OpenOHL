// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Members copied and pasted through their window (2026-12-21): the joint
//! clicked is where they go, drawn there first; the button writes them as
//! one undo step. With `OHL_RENDER_PNG` set, the pictures for the guide.

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ohl_structure_edit::Handle;

use crate::app::StructureApp;

fn wait(h: &mut Harness<'static, StructureApp>) {
    for _ in 0..600 {
        h.step();
        if h.state().paste_window.as_ref().is_some_and(|w| w.settled()) {
            h.run_steps(2);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("no try after 600 frames");
}

#[test]
fn members_copied_go_on_the_joint_clicked() {
    let (mut h, dir) = crate::apply_ui_tests::open("paste-members");
    // The second panel's members, on top of the body.
    let ids: Vec<Handle> = (0..4)
        .flat_map(|c| [format!("L1{c}"), format!("D1{c}"), format!("H2{c}")])
        .map(Handle::Member)
        .collect();
    h.state_mut().selected = ids;
    h.step();
    h.input_mut().events.push(egui::Event::Copy);
    h.step();
    let clip = h
        .output()
        .platform_output
        .commands
        .iter()
        .find_map(|c| match c {
            egui::OutputCommand::CopyText(s) => Some(s.clone()),
            _ => None,
        })
        .expect("nothing copied");
    let before = h.state().file.as_ref().unwrap().text();
    h.input_mut().events.push(egui::Event::Paste(clip));
    h.run_steps(3);
    assert!(
        h.query_by_label_contains("click one in the 3D view")
            .is_some()
    );
    h.state_mut().selected = vec![Handle::Joint("J30".into())];
    wait(&mut h);
    let t = h.state().file.as_ref().unwrap().structure();
    assert_eq!(h.state().paste_window.as_ref().unwrap().ghost(t).len(), 12);
    crate::tool_window_tests::window_shot(&mut h, "Paste members from", "paste-members");
    crate::tool_window_tests::screen_shot(&mut h, "paste-members");
    assert_eq!(h.state().file.as_ref().unwrap().text(), before);
    h.get_by_label_contains("Paste 12 member(s)").click();
    h.run_steps(3);
    assert!(h.state().paste_window.is_none());
    let t = h.state().file.as_ref().unwrap().structure();
    assert_eq!(t.members.len(), 36 + 12);
    assert_eq!(h.state().selected.len(), 12);
    h.state_mut().file.as_mut().unwrap().undo();
    assert_eq!(h.state().file.as_ref().unwrap().text(), before);
    std::fs::remove_dir_all(dir).ok();
}
