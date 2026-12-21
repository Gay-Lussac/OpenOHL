// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A plate on a built-up member's angle held by its own bolts through that
//! angle's flange (O44 L34, decision 31, its first part; built, in active
//! development, not approved yet) in the application: an invented K joint
//! on a leg of two angles back to back, each diagonal with three bolts —
//! too many for the flange of the angle facing them. Lay out joint puts
//! both onto a plate on that angle's outer face, held by six bolts of its
//! own through that angle's flange; Apply writes it in one undo step.
//! With `OHL_RENDER_PNG`, the user guide's pictures (before and after).

use egui_kittest::kittest::Queryable;
use ohl_structure_edit::Handle;

use crate::tests::{copy_of, harness, menu};

const JOINT: &str = r#"format = "ohl-structure"
version = 31
id = "K"
name = "a plate on a built-up leg"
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
section = "2L-83x52x6"
design = { class = "leg" }

[[member]]
id = "L2"
nodes = ["N2", "N3"]
section = "2L-83x52x6"
design = { class = "leg" }

[[member]]
id = "D1"
nodes = ["N4", "N2"]
section = "EA-61x7"
orientation = "y-z+"
design = { class = "bracing", bolts = { diameter = "12 mm", count = 3 } }

[[member]]
id = "D2"
nodes = ["N5", "N2"]
section = "EA-61x7"
orientation = "z-y-"
design = { class = "bracing", bolts = { diameter = "12 mm", count = 3 } }
"#;

#[test]
fn a_plate_on_a_built_up_leg_is_held_by_bolts_through_the_angle_it_lies_on() {
    let path = copy_of("type-02.ohls", "built-up-holds-ui");
    let dir = path.parent().unwrap().to_path_buf();
    let examples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries");
    let sections =
        std::fs::read_to_string(examples.join("sections/example-sections.ohlsec")).unwrap();
    std::fs::create_dir_all(dir.join("Sections")).unwrap();
    std::fs::write(dir.join("Sections/example-sections.ohlsec"), &sections).unwrap();
    let tower = dir.join("built-up-holds.ohls");
    std::fs::write(&tower, JOINT).unwrap();
    let mut h = harness(&tower);
    let shot = |h: &mut egui_kittest::Harness<'static, crate::app::StructureApp>, name: &str| {
        if ohl_core::env::var_os("OHL_RENDER_PNG").is_none() {
            return;
        }
        h.state_mut().open_in_detail(Handle::Joint("N2".into()));
        h.state_mut().focus(crate::layout::Panel::JointView);
        // (Square to the plate's face: the plate on the leg's angle, the
        // two diagonals and the plate's own bolts along the leg.)
        let view = ohl_core::env::var("SHOT_VIEW")
            .ok()
            .filter(|v| !v.is_empty());
        let v: Vec<f32> = view
            .as_deref()
            .unwrap_or("0.3,0.1,0.33")
            .split(',')
            .filter_map(|x| x.parse().ok())
            .collect();
        h.state_mut().joints.yaw = v[0];
        h.state_mut().joints.pitch = v[1];
        h.state_mut().joints.zoom = v[2];
        h.run_steps(4);
        crate::tool_window_tests::panel_shot(h, name);
    };
    menu(&mut h, "Design", "Joint details");
    h.state_mut().selected = vec![Handle::Joint("N2".into())];
    h.run_steps(3);
    shot(&mut h, "built-up-holds-before");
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
        // One plate on the leg, not between its angles, held by six bolts
        // of its own (the two diagonals' three each on one side), said.
        let plate = o
            .plan
            .plates
            .iter()
            .find(|q| q.hold.is_some())
            .expect("a plate held by its own bolts");
        assert!(!plate.between, "{plate:?}");
        assert_eq!(plate.hold.as_ref().unwrap().points.len(), 6);
        assert!(
            o.plan
                .notes
                .iter()
                .any(|n| n.contains("6 provisional bolt(s) holding a plate on it")),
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
    // Nothing runs into anything there; the close-up has the plate's own
    // six bolts to draw.
    {
        let details = h.state_mut().joint_details().unwrap();
        let details = details.as_ref().as_ref().unwrap().clone();
        let j = details.joint("N2").unwrap();
        assert!(
            j.clashes.is_empty(),
            "{:?}",
            j.clashes.iter().map(|c| c.words()).collect::<Vec<_>>()
        );
        let holding: usize = j
            .plates
            .iter()
            .flat_map(|p| p.holding_ends())
            .map(|a| a.bolts_with_axes().count())
            .sum();
        assert_eq!(holding, 6);
    }
    shot(&mut h, "built-up-holds-after");
    // One undo step takes it back.
    h.state_mut().file.as_mut().unwrap().undo();
    assert_eq!(h.state().file.as_ref().unwrap().text(), before);
    std::fs::remove_dir_all(dir).ok();
}
