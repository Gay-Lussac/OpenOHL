// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A copied panel stretched: onto a narrower panel all eight corners land;
//! above the last one its legs run on straight; a generator's own bracing is
//! not mixed with it.

use std::collections::BTreeSet;

use ohl_structures::{LibraryItem, StructureType};

use crate::apply_detail_tests::mirror_body;
use crate::joint_kinds::maps;
use crate::joints_tests::library;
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
        let f = fitted(&part, map, &parse(&there), "J12").unwrap().unwrap();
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
    let f = fitted(&part, &maps()[0], &parse(&text), "J31")
        .unwrap()
        .unwrap();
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

#[test]
fn a_generators_bracing_is_not_mixed() {
    let text = mirror_body(&LEVELS);
    let clip = copy_part(
        &text.parse().unwrap(),
        &parse(&text),
        &panel(0),
        &BTreeSet::new(),
    )
    .unwrap();
    let (_, part) = clip.structure().unwrap();
    let made = text.replace("id = \"D10\"", "id = \"D10\"\nmade_by = \"body\"");
    let why = fitted(&part, &maps()[0], &parse(&made), "J12")
        .unwrap()
        .unwrap_err();
    assert!(why.contains("made by body"), "{why}");
}
