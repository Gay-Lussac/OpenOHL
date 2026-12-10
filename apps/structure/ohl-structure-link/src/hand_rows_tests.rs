// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The joint checks' rows at ends left for a hand detail (O44 L34,
//! question 72): the members read from the layout record, each rule
//! marking a row, the rows not marked, the count apart.

use std::collections::{BTreeMap, BTreeSet};

use ohl_structures::LibraryItem as _;

use crate::hand_rows::{at_hand_end, hand_count, hand_members, mark};
use crate::plate_checks::{PlatePart, PlateUsage};

/// An invented body: J1 laid out with B1 left, J2 not laid out with A2 and
/// B2 left, J3 laid out whole; one row of J2 found clashing after writing
/// names no member.
const BODY: &str = r#"format = "ohl-structure"
version = 28
id = "H"
name = "hand rows"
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
point = ["2 m", "0 m", "3 m"]

[[member]]
id = "A1"
nodes = ["J1", "J2"]
section = "EA-61x7"
design = { class = "leg" }

[[member]]
id = "A2"
nodes = ["J2", "J3"]
section = "EA-61x7"
design = { class = "leg" }

[[member]]
id = "B1"
nodes = ["J1", "J3"]
section = "EA-61x7"
design = { class = "bracing" }

[[member]]
id = "B2"
nodes = ["J3", "J2"]
section = "EA-61x7"
design = { class = "bracing" }

[[generator]]
id = "joint-layout"
kind = "joint_layout"
joints = ["J1", "J3"]
hand = [["J1", "B1: its bolted leg lies 5° off the flange of A1 it bolts onto and no turn lays it flat at both its ends; a welded plate in its own plane does not fit: no plate welded in its own plane"], ["J2", "A2: laid out, A2 and B2 would run 4 mm into each other (left as it was); B2: its bolts join nothing"]]
"#;

fn row(joint: &str, plate: &str, part: PlatePart, usage: Option<f64>, governs: &str) -> PlateUsage {
    PlateUsage {
        joint: joint.into(),
        plate: plate.into(),
        part,
        force: 0.0,
        usage,
        governs: governs.into(),
        checks: Vec::new(),
        notes: Vec::new(),
        does_not_fit: None,
        misfit_assumed: false,
        hand: Vec::new(),
    }
}

fn left(m: &[&str]) -> BTreeSet<String> {
    m.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn the_members_left_are_read_from_the_layout_record() {
    let t = ohl_structures::StructureType::parse(std::path::Path::new("h.ohls"), BODY).unwrap();
    let h = hand_members(&t);
    assert_eq!(h.len(), 2, "{h:?}");
    // A member's own words holding "; " stay with it.
    assert_eq!(h["J1"], left(&["B1"]));
    assert_eq!(h["J2"], left(&["A2", "B2"]));
    // No record: nothing.
    let bare = BODY.split("[[generator]]").next().unwrap();
    let t = ohl_structures::StructureType::parse(std::path::Path::new("h.ohls"), bare).unwrap();
    assert!(hand_members(&t).is_empty());
}

#[test]
fn a_row_is_at_an_end_left_by_each_rule() {
    let l = left(&["B1", "P1"]);
    // 1. Its own member: a member's bolts, the bolts onto it, its end bolts.
    let r = row(
        "J1",
        "G1",
        PlatePart::Member("B1".into()),
        Some(0.4),
        "bearing",
    );
    assert_eq!(at_hand_end(&r, &l), ["B1"]);
    let r = row(
        "J1",
        "B1",
        PlatePart::Bearing,
        Some(0.4),
        "bolt 1 of 2 (carries plate G1; at 0, 0 mm)",
    );
    assert_eq!(at_hand_end(&r, &l), ["B1"]);
    // 2. The ends laid onto its member's end.
    let r = row(
        "J1",
        "D1",
        PlatePart::EndBolts("P1".into()),
        Some(1.03),
        "end distance",
    );
    assert_eq!(at_hand_end(&r, &l), ["P1"]);
    let r = row(
        "J1",
        "D1",
        PlatePart::EndSteel("C1 and P1".into()),
        Some(0.2),
        "net section",
    );
    assert_eq!(at_hand_end(&r, &l), ["P1"]);
    // 4. The bolt governing carries one.
    let r = row(
        "J1",
        "A1",
        PlatePart::Bearing,
        Some(1.02),
        "bolt 1 of 2 (carries D1 at its second end, P1 laid onto it; at -24, -0 mm), 20.6 kN: \
         end distance in G187",
    );
    assert_eq!(at_hand_end(&r, &l), ["P1"]);
    // 3. Every misfit at an end left: marked; one at an end laid out: not.
    let mut r = row("J1", "A1", PlatePart::Bearing, None, "");
    r.does_not_fit = Some(
        "B1's bolt 104 mm from A1's heel: its hole (17.5 mm) is not within the flange (0 to 70 \
         mm); a bolt of B1 at its first end lies beyond the end of A1's steel"
            .into(),
    );
    assert_eq!(at_hand_end(&r, &l), ["B1"]);
    r.does_not_fit = Some(
        "B1's bolt 104 mm from A1's heel: its hole (17.5 mm) is not within the flange (0 to 70 \
         mm); D3's bolt 90 mm from A1's heel: its hole (17.5 mm) is not within the flange (0 to \
         70 mm)"
            .into(),
    );
    assert!(at_hand_end(&r, &l).is_empty());
}

#[test]
fn rows_at_ends_laid_out_are_not_marked() {
    let l = left(&["B1", "12"]);
    // A name only like a member's: B12, B1a, a plain number.
    for g in [
        "bolt 1 of 2 (carries B12 at its first end; at 0, 0 mm), 12 kN",
        "bolt 1 of 2 (carries B1a at its first end; at 0, 0 mm)",
        "net section of plate G1: 12 mm, B1 named after the bolt only",
    ] {
        let r = row("J1", "G1", PlatePart::Member("D1".into()), Some(1.1), g);
        assert!(at_hand_end(&r, &l).is_empty(), "{g}");
    }
    // A weld, a bend: not an end's row.
    let r = row("J1", "G1", PlatePart::Weld("G2".into()), Some(1.2), "weld");
    assert!(at_hand_end(&r, &l).is_empty());
    // Nothing left at the joint.
    let r = row("J1", "B1", PlatePart::Bearing, Some(1.2), "");
    assert!(at_hand_end(&r, &BTreeSet::new()).is_empty());
}

#[test]
fn the_rows_are_marked_and_counted_apart_their_results_kept() {
    let mut map: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    map.insert("J1".into(), left(&["B1"]));
    let make = |u: f64| {
        vec![
            row(
                "J1",
                "G1",
                PlatePart::Member("B1".into()),
                Some(u),
                "end distance",
            ),
            row(
                "J1",
                "G1",
                PlatePart::Member("D1".into()),
                Some(1.5),
                "net section",
            ),
            row(
                "J2",
                "G2",
                PlatePart::Member("B1".into()),
                Some(0.5),
                "bearing",
            ),
        ]
    };
    let mut w1 = make(0.8);
    let mut w2 = make(1.04);
    let before = w2.clone();
    mark(&mut w1, &map);
    mark(&mut w2, &map);
    assert_eq!(w2[0].hand, ["B1"]);
    // Only the hand marks differ: usages, words, misfits kept.
    for (a, b) in w2.iter().zip(&before) {
        assert_eq!(a.usage, b.usage);
        assert_eq!(a.governs, b.governs);
        assert_eq!(a.does_not_fit, b.does_not_fit);
    }
    assert!(w2[1].hand.is_empty() && w2[2].hand.is_empty());
    let c = hand_count([("W1", w1.as_slice()), ("W2", w2.as_slice())]);
    assert_eq!((c.rows, c.failing), (1, 1));
    assert_eq!(c.joints, left(&["J1"]));
    assert_eq!(c.joints_failing, left(&["J1"]));
    let (u, case, joint, _) = c.largest.clone().unwrap();
    assert_eq!((u, case.as_str(), joint.as_str()), (1.04, "W2", "J1"));
    assert!(
        c.words().starts_with(
            "1 row(s) at 1 joint(s), 1 failing at 1 joint(s); largest usage 104 % in case W2"
        ),
        "{}",
        c.words()
    );
    // None: no words.
    assert_eq!(hand_count([("W1", before.as_slice())]).words(), "");
}
