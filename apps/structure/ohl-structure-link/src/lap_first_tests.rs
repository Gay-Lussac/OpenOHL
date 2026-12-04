// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Lap first (O44 L34 step 2, [`crate::LayoutSettings::lap_first`]) on
//! invented joints: a one-bolt bracing lapped onto a leg's flange instead
//! of a plate, its steel past the work point to the heel, its bolt on the
//! flange; the setting off: a plate, as before.

use std::collections::BTreeMap;

use ohl_structures::LibraryItem;

use crate::joint_layout::{BoltArea, LAPPED, LayoutSettings, Onto};
use crate::joints::joint_details;
use crate::joints_tests::TOWER;
use crate::layout_run::{LAP, LayoutRecord};
use crate::{RunAsk, lay_out};

fn settings() -> LayoutSettings {
    LayoutSettings {
        bolt: Some(BoltArea::picked(None, 0.016, None)),
        ..Default::default()
    }
}

/// The example sections with an invented 100 mm leg angle and an invented
/// 45 mm bracing angle.
fn lib() -> crate::SectionLibrary {
    crate::SectionLibrary::parse(&format!(
        "{}\n[[section]]\nid = \"EA-100x10\"\nname = \"Equal angle 100 × 10 (invented)\"\n\
         shape = \"equal_angle\"\nh = \"100 mm\"\nt = \"10 mm\"\nr = \"12 mm\"\n\
         \n[[section]]\nid = \"EA-45x5\"\nname = \"Equal angle 45 × 5 (invented)\"\n\
         shape = \"equal_angle\"\nh = \"45 mm\"\nt = \"5 mm\"\nr = \"7 mm\"\n",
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
        joints: None,
        replace_hand: false,
    };
    lay_out(text, &ask).unwrap()
}

/// A 100 mm leg running on through N2 (one part) and a light one-bolt
/// diagonal D1 (a 45 mm angle) arriving in its face from the side of the
/// flange's heel: it leaves the joint over the heel.
fn tower() -> String {
    format!(
        "format = \"ohl-structure\"\nversion = 31\n{}\n[[connection]]\nmember = \"L1\"\n\
         joint = \"N2\"\nkind = \"continuous\"\nonto = \"L2\"\n",
        TOWER
            .replace("section = \"EA-61x7\"", "section = \"EA-100x10\"")
            .replace("section = \"UA-83x52x6\"", "section = \"EA-45x5\"")
            .replace(
                "point = [\"4 m\", \"1 m\", \"0 m\"]",
                "point = [\"-4 m\", \"1 m\", \"0 m\"]"
            )
    )
}

/// A light one-bolt diagonal arriving over the heel of a leg's flange: with
/// its steel stopped at the work point (the leg's centroid line) its bolt
/// can never reach the flange (before L34: onto a plate that nothing
/// holds). Lapped, its steel runs past the work point onto the flange (not
/// past its toe), its bolt lies on the flange between the root fillet and
/// the toe's edge distance, it bolts directly onto the leg — no plate, the
/// joint whole; said in the notes, marked in the record, the file at
/// version 32 for the cut below 0. With the setting off: as before.
#[test]
fn a_one_bolt_bracing_is_lapped_onto_the_legs_flange_instead_of_a_plate() {
    let text = tower();
    // (Before L34: no lap, and a plate planned without its holding bolts.)
    let off = LayoutSettings {
        lap_first: false,
        ..settings().plates_before_l34()
    };
    // Without the lap, step 3 on (plates that are real): the plate is
    // planned only with its holding bolts — two (one one-bolt member on
    // it), the plate grown along the leg for them, said; held, the joint
    // whole.
    let no_lap = run(
        &text,
        &LayoutSettings {
            lap_first: false,
            ..settings().plates_real_l34()
        },
    );
    let n = no_lap.joints.iter().find(|o| o.joint == "N2").unwrap();
    assert_eq!(n.plan.plates.len(), 1, "{:?}", n.plan);
    let hold = n.plan.plates[0].hold.as_ref().expect("held");
    assert_eq!(hold.points.len(), 2, "{hold:?}");
    assert!((n.plan.plates[0].thickness - 0.006).abs() < 1e-9);
    assert!(
        n.plan.notes.iter().any(|w| w.contains("grown along it")),
        "{:?}",
        n.plan.notes
    );
    assert!(n.whole(), "{:?}", n.hand);
    let before = run(&text, &off);
    let b = before.joints.iter().find(|o| o.joint == "N2").unwrap();
    assert!(b.written, "{:?}", b.hand);
    let e0 = b.plan.ends.iter().find(|e| e.member == "D1").unwrap();
    assert!(matches!(e0.onto, Onto::Plate(_)), "{e0:?}");
    assert!(!e0.lapped && e0.cut.unwrap() >= 0.0);
    assert!(!b.whole(), "a plate that nothing holds: {:?}", b.hand);

    let after = run(&text, &settings());
    let o = after.joints.iter().find(|o| o.joint == "N2").unwrap();
    assert!(o.written, "{:?}", o.hand);
    let e = o.plan.ends.iter().find(|e| e.member == "D1").unwrap();
    assert_eq!(e.onto, Onto::Member("L2".into()), "{:?}", o.plan);
    assert!(e.lapped);
    let cut = e.cut.unwrap();
    assert!(cut < 0.0, "its steel past the work point: {cut}");
    assert_eq!(e.shift, Some(0.0), "not moved sideways");
    assert!(o.plan.plates.is_empty() && o.plates.is_empty());
    assert!(o.whole(), "{:?}", o.hand);
    assert!(
        o.plan.notes.iter().any(|n| n.starts_with("D1: ")
            && n.contains(LAPPED)
            && n.contains("past the work point")),
        "{:?}",
        o.plan.notes
    );
    // The record's mark; the file's version.
    let t =
        ohl_structures::StructureType::parse(std::path::Path::new("t.ohls"), &after.text).unwrap();
    let rec = LayoutRecord::of(&t);
    assert!(rec.ends[&("D1".to_owned(), "N2".to_owned())].contains(LAP));
    assert!(after.text.contains("version = 32"), "{}", after.text);
    let c = t.connection("D1", "N2").unwrap();
    assert!((c.cut.unwrap().si() - cut).abs() < 1e-9);
    // As written: its bolt within the leg's flange, clear of the root
    // fillet by the nut, the toe's edge kept; its steel's end corners on
    // the flange's side of the heel; no clash.
    let d = joint_details(&after.text, &lib(), &Default::default()).unwrap();
    let j = d.joint("N2").unwrap();
    assert!(j.clashes.is_empty(), "{:?}", j.clashes);
    let a = j.arrivals.iter().find(|a| a.member == "D1").unwrap();
    let h = j.arrivals.iter().find(|a| a.member == "L2").unwrap();
    let f = crate::joints::host_flange(a, h).unwrap();
    assert_eq!(a.bolt_points.len(), 1);
    let rel = |q: [f64; 3]| {
        [
            q[0] - j.position[0] - f.heel[0],
            q[1] - j.position[1] - f.heel[1],
            q[2] - j.position[2] - f.heel[2],
        ]
    };
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let g = dot(rel(a.bolt_points[0]), f.across);
    let nut = 0.016 * 1.5 / 3f64.sqrt();
    assert!(g >= f.t + f.r + nut - 1e-6, "{g} {f:?}");
    assert!(g <= f.width - 1.2 * 0.016 + 1e-6, "{g} {f:?}");
    // A run again on the result: the same file.
    assert_eq!(run(&after.text, &settings()).text, after.text);
    // Off on the lapped file: the lap taken out again (a plate, the cut
    // not below 0).
    let back = run(&after.text, &off);
    let o = back.joints.iter().find(|o| o.joint == "N2").unwrap();
    let e = o.plan.ends.iter().find(|e| e.member == "D1").unwrap();
    assert!(!e.lapped && e.cut.unwrap() >= 0.0 && matches!(e.onto, Onto::Plate(_)));
}

/// A leg is never lapped, nor an end with more bolts than the setting
/// allows: with the most bolts set to 0 nothing is lapped.
#[test]
fn only_light_ends_are_lapped() {
    let s = LayoutSettings {
        lap_bolts_max: 0,
        ..settings()
    };
    let r = run(&tower(), &s);
    assert!(
        r.joints
            .iter()
            .all(|o| o.plan.ends.iter().all(|e| !e.lapped))
    );
    assert!(!r.text.contains("version = 32"));
}

/// The file format: a cut below 0 is read (version 32); a cut that is not
/// a number is refused.
#[test]
fn a_cut_below_zero_is_read() {
    let text = format!(
        "{}\n[[connection]]\nmember = \"D1\"\njoint = \"N2\"\nonto = \"L1\"\ncut = \"-12 mm\"\n",
        tower()
    );
    let t = ohl_structures::StructureType::parse(std::path::Path::new("t.ohls"), &text).unwrap();
    assert!((t.connection("D1", "N2").unwrap().cut.unwrap().si() + 0.012).abs() < 1e-12);
    let d = joint_details(&text, &lib(), &Default::default()).unwrap();
    let a = d
        .joint("N2")
        .unwrap()
        .arrivals
        .iter()
        .find(|a| a.member == "D1")
        .unwrap()
        .clone();
    assert!((a.cut.value.unwrap() + 0.012).abs() < 1e-9, "{:?}", a.cut);
}

/// A hand edit of a lapped end (O44 L34): the least cut it may take is
/// below 0 — down to where its square end's corners reach the heel (here:
/// the toe, the end leaving over the heel) of the flange it bolts onto —,
/// the lap's own cut within it; the leg it bolts onto, 0 as before. With
/// the end at that least cut the joint has no clash (its steel still on
/// the flange).
#[test]
fn a_hand_edit_of_a_lapped_end_goes_down_to_the_heel_rule() {
    let after = run(&tower(), &settings());
    let d = joint_details(&after.text, &lib(), &Default::default()).unwrap();
    let j = d.joint("N2").unwrap();
    let a = j.arrivals.iter().find(|a| a.member == "D1").unwrap();
    let cut = a.cut.value.unwrap();
    let floor = crate::joint_layout::hand_cut_floor(j, a);
    assert!(floor < 0.0 && floor <= cut + 1e-9, "{floor} {cut}");
    // No farther than the flange is wide along the end's own line.
    let h = j.arrivals.iter().find(|a| a.member == "L2").unwrap();
    let f = crate::joints::host_flange(a, h).unwrap();
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let slope = dot(a.direction, f.across).abs();
    assert!(-floor <= f.width / slope + 1e-9, "{floor} {f:?}");
    assert!(crate::joint_layout::hand_cut_floor(j, h).abs() < 1e-12);
    // At the floor: read, and no clash.
    let mut doc: toml_edit::DocumentMut = after.text.parse().unwrap();
    ohl_structure_edit::connection_edits::set_connection_field(
        &mut doc,
        "D1",
        "N2",
        "cut",
        Some(&ohl_structure_edit::connection_edits::FieldValue::SignedLength(floor)),
    )
    .unwrap();
    let d2 = joint_details(&doc.to_string(), &lib(), &Default::default()).unwrap();
    let j2 = d2.joint("N2").unwrap();
    assert!(j2.clashes.is_empty(), "{:?}", j2.clashes);
}

/// The fix of a clash that pulls an end back (Joint details' "steel stops
/// at…") starts from where a lapped end's steel really stops — below 0 —,
/// not from the work point (before: a lapped end 66 mm past the work point
/// with a 10 mm clash was offered a cut of 15 mm, said as "pulled back 15
/// mm" — 81 mm in truth).
#[test]
fn the_pull_back_fix_starts_from_a_lapped_ends_real_cut() {
    let after = run(&tower(), &settings());
    let d = joint_details(&after.text, &lib(), &Default::default()).unwrap();
    let j = d.joint("N2").unwrap();
    let a = j.arrivals.iter().find(|a| a.member == "D1").unwrap();
    let cut = a.cut.value.unwrap();
    assert!(cut < -0.020, "{cut}");
    let t =
        ohl_structures::StructureType::parse(std::path::Path::new("t.ohls"), &after.text).unwrap();
    let p = crate::joints::Problem::Clash {
        with: "something".into(),
        depth: 0.010,
    };
    let fixes = crate::joint_fixes::candidates(&t, j, a, &p);
    assert_eq!(fixes.len(), 1, "{fixes:?}");
    let to = ((cut + 0.015) * 1000.0).ceil() / 1000.0;
    assert!(
        fixes[0].label.contains(&format!(
            "steel stops at {:.0} mm (pulled back {:.0} mm)",
            to * 1000.0,
            (to - cut) * 1000.0
        )),
        "{} (cut {cut})",
        fixes[0].label
    );
    assert!(to < 0.0);
}

/// A joint the run's guard plans without its laps (O44 L34, the lap's
/// joint-level comparison: written with them it laid out worse than its
/// plan without them): with the plan's context saying so, the joint is
/// planned as without the lap — the end onto a plate, its cut not below 0
/// —, the same plan as with lap first off.
#[test]
fn a_joint_named_as_not_lapped_is_planned_as_without_the_lap() {
    let text = tower();
    let d = joint_details(&text, &lib(), &Default::default()).unwrap();
    let j = d.joint("N2").unwrap();
    let s = settings();
    let plan = |ctx: &crate::joint_layout::PlanCtx, s: &LayoutSettings| {
        crate::joint_layout::plan_joint_ctx(
            j,
            s,
            &|_, _| None,
            &BTreeMap::new(),
            &BTreeMap::new(),
            crate::joint_layout::NODE_LIMIT,
            ctx,
        )
    };
    let lapped = plan(&Default::default(), &s);
    let e = lapped.ends.iter().find(|e| e.member == "D1").unwrap();
    assert!(e.lapped && matches!(e.onto, Onto::Member(_)), "{e:?}");
    let ctx = crate::joint_layout::PlanCtx {
        no_lap: true,
        ..Default::default()
    };
    let not = plan(&ctx, &s);
    assert!(not.ends.iter().all(|e| !e.lapped), "{not:?}");
    let off = LayoutSettings {
        lap_first: false,
        ..settings()
    };
    assert_eq!(not, plan(&Default::default(), &off));
    // (With the plates as before step 3: onto a plate, its cut not below 0.)
    let before = s.clone().plates_before_l34();
    let not = plan(&ctx, &before);
    let e = not.ends.iter().find(|e| e.member == "D1").unwrap();
    assert!(!e.lapped && e.cut.unwrap() >= 0.0, "{e:?}");
    assert!(matches!(e.onto, Onto::Plate(_)), "{e:?}");
}

/// The lap's joint-level comparison (O44 L34,
/// [`LayoutSettings::lap_weighed`]) leaves a lap that is written clear
/// alone: the joint with its lap — one end bolted directly, no plate — is
/// not worse than its plan without it (the end on a plate with its two
/// holding bolts), so the run with the comparison is the run without it,
/// and the plan without the lap is another plan (what the run's guard
/// weighs it against: as many ends on one plate more).
#[test]
fn a_lap_written_clear_is_kept_by_the_joints_comparison() {
    let text = tower();
    let on = run(&text, &settings());
    let off = run(
        &text,
        &LayoutSettings {
            lap_weighed: false,
            ..settings()
        },
    );
    assert!(settings().lap_weighed, "on by default");
    assert_eq!(on.text, off.text);
    let o = on.joints.iter().find(|o| o.joint == "N2").unwrap();
    let e = o.plan.ends.iter().find(|e| e.member == "D1").unwrap();
    assert!(e.lapped && o.whole(), "{:?}", o.hand);
    // What the guard weighs it against.
    let d = joint_details(&text, &lib(), &Default::default()).unwrap();
    let plan = |no_lap: bool| {
        crate::joint_layout::plan_joint_ctx(
            d.joint("N2").unwrap(),
            &settings(),
            &|_, _| None,
            &BTreeMap::new(),
            &BTreeMap::new(),
            crate::joint_layout::NODE_LIMIT,
            &crate::joint_layout::PlanCtx {
                no_lap,
                ..Default::default()
            },
        )
    };
    let (with, without) = (plan(false), plan(true));
    assert_eq!(
        (with.ends.len(), with.plates.len()),
        (1, 0),
        "{:?}",
        with.hand
    );
    assert_eq!(
        (without.ends.len(), without.plates.len()),
        (1, 1),
        "{:?}",
        without.hand
    );
}

/// [`tower`] with the leg in two pieces at N2: the upper piece L2 (a 61 mm
/// angle) nested in the lower one L1 and lapped 400 mm down into it, two
/// bolts.
fn nested_tower() -> String {
    nested(400, "-4 m")
}

/// The same with the lap `lap` mm long and the diagonal's far node at x =
/// `from`.
fn nested(lap: u32, from: &str) -> String {
    format!(
        "format = \"ohl-structure\"\nversion = 32\n{}\n[[connection]]\nmember = \"L2\"\n\
         joint = \"N2\"\nonto = \"L1\"\nface = \"nested\"\nleg = \"long\"\ncut = \"-{lap} mm\"\n\
         bolts = {{ count = 2, diameter = \"16 mm\", grade = \"8.8\" }}\ngauges = [\"30 mm\"]\n\
         gauge_lines = 1\npitch = \"60 mm\"\nend_distance = \"40 mm\"\n",
        TOWER
            .replace(
                "id = \"L1\"\nnodes = [\"N1\", \"N2\"]\nsection = \"EA-61x7\"",
                "id = \"L1\"\nnodes = [\"N1\", \"N2\"]\nsection = \"EA-100x10\""
            )
            .replace("section = \"UA-83x52x6\"", "section = \"EA-45x5\"")
            .replace(
                "point = [\"4 m\", \"1 m\", \"0 m\"]",
                &format!("point = [\"{from}\", \"1 m\", \"0 m\"]")
            )
    )
}

/// (O44 L34, open question 47, [`LayoutSettings::solids_clear`]) A plate's
/// holding bolts keep clear of a leg's other piece nested in the piece
/// they bolt the plate onto: behind the flange, over the lap, a head would
/// lie in that piece's steel — the bolts are placed past the lap from the
/// first search (the plate grown along the leg for them), or the plate is
/// not planned. Off, as before: placed over the lap, and the check after
/// writing finds a head in the nested piece.
#[test]
fn a_plates_holding_bolts_keep_clear_of_a_legs_other_piece_nested_behind_the_flange() {
    let text = nested_tower();
    let s = LayoutSettings {
        lap_first: false,
        ..settings()
    };
    let lap = 0.4;
    let holds = |r: &crate::LayoutRun| -> Vec<[f64; 2]> {
        let n = r.joints.iter().find(|o| o.joint == "N2").unwrap();
        n.plan
            .plates
            .iter()
            .filter_map(|p| p.hold.as_ref())
            .filter(|h| h.member == "L1")
            .flat_map(|h| h.points.clone())
            .collect()
    };
    let on = run(&text, &s);
    let pts = holds(&on);
    let n = on.joints.iter().find(|o| o.joint == "N2").unwrap();
    assert!(pts.iter().all(|q| q[0] > lap), "{pts:?}");
    assert!(
        !pts.is_empty()
            || n.hand
                .iter()
                .any(|h| h.starts_with("D1:") && h.contains("the steel in the way")),
        "{:?}",
        n.hand
    );
    let d = joint_details(&on.text, &lib(), &Default::default()).unwrap();
    let j = d.joint("N2").unwrap();
    assert!(
        j.clashes
            .iter()
            .all(|c| !c.words().contains("holding bolt")),
        "{:?}",
        j.clashes.iter().map(|c| c.words()).collect::<Vec<_>>()
    );

    let off = run(
        &text,
        &LayoutSettings {
            solids_clear: false,
            ..s.clone()
        },
    );
    let n = off.joints.iter().find(|o| o.joint == "N2").unwrap();
    assert!(holds(&off).iter().any(|q| q[0] < lap), "{:?}", holds(&off));
    assert!(
        n.hand
            .iter()
            .any(|h| h.contains("holding bolt") && h.contains("L2")),
        "{:?}",
        n.hand
    );
}

/// The same with a shorter lap (150 mm) and the diagonal from the flange's
/// toe side: the plate's holding bolts find room past the lap, the joint
/// is whole and nothing of it runs into the nested piece.
///
/// (O44 L34, question 54, [`LayoutSettings::lapped_clear`]) The nested
/// piece's flange lies on the lower piece's inner face over the lap, so a
/// plate on that face would lie in its steel: counted by hand on this
/// joint, plate and flange share 44 mm across the flange, 150 mm along
/// the leg and the plate's whole thickness. The plan keeps the plate's
/// outline clear of the nested piece — here the plate goes onto the
/// flange's outer face, which the nested piece does not cover — and the
/// clash check finds nothing. Off, the plan as before: the plate on the
/// inner face, and the check after writing (which tests a plate against a
/// member lapping the one it lies on whatever the setting) names the
/// nested piece and the plate; the diagonal is taken back.
#[test]
fn past_a_short_lap_the_plates_holding_bolts_find_room() {
    let text = nested(150, "4 m");
    let at = |r: &crate::LayoutRun| {
        let n = r.joints.iter().find(|o| o.joint == "N2").unwrap();
        let pts: Vec<[f64; 2]> = n
            .plan
            .plates
            .iter()
            .filter_map(|p| p.hold.as_ref())
            .flat_map(|h| h.points.clone())
            .collect();
        (n.hand.clone(), pts)
    };
    assert!(LayoutSettings::default().lapped_clear);
    let on = run(&text, &settings());
    let (hand, pts) = at(&on);
    assert!(hand.is_empty(), "{hand:?}");
    assert!(pts.len() == 2 && pts.iter().all(|q| q[0] > 0.15), "{pts:?}");
    let d = joint_details(&on.text, &lib(), &Default::default()).unwrap();
    let j = d.joint("N2").unwrap();
    assert!(j.clashes.is_empty(), "{:?}", j.clashes);
    // The plate on the lower piece's outer face: its own bolts' heads are
    // not behind the flange.
    let l = j.plates[0].leg_bolts.as_deref().unwrap();
    assert!(!crate::joints::held_inner(l));
    // The two pieces lap; a piece that only meets the other at the work
    // point does not.
    let arr = |m: &str| j.arrivals.iter().find(|a| a.member == m).unwrap();
    assert!(crate::clash::laps(
        arr("L1"),
        arr("L2"),
        crate::CLASH_TOLERANCE
    ));
    assert!(!crate::clash::laps(
        arr("L1"),
        arr("D1"),
        crate::CLASH_TOLERANCE
    ));

    let off = run(
        &text,
        &LayoutSettings {
            lapped_clear: false,
            ..settings()
        },
    );
    let (hand, _) = at(&off);
    assert!(
        hand.iter()
            .any(|h| h.contains("L2") && h.contains("a plate on L1")),
        "{hand:?}"
    );
}
