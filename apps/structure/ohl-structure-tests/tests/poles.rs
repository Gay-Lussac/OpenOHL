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
    // Every row has a value or says where it is worked out.
    let t = StructureType::parse(&structures().join("type-05.ohls"), text).unwrap();
    let areas = SectionAreas::new(&t, text, Some(&structures()), &Default::default());
    let table = evaluate_with_areas(recipes, &t, line, &areas);
    let missing: Vec<_> = table.missing().collect();
    assert!(missing.is_empty(), "{missing:?}");
    run_on(text, recipes, line, None)
}

/// [`run`] standing on `extension`.
fn run_on(
    text: &str,
    recipes: &[LoadCaseRecipe],
    line: &LineValues,
    extension: Option<&str>,
) -> StructureRun {
    let t = StructureType::parse(&structures().join("type-05.ohls"), text).unwrap();
    let lib = ohl_sections::SectionLibrary::default();
    let dir = structures();
    let areas = SectionAreas::new(&t, text, Some(&dir), &lib);
    let table = evaluate_with_areas(recipes, &t, line, &areas);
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
            extension,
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

/// An invented pole, 1 kN across and 20 kN down at its top.
fn invented(pole: &str) -> StructureRun {
    let text = format!(
        "format = \"ohl-structure\"\nversion = 3\nid = \"p\"\nname = \"p\"\n\
         kind = \"other\"\n[[point]]\nlabel = \"A1\"\npoint = [\"0 m\", \"0 m\", \"10 m\"]\n\
         [pole]\n{pole}\n[[pole.outline]]\nz = \"0 m\"\ndiameter = \"300 mm\"\n\
         [[pole.outline]]\nz = \"10 m\"\ndiameter = \"300 mm\"\n\
         [[load_case]]\nname = \"top\"\n[[load_case.load]]\nvalue = \"1 kN\"\n\
         direction = \"x\"\npoints = [\"A1\"]\n[[load_case.load]]\nvalue = \"20 kN\"\n\
         direction = \"down\"\npoints = [\"A1\"]\n"
    );
    let (_, recipes) =
        ohl_structure_export::own_load_table(&text, &ohl_sections::SectionLibrary::default())
            .unwrap();
    run(&text, &recipes, &LineValues::default())
}

/// A pole without a density has no weight of its own in its check: said on
/// its result as NOT ON THE SAFE SIDE (2026-12-21; before, nothing said
/// so), never a pass; with the density it is not.
#[test]
fn a_pole_without_its_own_weight_says_so() {
    let steel = "material = \"steel\"\nwall = \"8 mm\"\nyield = \"355 MPa\"\n\
                 elasticity = \"210 GPa\"\nbend_radius = \"30 mm\"\nshape = \"polygon\"\nsides = 12\n";
    let said = |run: &StructureRun| pole(run, "top").governs.contains("own weight");
    let without = invented(steel);
    assert!(said(&without), "{}", pole(&without, "top").governs);
    let state = ohl_structure_link::case_state(&without.cases[0]);
    assert_eq!(state.standing(), ohl_structure_link::Standing::NotSafe);
    assert!(state.usage.unwrap() < 1.0);
    let with = invented(&format!("{steel}density = \"7850 kg/m3\"\n"));
    assert!(!said(&with), "{}", pole(&with, "top").governs);
    assert!(
        pole(&with, "top").usage > pole(&without, "top").usage,
        "what was left out"
    );
}

/// A solid wood pole by SIA 265: until its weight is in its axial force
/// its result says so, NOT ON THE SAFE SIDE (2026-12-21).
#[test]
fn a_wood_pole_says_its_weight_is_not_in_its_axial_force() {
    let run = invented(
        "material = \"wood\"\nwall = \"solid\"\nstrength_class = \"C24\"\n\
         elasticity = \"11 GPa\"\ndensity = \"650 kg/m3\"\n",
    );
    let governs = &pole(&run, "top").governs;
    assert!(governs.contains("SIA 265:2012"), "{governs}");
    assert!(governs.contains("not in its axial force"), "{governs}");
    assert!(
        ohl_structure_link::case_state(&run.cases[0]).count(ohl_structure_link::Standing::NotSafe)
            > 0
    );
}

/// A pole on an extension (2026-12-21; before, checked as if it stood on
/// the ground, without a word): 1 kN across at the top of a 24 m pole on a
/// +6 m extension bends the real ground 30 kN m, 30/24 = 1.25 times the
/// 24 kN m of the ground line checked — said NOT ON THE SAFE SIDE, never a
/// pass; as written nothing of it is said.
#[test]
fn a_pole_on_an_extension_is_never_a_pass() {
    let text = "format = \"ohl-structure\"\nversion = 3\nid = \"p\"\nname = \"p\"\n\
         kind = \"other\"\n[[point]]\nlabel = \"A1\"\npoint = [\"0 m\", \"0 m\", \"24 m\"]\n\
         [pole]\nmaterial = \"steel\"\nwall = \"8 mm\"\nshape = \"polygon\"\nsides = 12\nyield = \"355 MPa\"\n\
         bend_radius = \"30 mm\"\nelasticity = \"210 GPa\"\ndensity = \"7850 kg/m3\"\n\
         [[pole.outline]]\nz = \"0 m\"\ndiameter = \"600 mm\"\n\
         [[pole.outline]]\nz = \"24 m\"\ndiameter = \"300 mm\"\n\
         [[extension]]\nname = \"+6\"\ndz = \"6 m\"\n\
         [[load_case]]\nname = \"top\"\n[[load_case.load]]\nvalue = \"1 kN\"\n\
         direction = \"x\"\npoints = [\"A1\"]\n";
    let (_, recipes) =
        ohl_structure_export::own_load_table(text, &ohl_sections::SectionLibrary::default())
            .unwrap();
    let as_written = run(text, &recipes, &LineValues::default());
    let raised = run_on(text, &recipes, &LineValues::default(), Some("+6"));
    let (a, b) = (pole(&as_written, "top"), pole(&raised, "top"));
    assert!((a.usage - b.usage).abs() < 1e-12);
    assert!(!a.governs.contains("extension"), "{}", a.governs);
    for word in [
        "[not on the safe side: it stands on an extension 6.00 m high",
        "the real ground is 30.0 kN m, 1.25 times",
    ] {
        assert!(b.governs.contains(word), "{}", b.governs);
    }
    assert_eq!(
        ohl_structure_link::case_state(&raised.cases[0]).standing(),
        ohl_structure_link::Standing::NotSafe
    );
}

/// Loads of a pole's case that reach nothing — a row without a value, a
/// wind whose pressure the line does not give — are no pass (2026-12-21;
/// before, plain notes beside a green result): not all checked, with what
/// to give.
#[test]
fn a_pole_s_loads_left_out_are_never_a_pass() {
    use ohl_structure_link::Standing;
    let text = "format = \"ohl-structure\"\nversion = 3\nid = \"p\"\nname = \"p\"\n\
         kind = \"other\"\n[[point]]\nlabel = \"A1\"\npoint = [\"0 m\", \"0 m\", \"24 m\"]\n\
         [pole]\nmaterial = \"steel\"\nwall = \"8 mm\"\nshape = \"polygon\"\nsides = 12\nyield = \"355 MPa\"\n\
         bend_radius = \"30 mm\"\nelasticity = \"210 GPa\"\ndensity = \"7850 kg/m3\"\n\
         [[pole.outline]]\nz = \"0 m\"\ndiameter = \"600 mm\"\n\
         [[pole.outline]]\nz = \"24 m\"\ndiameter = \"300 mm\"\n\
         [[load_case]]\nname = \"top\"\n[[load_case.load]]\nvalue = \"1 kN\"\n\
         direction = \"x\"\npoints = [\"A1\"]\n";
    let (_, recipes) =
        ohl_structure_export::own_load_table(text, &ohl_sections::SectionLibrary::default())
            .unwrap();
    let left = |r: &StructureRun| ohl_structure_link::run_state(r).count(Standing::NotAllChecked);
    let whole = run(text, &recipes, &LineValues::default());
    assert_eq!(left(&whole), 0);
    // The same with a wind of the line's, which gives none.
    let mut windy = recipes.clone();
    windy[0].structure.get_or_insert_default().wind = vec![ohl_structure_loads::BodyWindLoad {
        from: ohl_structure_loads::WindFrom::Left,
        pressure: None,
        pressure_of: Some("no such case".into()),
        factor: 1.0,
    }];
    let r = run_on(text, &windy, &LineValues::default(), None);
    assert!(left(&r) > 0, "{:?}", pole(&r, "top").notes);
    assert!(!ohl_structure_link::run_state(&r).passes());
    // A load by the line's value, not given.
    let mut open = recipes;
    let row = &mut open[0].loads[0];
    row.value = None;
    row.what = Some(ohl_structure_loads::LineQuantity::Vertical);
    row.direction = None;
    let r = run_on(text, &open, &LineValues::default(), None);
    assert!(left(&r) > 0, "{:?}", pole(&r, "top").notes);
}

/// One moment capacity given at the ground line of a tapered pole counts at
/// every height: said, NOT ON THE SAFE SIDE (2026-12-21; before, only the
/// shear and torsion were); a cylinder, or the capacity by height, is not.
#[test]
fn a_ground_line_capacity_on_a_tapered_pole_says_so() {
    let said = |top: &str, capacity: &str| {
        let text = format!(
            "format = \"ohl-structure\"\nversion = 3\nid = \"p\"\nname = \"p\"\n\
             kind = \"other\"\n[[point]]\nlabel = \"A1\"\npoint = [\"0 m\", \"0 m\", \"10 m\"]\n\
             [pole]\nmaterial = \"concrete\"\nwall = \"60 mm\"\nelasticity = \"35 GPa\"\n\
             density = \"2500 kg/m3\"\n{capacity}\n\
             [[pole.outline]]\nz = \"0 m\"\ndiameter = \"400 mm\"\n\
             [[pole.outline]]\nz = \"10 m\"\ndiameter = \"{top}\"\n\
             [[load_case]]\nname = \"top\"\n[[load_case.load]]\nvalue = \"1 kN\"\n\
             direction = \"x\"\npoints = [\"A1\"]\n"
        );
        let (_, recipes) =
            ohl_structure_export::own_load_table(&text, &ohl_sections::SectionLibrary::default())
                .unwrap();
        let r = run(&text, &recipes, &LineValues::default());
        pole(&r, "top")
            .governs
            .contains("thinner and weaker higher up")
    };
    let one = "moment_capacity = \"180 kN m\"";
    assert!(said("200 mm", one));
    assert!(!said("400 mm", one));
    let table = "[[pole.capacity]]\nheight = \"0 m\"\nmoment = \"180 kN m\"\n\
                 [[pole.capacity]]\nheight = \"10 m\"\nmoment = \"60 kN m\"";
    assert!(!said("200 mm", table));
}
