// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A plate's holding bolts placed clear of a leg's other piece in the plan
//! (O44 L34, open question 47; built, in active development, not approved
//! yet) in the application: an invented leg in two pieces, the upper one
//! nested 150 mm down into the lower one, and a light diagonal onto a
//! plate on the lower piece. A run without the rule leaves the diagonal
//! for a hand detail (a plate on the inner face would lie in the nested
//! piece; on the outer face its holding bolts are not placed past the
//! lap); then Lay out joint: the plate on the outer face, its holding
//! bolts past the lap, the joint whole; Apply writes it in one undo step.
//! With `OHL_RENDER_PNG`, the user guide's picture (after).

use std::collections::BTreeMap;

use egui_kittest::kittest::Queryable;
use ohl_structure_edit::Handle;

use crate::tests::{copy_of, harness, menu};

const JOINT: &str = r#"format = "ohl-structure"
version = 32
id = "T"
name = "holding bolts past a lap"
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
point = ["4 m", "1 m", "0 m"]
support = "fixed"

[[member]]
id = "L1"
nodes = ["N1", "N2"]
section = "EA-100x10"
design = { class = "leg" }

[[member]]
id = "L2"
nodes = ["N2", "N3"]
section = "EA-61x7"
design = { class = "leg" }

[[member]]
id = "D1"
nodes = ["N4", "N2"]
section = "EA-45x5"
design = { class = "bracing", bolts = { diameter = "16 mm", count = 1 } }

[[connection]]
member = "L2"
joint = "N2"
onto = "L1"
face = "nested"
leg = "long"
cut = "-150 mm"
bolts = { count = 2, diameter = "16 mm", grade = "8.8" }
gauges = ["30 mm"]
gauge_lines = 1
pitch = "60 mm"
end_distance = "40 mm"
"#;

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

#[test]
fn a_plates_holding_bolts_are_placed_past_a_legs_nested_piece() {
    let path = copy_of("type-02.ohls", "solids-clear-ui");
    let dir = path.parent().unwrap().to_path_buf();
    let examples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries");
    let sections = format!(
        "{}\n{SECTIONS}",
        std::fs::read_to_string(examples.join("sections/example-sections.ohlsec")).unwrap()
    );
    std::fs::create_dir_all(dir.join("Sections")).unwrap();
    std::fs::write(dir.join("Sections/example-sections.ohlsec"), &sections).unwrap();
    // A run without the rule first (the tower the window opens on).
    let lib = ohl_structure_link::SectionLibrary::parse(&sections).unwrap();
    let bolts = Default::default();
    let off = ohl_structure_link::LayoutSettings {
        bolt: Some(ohl_structure_link::BoltArea::picked(None, 0.016, None)),
        solids_clear: false,
        ..Default::default()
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
    // (2026-12-04: a plate on the flange's inner face would lie in the
    // nested piece's flange along the lap — the plan keeps a plate's
    // outline clear of a member lapping the one it lies on —, and without
    // the rule its holding bolts on the outer face are not placed past
    // the lap: the diagonal is left for a hand detail, with the piece.)
    assert!(
        n2.hand.len() == 1 && n2.hand[0].contains("would run into L2"),
        "{:?}",
        n2.hand
    );
    let tower = dir.join("solids-clear.ohls");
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
        let view = ohl_core::env::var("SHOT_VIEW").ok();
        let v: Vec<f32> = view
            .as_deref()
            .unwrap_or("")
            .split(',')
            .filter_map(|x| x.parse().ok())
            .collect();
        // (From outside the leg's angle: the nuts on the lower piece's
        // flange, the plate behind it.)
        h.state_mut().joints.yaw = v.first().copied().unwrap_or(5.3);
        h.state_mut().joints.pitch = v.get(1).copied().unwrap_or(0.1);
        h.state_mut().joints.zoom = v.get(2).copied().unwrap_or(0.3);
        h.run_steps(4);
        crate::tool_window_tests::panel_shot(h, name);
    };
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
        // The plate's two holding bolts past the 150 mm lap.
        let pts: Vec<[f64; 2]> = o
            .plan
            .plates
            .iter()
            .filter_map(|p| p.hold.as_ref())
            .flat_map(|x| x.points.clone())
            .collect();
        assert!(pts.len() == 2 && pts.iter().all(|q| q[0] > 0.15), "{pts:?}");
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
    // No holding bolt runs into anything there.
    {
        let details = h.state_mut().joint_details().unwrap();
        let details = details.as_ref().as_ref().unwrap().clone();
        let j = details.joint("N2").unwrap();
        assert!(
            j.clashes
                .iter()
                .all(|c| !c.words().contains("holding bolt")),
            "{:?}",
            j.clashes.iter().map(|c| c.words()).collect::<Vec<_>>()
        );
    }
    shot(&mut h, "solids-clear-after");
    // One undo step takes it back.
    h.state_mut().file.as_mut().unwrap().undo();
    assert_eq!(h.state().file.as_ref().unwrap().text(), before);
    std::fs::remove_dir_all(dir).ok();
}
