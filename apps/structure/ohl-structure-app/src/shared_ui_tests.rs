// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! One bolt through two light ends and the flange (O44 L34; built, in
//! active development, not approved yet) in the application: an invented
//! joint — a light one-bolt diagonal on the inner face of a 100 mm leg's
//! flange and a light one-bolt horizontal on its outer face — laid out
//! without the shared bolt (the horizontal onto a plate), then Lay out
//! joint: the two share one bolt through the flange, no plate; Apply writes
//! it in one undo step; the bolts' panel says it. With `OHL_RENDER_PNG`,
//! the user guide's pictures (before and after).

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

pub(crate) const JOINT: &str = r#"format = "ohl-structure"
version = 31
id = "SHARED"
name = "one bolt through two light ends"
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
point = ["1.5 m", "0 m", "1 m"]
support = "fixed"

[[node]]
id = "N6"
point = ["1.5 m", "0 m", "3 m"]
support = "fixed"

[[member]]
id = "L1"
nodes = ["N1", "N2"]
section = "EA-100x10"
orientation = "x+y+"
design = { class = "leg" }

[[member]]
id = "L2"
nodes = ["N2", "N3"]
section = "EA-100x10"
orientation = "x+y+"
design = { class = "leg" }

[[member]]
id = "D1"
nodes = ["N4", "N2"]
section = "EA-45x5"
orientation = "y+z-"
design = { class = "redundant", bolts = { diameter = "16 mm", count = 1 } }

[[member]]
id = "H1"
nodes = ["N2", "N6"]
section = "EA-45x5"
orientation = "y-z-"
design = { class = "redundant", bolts = { diameter = "16 mm", count = 1 } }

[[connection]]
member = "L1"
joint = "N2"
kind = "continuous"
onto = "L2"
"#;

#[test]
fn two_light_ends_share_one_bolt_instead_of_a_plate() {
    let path = copy_of("type-02.ohls", "shared-bolt-ui");
    let dir = path.parent().unwrap().to_path_buf();
    let examples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries");
    let sections = format!(
        "{}{SECTIONS}",
        std::fs::read_to_string(examples.join("sections/example-sections.ohlsec")).unwrap()
    );
    std::fs::create_dir_all(dir.join("Sections")).unwrap();
    std::fs::write(dir.join("Sections/example-sections.ohlsec"), &sections).unwrap();
    // As a run without the shared bolt leaves it: H1 on a plate.
    let lib = ohl_structure_link::SectionLibrary::parse(&sections).unwrap();
    let bolts = Default::default();
    let off = ohl_structure_link::LayoutSettings {
        bolt: Some(ohl_structure_link::BoltArea::picked(None, 0.016, None)),
        exact_plan: true,
        clash_tries: true,
        shared_bolt: false,
        ..Default::default()
    };
    let before_run = ohl_structure_link::lay_out(
        JOINT,
        &ohl_structure_link::RunAsk {
            library: &lib,
            bolts: &bolts,
            settings: &off,
            preset_fields: BTreeMap::new(),
            joints: Some(["N2".to_owned()].into()),
            replace_hand: false,
        },
    )
    .unwrap();
    let n2 = before_run.joints.iter().find(|o| o.joint == "N2").unwrap();
    assert!(n2.written && n2.plates.len() == 1, "{:?}", n2.hand);
    let tower = dir.join("shared-bolt.ohls");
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
        // (From below the horizontal, on the flange's outer face: the two
        // ends and the one bolt whole — from above, the horizontal's
        // outstanding leg hides its bolt.)
        h.state_mut().joints.yaw = 0.7;
        h.state_mut().joints.pitch = -0.6;
        h.state_mut().joints.zoom = 0.8;
        h.run_steps(4);
        crate::tool_window_tests::panel_shot(h, name);
    };
    shot(&mut h, "shared-bolt-before");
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
        for (m, other) in [("D1", "H1"), ("H1", "D1")] {
            assert!(
                o.plan.notes.iter().any(|n| n.starts_with(&format!("{m}: "))
                    && n.contains(ohl_structure_link::SHARED)
                    && n.contains(other)),
                "{:?}",
                o.plan.notes
            );
        }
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
    let t = f.structure();
    assert!(t.plates.is_empty(), "the plate gone");
    assert_eq!(
        t.connection("D1", "N2").unwrap().shares_bolt.as_deref(),
        Some("H1")
    );
    assert_eq!(
        t.connection("H1", "N2").unwrap().shares_bolt.as_deref(),
        Some("D1")
    );
    assert!(f.text().contains("version = 33"));
    shot(&mut h, "shared-bolt-after");
    {
        let details = h.state_mut().joint_details().unwrap();
        let details = details.as_ref().as_ref().unwrap().clone();
        let j = details.joint("N2").unwrap();
        assert!(j.clashes.is_empty());
        assert_eq!(
            j.arrivals
                .iter()
                .map(|a| a.bolts_with_axes().count())
                .sum::<usize>(),
            1,
            "one bolt drawn at the joint"
        );
    }
    // One undo step takes it back.
    h.state_mut().file.as_mut().unwrap().undo();
    assert_eq!(h.state().file.as_ref().unwrap().text(), before);
    std::fs::remove_dir_all(dir).ok();
}
