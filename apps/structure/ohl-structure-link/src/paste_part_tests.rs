// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A part pasted: in its own place nothing changes; elsewhere, turned or
//! mirrored, every cross-section lies where the copied one's image does; to
//! another structure and back it is the same but for its names; nothing is
//! doubled, and what nearly lands is said.

use std::collections::{BTreeMap, BTreeSet};

use ohl_structure_edit::clip::Clip;
use ohl_structures::{LibraryItem, StructureType};

use crate::apply_detail_tests::mirror_body;
use crate::joint_kinds::maps;
use crate::joints::joint_details;
use crate::joints_tests::library;
use crate::paste_part::{PartAsk, Pasted, Placed, copy_part, paste_part};
use ohl_core::geometry::vec3::{add, norm, scale, sub};

const LEVELS: [(f64, f64); 4] = [(0.0, 2.2), (3.0, 1.9), (6.0, 1.6), (8.5, 1.35)];

fn parse(text: &str) -> StructureType {
    StructureType::parse(std::path::Path::new("s.ohls"), text).unwrap()
}

/// The body with its angles turned as Orient angles turns them.
fn body() -> String {
    crate::orient_angles(
        &mirror_body(&LEVELS),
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

/// The members with both ends between two heights.
fn between(t: &StructureType, z0: f64, z1: f64) -> BTreeSet<String> {
    let z: BTreeMap<&str, f64> = t
        .nodes
        .iter()
        .map(|n| (n.id.as_str(), n.point[2].si()))
        .collect();
    t.members
        .iter()
        .filter(|m| {
            m.nodes
                .iter()
                .all(|n| (z0 - 1e-6..=z1 + 1e-6).contains(&z[n.as_str()]))
        })
        .map(|m| m.id.clone())
        .collect()
}

fn copy(text: &str, members: &BTreeSet<String>) -> Clip {
    let c = copy_part(
        &text.parse().unwrap(),
        &parse(text),
        members,
        &BTreeSet::new(),
    )
    .unwrap();
    // (Through the clipboard, as it goes.)
    Clip::read(&c.text()).unwrap()
}

fn paste(text: &str, clip: &Clip, at: &[Placed], details: bool) -> Pasted {
    let (lib, bolts) = (library(), Default::default());
    paste_part(
        text,
        clip,
        at,
        &PartAsk {
            sections: &lib,
            bolts: &bolts,
            dir: None,
            details,
            new_groups: true,
        },
    )
    .unwrap()
}

/// A member: its name, its ends and its bolts.
type Bar = (String, [[f64; 3]; 2], Vec<[f64; 3]>);

/// Each member of `ids`: its two ends and the corners of its cross-section
/// at the middle, m.
fn steel(text: &str, ids: &[String]) -> Vec<Bar> {
    let d = joint_details(text, &library(), &Default::default()).unwrap();
    let t = parse(text);
    let at = |j: &str| {
        t.nodes
            .iter()
            .find(|n| n.id == j)
            .unwrap()
            .point
            .map(|v| v.si())
    };
    ids.iter()
        .map(|id| {
            let m = t.members.iter().find(|m| m.id == *id).unwrap();
            let ends = [at(&m.nodes[0]), at(&m.nodes[1])];
            let a = d
                .joint(&m.nodes[0])
                .unwrap()
                .arrivals
                .iter()
                .find(|a| a.member == *id)
                .unwrap();
            let p = a.profile.as_ref().unwrap();
            let mid = scale(add(ends[0], ends[1]), 0.5);
            let corners = p
                .outline
                .iter()
                .map(|c| add(mid, add(scale(p.axes[1], c[0]), scale(p.axes[2], c[1]))))
                .collect();
            (m.section.clone().unwrap(), ends, corners)
        })
        .collect()
}

/// Every piece of steel of `a`, moved by `to`, is one of `b`.
fn same_steel(a: &[Bar], b: &[Bar], to: &dyn Fn([f64; 3]) -> [f64; 3]) {
    assert_eq!(a.len(), b.len());
    let near = |p: [f64; 3], q: [f64; 3]| norm(sub(p, q)) < 2e-3;
    for (s, ends, corners) in a {
        let ends = ends.map(to);
        let corners: Vec<_> = corners.iter().map(|c| to(*c)).collect();
        let hit = b.iter().any(|(r, e, k)| {
            r == s
                && (near(e[0], ends[0]) && near(e[1], ends[1])
                    || near(e[0], ends[1]) && near(e[1], ends[0]))
                && corners.iter().all(|c| k.iter().any(|q| near(*c, *q)))
        });
        assert!(hit, "{s} {ends:?}: no such steel");
    }
}

#[test]
fn pasted_back_in_its_place_nothing_changes() {
    let text = body();
    let t = parse(&text);
    let clip = copy(&text, &between(&t, 3.0, 6.0));
    let (_, part) = clip.structure().unwrap();
    let [same, ..] = maps();
    let to = part.nodes[0].point.map(|v| v.si());
    let at = Placed::held(&part, same, &part.nodes[0].id, to).unwrap();
    let p = paste(&text, &clip, &[at], true);
    assert!(p.members.is_empty() && p.joints.is_empty(), "{p:?}");
    assert_eq!(p.kept.len(), part.members.len());
    assert_eq!(p.text, text);
}

#[test]
fn every_way_round_the_steel_lies_where_the_map_puts_it() {
    let text = body();
    let t = parse(&text);
    let members = between(&t, 3.0, 6.0);
    let clip = copy(&text, &members);
    let (_, part) = clip.structure().unwrap();
    let own = steel(&text, &members.iter().cloned().collect::<Vec<_>>());
    let (held, to) = (part.nodes[0].clone(), [30.0, 5.0, 2.0]);
    let from = held.point.map(|v| v.si());
    for map in maps() {
        let at = Placed::held(&part, map, &held.id, to).unwrap();
        let p = paste(&text, &clip, &[at], false);
        assert_eq!(p.members.len(), members.len(), "{:?}", p.notes);
        assert_eq!((p.joints.len(), p.on.len()), (8, 0));
        let new = steel(&p.text, &p.members);
        same_steel(&own, &new, &|v| add(to, map.apply(sub(v, from))));
        // No name twice, none of the copied ones used again.
        let t = parse(&p.text);
        let ids: BTreeSet<&str> = t.members.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids.len(), t.members.len());
    }
}

#[test]
fn to_another_structure_and_back_it_is_the_same_but_for_its_names() {
    let text = body();
    let t = parse(&text);
    let members = between(&t, 3.0, 8.5);
    let clip = copy(&text, &members);
    let (_, part) = clip.structure().unwrap();
    let [same, ..] = maps();
    let held = part.nodes[0].clone();
    let from = held.point.map(|v| v.si());
    // Into another one, elsewhere…
    let other = "id = \"X\"\nname = \"x\"\nkind = \"lattice\"\n\n[[node]]\nid = \"N1\"\n\
                 point = [\"9 m\", \"0 m\", \"0 m\"]\n";
    let at = Placed::held(&part, same, &held.id, [9.0, 0.0, 0.0]).unwrap();
    let there = paste(other, &clip, &[at], false);
    assert_eq!(there.on, ["N1"]);
    // … and from it back into the first without those members.
    let mut doc: toml_edit::DocumentMut = text.parse().unwrap();
    doc["member"]
        .as_array_of_tables_mut()
        .unwrap()
        .retain(|m| !members.contains(m["id"].as_str().unwrap()));
    let without = doc.to_string();
    let back = copy(&there.text, &there.members.iter().cloned().collect());
    let (_, part) = back.structure().unwrap();
    let at = Placed::held(&part, same, "N1", from).unwrap();
    let p = paste(&without, &back, &[at], false);
    assert_eq!(p.members.len(), members.len(), "{:?}", p.notes);
    assert!(p.joints.is_empty(), "{:?}", p.joints);
    let own = steel(&text, &members.iter().cloned().collect::<Vec<_>>());
    same_steel(&own, &steel(&p.text, &p.members), &|v| v);
}

#[test]
fn nothing_is_doubled_and_a_near_miss_is_said() {
    let text = body();
    let t = parse(&text);
    // The panel from 3 to 6 m, put on the joints at 8.5 m: narrower there,
    // so only the joint held lands.
    let members = between(&t, 3.0, 6.0);
    let clip = copy(&text, &members);
    let (_, part) = clip.structure().unwrap();
    let [same, ..] = maps();
    let at = Placed::held(&part, same, "J10", {
        let n = t.nodes.iter().find(|n| n.id == "J30").unwrap();
        n.point.map(|v| v.si())
    })
    .unwrap();
    let p = paste(&text, &clip, &[at], false);
    assert_eq!(p.on, ["J30"]);
    // The three other feet of the panel hang free: said.
    let said = p.notes.iter().find(|n| n.contains("joined to nothing"));
    assert_eq!(
        said.map(|n| n.matches('J').count()),
        Some(3),
        "{:?}",
        p.notes
    );
    // One 20 mm beside: not joined, said.
    let n = t.nodes.iter().find(|n| n.id == "J10").unwrap();
    let mut to = n.point.map(|v| v.si());
    to[0] += 0.02;
    let at = Placed::held(&part, same, "J10", to).unwrap();
    let p = paste(&text, &clip, &[at], false);
    assert!(p.on.is_empty());
    assert!(
        p.notes
            .iter()
            .any(|n| n.contains("20 mm from J10 and is not joined")),
        "{:?}",
        p.notes
    );
    // Shifted along the leg's own line, its legs would lie along the ones
    // there: left out, said.
    let up = Placed::held(&part, maps()[0], "J10", {
        let a = n.point.map(|v| v.si());
        let b = t.nodes.iter().find(|n| n.id == "J20").unwrap();
        add(a, scale(sub(b.point.map(|v| v.si()), a), 0.5))
    })
    .unwrap();
    let p = paste(&text, &clip, &[up], false);
    assert!(
        p.notes.iter().any(|n| n.contains("would lie along")),
        "{:?}",
        p.notes
    );
}

/// A joint whose members all came along brings its detail; the copy at its
/// mirrored place gets the mirrored one.
#[test]
fn a_whole_joint_brings_its_detail() {
    let mut text = body();
    let lib = library();
    text = crate::lay_out(
        &text,
        &crate::RunAsk {
            library: &lib,
            bolts: &Default::default(),
            settings: &crate::LayoutSettings {
                bolt: Some(crate::BoltArea::picked(None, 0.016, None)),
                ..Default::default()
            },
            preset_fields: BTreeMap::new(),
            joints: Some(["J10".to_owned()].into()),
            replace_hand: false,
        },
    )
    .unwrap()
    .text;
    let t = parse(&text);
    let count = |t: &StructureType, j: &str| {
        (
            t.connections.iter().filter(|c| c.joint == j).count(),
            t.plates.iter().filter(|p| p.joint == j).count(),
        )
    };
    let given = count(&t, "J10");
    assert!(given.0 > 0);
    let members = between(&t, 0.0, 6.0);
    let clip = copy(&text, &members);
    let (_, part) = clip.structure().unwrap();
    for map in [&maps()[0], &maps()[1]] {
        let at = Placed::held(&part, *map, "J10", [30.0, 0.0, 3.0]).unwrap();
        let p = paste(&text, &clip, &[at], true);
        assert_eq!(p.detailed.len(), 1, "{:?}", p.notes);
        assert_eq!(count(&parse(&p.text), &p.detailed[0]), given);
    }
}
