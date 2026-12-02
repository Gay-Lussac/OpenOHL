// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! One bolt through two light ends and the flange (O44 L34): tests.

use std::collections::BTreeMap;

use crate::joint_layout::{BoltArea, LayoutSettings, Onto};
use crate::layout_run::{RunAsk, lay_out};

fn settings() -> LayoutSettings {
    LayoutSettings {
        bolt: Some(BoltArea::picked(None, 0.016, None)),
        exact_plan: true,
        clash_tries: true,
        ..Default::default()
    }
}

/// The example sections with an invented leg angle and an invented light
/// bracing angle.
pub(crate) fn lib() -> crate::SectionLibrary {
    crate::SectionLibrary::parse(&format!(
        "{}\n[[section]]\nid = \"EA-100x10\"\nname = \"Equal angle 100 × 10 (invented)\"\n\
         shape = \"equal_angle\"\nh = \"100 mm\"\nt = \"10 mm\"\nr = \"12 mm\"\n\
         \n[[section]]\nid = \"EA-80x8\"\nname = \"Equal angle 80 × 8 (invented)\"\n\
         shape = \"equal_angle\"\nh = \"80 mm\"\nt = \"8 mm\"\nr = \"10 mm\"\n\
         \n[[section]]\nid = \"EA-45x5\"\nname = \"Equal angle 45 × 5 (invented)\"\n\
         shape = \"equal_angle\"\nh = \"45 mm\"\nt = \"5 mm\"\nr = \"7 mm\"\n\
         \n[[section]]\nid = \"EA-70x6\"\nname = \"Equal angle 70 × 6 (invented)\"\n\
         shape = \"equal_angle\"\nh = \"70 mm\"\nt = \"6 mm\"\nr = \"9 mm\"\n\
         \n[[section]]\nid = \"EA-60x6\"\nname = \"Equal angle 60 × 6 (invented)\"\n\
         shape = \"equal_angle\"\nh = \"60 mm\"\nt = \"6 mm\"\nr = \"8 mm\"\n\
         \n[[section]]\nid = \"EA-120x12\"\nname = \"Equal angle 120 × 12 (invented)\"\n\
         shape = \"equal_angle\"\nh = \"120 mm\"\nt = \"12 mm\"\nr = \"13 mm\"\n",
        std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../libraries/sections/example-sections.ohlsec"),
        )
        .unwrap()
    ))
    .unwrap()
}

fn run(text: &str, s: &LayoutSettings) -> crate::LayoutRun {
    let lib = lib();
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

/// The invented joint: a leg (`leg`) running through N2 as one part, a
/// light one-bolt diagonal D1 (45 × 5, turned `d1`) from below and a light
/// one-bolt horizontal H1 (45 × 5, turned `h1`), both in the leg's x face;
/// their bolts `bd` and `bh` (TOML of the design data's bolts).
pub(crate) fn pair_joint(leg: &str, d1: &str, h1: &str, bd: &str, bh: &str) -> String {
    format!(
        r#"format = "ohl-structure"
version = 31
id = "P"
name = "p"
kind = "lattice"

[[node]]
id = "N1"
point = ["0 m", "0 m", "0 m"]
support = "fixed"

[[node]]
id = "N2"
point = ["0 m", "0 m", "3 m"]

[[node]]
id = "N3"
point = ["0 m", "0 m", "6 m"]
support = "fixed"

[[node]]
id = "N4"
point = ["1.5 m", "0 m", "1 m"]
support = "fixed"

[[node]]
id = "N6"
point = ["1.5 m", "0 m", "3 m"]
support = "fixed"

[[member]]
id = "L1"
nodes = ["N1", "N2"]
section = "{leg}"
orientation = "x+y+"
design = {{ class = "leg" }}

[[member]]
id = "L2"
nodes = ["N2", "N3"]
section = "{leg}"
orientation = "x+y+"
design = {{ class = "leg" }}

[[member]]
id = "D1"
nodes = ["N4", "N2"]
section = "EA-45x5"
orientation = "{d1}"
design = {{ class = "redundant", bolts = {bd} }}

[[member]]
id = "H1"
nodes = ["N2", "N6"]
section = "EA-45x5"
orientation = "{h1}"
design = {{ class = "redundant", bolts = {bh} }}

[[connection]]
member = "L1"
joint = "N2"
kind = "continuous"
onto = "L2"
"#
    )
}

const M16: &str = "{ diameter = \"16 mm\", count = 1 }";

const M20: &str = "{ diameter = \"20 mm\", count = 1 }";

fn end<'a>(o: &'a crate::JointOutcome, m: &str) -> &'a crate::EndPlan {
    o.plan.ends.iter().find(|e| e.member == m).unwrap()
}

/// Decision 2 (2026-11-28): the diagonal D1 on the inner face of
/// the leg's flange and the horizontal H1 on its outer face, each with one
/// M16 bolt. Before: D1 bolted directly, H1 — its nut would sit in D1's
/// leg behind the flange — onto a plate with two holding bolts. With the
/// shared bolt: one bolt through H1's leg, the flange and D1's leg; both
/// lines moved sideways to it by about as much (the larger shift the least
/// possible), within the shift limit; no plate; said in both ends' notes
/// with NOT ON THE SAFE SIDE and its three parts; the ends' `shares_bolt`
/// written, the file at version 33; a run again changes nothing.
#[test]
fn two_light_ends_on_the_two_faces_of_a_flange_share_one_bolt() {
    let text = pair_joint("EA-100x10", "y+z-", "y-z-", M16, M16);
    let off = LayoutSettings {
        shared_bolt: false,
        ..settings()
    };
    let before = run(&text, &off);
    let b = before.joints.iter().find(|o| o.joint == "N2").unwrap();
    assert_eq!(b.plan.plates.len(), 1, "{:?}", b.plan);
    assert!(matches!(end(b, "H1").onto, Onto::Plate(_)));
    assert!(end(b, "H1").shared.is_none() && end(b, "D1").shared.is_none());
    assert!(!before.text.contains("shares_bolt"));
    assert!(!before.text.contains("version = 33"));

    let r = run(&text, &settings());
    let o = r.joints.iter().find(|o| o.joint == "N2").unwrap();
    assert!(o.written && o.whole(), "{:?}", o.hand);
    assert!(o.plan.plates.is_empty(), "{:?}", o.plan.plates);
    let (d, h) = (end(o, "D1"), end(o, "H1"));
    assert_eq!(d.shared.as_deref(), Some("H1"));
    assert_eq!(h.shared.as_deref(), Some("D1"));
    assert_eq!(d.onto, Onto::Member("L2".into()));
    assert_eq!(h.onto, Onto::Member("L2".into()));
    let limit = settings().shift_limit;
    for e in [d, h] {
        let s = e.shift.unwrap().abs();
        assert!(s > 0.001 && s <= limit + 1e-9, "{e:?}");
    }
    // The larger of the two shifts is the least: they are about alike.
    assert!(
        (d.shift.unwrap().abs() - h.shift.unwrap().abs()).abs() < 0.0021,
        "{d:?} {h:?}"
    );
    for (m, other) in [("D1", "H1"), ("H1", "D1")] {
        assert!(
            o.plan.notes.iter().any(|n| n.starts_with(&format!("{m}: "))
                && n.contains(crate::SHARED)
                && n.contains(other)
                && n.contains("three plies")
                && n.contains("NOT ON THE SAFE SIDE")
                && n.contains("left out")
                && n.contains("unsafe")
                && n.contains("safe where")),
            "{:?}",
            o.plan.notes
        );
    }
    assert!(r.text.contains("shares_bolt = \"H1\"") && r.text.contains("shares_bolt = \"D1\""));
    assert!(r.text.contains("version = 33"), "the file's version");
    let rec = crate::layout_run::LayoutRecord::of(
        &<ohl_structures::StructureType as ohl_structures::LibraryItem>::parse(
            std::path::Path::new("s.ohls"),
            &r.text,
        )
        .unwrap(),
    );
    assert!(rec.ends[&("D1".to_owned(), "N2".to_owned())].contains("shares_bolt"));
    // The joint details: one bolt drawn, its grip through the three plies
    // (5 + 10 + 5 mm), nothing runs into anything.
    let lib = lib();
    let (det, model) =
        crate::joints::joint_details_and_model(&r.text, &lib, &Default::default(), None).unwrap();
    let j = det.joint("N2").unwrap();
    let a = |m: &str| j.arrivals.iter().find(|a| a.member == m).unwrap();
    let (ad, ah) = (a("D1"), a("H1"));
    assert!(
        ah.shares
            .as_ref()
            .is_some_and(|s| s.with == "D1" && s.draws)
    );
    assert!(
        ad.shares
            .as_ref()
            .is_some_and(|s| s.with == "H1" && !s.draws)
    );
    assert_eq!(ah.bolts_with_axes().count(), 1);
    assert_eq!(ad.bolts_with_axes().count(), 0);
    assert_eq!(ad.bolt_points.len(), 1, "its place kept for its checks");
    for x in [ad, ah] {
        assert!(
            (x.grip[0] - 0.005).abs() < 1e-9 && (x.grip[1] - 0.015).abs() < 1e-9,
            "{:?}",
            x.grip
        );
    }
    assert!(
        j.clashes.is_empty(),
        "{:?}",
        j.clashes.iter().map(|c| c.words()).collect::<Vec<_>>()
    );
    let drawn = crate::member_solids::bolt_solids(&det);
    assert_eq!(drawn.iter().filter(|b| b.joint == "N2").count(), 1);
    // The bill of material: one bolt, its grip 20 mm.
    let bom = crate::quantities::structure_quantities(&r.text, &lib, &Default::default()).unwrap();
    let bolts: Vec<_> = bom
        .parts
        .iter()
        .filter(|p| p.item.contains("M16") && p.joint.as_deref() == Some("N2"))
        .collect();
    assert_eq!(bolts.iter().map(|p| p.count).sum::<usize>(), 1, "{bolts:?}");
    assert!(bolts[0].item.contains("grip 20 mm"), "{}", bolts[0].item);
    // The joint checks: the leg's flange has ONE bolt at that hole, carrying
    // both ends (its bearing under both their forces together); it fits.
    let plans =
        crate::joint_groups::group_plans(&det, model.as_ref().unwrap(), &lib, &Default::default());
    let groups = plans.bearing_bolts();
    let g = groups
        .iter()
        .find(|g| g.0 == "N2" && g.1.contains("L2"))
        .expect("the bolts onto the leg");
    assert_eq!(g.2.len(), 1, "one hole: {g:?}");
    assert!(
        g.2[0].iter().any(|c| c.contains("D1")) && g.2[0].iter().any(|c| c.contains("H1")),
        "{g:?}"
    );
    assert!(g.3.is_empty(), "{:?}", g.3);
    assert!(
        g.4.iter().any(|n| n.contains("share one bolt")),
        "{:?}",
        g.4
    );
    // A run again changes nothing.
    let again = run(&r.text, &settings());
    assert_eq!(again.text, r.text);
    // Turned off, a run again takes the shared bolt out: as before.
    let back = run(&r.text, &off);
    assert_eq!(
        back.text,
        before.text.replace("version = 31", "version = 33"),
        "(a file's version is never lowered)"
    );
}

/// One bolt size per joint (decided 2026-11-27) and never a member's
/// own bolt changed: with an M20 in the horizontal and an M16 in the
/// diagonal the two do not share a bolt — said with why, the plate as
/// before.
#[test]
fn ends_with_different_bolts_do_not_share_and_say_why() {
    let text = pair_joint("EA-100x10", "y+z-", "y-z-", M16, M20);
    let r = run(&text, &settings());
    let o = r.joints.iter().find(|o| o.joint == "N2").unwrap();
    assert!(
        o.plan.ends.iter().all(|e| e.shared.is_none()),
        "{:?}",
        o.plan.ends
    );
    assert!(!r.text.contains("shares_bolt"));
    assert!(
        o.plan.notes.iter().any(|n| n.contains(crate::SHARED_NOT)
            && n.contains("M20")
            && n.contains("M16")
            && n.contains("never changed")),
        "{:?}",
        o.plan.notes
    );
}

/// A mark that no longer holds is void, and said: the diagonal's steel
/// moved by hand (its cut 20 mm more), its bolt is no longer the
/// horizontal's — both ends are drawn and counted with their own bolt,
/// the note says why, and the two bolts in one place show as a clash.
#[test]
fn a_stale_shared_mark_is_not_drawn_as_one_bolt() {
    let text = pair_joint("EA-100x10", "y+z-", "y-z-", M16, M16);
    let r = run(&text, &settings());
    let mut doc: toml_edit::DocumentMut = r.text.parse().unwrap();
    let o = r.joints.iter().find(|o| o.joint == "N2").unwrap();
    let cut = end(o, "D1").cut.unwrap();
    ohl_structure_edit::connection_edits::set_connection_field(
        &mut doc,
        "D1",
        "N2",
        "cut",
        Some(&ohl_structure_edit::connection_edits::FieldValue::SignedLength(cut + 0.02)),
    )
    .unwrap();
    let det = crate::joints::joint_details(&doc.to_string(), &lib(), &Default::default()).unwrap();
    let j = det.joint("N2").unwrap();
    let a = |m: &str| j.arrivals.iter().find(|a| a.member == m).unwrap();
    assert!(a("D1").shares.is_none() && a("H1").shares.is_none());
    assert_eq!(a("D1").bolts_with_axes().count(), 1);
    assert_eq!(a("H1").bolts_with_axes().count(), 1);
    assert!((a("D1").grip[1] - 0.010).abs() < 1e-9, "{:?}", a("D1").grip);
    assert!(
        j.arrivals
            .iter()
            .flat_map(|a| a.notes.iter())
            .any(|n| n.contains(crate::shared_bolt::SHARED_VOID) && n.contains("apart")),
        "{:?}",
        j.arrivals.iter().map(|a| &a.notes).collect::<Vec<_>>()
    );
}

/// Two light one-bolt ends on the **same** face of a flange (both on a
/// plate there): the run's pass that bolts an end on a flange's other
/// face (L10) takes such a face of any single angle too, turns one of
/// them half a turn onto the other face, and the two then share one bolt
/// — no plate. Two ends are never stacked on one face.
#[test]
fn the_second_end_of_a_same_face_pair_goes_to_the_other_face_and_shares() {
    let text = pair_joint("EA-80x8", "y-z+", "y-z-", M16, M16).replace(
        "design = { class = \"leg\" }",
        "design = { class = \"bracing\" }",
    );
    let s0 = LayoutSettings {
        shared_bolt: false,
        ..settings()
    };
    let before = run(&text, &s0);
    let b = before.joints.iter().find(|o| o.joint == "N2").unwrap();
    assert_eq!(b.plan.plates.len(), 1, "{:?}", b.plan);
    let r = run(&text, &settings());
    let o = r.joints.iter().find(|o| o.joint == "N2").unwrap();
    assert!(o.written, "{:?}", o.hand);
    assert!(o.plan.plates.is_empty(), "{:?} {:?}", o.plan.ends, r.notes);
    assert_eq!(end(o, "D1").shared.as_deref(), Some("H1"));
    assert_eq!(end(o, "H1").shared.as_deref(), Some("D1"));
    assert!(
        r.notes.iter().any(|n| n.contains("half a turn onto the")),
        "{:?}",
        r.notes
    );
    let det = crate::joints::joint_details(&r.text, &lib(), &Default::default()).unwrap();
    let j = det.joint("N2").unwrap();
    let faces: Vec<_> = j
        .arrivals
        .iter()
        .filter(|a| a.shares.is_some())
        .map(|a| a.sits.value)
        .collect();
    assert_eq!(faces.len(), 2);
    assert_ne!(faces[0], faces[1], "one on each face");
    assert!(j.clashes.is_empty());
}
