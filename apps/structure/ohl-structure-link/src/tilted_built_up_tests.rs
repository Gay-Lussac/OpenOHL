// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! O44 L34, question 60 (decided 2026-12-05): a plate on an angle of a
//! built-up member carrying only a plate bent from it by an end's few
//! degrees, held by bolts of its own through the angle that end faces
//! ([`LayoutSettings::tilted_built_up_holds`]) — on an invented joint.

use std::collections::BTreeMap;

use crate::joint_layout::{BoltArea, LayoutSettings};
use crate::joints::joint_details;
use crate::layout_run::{RunAsk, lay_out};

/// The example sections and two unequal angles 100 × 90 × 8, the long legs
/// back to back 10 mm apart.
fn library() -> ohl_sections::SectionLibrary {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/sections/example-sections.ohlsec");
    let text = std::fs::read_to_string(path).unwrap();
    ohl_sections::SectionLibrary::parse(&format!(
        r#"{text}
[[section]]
id = "2L-wide"
name = "Two unequal angles 100 x 90 x 8 back to back, 10 mm apart (invented)"
shape = "double_angle"
h = "100 mm"
b = "90 mm"
t = "8 mm"
r = "10 mm"
gap = "10 mm"
back = "long"
"#
    ))
    .unwrap()
}

/// An invented built-up diagonal B1, B2 (one part through joint N) and a
/// redundant `R` arriving at N from `far`, rolled `roll`°, bolting onto
/// B1.
fn joint(far: [f64; 3], roll: f64) -> String {
    format!(
        r#"format = "ohl-structure"
version = 18
id = "B"
name = "b"
kind = "lattice"

[[node]]
id = "N0"
point = ["0 m", "0 m", "0 m"]
support = "fixed"

[[node]]
id = "N"
point = ["2 m", "0 m", "2 m"]

[[node]]
id = "N1"
point = ["4 m", "0 m", "4 m"]
support = "fixed"

[[node]]
id = "F"
point = ["{} m", "{} m", "{} m"]
support = "fixed"

[[member]]
id = "B1"
nodes = ["N0", "N"]
section = "2L-wide"
design = {{ class = "bracing" }}

[[member]]
id = "B2"
nodes = ["N", "N1"]
section = "2L-wide"
design = {{ class = "bracing" }}

[[member]]
id = "R"
nodes = ["N", "F"]
section = "EA-61x7"
roll = "{roll} deg"
design = {{ class = "redundant" }}

[[connection]]
member = "B1"
joint = "N"
kind = "continuous"
onto = "B2"

[[connection]]
member = "R"
joint = "N"
onto = "B1"
"#,
        far[0], far[1], far[2]
    )
}

fn settings(on: bool) -> LayoutSettings {
    LayoutSettings {
        bolt: Some(BoltArea::picked(None, 0.016, None)),
        tilted_built_up_holds: on,
        between_plates: false,
        ..Default::default()
    }
}

fn run(text: &str, s: &LayoutSettings) -> crate::LayoutRun {
    let lib = library();
    let bolts = Default::default();
    let ask = RunAsk {
        library: &lib,
        bolts: &bolts,
        settings: s,
        preset_fields: BTreeMap::new(),
        joints: Some(["N".to_owned()].into()),
        replace_hand: false,
    };
    lay_out(text, &ask).unwrap()
}

/// The joints where `R` lies a few degrees off a flange of B's angles and
/// the layout without the rule leaves it because the plate it would go
/// onto gets no bolts of its own on the built-up member (its flat carries
/// no end lying flat on it).
fn tilted_onto_built_up() -> Vec<String> {
    let probe = joint([2.0, 0.0, 0.0], 0.0);
    let d = joint_details(&probe, &library(), &Default::default()).unwrap();
    let b1 = d
        .joint("N")
        .unwrap()
        .arrivals
        .iter()
        .find(|a| a.member == "B1")
        .unwrap();
    let q = b1.profile.as_ref().unwrap();
    assert!(q.angle.is_none() && q.part_angles.len() == 2, "{q:?}");
    let mut out = Vec::new();
    // In the plane of a flange (along B and one of the section's axes),
    // tilted out of it by a few degrees, every 15° of roll.
    for (u, n) in [(1, 2), (2, 1)] {
        for su in [-1.0, 1.0] {
            for tilt in [-0.06, 0.06] {
                let far = [0, 1, 2].map(|k| {
                    let p = [2.0, 0.0, 2.0][k];
                    ((p + 1.5 * su * q.axes[u][k] + 0.6 * q.axes[0][k] + tilt * q.axes[n][k]) * 1e4)
                        .round()
                        / 1e4
                });
                for roll in (0..24).map(|k| f64::from(k) * 15.0) {
                    let text = joint(far, roll);
                    let off = run(&text, &settings(false));
                    let o = off.joints.iter().find(|o| o.joint == "N").unwrap();
                    let said = o
                        .plan
                        .left
                        .iter()
                        .chain(&o.hand)
                        .chain(&o.plan.notes)
                        .any(|h| h.contains("bolts onto one of its angles not given yet"));
                    if said && !o.plan.ends.iter().any(|e| e.member == "R") {
                        out.push(text);
                    }
                }
            }
        }
    }
    out
}

/// Off (as before): `R` left. On: laid out on a plate bent by its few
/// degrees whose flat on B's angle is held by bolts of its own naming the
/// angle (file version 36), drawn by the joint details without a word
/// against its bolts.
#[test]
fn a_tilted_end_on_a_built_up_angle_gets_a_held_bent_plate() {
    let texts = tilted_onto_built_up();
    assert!(
        !texts.is_empty(),
        "no invented joint leaves R for its plate's holding bolts"
    );
    let mut laid = 0;
    for text in &texts {
        let r = run(text, &settings(true));
        let o = r.joints.iter().find(|o| o.joint == "N").unwrap();
        if !o.written || !o.plan.ends.iter().any(|e| e.member == "R") {
            continue;
        }
        let Some(hold) = o.plan.plates.iter().find_map(|p| p.hold.as_ref()) else {
            continue;
        };
        laid += 1;
        let k = hold.angle.expect("the angle named");
        assert!(k == 1 || k == 2, "{hold:?}");
        assert_eq!(hold.member, "B1");
        assert!(r.text.contains("version = 36"), "{}", &r.text[..80]);
        assert!(r.text.contains(&format!("angle = {k}")), "{}", r.text);
        let d = joint_details(&r.text, &library(), &Default::default()).unwrap();
        let j = d.joint("N").unwrap();
        let pd = j
            .plates
            .iter()
            .find(|p| p.leg_bolts.is_some())
            .expect("the flat drawn with its own bolts");
        assert!(
            pd.notes.iter().all(|n| !n.contains("its bolts onto")),
            "{:?}",
            pd.notes
        );
    }
    eprintln!(
        "question 60 on the invented joint: {laid} of {} laid out",
        texts.len()
    );
    assert!(laid > 0, "no tilted end laid out on a held plate");
}

/// The rule is on by default and an input of the plan (the settings with
/// it on and off differ).
#[test]
fn the_tilted_holds_are_on_by_default() {
    assert!(LayoutSettings::default().tilted_built_up_holds);
    assert_ne!(settings(true), settings(false));
}
