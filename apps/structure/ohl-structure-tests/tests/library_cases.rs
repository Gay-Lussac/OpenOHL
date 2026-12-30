// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The line's load case library as a placed structure's load cases in
//! OHL-Structure (decided 2026-11-03: "The library's cases"; 2026-11-15:
//! those only): the cases of its groups, each case with its factors, its wind on the body from any
//! angle, its broken wires all broken, its ice and snow on the members.
//! The values are INVENTED (the synthetic example line).

use std::path::{Path, PathBuf};

use ohl_line::Line;
use ohl_loads::LoadCases;
use ohl_structure_link::{
    library_recipes, placed_values_with, structure_case_loads, structure_cases,
};
use ohl_structure_loads::{LineQuantity, PlacedValues, WindFrom};
use ohl_structures::{LibraryItem, StructureLibrary};

/// Group `name` picking `ids`, taking `cases`.
fn pick(line: &mut Line, name: &str, ids: &[&str], cases: &[&str]) {
    let mut g = ohl_line::StructureGroup::new(name);
    g.structures = ids.iter().map(|s| (*s).to_owned()).collect();
    g.load_cases = cases.iter().map(|s| (*s).to_owned()).collect();
    line.structure_groups.push(g);
}

fn ex() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/synthetic-line")
}

fn example() -> (Line, ohl_cables::Library, Vec<ohl_weather::WeatherCase>) {
    let types = StructureLibrary::load_dir(&ex().join("Structures")).unwrap();
    let mut line = Line::load(&ex().join("synthetic-line-typed.ohl.json"))
        .unwrap()
        .resolve(&types, &ohl_structures::InsulatorLibrary::default())
        .unwrap();
    line.creep_stretch.creep_case = Some("everyday".into());
    let library = ohl_cables::Library::load(&ex().join("../../libraries/cables")).unwrap();
    let weather = ohl_weather::WeatherCases::load(&ex().join("weather-cases.ohlwc"))
        .unwrap()
        .cases;
    (line, library, weather)
}

/// A case of the library with the wind on the structures from 30° (0 from
/// the right, 90 from ahead), two broken wires (S1's first two spans,
/// broken together) and its own factors; T2 takes it and "calm" (its
/// group), T3 every case. In OHL-Structure T2 gets exactly those, each
/// case with the library's factors; the angled wind arrives as an angle
/// (towards (−cos 30°, −sin 30°)); the broken wires are both broken in the
/// line's values (as the core computes the case), and through JSON the
/// file reads back the same.
#[test]
fn a_placed_structure_takes_its_set_with_an_angled_wind_and_two_broken_wires() {
    let (mut line, library, weather) = example();
    let lc = LoadCases::parse(
        "format = \"ohl-load-cases\"\nversion = 4\n\
         [[case]]\nname = \"calm\"\nweather = \"everyday\"\nvertical = 1.2\n\
         [[case]]\nname = \"storm, two broken\"\nweather = \"high wind\"\nvertical = 1.1\n\
         transverse = 1.4\nlongitudinal = 1.3\nstrength = 0.9\n\
         [case.structure]\ndirection = 30\n\
         [[case.broken]]\nsection = \"S1\"\nspan = 1\n\
         [[case.broken]]\nsection = \"S1\"\nspan = 2\n\
         [[case]]\nname = \"not for T2\"\nweather = \"everyday\"\n",
    )
    .unwrap()
    .cases;
    pick(&mut line, "T2", &["T2"], &["calm", "storm, two broken"]);
    let cases = structure_cases(&weather, &lc);
    assert_eq!(cases.library.len(), 3);
    let budget = ohl_wirefe::default_fe_budget();
    let loads = structure_case_loads(&line, &library, cases, &budget).unwrap();
    assert!(
        loads.library_failed.is_empty(),
        "{:?}",
        loads.library_failed
    );
    let placed = placed_values_with(&loads, &line, "T2", "synthetic");
    let names: Vec<&str> = placed
        .library_cases
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(names, ["calm", "storm, two broken"]);
    assert!(placed.cases.iter().all(|c| c != "not for T2"));
    let storm = &placed.library_cases[1];
    assert_eq!(storm.strength, 0.9);
    let forces = &storm.line[0];
    assert_eq!(forces.result, "storm, two broken");
    assert_eq!(
        (forces.vertical, forces.transverse, forces.longitudinal),
        (1.1, 1.4, 1.3)
    );
    let own = storm.structure.as_ref().unwrap();
    assert_eq!(own.self_weight, Some(1.1));
    assert_eq!(own.wind.len(), 1);
    assert_eq!(own.wind[0].from, WindFrom::Angle(30.0));
    let t = own.wind[0].from.towards();
    let r = 30f64.to_radians();
    assert!((t[0] + r.cos()).abs() < 1e-12 && (t[1] + r.sin()).abs() < 1e-12);
    let w = weather.iter().find(|w| w.name == "high wind").unwrap();
    assert_eq!(own.wind[0].pressure, Some(w.wind_pressure.si()));
    // Its own structure wind (factor the transverse one) at an angle.
    let cw = placed.values.structure_wind("storm, two broken").unwrap();
    assert_eq!(cw.from_deg, Some(30.0));
    // Both wires broken: the values are the core's for that case.
    let direct = ohl_loads::structure_loads(&line, &library, &weather, &lc[1..2], &budget).unwrap();
    assert_eq!(direct[0].case.broken_wires().count(), 2);
    let core = ohl_structure_link::line_values(&direct, &line, "T2");
    let p = &placed.values.points[0];
    for q in [LineQuantity::Longitudinal, LineQuantity::Transverse] {
        assert_eq!(
            placed.values.get("storm, two broken", &p.label, &p.sets, q),
            core.get("storm, two broken", &p.label, &p.sets, q),
        );
    }
    // Through the file and back.
    let read = PlacedValues::parse(&placed.to_json()).unwrap();
    assert_eq!(read.library_cases, placed.library_cases);
    // T3 is in no group: every case.
    let t3 = library_recipes(&loads.library, &weather, &line, "T3");
    assert_eq!(t3.len(), 3);
}

/// A structure whose sections are on routes of different parameters gets each
/// case under each set and with each section under one of its own, named
/// (2026-12-25; before, under the first route's alone, and nothing said): two
/// sections pulling T2 from either side balance under one set, not under two.
/// A structure of one section: under each set. A line of one set: the library's
/// cases alone.
#[test]
fn a_structure_on_routes_of_two_sets_gets_every_combination() {
    let (_, library, _) = example();
    let file = "../../../crates/ohl-loads/tests/data/two-sections-two-sets.ohl.json";
    let line = Line::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join(file)).unwrap();
    let weather = ohl_weather::WeatherCases::parse(
        "[[case]]\nname = \"oblique\"\ntemperature = \"15 °C\"\n\
         wind_pressure = \"1000 Pa\"\nwind_direction = 45\n",
    )
    .unwrap()
    .cases;
    let lc = LoadCases::parse("[[case]]\nname = \"oblique\"\nweather = \"oblique\"\n")
        .unwrap()
        .cases;
    let budget = ohl_wirefe::default_fe_budget();
    let sent = |line: &Line| {
        let cases = structure_cases(&weather, &lc);
        structure_case_loads(line, &library, cases, &budget).unwrap()
    };
    let names = |v: &PlacedValues| -> Vec<String> {
        v.library_cases.iter().map(|c| c.name.clone()).collect()
    };
    let loads = sent(&line);
    let placed = placed_values_with(&loads, &line, "T2", "invented");
    let all = names(&placed);
    assert_eq!(all.len(), 4, "{all:?}");
    assert_eq!(all[0], "oblique");
    assert!(all[1..].iter().all(|n| n.starts_with("oblique, under ")));
    let p = &placed.values.points[0];
    let along: Vec<f64> = (all.iter())
        .map(|n| {
            (placed.values)
                .get(n, &p.label, &p.sets, LineQuantity::Longitudinal)
                .unwrap_or_else(|| panic!("{n}"))
        })
        .collect();
    assert!(along[0].abs() < 1.0 && along[1].abs() < 1.0, "{along:?}");
    assert!(
        all[2..]
            .iter()
            .all(|n| n.contains("(S1)") && n.contains("(S2)"))
    );
    assert!(
        along[2].abs() > 2_000.0 && along[2] * along[3] < 0.0,
        "{along:?}"
    );
    // Through the file and back.
    let read = PlacedValues::parse(&placed.to_json()).unwrap();
    assert_eq!(names(&read), all);
    // T1 holds S1 alone: under each set.
    let t1 = names(&placed_values_with(&loads, &line, "T1", "invented"));
    assert_eq!(t1.len(), 2, "{t1:?}");
    // One set: the library's cases alone.
    let one = line.with_parameters(&line.parameters());
    let loads = sent(&one);
    assert!(loads.under_sets.is_empty());
    let placed = placed_values_with(&loads, &one, "T2", "invented");
    assert_eq!(names(&placed), ["oblique"]);
}

/// An angle read back: named directions stay names (old files read), an
/// angle is a number; mirrored left for right (θ → 180° − θ).
#[test]
fn wind_from_reads_names_and_angles() {
    assert_eq!(WindFrom::from_degrees(90.0), WindFrom::Ahead);
    assert_eq!(WindFrom::from_degrees(-45.0), WindFrom::BackRight);
    assert_eq!(WindFrom::from_degrees(30.0), WindFrom::Angle(30.0));
    assert_eq!(WindFrom::Angle(30.0).mirrored(), WindFrom::Angle(150.0));
    let a = ohl_structure_loads::StructureLoadCases::parse(
        "format = \"ohl-structure-load-cases\"\nversion = 3\n[[load_case]]\nname = \"w\"\n\
         [[load_case.structure.wind]]\nfrom = 30.0\npressure = \"500 Pa\"\n\
         [[load_case.structure.wind]]\nfrom = \"ahead_left\"\npressure = \"500 Pa\"\n",
    )
    .unwrap();
    let w = &a.cases[0].structure.as_ref().unwrap().wind;
    assert_eq!(w[0].from, WindFrom::Angle(30.0));
    assert_eq!(w[1].from, WindFrom::AheadLeft);
    let back = ohl_structure_loads::StructureLoadCases::parse(&a.to_toml()).unwrap();
    assert_eq!(back, a);
}

/// The structure's local ice in OHL-Structure (decided 2026-11-04: "yes
/// apply local ice too"): a library case taking the local conditions on
/// an INVENTED iced weather case (10 mm, 900 kg/m³) puts T2's local ice
/// (20 mm) on its members, said in the case's description; the same case
/// without the local conditions puts none.
#[test]
fn a_case_taking_the_local_conditions_puts_the_local_ice_on_the_members() {
    let (mut line, library, mut weather) = example();
    let mut iced = weather
        .iter()
        .find(|w| w.name == "everyday")
        .unwrap()
        .clone();
    iced.name = "INVENTED ice".into();
    iced.ice_thickness = ohl_core::units::Length::from_si(0.01);
    iced.ice_density = Some(ohl_core::units::Density::from_si(900.0));
    weather.push(iced);
    line.structures
        .iter_mut()
        .find(|s| s.id == "T2")
        .unwrap()
        .local
        .structure_ice = Some(0.02);
    let plain = ohl_loads::LoadCase::from_weather("INVENTED ice");
    let local = ohl_loads::LoadCase {
        name: "local".into(),
        use_local: true,
        ..plain.clone()
    };
    let budget = ohl_wirefe::default_fe_budget();
    let loads =
        ohl_loads::structure_loads(&line, &library, &weather, &[plain, local], &budget).unwrap();
    let recipes = library_recipes(&loads, &weather, &line, "T2");
    let ice = |k: usize| recipes[k].structure.as_ref().unwrap().ice.clone();
    assert!(ice(0).is_empty());
    let on = ice(1);
    assert_eq!(on.len(), 1);
    assert_eq!(on[0].thickness, Some(0.02));
    assert_eq!(on[0].density, Some(900.0));
    assert!(
        recipes[1]
            .description
            .contains("the structure's local ice, 20 mm"),
        "{}",
        recipes[1].description
    );
}

/// Never silently absent (2026-11-14). A library case naming a weather
/// case that is not there fails only itself: the other cases still reach
/// OHL-Structure, and the note of every structure taking the faulty one
/// names it (NOT SENT). A structure whose groups name only cases no
/// longer in the library gets no library case and is told why (NOT
/// CHECKED); one naming one such case among others gets the others and
/// is told which is missing.
#[test]
fn one_faulty_case_fails_alone_and_a_set_of_missing_cases_is_said() {
    let (mut line, library, weather) = example();
    let lc = LoadCases::parse(
        "format = \"ohl-load-cases\"\nversion = 1\n\
         [[case]]\nname = \"calm\"\nweather = \"everyday\"\nvertical = 1.2\n\
         [[case]]\nname = \"faulty\"\nweather = \"no such weather\"\n\
         [[case]]\nname = \"windy\"\nweather = \"high wind\"\ntransverse = 1.4\n",
    )
    .unwrap()
    .cases;
    pick(&mut line, "T2", &["T2"], &["calm (renamed)"]);
    pick(&mut line, "T3", &["T3"], &["calm", "windy (renamed)"]);
    let cases = structure_cases(&weather, &lc);
    let budget = ohl_wirefe::default_fe_budget();
    let loads = structure_case_loads(&line, &library, cases, &budget).unwrap();
    assert_eq!(loads.library_failed.len(), 1);
    assert_eq!(loads.library_failed[0].0, "faulty");
    let names: Vec<&str> = loads.library.iter().map(|c| c.case.name.as_str()).collect();
    assert_eq!(names, ["calm", "windy"]);
    // T1 takes every case: the two that compute, the faulty one named.
    let t1 = placed_values_with(&loads, &line, "T1", "synthetic");
    let got: Vec<&str> = t1.library_cases.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(got, ["calm", "windy"]);
    let note = t1.note.clone().unwrap_or_default();
    assert!(
        note.starts_with(ohl_structure_link::NOT_SENT)
            && note.contains("\"faulty\"")
            && note.contains("no such weather"),
        "{note}"
    );
    // T2: every case of its groups gone from the library.
    let t2 = placed_values_with(&loads, &line, "T2", "synthetic");
    assert!(t2.library_cases.is_empty());
    let note = t2.note.clone().unwrap_or_default();
    assert!(
        note.contains("NOT CHECKED: load case(s) calm (renamed) of T2's groups")
            && note.contains("no library case is sent for it"),
        "{note}"
    );
    // Not taking the faulty case: not told of it.
    assert!(!note.contains("faulty"), "{note}");
    // T3: "calm" arrives, "windy (renamed)" said.
    let t3 = placed_values_with(&loads, &line, "T3", "synthetic");
    let got: Vec<&str> = t3.library_cases.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(got, ["calm"]);
    let note = t3.note.clone().unwrap_or_default();
    assert!(note.contains("windy (renamed)"), "{note}");
    assert!(!note.contains("no library case is sent"), "{note}");
}

/// Only the library cases reach OHL-Structure (decided 2026-11-15): a
/// line still holding the weather cases once sent unfactored (and a
/// broken-wire case once sent) gets one note saying they are no longer
/// used, and T2 gets the cases of its groups only, every one a library
/// case — a broken-wire one too. An extra load case of type-02 taking the
/// line forces of the library case "storm" (factor 1 on each axis) gets
/// its **unfactored** forces, not the factored ones; one taking a weather
/// case's line result (an older recipe) gets no value, said.
#[test]
fn only_library_cases_are_sent_and_an_extra_case_takes_their_unfactored_forces() {
    let (mut line, library, weather) = example();
    line.structure_loads.weather_cases = vec!["everyday".into(), "high wind".into()];
    line.structure_loads.broken_cases = vec!["S1 broken".into()];
    assert!(
        line.unused_structure_loads_note()
            .is_some_and(|n| n.contains("no longer used"))
    );
    let lc = LoadCases::parse(
        "format = \"ohl-load-cases\"\nversion = 4\n\
         [[case]]\nname = \"storm\"\nweather = \"high wind\"\ntransverse = 1.4\nvertical = 1.2\n\
         [[case]]\nname = \"S1 broken\"\nweather = \"everyday\"\n\
         [[case.broken]]\nsection = \"S1\"\nspan = 2\n\
         [[case]]\nname = \"ice\"\nweather = \"glaze ice\"\n",
    )
    .unwrap()
    .cases;
    pick(&mut line, "T2", &["T2"], &["storm", "S1 broken"]);
    let budget = ohl_wirefe::default_fe_budget();
    let loads =
        structure_case_loads(&line, &library, structure_cases(&weather, &lc), &budget).unwrap();
    let placed = placed_values_with(&loads, &line, "T2", "synthetic");
    assert_eq!(placed.cases, ["storm", "S1 broken"]);
    assert!(
        placed
            .sources
            .iter()
            .all(|s| *s == ohl_structure_loads::CaseSource::LoadCase)
    );
    let names: Vec<&str> = placed
        .library_cases
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(names, ["storm", "S1 broken"]);
    let note = placed.note.clone().unwrap_or_default();
    assert!(note.contains("Groups: T2 is in T2"), "{note}");
    // An extra case on "storm", every factor 1: the unfactored forces.
    let dir = ex().join("Structures");
    let text = std::fs::read_to_string(dir.join("type-02.ohls")).unwrap()
        + "\n[[load_case]]\nname = \"mine\"\n[[load_case.line]]\nresult = \"storm\"\n\
           vertical = 1.0\ntransverse = 1.0\nlongitudinal = 1.0\n\
           [[load_case]]\nname = \"older\"\n[[load_case.line]]\n\
           result = \"high wind — wind from the left\"\n";
    let t = ohl_structures::StructureType::parse(&dir.join("type-02.ohls"), &text).unwrap();
    let recipes = ohl_structure_loads::StructureLoadCases::from_structure(&t).unwrap();
    let table = ohl_structure_loads::evaluate_with_areas(
        &recipes,
        &t,
        &placed.values,
        &ohl_structure_loads::NoAreas,
    );
    let p = &placed.values.points[0];
    let row = table
        .case("mine")
        .find(|r| r.label == p.label && r.missing.is_none())
        .expect("a row of line forces");
    let get = |q| placed.values.get("storm", &p.label, &p.sets, q).unwrap();
    assert!((row.force[0] - get(LineQuantity::Transverse)).abs() < 1e-9);
    assert!((row.force[2] - get(LineQuantity::Vertical)).abs() < 1e-9);
    let factored = get(LineQuantity::TransverseFactored);
    assert!(
        (factored - 1.4 * get(LineQuantity::Transverse)).abs() < 1e-6 * factored.abs().max(1.0)
    );
    assert!(
        (row.force[0] - factored).abs() > 1e-6,
        "unfactored, not factored"
    );
    // The older recipe on a weather case's line result: no value.
    assert!(table.case("older").all(|r| r.missing.is_some()));
}

/// Local conditions reach OHL-Structure (2026-11-14, decision 3):
/// T2 with `wind_static = 1.3`; with the line check's **Use local
/// conditions** ticked, what T2 gets equals the line's check — the
/// library case's forces at its points are those of the core with every
/// case `use_local` (`ohl_loads::with_local`, as Checks › Structure loads
/// computes them), its wind on the body 1.3 × the case's pressure, once —
/// and the note says so. Unticked: the cases as written (1.0 ×).
#[test]
fn the_local_conditions_of_the_check_reach_the_placed_structure() {
    let (mut line, library, weather) = example();
    line.structures
        .iter_mut()
        .find(|s| s.id == "T2")
        .unwrap()
        .local
        .wind_static = Some(1.3);
    let lc = LoadCases::parse(
        "format = \"ohl-load-cases\"\nversion = 1\n\
         [[case]]\nname = \"storm\"\nweather = \"high wind\"\ntransverse = 1.4\n",
    )
    .unwrap()
    .cases;
    let w = weather.iter().find(|w| w.name == "high wind").unwrap();
    let budget = ohl_wirefe::default_fe_budget();
    let sent = |local: bool| {
        let cases = structure_cases(&weather, &lc).with_local(local);
        let loads = structure_case_loads(&line, &library, cases, &budget).unwrap();
        placed_values_with(&loads, &line, "T2", "synthetic")
    };
    let (on, off) = (sent(true), sent(false));
    let wind = |p: &PlacedValues| {
        p.library_cases[0].structure.as_ref().unwrap().wind[0]
            .pressure
            .unwrap()
    };
    assert!((wind(&on) - 1.3 * w.wind_pressure.si()).abs() < 1e-9);
    assert!((wind(&off) - w.wind_pressure.si()).abs() < 1e-9);
    let note = on.note.clone().unwrap_or_default();
    assert!(note.starts_with(ohl_structure_link::WITH_LOCAL), "{note}");
    assert!(note.contains(ohl_structure_link::GROUPS), "{note}");
    assert!(
        !off.note
            .clone()
            .unwrap_or_default()
            .contains(ohl_structure_link::WITH_LOCAL)
    );
    // The forces at the points: the line check's (every case use_local).
    let checked = ohl_loads::structure_loads(
        &line,
        &library,
        &weather,
        &ohl_loads::with_local(lc.clone(), true),
        &budget,
    )
    .unwrap();
    let core = ohl_structure_link::line_values(&checked, &line, "T2");
    let plain = ohl_structure_link::line_values(
        &ohl_loads::structure_loads(&line, &library, &weather, &lc, &budget).unwrap(),
        &line,
        "T2",
    );
    let mut differs = false;
    for p in &on.values.points {
        for q in [
            LineQuantity::Transverse,
            LineQuantity::Longitudinal,
            LineQuantity::Vertical,
        ] {
            let got = on.values.get("storm", &p.label, &p.sets, q);
            assert_eq!(
                got,
                core.get("storm", &p.label, &p.sets, q),
                "{} {q:?}",
                p.label
            );
            differs |= got != plain.get("storm", &p.label, &p.sets, q);
        }
    }
    assert!(differs, "the local conditions change T2's forces");
}

/// A case that asks for snow on a structure whose snow on the ground is not
/// given (2026-12-26): the case brought from the line says NOT ON THE SAFE
/// SIDE what is left out, once, and so does each result of its members, which
/// is no plain pass. Given, or without snow, or with a snow load typed in the
/// case since, not.
#[test]
fn snow_left_out_comes_with_the_case_and_stands_on_its_result() {
    let (mut line, library, weather) = example();
    let mut snow = ohl_loads::LoadCase::from_weather("everyday");
    snow.on_structure.snow = true;
    snow.on_structure.snow_shape = Some(0.8);
    snow.on_structure.snow_exposure = Some(1.0);
    snow.on_structure.snow_thermal = Some(1.0);
    let budget = ohl_wirefe::default_fe_budget();
    let path = ex().join("Structures/type-02.ohls");
    let text = std::fs::read_to_string(&path).unwrap();
    let t = ohl_structures::StructureType::parse(&path, &text).unwrap();
    let dir = ex().join("Structures");
    let lib = ohl_sections::SectionLibrary::default();
    let said = |recipes: &[ohl_structure_loads::LoadCaseRecipe],
                line: &ohl_structure_loads::LineValues| {
        let areas = ohl_structure_link::SectionAreas::new(&t, &text, Some(&dir), &lib);
        let table = ohl_structure_loads::evaluate_with_areas(recipes, &t, line, &areas);
        let cases = ohl_structure_link::cases_to_run(&table, recipes, None);
        let run = ohl_structure_link::analyse_structure(
            &ohl_structure_link::RunInput {
                structure: &t,
                text: &text,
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
        .unwrap();
        let r = run.cases[0].fe.as_ref().unwrap().as_ref().unwrap();
        let n = r.notes.iter().filter(|n| *n == ohl_loads::SNOW_NOT_GIVEN);
        n.count()
    };
    let mut at = |ground: Option<f64>| {
        let s = line.structures.iter_mut().find(|s| s.id == "T2").unwrap();
        s.local.snow_ground = ground;
        let cases = [snow.clone()];
        let loads = ohl_loads::structure_loads(&line, &library, &weather, &cases, &budget).unwrap();
        let recipes = library_recipes(&loads, &weather, &line, "T2");
        let values = ohl_structure_link::line_values(&loads, &line, "T2");
        (recipes, values)
    };
    let (mut recipes, values) = at(None);
    let about = &recipes[0].description;
    assert_eq!(
        about.matches(ohl_loads::SNOW_NOT_GIVEN).count(),
        1,
        "{about}"
    );
    assert_eq!(said(&recipes, &values), 1);
    // A snow load typed in the case since.
    recipes[0].structure.as_mut().unwrap().snow = vec![ohl_structure_loads::SnowLoad {
        load: 1000.0,
        members: ohl_structure_loads::Pick::All,
        factor: 1.0,
    }];
    assert_eq!(said(&recipes, &values), 0);
    // Given on the line.
    let (recipes, values) = at(Some(1500.0));
    assert!(!recipes[0].description.contains(ohl_loads::SNOW_NOT_GIVEN));
    assert!(!recipes[0].structure.as_ref().unwrap().snow.is_empty());
    assert_eq!(said(&recipes, &values), 0);
}

/// A jumper hardly longer than the strings of T2 it hangs between are apart: that
/// its own pull is missing in the loads of T2 comes along with every case of
/// T2, once, in the same words (2026-12-29), and with none of T6. Not with the
/// jumpers' own pull.
#[test]
fn a_jumpers_missing_pull_comes_along_with_the_cases_of_its_structure() {
    let (mut line, library, weather) = example();
    // Two clamps on strings as solved.
    let everyday = weather.iter().find(|w| w.name == "everyday").unwrap();
    let shapes = ohl_line::solve::solve_line(&line, &library, everyday);
    let t2 = line.structures.iter().find(|s| s.id == "T2").unwrap();
    let mut clamps: Vec<(u32, [f64; 3])> = Vec::new();
    for (section, shape) in line.sections.iter().zip(&shapes) {
        for (p, at) in section.points.iter().zip(&shape.as_ref().unwrap().clamps) {
            let wire = t2.wire_at_set(p.set).filter(|_| p.structure == "T2");
            if wire.is_some_and(|w| t2.strings_to(&w.label).next().is_some()) {
                clamps.push((p.set, *at));
            }
        }
    }
    let ((from, a), (to, b)) = (clamps[0], clamps[1]);
    let apart = (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2]);
    let mut jumper = line.jumpers[0].clone();
    jumper.id = "J-T2".into();
    (jumper.length, jumper.sag) = (Some(apart * 1.0005), None);
    jumper.from = ohl_line::JumperEnd::Wire(ohl_line::SectionPoint::new("T2", from));
    jumper.to = ohl_line::JumperEnd::Wire(ohl_line::SectionPoint::new("T2", to));
    line.jumpers.push(jumper);
    // It joins two conductors: they belong to no circuit here.
    for section in &mut line.sections {
        (section.system, section.phase_label) = (None, String::new());
    }
    line.validate().unwrap();
    let cases = ["first", "second"].map(|name| ohl_loads::LoadCase {
        name: name.into(),
        ..ohl_loads::LoadCase::from_weather("everyday")
    });
    let said = |line: &Line, structure: &str| -> Vec<Vec<String>> {
        let cases = structure_cases(&weather, &cases);
        let budget = ohl_loads::default_budget();
        let sent = structure_case_loads(line, &library, cases, &budget).unwrap();
        let v = placed_values_with(&sent, line, structure, "invented");
        assert_eq!(v.library_cases.len(), 2);
        let each = (v.library_cases.iter()).map(std::slice::from_ref);
        each.map(ohl_structure_link::loads_not_safe).collect()
    };
    let at = said(&line, "T2");
    assert_eq!(at[0].len(), 1, "{at:?}");
    assert_eq!(at[0], at[1]);
    let note = &at[0][0];
    assert!(
        note.contains("J-T2: ") && note.contains(" m of wire"),
        "{note}"
    );
    assert!(!note.contains("J-T3-branch"), "{note}");
    assert_eq!(said(&line, "T6"), [Vec::<String>::new(), Vec::new()]);
    line.solver.jumper_loads = ohl_line::JumperLoads::Pull;
    assert_eq!(said(&line, "T2"), [Vec::<String>::new(), Vec::new()]);
}
