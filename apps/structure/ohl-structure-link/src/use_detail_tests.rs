// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Use this detail at other joints: one kind of joint across the widths of
//! a tapering body, what a copy keeps and what is worked out again there,
//! and why one does not fit.

use std::collections::{BTreeMap, BTreeSet};

use ohl_sections::SectionLibrary;
use ohl_structures::{LibraryItem, StructureType};

use crate::apply_detail_tests::mirror_body;
use crate::joint_kinds_near::{NEAR_DEG, kinds_near, near_joint};
use crate::joint_layout::{BoltArea, LayoutSettings};
use crate::joints::{JointDetails, joint_details};
use crate::joints_tests::library;
use crate::layout_run::{LayoutRecord, RunAsk, lay_out};
use crate::use_detail::{Use, UseAsk, UsePlan, use_detail, use_detail_plan};
use ohl_core::geometry::vec3::{cross, dot, norm, sub};

/// A tapering body of three panels: its joints J10 to J13 and J20 to J23
/// have the same members arriving, at other widths.
const LEVELS: [(f64, f64); 4] = [(0.0, 2.2), (3.0, 1.9), (6.0, 1.6), (8.5, 1.35)];

fn parse(text: &str) -> StructureType {
    StructureType::parse(std::path::Path::new("s.ohls"), text).unwrap()
}

/// The body with joint J10 laid out by the program.
fn laid() -> String {
    let settings = LayoutSettings {
        bolt: Some(BoltArea::picked(None, 0.016, None)),
        ..Default::default()
    };
    let r = lay_out(
        &mirror_body(&LEVELS),
        &RunAsk {
            library: &library(),
            bolts: &Default::default(),
            settings: &settings,
            preset_fields: BTreeMap::new(),
            joints: Some(["J10".to_owned()].into()),
            replace_hand: false,
        },
    )
    .unwrap();
    assert!(r.joints.iter().any(|j| j.joint == "J10" && j.written));
    r.text
}

/// The body with J10 detailed by hand: its two braces from below and two
/// from above lapped on the leg with one bolt at a given place, a plate
/// with a drawn outline for none.
fn by_hand() -> String {
    let mut s = mirror_body(&LEVELS);
    for (m, along) in [("D10", 90.0), ("E13", 90.0), ("E00", 95.0), ("D03", 95.0)] {
        s.push_str(&format!(
            "\n[[connection]]\nmember = \"{m}\"\njoint = \"J10\"\nonto = \"L10\"\n\
             bolts = {{ count = 1, diameter = \"16 mm\" }}\n\
             bolt_points = [[\"{along} mm\", \"30 mm\"]]\ncut = \"{} mm\"\n",
            along - 32.0
        ));
    }
    s
}

fn plan(text: &str, from: &str, lib: &SectionLibrary, sizes: bool) -> UsePlan {
    use_detail_plan(text, (text, from), &ask(lib, sizes)).unwrap()
}

fn ask(lib: &SectionLibrary, sizes: bool) -> UseAsk<'_> {
    UseAsk {
        sections: lib,
        bolts: Box::leak(Box::default()),
        dir: None,
        limit_deg: NEAR_DEG,
        sizes,
        only: None,
    }
}

fn all(p: &UsePlan) -> BTreeSet<String> {
    p.uses.iter().map(|u| u.joint.clone()).collect()
}

/// How far from the leg's heel, across the leg it is lapped on, each bolt
/// of `member` lies at `joint`, m.
fn across(d: &JointDetails, member: &str, joint: &str) -> Vec<f64> {
    let j = d.joint(joint).unwrap();
    let a = j.arrivals.iter().find(|a| a.member == member).unwrap();
    let leg = a.onto.value.as_ref().unwrap();
    let l = j.arrivals.iter().find(|x| x.member == *leg).unwrap();
    let p = l.profile.as_ref().unwrap();
    let g = p.angle.unwrap();
    let heel: [f64; 3] = std::array::from_fn(|k| {
        j.position[k] + l.offset[k] + p.axes[1][k] * g.heel[0] + p.axes[2][k] * g.heel[1]
    });
    // Off the leg's line, along its flange (perpendicular to the bolt too).
    let along = cross(l.direction, a.bolt_axis);
    a.bolt_points
        .iter()
        .map(|q| dot(sub(*q, heel), along).abs() / norm(along))
        .collect()
}

#[test]
fn the_panels_of_a_tapering_body_are_one_kind_of_joint() {
    let d = joint_details(&mirror_body(&LEVELS), &library(), &Default::default()).unwrap();
    // Moved, mirrored or turned only: one level's four corners.
    assert_eq!(crate::joint_kinds::like_joint(&d, "J10").len(), 3);
    let near = near_joint(&d, "J10", NEAR_DEG, false);
    let ids: Vec<&str> = near.iter().map(|n| n.like.joint.as_str()).collect();
    assert_eq!(ids, ["J11", "J12", "J13", "J20", "J21", "J22", "J23"]);
    for n in &near {
        let level = &n.like.joint[1..2];
        assert_eq!(n.exact, level == "1", "{n:?}");
        assert_eq!(n.off_deg > 0.5, level == "2", "{n:?}");
        assert!(!n.two_ways, "{n:?}");
        assert!(n.sizes.is_empty());
        // Each member with the one in its place: legs with legs, the
        // level's own number apart the same letters.
        for (a, b) in &n.like.pairs {
            assert_eq!(a.starts_with('L'), b.starts_with('L'), "{n:?}");
        }
        assert_eq!(n.like.pairs.len(), 6);
    }
    assert!(near[3].words.contains("steeper"), "{}", near[3].words);
    // A tight limit: the level's own only.
    assert_eq!(near_joint(&d, "J10", 1.0, false).len(), 3);
    // The body's joints in kinds: feet, the two levels between, the top.
    let kinds = kinds_near(&d, NEAR_DEG, false);
    let n: Vec<usize> = kinds.iter().map(|k| k.joints.len()).collect();
    assert_eq!(n, [8, 4, 4], "{kinds:?}");
}

/// The same detail at the other width: every bolt as many and on the same
/// line of the leg, the exact copies the source itself.
#[test]
fn a_detail_by_hand_is_used_at_the_next_width_with_its_bolts_on_the_same_line() {
    let lib = library();
    let text = by_hand();
    let p = plan(&text, "J10", &lib, false);
    assert_eq!(p.uses.len(), 7, "{:?}", p.left);
    for u in &p.uses {
        assert!(u.why_not.is_none(), "{}: {}", u.joint, u.fit_words());
        assert!(u.taken());
        assert_eq!((u.ends, u.near.exact), (4, u.changes.is_empty()), "{u:?}");
    }
    let after = use_detail(&text, (&text, "J10"), &ask(&lib, false), &p, &all(&p)).unwrap();
    let d = joint_details(&after, &lib, &Default::default()).unwrap();
    let t = parse(&after);
    for u in &p.uses {
        for (a, b) in &u.near.like.pairs {
            let (Some(x), y) = (t.connection(a, "J10"), t.connection(b, &u.joint)) else {
                assert!(t.connection(b, &u.joint).is_none());
                continue;
            };
            let y = y.expect("copied");
            assert_eq!(x.bolts, y.bolts);
            assert_eq!(x.bolt_points.len(), y.bolt_points.len());
            for (p, q) in across(&d, a, "J10").iter().zip(across(&d, b, &u.joint)) {
                assert!((p - q).abs() < 6e-4, "{b} at {}: {p} {q}", u.joint);
            }
        }
    }
    // The same twice: nothing that depends on the order of the work.
    assert_eq!(plan(&text, "J10", &lib, false).uses, p.uses);
}

/// A laid-out joint with its plates: each outline there lies in its plate's
/// own plane, with its bolts inside, or it is drawn again and said.
#[test]
fn the_plates_of_a_laid_out_joint_are_laid_in_the_planes_there() {
    let lib = library();
    let text = laid();
    let p = plan(&text, "J10", &lib, false);
    let fits: BTreeSet<String> = p
        .uses
        .iter()
        .filter(|u| u.taken())
        .map(|u| u.joint.clone())
        .collect();
    assert!(
        fits.iter().any(|j| j.starts_with("J2")),
        "{:?}",
        p.uses
            .iter()
            .map(|u| (&u.joint, u.fit_words()))
            .collect::<Vec<_>>()
    );
    let after = use_detail(&text, (&text, "J10"), &ask(&lib, false), &p, &fits).unwrap();
    let d = joint_details(&after, &lib, &Default::default()).unwrap();
    let own = d.joint("J10").unwrap();
    for j in &fits {
        let here = d.joint(j).unwrap();
        assert!(here.clashes.len() <= own.clashes.len(), "{j}");
        assert_eq!(here.plates.len(), own.plates.len(), "{j}");
        for (x, q) in own.plates.iter().zip(&here.plates) {
            assert!(q.notes.len() <= x.notes.len(), "{j}: {:?}", q.notes);
            let n = q.through.unwrap();
            for c in &q.outline {
                let off = dot(sub(*c, q.outline[0]), n) / norm(n);
                assert!(off.abs() < 1e-3, "{j}: a corner {off} m off its plate");
            }
        }
    }
    // Given by hand from here on.
    let rec = LayoutRecord::of(&parse(&after));
    assert_eq!(rec.joints, BTreeSet::from(["J10".to_owned()]));
}

/// A copy that does not fit says why, is not taken by itself, and taken by
/// hand is marked as needing a hand detail.
#[test]
fn a_copy_that_does_not_fit_says_why_and_is_marked_when_taken() {
    let lib = library();
    // Something in the way at J20 only: a member through the bolts' place.
    let mut text = by_hand();
    let d = joint_details(&text, &lib, &Default::default()).unwrap();
    let j = d.joint("J20").unwrap().position;
    text.push_str(&format!(
        "\n[[node]]\nid = \"X1\"\npoint = [\"{} m\", \"{} m\", \"{} m\"]\nsupport = \"fixed\"\n",
        j[0] - 0.02,
        j[1] + 0.05,
        j[2] - 0.3
    ));
    text.push_str(&format!(
        "\n[[node]]\nid = \"X2\"\npoint = [\"{} m\", \"{} m\", \"{} m\"]\nsupport = \"fixed\"\n",
        j[0] - 0.02,
        j[1] + 0.05,
        j[2] + 0.3
    ));
    // (Members of other joints are not looked at: the leg bolted through
    // too near its edge instead, on a narrower leg there.)
    let narrow = narrow_library();
    let text = text.replacen(
        "id = \"L20\"\nnodes = [\"J20\", \"J30\"]\nsection = \"EA-61x7\"",
        "id = \"L20\"\nnodes = [\"J20\", \"J30\"]\nsection = \"EA-41x4\"",
        1,
    );
    assert!(text.contains("EA-41x4"));
    let without = plan(&text, "J10", &narrow, false);
    assert!(!without.uses.iter().any(|u| u.joint == "J20"));
    let p = plan(&text, "J10", &narrow, true);
    let u = p.uses.iter().find(|u| u.joint == "J20").unwrap();
    assert_eq!(
        u.near.sizes,
        [(
            "Equal angle 61 × 7 (invented)".to_owned(),
            "Narrow (invented)".to_owned()
        )]
    );
    let why = u.why_not.as_ref().expect("does not fit");
    assert!(why.contains("mm"), "{why}");
    assert!(!u.taken());
    let after = use_detail(&text, (&text, "J10"), &ask(&narrow, true), &p, &all(&p)).unwrap();
    let rec = LayoutRecord::of(&parse(&after));
    assert_eq!(rec.hand.keys().collect::<Vec<_>>(), ["J20"]);
    assert!(rec.hand["J20"].contains("J10"), "{}", rec.hand["J20"]);
}

/// The example sections with a narrow equal angle beside them.
fn narrow_library() -> SectionLibrary {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let text =
        std::fs::read_to_string(root.join("../../../libraries/sections/example-sections.ohlsec"))
            .unwrap();
    SectionLibrary::parse(&format!(
        "{text}\n[[section]]\nid = \"EA-41x4\"\nname = \"Narrow (invented)\"\nshape = \"equal_angle\"\n\
         h = \"41 mm\"\nt = \"4 mm\"\nr = \"5 mm\"\n"
    ))
    .unwrap()
}

#[test]
fn a_joint_detailed_by_hand_is_listed_and_never_taken_by_itself() {
    let lib = library();
    let mut text = laid();
    text.push_str("\n[[connection]]\nmember = \"D21\"\njoint = \"J21\"\ncut = \"150 mm\"\n");
    let p = plan(&text, "J10", &lib, false);
    let hand: Vec<&str> = p
        .uses
        .iter()
        .filter(|u| u.by_hand)
        .map(|u| u.joint.as_str())
        .collect();
    assert_eq!(hand, ["J21"]);
    assert!(p.uses.iter().filter(|u| u.by_hand).all(|u| !u.taken()));
    // The joint laid out by the program is not one given by hand.
    let back = plan(&text, "J11", &lib, false);
    assert!(back.uses.iter().any(|u| u.joint == "J10" && !u.by_hand));
}

/// From another structure's text: the same detail.
#[test]
fn a_detail_of_another_structure_is_used_the_same() {
    let lib = library();
    let (bare, from) = (mirror_body(&LEVELS), by_hand());
    let p = use_detail_plan(&bare, (&from, "J10"), &ask(&lib, false)).unwrap();
    // (J10 of this one is of the kind too: another structure's joint.)
    assert_eq!(p.uses.len(), 8);
    let after = use_detail(&bare, (&from, "J10"), &ask(&lib, false), &p, &all(&p)).unwrap();
    let here = plan(&from, "J10", &lib, false);
    let own = use_detail(&from, (&from, "J10"), &ask(&lib, false), &here, &all(&here)).unwrap();
    let conns = |s: &str| {
        let mut c: Vec<String> = parse(s)
            .connections
            .iter()
            .map(|c| format!("{c:?}"))
            .collect();
        c.sort();
        c
    };
    assert_eq!(conns(&after), conns(&own));
}

/// A horizontal that lies the other way at one corner: still of the kind,
/// turned as at the joint copied from, its two joints together; and where
/// it is detailed at a joint of another kind, said and marked.
#[test]
fn a_brace_turned_otherwise_is_turned_with_the_copy() {
    let lib = library();
    let base = ring("UA-83x52x6", "z+", "z-y+");
    let d = joint_details(&base, &lib, &Default::default()).unwrap();
    // R2 runs from J12 to J13, both like J10.
    let near = near_joint(&d, "J10", NEAR_DEG, false);
    let turned: Vec<(&str, &str)> = near
        .iter()
        .flat_map(|n| {
            n.turned
                .iter()
                .map(|x| (n.like.joint.as_str(), x.1.as_str()))
        })
        .collect();
    assert_eq!(turned, [("J12", "R2"), ("J13", "R2")], "{near:?}");
    let mut text = base;
    text.push_str(
        "\n[[connection]]\nmember = \"R0\"\njoint = \"J10\"\nonto = \"L10\"\n\
         bolts = { count = 1, diameter = \"16 mm\" }\n\
         bolt_points = [[\"90 mm\", \"50 mm\"]]\ncut = \"58 mm\"\n",
    );
    let p = plan(&text, "J10", &lib, false);
    let said: Vec<String> = p
        .uses
        .iter()
        .map(|u| format!("{}: {} {:?}", u.joint, u.fit_words(), u.asks()))
        .collect();
    assert_eq!(p.uses.len(), 3, "{:?} {said:?}", p.left);
    assert!(
        said.iter()
            .filter(|s| s.contains("turns R2 by 90°"))
            .count()
            == 2,
        "{said:?}"
    );
    // (Its turn was given by hand: asked.)
    assert!(
        p.uses
            .iter()
            .any(|u| u.joint == "J13" && u.turn_asks.is_some() && !u.taken())
    );
    let after = use_detail(&text, (&text, "J10"), &ask(&lib, false), &p, &all(&p)).unwrap();
    let d = joint_details(&after, &lib, &Default::default()).unwrap();
    assert!(
        near_joint(&d, "J10", NEAR_DEG, false)
            .iter()
            .all(|n| n.exact && n.turned.is_empty())
    );
    // Nothing at its other end: turned with the copy, nothing to look at.
    let one = BTreeSet::from(["J12".to_owned()]);
    let first = use_detail(&text, (&text, "J10"), &ask(&lib, false), &p, &one).unwrap();
    assert!(LayoutRecord::of(&parse(&first)).hand.is_empty());
}

/// The brace to be turned is bolted by hand at its other end, by the leg
/// that then no longer lies on the tower's leg: that joint is named, the
/// copy never taken by itself; taken by hand, that joint is marked.
#[test]
fn a_turn_that_spoils_the_joint_at_the_other_end_is_said_and_never_taken() {
    let lib = library();
    let bolted = |m: &str, j: &str, l: &str, leg: &str, gauge: u32| {
        format!(
            "\n[[connection]]\nmember = \"{m}\"\njoint = \"{j}\"\nonto = \"{l}\"\n{leg}\
             bolts = {{ count = 1, diameter = \"16 mm\" }}\n\
             bolt_points = [[\"90 mm\", \"{gauge} mm\"]]\ncut = \"58 mm\"\n"
        )
    };
    let one = BTreeSet::from(["J12".to_owned()]);
    let mut spoilt = 0;
    for leg in ["", "leg = \"short\"\n"] {
        let text = format!(
            "{}{}{}",
            ring("UA-83x52x6", "z+", "z-y+"),
            bolted("R0", "J10", "L10", "", 50),
            bolted("R2", "J13", "L13", leg, 30)
        );
        let p = plan(&text, "J10", &lib, false);
        let u = p.uses.iter().find(|u| u.joint == "J12").unwrap();
        assert!(!u.taken() && u.turn_asks.is_some(), "{u:?}");
        let after = use_detail(&text, (&text, "J10"), &ask(&lib, false), &p, &one).unwrap();
        let rec = LayoutRecord::of(&parse(&after));
        let said = u
            .why_not
            .as_deref()
            .is_some_and(|w| w.contains("the detail at J13 no longer"));
        assert_eq!(
            said,
            rec.hand.contains_key("J13"),
            "{:?} {:?}",
            u.why_not,
            rec.hand
        );
        spoilt += usize::from(said);
    }
    assert_eq!(spoilt, 1);
}

/// Four legs with a ring of horizontals R0 to R3 at 3 m, its corners each
/// other's image: one leg inwards, the other `legs`; R2's `odd`, by hand.
fn ring(section: &str, legs: &str, odd: &str) -> String {
    use std::fmt::Write;
    let mut s = String::from("id = \"R\"\nname = \"r\"\nkind = \"lattice\"\n");
    let corners = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
    for (i, z) in [0.0, 3.0, 6.0].iter().enumerate() {
        for (c, (x, y)) in corners.iter().enumerate() {
            let _ = write!(
                s,
                "\n[[node]]\nid = \"J{i}{c}\"\npoint = [\"{x} m\", \"{y} m\", \"{z} m\"]\n{}",
                if i == 0 { "support = \"fixed\"\n" } else { "" }
            );
        }
    }
    let mut member = |id: String, a: String, b: String, class: &str, turn: &str| {
        let section = if class == "leg" { "EA-61x7" } else { section };
        let _ = write!(
            s,
            "\n[[member]]\nid = \"{id}\"\nnodes = [\"{a}\", \"{b}\"]\nsection = \"{section}\"\n\
             kind = \"frame\"\ndesign = {{ class = \"{class}\" }}\n{turn}"
        );
    };
    let signs = [("x-", "y-"), ("x+", "y-"), ("x+", "y+"), ("x-", "y+")];
    for i in 0..2 {
        for (c, (x, y)) in signs.iter().enumerate() {
            member(
                format!("L{i}{c}"),
                format!("J{i}{c}"),
                format!("J{}{c}", i + 1),
                "leg",
                &format!("orientation = \"{x}{y}\"\n"),
            );
        }
    }
    // Each with one leg inwards and one up or down, but R2.
    for (c, inwards) in ["y-", "x+", "y+", "x-"].iter().enumerate() {
        member(
            format!("R{c}"),
            format!("J1{c}"),
            format!("J1{}", (c + 1) % 4),
            "bracing",
            &if c == 2 {
                format!("orientation = \"{odd}\"\n")
            } else {
                format!("orientation = \"{inwards}{legs}\"\n")
            },
        );
    }
    s
}

/// A horizontal that lies upside down at the corner copied to: its leg on
/// the tower's leg takes the bolt as it lies, so it is not turned.
#[test]
fn a_member_that_takes_the_detail_as_it_lies_is_not_turned() {
    let lib = library();
    let mut text = ring("EA-61x7", "z-", "y+z+");
    text.push_str(
        "\n[[connection]]\nmember = \"R0\"\njoint = \"J10\"\nonto = \"L10\"\n\
         bolts = { count = 1, diameter = \"16 mm\" }\n\
         bolt_points = [[\"90 mm\", \"30 mm\"]]\ncut = \"58 mm\"\n",
    );
    let p = plan(&text, "J10", &lib, false);
    let of_r2: Vec<&Use> = p
        .uses
        .iter()
        .filter(|u| u.near.turned.iter().any(|x| x.1 == "R2"))
        .collect();
    assert_eq!(of_r2.len(), 2, "{p:?}");
    for u in &of_r2 {
        assert!(u.taken(), "{u:?}");
        assert!(
            u.fit_words().contains("R2 left as it lies here"),
            "{}",
            u.fit_words()
        );
    }
    let after = use_detail(&text, (&text, "J10"), &ask(&lib, false), &p, &all(&p)).unwrap();
    let r2 = |t: &str| {
        let t = parse(t);
        t.members.iter().find(|m| m.id == "R2").unwrap().clone()
    };
    assert_eq!(r2(&text), r2(&after));
}

/// A joint the layout detailed already is of the kind and listed, but not
/// taken by itself: its own detail would be replaced, which is said; one
/// without a detail is taken.
#[test]
fn a_joint_laid_out_already_is_listed_but_not_taken() {
    let lib = library();
    let settings = LayoutSettings {
        bolt: Some(BoltArea::picked(None, 0.016, None)),
        ..Default::default()
    };
    let text = lay_out(
        &mirror_body(&LEVELS),
        &RunAsk {
            library: &lib,
            bolts: &Default::default(),
            settings: &settings,
            preset_fields: BTreeMap::new(),
            joints: Some(["J10".to_owned(), "J11".to_owned()].into()),
            replace_hand: false,
        },
    )
    .unwrap()
    .text;
    let p = plan(&text, "J10", &lib, false);
    let u = |j: &str| p.uses.iter().find(|u| u.joint == j).expect(j).clone();
    let laid = u("J11");
    assert!(laid.laid_out && !laid.by_hand && laid.replaces() && !laid.own_tick());
    assert!(!laid.taken(), "{laid:?}");
    if laid.why_not.is_none() {
        assert_eq!(
            laid.asks(),
            Some("has its own detail (laid out): replaced if ticked")
        );
    }
    let bare = u("J12");
    assert!(!bare.laid_out && !bare.by_hand);
    assert_eq!(bare.taken(), bare.why_not.is_none() && !bare.near.two_ways);
}
