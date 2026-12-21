// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A pole without an elasticity: the run itself says, not on the safe
//! side, that the bending from its lean is left out — whatever shows it.

use std::path::Path;

use ohl_structure_link::{
    RunInput, SectionAreas, StructureRun, UsageClass, analyse_structure, cases_to_run, classify,
};
use ohl_structure_loads::{LineValues, evaluate_with_areas};
use ohl_structures::{LibraryItem, StructureType};

/// An invented slender wood pole of 12 m, 1.5 kN across and 15 kN down at
/// its top; `more`: further fields of its `[pole]`.
fn run(more: &str) -> StructureRun {
    let text = format!(
        "format = \"ohl-structure\"\nversion = 23\nid = \"p\"\nname = \"p\"\nkind = \"pole\"\n\
         [[point]]\nlabel = \"A1\"\npoint = [\"0 m\", \"0 m\", \"12 m\"]\n\
         [pole]\nmaterial = \"wood\"\nwall = \"solid\"\nfibre_stress = \"40 MPa\"\n\
         density = \"600 kg/m3\"\n{more}\n\
         [[pole.outline]]\nz = \"0 m\"\ndiameter = \"240 mm\"\n\
         [[pole.outline]]\nz = \"12 m\"\ndiameter = \"160 mm\"\n\
         [[load_case]]\nname = \"top\"\n\
         [[load_case.structure.point]]\nvalue = \"1500 N\"\ndirection = \"x\"\npoints = [\"A1\"]\n\
         [[load_case.structure.point]]\nvalue = \"15000 N\"\ndirection = \"-z\"\npoints = [\"A1\"]\n"
    );
    let t = StructureType::parse(Path::new("p.ohls"), &text).unwrap();
    let recipes = ohl_structure_loads::StructureLoadCases::from_structure(&t).unwrap();
    let lib = ohl_sections::SectionLibrary::default();
    let areas = SectionAreas::new(&t, &text, None, &lib);
    let table = evaluate_with_areas(&recipes, &t, &LineValues::default(), &areas);
    let cases = cases_to_run(&table, &recipes, None);
    analyse_structure(
        &RunInput {
            structure: &t,
            text: &text,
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

#[test]
fn the_run_says_that_the_lean_is_left_out() {
    let without = run("");
    let with = run("elasticity = \"9 GPa\"");
    let pole = |r: &StructureRun| r.cases[0].pole.clone().unwrap().unwrap();
    let said = |r: &StructureRun| {
        r.notes
            .iter()
            .find(|n| n.starts_with("NOT ON THE SAFE SIDE: pole p has no elasticity"))
            .cloned()
    };
    // What is left out, why it can be unsafe, what makes it safe.
    let note = said(&without).expect("said by the run");
    for words in ["P-Delta", "usage too low", "type the elasticity"] {
        assert!(note.contains(words), "{note}");
    }
    assert_eq!(said(&with), None);
    // Within its strength, yet never a pass; and the lean does count.
    let (a, b) = (pole(&without), pole(&with));
    assert!(a.usage < 1.0, "{}", a.usage);
    assert_eq!(classify(a.usage, &a.governs), UsageClass::NotSafe);
    assert!(a.governs.contains("P-Delta not computed"), "{}", a.governs);
    assert!(b.usage > 1.05 * a.usage, "{} and {}", a.usage, b.usage);
    assert!(!b.governs.contains("P-Delta not computed"), "{}", b.governs);
}
