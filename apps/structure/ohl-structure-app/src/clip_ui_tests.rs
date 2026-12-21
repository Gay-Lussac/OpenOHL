// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Copy, Cut and Paste (2026-12-21): a joint's detail through the list of
//! the joints it fits; a member's section and data and a member end onto
//! those selected, one undo step each; text that is no copy changes nothing;
//! a use of Paint a member is one undo step.

use eframe::egui;
use egui_kittest::Harness;
use ohl_structure_edit::Handle;

use crate::app::StructureApp;
use crate::apply_ui_tests::{open, wait_preview};
use crate::tools::Tool;

type App = Harness<'static, StructureApp>;

/// The clipboard's text after Copy (or Cut) from the keyboard.
fn copy(h: &mut App, cut: bool) -> Option<String> {
    h.input_mut().events.push(if cut {
        egui::Event::Cut
    } else {
        egui::Event::Copy
    });
    h.step();
    h.output()
        .platform_output
        .commands
        .iter()
        .find_map(|c| match c {
            egui::OutputCommand::CopyText(s) => Some(s.clone()),
            _ => None,
        })
}

fn paste(h: &mut App, text: &str) {
    h.input_mut()
        .events
        .push(egui::Event::Paste(text.to_owned()));
    h.step();
}

fn text(h: &App) -> String {
    h.state().file.as_ref().unwrap().text()
}

fn said(h: &App) -> String {
    h.state()
        .message
        .as_ref()
        .map(|m| m.0.clone())
        .unwrap_or_default()
}

fn member(id: &str) -> Handle {
    Handle::Member(id.to_owned())
}

#[test]
fn a_joints_detail_is_pasted_through_the_list_of_where_it_fits() {
    let (mut h, dir) = open("clip-joint");
    h.state_mut().selected = vec![Handle::Joint("J10".into())];
    h.step();
    {
        use egui_kittest::kittest::Queryable;
        h.get_by_label("Edit").click();
        h.run_steps(3);
        assert!(
            h.query_by_label_contains("Copy joint J10's detail")
                .is_some()
        );
        crate::tool_window_tests::screen_shot(&mut h, "edit-copy");
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
    }
    let clip = copy(&mut h, false).expect("nothing copied");
    assert!(clip.starts_with("format = \"ohl-structure-clip\""));
    h.state_mut().selected = vec![Handle::Joint("J12".into()), Handle::Joint("J00".into())];
    h.step();
    let before = text(&h);
    paste(&mut h, &clip);
    wait_preview(&mut h);
    {
        // Ticked: the one pasted onto that it fits, the other said.
        let w = h.state().apply_window.as_ref().unwrap();
        assert_eq!(w.ticked.iter().collect::<Vec<_>>(), ["J12"]);
        assert!(w.title().contains("from B"), "{}", w.title());
        use egui_kittest::kittest::Queryable;
        assert!(h.query_by_label_contains("Not at J00").is_some());
        h.get_by_label_contains("Use at 1 joint").click();
    }
    h.run_steps(3);
    let t = h.state().file.as_ref().unwrap().structure();
    assert!(t.connection("D12", "J12").is_some_and(|c| c.cut.is_some()));
    h.state_mut().file.as_mut().unwrap().undo();
    assert_eq!(text(&h), before);
    // Cut: taken out, one undo step; and it can be pasted back.
    h.state_mut().selected = vec![Handle::Joint("J10".into())];
    h.step();
    assert!(copy(&mut h, true).is_some());
    let t = h.state().file.as_ref().unwrap().structure();
    assert!(t.connections.iter().all(|c| c.joint != "J10"));
    // (The program had laid it out: no later edit lays it out again.)
    let shift = |doc: &mut toml_edit::DocumentMut, _: &_| {
        ohl_structure_edit::edits::set_member_roll(doc, "D10", 0.1);
    };
    h.state_mut().file.as_mut().unwrap().edit("a roll", shift);
    let t = h.state().file.as_ref().unwrap().structure();
    assert!(t.connections.iter().all(|c| c.joint != "J10"));
    h.state_mut().file.as_mut().unwrap().undo();
    h.state_mut().file.as_mut().unwrap().undo();
    assert_eq!(text(&h), before);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn members_and_ends_take_what_was_copied_and_other_text_changes_nothing() {
    let (mut h, dir) = open("clip-member");
    let sections = h.state().loads.sections.clone();
    let other = sections
        .sections
        .iter()
        .find(|s| s.id.starts_with("UA-"))
        .unwrap()
        .id
        .clone();
    h.state_mut()
        .file
        .as_mut()
        .unwrap()
        .edit("a section", |doc, _| {
            let s = doc.to_string().replacen(
                "id = \"L00\"\nnodes = [\"J00\", \"J10\"]\nsection = \"EA-61x7\"",
                &format!("id = \"L00\"\nnodes = [\"J00\", \"J10\"]\nsection = \"{other}\""),
                1,
            );
            *doc = s.parse().unwrap();
        });
    h.state_mut().selected = vec![member("L00")];
    h.step();
    let clip = copy(&mut h, false).unwrap();
    h.state_mut().selected = vec![member("L01"), member("L02")];
    h.step();
    let before = text(&h);
    paste(&mut h, &clip);
    let section = |h: &App, id: &str| {
        let t = h.state().file.as_ref().unwrap().structure();
        t.members
            .iter()
            .find(|m| m.id == id)
            .unwrap()
            .section
            .clone()
    };
    assert_eq!(section(&h, "L02").as_deref(), Some(other.as_str()));
    assert!(said(&h).contains("results are out of date"), "{}", said(&h));
    h.state_mut().file.as_mut().unwrap().undo();
    assert_eq!(text(&h), before);
    // An end: the member and its joint selected.
    h.state_mut().selected = vec![member("D10"), Handle::Joint("J10".into())];
    h.step();
    let end = copy(&mut h, false).unwrap();
    assert!(end.contains("what = \"end\""));
    h.state_mut().selected = vec![member("D12"), Handle::Joint("J12".into())];
    h.step();
    paste(&mut h, &end);
    let t = h.state().file.as_ref().unwrap().structure();
    let bolts = |m: &str, j: &str| t.connection(m, j).and_then(|c| c.bolts.clone());
    assert_eq!(bolts("D12", "J12"), bolts("D10", "J10"));
    // Text that is no copy, and a copy with nothing selected: said only.
    let before = text(&h);
    paste(&mut h, "D12\tJ12");
    assert!(said(&h).contains("holds no OHL-Structure copy"));
    h.state_mut().selected.clear();
    h.step();
    paste(&mut h, &clip);
    assert!(said(&h).contains("select the members"), "{}", said(&h));
    assert_eq!(text(&h), before);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_use_of_paint_a_member_is_one_undo_step() {
    let (mut h, dir) = open("clip-paint");
    h.state_mut()
        .file
        .as_mut()
        .unwrap()
        .edit("bracing", |doc, _| {
            let s = doc
                .to_string()
                .replacen("id = \"D20\"", "id = \"D20\"\nk = 0.9", 1);
            *doc = s.parse().unwrap();
        });
    let before = text(&h);
    h.state_mut().hold_tool(Tool::PaintMember);
    for m in ["D20", "D21", "D22", "D21"] {
        h.state_mut().tool_click(Some(member(m)), None);
    }
    let k = |h: &App, id: &str| {
        let t = h.state().file.as_ref().unwrap().structure();
        t.members.iter().find(|m| m.id == id).unwrap().k
    };
    assert_eq!(
        (k(&h, "D21"), k(&h, "D22"), k(&h, "D23")),
        (Some(0.9), Some(0.9), None)
    );
    h.state_mut().file.as_mut().unwrap().undo();
    assert_eq!(text(&h), before);
    h.state_mut().let_go_of_tool();
    assert!(h.state().painter.is_none());
    std::fs::remove_dir_all(dir).ok();
}

/// A section pasted on a leg whose joint is detailed: the joint that no
/// longer fits is named at the bottom of the window, a click goes to it, and
/// the line goes with the next edit.
#[test]
fn a_paste_names_the_joints_that_no_longer_fit() {
    use egui_kittest::kittest::Queryable;
    let (mut h, dir) = open("clip-misfits");
    // (J10's detail given by hand: else the program lays it out again.)
    h.state_mut()
        .file
        .as_mut()
        .unwrap()
        .edit_alone("by hand", |doc, t| {
            let mut rec = ohl_structure_link::LayoutRecord::of(t);
            rec.joints.clear();
            rec.provisional.clear();
            rec.write(doc);
            let a = "nodes = [\"J20\", \"J31\"]\nsection = \"";
            let text = doc.to_string();
            assert!(text.contains(&format!("{a}EA-61x7")));
            *doc = text
                .replacen(&format!("{a}EA-61x7"), &format!("{a}UA-83x52x6"), 1)
                .parse()
                .unwrap();
        });
    h.state_mut().selected = vec![member("D20")];
    h.step();
    let clip = copy(&mut h, false).unwrap();
    // (Far from the detailed joint: nothing to say.)
    let looked = |h: &mut App| {
        for _ in 0..600 {
            h.step();
            match &h.state().misfits {
                Some(m) if m.job.is_some() => {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                m => return m.as_ref().map(|m| (m.joints.clone(), m.not.clone())),
            }
        }
        panic!("not looked at in time");
    };
    h.state_mut().selected = vec![member("L21")];
    h.step();
    paste(&mut h, &clip);
    assert_eq!(looked(&mut h), Some((Vec::new(), None)));
    assert!(h.query_by_label_contains("no longer fit").is_none());
    h.state_mut().selected = vec![member("L00"), member("L10")];
    h.step();
    paste(&mut h, &clip);
    let (wrong, not) = looked(&mut h).expect("nothing looked at");
    assert_eq!(not, None);
    assert_eq!(
        wrong.iter().map(|w| w.0.as_str()).collect::<Vec<_>>(),
        ["J10"],
        "{wrong:?}"
    );
    h.run_steps(2);
    assert!(h.query_by_label("1 joint no longer fits:").is_some());
    crate::tool_window_tests::screen_shot(&mut h, "misfits");
    h.get_by_role_and_label(egui::accesskit::Role::Label, "J10")
        .click();
    h.run_steps(2);
    assert_eq!(h.state().selected, [Handle::Joint("J10".into())]);
    h.state_mut().file.as_mut().unwrap().undo();
    h.run_steps(2);
    assert!(h.state().misfits.is_none());
    std::fs::remove_dir_all(dir).ok();
}
