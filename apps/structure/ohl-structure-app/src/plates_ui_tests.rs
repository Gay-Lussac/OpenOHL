// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Plates that are real (O44 L34 step 3; built, in active development, not
//! approved yet) in the application: an invented K joint — a three-bolt
//! and a two-bolt diagonal on one plate on a leg — laid out as before
//! step 3 (the plate held by as many bolts as the one member with most:
//! three), then Lay out joint: the plate held by as many bolts as its
//! members' bolts on the larger side (five); Apply writes it in one
//! undo step. With `OHL_RENDER_PNG`, the user guide's pictures (before
//! and after): the joint's close-up draws a plate's own bolts onto the
//! member it lies on since 2026-11-29.

use std::collections::BTreeMap;

use egui_kittest::kittest::Queryable;
use ohl_structure_edit::Handle;

use crate::tests::{copy_of, harness, menu};

const JOINT: &str = r#"format = "ohl-structure"
version = 31
id = "K"
name = "a plate and its holding bolts"
kind = "lattice"

[[node]]
id = "N1"
point = ["0 m", "0 m", "0 m"]
support = "fixed"

[[node]]
id = "N2"
point = ["0 m", "0 m", "3 m"]

[[node]]
id = "N3"
point = ["0 m", "0 m", "6 m"]
support = "fixed"

[[node]]
id = "N4"
point = ["2.5 m", "0 m", "0 m"]
support = "fixed"

[[node]]
id = "N5"
point = ["2.5 m", "0 m", "6 m"]
support = "fixed"

[[member]]
id = "L1"
nodes = ["N1", "N2"]
section = "EA-61x7"
orientation = "x+y+"
design = { class = "leg" }

[[member]]
id = "L2"
nodes = ["N2", "N3"]
section = "EA-61x7"
orientation = "x+y+"
design = { class = "leg" }

[[member]]
id = "D1"
nodes = ["N4", "N2"]
section = "EA-61x7"
orientation = "y-z+"
design = { class = "bracing", bolts = { diameter = "16 mm", count = 3 } }

[[member]]
id = "D2"
nodes = ["N5", "N2"]
section = "EA-61x7"
orientation = "z-y-"
design = { class = "bracing" }
"#;

#[test]
fn a_plate_is_held_by_as_many_bolts_as_its_members_bolts() {
    let path = copy_of("type-02.ohls", "plates-real-ui");
    let dir = path.parent().unwrap().to_path_buf();
    let examples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries");
    let sections =
        std::fs::read_to_string(examples.join("sections/example-sections.ohlsec")).unwrap();
    std::fs::create_dir_all(dir.join("Sections")).unwrap();
    std::fs::write(dir.join("Sections/example-sections.ohlsec"), &sections).unwrap();
    // As a run before step 3 left it: the plate held by as many bolts as
    // the one member on it with most (three).
    let lib = ohl_structure_link::SectionLibrary::parse(&sections).unwrap();
    let bolts = Default::default();
    let off = ohl_structure_link::LayoutSettings {
        bolt: Some(ohl_structure_link::BoltArea::picked(None, 0.016, None)),
        ..ohl_structure_link::LayoutSettings::default().plates_before_l34()
    };
    let before_run = ohl_structure_link::lay_out(
        JOINT,
        &ohl_structure_link::RunAsk {
            library: &lib,
            bolts: &bolts,
            settings: &off,
            preset_fields: BTreeMap::new(),
            joints: None,
            replace_hand: false,
        },
    )
    .unwrap();
    let held = |o: &ohl_structure_link::JointOutcome| -> Vec<usize> {
        o.plan
            .plates
            .iter()
            .filter_map(|p| p.hold.as_ref().map(|h| h.points.len()))
            .collect()
    };
    let n2 = before_run.joints.iter().find(|o| o.joint == "N2").unwrap();
    assert!(n2.written, "{:?}", n2.hand);
    assert_eq!(held(n2), vec![3], "{:?}", n2.plan);
    let tower = dir.join("plates-real.ohls");
    std::fs::write(&tower, &before_run.text).unwrap();
    let mut h = harness(&tower);
    menu(&mut h, "Design", "Joint details");
    h.state_mut().selected = vec![Handle::Joint("N2".into())];
    h.run_steps(3);
    let shot = |h: &mut egui_kittest::Harness<'static, crate::app::StructureApp>, name: &str| {
        if ohl_core::env::var_os("OHL_RENDER_PNG").is_none() {
            return;
        }
        h.state_mut().open_in_detail(Handle::Joint("N2".into()));
        h.state_mut().focus(crate::layout::Panel::JointView);
        // (Square to the plate's face: the plate, its two members and its
        // own bolts along the leg.)
        h.state_mut().joints.yaw = 0.3;
        h.state_mut().joints.pitch = 0.1;
        h.state_mut().joints.zoom = 0.33;
        h.run_steps(4);
        crate::tool_window_tests::panel_shot(h, name);
    };
    shot(&mut h, "plates-real-before");
    let before = h.state().file.as_ref().unwrap().text();
    menu(&mut h, "Design", "Joint details");
    h.state_mut().selected = vec![Handle::Joint("N2".into())];
    h.run_steps(3);
    crate::layout_ui_tests::open_for_picked(&mut h);
    h.step();
    crate::layout_ui_tests::wait_preview(&mut h);
    {
        let w = h.state().layout_window.as_ref().unwrap();
        let p = w.preview.as_ref().unwrap();
        let o = p.run.joints.iter().find(|o| o.joint == "N2").unwrap();
        assert!(o.whole(), "{:?}", o.hand);
        // D1's three bolts and D2's two (the picked bolt's) on one side
        // of the leg's line: five holding bolts, said.
        assert_eq!(held(o), vec![5], "{:?}", o.plan);
        assert!(
            o.plan
                .notes
                .iter()
                .any(|n| n.starts_with("L2: 5 provisional bolt(s) holding a plate on it")),
            "{:?}",
            o.plan.notes
        );
    }
    assert_eq!(h.state().file.as_ref().unwrap().text(), before);
    crate::layout_ui_tests::wait_apply(&mut h);
    h.get_all_by_label_contains("Apply (")
        .next()
        .unwrap()
        .click();
    h.run_steps(2);
    let f = h.state().file.as_ref().unwrap();
    assert!(f.undo_name().unwrap().starts_with("Lay out joints"));
    assert_eq!(f.structure().plates.len(), 1);
    // Nothing runs into anything there.
    {
        let details = h.state_mut().joint_details().unwrap();
        let details = details.as_ref().as_ref().unwrap().clone();
        let j = details.joint("N2").unwrap();
        assert!(
            j.clashes.is_empty(),
            "{:?}",
            j.clashes.iter().map(|c| c.words()).collect::<Vec<_>>()
        );
    }
    shot(&mut h, "plates-real-after");
    // The close-up draws the plate's own holding bolts (2026-11-29): the
    // five, each a head, a shank and a nut, beside the members' five.
    {
        let details = h.state_mut().joint_details().unwrap();
        let details = details.as_ref().as_ref().unwrap().clone();
        let j = details.joint("N2").unwrap();
        let holding: usize = j
            .plates
            .iter()
            .flat_map(|p| p.holding_ends())
            .map(|a| a.bolts_with_axes().count())
            .sum();
        assert_eq!(holding, 5);
        let members: usize = j.arrivals.iter().map(|a| a.bolts_with_axes().count()).sum();
        let heads = |with: bool| {
            let mut k = j.clone();
            if !with {
                for p in &mut k.plates {
                    p.leg_bolts = None;
                    p.also_bolts = None;
                }
            }
            crate::close_up::pieces_with(&k, true, 0.01, 0.04)
                .iter()
                .filter(|x| x.bolt == Some(ohl_structure_link::BoltPart::Head))
                .count()
        };
        assert!(members > 0 && heads(false) > 0);
        assert!(
            heads(true) > heads(false),
            "{} {}",
            heads(true),
            heads(false)
        );
    }
    // One undo step takes it back.
    h.state_mut().file.as_mut().unwrap().undo();
    assert_eq!(h.state().file.as_ref().unwrap().text(), before);
    std::fs::remove_dir_all(dir).ok();
}
