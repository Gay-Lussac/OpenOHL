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
    let off = LayoutSettings {
        lap_first: false,
        ..settings()
    };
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
