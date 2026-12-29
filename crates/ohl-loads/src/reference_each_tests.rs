// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The reference state with each section in its own case (decided
//! 2026-11-29) on the example line: one case for all is the one case's
//! solve bit for bit; sections in different cases are each solved in
//! their own; the state solved, kept, checked current, out of date when
//! a section takes another case, has none, or a case's weather changed;
//! written as line file version 24 and read back current; a line of one
//! case written as before.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use ohl_line::reference::{ReferenceStatus, StructureReference};
use ohl_line::solve::LineCases;

use super::reference::{
    check_reference_own, reference_bodies, solve_reference, solve_reference_each_section,
};
use super::*;

fn ex() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/synthetic-line")
}

fn example() -> (
    Line,
    ohl_cables::Library,
    ohl_structures::StructureLibrary,
    ohl_sections::SectionLibrary,
    Vec<WeatherCase>,
) {
    let types = ohl_structures::StructureLibrary::load_dir(&ex().join("Structures")).unwrap();
    let line = Line::load(&ex().join("synthetic-line-typed.ohl.json"))
        .unwrap()
        .resolve(&types, &ohl_structures::InsulatorLibrary::default())
        .unwrap();
    let library = ohl_cables::Library::load(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"),
    )
    .unwrap();
    let weather = ohl_weather::WeatherCases::load(&ex().join("weather-cases.ohlwc"))
        .unwrap()
        .cases;
    (
        line,
        library,
        types,
        ohl_sections::SectionLibrary::default(),
        weather,
    )
}

fn case<'a>(weather: &'a [WeatherCase], name: &str) -> &'a WeatherCase {
    weather.iter().find(|w| w.name == name).unwrap()
}

/// The example's sections in their own cases: S1 "high wind", S2
/// "everyday", S3 "max temperature".
fn own() -> BTreeMap<String, String> {
    [
        ("S1", "high wind"),
        ("S2", "everyday"),
        ("S3", "max temperature"),
    ]
    .into_iter()
    .map(|(s, c)| (s.to_owned(), c.to_owned()))
    .collect()
}

/// A section too slack for its suspension clamps (S1 with 2 000 N, 2026-12-29)
/// is not drawn as solved in the state, in one case and in its own; the state
/// says that the structures are deflected by the forces of less wire.
#[test]
fn a_section_that_lost_wire_is_not_solved_in_the_state() {
    let (mut line, library, types, sections, weather) = example();
    line.sections[0].stringing = ohl_line::Stringing::tension(2000.0, 15.0);
    let budget = ohl_wirefe::default_fe_budget();
    let rest = (&line, &library, &types, &sections, &weather[..], &budget);
    let (l, w, t, s, c, b) = rest;
    let one = solve_reference(l, w, t, s, c, "everyday", b, None, None).unwrap();
    let each = solve_reference_each_section(l, w, t, s, c, &own(), b, None, None).unwrap();
    for r in [one, each] {
        let solved: Vec<bool> = r.sections.iter().map(Result::is_ok).collect();
        assert_eq!(solved, [false, true, true]);
        let said = |n: &&String| {
            n.contains("section S1 short of wire: NOT ON THE SAFE SIDE")
                && n.contains("of wire are missing in it")
        };
        let notes = &r.state.notes;
        assert_eq!(notes.iter().filter(said).count(), 1, "{notes:?}");
    }
}

/// The reference state's jumpers, solved side by side with the line's
/// lookups opened once and taken by each thread (O17, item 14's question
/// 31, 2026-12-11), are those solved with every lookup searched as before,
/// bit for bit (and so are its sections): the example line, its sections
/// in their own cases.
#[test]
fn the_reference_jumpers_as_searched() {
    let (line, library, types, sections, weather) = example();
    let budget = ohl_wirefe::default_fe_budget();
    let solve = || {
        let r = solve_reference_each_section(
            &line,
            &library,
            &types,
            &sections,
            &weather,
            &own(),
            &budget,
            None,
            None,
        )
        .unwrap();
        assert!(!r.jumpers.is_empty());
        format!("{:?}\n{:?}", r.jumpers, r.sections)
    };
    let looked = solve();
    assert!(looked == ohl_line::lookups::searched(solve));
}

/// Its jumpers are solved under the parameters of the section at their first
/// end, as every weather case draws them (2026-12-28; before, the line's own).
#[test]
fn the_reference_jumpers_are_under_their_routes_parameters() {
    let (mut line, library, types, sections, weather) = example();
    let mut p = line.parameters();
    p.defaults.jumper_stiffness_factor *= 0.2;
    p.solver.wind.law = ohl_weather::ObliqueLaw::Projected;
    line.solver.wind.law = ohl_weather::ObliqueLaw::CrossFlow;
    line.routes[1].parameters = Some(p.clone());
    let budget = ohl_wirefe::default_fe_budget();
    // From S3 (T3, T6, T7) to S1.
    let theirs = ["T3", "T6", "T7"];
    for (on_branch, turned) in [
        (&["T1", "T2", "T3", "T4", "T5", "T6", "T7"][..], false),
        (&theirs[..], false),
        (&theirs[..], true),
        (&[][..], false),
    ] {
        let mut line = line.clone();
        for s in &mut line.structures {
            let branch = on_branch.contains(&s.id.as_str());
            s.routes = vec![line.routes[usize::from(branch)].id.clone()];
        }
        if turned {
            let j = &mut line.jumpers[0];
            std::mem::swap(&mut j.from, &mut j.to);
        }
        let r = solve_reference_each_section(
            &line,
            &library,
            &types,
            &sections,
            &weather,
            &own(),
            &budget,
            None,
            None,
        )
        .unwrap();
        let shapes: Vec<_> = r.sections.iter().map(|s| s.clone().unwrap()).collect();
        let j = &line.jumpers[0];
        let of = |section: &str| line.sections.iter().position(|s| s.id == section).unwrap();
        let from = if turned { "S1" } else { "S3" };
        let sets = line.parameter_sets();
        let governing = sets.sets[sets.governing(of(from))].0.clone();
        let solve = |p: &ohl_line::parameters::Parameters| {
            let under = line.with_parameters(p);
            let c = case(&weather, &own()[from]);
            ohl_line::jumper::solve_one_jumper(&under, &library, c, &shapes, j).unwrap()
        };
        let drawn = r.jumpers[0].1.clone().unwrap();
        let other = if governing == p {
            line.parameters()
        } else {
            p.clone()
        };
        for (words, s) in [
            ("drawn", &drawn),
            ("its route's", &solve(&governing)),
            ("the other's", &solve(&other)),
        ] {
            println!(
                "{on_branch:?} from {from}, {words}: length {:.4} m, sag {:.3} m, {:.1} N",
                s.unstressed_length, s.sag, s.max_tension
            );
        }
        assert_eq!(format!("{drawn:?}"), format!("{:?}", solve(&governing)));
        assert_ne!(format!("{drawn:?}"), format!("{:?}", solve(&other)));
    }
}

#[test]
fn a_line_solved_in_its_sections_cases() {
    let (line, library, _, _, weather) = example();
    let budget = ohl_wirefe::default_fe_budget();
    let windy = case(&weather, "high wind");
    // One case for all: the one case's solve, bit for bit.
    let plain = ohl_line::solve::solve_line_with(&line, &library, windy, &budget);
    let uniform = LineCases::uniform(windy.clone())
        .with_section(0, windy.clone())
        .with_section(2, windy.clone());
    assert!(uniform.is_uniform());
    assert_eq!(
        format!("{plain:?}"),
        format!(
            "{:?}",
            ohl_line::solve::solve_line_cases(&line, &library, &uniform, &budget)
        )
    );
    // Each section in its own case: each as the line solved in its case
    // (no section shares an assembly; the jumper's estimate on each clamp
    // in that clamp's section's case).
    let mut cases = LineCases::uniform(windy.clone());
    for (k, s) in line.sections.iter().enumerate() {
        cases = cases.with_section(k, case(&weather, &own()[&s.id]).clone());
    }
    assert!(!cases.is_uniform());
    assert!(cases.group_cases(&line).is_empty());
    let mixed = ohl_line::solve::solve_line_cases(&line, &library, &cases, &budget);
    for (k, s) in line.sections.iter().enumerate() {
        let alone = ohl_line::solve::solve_line_with(&line, &library, cases.of(k), &budget);
        assert_eq!(
            format!("{:?}", mixed[k]),
            format!("{:?}", alone[k]),
            "{} in its case \"{}\"",
            s.id,
            cases.of(k).name
        );
    }
}

/// The whole cycle with each section in its own case.
#[test]
fn each_section_in_its_own_case_solved_kept_and_stale() {
    let (line, library, types, sections, weather) = example();
    let budget = ohl_wirefe::default_fe_budget();

    // Every section in one case: the state of that case, bit for bit.
    let all_windy: BTreeMap<String, String> = line
        .sections
        .iter()
        .map(|s| (s.id.clone(), "high wind".to_owned()))
        .collect();
    let one = solve_reference(
        &line,
        &library,
        &types,
        &sections,
        &weather,
        "high wind",
        &budget,
        None,
        None,
    )
    .unwrap();
    let same = solve_reference_each_section(
        &line, &library, &types, &sections, &weather, &all_windy, &budget, None, None,
    )
    .unwrap();
    assert_eq!(same.state.points, one.state.points, "bit for bit");
    assert_eq!(format!("{:?}", same.bodies), format!("{:?}", one.bodies));

    // A section without a case: refused, listed.
    let mut short = own();
    short.remove("S3");
    let refused = solve_reference_each_section(
        &line, &library, &types, &sections, &weather, &short, &budget, None, None,
    )
    .unwrap_err();
    assert!(
        refused.contains("no display case for section(s) S3"),
        "{refused}"
    );

    // Each in its own.
    let started = Instant::now();
    let solved = solve_reference_each_section(
        &line,
        &library,
        &types,
        &sections,
        &weather,
        &own(),
        &budget,
        None,
        None,
    )
    .unwrap();
    eprintln!(
        "reference solve, example line, each section's own case (3 cases): {:.0?} (setup \
         {:.0?}, coupled solve {:.0?} in {} passes, bodies {:.0?})",
        started.elapsed(),
        solved.setup,
        solved.solve,
        solved.state.passes,
        solved.drawing
    );
    let state = &solved.state;
    assert!(state.each_section());
    assert_eq!(state.sections, own());
    assert!(state.case.is_empty());
    assert_eq!(state.named(), "each section's own case (3 different cases)");
    // T2 and T4 hold S1 (high wind) and S2 (everyday): the wind deflects
    // them most; T6 holds S3 alone.
    assert_eq!(state.structure_cases["T2"], "high wind");
    assert_eq!(state.structure_cases["T4"], "high wind");
    assert_eq!(state.structure_cases["T6"], "max temperature");
    assert!(
        state
            .notes
            .iter()
            .any(|n| n.starts_with("T2: between sections in different cases")),
        "{:?}",
        state.notes
    );
    // Not the state of one case.
    assert_ne!(state.points, one.state.points);
    assert!(
        solved.bodies_failed.is_empty(),
        "{:?}",
        solved.bodies_failed
    );
    assert_eq!(solved.bodies.len(), 3);
    // Its bodies made again from the stored state: the same.
    let (bodies, failed) = reference_bodies(&line, &types, &sections, state, &weather);
    assert!(failed.is_empty(), "{failed:?}");
    assert_eq!(format!("{bodies:?}"), format!("{:?}", solved.bodies));

    // Kept with the line and checked: current.
    let mut kept = line.clone();
    kept.reference = Some(StructureReference {
        state: Some(state.clone()),
        ..StructureReference::each_section()
    });
    let check = |l: &mut Line, w: &[WeatherCase], own: Option<&BTreeMap<String, String>>| {
        check_reference_own(
            l,
            &library,
            &types,
            &sections,
            w,
            &mut Default::default(),
            own,
        )
    };
    assert_eq!(
        check(&mut kept, &weather, None),
        Some(ReferenceStatus::Current)
    );
    assert_eq!(
        check(&mut kept, &weather, Some(&own())),
        Some(ReferenceStatus::Current)
    );
    assert!(kept.reference_in_use().is_some());
    let note = kept.reference_note().unwrap();
    assert!(
        note.starts_with(
            "structures as deflected in each section's own case (3 different cases) \
             (calculation level 3)"
        ),
        "{note}"
    );
    assert!(note.contains("NOT ON THE SAFE SIDE"), "{note}");

    // A section's display case changed: out of date, said with which.
    let mut other = own();
    other.insert("S2".into(), "glaze ice".into());
    let Some(ReferenceStatus::Stale(why)) = check(&mut kept, &weather, Some(&other)) else {
        panic!("not out of date");
    };
    assert!(
        why.contains("the display case of section(s) S2 now \"glaze ice\", solved in \"everyday\""),
        "{why}"
    );
    assert!(kept.reference_in_use().is_none());
    // A section without one: out of date.
    let Some(ReferenceStatus::Stale(why)) = check(&mut kept, &weather, Some(&short)) else {
        panic!("not out of date");
    };
    assert!(why.contains("no display case for section(s) S3"), "{why}");
    // A case's weather changed: out of date, naming it.
    let mut warmer = weather.clone();
    for w in &mut warmer {
        if w.name == "everyday" {
            w.temperature =
                ohl_core::units::Temperature::from_celsius(w.temperature.celsius() + 1.0);
        }
    }
    let Some(ReferenceStatus::Stale(why)) = check(&mut kept, &warmer, None) else {
        panic!("not out of date");
    };
    assert_eq!(
        why,
        "the weather of case \"everyday\" changed since it was solved"
    );
    // Back: current again.
    assert_eq!(
        check(&mut kept, &weather, None),
        Some(ReferenceStatus::Current)
    );
    // The setting now one case: out of date, said.
    let mut one_case = kept.clone();
    one_case.reference.as_mut().unwrap().each_section = false;
    one_case.reference.as_mut().unwrap().case = "high wind".into();
    let Some(ReferenceStatus::Stale(why)) = check(&mut one_case, &weather, None) else {
        panic!("not out of date");
    };
    assert!(
        why.starts_with("solved in each section's own case"),
        "{why}"
    );

    // Written as line file version 24, read back current.
    let text = kept.to_json();
    assert!(text.contains("\"version\": 24"), "version");
    assert!(text.contains("\"each_section\": true"));
    assert!(text.contains("\"structure_cases\""));
    let mut back = Line::from_json(&text).unwrap();
    assert_eq!(back.reference, kept.reference);
    assert_eq!(back.reference_in_use(), None, "unchecked when read");
    assert_eq!(
        check(&mut back, &weather, None),
        Some(ReferenceStatus::Current)
    );
    assert_eq!(back.to_json(), text, "written again bit for bit");

    // A reference of one case: written as before (no new field), read and
    // written bit for bit.
    let mut single = line.clone();
    single.reference = Some(StructureReference {
        state: Some(one.state.clone()),
        ..StructureReference::new("high wind")
    });
    let text = single.to_json();
    assert!(text.contains("\"version\": 22"), "version 22");
    for field in ["each_section", "structure_cases", "\"cases\""] {
        assert!(!text.contains(field), "{field}");
    }
    assert_eq!(Line::from_json(&text).unwrap().to_json(), text);
}

/// A section's own conditions (decided 2026-12-06), formed once for the
/// case "Each section's own case" and the reference state: the first
/// display case; else still air without ice; the display temperature in
/// place of the case's conductor temperature; a name not among the cases
/// and a section with neither listed, in the line's case when one is
/// given, else left out. Two sections of one temperature share its case.
#[test]
fn a_sections_own_conditions_formed_once() {
    use super::reference::section_conditions;
    let (mut line, _, _, _, weather) = example();
    line.sections[0].display_cases = vec!["high wind".into(), "everyday".into()];
    line.sections[1].display_temperature_c = Some(26.5);
    line.sections[2].display_cases = vec!["no such case".into()];
    let c = section_conditions(&line, &weather, None);
    assert_eq!(c.own["S1"], "high wind");
    assert_eq!(c.own["S2"], "still air at 26.5 °C");
    assert!(!c.own.contains_key("S3"));
    assert_eq!(c.unknown, [("S3".to_owned(), "no such case".to_owned())]);
    assert!(c.without.is_empty());
    assert_eq!(c.different(), 2);
    let still = case(&c.weather, "still air at 26.5 °C");
    assert_eq!(still.temperature.celsius(), 26.5);
    assert_eq!(still.wind_pressure.si(), 0.0);
    assert_eq!(still.ice_thickness.si(), 0.0);
    assert!(still.ice_load.is_none());
    assert_eq!(c.weather.len(), weather.len() + 1);
    let notes = c.notes().join("\n");
    assert!(notes.contains("no such case"), "{notes}");
    // In the line's case when one is given (said).
    let everyday = case(&weather, "everyday").clone();
    let c = section_conditions(&line, &weather, Some(&everyday));
    assert_eq!(c.own["S3"], "everyday");
    assert_eq!(c.line_case.as_deref(), Some("everyday"));
    // A display case with a temperature: its conductor temperature
    // replaced, nothing else; two sections of one temperature, one case.
    line.sections[0].display_temperature_c = Some(40.0);
    line.sections[2].display_cases.clear();
    line.sections[2].display_temperature_c = Some(26.5);
    let c = section_conditions(&line, &weather, None);
    assert_eq!(c.own["S1"], "high wind at 40 °C");
    assert_eq!(c.own["S3"], "still air at 26.5 °C");
    let hot = case(&c.weather, "high wind at 40 °C");
    let windy = case(&weather, "high wind");
    assert_eq!(hot.temperature.celsius(), 40.0);
    assert_eq!(hot.wind_pressure.si(), windy.wind_pressure.si());
    assert_eq!(c.weather.len(), weather.len() + 2);
    assert!(c.notes().is_empty(), "{:?}", c.notes());
}
