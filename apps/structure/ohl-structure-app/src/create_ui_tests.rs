// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Create the members from the outline (O49 stage 2): Design › Create the
//! members from the outline… opens the window, the creation runs on a
//! thread of its own, the proposal is a table, Apply takes the ticked
//! groups as one undo step, Escape changes nothing. On an invented outline
//! of a small square tower (two panels, X-braced faces, no section, no
//! group, no class) checked by the bundled ASCE 10-97 plugin (the default
//! code), the sizer's library of invented angles and the repository's
//! example bolts beside it.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::app::StructureApp;
use crate::create_window::CREATE_TITLE;
use crate::tests::harness;

/// The outline: a square tower of two panels of 1.2 m, 1.2 m wide at its
/// feet and 1 m at its top, each face X-braced, a horizontal on each face
/// at both levels; 8 kN along x, 4 kN along y and 25 kN down at each top
/// joint (the case "model").
pub(crate) fn outline() -> String {
    let mut s = String::from(
        "format = \"ohl-structure\"\nversion = 21\nid = \"outline-tower\"\nname = \"Outline \
         tower (invented)\"\nkind = \"lattice\"\n",
    );
    let corners = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
    let half = [0.6, 0.55, 0.5];
    for (level, h) in half.iter().enumerate() {
        for (k, (x, y)) in corners.iter().enumerate() {
            s.push_str(&format!(
                "\n[[node]]\nid = \"J{level}{k}\"\npoint = [\"{} m\", \"{} m\", \"{} m\"]\n{}",
                x * h,
                y * h,
                1.2 * level as f64,
                if level == 0 {
                    "support = \"pinned\"\n"
                } else {
                    ""
                }
            ));
        }
    }
    let mut member = |id: String, a: String, b: String| {
        s.push_str(&format!(
            "\n[[member]]\nid = \"{id}\"\nnodes = [\"{a}\", \"{b}\"]\n"
        ));
    };
    for level in 0..2 {
        let up = level + 1;
        for k in 0..4 {
            let n = (k + 1) % 4;
            member(
                format!("L{up}{k}"),
                format!("J{level}{k}"),
                format!("J{up}{k}"),
            );
            member(
                format!("D{up}{k}a"),
                format!("J{level}{k}"),
                format!("J{up}{n}"),
            );
            member(
                format!("D{up}{k}b"),
                format!("J{level}{n}"),
                format!("J{up}{k}"),
            );
            member(
                format!("H{up}{k}"),
                format!("J{up}{k}"),
                format!("J{up}{n}"),
            );
        }
    }
    for k in 0..4 {
        s.push_str(&format!(
            "\n[[load]]\nnode = \"J2{k}\"\nforce = [\"8 kN\", \"4 kN\", \"-25 kN\"]\n"
        ));
    }
    s
}

/// The outline in a folder of its own with its section library beside it.
fn open(tag: &str) -> (Harness<'static, StructureApp>, std::path::PathBuf) {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-structure-{tag}-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("Sections")).unwrap();
    std::fs::write(
        dir.join("Sections/angles.ohlsec"),
        crate::sizing_ui_tests::LIBRARY,
    )
    .unwrap();
    // The repository's example bolts (invented) beside it: the joint fit
    // takes the largest of them a created member's leg takes.
    std::fs::create_dir_all(dir.join("Bolts")).unwrap();
    std::fs::write(
        dir.join("Bolts/example-bolts.ohlb"),
        include_str!("../../../../libraries/bolts/example-bolts.ohlb"),
    )
    .unwrap();
    let path = dir.join("outline-tower.ohls");
    std::fs::write(&path, outline()).unwrap();
    (harness(&path), dir)
}

/// Runs frames until the proposal is there (at most ~60 s).
fn wait_result(h: &mut Harness<'static, StructureApp>) {
    for _ in 0..1200 {
        h.step();
        let w = h.state().create_window.as_ref().unwrap();
        assert!(w.error.is_none(), "{:?}", w.error);
        if w.result.is_some() {
            h.run_steps(2);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("no proposal");
}

#[test]
fn the_members_are_created_in_one_undo_step() {
    let (mut h, dir) = open("create-window");
    let before = h.state().file.as_ref().unwrap().text();
    assert!(
        !h.state()
            .file
            .as_ref()
            .unwrap()
            .structure()
            .detail()
            .is_design()
    );
    h.state_mut().open_create_window();
    h.run_steps(2);
    crate::tool_window_tests::window_shot(&mut h, CREATE_TITLE, "outline-members-setup");
    h.get_all_by_label("Create the members")
        .last()
        .unwrap()
        .click();
    h.run_steps(2);
    wait_result(&mut h);
    {
        let w = h.state().create_window.as_ref().unwrap();
        let c = &w.result.as_ref().unwrap().creation;
        assert!(
            c.sizing.over_target.is_empty(),
            "{:?}",
            c.sizing.over_target
        );
        assert_eq!(c.left_bare(), 0, "{:?}", c.groups);
        assert_eq!(c.sizing.fit[1], 0, "{:?}", c.sizing.notes);
        // One group of legs (their pieces in line and their mirror
        // images), the diagonals and the horizontals per panel and pair
        // of faces.
        let names: Vec<&str> = c.groups.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names.iter().filter(|n| n.starts_with("leg-")).count(), 1);
        assert_eq!(
            names.iter().filter(|n| n.starts_with("diagonal-")).count(),
            4
        );
        assert_eq!(
            names
                .iter()
                .filter(|n| n.starts_with("horizontal-"))
                .count(),
            4
        );
        // The roles come from the shape: said, with what is not on the
        // safe side.
        assert!(
            c.notes
                .iter()
                .any(|n| n.starts_with("NOT ON THE SAFE SIDE") && n.contains("redundant"))
        );
        // Every takeable group ticked.
        assert_eq!(w.accepted.len(), c.groups.len());
    }
    h.event(eframe::egui::Event::PointerMoved(eframe::egui::pos2(
        1290.0, 890.0,
    )));
    crate::tool_window_tests::window_shot(&mut h, CREATE_TITLE, "outline-members");
    // Nothing written before Apply.
    assert_eq!(h.state().file.as_ref().unwrap().text(), before);
    // (The notes say "Apply (" too: the button by its whole label.)
    h.run_steps(4);
    h.get_by_label("Apply (9 group(s))").click();
    h.run_steps(2);
    assert!(
        h.state().create_window.is_none(),
        "{:?}",
        h.state()
            .create_window
            .as_ref()
            .and_then(|w| w.error.clone())
    );
    let f = h.state().file.as_ref().unwrap();
    assert_ne!(f.text(), before);
    assert!(
        f.undo_name()
            .unwrap()
            .starts_with("Create the members from the outline")
    );
    let t = f.structure();
    assert!(t.detail().is_design(), "level 3 after Apply");
    assert!(
        t.members
            .iter()
            .all(|m| m.section.is_some() && m.group.is_some())
    );
    h.state_mut().file.as_mut().unwrap().undo();
    assert_eq!(h.state().file.as_ref().unwrap().text(), before);
    std::fs::remove_dir_all(dir).ok();
}

/// Section 5 (O49 stage 4): created, laid out and looped in one run; the
/// rounds reported, the best round applied as one undo step.
#[test]
fn level_2_to_4_in_one_run_and_one_undo_step() {
    let (mut h, dir) = open("create-window-l4");
    let before = h.state().file.as_ref().unwrap().text();
    h.state_mut().open_create_window();
    h.run_steps(2);
    h.get_by_label("5. Level 2 to 4: lay out the joints too")
        .click();
    h.run_steps(2);
    h.get_by_label("Lay out the joints too (level 2 to 4)")
        .click();
    h.run_steps(2);
    assert!(h.state().create_window.as_ref().unwrap().to_level_4);
    h.get_by_label("Create and lay out the joints").click();
    h.run_steps(2);
    for _ in 0..4800 {
        h.step();
        let w = h.state().create_window.as_ref().unwrap();
        assert!(w.error.is_none(), "{:?}", w.error);
        if w.level4.is_some() {
            h.run_steps(2);
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let found = {
        let w = h.state().create_window.as_ref().unwrap();
        let r = &w.level4.as_ref().expect("no level 2 to 4 answer").run;
        assert!(!r.rounds.is_empty(), "{r:?}");
        let best = &r.rounds[r.best];
        assert!(r.rounds.iter().all(|x| x.whole <= best.whole));
        assert!(!r.ended.is_empty());
        r.text.clone()
    };
    h.event(eframe::egui::Event::PointerMoved(eframe::egui::pos2(
        1290.0, 890.0,
    )));
    crate::tool_window_tests::window_shot(&mut h, CREATE_TITLE, "outline-members-level4");
    assert_eq!(h.state().file.as_ref().unwrap().text(), before);
    h.get_by_label("Apply (the best round)").click();
    h.run_steps(2);
    let f = h.state().file.as_ref().unwrap();
    // The file is the round shown, its joints not laid out once more
    // after it (until 2026-12-22 they were, and fewer stayed whole).
    assert_eq!(f.text(), found);
    assert!(
        f.undo_name()
            .unwrap()
            .starts_with("Create the members and lay out the joints")
    );
    assert!(f.structure().detail().is_design());
    h.state_mut().file.as_mut().unwrap().undo();
    assert_eq!(h.state().file.as_ref().unwrap().text(), before);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn escape_closes_the_create_window_and_changes_nothing() {
    let (mut h, dir) = open("create-escape");
    let before = h.state().file.as_ref().unwrap().text();
    h.state_mut().open_create_window();
    h.step();
    h.key_press(eframe::egui::Key::Escape);
    h.step();
    assert!(h.state().create_window.is_none());
    assert_eq!(h.state().file.as_ref().unwrap().text(), before);
    std::fs::remove_dir_all(dir).ok();
}

/// A structure whose members all have a section: the window says why it
/// cannot run and where to go instead; the action is greyed.
#[test]
fn nothing_to_create_is_said() {
    let dir = crate::temp_dirs::removed_at_end(std::env::temp_dir().join(format!(
        "ohl-structure-create-nothing-{}",
        std::process::id()
    )));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("Sections")).unwrap();
    std::fs::write(
        dir.join("Sections/angles.ohlsec"),
        crate::sizing_ui_tests::LIBRARY,
    )
    .unwrap();
    let path = dir.join("sizing-truss.ohls");
    std::fs::write(&path, crate::sizing_ui_tests::TRUSS).unwrap();
    let mut h = harness(&path);
    h.state_mut().open_create_window();
    h.run_steps(2);
    assert!(
        h.query_all_by_label_contains("Every member has a section already")
            .next()
            .is_some()
    );
    std::fs::remove_dir_all(dir).ok();
}
