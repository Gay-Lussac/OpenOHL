// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! O44 L34 (decision 29; built, in active development, not approved yet):
//! a level end of a horizontal plan far off the leg it would bolt onto is
//! named onto a level member ending at the joint whose flange lies a few
//! degrees out of the plan's plane (the outstanding leg of a tapered
//! face's horizontal), on invented joints: the corner of L13's tests with
//! its horizontal rolled.

use std::collections::BTreeMap;

use crate::joint_layout::{BoltArea, LEVEL_NEAR_OFF, LayoutSettings, hosts_to_name_by};
use crate::joints::joint_details;
use crate::joints_tests::library;
use crate::layout_run::{RunAsk, lay_out};

/// L13's invented corner (a post V1–V2, a horizontal H ending at P along
/// x, a level plan diagonal G at 45° in plan), H rolled by `roll` degrees
/// about its own axis: its level leg then lies `asin(sin roll · sin 45°)`
/// out of G's axis.
fn corner(roll: f64) -> String {
    format!(
        r#"id = "C"
name = "c"
kind = "lattice"

[[node]]
id = "B0"
point = ["0 m", "0 m", "0 m"]
support = "fixed"

[[node]]
id = "P"
point = ["0 m", "0 m", "3 m"]

[[node]]
id = "T0"
point = ["0 m", "0 m", "6 m"]
support = "fixed"

[[node]]
id = "W"
point = ["-3 m", "0 m", "3 m"]
support = "fixed"

[[node]]
id = "G0"
point = ["-2 m", "2 m", "3 m"]
support = "fixed"

[[member]]
id = "V1"
nodes = ["B0", "P"]
section = "EA-61x7"
design = {{ class = "leg" }}

[[member]]
id = "V2"
nodes = ["P", "T0"]
section = "EA-61x7"
design = {{ class = "leg" }}

[[connection]]
member = "V1"
joint = "P"
kind = "continuous"
onto = "V2"

[[member]]
id = "H"
nodes = ["W", "P"]
section = "EA-61x7"
roll = "{roll} deg"
design = {{ class = "bracing" }}

[[member]]
id = "G"
nodes = ["P", "G0"]
section = "EA-61x7"
design = {{ class = "redundant" }}
"#
    )
}

fn settings(level_near: f64) -> LayoutSettings {
    LayoutSettings {
        bolt: Some(BoltArea::picked(None, 0.016, None)),
        level_near,
        ..Default::default()
    }
}

#[test]
fn a_plan_diagonal_is_named_onto_a_horizontal_whose_flange_lies_a_few_degrees_out() {
    // H rolled by 4°: G's axis runs asin(sin 4° · sin 45°) = 2.8° out of
    // its level leg's plane — more than L13's 2°, within the 10° the
    // option is tried with (off by default).
    let d = joint_details(&corner(4.0), &library(), &Default::default()).unwrap();
    let p = d.joint("P").unwrap();
    let g = p.arrivals.iter().find(|a| a.member == "G").unwrap();
    assert_eq!(g.onto.value.as_deref(), Some("V2"), "{g:?}");
    let on = hosts_to_name_by(p, &settings(LEVEL_NEAR_OFF));
    assert!(on.iter().any(|(m, h)| m == "G" && h == "H"), "{on:?}");
    // Off (the default, as before): the post kept, nothing named for G.
    assert_eq!(LayoutSettings::default().level_near, 0.0);
    let off = hosts_to_name_by(p, &settings(0.0));
    assert!(!off.iter().any(|(m, _)| m == "G"), "{off:?}");
    // The horizontal is never named onto the diagonal.
    assert!(!on.iter().any(|(m, h)| m == "H" && h == "G"), "{on:?}");
    // H rolled by 15°: 10.5° out, more than the 10° — not named.
    let d = joint_details(&corner(15.0), &library(), &Default::default()).unwrap();
    let on = hosts_to_name_by(d.joint("P").unwrap(), &settings(LEVEL_NEAR_OFF));
    assert!(!on.iter().any(|(m, _)| m == "G"), "{on:?}");
    // H not rolled: in the plan's plane, L13's name whatever this setting.
    let d = joint_details(&corner(0.0), &library(), &Default::default()).unwrap();
    let on = hosts_to_name_by(d.joint("P").unwrap(), &settings(0.0));
    assert!(on.iter().any(|(m, h)| m == "G" && h == "H"), "{on:?}");
}

#[test]
fn the_run_lays_the_diagonal_onto_the_tilted_horizontal_or_says_why_and_again_changes_nothing() {
    let lib = library();
    let bolts = Default::default();
    let text = corner(4.0);
    let run = |near: f64| {
        let s = settings(near);
        let ask = RunAsk {
            library: &lib,
            bolts: &bolts,
            settings: &s,
            preset_fields: BTreeMap::new(),
            joints: Some(["P".to_owned()].into_iter().collect()),
            replace_hand: false,
        };
        let r = lay_out(&text, &ask).unwrap();
        // A run again: the same file.
        let again = lay_out(&r.text, &ask).unwrap();
        assert_eq!(again.text, r.text);
        r
    };
    let with = run(LEVEL_NEAR_OFF);
    let without = run(0.0);
    let p = |r: &crate::layout_run::LayoutRun| r.joints.iter().find(|j| j.joint == "P").cloned();
    let (w, o) = (p(&with).unwrap(), p(&without).unwrap());
    // Never worse than without the name (the run's as-drawn pass weighs it).
    let ends = |x: &crate::layout_run::JointOutcome| if x.written { x.plan.ends.len() } else { 0 };
    assert!(ends(&w) >= ends(&o), "{:?} / {:?}", w.hand, o.hand);
    match w.plan.ends.iter().find(|e| e.member == "G") {
        Some(ge) => {
            // Laid out: on H's flange — bolted flat, or on a plate there.
            let on = match &ge.onto {
                crate::joint_layout::Onto::Member(h) => h.clone(),
                crate::joint_layout::Onto::Plate(k) => w.plan.plates[*k].on.clone(),
            };
            assert_eq!(on, "H", "{ge:?}");
        }
        None => {
            // Left: said.
            assert!(w.hand.iter().any(|h| h.starts_with("G:")), "{:?}", w.hand);
        }
    }
}

/// Decisions 29 and 30: the names weighed member-wide before the run
/// ([`crate::level_weighed`], on with the rule): the run says how many
/// members were weighed and kept, lays out no fewer member ends than
/// without the rule and loses no joint that was whole; a member refused
/// is never named so (`level_near_not`), and a member in that list is not
/// named by [`hosts_to_name_by`]. With the weighing off: the rule as
/// first built, no such note.
#[test]
fn the_names_are_weighed_over_every_joint_the_member_reaches_as_a_sum() {
    let lib = library();
    let bolts = Default::default();
    let text = corner(4.0);
    let run = |s: &LayoutSettings| {
        let ask = RunAsk {
            library: &lib,
            bolts: &bolts,
            settings: s,
            preset_fields: BTreeMap::new(),
            joints: None,
            replace_hand: false,
        };
        lay_out(&text, &ask).unwrap()
    };
    assert!(settings(LEVEL_NEAR_OFF).level_near_weighed, "on by default");
    let off = run(&settings(0.0));
    let on = run(&settings(LEVEL_NEAR_OFF));
    let said = |r: &crate::LayoutRun| {
        r.notes
            .iter()
            .any(|n| n.contains("weighed over every joint its member reaches as a sum"))
    };
    assert!(said(&on), "{:?}", on.notes);
    assert!(!said(&off));
    let ends = |r: &crate::LayoutRun| -> usize {
        r.joints
            .iter()
            .filter(|o| o.written)
            .map(|o| o.plan.ends.len())
            .sum()
    };
    assert!(ends(&on) >= ends(&off), "{} {}", ends(&on), ends(&off));
    for o in off.joints.iter().filter(|o| o.whole()) {
        assert!(
            on.joints.iter().any(|x| x.joint == o.joint && x.whole()),
            "{} lost",
            o.joint
        );
    }
    let unweighed = run(&LayoutSettings {
        level_near_weighed: false,
        ..settings(LEVEL_NEAR_OFF)
    });
    assert!(!said(&unweighed));
    // A member refused is not named.
    let d = joint_details(&text, &lib, &bolts).unwrap();
    let not = LayoutSettings {
        level_near_not: ["G".to_owned()].into_iter().collect(),
        ..settings(LEVEL_NEAR_OFF)
    };
    let names = hosts_to_name_by(d.joint("P").unwrap(), &not);
    assert!(
        !names.iter().any(|(m, h)| m == "G" && h == "H"),
        "{names:?}"
    );
}

/// O44 L34 (decision 29's plate, `level_side`): a level end is named by
/// its plane only onto a horizontal on its own side of the work point — a
/// plate on one running off on the far side would have to cross the work
/// point, where the post stands.
#[test]
fn a_plan_diagonal_is_named_onto_a_horizontal_on_its_side_of_the_work_point_only() {
    let side = |on: bool| LayoutSettings {
        level_side: on,
        ..settings(0.0)
    };
    // G towards −x +y, 45° from H (which runs off along −x): named onto
    // it with the rule and without.
    let d = joint_details(&corner(0.0), &library(), &Default::default()).unwrap();
    let p = d.joint("P").unwrap();
    for on in [false, true] {
        let named = hosts_to_name_by(p, &side(on));
        assert!(named.iter().any(|(m, h)| m == "G" && h == "H"), "{named:?}");
    }
    // G towards +x +y, 135° from H: named onto it without the rule (the
    // plate would cross the work point), not with it — the post kept.
    let far = corner(0.0).replace(r#"["-2 m", "2 m", "3 m"]"#, r#"["2 m", "2 m", "3 m"]"#);
    assert_ne!(far, corner(0.0));
    let d = joint_details(&far, &library(), &Default::default()).unwrap();
    let p = d.joint("P").unwrap();
    let named = hosts_to_name_by(p, &side(false));
    assert!(named.iter().any(|(m, h)| m == "G" && h == "H"), "{named:?}");
    let named = hosts_to_name_by(p, &side(true));
    assert!(!named.iter().any(|(m, _)| m == "G"), "{named:?}");
    // The limit is the program's 110°: square to the horizontal is still
    // its side.
    const { assert!(crate::joint_layout::LEVEL_SIDE_MAX > 90.0) };
}
