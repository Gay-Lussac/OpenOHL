// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A built-up end astride a gusset on a flange's face (O44 L34, question
//! 44's second form; built, in active development, not approved yet) in
//! the application: an invented joint where a bracing of two angles back
//! to back ends at a single-angle diagonal running on, its backs parallel
//! to one of the diagonal's legs, leaving the joint over that leg's toe.
//! Laid out, the end goes astride a plate on that leg's outer face: one of
//! its angles on the plate's far face, the other in the leg's own plane
//! past its toe, the plate held by bolts of its own through the leg. The
//! joint details draw it with nothing running into anything. With
//! `OHL_RENDER_PNG`, the user guide's pictures (before and after).

use std::collections::BTreeMap;

use ohl_structure_edit::Handle;

use crate::tests::{copy_of, harness};

const JOINT: &str = r#"format = "ohl-structure"
version = 18
id = "B"
name = "a built-up end astride a plate on a flange's face"
kind = "lattice"

[[node]]
id = "N0"
point = ["0 m", "0 m", "0 m"]
support = "fixed"

[[node]]
id = "N"
point = ["2 m", "0 m", "2 m"]

[[node]]
id = "N1"
point = ["4 m", "0 m", "4 m"]
support = "fixed"

[[node]]
id = "F"
point = ["2.4243 m", "-1.5 m", "2.4243 m"]
support = "fixed"

[[member]]
id = "B1"
nodes = ["N0", "N"]
section = "EA-61x7"
design = { class = "bracing" }

[[member]]
id = "B2"
nodes = ["N", "N1"]
section = "EA-61x7"
design = { class = "bracing" }

[[member]]
id = "R"
nodes = ["N", "F"]
section = "2L-83x52x6"
roll = "223 deg"
design = { class = "bracing" }

[[connection]]
member = "B1"
joint = "N"
kind = "continuous"
onto = "B2"
"#;

#[test]
fn a_built_up_end_is_shown_astride_a_plate_on_a_flanges_face() {
    let path = copy_of("type-02.ohls", "astride-face-ui");
    let dir = path.parent().unwrap().to_path_buf();
    let examples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries");
    let sections =
        std::fs::read_to_string(examples.join("sections/example-sections.ohlsec")).unwrap();
    std::fs::create_dir_all(dir.join("Sections")).unwrap();
    std::fs::write(dir.join("Sections/example-sections.ohlsec"), &sections).unwrap();
    let shot = |h: &mut egui_kittest::Harness<'static, crate::app::StructureApp>,
                name: &str,
                seen: &str| {
        if ohl_core::env::var_os("OHL_RENDER_PNG").is_none() {
            return;
        }
        h.state_mut().open_in_detail(Handle::Joint("N".into()));
        h.state_mut().focus(crate::layout::Panel::JointView);
        let view = ohl_core::env::var("SHOT_VIEW")
            .ok()
            .filter(|v| !v.is_empty());
        let v: Vec<f32> = view
            .as_deref()
            .unwrap_or(seen)
            .split(',')
            .filter_map(|x| x.parse().ok())
            .collect();
        h.state_mut().joints.yaw = v[0];
        h.state_mut().joints.pitch = v[1];
        h.state_mut().joints.zoom = v[2];
        h.run_steps(4);
        crate::tool_window_tests::panel_shot(h, name);
    };
    // Before: R drawn where its connection puts it, through the diagonal.
    let tower = dir.join("astride-face.ohls");
    std::fs::write(&tower, JOINT).unwrap();
    let mut h = harness(&tower);
    crate::tests::menu(&mut h, "Design", "Joint details");
    h.state_mut().selected = vec![Handle::Joint("N".into())];
    h.run_steps(3);
    shot(&mut h, "astride-face-before", "-0.6,-0.5,0.3");
    drop(h);
    // After: laid out with the layout's defaults.
    let lib = ohl_sections::SectionLibrary::parse(&sections).unwrap();
    let settings = ohl_structure_link::LayoutSettings {
        bolt: Some(ohl_structure_link::BoltArea::picked(None, 0.016, None)),
        ..Default::default()
    };
    let bolts = Default::default();
    let laid = ohl_structure_link::lay_out(
        JOINT,
        &ohl_structure_link::RunAsk {
            library: &lib,
            bolts: &bolts,
            settings: &settings,
            preset_fields: BTreeMap::new(),
            joints: Some(["N".to_owned()].into()),
            replace_hand: false,
        },
    )
    .unwrap()
    .text;
    assert!(
        laid.contains("[[plate]]") && laid.contains("[plate.leg_bolts]"),
        "{laid}"
    );
    let after = dir.join("astride-face-after.ohls");
    std::fs::write(&after, laid).unwrap();
    let mut h = harness(&after);
    crate::tests::menu(&mut h, "Design", "Joint details");
    h.state_mut().selected = vec![Handle::Joint("N".into())];
    h.run_steps(3);
    {
        let f = h.state().file.as_ref().unwrap();
        assert_eq!(f.structure().plates.len(), 1);
        let details = h.state_mut().joint_details().unwrap();
        let details = details.as_ref().as_ref().unwrap().clone();
        let j = details.joint("N").unwrap();
        assert!(
            j.clashes.is_empty(),
            "{:?}",
            j.clashes.iter().map(|c| c.words()).collect::<Vec<_>>()
        );
        let r = j.arrivals.iter().find(|a| a.member == "R").unwrap();
        assert_eq!(r.planes.0.value, Some(2));
    }
    shot(&mut h, "astride-face-after", "-0.6,-0.5,0.3");
    std::fs::remove_dir_all(dir).ok();
}
