// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Two light ends stacked on one face (O44 L34, decision 25): tests.

use std::collections::BTreeMap;

use crate::joint_layout::{BoltArea, LayoutSettings, Onto};
use crate::layout_run::{RunAsk, lay_out};
use crate::shared_bolt_tests::{lib, pair_joint};

fn settings(stack: bool) -> LayoutSettings {
    LayoutSettings {
        bolt: Some(BoltArea::picked(None, 0.016, None)),
        exact_plan: true,
        clash_tries: true,
        stack_light: stack,
        ..Default::default()
    }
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

const M12: &str = "{ diameter = \"12 mm\", count = 1 }";

const M16: &str = "{ diameter = \"16 mm\", count = 1 }";

fn end<'a>(o: &'a crate::JointOutcome, m: &str) -> &'a crate::EndPlan {
    o.plan.ends.iter().find(|e| e.member == m).unwrap()
}

/// The invented joint of the shared bolt's tests on an 80 × 8 leg, both
/// light ends on the same face of its flange: the diagonal D1 (45 × 5) and
/// the horizontal H1 (`h1`), each with one bolt (`bd`, `bh`).
pub(crate) fn stack_joint(h1: &str, bd: &str, bh: &str) -> String {
    let base = pair_joint("EA-80x8", "y+z-", "y+z-", bd, bh);
    let at = base.find("id = \"H1\"").unwrap();
    let (head, tail) = base.split_at(at);
    format!("{head}{}", tail.replacen("EA-45x5", h1, 1))
}

/// Decision 25 (2026-11-29): the diagonal D1 (45 × 5) and the wide
/// horizontal H1 (100 × 10) on the same face of an 80 × 8 leg's flange,
/// each with one M12 bolt. Without the practice's option (the default):
/// both onto one plate, as before, nothing of the stack in the file. With
/// it: H1 flat on the flange, D1 on H1's leg — clear of H1's outstanding
/// leg and root fillet —, one bolt through D1's leg, H1's leg and the
/// flange; no plate; said in both ends' notes (the upper end's offset out
/// of the face NOT ON THE SAFE SIDE with its three parts, the plane next
/// to the flange under the sum of both forces' sizes); the upper end's
/// `stacked_on` written, the file at version 35; the joint details lift
/// D1 by H1's leg and draw and count one bolt with its grip through the
/// three plies; nothing runs into anything.
#[test]
fn two_light_ends_on_one_face_are_stacked_where_the_practice_allows_it() {
    let text = stack_joint("EA-100x10", M12, M12);
    let before = run(&text, &settings(false));
    let b = before.joints.iter().find(|o| o.joint == "N2").unwrap();
    assert_eq!(b.plan.plates.len(), 1, "{:?}", b.plan);
    assert!(matches!(end(b, "D1").onto, Onto::Plate(_)));
    assert!(end(b, "D1").stacked.is_none() && end(b, "H1").stacked.is_none());
    assert!(!before.text.contains("stacked_on"));
    assert!(!before.text.contains("version = 35"));

    let r = run(&text, &settings(true));
    let o = r.joints.iter().find(|o| o.joint == "N2").unwrap();
    assert!(o.written && o.whole(), "{:?}", o.hand);
    assert!(o.plan.plates.is_empty(), "{:?}", o.plan.plates);
    let (d, h) = (end(o, "D1"), end(o, "H1"));
    assert_eq!(d.stacked.as_deref(), Some("H1"));
    assert!(h.stacked.is_none() && d.shared.is_none() && h.shared.is_none());
    assert_eq!(d.onto, Onto::Member("L2".into()));
    assert_eq!(h.onto, Onto::Member("L2".into()));
    let limit = settings(true).shift_limit;
    for e in [d, h] {
        assert!(e.shift.unwrap().abs() <= limit + 1e-9, "{e:?}");
    }
    let note = |m: &str| {
        o.plan
            .notes
            .iter()
            .find(|n| n.starts_with(&format!("{m}: ")) && n.contains(crate::STACKED))
            .unwrap_or_else(|| panic!("{m}: {:?}", o.plan.notes))
    };
    let (nd, nh) = (note("D1"), note("H1"));
    assert!(
        nd.contains("on H1's leg")
            && nd.contains("three plies")
            && nd.contains("10 mm off the flange's face")
            && nd.contains("NOT ON THE SAFE SIDE")
            && nd.contains("left out")
            && nd.contains("unsafe")
            && nd.contains("safe where"),
        "{nd}"
    );
    assert!(
        nh.contains("under D1's leg") && nh.contains("the sum of their sizes"),
        "{nh}"
    );
    assert!(r.text.contains("stacked_on = \"H1\""), "{}", r.text);
    assert!(r.text.contains("version = 35"), "the file's version");
    let rec = crate::layout_run::LayoutRecord::of(
        &<ohl_structures::StructureType as ohl_structures::LibraryItem>::parse(
            std::path::Path::new("s.ohls"),
            &r.text,
        )
        .unwrap(),
    );
    assert!(rec.ends[&("D1".to_owned(), "N2".to_owned())].contains("stacked_on"));
    // A run again changes nothing.
    assert_eq!(run(&r.text, &settings(true)).text, r.text);

    // The joint details: D1 lifted by H1's leg (10 mm), one bolt drawn by
    // D1, its grip 5 mm and 10 + 8 mm.
    let lib = lib();
    let (det, model) =
        crate::joints::joint_details_and_model(&r.text, &lib, &Default::default(), None).unwrap();
    let j = det.joint("N2").unwrap();
    let a = |m: &str| j.arrivals.iter().find(|a| a.member == m).unwrap();
    let (ad, ah) = (a("D1"), a("H1"));
    assert!(
        ad.shares
            .as_ref()
            .is_some_and(|s| s.with == "H1" && s.draws && s.stacked),
        "{:?} {:?}",
        ad.shares,
        ad.notes
    );
    assert!(
        ah.shares
            .as_ref()
            .is_some_and(|s| s.with == "D1" && !s.draws && s.stacked)
    );
    assert_eq!(ad.bolts_with_axes().count(), 1);
    assert_eq!(ah.bolts_with_axes().count(), 0);
    assert!(
        (ad.grip[0] - 0.005).abs() < 1e-9 && (ad.grip[1] - 0.018).abs() < 1e-9,
        "{:?}",
        ad.grip
    );
    let up = [
        ad.bolt_points[0][0] - ah.bolt_points[0][0],
        ad.bolt_points[0][1] - ah.bolt_points[0][1],
        ad.bolt_points[0][2] - ah.bolt_points[0][2],
    ];
    let lifted = (up[0] * up[0] + up[1] * up[1] + up[2] * up[2]).sqrt();
    assert!((lifted - 0.010).abs() < 1.1e-3, "{lifted}");
    assert!(
        j.clashes.is_empty(),
        "{:?}",
        j.clashes.iter().map(|c| c.words()).collect::<Vec<_>>()
    );
    let drawn = crate::member_solids::bolt_solids(&det);
    assert_eq!(drawn.iter().filter(|b| b.joint == "N2").count(), 1);
    // The bill of material: one bolt, its grip 23 mm.
    let bom = crate::quantities::structure_quantities(&r.text, &lib, &Default::default()).unwrap();
    let bolts: Vec<_> = bom
        .parts
        .iter()
        .filter(|p| p.item.contains("M12") && p.joint.as_deref() == Some("N2"))
        .collect();
    assert_eq!(bolts.iter().map(|p| p.count).sum::<usize>(), 1, "{bolts:?}");
    assert!(bolts[0].item.contains("grip 23 mm"), "{}", bolts[0].item);
    // The joint checks: the leg's flange has ONE bolt at that hole, H1's,
    // with D1 laid onto it (its force added by its size).
    let plans =
        crate::joint_groups::group_plans(&det, model.as_ref().unwrap(), &lib, &Default::default());
    let groups = plans.bearing_bolts();
    let g = groups
        .iter()
        .find(|g| g.0 == "N2" && g.1.contains("L2"))
        .expect("the bolts onto the leg");
    assert_eq!(g.2.len(), 1, "one hole: {g:?}");
    assert!(
        crate::joint_groups::riders(j, "H1")
            .iter()
            .any(|e| e.member == "D1")
    );
}

/// Two light ends of the same small angle (45 × 5, M16) on one face are
/// **not** stacked: about the common bolt the upper end's leg would lie
/// on the lower end's root fillet and against its outstanding leg (the
/// fillet starts 13 mm from the bolt, the upper leg reaches 20 mm and
/// more). As without the option: a plate.
#[test]
fn equal_small_angles_do_not_stack() {
    let text = stack_joint("EA-45x5", M16, M16);
    let off = run(&text, &settings(false));
    let on = run(&text, &settings(true));
    assert_eq!(on.text, off.text);
    assert!(!on.text.contains("stacked_on"));
}

/// Ends with different bolts are not stacked (a member's own bolt is never
/// changed); said.
#[test]
fn ends_with_different_bolts_are_not_stacked() {
    let text = stack_joint("EA-100x10", M12, M16);
    let r = run(&text, &settings(true));
    let o = r.joints.iter().find(|o| o.joint == "N2").unwrap();
    assert!(!r.text.contains("stacked_on"));
    assert!(
        o.plan
            .notes
            .iter()
            .any(|n| n.contains(crate::STACKED_NOT) && n.contains("their bolts differ")),
        "{:?}",
        o.plan.notes
    );
}

/// A `stacked_on` that does not hold is void and said: the lower end
/// moved away by hand — two bolts drawn.
#[test]
fn a_stack_that_no_longer_holds_is_void_and_said() {
    let text = stack_joint("EA-100x10", M12, M12);
    let r = run(&text, &settings(true));
    // The lower end's cut changed by hand: its bolt no longer under D1's.
    let t = <ohl_structures::StructureType as ohl_structures::LibraryItem>::parse(
        std::path::Path::new("s.ohls"),
        &r.text,
    )
    .unwrap();
    let cut = t.connection("H1", "N2").unwrap().cut.unwrap().si();
    let mut doc: toml_edit::DocumentMut = r.text.parse().unwrap();
    ohl_structure_edit::connection_edits::set_connection_field(
        &mut doc,
        "H1",
        "N2",
        "cut",
        Some(&ohl_structure_edit::connection_edits::FieldValue::SignedLength(cut + 0.03)),
    )
    .unwrap();
    let lib = lib();
    let (det, _) =
        crate::joints::joint_details_and_model(&doc.to_string(), &lib, &Default::default(), None)
            .unwrap();
    let j = det.joint("N2").unwrap();
    let d = j.arrivals.iter().find(|a| a.member == "D1").unwrap();
    assert!(d.shares.is_none());
    assert!(
        d.notes
            .iter()
            .any(|n| n.contains("stacked_on = H1") && n.contains(crate::shared_bolt::SHARED_VOID)),
        "{:?}",
        d.notes
    );
}
