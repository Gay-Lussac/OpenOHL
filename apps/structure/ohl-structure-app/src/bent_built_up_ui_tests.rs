// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A plate bent round an angle of a built-up member (O44 L34, question
//! 50 (a); built, in active development, not approved yet) in the
//! application: an invented joint where a redundant single angle lies on
//! the inner face of the long leg of one angle of a diagonal of two angles
//! back to back and leaves the joint over that angle's short leg. Laid out
//! as the run plans a joint where a plate between the angles lays out less
//! (no plate between them), the end goes onto a plate bent round that
//! short leg, its flat held by bolts of its own through that one angle
//! (`[plate.leg_bolts]` `angle`, structure file version 36). The joint
//! details draw it with nothing running into anything. With
//! `OHL_RENDER_PNG`, the user guide's pictures (before and after).

use std::collections::BTreeMap;

use ohl_structure_edit::Handle;

use crate::tests::{copy_of, harness};

/// Two unequal angles 100 × 90 × 8, the long legs back to back 10 mm
/// apart (invented), added to the example sections.
const WIDE: &str = r#"
[[section]]
id = "2L-wide"
name = "Two unequal angles 100 x 90 x 8 back to back, 10 mm apart (invented)"
shape = "double_angle"
h = "100 mm"
b = "90 mm"
t = "8 mm"
r = "10 mm"
gap = "10 mm"
back = "long"
"#;

const JOINT: &str = r#"format = "ohl-structure"
version = 18
id = "B"
name = "a plate bent round an angle of a built-up member"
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
point = ["2.4243 m", "1.5 m", "2.4243 m"]
support = "fixed"

[[member]]
id = "B1"
nodes = ["N0", "N"]
section = "2L-wide"
design = { class = "bracing" }

[[member]]
id = "B2"
nodes = ["N", "N1"]
section = "2L-wide"
design = { class = "bracing" }

[[member]]
id = "R"
nodes = ["N", "F"]
section = "EA-61x7"
roll = "47 deg"
design = { class = "redundant" }

[[connection]]
member = "B1"
joint = "N"
kind = "continuous"
onto = "B2"

[[connection]]
member = "R"
joint = "N"
face = "inside"
"#;

#[test]
fn an_end_over_a_built_up_angles_heel_is_shown_on_a_plate_bent_round_that_angle() {
    let path = copy_of("type-02.ohls", "bent-built-up-ui");
    let dir = path.parent().unwrap().to_path_buf();
    let examples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries");
    let sections =
        std::fs::read_to_string(examples.join("sections/example-sections.ohlsec")).unwrap();
    std::fs::create_dir_all(dir.join("Sections")).unwrap();
    std::fs::write(
        dir.join("Sections/example-sections.ohlsec"),
        format!("{sections}{WIDE}"),
    )
    .unwrap();
    // (Before: R running through the diagonal, seen from R's side; after:
    // from the short legs' side, where the bent plate's flat lies.)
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
    // Before: R drawn where its connection puts it, over the short leg.
    let tower = dir.join("bent-built-up.ohls");
    std::fs::write(&tower, JOINT).unwrap();
    let mut h = harness(&tower);
    crate::tests::menu(&mut h, "Design", "Joint details");
    h.state_mut().selected = vec![Handle::Joint("N".into())];
    h.run_steps(3);
    shot(&mut h, "bent-built-up-before", "-0.9,0.25,0.45");
    drop(h);
    // After: laid out without a plate between the angles.
    let lib = ohl_sections::SectionLibrary::parse(&format!("{sections}{WIDE}")).unwrap();
    let settings = ohl_structure_link::LayoutSettings {
        bolt: Some(ohl_structure_link::BoltArea::picked(None, 0.016, None)),
        between_plates: false,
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
    assert!(laid.contains("version = 36"), "{laid}");
    assert!(
        laid.contains("[plate.bend]") && laid.contains("angle = "),
        "{laid}"
    );
    let after = dir.join("bent-built-up-after.ohls");
    std::fs::write(&after, laid).unwrap();
    let mut h = harness(&after);
    crate::tests::menu(&mut h, "Design", "Joint details");
    h.state_mut().selected = vec![Handle::Joint("N".into())];
    h.run_steps(3);
    {
        let f = h.state().file.as_ref().unwrap();
        assert_eq!(f.structure().plates.len(), 2);
        assert!(
            f.structure()
                .plates
                .iter()
                .any(|p| p.leg_bolts.as_ref().is_some_and(|l| l.angle.is_some()))
        );
        let details = h.state_mut().joint_details().unwrap();
        let details = details.as_ref().as_ref().unwrap().clone();
        let j = details.joint("N").unwrap();
        assert!(
            j.clashes.is_empty(),
            "{:?}",
            j.clashes.iter().map(|c| c.words()).collect::<Vec<_>>()
        );
    }
    shot(&mut h, "bent-built-up-after", "2.2,0.3,0.5");
    std::fs::remove_dir_all(dir).ok();
}
