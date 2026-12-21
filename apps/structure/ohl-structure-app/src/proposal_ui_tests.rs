// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The windows that propose (2026-12-21), driven as a user would: the body
//! from the attachment points, the loads without a line, the new structure
//! with its dimensions; and what the Design steps say on the way.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ohl_structures::templates::Role;

use crate::app::StructureApp;
use crate::design_steps::{Status, next};
use crate::help_ui_tests::{left_pane, shot};
use crate::layout::Panel;
use crate::start::{NewStructure, Source};
use crate::start_ui_tests::{new_from, run_to_the_end, screen, structure};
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
    // The proposal is worked out beside the window: wait for it, as the
    // other tests of this window do, before a click.
    wait_for_answer(&mut h);
    h.get_by_label_contains("On one side of the line only");
    press(&mut h, "The other side too");
    assert_eq!(structure(&h).points.len(), n);
    assert!(h.query_by_label_contains("On one side of").is_none());
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

/// Loads without a line: from the spans to a calculated structure, said
/// to be typed by hand; the next step after a result over 100 % is to
/// choose the members.
#[test]
fn loads_are_typed_without_a_line() {
    let path = new_from("barrel-2c", "hand-loads", true);
    let mut h = harness(&path);
    h.get_by_label("Next: Propose the body…").click();
    h.run_steps(3);
    wait_for_answer(&mut h);
    press(&mut h, "Apply");
    assert_eq!(step(&mut h, "Load cases").0, Status::Open);
    h.state_mut().focus(Panel::Level);
    h.run_steps(2);
    press(&mut h, "Loads without a line…");
    {
        let w = h.state_mut().hand_loads.as_mut().unwrap();
        // The phases in one row, the earth wire in another, their strings'
        // weights from the structure.
        assert_eq!(w.rows.len(), 2, "{:?}", w.rows);
        assert!(w.rows.iter().all(|r| r.wire.string_weight > 0.0));
        assert!(
            w.cases(&StructureOf::of("barrel-2c")).is_ok(),
            "the strings' weight alone"
        );
        w.wind = 800.0;
        w.angle = 4.0;
        w.rows[0].at = "1-6".into();
        for (r, width) in w.rows.iter_mut().zip([0.030, 0.016]) {
            r.wire.weight = width * 550.0;
            r.wire.width = width;
            r.wire.wind_span = 350.0;
            r.wire.weight_span = 420.0;
            r.wire.tension = width * 1.1e6;
        }
    }
    h.run_steps(3);
    h.get_by_label_contains("\"Wind, from the left\": all wires together");
    shot(&mut h, "hand-loads", None);
    press(&mut h, "Add the two cases");
    h.get_by_label_contains("Added: Wind, from the left; Wind, from the right");
    h.key_press(eframe::egui::Key::Escape);
    h.run_steps(3);
    assert!(h.state().hand_loads.is_none());
    let (s, words) = step(&mut h, "Load cases");
    assert_eq!(s, Status::Done);
    assert!(words.contains("typed by hand, not from a line"), "{words}");
    // The forces are those of the spans: phase down 16.5 N/m × 420 m and
    // the string; across, at 4°, more from the left than from the right.
    let t = structure(&h);
    let sum = |case: &str| {
        let c = ohl_structure_loads::StructureLoadCases::from_structure(&t).unwrap();
        let c = c.into_iter().find(|c| c.name == case).unwrap();
        let mut f = [0.0; 3];
        for p in &c.structure.unwrap().point {
            let Some(ohl_structure_loads::Pick::These(v)) = &p.points else {
                panic!("{p:?}");
            };
            let d = p.direction.table_vector();
            for k in 0..3 {
                f[k] += d[k] * p.value * v.len() as f64;
            }
        }
        f
    };
    let (l, r) = (sum("Wind, from the left"), sum("Wind, from the right"));
    assert!(l[0] > 0.0 && r[0] < 0.0 && l[0] > -r[0], "{l:?} {r:?}");
    assert!((l[2] - r[2]).abs() < 1.0);
    // Every member far too slender: over 100 %, and what to do next.
    h.state_mut().file.as_mut().unwrap().edit("thin", |doc, t| {
        for m in &t.members {
            ohl_structure_edit::set_member_section(doc, &m.id, Some("EA-61x7"));
        }
    });
    h.run_steps(3);
    run_to_the_end(&mut h);
    let steps = steps_of(&mut h);
    assert!(steps.iter().any(|s| s.status == Status::Bad), "{steps:?}");
    let k = next(&steps).unwrap();
    assert!(
        steps[k]
            .buttons
            .iter()
            .any(|b| b.0 == "Choose the members…"),
        "{:?}",
        steps[k]
    );
    h.get_by_label("Next: Choose the members…");
    h.state_mut().focus(Panel::Level);
    h.run_steps(3);
    let rect = left_pane(&h);
    shot(&mut h, "design-steps", Some(rect));
    h.state_mut().focus(Panel::Results);
    h.run_steps(3);
    h.get_by_label_contains("Loads typed by hand, not from a line: Wind, from the left");
    screen(&mut h, "steps-failing");
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

/// A template built with its defaults.
struct StructureOf;

impl StructureOf {
    fn of(id: &str) -> ohl_structures::StructureType {
        use ohl_structures::LibraryItem;
        let mut n = NewStructure::default();
        let file = n.templates.iter().find(|t| t.1 == id).unwrap().0.clone();
        n.choose(Source::Template(file, Role::Suspension));
        ohl_structures::StructureType::parse(
            std::path::Path::new("x.ohls"),
            &crate::start::text_of(&n).unwrap(),
        )
        .unwrap()
    }
}

/// The dimensions of the window are those built; the role changes the
/// strings and not the dimensions; a structure there is copied under a
/// new id with its libraries.
#[test]
fn a_new_structure_has_the_dimensions_typed() {
    let path = new_from("barrel-2c", "sizes", true);
    let mut h = harness(&path);
    let mut n = NewStructure::default();
    let file = n
        .templates
        .iter()
        .find(|t| t.1 == "barrel-2c")
        .unwrap()
        .0
        .clone();
    n.choose(Source::Template(file, Role::Suspension));
    assert_eq!(n.id, "barrel-2c-suspension");
    n.sizes
        .as_mut()
        .unwrap()
        .values
        .dimensions
        .insert("half_2".into(), 9.5);
    n.set_role(Role::Strain);
    n.name_from_source();
    assert_eq!(n.id, "barrel-2c-strain");
    assert_eq!(n.sizes.as_ref().unwrap().values.dimensions["half_2"], 9.5);
    h.state_mut().new_structure = Some(n.clone());
    h.run_steps(3);
    h.get_by_label("Front view");
    crate::tool_window_tests::window_shot(&mut h, "New structure", "new-structure");
    let dir = path.parent().unwrap().to_path_buf();
    let new = dir.join("new/s.ohls");
    h.state_mut().create_structure(&new, &n).unwrap();
    let far = structure(&h)
        .points
        .iter()
        .map(|p| p.position()[0].si())
        .fold(0.0, f64::max);
    assert!((far - 9.5).abs() < 1e-9, "{far}");
    // A copy of it, elsewhere, with its libraries.
    let mut c = NewStructure::default();
    c.examples = false;
    c.choose(Source::Copy(new.clone()));
    assert!(c.error.is_none(), "{:?}", c.error);
    assert_eq!(c.id, "barrel-2c-strain-copy");
    let copy = dir.join("elsewhere/c.ohls");
    h.state_mut().create_structure(&copy, &c).unwrap();
    assert_eq!(structure(&h).id, "barrel-2c-strain-copy");
    assert!(dir.join("elsewhere/Bolts/example-bolts.ohlb").is_file());
    // A file that does not read is said, what was chosen stays.
    std::fs::write(dir.join("bad.ohls"), "id = 3").unwrap();
    c.choose(Source::Copy(dir.join("bad.ohls")));
    assert!(c.error.is_some());
    assert_eq!(c.source, Source::Copy(new));
    std::fs::remove_dir_all(dir).ok();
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
