// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Honest counts ([`crate::not_whole`], O44 L34 step 1) on invented
//! joints: a plate that nothing holds, the ways a plate is held, a clash
//! left, and a run that no longer counts such a joint whole.

use std::collections::{BTreeMap, BTreeSet};

use crate::joint_layout::{BoltArea, LayoutSettings};
use crate::joints::joint_details;
use crate::joints_tests::{TOWER, library};
use crate::left_reasons::{LeftReason, joints_left, joints_left_of_run, joints_whole, split_row};
use crate::not_whole::{CLASH_LEFT, NOT_HELD, found_at, found_in, unheld};
use crate::{JointDetail, RunAsk, lay_out};

fn joint(text: &str, id: &str) -> JointDetail {
    let d = joint_details(text, &library(), &Default::default()).unwrap();
    d.joint(id).unwrap().clone()
}

/// The leg running on through N2 (L1 into L2), a gusset G1 on it with D1
/// bolted onto it by two bolts; `hold`: more of the plate's file text (its
/// own bolts onto the leg, or nothing).
fn gusset(hold: &str) -> String {
    format!(
        "{TOWER}\n[[connection]]\nmember = \"L1\"\njoint = \"N2\"\n\
         kind = \"continuous\"\nonto = \"L2\"\n\
         \n[[connection]]\nmember = \"D1\"\njoint = \"N2\"\nonto = \"G1\"\nleg = \"short\"\n\
         bolts = {{ count = 2, diameter = \"16 mm\" }}\n\
         gauges = [\"28 mm\"]\ngauge_lines = 1\npitch = \"50 mm\"\nend_distance = \"30 mm\"\n\
         cut = \"150 mm\"\n\
         \n[[plate]]\nid = \"G1\"\njoint = \"N2\"\nthickness = \"10 mm\"\n{hold}"
    )
}

const OWN_BOLTS: &str = "\n[plate.leg_bolts]\nmember = \"L1\"\n\
     bolts = { count = 2, diameter = \"16 mm\" }\n\
     bolt_points = [[\"-60 mm\", \"30 mm\"], [\"60 mm\", \"30 mm\"]]\n";

/// A gusset on a leg running on through the joint without bolts of its
/// own onto it: nothing holds it — said with the member on it; with its
/// own bolts onto the leg it is held.
#[test]
fn a_plate_without_holding_bolts_is_held_by_nothing() {
    let j = joint(&gusset(""), "N2");
    let u = unheld(&j);
    assert_eq!(u.len(), 1, "{u:?}");
    assert_eq!(u[0].plates, ["G1"]);
    assert_eq!(u[0].members, ["D1"]);
    let w = u[0].words();
    assert!(w.starts_with(NOT_HELD) && w.contains("G1") && w.contains("D1 on it passes no force"));
    assert!(!w.contains("; "), "{w}");
    assert_eq!(LeftReason::of(&w), LeftReason::PlateNotHeld);

    let held = joint(&gusset(OWN_BOLTS), "N2");
    assert!(unheld(&held).is_empty(), "{:?}", unheld(&held));
}

/// A plate welded to a held plate is one part with it (held); welded to a
/// plate that nothing holds, the part is said once with both plates.
#[test]
fn plates_welded_together_are_held_as_one_part() {
    let second = "\n[[plate]]\nid = \"G2\"\njoint = \"N2\"\nthickness = \"10 mm\"\n\
                  welded_to = [\"G1\"]\n";
    let held = joint(&format!("{}{second}", gusset(OWN_BOLTS)), "N2");
    assert!(unheld(&held).is_empty(), "{:?}", unheld(&held));
    let not = joint(&format!("{}{second}", gusset("")), "N2");
    let u = unheld(&not);
    assert_eq!(u.len(), 1, "{u:?}");
    assert_eq!(u[0].plates, ["G1", "G2"]);
    assert!(u[0].words().contains("plate G1+G2"));
}

/// Where the member whose own end bolts onto the plate is said to hold it
/// (`held_by`, L14), the plate is held.
#[test]
fn a_plate_held_by_a_members_end_bolts_is_held() {
    let text = gusset("held_by = \"D1\"\n");
    let j = joint(&text, "N2");
    assert!(unheld(&j).is_empty(), "{:?}", unheld(&j));
}

/// Where every member end of the joint is on the plate, the plate is the
/// joint: nothing else to be held to.
#[test]
fn a_plate_all_the_joints_ends_are_on_is_the_joint() {
    // The two leg pieces end at N2 and bolt onto G1 too.
    let text = format!(
        "{TOWER}\n[[connection]]\nmember = \"L1\"\njoint = \"N2\"\nonto = \"G1\"\n\
         bolts = {{ count = 2, diameter = \"16 mm\" }}\ncut = \"20 mm\"\n\
         \n[[connection]]\nmember = \"L2\"\njoint = \"N2\"\nonto = \"G1\"\n\
         bolts = {{ count = 2, diameter = \"16 mm\" }}\ncut = \"20 mm\"\n\
         \n[[connection]]\nmember = \"D1\"\njoint = \"N2\"\nonto = \"G1\"\nleg = \"short\"\n\
         bolts = {{ count = 2, diameter = \"16 mm\" }}\ncut = \"150 mm\"\n\
         \n[[plate]]\nid = \"G1\"\njoint = \"N2\"\nthickness = \"10 mm\"\n"
    );
    let j = joint(&text, "N2");
    assert!(unheld(&j).is_empty(), "{:?}", unheld(&j));
}

/// A clash at a joint is found in its own words; the words of both kinds
/// are split out of a record's row and classed.
#[test]
fn a_clash_left_is_found_and_the_rows_words_are_split() {
    // A second diagonal to N2 in the same face, from above; neither cut
    // back: their steel runs into each other.
    let text = format!(
        "{TOWER}\n[[node]]\nid = \"N5\"\npoint = [\"4 m\", \"1 m\", \"10 m\"]\n\
         support = \"fixed\"\n\
         \n[[member]]\nid = \"D2\"\nnodes = [\"N5\", \"N2\"]\nsection = \"UA-83x52x6\"\n\
         design = {{ class = \"bracing\" }}\n\
         \n[[connection]]\nmember = \"D1\"\njoint = \"N2\"\ncut = \"0 mm\"\n\
         \n[[connection]]\nmember = \"D2\"\njoint = \"N2\"\ncut = \"0 mm\"\n"
    );
    let j = joint(&text, "N2");
    assert!(!j.clashes.is_empty(), "the invented joint clashes");
    let f = found_at(&j);
    assert!(!f.is_empty() && f.len() <= j.clashes.len());
    assert!(f.iter().all(|w| w.starts_with(CLASH_LEFT)), "{f:?}");
    assert!(f.iter().all(|w| LeftReason::of(w) == LeftReason::ClashLeft));
    assert!(f.iter().all(|w| !w.contains("; ")), "{f:?}");

    let members: BTreeSet<&str> = ["D1", "L1"].into_iter().collect();
    let row = format!(
        "D1: too short for its bolts (120 mm to half its length); {NOT_HELD}G1: no bolts of its \
         own onto a member — D1 on it passes no force into the rest of the joint; {CLASH_LEFT}D1 \
         and L1 run 6 mm into each other"
    );
    let parts = split_row(&row, &members);
    assert_eq!(parts.len(), 3, "{parts:?}");
    assert_eq!(LeftReason::of(&parts[0]), LeftReason::TooShort);
    assert_eq!(LeftReason::of(&parts[1]), LeftReason::PlateNotHeld);
    assert_eq!(LeftReason::of(&parts[2]), LeftReason::ClashLeft);
}

/// A laid-out file whose record counts a joint whole though its plate is
/// held by nothing (as a run before L34 left it): found from the file.
#[test]
fn a_file_laid_out_before_is_read_honestly() {
    let text = format!(
        "{}\n[[generator]]\nid = \"joint-layout\"\nkind = \"joint_layout\"\njoints = [\"N2\"]\n",
        gusset("")
    );
    assert!(joints_whole(&text).unwrap().contains("N2"));
    let f = found_in(&text, &library(), &Default::default(), None).unwrap();
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(f["N2"][0].starts_with(NOT_HELD));
}

fn ask<'a>(
    lib: &'a crate::SectionLibrary,
    bolts: &'a ohl_structures::bolts::BoltLibrary,
    s: &'a LayoutSettings,
) -> RunAsk<'a> {
    RunAsk {
        library: lib,
        bolts,
        settings: s,
        preset_fields: BTreeMap::new(),
        joints: None,
        replace_hand: false,
    }
}

/// A run: every joint it writes with a plate that nothing holds or with a
/// clash left is not whole — in the run's outcome, the file's record, the
/// joints left (from the run and from the file alike) and the run's notes;
/// with the setting off, as before L34; the file's steel, bolts and plates
/// the same either way; a run again identical.
#[test]
fn a_run_counts_no_joint_whole_with_an_unheld_plate_or_a_clash() {
    let bolts = Default::default();
    // (As before step 3: since it, a plate that nothing would hold is not
    // planned.)
    let on = LayoutSettings {
        bolt: Some(BoltArea::picked(None, 0.016, None)),
        ..LayoutSettings::default().plates_before_l34()
    };
    let off = LayoutSettings {
        whole_honest: false,
        ..on.clone()
    };
    let mut seen = 0;
    for text in [
        crate::solve_tests::ANGLES,
        crate::joint_layout_tests::K,
        crate::bent_plate_tests::OVER,
    ] {
        let lib = if text == crate::bent_plate_tests::OVER {
            crate::bent_plate_tests::library()
        } else {
            library()
        };
        let before = lay_out(text, &ask(&lib, &bolts, &off)).unwrap();
        let after = lay_out(text, &ask(&lib, &bolts, &on)).unwrap();
        // The same steel, bolts and plates: the files differ in the
        // record's `hand` rows only.
        let strip = |t: &str| -> String {
            let mut out = Vec::new();
            let mut skip = false;
            for l in t.lines() {
                if l.starts_with("hand = [") {
                    skip = !l.trim_end().ends_with(']');
                    continue;
                }
                if skip {
                    skip = l.trim_end() != "]";
                    continue;
                }
                out.push(l);
            }
            out.join("\n")
        };
        assert_eq!(strip(&before.text), strip(&after.text));
        let d = joint_details(&after.text, &lib, &bolts).unwrap();
        for (o, b) in after.joints.iter().zip(&before.joints) {
            assert_eq!(o.joint, b.joint);
            assert_eq!(o.written, b.written);
            let found = if o.written {
                d.joint(&o.joint).map(found_at).unwrap_or_default()
            } else {
                Vec::new()
            };
            // Before L34's count: the plan's reasons only.
            assert!(
                b.hand
                    .iter()
                    .all(|w| !w.starts_with(NOT_HELD) && !w.starts_with(CLASH_LEFT))
            );
            // (With ends left already: the plates only.)
            let found: Vec<String> = found
                .into_iter()
                .filter(|w| b.hand.is_empty() || w.starts_with(NOT_HELD))
                .collect();
            for w in &found {
                assert!(o.hand.contains(w), "{}: {w} not in {:?}", o.joint, o.hand);
                seen += 1;
            }
            assert_eq!(o.hand.len(), b.hand.len() + found.len(), "{}", o.joint);
            if !found.is_empty() {
                assert!(!joints_whole(&after.text).unwrap().contains(&o.joint));
            }
        }
        let classes = |v: &[crate::left_reasons::LeftJoint]| -> BTreeMap<String, Vec<LeftReason>> {
            v.iter()
                .filter(|j| !j.ends.is_empty())
                .map(|j| (j.joint.clone(), j.ends.iter().map(|e| e.reason).collect()))
                .collect()
        };
        assert_eq!(
            classes(&joints_left_of_run(&after)),
            classes(&joints_left(&after.text).unwrap())
        );
        let said = after
            .notes
            .iter()
            .any(|n| n.starts_with("honest counts (L34)"));
        let any = after.joints.iter().any(|o| {
            o.hand
                .iter()
                .any(|w| w.starts_with(NOT_HELD) || w.starts_with(CLASH_LEFT))
        });
        assert_eq!(said, any, "{:?}", after.notes);
        assert!(!before.notes.iter().any(|n| n.starts_with("honest counts")));
        // A run again on the result: as a run again without the count,
        // but for the record's reasons, and found again alike.
        let again = lay_out(&after.text, &ask(&lib, &bolts, &on)).unwrap();
        let again_off = lay_out(&before.text, &ask(&lib, &bolts, &off)).unwrap();
        assert_eq!(strip(&again.text), strip(&again_off.text));
        if again_off.text == before.text {
            assert_eq!(again.text, after.text);
        }
    }
    assert!(
        seen > 0,
        "none of the invented joints has an unheld plate or a clash left"
    );
}
