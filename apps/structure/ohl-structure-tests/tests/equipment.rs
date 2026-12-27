// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Equipment fixed to a structure (`[[equipment]]`, 2026-12-27) in the runs
//! of the structure application: a lattice and a pole by hand, a load typed
//! for it beside it, the export. Every structure and value is INVENTED.

use std::path::Path;

use ohl_sections::SectionLibrary;
use ohl_structure_link::{
    LoadPlace, RunInput, SectionAreas, StructureRun, analyse_structure, cases_to_run,
    export_structure,
};
use ohl_structure_loads::{
    LineValues, LoadCaseRecipe, LoadTable, StructureLoadCases, evaluate_with_areas,
};
use ohl_structures::{LibraryItem, StructureType};

/// Its load table and recipes, and its run.
fn run(text: &str) -> (StructureRun, LoadTable, Vec<LoadCaseRecipe>) {
    let t = StructureType::parse(Path::new("e.ohls"), text).unwrap();
    let recipes = StructureLoadCases::from_structure(&t).unwrap();
    let lib = SectionLibrary::default();
    let areas = SectionAreas::new(&t, text, None, &lib);
    let table = evaluate_with_areas(&recipes, &t, &LineValues::default(), &areas);
    let cases = cases_to_run(&table, &recipes, None);
    let input = RunInput {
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
    };
    let r = analyse_structure(&input, &ohl_structures_fe::default_budget()).unwrap();
    (r, table, recipes)
}

const HEAD: &str = "format = \"ohl-structure\"\nversion = 44\nid = \"E\"\nname = \"e\"\n";

/// Four bars from (±2, ±2, 0) m to a joint 6 m up, 100 kN allowed; a case
/// with `loads` at its top.
fn pyramid(equipment: &str, loads: &str) -> String {
    let mut t = format!(
        "{HEAD}kind = \"lattice\"\n[analysis]\nnonlinear = false\nself_weight = false\n\
         capacity = \"simple\"\n\
         [[material]]\nid = \"s\"\nelasticity = \"210 GPa\"\nyield = \"235 MPa\"\n\
         [[section]]\nid = \"b\"\nmaterial = \"s\"\narea = \"20 cm²\"\niy = \"400 cm⁴\"\niz = \"400 cm⁴\"\n\
         [[node]]\nid = \"J\"\npoint = [\"0 m\", \"0 m\", \"6 m\"]\n"
    );
    for (k, (x, y)) in [(2, 2), (-2, 2), (-2, -2), (2, -2)].into_iter().enumerate() {
        t += &format!(
            "[[node]]\nid = \"F{k}\"\npoint = [\"{x} m\", \"{y} m\", \"0 m\"]\nsupport = \"pinned\"\n\
             [[member]]\nid = \"L{k}\"\nnodes = [\"F{k}\", \"J\"]\nkind = \"truss\"\nsection = \"b\"\n\
             capacity_compression = \"100 kN\"\ncapacity_tension = \"100 kN\"\n"
        );
    }
    format!(
        "{t}[[point]]\nlabel = \"P\"\nnode = \"J\"\n{equipment}[[load_case]]\nname = \"c\"\n{loads}"
    )
}

/// L/4 · (|down|/6 + h/2) of 100 kN.
fn by_hand(h: f64, down: f64) -> f64 {
    44.0_f64.sqrt() / 4.0 * (down.abs() / 6.0 + h.abs() / 2.0) / 100e3
}

const PIECE: &str = "[[equipment]]\nlabel = \"S1\"\njoint = \"J\"\nweight = \"3 kN\"\ndrag = 2.0\n\
                     wind_area_across = \"0.6 m²\"\nwind_area_along = \"0.9 m²\"\n\
                     size = [\"0.5 m\", \"0.8 m\", \"1.2 m\"]\n";

fn at_top(value: f64, direction: &str) -> String {
    format!(
        "[[load_case.structure.point]]\nvalue = \"{value} N\"\ndirection = \"{direction}\"\n\
         points = [\"P\"]\n"
    )
}

fn usage(r: &StructureRun) -> f64 {
    r.cases[0].usage().unwrap()
}

fn near(a: f64, b: f64) {
    assert!((a / b - 1.0).abs() < 1e-6, "{a}, by hand {b}");
}

/// 10 kN across and the piece with 1.2 × 3 kN down; lifted by 20 kN the
/// check without the piece counts, and its reactions are kept beside.
#[test]
fn a_lattice_by_hand() {
    let weight = "[load_case.structure]\nself_weight = 1.2\n";
    let pull = format!("{weight}{}", at_top(10e3, "x"));
    near(usage(&run(&pyramid("", &pull)).0), by_hand(10e3, 0.0));
    let (r, ..) = run(&pyramid(PIECE, &pull));
    near(usage(&r), by_hand(10e3, 1.2 * 3e3));

    let lifted = format!("{weight}{}", at_top(20e3, "z"));
    let (r, ..) = run(&pyramid(PIECE, &lifted));
    near(usage(&r), by_hand(0.0, 20e3));
    let fe = r.cases[0].fe.as_ref().unwrap().as_ref().unwrap();
    let governing = fe.governing().unwrap();
    assert!(
        governing.governs.contains("without its equipment"),
        "{}",
        governing.governs
    );
    assert!(
        fe.solves.len() >= 2,
        "the reactions of both solves for a foundation"
    );
    assert!(
        (fe.notes.iter()).any(|n| n.contains("S1 weight 3.60 kN")),
        "{:?}",
        fe.notes
    );
}

/// The wind of the case on the structure, with its factor, on the piece's
/// drag times area: 1.5 × 500 Pa × 2 × 0.6 m² = 900 N more than on the
/// structure without it.
#[test]
fn the_wind_of_the_case_blows_on_it() {
    let wind = "[load_case.structure]\nself_weight = 0.0\n\
                [[load_case.structure.wind]]\nfrom = \"left\"\npressure = \"500 Pa\"\n\
                factor = 1.5\n";
    let sum = |equipment: &str| {
        let (r, ..) = run(&pyramid(equipment, wind));
        r.cases[0].fe.as_ref().unwrap().as_ref().unwrap().load_sum
    };
    let (bare, with) = (sum(""), sum(PIECE));
    near(with[0] - bare[0], 900.0);
    assert!((with[2] - bare[2]).abs() < 1e-6, "{with:?} {bare:?}");
}

/// A load typed for it in the model's own case, the way before: both act
/// there, said, as with a load typed at a point on its joint. In the other
/// cases the model's own load does not act.
#[test]
fn a_load_typed_beside_it_is_said() {
    let said = |r: &StructureRun, case: &str| {
        let c = r.cases.iter().find(|c| c.name == case).unwrap();
        let fe = c.fe.as_ref().unwrap().as_ref().unwrap();
        let both = |n: &String| n.contains("S1 (joint J)") && n.contains("both act");
        (c.usage().unwrap(), fe.notes.iter().any(both))
    };
    let typed = format!("{PIECE}[[load]]\nnode = \"J\"\nforce = [\"0 kN\", \"0 kN\", \"-3 kN\"]\n");
    let (r, ..) = run(&pyramid(&typed, &at_top(10e3, "x")));
    let (own, both) = said(&r, "model");
    near(own, by_hand(0.0, 6e3));
    assert!(both);
    let (other, both) = said(&r, "c");
    near(other, by_hand(10e3, 3e3));
    assert!(both);
    // Where a wire hangs, a load is the wire's: nothing said.
    let hung = "[[string]]\nlabel = \"S\"\ntop = \"P\"\nwire = \"W\"\nlength = \"1 m\"\n\
                [[wire]]\nlabel = \"W\"\n";
    let (r, ..) = run(&pyramid(&format!("{PIECE}{hung}"), &at_top(10e3, "x")));
    assert!(!said(&r, "c").1);
}

/// A pole of 10 m, 100 kN m allowed, a piece 1.5 m to the left at 8 m.
#[test]
fn a_pole_by_hand() {
    let pole = |equipment: &str, wires: f64| {
        format!(
            "{HEAD}kind = \"pole\"\n[pole]\nshape = \"round\"\nmaterial = \"steel\"\n\
             wall = \"8 mm\"\nmoment_capacity = \"100 kN m\"\ndrag = 1.0\n\
             [[pole.outline]]\nz = \"0 m\"\ndiameter = \"400 mm\"\n\
             [[pole.outline]]\nz = \"10 m\"\ndiameter = \"400 mm\"\n\
             [[point]]\nlabel = \"P\"\npoint = [\"0 m\", \"0 m\", \"10 m\"]\n{equipment}\
             [[load_case]]\nname = \"c\"\n[load_case.structure]\nself_weight = 1.3\n{}",
            at_top(wires, "x")
        )
    };
    let piece = "[[equipment]]\nlabel = \"S1\"\nat = [\"-1.5 m\", \"0 m\", \"8 m\"]\n\
                 weight = \"2 kN\"\n";
    let of = |text: &str| {
        let (r, ..) = run(text);
        r.cases[0].pole.clone().unwrap().unwrap()
    };
    let close = |a: f64, b: f64| assert!((a / b - 1.0).abs() < 1e-3, "{a}, by hand {b}");
    // The same side: 10 + 1.3 × 2 × 1.5 kN m.
    let with = of(&pole(piece, -1e3));
    close(with.usage, 13.9e3 / 100e3);
    assert_eq!(with.others.len(), 1);
    // The other side: its weight is not counted on.
    let back = of(&pole(piece, 5e3));
    close(back.usage, 50e3 / 100e3);
    assert!(
        back.governs.contains("without the weight"),
        "{}",
        back.governs
    );
    // Without equipment there is one way only, and no other word.
    let bare = of(&pole("", 5e3));
    assert!(bare.others.is_empty() && !bare.governs.contains("equipment"));
}

/// A wind on the body, one pressure for every height: said of the piece at
/// the top, and its status with it; not with its height factor, nor with a
/// pressure of its own above a height.
#[test]
fn one_pressure_for_every_height_is_said() {
    let wind = |more: &str| {
        format!("[[load_case.structure.wind]]\nfrom = \"left\"\npressure = \"500 Pa\"\n{more}")
    };
    let of = |piece: &str, wind: &str| {
        let (r, ..) = run(&pyramid(piece, wind));
        let fe = r.cases[0].fe.as_ref().unwrap().as_ref().unwrap();
        (fe.notes.iter()).any(|n| {
            n.starts_with("NOT ON THE SAFE SIDE") && n.contains("the wind on S1 (6.0 m up)")
        })
    };
    assert!(of(PIECE, &wind("")));
    assert!(!of(&format!("{PIECE}height_factor = 1.1\n"), &wind("")));
    let above = "includes_shape = true\nabove = { height = \"4 m\", pressure = \"600 Pa\" }\n";
    assert!(!of(PIECE, &wind(above)));
    assert!(!of(PIECE, &at_top(10e3, "x")));
}

/// The export holds its loads at its joint, and says what is not in it.
#[test]
fn the_export_has_it() {
    let text = pyramid(
        PIECE,
        &format!(
            "[load_case.structure]\nself_weight = 1.2\n{}",
            at_top(10e3, "x")
        ),
    );
    let (_, table, recipes) = run(&text);
    let out = export_structure(&text, &SectionLibrary::default(), Some(&table), &recipes).unwrap();
    let load = (out.load_cases[0].loads.iter())
        .find(|l| l.label == "equipment")
        .expect("its load");
    assert!(matches!(load.place, LoadPlace::Node(n) if out.nodes[n].id == "J"));
    near(load.force[2], -3600.0);
    assert!(
        (out.notes.iter()).any(|n| n.contains("without them")),
        "{:?}",
        out.notes
    );
}
