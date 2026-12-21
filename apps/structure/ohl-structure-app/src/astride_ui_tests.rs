// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A built-up member's end astride a gusset (O44 L34, question 44; built,
//! in active development, not approved yet) in the application: an
//! invented joint where a bracing of two angles back to back ends on a
//! diagonal of two angles back to back that runs on, its own gap in the
//! plane of the diagonal's gap — the sections' gaps (4 mm) thinner than
//! the practice's least plate (6 mm). Lay out joint puts a 6 mm gusset
//! between the diagonal's angles, the bracing astride it, the angles of
//! both taken 6 mm apart at the joint, said; Apply writes it in one undo
//! step. With `OHL_RENDER_PNG`, the user guide's pictures (before and
//! after).

use egui_kittest::kittest::Queryable;
use ohl_structure_edit::Handle;

use crate::tests::{copy_of, harness, menu};

/// Two angles back to back, 4 mm apart (invented), added to the example
/// sections.
const THIN: &str = r#"
[[section]]
id = "2L-thin"
name = "Two unequal angles 83 x 52 x 6 back to back, 4 mm apart (invented)"
shape = "double_angle"
h = "83 mm"
b = "52 mm"
t = "6 mm"
r = "7 mm"
gap = "4 mm"
back = "long"
"#;

const JOINT: &str = r#"format = "ohl-structure"
version = 31
id = "B"
name = "a built-up end astride a gusset"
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
section = "2L-thin"
design = { class = "bracing" }

[[member]]
id = "B2"
nodes = ["N", "N1"]
section = "2L-thin"
design = { class = "bracing" }

[[member]]
id = "R"
nodes = ["N", "F"]
section = "2L-thin"
roll = "43 deg"
design = { class = "bracing", bolts = { diameter = "16 mm", count = 2 } }

[[connection]]
member = "B1"
joint = "N"
kind = "continuous"
onto = "B2"
"#;

#[test]
fn a_built_up_end_is_laid_out_astride_a_gusset_between_a_built_up_members_angles() {
    let path = copy_of("type-02.ohls", "astride-ui");
    let dir = path.parent().unwrap().to_path_buf();
    let examples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries");
    let sections =
        std::fs::read_to_string(examples.join("sections/example-sections.ohlsec")).unwrap();
    std::fs::create_dir_all(dir.join("Sections")).unwrap();
    std::fs::write(
        dir.join("Sections/example-sections.ohlsec"),
        format!("{sections}{THIN}"),
    )
    .unwrap();
    let tower = dir.join("astride.ohls");
    std::fs::write(&tower, JOINT).unwrap();
    let mut h = harness(&tower);
    let shot = |h: &mut egui_kittest::Harness<'static, crate::app::StructureApp>, name: &str| {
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
            .unwrap_or("-0.9,0.25,0.45")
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
    h.state_mut().selected = vec![Handle::Joint("N".into())];
    h.run_steps(3);
    shot(&mut h, "astride-before");
    let before = h.state().file.as_ref().unwrap().text();
    menu(&mut h, "Design", "Joint details");
    h.state_mut().selected = vec![Handle::Joint("N".into())];
    h.run_steps(3);
    crate::layout_ui_tests::open_for_picked(&mut h);
    h.step();
    crate::layout_ui_tests::wait_preview(&mut h);
    {
        let w = h.state().layout_window.as_ref().unwrap();
        let p = w.preview.as_ref().unwrap();
        let o = p.run.joints.iter().find(|o| o.joint == "N").unwrap();
        assert!(o.whole(), "{:?} {:?}", o.hand, o.plan.left);
        // One gusset between the diagonal's angles, as thick as the
        // practice's least plate, held by its own bolts; the bracing on it.
        let [plate] = o.plan.plates.as_slice() else {
            panic!("{:?}", o.plan.plates)
        };
        assert!(plate.between && plate.hold.is_some(), "{plate:?}");
        assert!((plate.thickness - 0.006).abs() < 1e-9, "{plate:?}");
        assert_eq!(plate.members, ["R"]);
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
    // Nothing runs into anything; the three pieces say their angles are
    // taken 6 mm apart at the joint; the bracing's bolts pass through
    // both its angles (two shear planes).
    {
        let details = h.state_mut().joint_details().unwrap();
        let details = details.as_ref().as_ref().unwrap().clone();
        let j = details.joint("N").unwrap();
        assert!(
            j.clashes.is_empty(),
            "{:?}",
            j.clashes.iter().map(|c| c.words()).collect::<Vec<_>>()
        );
        for a in &j.arrivals {
            assert!(
                a.notes
                    .iter()
                    .any(|n| n.contains("taken 6 mm apart at this joint")),
                "{} {:?}",
                a.member,
                a.notes
            );
        }
        let r = j.arrivals.iter().find(|a| a.member == "R").unwrap();
        assert_eq!(r.planes.0.value, Some(2));
        assert_eq!(r.bolts_with_axes().count(), 2);
    }
    shot(&mut h, "astride-after");
    // One undo step takes it back.
    h.state_mut().file.as_mut().unwrap().undo();
    assert_eq!(h.state().file.as_ref().unwrap().text(), before);
    std::fs::remove_dir_all(dir).ok();
}
