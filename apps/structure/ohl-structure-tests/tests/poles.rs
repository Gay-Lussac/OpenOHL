// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Poles in OHL-Structure against the line's own pole check: the same case
//! gives the same usage in both applications.

use std::path::{Path, PathBuf};

use ohl_structure_link::{
    PoleResult, RunInput, SectionAreas, StructureRun, analyse_structure, cases_to_run,
    library_recipes, line_values,
};
use ohl_structure_loads::{LineValues, LoadCaseRecipe, evaluate_with_areas};
use ohl_structures::{LibraryItem, StructureType};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn structures() -> PathBuf {
    root().join("examples/synthetic-line/Structures")
}

fn run(text: &str, recipes: &[LoadCaseRecipe], line: &LineValues) -> StructureRun {
    let t = StructureType::parse(&structures().join("type-05.ohls"), text).unwrap();
    let lib = ohl_sections::SectionLibrary::default();
    let dir = structures();
    let areas = SectionAreas::new(&t, text, Some(&dir), &lib);
    let table = evaluate_with_areas(recipes, &t, line, &areas);
    // Every row has a value or says where it is worked out.
    let missing: Vec<_> = table.missing().collect();
    assert!(missing.is_empty(), "{missing:?}");
    let cases = cases_to_run(&table, recipes, None);
    analyse_structure(
        &RunInput {
            structure: &t,
            text,
            dir: Some(&dir),
            sections: &lib,
            table: &table,
            recipes,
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

fn pole<'a>(run: &'a StructureRun, case: &str) -> &'a PoleResult {
    let c = run.cases.iter().find(|c| c.name == case).unwrap();
    c.pole.as_ref().unwrap().as_ref().unwrap()
}

/// The example line's pole (T6) in its load cases with 30 mm of ice on the
/// structures: OHL-Structure's pole check of the cases brought from the
/// line gives the line's own usage, the ice on the shaft counted in both
/// (2026-12-21; before, OHL-Structure left it out: the weight and the
/// wider shaft missing, not on the safe side).
#[test]
fn an_iced_pole_has_the_line_s_usage() {
    let types = ohl_structures::StructureLibrary::load_dir(&structures()).unwrap();
    let line =
        ohl_line::Line::load(&root().join("examples/synthetic-line/synthetic-line-typed.ohl.json"))
            .unwrap()
            .resolve(&types, &ohl_structures::InsulatorLibrary::default())
            .unwrap();
    let cables = ohl_cables::Library::load(&root().join("libraries/cables")).unwrap();
    let of = |f: &str| root().join("examples/synthetic-line").join(f);
    let weather = ohl_weather::WeatherCases::load(&of("weather-cases.ohlwc"))
        .unwrap()
        .cases;
    let bare = ohl_loads::LoadCases::load(&of("load-cases.ohllc"))
        .unwrap()
        .cases;
    let iced: Vec<_> = bare
        .iter()
        .cloned()
        .map(|mut c| {
            c.name += " iced";
            c.on_structure.ice = Some(ohl_loads::StructureIce::Thickness(0.03));
            c.on_structure.ice_density = Some(900.0);
            c
        })
        .collect();
    let names: Vec<String> = bare.iter().map(|c| c.name.clone()).collect();
    let all: Vec<_> = bare.into_iter().chain(iced).collect();
    let loads = ohl_loads::structure_loads(
        &line,
        &cables,
        &weather,
        &all,
        &ohl_wirefe::default_fe_budget(),
    )
    .unwrap();
    let of_line = ohl_loads::capacity::usage(&line, &types, &cables, &weather, &loads);
    let of_line = |case: &str| {
        let u = of_line.iter().find(|u| u.case == case).unwrap();
        let s = u.structures.iter().find(|s| s.structure == "T6").unwrap();
        s.pole.as_ref().unwrap().usage
    };
    let text = std::fs::read_to_string(structures().join("type-05.ohls")).unwrap();
    let run = run(
        &text,
        &library_recipes(&loads, &weather, &line, "T6"),
        &line_values(&loads, &line, "T6"),
    );
    for case in &names {
        let iced = format!("{case} iced");
        for c in [case, &iced] {
            let (a, b) = (pole(&run, c).usage, of_line(c));
            assert!((a - b).abs() < 1e-9 * b, "{c}: {a} here, {b} on the line");
        }
        assert!(of_line(&iced) > of_line(case), "{case}: the ice counts");
        let notes = &pole(&run, &iced).notes;
        assert!(
            notes.iter().any(|n| n.contains("on the shaft too")),
            "{notes:?}"
        );
    }
}
