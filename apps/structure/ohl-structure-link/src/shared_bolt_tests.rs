// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! One bolt through two light ends and the flange (O44 L34): tests.

use std::collections::BTreeMap;

use crate::joint_layout::{BoltArea, LayoutSettings, Onto};
use crate::layout_run::{RunAsk, lay_out};

fn settings() -> LayoutSettings {
    LayoutSettings {
        bolt: Some(BoltArea::picked(None, 0.016, None)),
        exact_plan: true,
        clash_tries: true,
        ..Default::default()
    }
}

/// The example sections with an invented leg angle and an invented light
/// bracing angle.
pub(crate) fn lib() -> crate::SectionLibrary {
    crate::SectionLibrary::parse(&format!(
        "{}\n[[section]]\nid = \"EA-100x10\"\nname = \"Equal angle 100 × 10 (invented)\"\n\
         shape = \"equal_angle\"\nh = \"100 mm\"\nt = \"10 mm\"\nr = \"12 mm\"\n\
         \n[[section]]\nid = \"EA-80x8\"\nname = \"Equal angle 80 × 8 (invented)\"\n\
         shape = \"equal_angle\"\nh = \"80 mm\"\nt = \"8 mm\"\nr = \"10 mm\"\n\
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
        joints: Some(["N2".to_owned()].into()),
        replace_hand: false,
    };
    lay_out(text, &ask).unwrap()
}

/// The invented joint: a leg (`leg`) running through N2 as one part, a
/// light one-bolt diagonal D1 (45 × 5, turned `d1`) from below and a light
/// one-bolt horizontal H1 (45 × 5, turned `h1`), both in the leg's x face;
/// their bolts `bd` and `bh` (TOML of the design data's bolts).
pub(crate) fn pair_joint(leg: &str, d1: &str, h1: &str, bd: &str, bh: &str) -> String {
    format!(
        r#"format = "ohl-structure"
version = 31
id = "P"
name = "p"
kind = "lattice"

[[node]]
id = "N1"
point = ["0 m", "0 m", "0 m"]
support = "fixed"

[[node]]
id = "N2"
point = ["0 m", "0 m", "3 m"]

[[node]]
id = "N3"
point = ["0 m", "0 m", "6 m"]
support = "fixed"

[[node]]
id = "N4"
point = ["1.5 m", "0 m", "1 m"]
support = "fixed"

[[node]]
id = "N6"
point = ["1.5 m", "0 m", "3 m"]
support = "fixed"

[[member]]
id = "L1"
nodes = ["N1", "N2"]
section = "{leg}"
orientation = "x+y+"
design = {{ class = "leg" }}

[[member]]
id = "L2"
nodes = ["N2", "N3"]
section = "{leg}"
orientation = "x+y+"
design = {{ class = "leg" }}

[[member]]
id = "D1"
nodes = ["N4", "N2"]
section = "EA-45x5"
orientation = "{d1}"
design = {{ class = "redundant", bolts = {bd} }}

[[member]]
id = "H1"
nodes = ["N2", "N6"]
section = "EA-45x5"
orientation = "{h1}"
design = {{ class = "redundant", bolts = {bh} }}

[[connection]]
member = "L1"
joint = "N2"
kind = "continuous"
onto = "L2"
"#
    )
}

const M16: &str = "{ diameter = \"16 mm\", count = 1 }";

#[test]
fn explore() {
    for leg in ["EA-100x10"] {
        for d1 in ["y+z-"] {
            for h1 in ["y-z-"] {
                let text = pair_joint(leg, d1, h1, M16, M16);
                for on in [true] {
                    let s = LayoutSettings {
                        shared_bolt: on,
                        other_face: false, lap_weighed: false,
                        ..settings()
                    };
                    let r = run(&text, &s);
                    let o = r.joints.iter().find(|o| o.joint == "N2").unwrap();
                    let d = crate::joints::joint_details(&r.text, &lib(), &Default::default())
                        .unwrap();
                    let j = d.joint("N2").unwrap();
                    println!(
                        "== {leg} {d1} {h1} shared={on}: written {} whole {} plates {} hand {:?}",
                        o.written,
                        o.whole(),
                        o.plan.plates.len(),
                        o.hand
                    );
                    for e in &o.plan.ends {
                        println!(
                            "   {} onto {:?} cut {:?} shift {:?} lapped {} shared {:?}",
                            e.member,
                            match &e.onto {
                                Onto::Member(m) => m.clone(),
                                Onto::Plate(k) => format!("plate {k}"),
                            },
                            e.cut,
                            e.shift,
                            e.lapped,
                            e.shared
                        );
                    }
                    for a in &j.arrivals {
                        println!(
                            "   detail {} sits {:?} grip {:?} shares {:?} n {}",
                            a.member, a.sits.value, a.grip, a.shares, a.notes.len()
                        );
                    }
                    println!(
                        "   clashes {:?}",
                        j.clashes.iter().map(|c| c.words()).collect::<Vec<_>>()
                    );
                    for n in r.notes.iter().chain(&o.plan.notes) {
                        println!("   note {}", n.chars().take(260).collect::<String>());
                    }
                }
            }
        }
    }
}
