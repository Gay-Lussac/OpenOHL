// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Lap first (O44 L34; built, in active development, not approved yet) in
//! the application: an invented joint — a light one-bolt diagonal arriving
//! over the heel of a 100 mm leg's flange — laid out before L34 (onto a
//! plate that nothing holds: the joint not whole, said), then Lay out
//! joint: the end lapped onto the flange, no plate, the joint whole; Apply
//! writes it in one undo step. With `OHL_RENDER_PNG`, the user guide's
//! pictures (before and after).

use std::collections::BTreeMap;

use egui_kittest::kittest::Queryable;
use ohl_structure_edit::Handle;

use crate::tests::{copy_of, harness, menu};

/// Added to the example section library: an invented 100 mm leg angle and
/// an invented 45 mm bracing angle.
const SECTIONS: &str = r#"
[[section]]
id = "EA-100x10"
name = "Equal angle 100 × 10 (invented)"
shape = "equal_angle"
h = "100 mm"
t = "10 mm"
r = "12 mm"

[[section]]
id = "EA-45x5"
name = "Equal angle 45 × 5 (invented)"
shape = "equal_angle"
h = "45 mm"
t = "5 mm"
r = "7 mm"
"#;

const JOINT: &str = r#"format = "ohl-structure"
version = 31
id = "LAP"
name = "a lapped one-bolt end"
kind = "lattice"

[[node]]
id = "N1"
point = ["0 m", "1 m", "0 m"]
support = "fixed"

[[node]]
id = "N2"
point = ["0 m", "1 m", "5 m"]

[[node]]
id = "N3"
point = ["0 m", "1 m", "10 m"]
support = "fixed"

[[node]]
id = "N4"
point = ["-4 m", "1 m", "0 m"]
support = "fixed"

[[member]]
id = "L1"
nodes = ["N1", "N2"]
section = "EA-100x10"
design = { class = "leg" }

[[member]]
id = "L2"
nodes = ["N2", "N3"]
section = "EA-100x10"
design = { class = "leg" }

[[member]]
id = "D1"
nodes = ["N4", "N2"]
section = "EA-45x5"
design = { class = "bracing", bolts = { diameter = "16 mm", count = 1 } }

[[connection]]
member = "L1"
joint = "N2"
kind = "continuous"
onto = "L2"
"#;

#[test]
fn a_light_end_is_lapped_instead_of_a_plate_that_nothing_holds() {
    let path = copy_of("type-02.ohls", "lap-first-ui");
    let dir = path.parent().unwrap().to_path_buf();
    let examples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries");
    let sections = format!(
        "{}{SECTIONS}",
        std::fs::read_to_string(examples.join("sections/example-sections.ohlsec")).unwrap()
    );
    std::fs::create_dir_all(dir.join("Sections")).unwrap();
    std::fs::write(dir.join("Sections/example-sections.ohlsec"), &sections).unwrap();
    // As a run before L34 left it: D1 on a plate that nothing holds.
    let lib = ohl_structure_link::SectionLibrary::parse(&sections).unwrap();
    let bolts = Default::default();
    let off = ohl_structure_link::LayoutSettings {
        bolt: Some(ohl_structure_link::BoltArea::picked(None, 0.016, None)),
        lap_first: false,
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
    let n2 = before_run.joints.iter().find(|o| o.joint == "N2").unwrap();
    assert!(
        n2.written && !n2.whole() && n2.plates.len() == 1,
        "{:?}",
        n2.hand
    );
    assert!(
        n2.hand
            .iter()
            .any(|w| w.starts_with(ohl_structure_link::not_whole::NOT_HELD)),
        "{:?}",
        n2.hand
    );
    let tower = dir.join("lap-first.ohls");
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
        h.state_mut().joints.yaw = 0.6;
        h.state_mut().joints.pitch = 0.35;
        h.state_mut().joints.zoom = 0.9;
        h.run_steps(4);
        crate::tool_window_tests::panel_shot(h, name);
    };
    shot(&mut h, "lap-first-before");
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
        assert!(o.whole() && o.plates.is_empty(), "{:?}", o.hand);
        assert!(
            o.plan
                .notes
                .iter()
                .any(|n| n.starts_with("D1: ") && n.contains(ohl_structure_link::LAPPED)),
            "{:?}",
            o.plan.notes
        );
    }
    crate::tool_window_tests::window_shot(&mut h, "Lay out joints", "lay-out-joints-lapped");
    assert_eq!(h.state().file.as_ref().unwrap().text(), before);
    crate::layout_ui_tests::wait_apply(&mut h);
    h.get_all_by_label_contains("Apply (")
        .next()
        .unwrap()
        .click();
    h.run_steps(2);
    let f = h.state().file.as_ref().unwrap();
    assert!(f.undo_name().unwrap().starts_with("Lay out joints"));
    let t = f.structure();
    assert!(t.plates.is_empty(), "the plate gone");
    assert!(t.connection("D1", "N2").unwrap().cut.unwrap().si() < 0.0);
    assert!(f.text().contains("version = 32"));
    shot(&mut h, "lap-first-after");
    // A hand drag of the lapped end (Member end in the face view): it
    // moves from where it lies — past the work point —, never past the
    // heel rule; an end that is not lapped stops at the work point as
    // before.
    {
        let details = h.state_mut().joint_details().unwrap();
        let details = details.as_ref().as_ref().unwrap().clone();
        let j = details.joint("N2").unwrap();
        let d1 = j.arrivals.iter().find(|a| a.member == "D1").unwrap();
        let cut = d1.cut.value.unwrap();
        let floor = ohl_structure_link::hand_cut_floor(j, d1);
        assert!(floor <= cut && cut < 0.0, "{floor} {cut}");
        let along = |_: &ohl_structure_link::Arrival| ([0.0, 0.0], [1.0, 0.0]);
        let drag = |by: f64| crate::detail_tools::EndDrag {
            member: "D1".into(),
            joint: "N2".into(),
            from: [0.0, 0.0],
            now: [by, 0.0],
            bolt: None,
        };
        let axes = [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
        let moved = |by: f64, floor: f64| {
            crate::detail_tools::moved(d1, &drag(by), &along, axes, (0.001, floor)).0
        };
        assert!((moved(0.010, floor) - (cut + 0.010)).abs() < 1e-9);
        assert!((moved(-1.0, floor) - floor).abs() < 1e-12);
        assert!(moved(-1.0, 0.0).abs() < 1e-12);
        let l2 = j.arrivals.iter().find(|a| a.member == "L2").unwrap();
        assert!(ohl_structure_link::hand_cut_floor(j, l2).abs() < 1e-12);
    }
    // One undo step takes it back.
    h.state_mut().file.as_mut().unwrap().undo();
    assert_eq!(h.state().file.as_ref().unwrap().text(), before);
    std::fs::remove_dir_all(dir).ok();
}
