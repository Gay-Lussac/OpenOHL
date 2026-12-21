// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The kept details shipped as invented examples (`libraries/details`): made
//! from an invented body with its generators, its joints laid out by the
//! program after Orient angles ([`write_the_examples`], run by hand when they
//! are to change), and checked like any other detail: they read, the joint's
//! detail has no clash and every brace bolted, the parts carry no detail the program
//! did not lay out whole and say so, and each lands on the body it was made
//! from.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use ohl_structure_edit::clip::{Clip, What};
use ohl_structure_edit::kept::{KEPT_EXTENSION, Kept, SHIPPED_FOLDER};
use ohl_structure_edit::{ArmShape, Bracing, Crossarm, Generator, Kind, Panel, Panels, Peak, Plan};
use ohl_structures::{LibraryItem, StructureType};
use toml_edit::{DocumentMut, Item};

use crate::joints::{Completeness, joint_details};
use crate::joints_tests::library;
use crate::paste_part::{PartAsk, Placed, copy_part, paste_part};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn parse(text: &str) -> StructureType {
    StructureType::parse(Path::new("example.ohls"), text).unwrap()
}

/// The invented body: five panels, an arm each side at 11 m (their upper
/// roots at 13 m), a peak 3 m high, every member an equal angle.
fn body() -> String {
    let mut doc: DocumentMut = format!(
        "id = \"example\"\nname = \"invented example body\"\nkind = \"lattice\"\nversion = {}\n",
        ohl_structures::structures::STRUCTURE_FILE_VERSION
    )
    .parse()
    .unwrap();
    let g = Generator {
        id: "body".into(),
        kind: Kind::Panels(Panels {
            bottom: Some(0.0),
            feet: [4.0, 4.0],
            waist: [1.6, 1.6],
            panels: [4.0, 8.0, 11.0, 13.0, 15.0]
                .map(|top| Panel {
                    top,
                    bracing: Bracing::X,
                    horizontal: true,
                    ..Default::default()
                })
                .to_vec(),
            plan_auto: Plan::X,
        }),
    };
    let t = parse(&doc.to_string());
    ohl_structure_edit::apply(&mut doc, &t, &g).unwrap();
    let mut points = Vec::new();
    for x in [4.5, -4.5] {
        let t = parse(&doc.to_string());
        points.push(ohl_structure_edit::add_point(&mut doc, &t, [x, 0.0, 11.0]));
    }
    for g in [
        Generator {
            id: "arm".into(),
            kind: Kind::Crossarm(Crossarm {
                points,
                shape: ArmShape::Triangular,
                one_arm: false,
            }),
        },
        Generator {
            id: "peak".into(),
            kind: Kind::Peak(Peak {
                points: Vec::new(),
                height: 3.0,
            }),
        },
    ] {
        let t = parse(&doc.to_string());
        ohl_structure_edit::apply(&mut doc, &t, &g).unwrap();
    }
    for n in doc["node"].as_array_of_tables_mut().unwrap().iter_mut() {
        if n["id"].as_str().is_some_and(|j| j.starts_with("body-L0-")) {
            n["support"] = toml_edit::value("fixed");
        }
    }
    for m in doc["member"].as_array_of_tables_mut().unwrap().iter_mut() {
        m["section"] = toml_edit::value("EA-61x7");
    }
    doc.to_string()
}

/// The members of `t` made by `by`, or whose ends both lie from `lo` to `hi`
/// m and within the body.
fn members(t: &StructureType, by: &[&str], lo: f64, hi: f64) -> BTreeSet<String> {
    let z = |j: &str| t.nodes.iter().find(|n| n.id == j).unwrap().point[2].si();
    let inside = |j: &str| {
        let p = t.nodes.iter().find(|n| n.id == j).unwrap().point;
        p[0].si().abs() <= 1.5 && p[1].si().abs() <= 1.5
    };
    t.members
        .iter()
        .filter(|m| {
            m.made_by.as_deref().is_some_and(|b| by.contains(&b))
                || m.nodes
                    .iter()
                    .all(|j| (lo - 1e-6..=hi + 1e-6).contains(&z(j)) && inside(j))
        })
        .map(|m| m.id.clone())
        .collect()
}

/// The three examples of the body laid out: name, description, tags, copy.
/// The arm level and the peak without the details of their joints: the
/// program does not lay those out whole on this body, and nothing shipped may
/// look finished that is not.
fn examples(text: &str) -> Vec<(String, String, Vec<String>, Clip)> {
    let doc: DocumentMut = text.parse().unwrap();
    let t = parse(text);
    let bare = |mut c: Clip| {
        for k in ["connection", "plate", "splice", "crossing", "generator"] {
            c.tables.remove(k);
        }
        c
    };
    let level = bare(
        copy_part(
            &doc,
            &t,
            &members(&t, &["arm"], 11.0, 13.0),
            &BTreeSet::new(),
        )
        .unwrap(),
    );
    let leg = crate::clip_joint::copy_joint(&doc, &t, "body-L1-1").unwrap();
    let peak = bare(
        copy_part(
            &doc,
            &t,
            &members(&t, &["peak"], 99.0, 99.0),
            &BTreeSet::new(),
        )
        .unwrap(),
    );
    let words = |a: &str| a.split(' ').map(str::to_owned).collect::<Vec<_>>();
    let undetailed = "Its joints are not detailed: the program does not lay them out whole on \
                      this body, so detail them by hand where it is used. Invented, follows no \
                      standard";
    vec![
        (
            "Arm level of the body (invented example)".to_owned(),
            format!(
                "A panel of a square body with a triangular arm on each side, in angles. \
                 {undetailed}"
            ),
            words("example arm level panel"),
            level,
        ),
        (
            "Leg joint (invented example)".to_owned(),
            "A leg joint of a square body at a panel level: two diagonals and two horizontals \
             bolted onto the leg, laid out by the program after Orient angles. The leg's two \
             pieces end at the joint until you confirm them as one, as after any layout, so the \
             joint reads partly assumed. Invented, follows no standard"
                .to_owned(),
            words("example leg joint panel level"),
            leg,
        ),
        (
            "Peak (invented example)".to_owned(),
            format!("A peak of four angles on the top of a square body. {undetailed}"),
            words("example peak earth wire"),
            peak,
        ),
    ]
}

/// What a copy says of where it was made, and its library entries.
fn ready(mut c: Clip) -> Clip {
    c.source = "invented example".to_owned();
    for k in ["node", "member"] {
        if let Some(a) = c.tables.get_mut(k).and_then(Item::as_array_of_tables_mut) {
            for x in a.iter_mut() {
                x.remove("made_by");
            }
        }
    }
    let file: DocumentMut =
        std::fs::read_to_string(root().join("libraries/sections/example-sections.ohlsec"))
            .unwrap()
            .parse()
            .unwrap();
    crate::bring_along::with_used(&mut c, &[&file], &library(), &Default::default());
    c
}

/// Writes the examples (run by hand: `--ignored`, a few minutes).
#[test]
#[ignore]
fn write_the_examples() {
    let text = body();
    let settings = crate::joint_layout::LayoutSettings {
        bolt: Some(crate::joint_layout::BoltArea::picked(None, 0.016, None)),
        ..Default::default()
    };
    // As a person would: Orient angles first, then Lay out joints.
    let text = crate::orient_angles(
        &text,
        &library(),
        &crate::OrientAsk {
            replace_hand: true,
            ..Default::default()
        },
    )
    .unwrap()
    .text;
    let laid = crate::layout_run_tests::run(&text, &settings, None, false);
    let whole: Vec<&str> = laid
        .joints
        .iter()
        .filter(|j| j.written && j.hand.is_empty())
        .map(|j| j.joint.as_str())
        .collect();
    eprintln!("whole {} of {}: {whole:?}", whole.len(), laid.joints.len());
    for j in laid
        .joints
        .iter()
        .filter(|j| !j.joint.starts_with("body-L0"))
    {
        if !j.written || !j.hand.is_empty() {
            eprintln!(
                "{}: {:?}",
                j.joint,
                j.hand.first().map(|h| &h[..h.len().min(120)])
            );
        }
    }
    let dir = root().join(SHIPPED_FOLDER);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, description, tags, clip) in examples(&laid.text) {
        let k = Kept {
            name,
            description,
            tags,
            kept: "2026-12-21".to_owned(),
            clip: ready(clip),
        };
        let file = k
            .name
            .replace(" (invented example)", "")
            .to_lowercase()
            .replace(' ', "-");
        std::fs::write(dir.join(format!("{file}.{KEPT_EXTENSION}")), k.text()).unwrap();
    }
}

/// The examples shipped read, their joints are complete without a clash, and
/// each lands on the body it was made from.
#[test]
fn the_examples_are_checked_like_any_other_detail() {
    let dir = root().join(SHIPPED_FOLDER);
    let mut files = ohl_core::files::files_with_extension(&dir, KEPT_EXTENSION);
    files.sort();
    assert_eq!(files.len(), 3, "{files:?}");
    let body = body();
    let lib = library();
    for f in &files {
        let k = Kept::read(&std::fs::read_to_string(f).unwrap()).unwrap();
        assert!(
            k.name.contains("invented example")
                && k.description.to_lowercase().contains("invented")
        );
        let (text, part) = k.clip.structure().unwrap();
        let d = joint_details(&text, &lib, &Default::default()).unwrap();
        let detailed: Vec<_> = d
            .joints
            .iter()
            .filter(|j| part.connections.iter().any(|c| c.joint == j.id))
            // (A joint's copy holds the structure around it: its joint counts.)
            .filter(|j| k.clip.what != What::Joint || j.id == k.clip.of)
            .collect();
        // A joint's detail is whole; a part says it is not detailed, and is not.
        match k.clip.what {
            What::Joint => assert!(!detailed.is_empty(), "{}", k.name),
            _ => assert!(
                detailed.is_empty() && k.description.contains("not detailed"),
                "{}",
                k.name
            ),
        }
        for j in detailed {
            assert!(j.clashes.is_empty(), "{}: {} {:?}", k.name, j.id, j.clashes);
            // Every brace bolted as laid out; the leg's two pieces end at the
            // joint until they are confirmed as one (as after any layout: on the
            // safe side), so the joint reads partly assumed, which is said.
            let ends = |legs: bool| {
                j.arrivals
                    .iter()
                    .filter(move |a| !a.modelling && (a.direction[2].abs() > 0.9) == legs)
            };
            assert!(ends(true).count() == 2, "{}: {}", k.name, j.id);
            for a in ends(false) {
                assert_eq!(a.bolts.source, crate::joints::Source::Given, "{}", a.member);
            }
            assert_ne!(j.completeness, Completeness::Nothing);
        }
        if k.clip.what == What::Part {
            // Put down where it was made: on the body's joints, nothing new
            // but the arm's tips and the peak's.
            let held = &part.nodes[0];
            let at = Placed::held(
                &part,
                crate::joint_kinds::maps()[0],
                &held.id,
                held.point.map(|v| v.si()),
            )
            .unwrap();
            let ask = PartAsk {
                sections: &lib,
                bolts: &Default::default(),
                dir: None,
                details: true,
                new_groups: false,
            };
            let p = paste_part(&body, &k.clip, &[at], &ask).unwrap();
            assert!(p.on.len() >= 4, "{}: {:?}", k.name, p.notes);
            assert!(p.joints.len() <= 2, "{}: {:?}", k.name, p.joints);
        }
    }
}
