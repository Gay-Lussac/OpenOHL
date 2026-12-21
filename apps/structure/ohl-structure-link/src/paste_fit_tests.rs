// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A copied panel stretched: onto a narrower panel all eight corners land;
//! above the last one its legs run on straight; the bracing there makes room
//! for it; an arm
//! goes onto legs of another width with its tip where it was.

use std::collections::BTreeSet;

use ohl_structures::{LibraryItem, StructureType};

use crate::apply_detail_tests::mirror_body;
use crate::joint_kinds::maps;
use crate::joints_tests::library;
use crate::make_room::make_room;
use crate::paste_arm::{Reach, fitted_arm};
use crate::paste_fit::fitted;
use crate::paste_part::{PartAsk, Pasted, Placed, copy_part, paste_part};

const LEVELS: [(f64, f64); 4] = [(0.0, 2.2), (3.0, 1.9), (6.0, 1.6), (8.5, 1.35)];

fn parse(text: &str) -> StructureType {
    StructureType::parse(std::path::Path::new("s.ohls"), text).unwrap()
}

/// The members of the panel standing on level `i`.
fn panel(i: usize) -> BTreeSet<String> {
    ["L", "D", "E"]
        .iter()
        .flat_map(|k| (0..4).map(move |c| format!("{k}{i}{c}")))
        .collect()
}

/// `text` without the braces of panel `i`.
fn bare(text: &str, i: usize) -> String {
    let mut doc: toml_edit::DocumentMut = text.parse().unwrap();
    doc["member"].as_array_of_tables_mut().unwrap().retain(|m| {
        let id = m["id"].as_str().unwrap();
        id.starts_with('L') || !panel(i).contains(id)
    });
    doc.to_string()
}

fn paste(text: &str, clip: &ohl_structure_edit::clip::Clip, at: Placed) -> Pasted {
    let (sections, bolts) = (library(), Default::default());
    let ask = PartAsk {
        sections: &sections,
        bolts: &bolts,
        dir: None,
        details: false,
        new_groups: true,
    };
    paste_part(text, clip, &[at], &ask).unwrap()
}

#[test]
fn a_panel_is_stretched_between_the_legs_where_it_goes() {
    let text = mirror_body(&LEVELS);
    let clip = copy_part(
        &text.parse().unwrap(),
        &parse(&text),
        &panel(0),
        &BTreeSet::new(),
    )
    .unwrap();
    let (_, part) = clip.structure().unwrap();
    // Onto the panel from 3 to 6 m, its braces taken out: they come back.
    let there = bare(&text, 1);
    for map in [&maps()[0], &maps()[4], &maps()[1]] {
        let f = fitted(&part, map, &parse(&there), "J12").unwrap();
        assert!(
            f.words.contains("width 3.80 m instead of 4.40 m"),
            "{}",
            f.words
        );
        let p = paste(&there, &clip, f.at);
        assert_eq!((p.on.len(), p.joints.len()), (8, 0), "{:?}", p.notes);
        assert_eq!((p.kept.len(), p.members.len()), (4, 8), "{:?}", p.notes);
    }
    // Onto the top: the legs run on straight, 3 m more.
    let f = fitted(&part, &maps()[0], &parse(&text), "J31").unwrap();
    let p = paste(&text, &clip, f.at);
    assert_eq!((p.on.len(), p.joints.len(), p.members.len()), (4, 4, 12));
    let t = parse(&p.text);
    let n = t.nodes.iter().find(|n| n.id == p.joints[0]).unwrap();
    assert!((n.point[2].si() - 11.5).abs() < 1e-6);
    // (0.10 m narrower a metre up, on each side.)
    assert!((n.point[0].si().abs() - 1.05).abs() < 1e-3, "{:?}", n.point);
    // An arm or a face is no panel; a joint between levels no place for one.
    let face = copy_part(
        &text.parse().unwrap(),
        &parse(&text),
        &["L00", "D00", "L01"].map(str::to_owned).into(),
        &BTreeSet::new(),
    )
    .unwrap();
    let (_, face) = face.structure().unwrap();
    assert!(fitted(&face, &maps()[0], &parse(&text), "J12").is_none());
}

/// The bracing there makes room: taken out with what only it used; one a
/// generator made becomes ordinary first, all in one text.
#[test]
fn the_bracing_there_makes_room() {
    let text = mirror_body(&LEVELS);
    let clip = copy_part(
        &text.parse().unwrap(),
        &parse(&text),
        &panel(0),
        &BTreeSet::new(),
    )
    .unwrap();
    let (_, part) = clip.structure().unwrap();
    let mut text = text;
    for i in 0..4 {
        let d = format!("id = \"D1{i}\"");
        text = text.replace(&d, &format!("{d}\nmade_by = \"body\""));
    }
    text.push_str(
        "[[generator]]\nid = \"body\"\nkind = \"panels\"\nfeet = \"4.4 m\"\nwaist = \"2.7 m\"\n\
         panel = [{ top = \"8.5 m\", bracing = \"x\" }]\n",
    );
    let f = fitted(&part, &maps()[0], &parse(&text), "J12").unwrap();
    assert_eq!(f.made_by, ["body"]);
    assert_eq!(f.there.len(), 8, "{:?}", f.there);
    let room = make_room(&text, &f, true, true).unwrap();
    assert!(room.words[0].contains("as a whole"), "{:?}", room.words);
    assert!(room.words[1].contains("8 bracing member(s)"));
    let t = parse(&room.text);
    assert!(!room.text.contains("kind = \"panels\""));
    assert!(t.members.iter().all(|m| m.made_by.is_none()));
    let p = paste(&room.text, &clip, f.at.clone());
    let after = parse(&p.text);
    // As many as there were: eight braces for eight.
    assert_eq!(after.members.len(), parse(&text).members.len());
    assert_eq!(room.loose(&after), Vec::<String>::new());
    // Kept, the pasted ones that are the same are not doubled.
    let room = make_room(&text, &f, true, false).unwrap();
    assert_eq!(paste(&room.text, &clip, f.at).members.len(), 0);
}

/// What was worked out for the bracing that goes is named: a joint detail,
/// and what was typed at each (here they all give a `design`).
#[test]
fn what_goes_with_the_bracing_is_named() {
    let text = mirror_body(&LEVELS);
    let clip = copy_part(
        &text.parse().unwrap(),
        &parse(&text),
        &panel(0),
        &BTreeSet::new(),
    )
    .unwrap();
    let (_, part) = clip.structure().unwrap();
    let mut doc: toml_edit::DocumentMut = text.parse().unwrap();
    let rows = doc["member"].as_array_of_tables_mut().unwrap();
    for m in rows.iter_mut() {
        match m["id"].as_str().unwrap() {
            "D10" => m["k"] = toml_edit::value(0.8),
            // (A leg stays: nothing of it is named.)
            "L10" => m["k"] = toml_edit::value(0.9),
            _ => {}
        }
    }
    let at = parse(&doc.to_string())
        .members
        .iter()
        .find(|m| m.id == "D11")
        .unwrap()
        .nodes[0]
        .clone();
    let text = format!("{doc}[[connection]]\nmember = \"D11\"\njoint = \"{at}\"\n");
    let f = fitted(&part, &maps()[0], &parse(&text), "J12").unwrap();
    let words = make_room(&text, &f, false, true).unwrap().words;
    let said = |a: &str, b: &str| words.iter().any(|w| w.contains(a) && w.contains(b));
    assert!(said("1 of them have a joint detail", "D11"), "{words:?}");
    assert!(
        said("8 of them have values set by hand", "D10 (design, k)"),
        "{words:?}"
    );
    assert!(said(
        "values set by hand",
        &format!("D11 (design, connection at {at})")
    ));
    assert!(!words.iter().any(|w| w.contains("L10")), "{words:?}");
}

/// An arm of four chords, a joint half-way on each, on the panel from 3 to 6 m
/// out to 6 m: onto the panel above, narrower. All four roots land, the tip is
/// as far from the axis or from the face, the chords stay straight.
#[test]
fn an_arm_goes_onto_legs_of_another_width() {
    use ohl_core::geometry::vec3::{cross, dist, norm, sub};
    let mut text = mirror_body(&LEVELS);
    let at = |t: &StructureType, j: &str| {
        let n = t.nodes.iter().find(|n| n.id == j).unwrap();
        n.point.map(|v| v.si())
    };
    let t = parse(&text);
    // The joints of the legs right of the line, at 3 and at 6 m.
    let mut roots: Vec<String> = Vec::new();
    for z in [3.0, 6.0] {
        for y in [-1.0, 1.0] {
            let n = t.nodes.iter().find(|n| {
                let p = n.point.map(|v| v.si());
                p[0] > 0.0 && p[1] * y > 0.0 && (p[2] - z).abs() < 1e-6
            });
            roots.push(n.unwrap().id.clone());
        }
    }
    let tip = [6.0, 0.0, 3.2];
    let mut ids = BTreeSet::new();
    let mut rows = String::new();
    let node = |id: &str, p: [f64; 3]| {
        format!(
            "[[node]]\nid = \"{id}\"\npoint = [\"{} m\", \"{} m\", \"{} m\"]\n",
            p[0], p[1], p[2]
        )
    };
    rows.push_str(&node("TIP", tip));
    for (k, r) in roots.iter().enumerate() {
        let p = at(&t, r);
        rows.push_str(&node(
            &format!("HALF{k}"),
            [0, 1, 2].map(|i| (p[i] + tip[i]) / 2.0),
        ));
        for (n, a, b) in [
            (format!("A{k}"), r.clone(), format!("HALF{k}")),
            (format!("B{k}"), format!("HALF{k}"), "TIP".to_owned()),
        ] {
            rows.push_str(&format!(
                "[[member]]\nid = \"{n}\"\nnodes = [\"{a}\", \"{b}\"]\nsection = \"EA-61x7\"\n"
            ));
            ids.insert(n);
        }
    }
    text.push_str(&rows);
    let t = parse(&text);
    let clip = copy_part(&text.parse().unwrap(), &t, &ids, &BTreeSet::new()).unwrap();
    let (_, part) = clip.structure().unwrap();
    assert_eq!(clip.open.len(), 4);
    assert!(fitted(&part, &maps()[0], &t, "J20").is_none());
    let fit = |map: usize, onto: &str, reach| {
        fitted_arm(&part, &clip.open, &maps()[map], &t, onto, reach).unwrap()
    };
    // Back onto its own place: nothing moves.
    let f = fit(0, "J10", Reach::Axis).unwrap();
    for n in &part.nodes {
        assert!(dist(f.at.at[&n.id], at(&part, &n.id)) < 1e-9, "{}", n.id);
    }
    for (reach, x) in [(Reach::Axis, 6.0), (Reach::Face, 6.0 - 0.3)] {
        let f = fit(0, "J20", reach).unwrap();
        assert!(dist(f.at.at["TIP"], [x, 0.0, 6.2]) < 1e-9, "{:?}", f.at.at);
        let r = f.reaches.unwrap();
        assert!((r.axis[1] - 4.4).abs() < 1e-9 && (r.face[1] - 4.1).abs() < 1e-9);
        let p = paste(&text, &clip, f.at);
        assert_eq!((p.on.len(), p.joints.len()), (4, 5), "{:?}", p.notes);
        let after = parse(&p.text);
        for m in after.members.iter().filter(|m| p.members.contains(&m.id)) {
            let [a, b] = [0, 1].map(|k| at(&after, &m.nodes[k]));
            let u = sub([x, 0.0, 6.2], a);
            assert!(norm(cross(u, sub(b, a))) < 2e-3 * norm(u), "{}", m.id);
        }
    }
    // Turned, it goes onto the face it points out of.
    let half = maps()
        .iter()
        .position(|m| m.apply([1.0, 2.0, 3.0]) == [-1.0, -2.0, 3.0]);
    let f = fit(half.unwrap(), "J20", Reach::Axis).unwrap();
    assert!(dist(f.at.at["TIP"], [-6.0, 0.0, 6.2]) < 1e-9);
    // At the top there is no level for its upper chords.
    assert!(
        fit(0, "J30", Reach::Axis)
            .unwrap_err()
            .contains("one level down")
    );
}
