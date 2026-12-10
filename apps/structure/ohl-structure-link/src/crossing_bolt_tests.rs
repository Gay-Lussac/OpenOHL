// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The crossing bolt (O44 L34, question 77): two runs crossing found by
//! the plan's words; the bolt written where the legs face each other, off
//! by default; the joint counted apart, not whole.

use crate::crossing_bolt::{CROSSING_WRITTEN, two_runs};
use crate::layout_run_tests::{parse, run, settings};

fn words(w: &[&str]) -> Vec<String> {
    w.iter().map(|x| (*x).to_owned()).collect()
}

/// Two runs crossing: found; one run, three runs, or anything else said
/// of a member: none.
#[test]
fn two_runs_crossing_are_found_by_the_plans_words() {
    let two = two_runs(&words(&[
        "A1: runs on into A2 as one part",
        "A2: runs on into A1 as one part",
        "B1: runs on into B2 as one part",
        "B2: runs on into B1 as one part",
    ]))
    .unwrap();
    assert_eq!(two[0].iter().collect::<Vec<_>>(), ["A1", "A2"]);
    assert_eq!(two[1].iter().collect::<Vec<_>>(), ["B1", "B2"]);
    assert!(two_runs(&words(&["A1: runs on into A2 as one part"])).is_none());
    assert!(
        two_runs(&words(&[
            "A1: runs on into A2 as one part",
            "B1: runs on into B2 as one part",
            "C1: runs on into C2 as one part",
        ]))
        .is_none()
    );
    assert!(
        two_runs(&words(&[
            "A1: runs on into A2 as one part",
            "B1: runs on into B2 as one part",
            "D1: bolts onto nothing here",
        ]))
        .is_none()
    );
}

/// The X-brace with both diagonals running on through C: with the
/// setting off nothing is written there (the file as before); on, a
/// crossing bolt through the legs facing each other (for a roll that
/// turns them so; the others said), the joint not whole and counted apart
/// as bolted; a run again changes nothing more.
#[test]
fn a_crossing_bolt_is_written_where_two_runs_cross_only_when_asked() {
    let s = crate::LayoutSettings {
        crossing_bolt: true,
        ..settings()
    };
    assert!(!crate::LayoutSettings::default().crossing_bolt);
    // The second diagonal's roll: one that turns its leg towards the
    // first one's (the others said, nothing written).
    let mut found = None;
    let mut why = Vec::new();
    for o in [
        "y-z+", "y+z+", "y-z-", "y+z-", "z+y-", "z-y+", "z+y+", "z-y-",
    ] {
        let text = format!(
            "{}\n[[connection]]\nmember = \"X2a\"\njoint = \"C\"\nkind = \"continuous\"\nonto = \"X2b\"\n",
            crate::joint_layout_tests::X
                .replace(
                    "design = { class = \"bracing\" }",
                    "design = { class = \"bracing\", bolts = { diameter = \"16 mm\", count = 2 } }",
                )
                .replace(
                    "orientation = \"y-z+\"\ndesign = { class = \"crossing\" }",
                    &format!(
                        "orientation = \"{o}\"\ndesign = {{ class = \"crossing\", bolts = {{ diameter = \"16 mm\", count = 2 }} }}"
                    ),
                )
        );
        let on = run(&text, &s, None, false);
        let c = on.joints.iter().find(|j| j.joint == "C").unwrap();
        if parse(&on.text).crossings.is_empty() {
            why.push(format!("{o}: {:?}", c.plan.notes));
            assert!(
                c.plan
                    .notes
                    .iter()
                    .any(|n| n.starts_with("no crossing bolt through")),
                "{o}: {:?}",
                c.plan.notes
            );
        } else if found.is_none() {
            found = Some((text, on));
        }
    }
    let (text, on) =
        found.unwrap_or_else(|| panic!("a roll with the legs facing each other: {why:#?}"));
    let off = run(&text, &settings(), None, false);
    assert!(parse(&off.text).crossings.is_empty());
    let c = off.joints.iter().find(|j| j.joint == "C").unwrap();
    assert!(two_runs(&c.plan.left).is_some(), "{:?}", c.plan.left);
    let c = on.joints.iter().find(|j| j.joint == "C").unwrap();
    let t = parse(&on.text);
    assert_eq!(t.crossings.len(), 1, "{:?} {:?}", c.plan.notes, on.notes);
    let x = &t.crossings[0];
    assert_eq!(x.joint, "C");
    assert_eq!(x.bolts.count, 1);
    assert!(!c.whole());
    assert!(
        c.plan.notes.iter().any(|n| n.starts_with(CROSSING_WRITTEN)),
        "{:?}",
        c.plan.notes
    );
    let share = crate::left_reasons::WholeShare::of_run(&on);
    assert_eq!(share.kinds.unwrap().crossing_bolted, 1);
    assert!(
        share.words().contains("crossing bolt written"),
        "{}",
        share.words()
    );
    // (The fixture has no version: it reads as the newest and stays
    // without; a versioned file is raised to 39, `set_crossing`'s test.)
    // Without the crossing everything else as with the setting off.
    let mut doc: toml_edit::DocumentMut = on.text.parse().unwrap();
    doc.remove("crossing");
    assert_eq!(doc.to_string(), off.text);
    // A run again: the same file.
    let again = run(&on.text, &s, None, false).text;
    assert_eq!(again, on.text);
}
