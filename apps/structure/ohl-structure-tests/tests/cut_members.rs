// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A leg member cut at an attachment point placed along it keeps its own
//! length, not the longer one its bracing gives (2026-12-25): said with the
//! result, and gone once the pieces' length is emptied. Invented bars,
//! checked by the bundled ASCE 10-97 plugin.

use std::path::Path;

use ohl_structure_link::{RunInput, StructureRun, analyse_structure, cases_to_run};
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

fn run(text: &str) -> StructureRun {
    let lib = ohl_sections::SectionLibrary::parse(ANGLE).unwrap();
    let t = StructureType::parse(Path::new("s.ohls"), text).unwrap();
    let (table, recipes) = ohl_structure_export::own_load_table(text, &lib).unwrap();
    let cases = cases_to_run(&table, &recipes, None);
    analyse_structure(
        &RunInput {
            structure: &t,
            text,
            dir: None,
            sections: &lib,
            table: &table,
            recipes: &recipes,
            cases: &cases,
            extension: None,
            bolts: None,
            feet: None,
            legs: None,
        },
        &ohl_structures_fe::default_budget(),
    )
    .unwrap()
}

/// A leg of L 80x8 up z, 3 m to N1 (held along x only) and 3 m on to N2
/// (held both ways), 20 kN down at N2; `lower`: its lower member and the
/// point P, 1.5 m up.
fn leg(lower: &str) -> String {
    let mut t = String::from(
        "format = \"ohl-structure\"\nversion = 6\nid = \"leg\"\nname = \"a leg (invented)\"\n\
         kind = \"lattice\"\n[analysis]\nself_weight = false\nnonlinear = false\n",
    );
    for (id, [x, y, z], fixed) in [
        ("N0", [0, 0, 0], true),
        ("N1", [0, 0, 3], false),
        ("N2", [0, 0, 6], false),
        ("X1", [2, 0, 3], true),
        ("X2", [2, 0, 6], true),
        ("Y2", [0, 2, 6], true),
    ] {
        let support = if fixed { "support = \"fixed\"\n" } else { "" };
        t.push_str(&format!(
            "[[node]]\nid = \"{id}\"\npoint = [\"{x} m\", \"{y} m\", \"{z} m\"]\n{support}"
        ));
    }
    for (id, a, b) in [
        ("BX1", "N1", "X1"),
        ("BX2", "N2", "X2"),
        ("BY2", "N2", "Y2"),
    ] {
        t.push_str(&format!(
            "[[member]]\nid = \"{id}\"\nnodes = [\"{a}\", \"{b}\"]\nsection = \"L80x8\"\n"
        ));
    }
    t.push_str(
        "[[member]]\nid = \"L2\"\nnodes = [\"N1\", \"N2\"]\nsection = \"L80x8\"\nkind = \"frame\"\n\
         [[load]]\nnode = \"N2\"\nforce = [\"0 kN\", \"0 kN\", \"-20 kN\"]\n",
    );
    t + lower
}

/// The lower member in two pieces at P, each with `lk`.
fn pieces(lk: &str) -> String {
    let mut t = String::from(
        "[[node]]\nid = \"P\"\npoint = [\"0 m\", \"0 m\", \"1.5 m\"]\nkind = \"attach\"\n\
         [[point]]\nlabel = \"P\"\nnode = \"P\"\n",
    );
    for (id, a, b) in [("L1", "N0", "P"), ("L1-2", "P", "N1")] {
        t.push_str(&format!(
            "[[member]]\nid = \"{id}\"\nnodes = [\"{a}\", \"{b}\"]\nsection = \"L80x8\"\n\
             kind = \"frame\"\n{lk}\n"
        ));
    }
    leg(&t)
}

#[test]
fn a_cut_member_says_that_its_bracing_does_not_count() {
    let wasm = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../plugins/codes/asce10/target/wasm32-wasip2/release/asce10.wasm");
    if !wasm.is_file() {
        assert!(
            std::env::var_os("OHL_REQUIRE_PLUGIN_TESTS").is_none(),
            "plugins/codes/asce10 not built"
        );
        eprintln!("skipping: plugins/codes/asce10 not built");
        return;
    }
    let says = |r: &StructureRun| {
        r.notes
            .iter()
            .any(|n| n.contains("cut at an attachment point"))
    };
    let usage = |r: &StructureRun| {
        let c = r.cases[0].fe.as_ref().unwrap().as_ref().unwrap();
        let m = c.members.iter().find(|m| m.id == "L1").unwrap();
        m.usage.unwrap()
    };
    // The point placed along the member, as older files give it.
    let along = run(&leg(
        "[[member]]\nid = \"L1\"\nnodes = [\"N0\", \"N1\"]\nsection = \"L80x8\"\nkind = \"frame\"\n\
         [[point]]\nlabel = \"P\"\nmember = \"L1\"\nat = 0.5\n",
    ));
    assert!(says(&along), "{:?}", along.notes);
    // The same cut by an earlier version, written in the file.
    let cut = run(&pieces("lk = \"3.0 m\""));
    assert!(says(&cut), "{:?}", cut.notes);
    assert!((usage(&cut) - usage(&along)).abs() < 1e-9);
    // The length emptied: over the 6 m from the foot to N2 along y.
    let free = run(&pieces(""));
    assert!(!says(&free), "{:?}", free.notes);
    let (kept, whole) = (usage(&cut), usage(&free));
    println!("usage of L1: {kept:.4} with the pieces' length, {whole:.4} from the bracing");
    assert!(whole > 1.3 * kept, "{whole} {kept}");
}
