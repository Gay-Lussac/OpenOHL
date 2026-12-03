// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Two light ends stacked on one face (O44 L34, decision 25; built, in
//! active development, not approved yet) in the application: an invented
//! joint — a light one-bolt diagonal (45 × 5) and a wide light one-bolt
//! horizontal (100 × 10) on the same face of an 80 mm leg's flange — laid
//! out without the detailing practice's option (both onto a plate) and
//! with it (the diagonal on the horizontal's leg, one bolt through both
//! legs and the flange, no plate); the joint details draw one bolt and
//! find no clash, the bolts' panel says the stack. With `OHL_RENDER_PNG`,
//! the user guide's pictures (before and after).

use std::collections::BTreeMap;

use egui_kittest::kittest::Queryable;
use ohl_structure_edit::Handle;

use crate::tests::{copy_of, harness, menu};

/// Added to the example section library: the invented angles.
const SECTIONS: &str = r#"
[[section]]
id = "EA-100x10"
name = "Equal angle 100 × 10 (invented)"
shape = "equal_angle"
h = "100 mm"
t = "10 mm"
r = "12 mm"

[[section]]
id = "EA-80x8"
name = "Equal angle 80 × 8 (invented)"
shape = "equal_angle"
h = "80 mm"
t = "8 mm"
r = "10 mm"

[[section]]
id = "EA-45x5"
name = "Equal angle 45 × 5 (invented)"
shape = "equal_angle"
h = "45 mm"
t = "5 mm"
r = "7 mm"
"#;

/// The shared bolt's invented joint on an 80 mm leg, both light ends on
/// the same face, the horizontal a 100 mm angle, M12 bolts.
fn joint() -> String {
    let base = crate::shared_ui_tests::JOINT
        .replace("id = \"SHARED\"", "id = \"STACK\"")
        .replace("section = \"EA-100x10\"", "section = \"EA-80x8\"")
        .replace("orientation = \"y-z-\"", "orientation = \"y+z-\"")
        .replace("diameter = \"16 mm\"", "diameter = \"12 mm\"");
    let at = base.find("id = \"H1\"").unwrap();
    let (head, tail) = base.split_at(at);
    format!("{head}{}", tail.replacen("EA-45x5", "EA-100x10", 1))
}

#[test]
fn two_light_ends_are_stacked_on_one_bolt_instead_of_a_plate() {
    let path = copy_of("type-02.ohls", "stack-ui");
    let dir = path.parent().unwrap().to_path_buf();
    let examples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries");
    let sections = format!(
        "{}{SECTIONS}",
        std::fs::read_to_string(examples.join("sections/example-sections.ohlsec")).unwrap()
    );
    std::fs::create_dir_all(dir.join("Sections")).unwrap();
    std::fs::write(dir.join("Sections/example-sections.ohlsec"), &sections).unwrap();
    let lib = ohl_structure_link::SectionLibrary::parse(&sections).unwrap();
    let bolts = Default::default();
    let run = |stack: bool| {
        let s = ohl_structure_link::LayoutSettings {
            bolt: Some(ohl_structure_link::BoltArea::picked(None, 0.016, None)),
            exact_plan: true,
            clash_tries: true,
            stack_light: stack,
            ..Default::default()
        };
        ohl_structure_link::lay_out(
            &joint(),
            &ohl_structure_link::RunAsk {
                library: &lib,
                bolts: &bolts,
                settings: &s,
                preset_fields: BTreeMap::new(),
                joints: Some(["N2".to_owned()].into()),
                replace_hand: false,
            },
        )
        .unwrap()
    };
    let shot = |h: &mut egui_kittest::Harness<'static, crate::app::StructureApp>, name: &str| {
        if ohl_core::env::var_os("OHL_RENDER_PNG").is_none() {
            return;
        }
        h.state_mut().open_in_detail(Handle::Joint("N2".into()));
        h.state_mut().focus(crate::layout::Panel::JointView);
        // (From the side the bolt's head is on: the upper end's leg, the
        // lower end's leg under it and the flange behind both.)
        h.state_mut().joints.yaw = 2.6;
        h.state_mut().joints.pitch = -0.7;
        h.state_mut().joints.zoom = 0.45;
        h.run_steps(4);
        crate::tool_window_tests::panel_shot(h, name);
    };
    // Without the option: both ends on one plate.
    let before = run(false);
    let n2 = before.joints.iter().find(|o| o.joint == "N2").unwrap();
    assert!(n2.written && n2.plates.len() == 1, "{:?}", n2.hand);
    let tower = dir.join("stack-before.ohls");
    std::fs::write(&tower, &before.text).unwrap();
    let mut h = harness(&tower);
    menu(&mut h, "Design", "Joint details");
    h.state_mut().selected = vec![Handle::Joint("N2".into())];
    h.run_steps(3);
    shot(&mut h, "stack-before");
    drop(h);
    // With it: stacked, no plate, one bolt, nothing runs into anything.
    let after = run(true);
    let n2 = after.joints.iter().find(|o| o.joint == "N2").unwrap();
    assert!(
        n2.written && n2.whole() && n2.plates.is_empty(),
        "{:?}",
        n2.hand
    );
    let tower = dir.join("stack-after.ohls");
    std::fs::write(&tower, &after.text).unwrap();
    let mut h = harness(&tower);
    menu(&mut h, "Design", "Joint details");
    h.state_mut().selected = vec![Handle::Joint("N2".into())];
    h.run_steps(3);
    {
        let f = h.state().file.as_ref().unwrap();
        let t = f.structure();
        assert!(t.plates.is_empty());
        assert_eq!(
            t.connection("D1", "N2").unwrap().stacked_on.as_deref(),
            Some("H1")
        );
        assert!(f.text().contains("version = 35"));
    }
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
    // The joint's table says the stack in the Onto column.
    assert!(
        h.query_all_by_value("L2, on H1").next().is_some(),
        "the Onto cell of the upper end names the lower end"
    );
    shot(&mut h, "stack-after");
    h.state_mut().selected = vec![Handle::Member("D1".into())];
    h.run_steps(3);
    let _ = h
        .query_all_by_label_contains("Stacked on the leg of")
        .count();
    std::fs::remove_dir_all(dir).ok();
}
