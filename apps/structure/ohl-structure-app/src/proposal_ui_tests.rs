// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The windows that propose (2026-12-21), driven as a user would: the body
//! from the attachment points, the loads without a line, the new structure
//! with its dimensions; and what the Design steps say on the way.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::app::StructureApp;
use crate::design_steps::{Status, next};
use crate::help_ui_tests::shot;
use crate::start::NewStructure;
use crate::start_ui_tests::{new_from, structure};
use crate::tests::{harness, menu, press};

type H = Harness<'static, StructureApp>;

/// Steps until the body window knows whether the body stands.
pub(crate) fn wait_for_answer(h: &mut H) {
    for _ in 0..600 {
        h.step();
        let w = h.state().body_window.as_ref().unwrap();
        if w.stands().is_some() {
            h.run_steps(2);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("no answer");
}

fn steps_of(h: &mut H) -> std::sync::Arc<Vec<crate::design_steps::Step>> {
    let ctx = h.ctx.clone();
    h.state_mut().design_steps(&ctx)
}

fn step(h: &mut H, title: &str) -> (Status, String) {
    let steps = steps_of(h);
    let s = steps
        .iter()
        .find(|s| s.title == title)
        .unwrap_or_else(|| panic!("no step {title}"));
    (s.status, s.detail.clone())
}

/// The whole body of every shipped lattice shape with one button, one undo
/// step, standing before anything is written.
#[test]
fn the_body_of_every_shape_is_proposed_and_stands() {
    for (_, id, _) in NewStructure::default().templates {
        let path = new_from(&id, &format!("propose-{id}"), true);
        let mut h = harness(&path);
        if structure(&h).kind == ohl_structures::structures::StructureKind::Pole {
            continue;
        }
        h.get_by_label("Next: Propose the body…").click();
        h.run_steps(3);
        wait_for_answer(&mut h);
        let w = h.state().body_window.as_ref().unwrap();
        assert_eq!(w.stands().unwrap(), &Ok(()), "{id}");
        assert!(structure(&h).members.is_empty(), "written before Apply");
        if id == "barrel-2c" {
            shot(&mut h, "body-window", None);
        }
        press(&mut h, "Apply");
        assert!(h.state().body_window.is_none());
        let m = h.state().message.clone();
        assert!(!m.as_ref().is_some_and(|m| m.1), "{id}: {m:?}");
        let t = structure(&h);
        assert!(t.members.len() > 60, "{id}: {}", t.members.len());
        assert!(t.nodes.iter().filter(|n| n.support.is_some()).count() >= 4);
        assert_eq!(step(&mut h, "Body").0, Status::Done);
        assert_eq!(step(&mut h, "Feet").0, Status::Done);
        h.state_mut().file.as_mut().unwrap().undo();
        h.run_steps(2);
        assert!(structure(&h).members.is_empty(), "one undo step");
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }
}

/// Points on one side only: the second circuit is offered in the window
/// and under the points table, once.
#[test]
fn the_other_side_is_offered() {
    let path = new_from("barrel-2c", "other-side", true);
    let mut h = harness(&path);
    let right: Vec<String> = structure(&h)
        .points
        .iter()
        .filter(|p| p.position()[0].si() > 0.5)
        .map(|p| p.label.clone())
        .collect();
    assert_eq!(right.len(), 3);
    let n = structure(&h).points.len();
    h.state_mut().selected = right
        .iter()
        .cloned()
        .map(ohl_structure_edit::Handle::Point)
        .collect();
    h.key_press(eframe::egui::Key::Delete);
    h.run_steps(3);
    if structure(&h).points.len() == n {
        // The key asks first on some layouts: cut from the file instead.
        h.state_mut().file.as_mut().unwrap().edit("cut", |doc, _| {
            let gone = |t: &toml_edit::Table, k: &str| {
                t.get(k)
                    .and_then(|v| v.as_str())
                    .is_some_and(|l| right.iter().any(|r| r == l))
            };
            let wires: Vec<String> = doc["string"]
                .as_array_of_tables()
                .unwrap()
                .iter()
                .filter(|s| gone(s, "top"))
                .map(|s| s["wire"].as_str().unwrap().to_owned())
                .collect();
            let aot =
                |d: &mut toml_edit::DocumentMut, k: &str, f: &dyn Fn(&toml_edit::Table) -> bool| {
                    d[k].as_array_of_tables_mut().unwrap().retain(|t| !f(t));
                };
            aot(doc, "string", &|t| gone(t, "top"));
            aot(doc, "point", &|t| gone(t, "label"));
            aot(doc, "wire", &|t| {
                t.get("label")
                    .and_then(|v| v.as_str())
                    .is_some_and(|l| wires.iter().any(|w| w == l))
            });
        });
    }
    h.run_steps(2);
    assert_eq!(structure(&h).points.len(), n - 3);
    menu(&mut h, "Body", "Body from the attachment points…");
    h.run_steps(2);
    h.get_by_label_contains("On one side of the line only");
    press(&mut h, "The other side too");
    assert_eq!(structure(&h).points.len(), n);
    assert!(h.query_by_label_contains("On one side of").is_none());
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

/// A pole's steps are its own; nothing says "done" of a structure that was
/// not calculated, and what nobody checks is a step.
#[test]
fn a_pole_has_steps_of_its_own_and_nothing_is_done_unchecked() {
    let path = new_from("pole-1c", "pole-steps", true);
    let mut h = harness(&path);
    let steps = steps_of(&mut h);
    let titles: Vec<&str> = steps.iter().map(|s| s.title).collect();
    assert!(
        !titles.contains(&"Body") && !titles.contains(&"Feet"),
        "{titles:?}"
    );
    assert!(titles.contains(&"Load cases"), "{titles:?}");
    assert!(steps.iter().any(|s| s.status == Status::Note), "{titles:?}");
    assert!(next(&steps).is_some());
    let calculated = steps.iter().find(|s| s.title == "Check").unwrap();
    assert_ne!(calculated.status, Status::Done);
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}
