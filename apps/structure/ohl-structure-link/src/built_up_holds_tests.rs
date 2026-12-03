// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A plate on a built-up member's angle held by its own bolts through that
//! angle's flange (O44 L34, decision 31; J6's rest): tests on an invented
//! joint.

use std::collections::BTreeMap;

use ohl_core::geometry::vec3::{dot, sub};

use crate::joint_layout::{BoltArea, LayoutSettings};
use crate::joints::joint_details;
use crate::joints_tests::library;
use crate::layout_run::{RunAsk, lay_out};

fn settings(holds: bool) -> LayoutSettings {
    LayoutSettings {
        bolt: Some(BoltArea::picked(None, 0.016, None)),
        exact_plan: true,
        clash_tries: true,
        built_up_holds: holds,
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
        joints: Some(["N2".to_owned()].into()),
        replace_hand: false,
    };
    lay_out(text, &ask).unwrap()
}

/// The invented K-brace on a leg of two angles back to back (its angles
/// known), each diagonal with three M12 bolts: too many for the flange of
/// the angle facing them, so the face goes onto a plate on that angle's
/// outer face (J6).
fn built_up_leg() -> String {
    crate::joint_layout_tests::K
        .replace(
            "section = \"EA-61x7\"\norientation = \"x+y+\"",
            "section = \"2L-83x52x6\"",
        )
        .replace(
            "design = { class = \"bracing\" }",
            "design = { class = \"bracing\", bolts = { diameter = \"12 mm\", count = 3 } }",
        )
}

/// Decision 31 (2026-11-29), its first part: with the plates' rules of L34
/// on (a plate that cannot get its holding bolts is not planned), the plate
/// on the angle of the built-up leg facing the diagonals gets bolts of its own
/// through that angle's flange — as many as the diagonals' bolts on the
/// larger side —, written as the plate's bolts onto the member it lies on;
/// the joint details read them on that angle (each within its flange,
/// clear of the fillet and of the toe's edge distance, through the flange
/// and the plate only), nothing clashes, the joint is counted whole, and a
/// run again writes the same file. Off: no such bolts, the plate is not
/// planned and both diagonals are left for a hand detail, said — as
/// before.
#[test]
fn a_plate_on_a_built_up_members_angle_is_held_by_bolts_through_that_angle() {
    let text = built_up_leg();
    let off = run(&text, &settings(false));
    let o = off.joints.iter().find(|j| j.joint == "N2").unwrap();
    assert!(
        o.hand
            .iter()
            .any(|h| h.contains("held by nothing") || h.contains("is built up")),
        "{:?}",
        o.hand
    );
    assert!(!o.whole(), "{:?} {:?}", o.plan.plates, o.plan.notes);

    let r = run(&text, &settings(true));
    let n2 = r.joints.iter().find(|j| j.joint == "N2").unwrap();
    assert!(n2.written && n2.hand.is_empty(), "{:?}", n2.hand);
    assert!(n2.whole(), "{:?}", r.notes);
    let plate = n2
        .plan
        .plates
        .iter()
        .find(|q| q.hold.is_some())
        .expect("a plate held by its own bolts");
    let hold = plate.hold.as_ref().unwrap();
    assert!(hold.member == plate.on && (plate.on == "L1" || plate.on == "L2"));
    // As many as the diagonals' bolts on the larger side (three each, one
    // on either side of the work point along the leg: three; two together
    // on one side: six).
    assert!(hold.points.len() >= 3, "{:?}", hold.points);
    assert!(
        n2.plan
            .notes
            .iter()
            .any(|n| n.contains("provisional bolt(s) holding a plate on it")),
        "{:?}",
        n2.plan.notes
    );
    // Said: the force enters the one angle, the path on to the member's
    // other angles is not checked (NOT ON THE SAFE SIDE, its three parts).
    assert!(
        n2.plan.notes.iter().any(|n| {
            n.contains(crate::joint_layout::BUILT_UP_HOLD)
                && n.contains("NOT ON THE SAFE SIDE")
                && n.contains("left out")
                && n.contains("it can be unsafe")
                && n.contains("safe where")
        }),
        "{:?}",
        n2.plan.notes
    );

    // As the joint details read the written file.
    let d = joint_details(&r.text, &library(), &Default::default()).unwrap();
    let j = d.joint("N2").unwrap();
    assert!(j.clashes.is_empty(), "{:?}", j.clashes);
    let pd = j
        .plates
        .iter()
        .find(|q| q.leg_bolts.is_some())
        .expect("the plate's own bolts read");
    assert!(
        !pd.notes.iter().any(|n| n.contains("not an angle")),
        "{:?}",
        pd.notes
    );
    let lb = pd.leg_bolts.as_ref().unwrap();
    assert_eq!(lb.bolt_points.len(), hold.points.len());
    let host = j.arrivals.iter().find(|a| a.member == plate.on).unwrap();
    let q = host.profile.as_ref().unwrap();
    assert!(q.angle.is_none() && q.part_angles.len() == 2, "{q:?}");
    let on_plate = j
        .arrivals
        .iter()
        .find(|a| a.onto.value.as_deref() == Some(pd.id.as_str()))
        .unwrap();
    let f = crate::joints::host_flange(on_plate, host).unwrap();
    let t = q.part_angles[0].t;
    for p in &lb.bolt_points {
        let v = sub(sub(*p, j.position), f.heel);
        // On the flange: between the fillet and the toe, in its face.
        let across = dot(v, f.across);
        assert!(
            across > f.t + f.r && across < f.width - 0.012,
            "across {across} of {}",
            f.width
        );
        assert!(dot(v, f.out).abs() < 1e-6, "{v:?}");
    }
    // Through that one angle's flange and the plate.
    assert!((lb.grip[0] - t).abs() < 1e-9, "{:?}", lb.grip);
    assert!((dot(lb.bolt_axis, f.out).abs() - 1.0).abs() < 1e-9);
    assert_eq!(lb.planes.0.value, Some(1));

    // A run again: the same file.
    let again = run(&r.text, &settings(true));
    assert_eq!(again.text, r.text);
}

/// The setting is one of the planner's inputs: its two values plan the
/// joint differently, and each plan is the same when made twice.
#[test]
fn the_setting_is_an_input_of_the_plan() {
    let text = built_up_leg();
    let d = joint_details(&text, &library(), &Default::default()).unwrap();
    let j = d.joint("N2").unwrap();
    let plan = |s: &LayoutSettings| crate::joint_layout::plan_joint(j, s, &|_, _| None);
    let on = plan(&settings(true));
    let off = plan(&settings(false));
    assert_eq!(on, plan(&settings(true)));
    assert_ne!(on.plates, off.plates, "{:?}", on.notes);
    assert!(on.ends.len() > off.ends.len(), "{on:?} {off:?}");
}

/// The run's guard on the rule (O44 L34, decision 31,
/// [`LayoutSettings::built_up_weighed`]): the plan it falls back to —
/// `PlanCtx::no_built` — is the plan with the rule off, and a joint the
/// rule writes clear is kept: the run with the guard is the run without
/// it (the joint with its plate held by its own bolts lays out more ends
/// than its plan without them, so it is not planned again).
#[test]
fn a_plate_so_held_written_clear_is_kept_by_the_runs_guard() {
    let text = built_up_leg();
    assert!(settings(true).built_up_weighed, "on by default");
    let on = run(&text, &settings(true));
    let off = run(
        &text,
        &LayoutSettings {
            built_up_weighed: false,
            ..settings(true)
        },
    );
    assert_eq!(on.text, off.text);
    assert!(on.joints.iter().find(|o| o.joint == "N2").unwrap().whole());
    // What the guard weighs it against.
    let d = joint_details(&text, &library(), &Default::default()).unwrap();
    let j = d.joint("N2").unwrap();
    let plan = |no_built: bool, s: &LayoutSettings| {
        crate::joint_layout::plan_joint_ctx(
            j,
            s,
            &|_, _| None,
            &BTreeMap::new(),
            &BTreeMap::new(),
            crate::joint_layout::NODE_LIMIT,
            &crate::joint_layout::PlanCtx {
                no_built,
                ..Default::default()
            },
        )
    };
    let (with, without) = (plan(false, &settings(true)), plan(true, &settings(true)));
    assert!(with.ends.len() > without.ends.len(), "{:?}", without.hand);
    assert!(
        with.notes
            .iter()
            .any(|n| n.contains(crate::joint_layout::BUILT_UP_HOLD))
    );
    assert_eq!(without, plan(false, &settings(false)));
    assert_eq!(without, plan(true, &settings(false)));
}

/// The K-brace of [`built_up_leg`] as a joint **none of the tower's legs
/// reaches**: its chord (the two pieces through the joint) of class
/// `bracing`, and the lower diagonal steep — 22° off the vertical.
fn steep_diagonal() -> String {
    let text = built_up_leg()
        .replace(
            "design = { class = \"leg\" }",
            "design = { class = \"bracing\" }",
        )
        .replace(
            "point = [\"2.5 m\", \"0 m\", \"0 m\"]",
            "point = [\"1.2 m\", \"0 m\", \"0 m\"]",
        );
    assert!(!text.contains("class = \"leg\"") && text.contains("\"1.2 m\""));
    text
}

/// O44 L34 (open question 43's second half): a bracing member within 30°
/// of vertical at a joint without a member of class `leg` is **not** the
/// joint's leg for the plates' hold rule
/// ([`LayoutSettings::hold_class_legs`], on by default): the plate it
/// lies on gets its holding bolts like any other, and the joint is whole.
/// Before (off): that plate was planned without bolts of its own — "a leg
/// of the joint is on it" —, found held by nothing as written, and its
/// ends taken back.
#[test]
fn a_steep_bracing_is_no_leg_of_the_joint_for_the_hold_rule() {
    let text = steep_diagonal();
    assert!(settings(true).hold_class_legs, "on by default");
    let before = run(
        &text,
        &LayoutSettings {
            hold_class_legs: false,
            ..settings(true)
        },
    );
    let o = before.joints.iter().find(|j| j.joint == "N2").unwrap();
    assert!(!o.whole(), "{:?} {:?}", o.plan.plates, o.plan.notes);
    assert!(
        o.hand
            .iter()
            .any(|h| h.contains("held by nothing as written")),
        "{:?}",
        o.hand
    );

    let r = run(&text, &settings(true));
    let n2 = r.joints.iter().find(|j| j.joint == "N2").unwrap();
    assert!(n2.written && n2.hand.is_empty(), "{:?}", n2.hand);
    assert!(n2.whole(), "{:?}", r.notes);
    let plate = n2
        .plan
        .plates
        .iter()
        .find(|q| q.members.iter().any(|m| m == "D1"))
        .expect("the steep diagonal on a plate");
    assert!(plate.hold.is_some(), "{plate:?}");
    // As written: no plate that nothing holds, and the same file again.
    let d = joint_details(&r.text, &library(), &Default::default()).unwrap();
    assert!(crate::not_whole::unheld(d.joint("N2").unwrap()).is_empty());
    let again = run(&r.text, &settings(true));
    assert_eq!(again.text, r.text);

    // A member of class `leg` stays the joint's leg: the K-brace on its
    // leg is planned the same with the rule and without.
    let leg = built_up_leg();
    let dl = joint_details(&leg, &library(), &Default::default()).unwrap();
    let j = dl.joint("N2").unwrap();
    let plan = |s: &LayoutSettings| crate::joint_layout::plan_joint(j, s, &|_, _| None);
    assert_eq!(
        plan(&settings(true)),
        plan(&LayoutSettings {
            hold_class_legs: false,
            ..settings(true)
        })
    );
}
