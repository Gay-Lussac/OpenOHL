// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The joints' checks follow where the structure stands (2026-12-24), on
//! invented bars checked by the bundled ASCE 10-97 plugin: on moved feet each
//! joint check is the larger of with and without the movements, as each
//! member's; on a height extension the piece's joints are planned and
//! checked with the body's.

use std::path::Path;

use ohl_structure_link::{CaseResult, PlatePart, RunInput, analyse_structure, cases_to_run};
use ohl_structure_loads::{PlacedFeet, PlacedFoot};
use ohl_structures::{LibraryItem, StructureType};

const ANGLE: &str = r#"
format = "ohl-sections"
version = 1
default_material = "s355"
[[material]]
id = "s355"
elasticity = "210 GPa"
density = "7850 kg/m3"
yield = "355 MPa"
ultimate = "510 MPa"
[[section]]
id = "L80x8"
shape = "equal_angle"
h = "80 mm"
t = "8 mm"
r = "0 mm"
"#;

const BOLTS: &str = r#"
format = "ohl-bolts"
version = 1
[[bolt]]
id = "M16"
diameter = "16 mm"
hole = "17.5 mm"
shear_capacity = "40 kN"
"#;

fn run(text: &str, extension: Option<&str>, feet: Option<&PlacedFeet>) -> CaseResult {
    let lib = ohl_sections::SectionLibrary::parse(ANGLE).unwrap();
    let bolts = ohl_structures::bolts::BoltLibrary::parse(BOLTS).unwrap();
    let t = StructureType::parse(Path::new("s.ohls"), text).unwrap();
    let (table, recipes) = ohl_structure_export::own_load_table(text, &lib).unwrap();
    let cases = cases_to_run(&table, &recipes, None);
    let run = analyse_structure(
        &RunInput {
            structure: &t,
            text,
            dir: None,
            sections: &lib,
            table: &table,
            recipes: &recipes,
            cases: &cases,
            extension,
            bolts: Some(&bolts),
            feet,
            legs: None,
        },
        &ohl_structures_fe::default_budget(),
    )
    .unwrap();
    assert!(
        !run.notes.iter().any(|n| n.starts_with("NOT ALL CHECKED")),
        "{:?}",
        run.notes
    );
    run.cases[0].fe.clone().unwrap().unwrap()
}

/// Whether the bundled plugin is built (else skip, or fail when the plugin
/// tests are required).
fn asce10_built() -> bool {
    let wasm = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../plugins/codes/asce10/target/wasm32-wasip2/release/asce10.wasm");
    if wasm.is_file() {
        return true;
    }
    assert!(
        std::env::var_os("OHL_REQUIRE_PLUGIN_TESTS").is_none(),
        "plugins/codes/asce10 not built"
    );
    eprintln!("skipping: plugins/codes/asce10 not built");
    false
}

/// Two bars of 2 m in line between two feet, 60 kN at their joint N2: 30 kN
/// of tension in D1, 30 kN of compression in D2, each on the plate G1.
const TWO_BARS: &str = r#"
format = "ohl-structure"
version = 31
id = "bars"
name = "two bars (invented)"
kind = "lattice"
[analysis]
self_weight = false
nonlinear = false
[[node]]
id = "N1"
point = ["0 m", "0 m", "0 m"]
support = "fixed"
[[node]]
id = "N2"
point = ["2 m", "0 m", "0 m"]
support = ["y", "z"]
[[node]]
id = "N3"
point = ["4 m", "0 m", "0 m"]
support = "fixed"
[[member]]
id = "D1"
nodes = ["N1", "N2"]
section = "L80x8"
design = { class = "bracing" }
[[member]]
id = "D2"
nodes = ["N2", "N3"]
section = "L80x8"
design = { class = "bracing" }
[[load]]
node = "N2"
force = ["60 kN", "0 kN", "0 kN"]
[[connection]]
member = "D1"
joint = "N2"
onto = "G1"
leg = "long"
gauges = ["45 mm"]
bolts = { count = 2, bolt = "M16" }
[[connection]]
member = "D2"
joint = "N2"
onto = "G1"
leg = "long"
gauges = ["45 mm"]
bolts = { count = 2, bolt = "M16" }
[[plate]]
id = "G1"
joint = "N2"
thickness = "10 mm"
"#;

/// The foot N3 moved 0.2 mm towards N1: k = E A/L = 210 000 × 1 216 / 2 000 =
/// 127.7 kN/mm, k δ/2 = 12.77 kN: D1 carries 17.23 kN of tension, D2 42.77
/// kN of compression. D1's row in the plate is worse without the movement
/// (30 kN): it keeps that usage and says so (before, the 17.23 kN's: 57 %
/// of it); D2's is worse with it.
#[test]
fn each_joint_check_the_larger_of_both_solves() {
    if !asce10_built() {
        return;
    }
    let feet = PlacedFeet {
        source: "invented".into(),
        date: String::new(),
        feet: vec![PlacedFoot {
            joint: "N3".into(),
            translation: [-0.0002, 0.0, 0.0],
            tilt_deg: [0.0, 0.0],
        }],
    };
    let plain = run(TWO_BARS, None, None);
    let moved = run(TWO_BARS, None, Some(&feet));
    let d1 = moved.members.iter().find(|m| m.id == "D1").unwrap();
    assert!((d1.axial - 17.23e3).abs() < 20.0, "{}", d1.axial);
    let row = |c: &CaseResult, m: &str| {
        c.plates
            .iter()
            .find(|p| p.part == PlatePart::Member(m.into()))
            .cloned()
            .unwrap_or_else(|| panic!("no row of {m}: {:?}", c.plates))
    };
    let (a, b) = (row(&plain, "D1"), row(&moved, "D1"));
    assert!(a.usage.unwrap() > 0.0);
    assert_eq!(a.usage, b.usage);
    assert!(
        b.governs.ends_with("(without the foot movements)"),
        "{}",
        b.governs
    );
    let (a, b) = (row(&plain, "D2"), row(&moved, "D2"));
    assert!(b.usage.unwrap() > 1.3 * a.usage.unwrap(), "{a:?} {b:?}");
    assert!(!b.governs.contains("without the foot movements"));
    // Every row, the bolt groups' too, at least that without the movement.
    assert_eq!(plain.plates.len(), moved.plates.len());
    for (a, b) in plain.plates.iter().zip(&moved.plates) {
        assert!(b.usage >= a.usage, "{a:?} {b:?}");
    }
    assert!(
        moved
            .notes
            .iter()
            .any(|n| n.contains("the joints' checks likewise the larger")),
        "{:?}",
        moved.notes
    );
}

/// A bar on a foot N1, and an extension of 2 m under it: the bar E1 from the
/// ground up to N1, which two struts hold. D1 and E1 both bolt onto the plate
/// G0 at N1.
const ON_A_PIECE: &str = r#"
format = "ohl-structure"
version = 31
id = "piece"
name = "a bar on an extension (invented)"
kind = "lattice"
[analysis]
self_weight = false
nonlinear = false
[[node]]
id = "N1"
point = ["0 m", "0 m", "0 m"]
support = "fixed"
[[node]]
id = "N2"
point = ["0 m", "0 m", "2 m"]
support = ["x", "y"]
[[member]]
id = "D1"
nodes = ["N1", "N2"]
section = "L80x8"
design = { class = "leg" }
[[load]]
node = "N2"
force = ["0 kN", "0 kN", "30 kN"]
[[connection]]
member = "D1"
joint = "N1"
onto = "G0"
leg = "long"
gauges = ["45 mm"]
bolts = { count = 2, bolt = "M16" }
[[connection]]
member = "E1"
joint = "N1"
onto = "G0"
leg = "long"
gauges = ["45 mm"]
bolts = { count = 1, bolt = "M16" }
[[plate]]
id = "G0"
joint = "N1"
thickness = "10 mm"
[[extension]]
name = "+2"
dz = "2 m"
[[extension.node]]
id = "E0"
point = ["0 m", "0 m", "-2 m"]
support = "fixed"
[[extension.node]]
id = "EX"
point = ["2 m", "0 m", "-2 m"]
support = "fixed"
[[extension.node]]
id = "EY"
point = ["0 m", "2 m", "-2 m"]
support = "fixed"
[[extension.member]]
id = "E1"
nodes = ["E0", "N1"]
section = "L80x8"
design = { class = "leg" }
[[extension.member]]
id = "SX"
nodes = ["EX", "N1"]
section = "L80x8"
design = { class = "bracing" }
[[extension.member]]
id = "SY"
nodes = ["EY", "N1"]
section = "L80x8"
design = { class = "bracing" }
"#;

/// On the extension the plate G0 is checked for the piece's own bar too: E1
/// carries D1's 30 kN on one bolt (before, the
/// body's joints alone were planned, E1's connection never looked at and
/// nothing said so). As written: D1's row alone.
#[test]
fn the_joints_of_the_piece_it_stands_on() {
    if !asce10_built() {
        return;
    }
    let of = |c: &CaseResult, m: &str| {
        c.plates
            .iter()
            .find(|p| p.part == PlatePart::Member(m.into()))
            .and_then(|p| p.usage)
    };
    let written = run(ON_A_PIECE, None, None);
    assert!(of(&written, "D1").is_some() && of(&written, "E1").is_none());
    let on = run(ON_A_PIECE, Some("+2"), None);
    let e1 = on.members.iter().find(|m| m.id == "E1").unwrap();
    assert!((e1.axial - 30e3).abs() < 1.0, "{}", e1.axial);
    assert!(of(&on, "D1").is_some());
    let u = of(&on, "E1").unwrap_or_else(|| panic!("no row of E1: {:?}", on.plates));
    assert!(u > 0.2, "{u}");
}
