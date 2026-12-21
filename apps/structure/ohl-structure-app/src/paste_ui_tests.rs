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

/// The window's User guide button leads to its section.
#[test]
fn the_guide_button_leads_to_the_section() {
    let (page, anchor) = crate::paste_window::PASTE_PAGE;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs");
    let text = std::fs::read_to_string(root.join(format!("{page}.md"))).unwrap();
    assert!(ohl_ui::tool_window::has_heading(&text, anchor));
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

/// Members pasted into another structure whose libraries lack their section:
/// said before, written into its own library file on the paste; one paste
/// undone and made again brings one section, not two.
#[test]
fn a_section_comes_along_into_another_structure() {
    let (mut h, dir) = crate::apply_ui_tests::open("paste-from");
    let copy = |h: &mut Harness<'static, StructureApp>| {
        h.state_mut().selected = (0..4)
            .flat_map(|c| [format!("L1{c}"), format!("D1{c}"), format!("H2{c}")])
            .map(Handle::Member)
            .collect();
        h.step();
        h.input_mut().events.push(egui::Event::Copy);
        h.step();
        h.output()
            .platform_output
            .commands
            .iter()
            .find_map(|c| match c {
                egui::OutputCommand::CopyText(s) => Some(s.clone()),
                _ => None,
            })
            .expect("nothing copied")
    };
    let clip = copy(&mut h);
    assert!(clip.contains("[[used_section]]") && clip.contains("[[used_material]]"));
    let (mut h, there) = crate::apply_ui_tests::open("paste-into");
    let lib = there.join("Sections/example-sections.ohlsec");
    let text = std::fs::read_to_string(&lib).unwrap();
    let mut doc: toml_edit::DocumentMut = text.parse().unwrap();
    for s in doc["section"].as_array_of_tables_mut().unwrap().iter_mut() {
        if s["id"].as_str() == Some("EA-61x7") {
            s["t"] = toml_edit::value("5 mm");
        }
    }
    std::fs::write(&lib, doc.to_string()).unwrap();
    h.state_mut().reload_libraries();
    let copied = there.join("Sections/copied-sections.ohlsec");
    let paste = |h: &mut Harness<'static, StructureApp>| {
        h.input_mut().events.push(egui::Event::Paste(clip.clone()));
        h.run_steps(3);
        h.state_mut().selected = vec![Handle::Joint("J30".into())];
        wait(h);
    };
    paste(&mut h);
    assert!(!copied.exists());
    assert!(
        h.query_by_label_contains("the copy's comes along as EA-61x7-copy")
            .is_some()
    );
    crate::tool_window_tests::window_shot(&mut h, "Paste members from", "paste-along");
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Paste 12 member(s)")
        .click();
    h.run_steps(3);
    let once = std::fs::read_to_string(&copied).unwrap();
    assert_eq!(once.matches("[[section]]").count(), 1);
    assert!(once.contains("Copied from structure B"), "{once}");
    let t = h.state().file.as_ref().unwrap().structure();
    let n = |id: &str| {
        t.members
            .iter()
            .filter(|m| m.section.as_deref() == Some(id))
            .count()
    };
    assert_eq!((n("EA-61x7"), n("EA-61x7-copy")), (36, 12));
    assert_eq!(std::fs::read_to_string(&lib).unwrap(), doc.to_string());
    // Undone, the section stays; pasted again it is found, not doubled.
    h.state_mut().undo();
    h.run_steps(2);
    paste(&mut h);
    assert!(h.query_by_label_contains("comes along").is_none());
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Paste 12 member(s)")
        .click();
    h.run_steps(3);
    assert_eq!(std::fs::read_to_string(&copied).unwrap(), once);
    std::fs::remove_dir_all(dir).ok();
    std::fs::remove_dir_all(there).ok();
}

/// Onto a body a generator made: refused with the reason until its panels are
/// made ordinary, in the same window and the same undo step.
#[test]
fn a_generators_panels_are_made_ordinary_on_the_way() {
    use ohl_structure_edit::{Bracing, Generator, Kind, Panel, Panels};
    let (mut h, dir) = crate::apply_ui_tests::open("paste-ordinary");
    h.state_mut().selected = (0..4)
        .flat_map(|c| [format!("L1{c}"), format!("D1{c}"), format!("H2{c}")])
        .map(Handle::Member)
        .collect();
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
    // The structure is a generator's now.
    let g = Generator {
        id: "body".into(),
        kind: Kind::Panels(Panels {
            bottom: Some(0.0),
            feet: [4.4, 4.4],
            waist: [2.0, 2.0],
            panels: [3.0, 6.0, 8.5, 10.5]
                .map(|top| Panel {
                    top,
                    bracing: Bracing::X,
                    horizontal: true,
                    ..Default::default()
                })
                .to_vec(),
            ..Default::default()
        }),
    };
    let f = h.state_mut().file.as_mut().unwrap();
    f.edit_alone("empty", |doc, _| {
        for k in ["member", "node", "point", "connection", "plate"] {
            doc.remove(k);
        }
    });
    f.edit_alone("body", |doc, t| ohl_structure_edit::apply(doc, t, &g))
        .unwrap();
    let before = f.text();
    h.input_mut().events.push(egui::Event::Paste(clip));
    h.run_steps(3);
    h.state_mut().selected = vec![Handle::Joint("body-L2-1".into())];
    h.run_steps(3);
    assert!(
        h.query_by_label_contains("is made by generator body")
            .is_some()
    );
    crate::tool_window_tests::window_shot(&mut h, "Paste members from", "paste-refused");
    h.get_by_label("Make these panels ordinary members").click();
    h.run_steps(2);
    wait(&mut h);
    assert!(h.query_by_label_contains("(2 of 4)").is_some());
    assert!(
        h.query_by_label_contains("takes no new panel on top")
            .is_some()
    );
    // What goes is drawn: eight braces, until the tick is taken away.
    assert_eq!(h.state().paste_removes().len(), 8);
    crate::tool_window_tests::window_shot(&mut h, "Paste members from", "paste-ordinary");
    h.state_mut().selected.clear();
    crate::tool_window_tests::screen_shot(&mut h, "paste-ordinary");
    h.state_mut().paste_window.as_mut().unwrap().in_place = false;
    assert!(h.state().paste_removes().is_empty());
    h.state_mut().paste_window.as_mut().unwrap().in_place = true;
    wait(&mut h);
    assert_eq!(h.state().file.as_ref().unwrap().text(), before);
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Paste 4 member(s)")
        .click();
    h.run_steps(3);
    let t = h.state().file.as_ref().unwrap().structure();
    let there = |id: &str| t.members.iter().filter(|m| m.id == id).count();
    // The legs, horizontals and the panels beside it keep their names.
    assert_eq!((there("body-M1"), t.members.len()), (1, 4 * 16 - 8 + 4));
    assert!(!t.generators.is_empty());
    h.state_mut().undo();
    assert_eq!(h.state().file.as_ref().unwrap().text(), before);
    std::fs::remove_dir_all(dir).ok();
}

/// An arm goes onto the narrower legs above, its tip as far from the axis or
/// from the face, both said.
#[test]
fn an_arm_is_stretched_at_its_root() {
    use ohl_structure_edit::{ArmShape, Bracing, Crossarm, Generator, Kind, Panel, Panels};
    let (mut h, dir) = crate::apply_ui_tests::open("paste-arm");
    let body = Generator {
        id: "body".into(),
        kind: Kind::Panels(Panels {
            bottom: Some(0.0),
            feet: [4.4, 4.4],
            waist: [1.2, 1.2],
            panels: [4.0, 8.0, 10.0, 12.0, 14.0]
                .map(|top| Panel {
                    top,
                    bracing: Bracing::X,
                    horizontal: true,
                    ..Default::default()
                })
                .to_vec(),
            ..Default::default()
        }),
    };
    let f = h.state_mut().file.as_mut().unwrap();
    f.edit_alone("empty", |doc, _| {
        for k in ["member", "node", "point", "connection", "plate"] {
            doc.remove(k);
        }
    });
    f.edit_alone("body", |doc, t| ohl_structure_edit::apply(doc, t, &body))
        .unwrap();
    let label = f.edit_alone("point", |doc, t| {
        ohl_structure_edit::add_point(doc, t, [5.0, 0.0, 8.0])
    });
    let arm = Generator {
        id: "arm".into(),
        kind: Kind::Crossarm(Crossarm {
            points: vec![label],
            shape: ArmShape::Triangular,
            one_arm: false,
        }),
    };
    f.edit_alone("arm", |doc, t| ohl_structure_edit::apply(doc, t, &arm))
        .unwrap();
    let before = f.text();
    let ids: Vec<Handle> = f
        .structure()
        .members
        .iter()
        .filter(|m| m.made_by.as_deref() == Some("arm"))
        .map(|m| Handle::Member(m.id.clone()))
        .collect();
    assert_eq!(ids.len(), 4);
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
    h.input_mut().events.push(egui::Event::Paste(clip));
    h.run_steps(3);
    // On the other side: turned by 180° to start with, the tip there.
    h.state_mut().selected = vec![Handle::Joint("body-L4-2".into())];
    h.run_steps(2);
    wait(&mut h);
    assert_eq!(h.state().paste_window.as_ref().unwrap().turn, 2);
    h.state_mut().selected = vec![Handle::Joint("body-L4-1".into())];
    h.run_steps(2);
    wait(&mut h);
    assert_eq!(h.state().paste_window.as_ref().unwrap().turn, 0);
    // The arm's point stays at the old tip, and is said.
    assert!(
        h.query_by_label_contains("is at the copied arm's tip and does not come along")
            .is_some()
    );
    h.get_by_label("from the body's axis: 5.00 m (4.17 m from its face here)");
    let face = "from its face: 3.71 m (4.54 m from the axis here)";
    h.get_by_label(face);
    h.state_mut().selected.clear();
    h.state_mut().view_fit = true;
    crate::tool_window_tests::screen_shot(&mut h, "paste-arm");
    h.get_by_label(face).click();
    h.run_steps(2);
    wait(&mut h);
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Paste 4 member(s)")
        .click();
    h.run_steps(3);
    let t = h.state().file.as_ref().unwrap().structure();
    let far = t
        .nodes
        .iter()
        .map(|n| n.point.map(|v| v.si()))
        .filter(|p| (p[2] - 12.0).abs() < 1e-6)
        .map(|p| p[0])
        .fold(0.0, f64::max);
    assert!((far - 4.543).abs() < 2e-3, "{far}");
    h.state_mut().undo();
    assert_eq!(h.state().file.as_ref().unwrap().text(), before);
    std::fs::remove_dir_all(dir).ok();
}
