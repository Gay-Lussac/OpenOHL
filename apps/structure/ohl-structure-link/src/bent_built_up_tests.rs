// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! O44 L34, question 50 (a) (decided 2026-12-04): a plate bent round an
//! angle of a built-up member, its holding bolts naming that angle
//! (`[plate.leg_bolts]` `angle`, structure file version 36) — on an
//! invented joint.

use std::collections::BTreeMap;

use ohl_core::geometry::vec3::{dot, sub};

use crate::joint_layout::{BoltArea, LayoutSettings};
use crate::joints::joint_details;
use crate::layout_run::{RunAsk, lay_out};

/// The example sections and one more: two unequal angles 100 × 90 × 8,
/// the long legs back to back 10 mm apart — a short leg wide enough for a
/// bent plate's own bolts.
fn library() -> ohl_sections::SectionLibrary {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/sections/example-sections.ohlsec");
    let text = std::fs::read_to_string(path).unwrap();
    ohl_sections::SectionLibrary::parse(&format!(
        r#"{text}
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
"#
    ))
    .unwrap()
}

/// An invented built-up diagonal (two unequal angles, the long legs back
/// to back, a 10 mm gap) in two pieces B1, B2 through joint N, one part
/// there, and a redundant `R` arriving at N from `far`, rolled `roll`°,
/// on the inner face of the leg it bolts onto.
fn joint(far: [f64; 3], roll: f64) -> String {
    format!(
        r#"format = "ohl-structure"
version = 18
id = "B"
name = "b"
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
point = ["{} m", "{} m", "{} m"]
support = "fixed"

[[member]]
id = "B1"
nodes = ["N0", "N"]
section = "2L-wide"
design = {{ class = "bracing" }}

[[member]]
id = "B2"
nodes = ["N", "N1"]
section = "2L-wide"
design = {{ class = "bracing" }}

[[member]]
id = "R"
nodes = ["N", "F"]
section = "EA-61x7"
roll = "{roll} deg"
design = {{ class = "redundant" }}

[[connection]]
member = "B1"
joint = "N"
kind = "continuous"
onto = "B2"

[[connection]]
member = "R"
joint = "N"
face = "inside"
"#,
        far[0], far[1], far[2]
    )
}

fn settings(on: bool) -> LayoutSettings {
    LayoutSettings {
        bolt: Some(BoltArea::picked(None, 0.016, None)),
        bent_built_up: on,
        // (R lies in the plane of the gap: on the inner face of a long leg
        // as its connection gives, not on a plate between the angles.)
        between_plates: false,
        ..Default::default()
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

/// The joints with `R` in the plane of a long leg of B (along B's axis and
/// the section's z), on the inner face of that leg, leaving the joint
/// towards the angles' heels — over the short leg there: the rolls (and
/// sides) for which the layout without the rule leaves `R` with the words
/// of an end running towards the angle's other leg.
fn over_the_short_leg() -> Vec<String> {
    let probe = joint([2.0, 0.0, 0.0], 0.0);
    let d = joint_details(&probe, &library(), &Default::default()).unwrap();
    let b1 = d
        .joint("N")
        .unwrap()
        .arrivals
        .iter()
        .find(|a| a.member == "B1")
        .unwrap();
    let q = b1.profile.as_ref().unwrap();
    assert!(q.angle.is_none() && q.part_angles.len() == 2, "{q:?}");
    let mut out = Vec::new();
    // Towards the heels along the section's z (the long legs' toes point
    // away from them), a little along B.
    let heel_side = -q.part_angles[0].towards[1];
    for side in [0.0] {
        let far = [0, 1, 2].map(|k| {
            let n = [2.0, 0.0, 2.0][k];
            ((n + 1.5 * heel_side * q.axes[2][k] + 0.6 * q.axes[0][k] + side * 0.05 * q.axes[1][k])
                * 1e4)
                .round()
                / 1e4
        });
        // The rolls laying R's leg bolted flat on a long leg (its normal
        // along the section's y), then those the layout without the rule
        // leaves with the words of an end over the heel.
        for roll in (0..720).map(|k| f64::from(k) * 0.5) {
            let text = joint(far, roll);
            let d = joint_details(&text, &library(), &Default::default()).unwrap();
            let r = d
                .joint("N")
                .unwrap()
                .arrivals
                .iter()
                .find(|a| a.member == "R")
                .unwrap();
            let p = r.profile.as_ref().unwrap();
            let nb = if r.leg_y { p.axes[2] } else { p.axes[1] };
            if dot(nb, q.axes[1]).abs() < 0.9999 {
                continue;
            }
            let off = run(&text, &settings(false));
            let o = off.joints.iter().find(|o| o.joint == "N").unwrap();
            if o.plan
                .left
                .iter()
                .chain(&o.hand)
                .any(|h| h.starts_with("R:") && h.contains("runs towards the angle's other leg"))
            {
                out.push(text);
            }
        }
    }
    assert!(!out.is_empty(), "no roll lays R over the short leg");
    out
}

/// Off (as before): `R` left — "turn it, or lay it out by hand". On: a
/// plate bent round the short leg of the angle `R` lies on, its flat on
/// that leg's outer face held by bolts of its own naming the angle; the
/// file written at version 36; the joint details draw those bolts through
/// that angle's short leg, and nothing runs into anything.
#[test]
fn an_end_over_a_built_up_angles_heel_goes_onto_a_plate_bent_round_that_angle() {
    let texts = over_the_short_leg();
    let mut laid = 0;
    for text in &texts {
        let r = run(text, &settings(true));
        let o = r.joints.iter().find(|o| o.joint == "N").unwrap();
        let Some(flat) = o.plan.plates.iter().find(|p| {
            p.hold
                .as_ref()
                .is_some_and(|h| h.angle.is_some() && p.members.is_empty())
        }) else {
            continue;
        };
        laid += 1;
        assert!(o.written && o.hand.is_empty(), "{:?} {:?}", o.hand, o.plan);
        let hold = flat.hold.as_ref().unwrap();
        let k = hold.angle.unwrap();
        assert!(k == 1 || k == 2, "{hold:?}");
        assert!(hold.member == "B1" || hold.member == "B2", "{hold:?}");
        assert!(
            o.plan
                .plates
                .iter()
                .any(|p| p.own.as_ref().is_some_and(|w| w.bend.is_some())),
            "{:?}",
            o.plan
        );
        assert!(
            o.plan
                .notes
                .iter()
                .any(|n| n.contains(crate::joint_layout::BENT_BUILT_UP)
                    && n.contains("NOT ON THE SAFE SIDE")),
            "{:?}",
            o.plan.notes
        );
        assert!(r.text.contains("version = 36"), "{}", &r.text[..80]);
        assert!(r.text.contains(&format!("angle = {k}")), "{}", r.text);
        // Drawn: the flat's own bolts through the short leg of angle k.
        let d = joint_details(&r.text, &library(), &Default::default()).unwrap();
        let j = d.joint("N").unwrap();
        assert!(j.clashes.is_empty(), "{:?}", j.clashes);
        let pd = j
            .plates
            .iter()
            .find(|p| p.leg_bolts.is_some())
            .expect("the flat drawn with its own bolts");
        assert!(
            pd.notes.iter().all(|n| !n.contains("its bolts onto")),
            "{:?}",
            pd.notes
        );
        let lb = pd.leg_bolts.as_ref().unwrap();
        let host = j.arrivals.iter().find(|a| a.member == hold.member).unwrap();
        let q = host.profile.as_ref().unwrap();
        let g = q.part_angles[k as usize - 1];
        let heel: [f64; 3] = std::array::from_fn(|i| {
            j.position[i] + host.offset[i] + q.axes[1][i] * g.heel[0] + q.axes[2][i] * g.heel[1]
        });
        // The short leg lies along the section's y (the long legs, along z,
        // are back to back): its bolts in the leg's middle plane, along y
        // from the heel the way that angle's leg points.
        for b in &lb.bolt_points {
            let rel = sub(*b, heel);
            let up = dot(rel, q.axes[2]) * g.towards[1];
            assert!(up.abs() < g.t, "{rel:?} {up}");
            assert!(dot(rel, q.axes[1]) * g.towards[0] > 0.0, "{rel:?}");
        }
    }
    assert!(laid > 0, "no bent plate round a built-up member's angle");
}

/// The rule is an input of the plan (the run keeps a joint's plan under its
/// inputs): with it off, every joint is as before.
#[test]
fn the_rule_off_plans_as_before() {
    let text = &over_the_short_leg()[0];
    let a = run(text, &settings(false));
    let b = run(
        text,
        &LayoutSettings {
            bent_plates: true,
            ..settings(false)
        },
    );
    assert_eq!(a.text, b.text);
    assert!(!a.text.contains("angle = "));
    assert_ne!(settings(true), settings(false));
}
