// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Legs and guys to the ground: a tower of four legs on flat and sloping
//! ground (the extension kept, changed, deeper, none reaching, no ground),
//! a guyed pole on flat and sloping ground.

use std::path::Path;

use ohl_line::Line;
use ohl_structures::{LibraryItem, StructureLibrary, StructureType};

use super::*;

/// A tower of four legs, feet at (±2, ±2, 0) m rising to one joint 10 m
/// up; extensions of the same height lowering legs B and C (x < 0) by 1,
/// 1.5 and 2 m, and a taller one.
pub(crate) const TOWER: &str = r#"
format = "ohl-structure"
version = 3
id = "T4"
name = "four legs"
kind = "other"
[[node]]
id = "F1"
point = ["2 m", "2 m", "0 m"]
support = "pinned"
[[node]]
id = "F2"
point = ["-2 m", "2 m", "0 m"]
support = "pinned"
[[node]]
id = "F3"
point = ["-2 m", "-2 m", "0 m"]
support = "pinned"
[[node]]
id = "F4"
point = ["2 m", "-2 m", "0 m"]
support = "pinned"
[[node]]
id = "T"
point = ["0 m", "0 m", "10 m"]
[[member]]
id = "L1"
nodes = ["F1", "T"]
[[member]]
id = "L2"
nodes = ["F2", "T"]
[[member]]
id = "L3"
nodes = ["F3", "T"]
[[member]]
id = "L4"
nodes = ["F4", "T"]
[[member]]
id = "H1"
nodes = ["F1", "F2"]

[[extension]]
name = "BC1"
dz = "0 m"
[[extension.leg]]
leg = "B"
dz = "1 m"
[[extension.leg]]
leg = "C"
dz = "1 m"

[[extension]]
name = "BC1.5"
dz = "0 m"
[[extension.leg]]
leg = "B"
dz = "1.5 m"
[[extension.leg]]
leg = "C"
dz = "1.5 m"

[[extension]]
name = "BC2"
dz = "0 m"
[[extension.leg]]
leg = "B"
dz = "2 m"
[[extension.leg]]
leg = "C"
dz = "2 m"

[[extension]]
name = "+3"
dz = "3 m"
"#;

/// A pole on a fixed base, 10 m high, held by two guys to anchors 6 m
/// either way across the line at the base's level.
pub(crate) const GUYED: &str = r#"
format = "ohl-structure"
version = 3
id = "G2"
name = "guyed pole"
kind = "other"
[[node]]
id = "B"
point = ["0 m", "0 m", "0 m"]
support = "fixed"
[[node]]
id = "T"
point = ["0 m", "0 m", "10 m"]
[[node]]
id = "G1"
point = ["6 m", "0 m", "0 m"]
support = "pinned"
[[node]]
id = "G2"
point = ["-6 m", "0 m", "0 m"]
support = "pinned"
[[member]]
id = "P"
nodes = ["B", "T"]
kind = "frame"
[[member]]
id = "Y1"
nodes = ["T", "G1"]
kind = "cable"
[[member]]
id = "Y2"
nodes = ["T", "G2"]
kind = "cable"
"#;

/// The two types as a library.
pub(crate) fn library() -> StructureLibrary {
    let mut lib = StructureLibrary::default();
    for (name, text) in [("t4.ohls", TOWER), ("g2.ohls", GUYED)] {
        let t = StructureType::parse(Path::new(name), text).unwrap();
        lib.insert(Path::new(name), t).unwrap();
    }
    lib
}

/// A line of one structure of type `ty` at (100, 200, 50), its feet
/// `adjust` above that point.
pub(crate) fn line_with(ty: &str, adjust: f64, orientation: f64) -> Line {
    let mut line = Line::from_json(
        r#"{"format": "ohl-line", "version": 7, "name": "legs", "structures": [
            {"id": "S1", "position": [100.0, 200.0, 50.0]}], "sections": []}"#,
    )
    .unwrap();
    let s = &mut line.structures[0];
    s.structure_type = Some(ty.into());
    s.height_adjust = adjust;
    s.orientation_deg = orientation;
    line
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-3
}

/// Flat ground at the structure's point: every foot `adjust` above it,
/// the leg's line meeting the ground `adjust / cos(batter)` below the
/// foot; the extension as placed kept. The feet where the staking table
/// puts them, turned with the structure.
#[test]
fn flat_ground_keeps_the_extension() {
    let lib = library();
    let line = line_with("T4", 0.5, 30.0);
    let flat = |_: f64, _: f64| Some(50.0);
    let l = legs(&line, &lib, &flat, LegOptions::default(), 1, &|_| {});
    assert_eq!(l.legs.len(), 4, "{:?}", l.notes);
    let cos = 10.0 / (4.0f64 + 4.0 + 100.0).sqrt();
    for r in &l.legs {
        assert!(near(r.reveal.unwrap(), 0.5), "{r:?}");
        assert_eq!(r.fit, Fit::Fits);
        assert!(near(r.to_ground.unwrap(), 0.5 / cos), "{r:?}");
        assert!(near(r.meets.unwrap()[2], 50.0));
        assert!(near(r.batter_deg, cos.acos().to_degrees()));
        assert!(near(r.total().unwrap(), 108f64.sqrt() + 0.5 / cos));
    }
    let staked = ohl_line::staking::staking(&line, Some(&lib), &|_, _| Some(50.0));
    for f in &staked.feet {
        let r = l.legs.iter().find(|r| r.joint == f.joint).unwrap();
        assert_eq!(r.leg, f.leg);
        assert!(
            (0..3).all(|k| near(r.foot[k], f.position[k])),
            "{r:?} {f:?}"
        );
    }
    let c = l.choice("S1").unwrap();
    assert_eq!(c.verdict, Verdict::Keep, "{}", c.words);
    // The type as written and its three leg sets of the same height; not
    // the taller extension.
    assert_eq!(c.tried.len(), 4);
    assert!(c.tried.iter().all(|x| x.name() != "+3"));
}

/// Ground rising 0.5 m per metre to the east: legs A and D (x > 0) at
/// the ground, B and C 2 m above it — short. The extension lowering B and
/// C by 1.5 m is the first that fits (1 m leaves them short); both 1.5
/// and 2 m fit equally far from the middle, the first is taken.
#[test]
fn sloping_ground_changes_the_extension() {
    let lib = library();
    let line = line_with("T4", 1.0, 0.0);
    let slope = |x: f64, _: f64| Some(50.0 + 0.5 * (x - 100.0));
    let l = legs(&line, &lib, &slope, LegOptions::default(), 1, &|_| {});
    let fit = |j: &str| l.legs.iter().find(|r| r.joint == j).unwrap();
    assert!(near(fit("F1").reveal.unwrap(), 0.0));
    assert!(near(fit("F2").reveal.unwrap(), 2.0));
    assert_eq!(fit("F2").fit, Fit::Short);
    assert_eq!(fit("F2").leg, "B");
    let c = l.choice("S1").unwrap();
    assert_eq!(c.verdict, Verdict::Change, "{}", c.words);
    let chosen = c.chosen.as_ref().unwrap();
    assert_eq!(chosen.name(), "BC1.5");
    // Lowered 1.5 m along its leg: 0.3 m outward, the ground 0.15 m lower.
    let b = chosen.reveals.iter().find(|r| r.1 == "B").unwrap();
    assert!(near(b.2.unwrap(), 0.65), "{b:?}");
    assert!(c.words.contains("BC1.5 instead of (none)"), "{}", c.words);
    // A higher least reveal: A and D stand too deep with every
    // extension; the least deep one reaching the ground with every leg is
    // chosen, said.
    let o = LegOptions {
        reveal_min: 0.3,
        reveal_max: 1.0,
    };
    let l = legs(&line, &lib, &slope, o, 1, &|_| {});
    let c = l.choice("S1").unwrap();
    assert_eq!(c.verdict, Verdict::Deeper, "{}", c.words);
    assert!(c.words.contains("leg A (F1) 0.30 m"), "{}", c.words);
    assert!(!c.verdict.fits());
}

/// Steeper ground: even 2 m does not bring B and C down: nothing chosen,
/// the least short one said with by how much. No ground under two feet:
/// nothing chosen, said.
#[test]
fn never_a_leg_short_of_the_ground() {
    let lib = library();
    let line = line_with("T4", 1.0, 0.0);
    let steep = |x: f64, _: f64| Some(50.0 + 1.0 * (x - 100.0));
    let l = legs(&line, &lib, &steep, LegOptions::default(), 1, &|_| {});
    let c = l.choice("S1").unwrap();
    assert_eq!(c.verdict, Verdict::NoneReaches, "{}", c.words);
    assert!(c.chosen.is_none());
    assert!(c.words.contains("BC2"), "{}", c.words);
    assert!(c.words.contains("short"), "{}", c.words);
    assert!(l.notes.iter().any(|n| n.contains("short of the ground")));
    let half = |x: f64, _: f64| (x > 99.0).then_some(50.0);
    let l = legs(&line, &lib, &half, LegOptions::default(), 1, &|_| {});
    let c = l.choice("S1").unwrap();
    assert_eq!(c.verdict, Verdict::NoGround, "{}", c.words);
    assert!(c.words.contains("leg B (F2)"), "{}", c.words);
    let b = l.legs.iter().find(|r| r.leg == "B").unwrap();
    assert_eq!(b.fit, Fit::NoGround);
    assert!(!b.note.is_empty());
    // A foot in the ground: the leg's line meets it above the foot.
    let line = line_with("T4", -0.5, 0.0);
    let l = legs(
        &line,
        &lib,
        &|_, _| Some(50.0),
        LegOptions::default(),
        1,
        &|_| {},
    );
    let r = &l.legs[0];
    assert!(r.to_ground.unwrap() < 0.0);
    assert!(near(r.meets.unwrap()[2], 50.0));
    assert_eq!(r.fit, Fit::Deep);
}

/// A guyed pole: its base is a leg on the axis (no letter, the pole
/// straight up), its anchors are guys, not legs. On flat ground the
/// anchors stay where the type has them; on ground rising across the
/// line the guy to that side meets it sooner.
#[test]
fn guys_meet_the_ground() {
    let lib = library();
    let line = line_with("G2", 0.0, 0.0);
    let l = legs(
        &line,
        &lib,
        &|_, _| Some(50.0),
        LegOptions::default(),
        1,
        &|_| {},
    );
    assert_eq!(l.legs.len(), 1);
    assert_eq!(l.legs[0].leg, "");
    assert!(near(l.legs[0].batter_deg, 0.0));
    assert_eq!(l.guys.len(), 2);
    for g in &l.guys {
        assert!(near(g.length.unwrap(), 136f64.sqrt()), "{g:?}");
        assert!(near(g.lead.unwrap(), 6.0));
        assert!(near(g.slope_deg.unwrap(), 0.0));
        assert!(near(g.angle_deg, (10.0f64 / 6.0).atan().to_degrees()));
    }
    let east = l.guys.iter().find(|g| g.member == "Y1").unwrap();
    assert!(near(east.bearing_deg.unwrap(), 90.0));
    let rising = |x: f64, _: f64| Some(50.0 + 0.2 * (x - 100.0));
    let l = legs(&line, &lib, &rising, LegOptions::default(), 1, &|_| {});
    let east = l.guys.iter().find(|g| g.member == "Y1").unwrap();
    let x = 10.0 / (10.0 / 6.0 + 0.2);
    assert!(near(east.lead.unwrap(), x), "{east:?}");
    assert!(near(east.slope_deg.unwrap(), 0.2f64.atan().to_degrees()));
    let west = l.guys.iter().find(|g| g.member == "Y2").unwrap();
    assert!(west.lead.unwrap() > 6.0);
    assert!(near(west.slope_deg.unwrap(), -(0.2f64.atan().to_degrees())));
    // The pole's base fits at the ground; a pole has no other extension.
    let c = l.choice("S1").unwrap();
    assert_eq!(c.verdict, Verdict::Keep);
}

/// The search: a vertical line from 2 m above flat ground meets it at
/// 2 m, to a tenth of a millimetre; one leaving the surface says where.
#[test]
fn the_search_along_a_line() {
    let flat = |_: f64, _: f64| Some(0.0);
    let d = meet(&flat, [0.0, 0.0, 2.0], [0.0, 0.0, -1.0], 10.0).unwrap();
    assert!((d.unwrap() - 2.0).abs() < 1e-4);
    assert_eq!(
        meet(&flat, [0.0, 0.0, 2.0], [0.0, 0.0, -1.0], 1.0).unwrap(),
        None
    );
    let edge = |x: f64, _: f64| (x < 1.0).then_some(0.0);
    let e = meet(&edge, [0.0, 0.0, 5.0], [0.6, 0.0, -0.8], 20.0).unwrap_err();
    assert!(e > 1.0 && e < 2.0, "{e}");
    assert!(
        LegOptions {
            reveal_min: 1.0,
            reveal_max: 0.0
        }
        .check()
        .is_err()
    );
}

/// A leg extension per leg (decided 2026-12-13): the type's set, a
/// structure choosing legs B and C 1.5 m longer one by one. The line file
/// carries the choice at version 29 (a line without one is written as
/// before, byte for byte); the staking table's feet, the Legs tab and the
/// stick drawing follow the legs chosen; the attachments do not move; a
/// leg extension the type does not hold is refused, named.
#[test]
fn legs_chosen_one_by_one() {
    let set = "\n[[leg_extension]]\nname = \"0\"\ndz = \"0 m\"\n\
               [[leg_extension]]\nname = \"+1.5\"\ndz = \"1.5 m\"\n";
    let mut lib = StructureLibrary::default();
    let t = StructureType::parse(Path::new("t4.ohls"), &format!("{TOWER}{set}")).unwrap();
    lib.insert(Path::new("t4.ohls"), t).unwrap();
    let mut line = line_with("T4", 1.0, 0.0);
    let plain = line.to_json();
    assert!(!plain.contains("\"legs\": {"));
    assert_eq!(Line::from_json(&plain).unwrap().to_json(), plain);
    let insulators = ohl_structures::InsulatorLibrary::default();
    let before = line.resolve(&lib, &insulators).unwrap();
    line.structures[0].legs = [("B", "+1.5"), ("C", "+1.5"), ("A", "0")]
        .into_iter()
        .map(|(a, b)| (a.to_owned(), b.to_owned()))
        .collect();
    let text = line.to_json();
    assert!(text.contains("\"version\": 29,"), "{text}");
    assert!(text.contains("\"legs\": {"), "{text}");
    assert_eq!(Line::from_json(&text).unwrap(), line);
    // Resolved: the stick's legs B and C reach 1.5 m lower, the points
    // where they were.
    let after = line.resolve(&lib, &insulators).unwrap();
    let lowest = |l: &Line| {
        l.structures[0]
            .members
            .iter()
            .flatten()
            .map(|p| p[2])
            .fold(f64::INFINITY, f64::min)
    };
    assert!(near(lowest(&before), 51.0) && near(lowest(&after), 49.5));
    assert_eq!(before.structures[0].points, after.structures[0].points);
    // Ground rising 0.5 m per metre to the east (as above): with B and C
    // 1.5 m longer every foot fits, as placed.
    let slope = |x: f64, _: f64| Some(50.0 + 0.5 * (x - 100.0));
    let l = legs(&line, &lib, &slope, LegOptions::default(), 1, &|_| {});
    let b = l.legs.iter().find(|r| r.leg == "B").unwrap();
    assert!(near(b.reveal.unwrap(), 0.65), "{b:?}");
    assert_eq!(l.choice("S1").unwrap().verdict, Verdict::Keep);
    let staked = ohl_line::staking::staking(&line, Some(&lib), &|x, y| slope(x, y));
    let f = staked.feet.iter().find(|f| f.joint == "F2").unwrap();
    assert!(near(f.position[2], 49.5), "{f:?}");
    // Refused: a leg extension the type does not hold.
    line.structures[0].legs.insert("D".into(), "+9".into());
    let e = line.resolve(&lib, &insulators).unwrap_err().to_string();
    assert!(
        e.contains("S1") && e.contains("no leg extension \"+9\""),
        "{e}"
    );
    // Without a type: refused.
    line.structures[0].structure_type = None;
    assert!(line.validate().is_err());
}

/// [`TOWER`] with a set of leg extensions `lengths` (each named "+dz",
/// dz in m).
fn tower_with_set(lengths: &[&str]) -> StructureLibrary {
    let mut text = TOWER.to_owned();
    for l in lengths {
        text.push_str(&format!(
            "\n[[leg_extension]]\nname = \"+{l}\"\ndz = \"{l} m\"\n"
        ));
    }
    let mut lib = StructureLibrary::default();
    let t = StructureType::parse(Path::new("t4.ohls"), &text).unwrap();
    lib.insert(Path::new("t4.ohls"), t).unwrap();
    lib
}

/// Each leg chosen on its own from the type's set (decided 2026-12-13),
/// on ground rising 0.5 m per metre to the east (legs B and C 2 m above
/// it, A and D at it): B and C 1.5 m longer (0.65 m reveal, nearest the
/// middle of 0 to 1 m), A and D as drawn (a longer leg would stand
/// deeper); the extension as placed kept. The reveals are those of the
/// type made with the legs chosen.
#[test]
fn each_leg_chosen_on_its_own() {
    let lib = tower_with_set(&["0.5", "1", "1.5", "2"]);
    let line = line_with("T4", 1.0, 0.0);
    let slope = |x: f64, _: f64| Some(50.0 + 0.5 * (x - 100.0));
    let l = legs(&line, &lib, &slope, LegOptions::default(), 1, &|_| {});
    let c = l.choice("S1").unwrap();
    assert_eq!(c.verdict, Verdict::Change, "{}", c.words);
    let chosen = c.chosen.as_ref().unwrap();
    assert_eq!(chosen.extension, None);
    let want: LegChoice = [("B", "+1.5"), ("C", "+1.5")]
        .into_iter()
        .map(|(a, b)| (a.to_owned(), b.to_owned()))
        .collect();
    assert_eq!(chosen.legs, want);
    assert!(c.changes());
    assert_eq!(c.current_name(), "(none)");
    assert_eq!(chosen.name(), "(none) with leg B +1.5, leg C +1.5");
    assert!(
        c.words
            .contains("(none) with leg B +1.5, leg C +1.5 instead of (none)"),
        "{}",
        c.words
    );
    for (_, leg, r) in &chosen.reveals {
        let want = if leg == "B" || leg == "C" { 0.65 } else { 0.0 };
        assert!(near(r.unwrap(), want), "{leg} {r:?}");
    }
    // The structure placed with them: kept, the same reveals.
    let mut placed = line.clone();
    placed.structures[0].legs = chosen.legs.clone();
    let again = legs(&placed, &lib, &slope, LegOptions::default(), 1, &|_| {});
    let c2 = again.choice("S1").unwrap();
    assert_eq!(c2.verdict, Verdict::Keep, "{}", c2.words);
    assert!(!c2.changes());
    assert_eq!(c2.current_name(), "(none) with leg B +1.5, leg C +1.5");
    for r in &again.legs {
        let want = if r.leg == "B" || r.leg == "C" {
            0.65
        } else {
            0.0
        };
        assert!(near(r.reveal.unwrap(), want), "{r:?}");
    }
    // Every extension of this height tried with its legs: from the
    // extension lowering B and C 1 m, B and C 1.5 m below the drawn foot
    // too; not the taller extension.
    let bc1 = c
        .tried
        .iter()
        .find(|x| x.extension.as_deref() == Some("BC1"))
        .unwrap();
    assert_eq!(bc1.legs, want);
    assert!(c.tried.iter().all(|x| x.extension.as_deref() != Some("+3")));
}

/// Steeper ground (1 m per metre): legs A and D stand 1 m in the ground
/// as drawn, B and C 3 m above it. With lengths up to 4 m every leg
/// reaches the ground, B and C 3 m longer, A and D deeper than asked
/// (said); with 1 m at most B and C stay short: nothing chosen, never a
/// leg short of the ground.
#[test]
fn per_leg_never_short_of_the_ground() {
    let line = line_with("T4", 1.0, 0.0);
    let steep = |x: f64, _: f64| Some(50.0 + 1.0 * (x - 100.0));
    let lib = tower_with_set(&["1", "2", "3", "4"]);
    let l = legs(&line, &lib, &steep, LegOptions::default(), 1, &|_| {});
    let c = l.choice("S1").unwrap();
    assert_eq!(c.verdict, Verdict::Deeper, "{}", c.words);
    let chosen = c.chosen.as_ref().unwrap();
    assert_eq!(chosen.legs.get("B").map(String::as_str), Some("+3"));
    assert_eq!(chosen.legs.get("C").map(String::as_str), Some("+3"));
    assert!(!chosen.legs.contains_key("A") && !chosen.legs.contains_key("D"));
    assert!(c.words.contains("leg A (F1) 1.00 m"), "{}", c.words);
    for (_, leg, r) in &chosen.reveals {
        assert!(r.unwrap() <= 1.0 + 1e-6, "{leg} {r:?}");
    }
    let lib = tower_with_set(&["1"]);
    let l = legs(&line, &lib, &steep, LegOptions::default(), 1, &|_| {});
    let c = l.choice("S1").unwrap();
    assert_eq!(c.verdict, Verdict::NoneReaches, "{}", c.words);
    assert!(c.chosen.is_none() && !c.changes());
    assert!(c.words.contains("short"), "{}", c.words);
}

/// A guy's anchor in leg A's quarter, lower than its foot: the letter A
/// names the anchor, so the legs are chosen by their joints (the type
/// made with them puts each foot where the estimate did).
#[test]
fn per_leg_keys_by_joint_where_a_letter_names_another() {
    let anchor = "\n[[node]]\nid = \"G\"\npoint = [\"3 m\", \"3 m\", \"-1 m\"]\n\
                  support = \"pinned\"\n[[member]]\nid = \"Y\"\nnodes = [\"T\", \"G\"]\n\
                  kind = \"cable\"\n";
    let head = TOWER.split("\n[[extension]]").next().unwrap();
    let text = format!("{head}{anchor}\n[[leg_extension]]\nname = \"+0.5\"\ndz = \"0.5 m\"\n");
    let mut lib = StructureLibrary::default();
    let t = StructureType::parse(Path::new("t4.ohls"), &text).unwrap();
    lib.insert(Path::new("t4.ohls"), t).unwrap();
    let line = line_with("T4", 1.0, 0.0);
    let o = LegOptions {
        reveal_min: 0.0,
        reveal_max: 0.6,
    };
    let l = legs(&line, &lib, &|_, _| Some(50.0), o, 1, &|_| {});
    assert_eq!(l.legs.len(), 4, "{:?}", l.notes);
    let c = l.choice("S1").unwrap();
    assert_eq!(c.verdict, Verdict::Change, "{}", c.words);
    let chosen = c.chosen.as_ref().unwrap();
    let keys: Vec<&str> = chosen.legs.keys().map(String::as_str).collect();
    assert_eq!(keys, ["F1", "F2", "F3", "F4"]);
    for (_, _, r) in &chosen.reveals {
        assert!(near(r.unwrap(), 0.5), "{r:?}");
    }
    // One structure's feet with each length (as Properties shows them):
    // leg A keyed by its joint, the others by their letters.
    let s = &line.structures[0];
    let t = lib.get("T4").unwrap();
    let feet = foot_choices(s, t, &|_, _| Some(50.0), &o).unwrap();
    assert_eq!(feet.len(), 4);
    for f in &feet {
        let key = if f.row.leg == "A" {
            &f.row.joint
        } else {
            &f.row.leg
        };
        assert_eq!(&f.key, key, "{f:?}");
        assert!(near(f.options[1].1.unwrap(), 0.5), "{f:?}");
    }
}

/// One structure's feet with each length of the set (Properties): leg B
/// placed 1.5 m longer on ground rising to the east — as placed it fits;
/// as drawn it would be short of the ground, said; the other legs as
/// placed meanwhile. A type without a set: none.
#[test]
fn each_foot_with_each_length() {
    let lib = tower_with_set(&["0.5", "1.5"]);
    let mut line = line_with("T4", 1.0, 0.0);
    line.structures[0].legs = [("B".to_owned(), "+1.5".to_owned())].into();
    let slope = |x: f64, _: f64| Some(50.0 + 0.5 * (x - 100.0));
    let s = &line.structures[0];
    let feet = foot_choices(s, lib.get("T4").unwrap(), &slope, &LegOptions::default()).unwrap();
    let b = feet.iter().find(|f| f.row.leg == "B").unwrap();
    assert_eq!(b.key, "B");
    assert_eq!(b.chosen.as_deref(), Some("+1.5"));
    assert!(near(b.row.reveal.unwrap(), 0.65));
    assert_eq!(b.options.len(), 3);
    assert_eq!(b.options[0].0, None);
    assert!(near(b.options[0].1.unwrap(), 2.0));
    assert_eq!(b.options[0].2, Fit::Short);
    assert_eq!(b.options[2].0.as_deref(), Some("+1.5"));
    assert!(near(b.options[2].1.unwrap(), 0.65));
    assert_eq!(b.options[2].2, Fit::Fits);
    let c = feet.iter().find(|f| f.row.leg == "C").unwrap();
    assert_eq!((c.key.as_str(), c.chosen.as_deref()), ("C", None));
    assert_eq!(c.row.fit, Fit::Short);
    assert!(
        foot_choices(
            s,
            library().get("T4").unwrap(),
            &slope,
            &LegOptions::default()
        )
        .unwrap()
        .is_empty()
    );
}
