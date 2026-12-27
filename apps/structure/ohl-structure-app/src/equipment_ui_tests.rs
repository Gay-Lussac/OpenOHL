// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The Equipment window driven as a user would (egui_kittest): a piece added
//! at the joint selected, its values typed, copied and pasted, undone; the
//! same on a pole, without a joint.

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ohl_structure_edit::Handle;

use crate::app::StructureApp;
use crate::equipment_window::TITLE;
use crate::start_ui_tests::{new_from, structure};
use crate::tests::{copy_of, harness, menu, press};

type H = Harness<'static, StructureApp>;

/// The text fields of the window, in their order: name, joint, middle (3),
/// box (3), then the values.
const WEIGHT: usize = 8;

fn typed(h: &mut H, field: usize, text: &str) {
    let window = crate::tool_window_tests::window_rect(h, TITLE).expect("the window");
    let nth = |h: &H| {
        h.get_all_by_role(egui::accesskit::Role::TextInput)
            .filter(|n| window.contains(n.rect().center()))
            .nth(field)
            .expect("the field")
            .focus();
    };
    nth(h);
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(2);
    h.input_mut().events.push(egui::Event::Text(text.into()));
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
}

#[test]
fn equipment_is_added_typed_copied_and_undone() {
    let path = copy_of("type-02.ohls", "equipment");
    let mut h = harness(&path);
    let before = h.state().file.as_ref().unwrap().text();
    let joint = "L3B".to_owned();
    h.state_mut().selected = vec![Handle::Joint(joint.clone())];
    h.run_steps(2);
    menu(&mut h, "Loads", "Equipment…");
    h.run_steps(2);
    h.get_by_label("No equipment yet.");
    press(&mut h, "+ Equipment");
    h.run_steps(2);
    let e = structure(&h).equipment[0].clone();
    assert_eq!((e.name(0).as_str(), e.joint.as_ref()), ("E1", Some(&joint)));
    // What it lacks is said in the window.
    assert!(h.query_all_by_label_contains("no weight").next().is_some());
    typed(&mut h, WEIGHT, "1.5");
    typed(&mut h, WEIGHT + 1, "2");
    typed(&mut h, WEIGHT + 4, "1.1");
    for (k, v) in ["0.5", "0.8", "1.2"].into_iter().enumerate() {
        typed(&mut h, 5 + k, v);
    }
    let e = structure(&h).equipment[0].clone();
    assert_eq!(e.weight.map(|w| w.si()), Some(1500.0));
    assert_eq!(e.box_size(), Some([0.5, 0.8, 1.2]));
    assert!(ohl_structure_edit::equipment_lacks(&structure(&h), &e).is_empty());
    // A value that is none is refused, the file stays readable.
    typed(&mut h, WEIGHT + 1, "x");
    assert_eq!(structure(&h).equipment[0].drag, Some(2.0));
    assert!(h.state().file.as_ref().unwrap().error().is_none());

    press(&mut h, "Duplicate");
    h.run_steps(2);
    assert_eq!(structure(&h).equipment[1].name(1), "E2");
    typed(&mut h, 1, "L3D");
    assert_eq!(structure(&h).equipment[1].joint.as_deref(), Some("L3D"));
    h.state_mut().selected.clear();
    crate::help_ui_tests::shot(&mut h, "equipment", None);
    press(&mut h, "Delete");
    h.run_steps(2);
    assert_eq!(structure(&h).equipment.len(), 1);
    // Copy gives text that pastes as a row of its own.
    h.get_by_label("Copy").click();
    h.step();
    let copied = (h.output().platform_output.commands.iter()).find_map(|c| match c {
        egui::OutputCommand::CopyText(s) => Some(s.clone()),
        _ => None,
    });
    h.input_mut()
        .events
        .push(egui::Event::Paste(copied.expect("copied")));
    h.run_steps(3);
    assert_eq!(structure(&h).equipment.len(), 2);

    // Undone step by step to where it began.
    let f = h.state_mut().file.as_mut().unwrap();
    while f.undo().is_some() {}
    assert_eq!(f.text(), before);
    h.run_steps(2);
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(h.state().equipment.is_none());
}

/// On a structure without joints a new piece stands at its top: the pole's
/// outline where it has one, else its height.
#[test]
fn equipment_on_a_pole_stands_at_its_top() {
    let path = new_from("pole-1c", "equipment-pole", false);
    let added = |path: &std::path::Path| {
        let mut h = harness(path);
        menu(&mut h, "Loads", "Equipment…");
        h.run_steps(2);
        press(&mut h, "+ Equipment");
        h.run_steps(2);
        let t = structure(&h);
        assert_eq!(t.equipment[0].joint, None);
        t.equipment_place(&t.equipment[0]).unwrap()
    };
    assert_eq!(added(&path), [0.0, 0.0, 16.0]);
    let text = std::fs::read_to_string(&path).unwrap();
    let outline = "\n[pole]\noutline = [{ z = \"0 m\", diameter = \"400 mm\" }, \
                   { z = \"17 m\", diameter = \"250 mm\" }]\n";
    std::fs::write(&path, text + outline).unwrap();
    assert_eq!(added(&path), [0.0, 0.0, 17.0]);
}
