// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Use this detail at other joints, at those that are the joint moved,
//! mirrored or turned: a laid-out joint and
//! a hand detail copied, turned, onto the joints of its kind.

use std::collections::{BTreeMap, BTreeSet};

use ohl_structures::{LibraryItem, StructureType};

use crate::joint_layout::{BoltArea, LayoutSettings};
use crate::joints::joint_details;
use crate::joints_tests::library;
use crate::layout_run::{LayoutRecord, RunAsk, lay_out};
use crate::use_detail::{UseAsk, use_detail, use_detail_plan};

/// The invented body of the J4 tests, oriented.
fn body() -> String {
    let text = crate::orient_tests::body(&[(0.0, 2.0, 2.0), (3.0, 1.8, 1.8), (6.0, 1.6, 1.6)], &[]);
    crate::orient_angles(
        &text,
        &library(),
        &crate::OrientAsk {
            members: None,
            replace_hand: true,
            ..Default::default()
        },
    )
    .unwrap()
    .text
}

/// What copying a joint's detail gave.
struct Copied {
    text: String,
    applied: Vec<Applied>,
    left: Vec<(String, String)>,
}

struct Applied {
    joint: String,
    how: String,
}

/// Joint `joint`'s detail used at the joints that are its images (only those
/// of `only` when given) and take it as it is, also over a detail by hand.
fn apply_detail(
    text: &str,
    library: &ohl_sections::SectionLibrary,
    bolts: &ohl_structures::bolts::BoltLibrary,
    joint: &str,
    only: Option<&BTreeSet<String>>,
) -> Result<Copied, String> {
    let ask = UseAsk {
        sections: library,
        bolts,
        dir: None,
        limit_deg: 0.5,
        sizes: false,
        only: None,
    };
    let plan = use_detail_plan(text, (text, joint), &ask)?;
    let asked = |j: &str| only.is_none_or(|o| o.contains(j));
    let (mut at, mut left, mut applied) = (BTreeSet::new(), plan.left.clone(), Vec::new());
    for u in plan.uses.iter().filter(|u| u.near.exact && asked(&u.joint)) {
        if let Some(why) = &u.why_not {
            left.push((u.joint.clone(), why.clone()));
            continue;
        }
        assert!(u.changes.is_empty(), "{:?}", u.changes);
        at.insert(u.joint.clone());
        applied.push(Applied {
            joint: u.joint.clone(),
            how: u.near.like.map.name.to_owned(),
        });
    }
    Ok(Copied {
        text: use_detail(text, (text, joint), &ask, &plan, &at)?,
        applied,
        left,
    })
}

fn parse(text: &str) -> StructureType {
    StructureType::parse(std::path::Path::new("s.ohls"), text).unwrap()
}

#[test]
fn a_laid_out_joint_is_applied_turned_to_the_joints_like_it() {
    let lib = library();
    let bolts = Default::default();
    let s = LayoutSettings {
        bolt: Some(BoltArea::picked(None, 0.016, None)),
        ..Default::default()
    };
    // Only J10 laid out.
    let r = lay_out(
        &body(),
        &RunAsk {
            library: &lib,
            bolts: &bolts,
            settings: &s,
            preset_fields: BTreeMap::new(),
            joints: Some(["J10".to_owned()].into()),
            replace_hand: false,
        },
    )
    .unwrap();
    let laid = r.joints.iter().find(|j| j.joint == "J10").unwrap();
    assert!(laid.written, "{:?}", laid.hand);
    let a = apply_detail(&r.text, &lib, &bolts, "J10", None).unwrap();
    let to: Vec<&str> = a.applied.iter().map(|x| x.joint.as_str()).collect();
    assert_eq!(to, ["J11", "J12", "J13"], "{:?}", a.left);
    assert!(a.applied.iter().all(|x| x.how.starts_with("turned")));
    let t = parse(&a.text);
    // Each end as at J10, said with its own members: D10's cut is D12's.
    let cut = |m: &str, j: &str| t.connection(m, j).and_then(|c| c.cut).map(|c| c.si());
    assert!(cut("D10", "J10").is_some());
    assert_eq!(cut("D10", "J10"), cut("D12", "J12"));
    // Its plates copied and placed there (none at J12 before).
    let plates = |j: &str| t.plates.iter().filter(|p| p.joint == j).count();
    assert_eq!(plates("J12"), plates("J10"));
    for p in t.plates.iter().filter(|p| p.joint == "J12") {
        let c = t
            .connections
            .iter()
            .filter(|c| c.onto.as_deref() == Some(p.id.as_str()))
            .count();
        assert!(c > 0, "plate {} with nothing on it", p.id);
    }
    // The copy counts as given by hand: nothing of J12 is marked as the
    // layout's own, J10 stays laid out.
    let rec = LayoutRecord::of(&t);
    assert!(rec.joints.contains("J10") && !rec.joints.contains("J12"));
    // (Only how an end or a plate lies, which the drawing reads.)
    let lies =
        |f: &std::collections::BTreeSet<String>| f.iter().all(|x| crate::layout_run::drawn_only(x));
    assert!(rec.ends.iter().all(|((_, j), f)| j != "J12" || lies(f)));
    assert!(rec.made.values().all(|(j, f)| j != "J12" || lies(f)));
    // An edit there (a member's section) and a run of the whole structure
    // leave it as copied.
    let of = |t: &StructureType, j: &str| {
        (
            t.connections
                .iter()
                .filter(|c| c.joint == j)
                .cloned()
                .collect::<Vec<_>>(),
            t.plates
                .iter()
                .filter(|p| p.joint == j)
                .cloned()
                .collect::<Vec<_>>(),
        )
    };
    let k = a.text.find("id = \"D12\"").unwrap();
    let edited = format!(
        "{}{}",
        &a.text[..k],
        a.text[k..].replacen("EA-61x7", "UA-83x52x6", 1)
    );
    assert_ne!(edited, a.text);
    let run = lay_out(
        &a.text,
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
    let after = parse(&run.text);
    for j in ["J11", "J12", "J13"] {
        assert_eq!(of(&after, j), of(&t, j), "a run changed the copy at {j}");
    }
    // Bolts nobody chose yet are still so; a plate's own among them.
    assert_eq!(
        rec.provisional.iter().filter(|x| x.1 == "J12").count(),
        rec.provisional.iter().filter(|x| x.1 == "J10").count()
    );
    if let Some(f) = crate::layout_run::follow(&a.text, &edited, &lib, &bolts, &[]) {
        assert!(!f.again.contains(&"J12".to_owned()), "{:?}", f.again);
        assert_eq!(of(&parse(&f.text), "J12"), of(&t, "J12"));
    }
    // Nothing runs into anything there that did not at J10.
    let d = joint_details(&a.text, &lib, &bolts).unwrap();
    let n = |j: &str| d.joint(j).unwrap().clashes.len();
    for j in ["J11", "J12", "J13"] {
        assert!(n(j) <= n("J10"), "{j}: {:?}", d.joint(j).unwrap().clashes);
    }
    // Applied again: the same file.
    let again = apply_detail(&a.text, &lib, &bolts, "J10", None).unwrap();
    assert_eq!(parse(&again.text).connections, t.connections);
}

#[test]
fn a_hand_detail_is_applied_too_and_only_where_asked() {
    let lib = library();
    let bolts = Default::default();
    let text = format!(
        "{}\n[[connection]]\nmember = \"D10\"\njoint = \"J10\"\ncut = \"150 mm\"\nface = \"outside\"\n",
        body()
    );
    let only = ["J13".to_owned()].into();
    let a = apply_detail(&text, &lib, &bolts, "J10", Some(&only)).unwrap();
    assert_eq!(a.applied.len(), 1, "{:?}", a.left);
    let t = parse(&a.text);
    let c = t.connection("D13", "J13").expect("copied");
    assert_eq!(c.cut.map(|x| (x.si() * 1000.0).round()), Some(150.0));
    assert!(t.connection("D11", "J11").is_none());
    // Nothing like it: nothing changes.
    let none = apply_detail(&text, &lib, &bolts, "J20", Some(&only)).unwrap();
    assert!(none.applied.is_empty());
    assert_eq!(none.text, text);
}

/// Every name a copied detail holds is one at the joint it lands on (R1,
/// 2026-12-21): the bolt shared and the end stacked on (`shares_bolt`,
/// `stacked_on`), a plate's `on`, `held_by` and `paired` too — before, they
/// went on naming the source joint's members and plates, and the reader
/// dropped them there with a note.
#[test]
fn every_name_of_a_copied_detail_is_the_new_joints() {
    let lib = library();
    let bolts = Default::default();
    let detail = r#"
[[plate]]
id = "G1"
joint = "J10"
thickness = "8 mm"
on = "L10"
held_by = "D10"

[[plate]]
id = "G2"
joint = "J10"
thickness = "8 mm"
[plate.paired]
plate = "G1"
member = "D10"

[[connection]]
member = "D10"
joint = "J10"
onto = "G1"
bolts = { count = 1, diameter = "16 mm" }

[[connection]]
member = "H10"
joint = "J10"
onto = "L10"
shares_bolt = "D03"
bolts = { count = 1, diameter = "16 mm" }

[[connection]]
member = "D03"
joint = "J10"
onto = "L10"
shares_bolt = "H10"
bolts = { count = 1, diameter = "16 mm" }

[[connection]]
member = "H13"
joint = "J10"
onto = "L10"
stacked_on = "D03"
bolts = { count = 1, diameter = "16 mm" }
"#;
    let text = body().replacen("name = \"b\"", "name = \"b\"\nversion = 35", 1) + detail;
    let only = ["J12".to_owned()].into();
    let a = apply_detail(&text, &lib, &bolts, "J10", Some(&only)).unwrap();
    assert_eq!(a.applied.len(), 1, "{:?}", a.left);
    let t = parse(&a.text);
    let c = |m: &str| t.connection(m, "J12").expect(m);
    assert_eq!(c("H12").shares_bolt.as_deref(), Some("D01"));
    assert_eq!(c("D01").shares_bolt.as_deref(), Some("H12"));
    assert_eq!(c("H11").stacked_on.as_deref(), Some("D01"));
    let first = c("D12").onto.clone().unwrap();
    let p = t.plates.iter().find(|p| p.id == first).unwrap();
    assert_eq!(p.on.as_deref(), Some("L12"));
    assert_eq!(p.held_by.as_deref(), Some("D12"));
    let q = t
        .plates
        .iter()
        .find(|p| p.joint == "J12" && p.id != first)
        .unwrap();
    let paired = q.paired.as_ref().unwrap();
    assert_eq!(
        (paired.plate.as_str(), paired.member.as_str()),
        (first.as_str(), "D12")
    );
    // Nothing said to be dropped at J12 that is not at J10 too.
    let said = |j: &str| {
        t.connection_notes()
            .iter()
            .filter(|n| n.contains(j))
            .count()
    };
    assert_eq!(said("J12"), said("J10"), "{:?}", t.connection_notes());
}

/// An invented body with X bracing on its four faces, which its own mirror
/// planes carry onto itself, one level of joints (z, half width) per row;
/// its angles oriented.
pub(crate) fn mirror_body(levels: &[(f64, f64)]) -> String {
    use std::fmt::Write;
    let mut s = String::from("id = \"B\"\nname = \"b\"\nkind = \"lattice\"\n");
    let corners = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
    for (i, (z, h)) in levels.iter().enumerate() {
        for (c, (sx, sy)) in corners.iter().enumerate() {
            let _ = write!(
                s,
                "\n[[node]]\nid = \"J{i}{c}\"\npoint = [\"{} m\", \"{} m\", \"{z} m\"]\n{}",
                sx * h,
                sy * h,
                if i == 0 { "support = \"fixed\"\n" } else { "" }
            );
        }
    }
    let mut member = |id: String, a: String, b: String, class: &str| {
        let _ = write!(
            s,
            "\n[[member]]\nid = \"{id}\"\nnodes = [\"{a}\", \"{b}\"]\nsection = \"EA-61x7\"\n\
             kind = \"frame\"\ndesign = {{ class = \"{class}\" }}\n"
        );
    };
    for i in 0..levels.len() - 1 {
        for c in 0..4 {
            let n = (c + 1) % 4;
            member(
                format!("L{i}{c}"),
                format!("J{i}{c}"),
                format!("J{}{c}", i + 1),
                "leg",
            );
            for (k, from, to) in [("D", c, n), ("E", n, c)] {
                member(
                    format!("{k}{i}{c}"),
                    format!("J{i}{from}"),
                    format!("J{}{to}", i + 1),
                    "bracing",
                );
            }
        }
    }
    crate::orient_angles(
        &s,
        &library(),
        &crate::OrientAsk {
            members: None,
            replace_hand: true,
            ..Default::default()
        },
    )
    .unwrap()
    .text
}

/// The copy at every joint like it is the source's mirror or turn: each
/// bolt of each end where the map puts the source's (within 1 mm), and
/// each plate's outline — with the legs named by hand and a plate held on
/// a named leg, which an equal angle's mirror carries onto the other one
/// (before, the name was copied: the bolts on the wrong leg).
#[test]
fn the_copy_at_a_mirror_joint_is_the_mirror_of_the_source() {
    let lib = library();
    let bolts = Default::default();
    let base = mirror_body(&[(0.0, 2.0), (3.0, 1.8), (6.0, 1.6)]);
    let d = joint_details(&base, &lib, &bolts).unwrap();
    let mirrored: Vec<_> = crate::joint_kinds::like_joint(&d, "J10")
        .into_iter()
        .filter(|l| l.map.mirrors)
        .collect();
    assert!(!mirrored.is_empty(), "no mirror joint of J10 in the body");
    for (leg, hold) in [("long", "short"), ("short", "long")] {
        let mut text = base.replacen("name = \"b\"", "name = \"b\"\nversion = 20", 1);
        text.push_str(&format!(
            "\n[[plate]]\nid = \"G1\"\njoint = \"J10\"\nthickness = \"8 mm\"\n\
             leg_bolts = {{ member = \"L10\", leg = \"{hold}\", bolts = {{ count = 1, diameter = \"16 mm\" }}, \
             bolt_points = [[\"40 mm\", \"35 mm\"]] }}\n"
        ));
        for m in ["D10", "E13"] {
            text.push_str(&format!(
                "\n[[connection]]\nmember = \"{m}\"\njoint = \"J10\"\nonto = \"L10\"\nleg = \"{leg}\"\n\
                 bolts = {{ count = 1, diameter = \"16 mm\" }}\nend_distance = \"30 mm\"\n"
            ));
        }
        let a = apply_detail(&text, &lib, &bolts, "J10", None).unwrap();
        let after = joint_details(&a.text, &lib, &bolts).unwrap();
        let source = after.joint("J10").unwrap();
        let near = |p: &[f64; 3], q: &[f64; 3]| {
            ohl_core::geometry::vec3::norm(ohl_core::geometry::vec3::sub(*p, *q)) < 1e-3
        };
        let mut compared = 0;
        for l in &mirrored {
            assert!(
                a.applied.iter().any(|x| x.joint == l.joint),
                "{}: {:?}",
                l.joint,
                a.left
            );
            let here = after.joint(&l.joint).unwrap();
            for x in &source.arrivals {
                let y = here
                    .arrivals
                    .iter()
                    .find(|y| Some(y.member.as_str()) == l.member(&x.member))
                    .unwrap();
                assert_eq!(x.bolt_points.len(), y.bolt_points.len());
                for p in &x.bolt_points {
                    assert!(
                        y.bolt_points.iter().any(|q| near(&l.point(*p), q)),
                        "{} at {}: its bolt is not {}'s mirrored ({leg})",
                        y.member,
                        l.joint,
                        x.member
                    );
                    compared += 1;
                }
            }
            let hold = |j: &crate::joints::JointDetail| {
                j.plates
                    .iter()
                    .flat_map(|p| p.leg_bolts.iter().flat_map(|b| b.bolt_points.clone()))
                    .collect::<Vec<_>>()
            };
            let (mine, theirs) = (hold(source), hold(here));
            assert_eq!(mine.len(), 1);
            assert!(
                near(&l.point(mine[0]), &theirs[0]),
                "the plate's holding bolt at {} ({hold:?}, {:?} for {:?})",
                l.joint,
                theirs[0],
                l.point(mine[0]),
                hold = hold(here)
            );
        }
        assert!(compared >= 2 * mirrored.len(), "{compared}");
    }
}

/// A bolt where two runs cross is copied with the joint (before, silently
/// left out), said with the members there; one already there is replaced.
#[test]
fn a_crossing_bolt_is_copied_with_the_joint() {
    let lib = library();
    let bolts = Default::default();
    // Two runs crossing in the middle, twice, 5 m apart.
    let mut text = String::from("id = \"X\"\nname = \"x\"\nkind = \"lattice\"\nversion = 39\n");
    for (k, y) in [(0, 0.0), (1, 5.0)] {
        for (n, x, z) in [
            ("C", 0.0, 2.0),
            ("W", -2.0, 0.0),
            ("E", 2.0, 4.0),
            ("N", -2.0, 4.0),
            ("S", 2.0, 0.0),
        ] {
            text.push_str(&format!(
                "\n[[node]]\nid = \"{n}{k}\"\npoint = [\"{x} m\", \"{y} m\", \"{z} m\"]\n"
            ));
        }
        for (m, a, b) in [
            ("A", "W", "C"),
            ("B", "C", "E"),
            ("P", "N", "C"),
            ("Q", "C", "S"),
        ] {
            text.push_str(&format!(
                "\n[[member]]\nid = \"{m}{k}\"\nnodes = [\"{a}{k}\", \"{b}{k}\"]\nsection = \"EA-61x7\"\n\
                 kind = \"frame\"\ndesign = {{ class = \"bracing\" }}\n"
            ));
        }
    }
    for (m, o) in [("A0", "B0"), ("P0", "Q0")] {
        text.push_str(&format!(
            "\n[[connection]]\nmember = \"{m}\"\njoint = \"C0\"\nkind = \"continuous\"\nonto = \"{o}\"\n"
        ));
    }
    text.push_str(
        "\n[[crossing]]\njoint = \"C0\"\nmembers = [\"A0\", \"P0\"]\n\
         bolts = { count = 1, diameter = \"16 mm\" }\n",
    );
    let a = apply_detail(&text, &lib, &bolts, "C0", None).unwrap();
    assert_eq!(a.applied.len(), 1, "{:?}", a.left);
    let t = parse(&a.text);
    let here: Vec<_> = t.crossings.iter().filter(|c| c.joint == "C1").collect();
    assert_eq!(here.len(), 1);
    let known = |m: &String| m.ends_with('1');
    assert!(here[0].members.len() == 2 && here[0].members.iter().all(known));
    assert!(
        t.connection_notes().is_empty(),
        "{:?}",
        t.connection_notes()
    );
    // Again: replaced, not a second one.
    let again = apply_detail(&a.text, &lib, &bolts, "C0", None).unwrap();
    assert_eq!(parse(&again.text).crossings.len(), 2);
}
