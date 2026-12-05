// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! O44 L34, question 44: the gusset between a built-up member's angles at
//! the practice's thickness, and a built-up member's end astride a gusset,
//! on invented joints.

use std::collections::BTreeMap;

use crate::joint_layout::{BoltArea, LayoutSettings};
use crate::joints::joint_details;
use crate::layout_run::{RunAsk, lay_out};
use ohl_core::geometry::vec3::dot;
use ohl_sections::SectionLibrary;

/// The example sections and one more: two angles back to back whose gap
/// (4 mm) is thinner than the default practice's least plate (6 mm).
pub(crate) fn library() -> SectionLibrary {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/sections/example-sections.ohlsec");
    let text = std::fs::read_to_string(path).unwrap();
    SectionLibrary::parse(&format!(
        r#"{text}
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
"#
    ))
    .unwrap()
}

/// An invented built-up diagonal (two angles back to back, section
/// `host`) in two pieces B1, B2 through joint N, one part there, and a
/// built-up bracing `R` (section `end`) ending at N from `far`, rolled
/// `roll`°.
pub(crate) fn joint(host: &str, end: &str, far: [f64; 3], roll: f64) -> String {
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
section = "{host}"
design = {{ class = "bracing" }}

[[member]]
id = "B2"
nodes = ["N", "N1"]
section = "{host}"
design = {{ class = "bracing" }}

[[member]]
id = "R"
nodes = ["N", "F"]
section = "{end}"
roll = "{roll} deg"
design = {{ class = "bracing" }}

[[connection]]
member = "B1"
joint = "N"
kind = "continuous"
onto = "B2"
"#,
        far[0], far[1], far[2]
    )
}

fn settings() -> LayoutSettings {
    LayoutSettings {
        bolt: Some(BoltArea::picked(None, 0.016, None)),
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

/// The joints with `R` running in the plane square to B's section axis
/// `square` (1: the plane of the gap between B's angles; 2: the plane of
/// its outstanding legs), its own backs parallel to that plane.
pub(crate) fn joints(host: &str, end: &str, square: usize) -> Vec<String> {
    let probe = joint(host, end, [2.0, 0.0, 0.0], 0.0);
    let d = joint_details(&probe, &library(), &Default::default()).unwrap();
    let b1 = d
        .joint("N")
        .unwrap()
        .arrivals
        .iter()
        .find(|a| a.member == "B1")
        .unwrap();
    let q = b1.profile.as_ref().unwrap();
    let far = [0, 1, 2].map(|k| {
        let n = [2.0, 0.0, 2.0][k];
        ((n + 1.5 * q.axes[3 - square][k] + 0.6 * q.axes[0][k]) * 1e4).round() / 1e4
    });
    let mut out = Vec::new();
    for roll in (0..720).map(|k| f64::from(k) * 0.5) {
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
        if dot(p.axes[1], q.axes[square]).abs() > 0.9999 {
            out.push(text);
        }
    }
    assert!(!out.is_empty());
    out
}

fn off() -> LayoutSettings {
    LayoutSettings {
        gusset_practice: false,
        ..settings()
    }
}

#[test]
fn two_angles_are_moved_apart_about_the_middle_of_their_gap() {
    let text = joint("2L-thin", "2L-thin", [2.0, 0.0, 0.0], 0.0);
    let d = joint_details(&text, &library(), &Default::default()).unwrap();
    let a = &d.joint("N").unwrap().arrivals[0];
    let q = a.profile.as_ref().unwrap();
    assert_eq!(crate::astride::backs(q).map(|b| b.0), Some(0));
    assert!((crate::astride::backs(q).unwrap().1 - 0.004).abs() < 1e-9);
    let p = crate::astride::spread(q, 0.006);
    assert!((crate::astride::backs(&p).unwrap().1 - 0.006).abs() < 1e-9);
    for k in 0..2 {
        // Each angle 1 mm away from the gap's middle, nothing else moved.
        let by = p.part_angles[k].heel[0] - q.part_angles[k].heel[0];
        assert!((by - 0.001 * q.part_angles[k].towards[0]).abs() < 1e-9);
        assert_eq!(p.part_angles[k].heel[1], q.part_angles[k].heel[1]);
        for (x, y) in p.parts[k].iter().zip(&q.parts[k]) {
            assert!((x[0] - y[0] - by).abs() < 1e-9 && x[1] == y[1]);
        }
    }
    let width = |o: &[[f64; 2]]| {
        o.iter().map(|c| c[0]).fold(f64::NEG_INFINITY, f64::max)
            - o.iter().map(|c| c[0]).fold(f64::INFINITY, f64::min)
    };
    assert!((width(&p.outline) - width(&q.outline) - 0.002).abs() < 1e-9);
    // The same gap asked: the section as it is.
    assert_eq!(crate::astride::spread(q, 0.004), *q);
    // Read as one angle: the one whose legs run along the section's axes,
    // its leg at the gap along z.
    let (v, leg_y) = crate::astride::single_view(q).unwrap();
    let g = v.angle.unwrap();
    assert!(!leg_y && crate::astride::is_astride(&v) && !crate::astride::is_astride(q));
    assert_eq!(g.heel, q.part_angles[1].heel);
    assert!((g.b - 0.052).abs() < 1e-9 && (g.h - 0.083).abs() < 1e-9 && g.t == 0.006);
}

#[test]
fn a_built_up_end_goes_astride_the_plate_between_a_built_up_members_angles() {
    for text in joints("2L-83x52x6", "2L-83x52x6", 1) {
        // Off: left, as every built-up end was.
        let r = run(&text, &off());
        let o = r.joints.iter().find(|o| o.joint == "N").unwrap();
        assert!(o.plan.plates.is_empty() && !o.written, "{:?}", o.plan);
        assert!(
            o.plan
                .left
                .iter()
                .any(|l| l.starts_with("R: ") && l.contains(crate::joint_layout::NO_SINGLE_ANGLE)),
            "{:?}",
            o.plan.left
        );
        // On: astride the plate between B's angles (the section's gap is
        // the practice's gusset already: nothing moved apart).
        let r = run(&text, &settings());
        let o = r.joints.iter().find(|o| o.joint == "N").unwrap();
        assert!(o.written && o.hand.is_empty(), "{:?} {:?}", o.hand, o.plan);
        let [pl] = o.plan.plates.as_slice() else {
            panic!("{:?}", o.plan.plates)
        };
        assert!(pl.between && pl.members == ["R"] && pl.hold.is_some());
        assert!((pl.thickness - 0.009).abs() < 1e-9, "{}", pl.thickness);
        let d = joint_details(&r.text, &library(), &Default::default()).unwrap();
        let j = d.joint("N").unwrap();
        assert!(j.clashes.is_empty(), "{:?}", j.clashes);
        let a = j.arrivals.iter().find(|a| a.member == "R").unwrap();
        assert!(crate::astride::astride_end(a));
        // Its bolts through its angle, the gusset and its other angle:
        // two shear planes, worked out; nothing said of a gap.
        assert_eq!(a.bolt_points.len(), 2);
        assert_eq!(a.planes.0.value, Some(2));
        assert!(a.planes.1.as_deref().unwrap().contains("astride"));
        assert!((a.grip[0] - 0.006).abs() < 1e-9 && (a.grip[1] - 0.015).abs() < 1e-9);
        assert!(
            j.arrivals
                .iter()
                .all(|a| a.notes.iter().all(|n| !n.contains("apart at this joint")))
        );
        // A run again: the same file.
        assert_eq!(run(&r.text, &settings()).text, r.text);
    }
}

/// (2026-12-04, the first form traced) The member running on may be two
/// angles in a star: the gusset lies in the star's gap, as thick as that
/// gap (11 mm here), and the end's two angles — 4 mm apart by their
/// section — are taken that far apart at the joint, said. Off: left, as
/// every built-up end was.
#[test]
fn a_built_up_end_goes_astride_the_gusset_in_a_stars_gap() {
    for text in joints("2S-61x7", "2L-thin", 1) {
        let r = run(&text, &off());
        let o = r.joints.iter().find(|o| o.joint == "N").unwrap();
        assert!(o.plan.plates.is_empty() && !o.written, "{:?}", o.plan);
        let r = run(&text, &settings());
        let o = r.joints.iter().find(|o| o.joint == "N").unwrap();
        assert!(o.written && o.hand.is_empty(), "{:?} {:?}", o.hand, o.plan);
        let [pl] = o.plan.plates.as_slice() else {
            panic!("{:?}", o.plan.plates)
        };
        assert!(pl.between && pl.members == ["R"] && pl.hold.is_some());
        assert!((pl.thickness - 0.011).abs() < 1e-9, "{}", pl.thickness);
        let d = joint_details(&r.text, &library(), &Default::default()).unwrap();
        let j = d.joint("N").unwrap();
        assert!(j.clashes.is_empty(), "{:?}", j.clashes);
        let a = j.arrivals.iter().find(|a| a.member == "R").unwrap();
        assert!(crate::astride::astride_end(a));
        assert_eq!(a.planes.0.value, Some(2));
        // The grip: its leg, the gusset, its other leg.
        assert!((a.grip[0] - 0.006).abs() < 1e-9 && (a.grip[1] - 0.017).abs() < 1e-9);
        assert!(
            a.notes
                .iter()
                .any(|n| n.contains("11 mm apart at this joint") && n.contains("a gap of 4 mm")),
            "{:?}",
            a.notes
        );
        assert_eq!(run(&r.text, &settings()).text, r.text);
    }
}

#[test]
fn a_gap_thinner_than_the_practices_plate_takes_the_practices_gusset() {
    for text in joints("2L-thin", "2L-thin", 1) {
        let r = run(&text, &settings());
        let o = r.joints.iter().find(|o| o.joint == "N").unwrap();
        assert!(o.written && o.hand.is_empty(), "{:?} {:?}", o.hand, o.plan);
        let [pl] = o.plan.plates.as_slice() else {
            panic!("{:?}", o.plan.plates)
        };
        assert!(pl.between && (pl.thickness - 0.006).abs() < 1e-9, "{pl:?}");
        let d = joint_details(&r.text, &library(), &Default::default()).unwrap();
        let j = d.joint("N").unwrap();
        assert!(j.clashes.is_empty(), "{:?}", j.clashes);
        // Every piece holding the gusset is drawn with its angles as far
        // apart as it is thick, and says so with the proposal.
        for m in ["B1", "B2", "R"] {
            let a = j.arrivals.iter().find(|a| a.member == m).unwrap();
            let q = a.profile.as_ref().unwrap();
            assert!((crate::astride::backs(q).unwrap().1 - 0.006).abs() < 1e-9);
            assert!(
                a.notes
                    .iter()
                    .any(|n| n.contains("taken 6 mm apart at this joint")
                        && n.contains("gap of 4 mm")
                        && n.contains("give the section its real gap")),
                "{:?}",
                a.notes
            );
        }
        // The gusset lies between the backs as drawn: one face on each.
        let pd = &j.plates[0];
        let n = pd.through.unwrap();
        let host = j.arrivals.iter().find(|a| a.member == "B2").unwrap();
        let q = host.profile.as_ref().unwrap();
        let backs: Vec<f64> = q
            .part_angles
            .iter()
            .map(|g| {
                let h: [f64; 3] = std::array::from_fn(|k| {
                    j.position[k]
                        + host.offset[k]
                        + q.axes[1][k] * g.heel[0]
                        + q.axes[2][k] * g.heel[1]
                });
                dot(h, n)
            })
            .collect();
        let face = pd.outline.iter().map(|c| dot(*c, n)).sum::<f64>() / pd.outline.len() as f64;
        let at = |v: f64| backs.iter().any(|b| (b - v).abs() < 2e-4);
        assert!(
            at(face) && (at(face + 0.006) || at(face - 0.006)),
            "{face} {backs:?}"
        );
        // Its own bolts through both of B's angles.
        let l = pd.leg_bolts.as_ref().unwrap();
        assert_eq!(l.planes.0.value, Some(2));
        assert!((l.grip[1] - 0.012).abs() < 1e-9, "{:?}", l.grip);
        assert_eq!(run(&r.text, &settings()).text, r.text);
        // Off: the end left, the words naming the section's gap.
        let r = run(&text, &off());
        let o = r.joints.iter().find(|o| o.joint == "N").unwrap();
        assert!(o.plan.plates.is_empty(), "{:?}", o.plan);
        assert!(
            o.plan.left.iter().any(|l| l.contains("4 mm apart")),
            "{:?}",
            o.plan.left
        );
    }
}

#[test]
fn an_end_whose_gap_lies_in_no_gap_is_left_as_before() {
    // R runs in the plane of B's outstanding legs: no gusset of the
    // first form; with the rule and without it the same plan (the second
    // form, astride a plate on a flange's face, off here: its own tests
    // in `astride_face_tests`).
    for text in joints("2L-thin", "2L-thin", 2).into_iter().take(3) {
        let first = LayoutSettings {
            astride_face: false,
            ..settings()
        };
        let (a, b) = (run(&text, &first), run(&text, &off()));
        let plan = |r: &crate::LayoutRun| {
            r.joints
                .iter()
                .find(|o| o.joint == "N")
                .unwrap()
                .plan
                .clone()
        };
        assert_eq!(plan(&a), plan(&b));
        assert_eq!(a.text, b.text);
        assert!(
            plan(&a)
                .left
                .iter()
                .any(|l| l.starts_with("R: ") && l.contains(crate::joint_layout::NO_SINGLE_ANGLE)),
            "{:?}",
            plan(&a).left
        );
    }
}

#[test]
fn a_single_angle_across_a_thin_gap_gets_the_practices_gusset_too() {
    let mut seen = 0;
    // The end in the plane of the gap, as the plate between asks.
    let probe = joint("2L-thin", "EA-61x7", [2.0, 0.0, 0.0], 0.0);
    let d = joint_details(&probe, &library(), &Default::default()).unwrap();
    let q = d.joint("N").unwrap().arrivals[0].profile.clone().unwrap();
    let far = [0, 1, 2].map(|k| {
        let n = [2.0, 0.0, 2.0][k];
        ((n + 1.5 * q.axes[2][k] + 0.6 * q.axes[0][k]) * 1e4).round() / 1e4
    });
    for roll in (0..720).map(|k| f64::from(k) * 0.5) {
        let text = joint("2L-thin", "EA-61x7", far, roll);
        let d = joint_details(&text, &library(), &Default::default()).unwrap();
        let j = d.joint("N").unwrap();
        let r = j.arrivals.iter().find(|a| a.member == "R").unwrap();
        let p = r.profile.as_ref().unwrap();
        let nb = if r.leg_y { p.axes[2] } else { p.axes[1] };
        if dot(nb, q.axes[1]).abs() <= 0.9999 {
            continue;
        }
        // Off: no plate between (the gap is thinner than the practice's
        // least plate).
        let r = run(&text, &off());
        let o = r.joints.iter().find(|o| o.joint == "N").unwrap();
        assert!(o.plan.plates.iter().all(|p| !p.between), "{:?}", o.plan);
        let r = run(&text, &settings());
        let o = r.joints.iter().find(|o| o.joint == "N").unwrap();
        let Some(pl) = o.plan.plates.iter().find(|p| p.between) else {
            continue;
        };
        seen += 1;
        assert!(o.written && o.hand.is_empty(), "{:?} {:?}", o.hand, o.plan);
        assert!((pl.thickness - 0.006).abs() < 1e-9, "{}", pl.thickness);
        let d = joint_details(&r.text, &library(), &Default::default()).unwrap();
        let j = d.joint("N").unwrap();
        assert!(j.clashes.is_empty(), "{:?}", j.clashes);
        assert!(
            j.arrivals
                .iter()
                .filter(|a| a.member != "R")
                .all(|a| a.notes.iter().any(|n| n.contains("taken 6 mm apart"))),
        );
    }
    assert!(seen > 0);
}
