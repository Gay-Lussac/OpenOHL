// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Use this detail at other joints (2026-12-21): the window's list names
//! the joints of the kind, at any width, and what changes there; its button
//! is one undo step and writes what the list said; an unticked joint is
//! left; one detailed by hand is never ticked by itself; Escape changes
//! nothing. With `OHL_RENDER_PNG` set, the window's picture for the user
//! guide.

use std::collections::BTreeMap;
use std::fmt::Write;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::app::StructureApp;
use crate::tests::harness;

/// An invented body of four legs (face diagonals turning round it) with
/// its angles oriented from its shape and joint J10 laid out, the example
/// sections beside it.
pub(crate) fn open(tag: &str) -> (Harness<'static, StructureApp>, std::path::PathBuf) {
    open_laid(tag, &["J10"])
}

/// As [`open`], the joints `laid` laid out.
fn open_laid(tag: &str, laid: &[&str]) -> (Harness<'static, StructureApp>, std::path::PathBuf) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-structure-{tag}-{}", std::process::id())),
    );
    std::fs::create_dir_all(dir.join("Sections")).unwrap();
    let sections = root.join("libraries/sections/example-sections.ohlsec");
    std::fs::copy(&sections, dir.join("Sections/example-sections.ohlsec")).unwrap();
    let lib = ohl_structure_link::SectionLibrary::load(&sections).unwrap();
    let mut s =
        String::from("id = \"B\"\nname = \"symmetric body (invented)\"\nkind = \"lattice\"\n");
    let levels = [(0.0, 2.0), (3.0, 1.8), (6.0, 1.6), (8.5, 1.42)];
    let corners = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
    for (i, (z, h)) in levels.iter().enumerate() {
        for (c, (sx, sy)) in corners.iter().enumerate() {
            let _ = write!(
                s,
                "\n[[node]]\nid = \"J{i}{c}\"\npoint = [\"{} m\", \"{} m\", \"{z} m\"]\n{}",
                sx * h,
                sy * h,
                if i == 0 { "support = \"fixed\"\n" } else { "" }
            );
        }
    }
    let mut member = |id: String, a: String, b: String, class: &str| {
        let _ = write!(
            s,
            "\n[[member]]\nid = \"{id}\"\nnodes = [\"{a}\", \"{b}\"]\nsection = \"EA-61x7\"\n\
             kind = \"frame\"\ndesign = {{ class = \"{class}\" }}\n"
        );
    };
    for i in 0..3 {
        for c in 0..4 {
            member(
                format!("L{i}{c}"),
                format!("J{i}{c}"),
                format!("J{}{c}", i + 1),
                "leg",
            );
            member(
                format!("D{i}{c}"),
                format!("J{i}{c}"),
                format!("J{}{}", i + 1, (c + 1) % 4),
                "bracing",
            );
        }
    }
    for i in 1..4 {
        for c in 0..4 {
            member(
                format!("H{i}{c}"),
                format!("J{i}{c}"),
                format!("J{i}{}", (c + 1) % 4),
                "bracing",
            );
        }
    }
    let oriented = ohl_structure_link::orient_angles(
        &s,
        &lib,
        &ohl_structure_link::OrientAsk {
            members: None,
            replace_hand: true,
            ..Default::default()
        },
    )
    .unwrap()
    .text;
    let settings = ohl_structure_link::LayoutSettings {
        bolt: Some(ohl_structure_link::BoltArea::picked(None, 0.016, None)),
        ..Default::default()
    };
    let bolts = Default::default();
    let laid = ohl_structure_link::lay_out(
        &oriented,
        &ohl_structure_link::RunAsk {
            library: &lib,
            bolts: &bolts,
            settings: &settings,
            preset_fields: BTreeMap::new(),
            joints: Some(laid.iter().map(|j| (*j).to_owned()).collect()),
            replace_hand: false,
        },
    )
    .unwrap()
    .text;
    let tower = dir.join("body.ohls");
    std::fs::write(&tower, laid).unwrap();
    (harness(&tower), dir)
}

/// Runs frames until the window's preview is there (at most ~30 s).
pub(crate) fn wait_preview(h: &mut Harness<'static, StructureApp>) {
    for _ in 0..600 {
        h.step();
        if h.state()
            .apply_window
            .as_ref()
            .is_some_and(|w| w.preview.is_some())
        {
            h.run_steps(2);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("no preview");
}

#[test]
fn a_joints_detail_goes_to_the_joints_of_its_kind_in_one_undo_step() {
    let (mut h, dir) = open("apply-detail");
    let before = h.state().file.as_ref().unwrap().text();
    h.state_mut().apply_window = Some(crate::apply_window::ApplyWindow::new("J10"));
    h.step();
    wait_preview(&mut h);
    let taken = {
        let w = h.state().apply_window.as_ref().unwrap();
        let p = &w.preview.as_ref().unwrap().plan;
        let to: Vec<&str> = p.uses.iter().map(|a| a.joint.as_str()).collect();
        // Its own level's corners and the next one's, at another width.
        assert_eq!(
            to,
            ["J11", "J12", "J13", "J20", "J21", "J22", "J23"],
            "{:?}",
            p.left
        );
        for u in &p.uses {
            assert_eq!(w.ticked.contains(&u.joint), u.taken(), "{}", u.fit_words());
        }
        // Those that differ the same way share a row, or each its own.
        assert!(crate::apply_window::rows(p, false).len() < p.uses.len());
        assert_eq!(crate::apply_window::rows(p, true).len(), p.uses.len());
        w.ticked.clone()
    };
    assert!(
        ["J11", "J12", "J13"].iter().all(|j| taken.contains(*j)),
        "{taken:?}"
    );
    let title = "Use joint J10's detail at other joints";
    crate::tool_window_tests::window_shot(&mut h, title, "apply-detail");
    // Nothing written before the button; J13 unticked: left.
    assert_eq!(h.state().file.as_ref().unwrap().text(), before);
    let mut at = taken;
    at.remove("J13");
    h.state_mut().apply_window.as_mut().unwrap().ticked = at.clone();
    h.run_steps(2);
    let shown = {
        let w = h.state().apply_window.as_ref().unwrap();
        let ask = ohl_structure_link::use_detail::UseAsk {
            sections: &h.state().loads.sections,
            bolts: &Default::default(),
            dir: Some(&dir),
            limit_deg: w.limit_deg,
            sizes: w.sizes,
            only: None,
        };
        let plan = &w.preview.as_ref().unwrap().plan;
        ohl_structure_link::use_detail::use_detail(&before, (&before, "J10"), &ask, plan, &at)
            .unwrap()
    };
    let button = format!("Use at {} joints", at.len());
    h.get_by_label_contains(&button).click();
    // (Time for a layout following the edit, did one follow it.)
    for _ in 0..20 {
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(h.state().apply_window.is_none());
    let f = h.state().file.as_ref().unwrap();
    // The file is exactly what was worked out, nothing laid out after it;
    // the copies count as given by hand.
    assert_eq!(f.text(), shown);
    let rec = ohl_structure_link::LayoutRecord::of(f.structure());
    assert!(rec.joints.contains("J10"));
    assert!(!rec.joints.contains("J12"), "{:?}", rec.joints);
    assert!(f.undo_name().unwrap().starts_with("Joint J10's detail"));
    let t = f.structure();
    assert!(t.connection("D12", "J12").is_some_and(|c| c.cut.is_some()));
    assert!(t.connection("D13", "J13").is_none());
    let said = h.state().message.as_ref().unwrap().0.clone();
    assert!(said.contains("Not calculated yet"), "{said}");
    h.state_mut().file.as_mut().unwrap().undo();
    assert_eq!(h.state().file.as_ref().unwrap().text(), before);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn escape_closes_the_apply_window_and_changes_nothing() {
    let (mut h, dir) = open("apply-escape");
    let before = h.state().file.as_ref().unwrap().text();
    h.state_mut().apply_window = Some(crate::apply_window::ApplyWindow::new("J10"));
    h.step();
    h.key_press(eframe::egui::Key::Escape);
    h.step();
    assert!(h.state().apply_window.is_none());
    assert_eq!(h.state().file.as_ref().unwrap().text(), before);
    std::fs::remove_dir_all(dir).ok();
}

/// A joint of the kind detailed by hand is listed and not ticked; a click on
/// its row ticks it and shows it in the 3D view.
#[test]
fn a_joint_detailed_by_hand_is_not_ticked_and_a_row_is_shown_when_clicked() {
    let (mut h, dir) = open("apply-hand");
    h.state_mut()
        .file
        .as_mut()
        .unwrap()
        .edit_alone("an end by hand", |doc, _| {
            let text = format!(
                "{doc}\n[[connection]]\nmember = \"D11\"\njoint = \"J11\"\ncut = \"150 mm\"\n"
            );
            *doc = text.parse().unwrap();
        });
    h.state_mut().apply_window = Some(crate::apply_window::ApplyWindow::new("J10"));
    h.step();
    wait_preview(&mut h);
    assert!(
        !h.state()
            .apply_window
            .as_ref()
            .unwrap()
            .ticked
            .contains("J11")
    );
    h.state_mut().apply_window.as_mut().unwrap().each = true;
    h.run_steps(2);
    h.get_by_role_and_label(eframe::egui::accesskit::Role::CheckBox, "J11")
        .click();
    h.run_steps(2);
    assert!(
        h.state()
            .apply_window
            .as_ref()
            .unwrap()
            .ticked
            .contains("J11")
    );
    assert_eq!(
        h.state().selected,
        [ohl_structure_edit::Handle::Joint("J11".into())]
    );
    std::fs::remove_dir_all(dir).ok();
}

/// On a tower laid out: the joints of the kind with a detail of their own
/// (the layout's or a person's) are listed but never ticked by themselves;
/// All ticks the laid-out ones, not the one detailed by hand, which only its
/// own tick takes; the count line says how many are replaced.
#[test]
fn joints_with_their_own_detail_are_not_ticked_and_all_leaves_a_hand_detail() {
    let (mut h, dir) = open_laid("apply-own", &["J10", "J11", "J12"]);
    h.state_mut()
        .file
        .as_mut()
        .unwrap()
        .edit_alone("an end by hand", |doc, _| {
            let text = format!(
                "{doc}\n[[connection]]\nmember = \"D13\"\njoint = \"J13\"\ncut = \"150 mm\"\n"
            );
            *doc = text.parse().unwrap();
        });
    h.state_mut().apply_window = Some(crate::apply_window::ApplyWindow::new("J10"));
    h.step();
    wait_preview(&mut h);
    let ticked = |h: &Harness<'static, StructureApp>| {
        h.state().apply_window.as_ref().unwrap().ticked.clone()
    };
    {
        let w = h.state().apply_window.as_ref().unwrap();
        let p = &w.preview.as_ref().unwrap().plan;
        let u = |j: &str| p.uses.iter().find(|u| u.joint == j).expect(j);
        for j in ["J11", "J12"] {
            assert!(u(j).laid_out && !u(j).by_hand, "{j}: {:?}", u(j));
        }
        assert!(u("J13").by_hand && u("J13").own_tick());
        // Opened: none with a detail of its own ticked.
        for u in &p.uses {
            assert_eq!(w.ticked.contains(&u.joint), u.taken(), "{}", u.joint);
            if u.replaces() {
                assert!(!w.ticked.contains(&u.joint), "{}", u.joint);
            }
        }
    }
    h.state_mut().apply_window.as_mut().unwrap().each = true;
    h.run_steps(2);
    h.get_by_label("All").click();
    h.run_steps(2);
    let all = ticked(&h);
    assert!(all.contains("J11") && all.contains("J12"), "{all:?}");
    assert!(!all.contains("J13"), "{all:?}");
    h.get_by_label_contains("of them with their own detail (laid out) replaced");
    // Its own tick takes it.
    h.get_by_role_and_label(eframe::egui::accesskit::Role::CheckBox, "J13")
        .click();
    h.run_steps(2);
    assert!(ticked(&h).contains("J13"));
    h.get_by_label_contains("(2 laid out, 1 by hand)");
    std::fs::remove_dir_all(dir).ok();
}
