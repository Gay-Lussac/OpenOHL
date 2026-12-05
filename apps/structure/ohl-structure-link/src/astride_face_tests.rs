// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! O44 L34, question 44's second form: a built-up member's end astride a
//! gusset on a flange's outer face
//! ([`crate::LayoutSettings::astride_face`]), on invented joints.

use std::collections::BTreeMap;

use crate::astride_tests::{joint, library};
use crate::joint_layout::{ASTRIDE_FACE_NOTE, BoltArea, LayoutSettings, NO_SINGLE_ANGLE};
use crate::joints::joint_details;
use crate::layout_run::{RunAsk, lay_out};
use ohl_core::geometry::vec3::dot;

fn settings() -> LayoutSettings {
    LayoutSettings {
        bolt: Some(BoltArea::picked(None, 0.016, None)),
        ..Default::default()
    }
}

fn off() -> LayoutSettings {
    LayoutSettings {
        astride_face: false,
        ..settings()
    }
}

fn run(text: &str, s: &LayoutSettings) -> crate::LayoutRun {
    let lib = library();
    let bolts = Default::default();
    let ask = RunAsk {
        library: &lib,
        bolts: &bolts,
        settings: s,
        preset_fields: BTreeMap::new(),
        joints: Some(["N".to_owned()].into()),
        replace_hand: false,
    };
    lay_out(text, &ask).unwrap()
}

/// The joints with the built-up end `R` (two angles back to back, `end`)
/// leaving N along the host's section axis `along` (1: y, 2: z) by `sign`
/// (and a little along the host), its backs parallel to the host's flange
/// that runs along that axis — every roll that lays them so.
fn joints(host: &str, end: &str, along: usize, sign: f64) -> Vec<String> {
    let probe = joint(host, end, [2.0, 0.0, 0.0], 0.0);
    let d = joint_details(&probe, &library(), &Default::default()).unwrap();
    let b1 = d
        .joint("N")
        .unwrap()
        .arrivals
        .iter()
        .find(|a| a.member == "B1")
        .unwrap();
    let q = b1.profile.clone().unwrap();
    let far = [0, 1, 2].map(|k| {
        let n = [2.0, 0.0, 2.0][k];
        ((n + sign * 1.5 * q.axes[along][k] + 0.6 * q.axes[0][k]) * 1e4).round() / 1e4
    });
    let normal = q.axes[3 - along];
    let mut out = Vec::new();
    for roll in (0..360).map(f64::from) {
        let text = joint(host, end, far, roll);
        let d = joint_details(&text, &library(), &Default::default()).unwrap();
        let r = d
            .joint("N")
            .unwrap()
            .arrivals
            .iter()
            .find(|a| a.member == "R")
            .unwrap();
        let p = r.profile.as_ref().unwrap();
        // The backs face along the section's y (two angles back to back,
        // long legs back to back): their plane's normal is y.
        if dot(p.axes[1], normal).abs() > 0.9999 {
            out.push(text);
        }
    }
    assert!(!out.is_empty());
    out
}

#[test]
fn a_built_up_end_goes_astride_a_plate_on_a_single_angles_flange() {
    let mut laid = 0;
    let mut inner = 0;
    for text in joints("EA-61x7", "2L-83x52x6", 2, 1.0) {
        // Off: left, as every built-up end was.
        let r = run(&text, &off());
        let o = r.joints.iter().find(|o| o.joint == "N").unwrap();
        assert!(o.plan.plates.is_empty() && !o.written, "{:?}", o.plan);
        assert!(
            o.plan
                .left
                .iter()
                .any(|l| l.starts_with("R: ") && l.contains(NO_SINGLE_ANGLE)),
            "{:?}",
            o.plan.left
        );
        let r = run(&text, &settings());
        let o = r.joints.iter().find(|o| o.joint == "N").unwrap();
        if o.plan.left.iter().any(|l| l.contains("inner face")) {
            // The angle the plan reads lies on the flange's inner face at
            // this roll: no plate is laid out there, said.
            inner += 1;
            assert!(!o.written, "{:?}", o.plan);
            continue;
        }
        laid += 1;
        assert!(o.written && o.hand.is_empty(), "{:?} {:?}", o.hand, o.plan);
        assert!(
            o.plan
                .notes
                .iter()
                .any(|n| n.starts_with("R: ") && n.contains(ASTRIDE_FACE_NOTE)),
            "{:?}",
            o.plan.notes
        );
        let [pl] = o.plan.plates.as_slice() else {
            panic!("{:?}", o.plan.plates)
        };
        assert!(
            !pl.between && pl.members == ["R"] && pl.hold.is_some(),
            "{pl:?}"
        );
        let tp = pl.thickness;
        let d = joint_details(&r.text, &library(), &Default::default()).unwrap();
        let j = d.joint("N").unwrap();
        assert!(j.clashes.is_empty(), "{:?}", j.clashes);
        let a = j.arrivals.iter().find(|a| a.member == "R").unwrap();
        assert!(crate::astride::astride_end(a));
        // Its bolts through its angle, the gusset and its other angle: two
        // shear planes.
        assert_eq!(a.planes.0.value, Some(2));
        assert!(
            (a.grip[0] - 0.006).abs() < 1e-9 && (a.grip[1] - tp - 0.006).abs() < 1e-9,
            "{:?}",
            a.grip
        );
        // A run again: the same file.
        assert_eq!(run(&r.text, &settings()).text, r.text);
    }
    assert!(laid > 0 && inner > 0, "{laid} {inner}");
}

#[test]
fn a_built_up_end_leaving_over_the_heel_is_left_said() {
    for text in joints("EA-61x7", "2L-83x52x6", 2, -1.0) {
        let r = run(&text, &settings());
        let o = r.joints.iter().find(|o| o.joint == "N").unwrap();
        assert!(o.plan.plates.is_empty() && !o.written, "{:?}", o.plan);
        assert!(
            o.plan.left.iter().any(|l| l.starts_with("R: ")
                && l.contains(NO_SINGLE_ANGLE)
                && l.contains("astride a plate on")),
            "{:?}",
            o.plan.left
        );
    }
}
