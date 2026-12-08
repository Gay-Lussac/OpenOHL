// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! O44 L34, question 41 (b)'s first step ([`LayoutSettings::grown_clear`]):
//! a plate grown for its holding bolts by the two rules of (b) grows each
//! way only as far as it stays clear.

use crate::joint_layout::{BoltArea, GROWN_NOT_CLEAR, LayoutSettings, clear_reach, plan_joint};
use crate::joint_layout_tests::K;
use crate::joints::joint_details;
use crate::joints_tests::library;

fn settings(rules: bool, clear: bool) -> LayoutSettings {
    LayoutSettings {
        bolt: Some(BoltArea::picked(None, 0.016, None)),
        hold_grown_wide: rules,
        short_grown: rules,
        grown_clear: clear,
        ..Default::default()
    }
}

/// The search of how far one way stays clear: all of the reach where it is
/// clear; none where even the plate ungrown is not; else the longest growth
/// found clear, within the search step (2 mm) short of what stands there.
#[test]
fn a_way_grows_as_far_as_it_stays_clear() {
    assert_eq!(clear_reach(0.25, |_| true), Some(0.25));
    assert_eq!(clear_reach(0.25, |_| false), None);
    let mut asked = 0;
    let e = clear_reach(0.25, |e| {
        asked += 1;
        e <= 0.123
    })
    .expect("clear ungrown");
    assert!(e <= 0.123 && e > 0.123 - 0.002, "{e}");
    // (Halving: a handful of looks, not one per step.)
    assert!(asked <= 10, "{asked}");
}

/// The invented K brace with six-bolt diagonals and the leg running on
/// through the joint, a member of two angles arriving from below (no
/// single angle: left as it is, its steel cut back 200 mm, in the way of
/// the leg's face below the joint): the plate on the leg asks eight holding
/// bolts and is grown along the leg for them, upwards. Grown by the two
/// rules of question 41 (b) only as far as it stays clear, the plan is the
/// same as without: nothing stands in its way where the bolts go. And no
/// joint planned without the two rules changes with the setting alone.
#[test]
fn a_plate_grown_where_it_is_clear_is_planned_as_before() {
    let text = grown_joint();
    let d = joint_details(&text, &library(), &Default::default()).unwrap();
    let j = d.joint("N2").unwrap().clone();
    let rules = plan_joint(&j, &settings(true, false), &|_, _| None);
    let clear = plan_joint(&j, &settings(true, true), &|_, _| None);
    assert_eq!(rules.plates.len(), 1, "{:?}", rules.hand);
    let hold = clear.plates[0].hold.as_ref().expect("held");
    assert_eq!(hold.points.len(), 8, "{hold:?}");
    assert!(
        clear.notes.iter().any(|n| n.contains("grown along it")),
        "{:?}",
        clear.notes
    );
    assert!(!clear.notes.iter().any(|n| n.contains(GROWN_NOT_CLEAR)));
    assert_eq!(format!("{rules:?}"), format!("{clear:?}"));
    // Without the two rules the setting changes nothing.
    let plain = plan_joint(&j, &settings(false, false), &|_, _| None);
    let alone = plan_joint(&j, &settings(false, true), &|_, _| None);
    assert_eq!(format!("{plain:?}"), format!("{alone:?}"));
}

/// The joint of [`a_plate_grown_where_it_is_clear_is_planned_as_before`]:
/// the invented K brace with six-bolt diagonals, the leg running on through
/// the joint and a member of two angles arriving from below.
fn grown_joint() -> String {
    K.replacen(
        "design = { class = \"bracing\" }",
        "design = { class = \"bracing\", bolts = { diameter = \"16 mm\", count = 6 } }",
        1,
    ) + r#"
[[connection]]
member = "L1"
joint = "N2"
kind = "continuous"
onto = "L2"

[[node]]
id = "N6"
point = ["0.25 m", "-0.03 m", "0 m"]
support = "fixed"

[[member]]
id = "B1"
nodes = ["N6", "N2"]
section = "2L-83x52x6"
orientation = "z-y-"
design = { class = "redundant" }

[[connection]]
member = "B1"
joint = "N2"
cut = "200 mm"
"#
}

/// (O44 L34, question 64, [`LayoutSettings::grown_weighed`]) The plan the
/// run's guard on the growth falls back to at a joint with a plate grown
/// along its member (`PlanCtx::no_grown`) is the plan without the two rules
/// of question 41 (b); the plan with them says the growth
/// ([`crate::joint_layout::GROWN_NOTE`]), the word the guard asks by.
#[test]
fn the_guards_plan_without_the_growth_is_the_plan_without_the_two_rules() {
    let text = grown_joint();
    let d = joint_details(&text, &library(), &Default::default()).unwrap();
    let j = d.joint("N2").unwrap();
    let plan = |no_grown: bool, s: &LayoutSettings| {
        crate::joint_layout::plan_joint_ctx(
            j,
            s,
            &|_, _| None,
            &std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            crate::joint_layout::NODE_LIMIT,
            &crate::joint_layout::PlanCtx {
                no_grown,
                ..Default::default()
            },
        )
    };
    let with = plan(false, &settings(true, false));
    assert!(
        with.notes
            .iter()
            .any(|n| n.contains(crate::joint_layout::GROWN_NOTE)),
        "{:?}",
        with.notes
    );
    let without = plan(true, &settings(true, false));
    assert_eq!(without, plan(false, &settings(false, false)));
    assert_eq!(without, plan(true, &settings(false, false)));
}
