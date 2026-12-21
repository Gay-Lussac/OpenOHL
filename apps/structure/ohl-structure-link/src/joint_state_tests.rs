// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Where a joint stands, one rule (2026-12-21): whole only with every end
//! detailed and no hand detail asked for; a foot apart, never whole; the
//! same counts in the review list, the kinds and a run's result.

use std::collections::BTreeMap;

use crate::joint_state::{ENDS_BARE_WORDS, JointState, RunJoints, joint_states};
use crate::joints_tests::library;
use crate::layout_run::{RunAsk, lay_out};
use crate::layout_run_tests::parse;

/// A small invented foot: leg A1 and bracing B1 meet at the support J1,
/// bracing B2 at J2 (no support) with A1's upper end.
fn foot(connections: &str, record: &str) -> String {
    format!(
        r#"format = "ohl-structure"
version = 28
id = "F"
name = "foot"
kind = "lattice"

[[node]]
id = "J1"
point = ["0 m", "0 m", "0 m"]
support = "fixed"

[[node]]
id = "J2"
point = ["0 m", "0 m", "3 m"]

[[node]]
id = "J3"
point = ["2 m", "0 m", "0 m"]

[[member]]
id = "A1"
nodes = ["J1", "J2"]
section = "EA-61x7"
design = {{ class = "leg" }}

[[member]]
id = "B1"
nodes = ["J1", "J3"]
section = "EA-61x7"
design = {{ class = "bracing" }}

[[member]]
id = "B2"
nodes = ["J2", "J3"]
section = "EA-61x7"
design = {{ class = "bracing" }}
{connections}{record}"#
    )
}

fn conn(member: &str, joint: &str, onto: Option<&str>) -> String {
    let onto = onto.map_or(String::new(), |o| format!("onto = \"{o}\"\n"));
    format!("\n[[connection]]\nmember = \"{member}\"\njoint = \"{joint}\"\n{onto}cut = \"40 mm\"\n")
}

fn record(joints: &[&str], hand: &[(&str, &str)]) -> String {
    let j: Vec<String> = joints.iter().map(|j| format!("\"{j}\"")).collect();
    let h: Vec<String> = hand
        .iter()
        .map(|(j, w)| format!("[\"{j}\", \"{w}\"]"))
        .collect();
    format!(
        "\n[[generator]]\nid = \"joint-layout\"\nkind = \"joint_layout\"\njoints = [{}]\nhand = \
         [{}]\n",
        j.join(", "),
        h.join(", ")
    )
}

fn state(text: &str, j: &str) -> JointState {
    joint_states(&parse(text))
        .into_iter()
        .find(|s| s.0 == j)
        .unwrap()
        .1
}

#[test]
fn a_joint_is_whole_only_with_every_end_detailed_and_a_foot_never_is() {
    // No run, nothing given: not yet.
    assert_eq!(state(&foot("", ""), "J1"), JointState::NotYet);
    // Laid out: the bracing bolted onto the leg, the leg's end on the
    // foundation without a detail: a foot, not whole.
    let laid = foot(&conn("B1", "J1", Some("A1")), &record(&["J1"], &[]));
    assert_eq!(state(&laid, "J1"), JointState::Foot);
    // Its base given (a connection for the leg's end): whole.
    let based = foot(
        &(conn("B1", "J1", Some("A1")) + &conn("A1", "J1", None)),
        &record(&["J1"], &[]),
    );
    assert_eq!(state(&based, "J1"), JointState::Whole);
    // The same ends bare away from a support: left, said why.
    let up = foot(
        &(conn("B1", "J1", Some("A1")) + &conn("A1", "J1", None)),
        &record(&["J1", "J2"], &[]),
    );
    assert_eq!(
        state(&up, "J2"),
        JointState::Left(format!("{ENDS_BARE_WORDS}: A1, B2"))
    );
    // A bracing end at the foot without a detail too: not a foot (the
    // layout's to do, not the base's).
    let both = foot("", &record(&["J1"], &[]));
    assert!(
        matches!(state(&both, "J1"), JointState::Left(_)),
        "{:?}",
        state(&both, "J1")
    );
    // The record's reason comes first, whatever is given.
    let hand = foot(
        &(conn("B1", "J1", Some("A1")) + &conn("A1", "J1", None)),
        &record(&["J1"], &[("J1", "B1: too short for its bolts")]),
    );
    assert_eq!(
        state(&hand, "J1"),
        JointState::Left("B1: too short for its bolts".into())
    );
    // A run recorded that wrote nothing at J2 and said nothing: nothing to
    // lay out.
    assert_eq!(state(&laid, "J2"), JointState::Nothing);
    // Every end given by hand, no run: whole (whoever detailed it).
    let given = foot(
        &(conn("B1", "J1", Some("A1"))
            + &conn("A1", "J1", None)
            + &conn("A1", "J2", None)
            + &conn("B2", "J2", Some("A1"))),
        "",
    );
    assert_eq!(state(&given, "J1"), JointState::Whole);
    assert_eq!(state(&given, "J2"), JointState::Whole);
}

/// The four places say the same: the review list, the kinds and a run's
/// result count the same joints whole and the same feet.
#[test]
fn the_review_list_the_kinds_and_a_run_count_alike() {
    let text = crate::orient_tests::body(&[(0.0, 2.0, 2.0), (3.0, 1.8, 1.8), (6.0, 1.6, 1.6)], &[]);
    let lib = library();
    let oriented = crate::orient_angles(
        &text,
        &lib,
        &crate::OrientAsk {
            members: None,
            replace_hand: true,
            ..Default::default()
        },
    )
    .unwrap()
    .text;
    let bolts = Default::default();
    let s = crate::layout_run_tests::settings();
    let run = lay_out(
        &oriented,
        &RunAsk {
            library: &lib,
            bolts: &bolts,
            settings: &s,
            preset_fields: BTreeMap::new(),
            joints: None,
            replace_hand: false,
        },
    )
    .unwrap();
    let t = parse(&run.text);
    let states = joint_states(&t);

    let count = |s: &JointState| states.iter().filter(|x| &x.1 == s).count();
    let (whole, feet) = (count(&JointState::Whole), count(&JointState::Foot));
    // The four corners on the foundation are feet, laid out by the run as
    // whole by its own count (each end it lays out placed).
    let feet_at: Vec<&str> = states
        .iter()
        .filter(|x| x.1 == JointState::Foot)
        .map(|x| x.0.as_str())
        .collect();
    assert_eq!(feet_at, ["J00", "J01", "J02", "J03"], "{states:?}");
    let by_run: Vec<&str> = run
        .joints
        .iter()
        .filter(|o| o.whole())
        .map(|o| o.joint.as_str())
        .collect();
    assert!(feet_at.iter().all(|f| by_run.contains(f)), "{by_run:?}");
    assert!(whole > 0);
    // The run's result.
    let r = RunJoints::of_run(&run);
    assert_eq!((r.whole, r.feet), (whole, feet), "{r:?}");
    assert_eq!(r.written(), run.laid_out().count());
    // The review list.
    let list = crate::joint_review::review_list(&run.text).unwrap();
    assert_eq!((list.whole, list.feet()), (whole, feet), "{}", list.text());
    assert!(list.summary().contains("4 feet wait for their base detail"));
    assert!(
        list.rows
            .iter()
            .filter(|r| r.state == JointState::Foot)
            .all(|r| r.group == crate::joint_review::foot_group())
    );
    // The kinds.
    let d = crate::joints::joint_details(&run.text, &lib, &bolts).unwrap();
    let kinds = crate::joint_kinds_near::kind_rows(&t, &d, crate::joint_kinds_near::NEAR_DEG, true);
    let detailed: usize = kinds.iter().map(|k| k.detailed.len()).sum();
    let kind_feet: usize = kinds.iter().map(|k| k.feet.len()).sum();
    assert_eq!((detailed, kind_feet), (whole, feet));
    // A kind with a foot is never finished, its feet not to do either.
    for k in kinds.iter().filter(|k| !k.feet.is_empty()) {
        assert!(!k.finished());
        assert!(k.to_do().iter().all(|j| !k.feet.iter().any(|f| f == j)));
    }
}
