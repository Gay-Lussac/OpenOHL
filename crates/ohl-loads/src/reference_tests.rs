// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The reference state of the structures (plan of 2026-11-15, phase 5b)
//! on the example line: none set is the line as before bit for bit; a
//! reference case solved stores its points' moves and draws its bodies;
//! a level-2 solve with it is the coupled solve's with those moves; any
//! edit of what it was solved from makes it stale and unused; a line
//! read again is unchecked (unused) until checked.

use std::path::{Path, PathBuf};
use std::time::Instant;

use ohl_line::reference::{ReferenceStatus, StructureReference};
use ohl_line::solve::SectionShape;
use ohl_line::solve::flexible::CalculationLevel;

use super::reference::{check_reference, fingerprint, reference_bodies, solve_reference};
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

/// Every span's tension and every clamp of `a` and `b` within `tol`
/// (relative on the tension, m on the clamps).
fn close(
    a: &[Result<SectionShape, ohl_line::LineError>],
    b: &[Result<SectionShape, ohl_line::LineError>],
    tol: f64,
) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| match (x, y) {
            (Ok(x), Ok(y)) => {
                x.spans.len() == y.spans.len()
                    && x.spans.iter().zip(&y.spans).all(|(p, q)| {
                        (p.horizontal_tension - q.horizontal_tension).abs()
                            <= tol * p.horizontal_tension.abs().max(1.0)
                            && (0..3).all(|c| (p.low_point[c] - q.low_point[c]).abs() <= tol)
                    })
            }
            (Err(_), Err(_)) => true,
            _ => false,
        })
}

/// The largest difference of a span's lowest point between `a` and `b`,
/// m.
fn largest_change(
    a: &[Result<SectionShape, ohl_line::LineError>],
    b: &[Result<SectionShape, ohl_line::LineError>],
) -> f64 {
    let mut most = 0.0_f64;
    for (x, y) in a.iter().zip(b) {
        let (Ok(x), Ok(y)) = (x, y) else { continue };
        for (p, q) in x.spans.iter().zip(&y.spans) {
            for c in 0..3 {
                most = most.max((p.low_point[c] - q.low_point[c]).abs());
            }
        }
    }
    most
}

/// The whole cycle on the example line in its "high wind" case.
#[test]
fn a_reference_case_solved_kept_used_and_stale() {
    let (line, library, types, sections, weather) = example();
    let budget = ohl_wirefe::default_fe_budget();
    let windy = case(&weather, "high wind");
    let everyday = case(&weather, "everyday");
    let plain_windy = ohl_line::solve::solve_line_with(&line, &library, windy, &budget);
    let plain_everyday = ohl_line::solve::solve_line_with(&line, &library, everyday, &budget);

    // A reference case set, not solved yet: nothing changes, bit for bit,
    // and the results say why.
    let mut set = line.clone();
    set.reference = Some(StructureReference::new("high wind"));
    assert_eq!(
        check_reference(&mut set, &library, &types, &sections, &weather),
        Some(ReferenceStatus::Unchecked)
    );
    assert!(set.reference_in_use().is_none());
    assert_eq!(
        format!("{plain_windy:?}"),
        format!(
            "{:?}",
            ohl_line::solve::solve_line_with(&set, &library, windy, &budget)
        )
    );
    assert!(set.reference_note().unwrap().contains("not solved yet"));

    // Solved: the flexible structures' points moved and kept, the others
    // listed rigid, their bodies deflected.
    let started = Instant::now();
    let solved = solve_reference(
        &set,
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
    eprintln!(
        "reference solve, example line, \"high wind\": {:.0?} (setup {:.0?}, coupled solve \
         {:.0?} in {} passes, bodies {:.0?})",
        started.elapsed(),
        solved.setup,
        solved.solve,
        solved.state.passes,
        solved.drawing
    );
    let state = &solved.state;
    assert_eq!(state.level, 3);
    let mut flexible: Vec<&str> = state.points.iter().map(|p| p.structure.as_str()).collect();
    flexible.dedup();
    assert_eq!(flexible, ["T2", "T4", "T6"], "{:?}", state.rigid);
    let rigid: Vec<&str> = state.rigid.iter().map(|r| r.structure.as_str()).collect();
    assert_eq!(rigid, ["T1", "T3", "T5", "T7"]);
    // Leeward (to the left of the line): the pole's top by decimetres.
    let local = super::reference::moves_in_structure_axes(&set, state);
    for (s, l, u) in &local {
        let least = if s == "T6" { 0.1 } else { 0.005 };
        assert!(u[0] < -least, "{s} {l}: {u:?}");
    }
    assert!(
        solved.bodies_failed.is_empty(),
        "{:?}",
        solved.bodies_failed
    );
    assert_eq!(
        solved.bodies.keys().map(String::as_str).collect::<Vec<_>>(),
        ["T2", "T4", "T6"]
    );
    for (id, body) in &solved.bodies {
        let point_most = local
            .iter()
            .filter(|(s, _, _)| s == id)
            .map(|(_, _, u)| (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt())
            .fold(0.0, f64::max);
        // The body moves about as its points (they are on it).
        let most = body.largest();
        assert!(
            most > 0.5 * point_most && most < 2.0 * point_most,
            "{id}: body {most} against points {point_most}"
        );
    }
    let t6 = &solved.bodies["T6"];
    assert!(!t6.pole.is_empty() && t6.joints.is_empty());
    assert!(!solved.bodies["T2"].joints.is_empty());

    // Kept with the line and checked: current, used.
    let mut kept = set.clone();
    kept.reference.as_mut().unwrap().state = Some(state.clone());
    assert_eq!(
        check_reference(&mut kept, &library, &types, &sections, &weather),
        Some(ReferenceStatus::Current)
    );
    assert!(kept.reference_in_use().is_some());
    assert!(
        kept.reference_note()
            .unwrap()
            .starts_with("structures as deflected in case \"high wind\" (calculation level 3)")
    );

    // A level-2 solve in the reference case with the state in use: the
    // coupled solve's with those moves (its converged pass).
    let with = ohl_line::solve::solve_line_with(&kept, &library, windy, &budget);
    let coupled = crate::prepare_check_level(
        &line,
        &library,
        &types,
        &sections,
        std::slice::from_ref(windy),
        CalculationLevel::Linear,
        &budget,
        None,
        None,
    )
    .solve(&line, &library, windy, &budget);
    let coupled = coupled.flexible().unwrap();
    assert!(
        close(&with, coupled, 1e-6),
        "level 2 with the reference against level 3"
    );
    assert!(
        !close(&with, &plain_windy, 1e-6),
        "the moves change the solve"
    );
    // Another case keeps the reference lean (not its own).
    let other = ohl_line::solve::solve_line_with(&kept, &library, everyday, &budget);
    let lean = largest_change(&other, &plain_everyday);
    assert!(lean > 1e-3, "everyday with the high wind's lean: {lean}");
    // Its time: a level-2 solve (the same solve, points moved).
    // The levels 3 and 4 do not take it: the coupled solve on the line
    // with the state in use is the one without.
    let level3 = crate::prepare_check_level(
        &kept,
        &library,
        &types,
        &sections,
        std::slice::from_ref(windy),
        CalculationLevel::Linear,
        &budget,
        None,
        None,
    );
    let at3 = level3.solve(&kept, &library, windy, &budget);
    assert_eq!(format!("{:?}", at3.rigid), format!("{plain_windy:?}"));
    assert!(close(at3.flexible().unwrap(), coupled, 1e-9));
    assert!(
        level3
            .notes(&LevelTally::default(), None)
            .iter()
            .any(|n| n.contains("not used at calculation level 3"))
    );
    // The structure loads keep the structures as drawn, said.
    let loads_cases = vec![LoadCase::from_weather("high wind")];
    let as_kept = structure_loads(&kept, &library, &weather, &loads_cases, &budget).unwrap();
    let as_drawn = structure_loads(&line, &library, &weather, &loads_cases, &budget).unwrap();
    assert_eq!(
        format!("{:?}", as_kept[0].loads),
        format!("{:?}", as_drawn[0].loads)
    );
    assert!(
        as_kept[0]
            .notes
            .iter()
            .any(|n| n.contains("the structure loads keep the structures as drawn")),
        "{:?}",
        as_kept[0].notes
    );

    // Stale on any edit of what it was solved from, and not used then:
    // the structures as drawn, bit for bit, said.
    let stale = |mut l: Line,
                 library: &ohl_cables::Library,
                 sections: &ohl_sections::SectionLibrary,
                 weather: &[WeatherCase],
                 what: &str| {
        let status = check_reference(&mut l, library, &types, sections, weather);
        match &status {
            Some(ReferenceStatus::Stale(why)) => assert!(why.contains(what), "{why}"),
            other => panic!("{what}: {other:?}"),
        }
        assert!(l.reference_in_use().is_none());
        assert!(l.reference_note().unwrap().contains("out of date"));
        let mut drawn = l.clone();
        drawn.reference = None;
        let w = weather.iter().find(|w| w.name == "everyday").unwrap();
        assert_eq!(
            format!(
                "{:?}",
                ohl_line::solve::solve_line_with(&l, library, w, &budget)
            ),
            format!(
                "{:?}",
                ohl_line::solve::solve_line_with(&drawn, library, w, &budget)
            )
        );
    };
    // A structure turned.
    let mut edited = kept.clone();
    edited.structures[1].orientation_deg += 1.0;
    stale(edited, &library, &sections, &weather, "the line");
    // A wire's library entry (here: gone).
    stale(
        kept.clone(),
        &ohl_cables::Library::default(),
        &sections,
        &weather,
        "the wires",
    );
    // The structures' cross-sections.
    let other_sections = ohl_sections::SectionLibrary::load(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../libraries/sections/example-sections.ohlsec"),
    )
    .unwrap();
    stale(
        kept.clone(),
        &library,
        &other_sections,
        &weather,
        "the structures",
    );
    // The case's weather (its loads).
    let mut stronger = weather.clone();
    for w in &mut stronger {
        if w.name == "high wind" {
            w.wind_pressure = ohl_core::units::Stress::from_pascals(w.wind_pressure.si() + 50.0);
        }
    }
    stale(
        kept.clone(),
        &library,
        &sections,
        &stronger,
        "the reference case's weather",
    );
    // Another reference case.
    let mut moved_case = kept.clone();
    moved_case.reference.as_mut().unwrap().case = "everyday".into();
    stale(
        moved_case,
        &library,
        &sections,
        &weather,
        "solved in case \"high wind\"",
    );
    // A structure dragged (in memory only).
    let mut dragged = kept.clone();
    dragged.reference_stale("a structure being moved");
    assert!(dragged.reference_in_use().is_none());

    // The file: version 22 with a reference, read back unchecked (not
    // used) until checked again; the bodies drawn again from it.
    let text = kept.to_json();
    assert!(text.contains("\"version\": 22"), "{}", &text[..80]);
    let mut back = Line::from_json(&text).unwrap();
    assert_eq!(back.reference, kept.reference);
    assert_eq!(
        back.reference.as_ref().unwrap().status,
        ReferenceStatus::Unchecked
    );
    assert!(back.reference_in_use().is_none());
    assert!(
        back.reference_note()
            .unwrap()
            .contains("not checked against the structure and wire libraries")
    );
    check_reference(&mut back, &library, &types, &sections, &weather);
    assert!(back.reference_in_use().is_some());
    let (bodies, failed) = reference_bodies(&back, &types, &sections, state, &weather);
    assert!(failed.is_empty(), "{failed:?}");
    assert_eq!(bodies, solved.bodies);
    // A line without one is written as before.
    assert!(!line.to_json().contains("\"version\": 22"));
}

/// The structures' part of the fingerprint as it was made before
/// 2026-11-29, verbatim (what the states stored before hold).
fn structures_before(
    line: &Line,
    types: &ohl_structures::StructureLibrary,
    sections: &ohl_sections::SectionLibrary,
) -> String {
    let mut structures = ohl_line::reference::StableHash::default();
    let mut used: Vec<&str> = line
        .structures
        .iter()
        .filter_map(|s| s.structure_type.as_deref())
        .collect();
    used.sort_unstable();
    used.dedup();
    for id in used {
        let Some(t) = types.get(id) else {
            structures.debug(&(id, "not in the library"));
            continue;
        };
        structures.debug(t);
        let dir = types
            .path(id)
            .and_then(std::path::Path::parent)
            .map(std::path::Path::to_path_buf)
            .unwrap_or_default();
        if let Some(file) = &t.model {
            match std::fs::read(dir.join(file)) {
                Ok(bytes) => structures.bytes(&bytes),
                Err(e) => structures.debug(&e.kind()),
            }
        } else if t.members_designed()
            && let Some(path) = types.path(id)
            && let Ok(bytes) = std::fs::read(path)
        {
            structures.bytes(&bytes);
        }
        structures.debug(&ohl_structures_fe::pole::structure_pole(
            t,
            &dir,
            sections,
            ohl_member_check::load_values::wind(),
        ));
    }
    structures.debug(sections);
    structures.hex()
}

/// The fingerprint with its structures' part kept
/// ([`fingerprint_kept`](super::reference::fingerprint_kept), decided
/// 2026-11-29) is the fingerprint of before, bit for bit: on the example
/// line in every weather case, on the line with a type left out and with
/// a structure without type, kept and made again; a state stored before
/// (its part pinned, made by the code of before) stays current. The part
/// is made again when the line places other types or the cross-sections
/// differ.
#[test]
fn the_fingerprint_kept_is_the_fingerprint_of_before() {
    use super::reference::{StructuresPart, fingerprint, fingerprint_kept};
    let (line, library, types, sections, weather) = example();
    // A pole and a cross-section library too (the parts it hashes).
    let with_sections = ohl_sections::SectionLibrary::load(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/sections"),
    )
    .unwrap_or_default();
    let mut fewer = line.clone();
    fewer.structures[0].structure_type = None;
    let mut part = StructuresPart::default();
    for (l, s) in [
        (&line, &sections),
        (&line, &with_sections),
        (&fewer, &sections),
        (&line, &sections),
    ] {
        for w in &weather {
            let old = fingerprint(l, &library, &types, s, w);
            let kept = fingerprint_kept(l, &library, &types, s, w, &mut part);
            assert_eq!(kept, old, "{}", w.name);
            assert_eq!(old.structures, structures_before(l, &types, s));
        }
    }
    // Pinned: the part of the example line as the code of before made it
    // (a state stored then holds it).
    assert_eq!(
        StructuresPart::default().of(&line, &types, &sections),
        PINNED_BEFORE
    );
}

/// The reference solve's deflected bodies come from the models its setup
/// read (2026-11-29: before, the models were read a second time for
/// them): the models read once, and the same bodies, bit for bit, as made
/// from the models read again ([`reference_bodies`], the way of before),
/// at levels 3 and 4 in every weather case of the example line.
#[test]
fn the_reference_bodies_from_the_setups_models_are_those_of_before() {
    let (line, library, types, sections, weather) = example();
    for level in [
        ohl_line::StructuresInSolve::Linear,
        ohl_line::StructuresInSolve::Full,
    ] {
        let mut l = line.clone();
        l.solver.structures = level;
        for w in &weather {
            crate::analysis::LOADS.with(|n| n.set(0));
            let Ok(solved) = solve_reference(
                &l,
                &library,
                &types,
                &sections,
                &weather,
                &w.name,
                &ohl_wirefe::default_fe_budget(),
                None,
                None,
            ) else {
                continue;
            };
            assert_eq!(
                crate::analysis::LOADS.with(std::cell::Cell::get),
                1,
                "the models read once"
            );
            let (bodies, failed) = reference_bodies(&l, &types, &sections, &solved.state, &weather);
            assert!(!bodies.is_empty(), "{}", w.name);
            assert_eq!(
                format!("{:?}", solved.bodies),
                format!("{bodies:?}"),
                "{level:?} {}",
                w.name
            );
            assert_eq!(solved.bodies_failed, failed);
        }
    }
}

/// The part pinned (see above). Renewed when the insulators gained the kind
/// of their ratings (2026-12-08) and when the structure types gained their
/// crossing bolts (2026-12-10, structure file version 39) and their leg
/// extensions (2026-12-13, structure file version 40; with the types'
/// empty `leg_extensions` left out of their text, the part of before came
/// out, checked): the types are hashed field by field, so a state stored
/// before has another part and is solved again once (the safe side). Again
/// 2026-12-22: the example's own file `type-02.ohls` gained the buckling
/// lengths of its long members (with the file of before, the part of before
/// came out, checked). Again 2026-12-25: a member gained what it was cut from
/// (`cut_from`, structure file version 42; with the empty field left out of
/// the types' text, the part of before came out, checked). Again 2026-12-26:
/// a string gained its ice diameter (`ice_diameter`, structure file version
/// 43; with the empty field left out of the types' text, the part of before
/// came out, checked). Again 2026-12-27: a type gained its equipment
/// (`equipment`, structure file version 44; with the empty field left out of
/// the types' text, the part of before came out, checked). Again 2026-12-28:
/// a string gained its deflection (`deflection`, structure file version 45;
/// with the empty field left out of the types' text, the part of before came
/// out, checked).
const PINNED_BEFORE: &str = "16d06710bdb1b6539890a23b1cdc1517";

/// A state solved with a wire after creep is out of date when the weather of
/// the creep case changes, and says so (2026-12-23: before, it stayed in use);
/// a line whose wires are all as strung keeps no such part, whatever its
/// criteria name, and its state stays current.
#[test]
fn a_changed_creep_or_load_case_makes_the_state_out_of_date() {
    let (mut line, library, types, sections, weather) = example();
    let w = case(&weather, "high wind");
    line.creep_stretch.creep_case = Some("everyday".into());
    line.creep_stretch.load_cases = vec!["high wind".into()];
    line.set_weather_cases(&weather);
    assert!(!line.has_final_wires());
    let of = |l: &Line| fingerprint(l, &library, &types, &sections, w);
    assert_eq!(of(&line).stretch, "");

    line.sections[0].calculation = ohl_line::condition::Calculation::CREEP_FE;
    let solved = of(&line);
    assert!(!solved.stretch.is_empty());
    // As a state solved now, without solving it: only its fingerprint counts.
    let state = ohl_line::reference::ReferenceState {
        case: "high wind".into(),
        level: 3,
        fingerprint: solved.clone(),
        points: Vec::new(),
        rigid: Vec::new(),
        notes: Vec::new(),
        passes: 1,
        seconds: 0.0,
        sections: Default::default(),
        structure_cases: Default::default(),
    };
    let mut kept = line.clone();
    kept.reference = Some(StructureReference::new("high wind"));
    kept.reference.as_mut().unwrap().state = Some(state);
    let status = |l: &Line, weather: &[WeatherCase]| {
        let mut l = l.clone();
        l.set_weather_cases(weather);
        check_reference(&mut l, &library, &types, &sections, weather).unwrap()
    };
    assert_eq!(status(&kept, &weather), ReferenceStatus::Current);

    // The creep case 5 °C warmer: the reference case itself is unchanged.
    let mut warmer = weather.clone();
    let c = warmer.iter_mut().find(|w| w.name == "everyday").unwrap();
    c.temperature = ohl_core::units::Temperature::from_celsius(c.temperature.celsius() + 5.0);
    let ReferenceStatus::Stale(why) = status(&kept, &warmer) else {
        panic!("still in use")
    };
    assert!(
        why.starts_with("the weather of the creep and load cases"),
        "{why}"
    );
    // A case gone counts, too; one no criterion names does not.
    let gone: Vec<WeatherCase> = (weather.iter().filter(|w| w.name != "everyday"))
        .cloned()
        .collect();
    assert_ne!(status(&kept, &gone), ReferenceStatus::Current);
    let mut other = weather.clone();
    other.push(WeatherCase {
        name: "another".into(),
        ..w.clone()
    });
    assert_eq!(status(&kept, &other), ReferenceStatus::Current);

    // A state solved before there was this part: out of date once.
    let mut old = kept.clone();
    let part = |l: &mut Line, to: &str| {
        let r = l.reference.as_mut().unwrap();
        r.state.as_mut().unwrap().fingerprint.stretch = to.into();
    };
    part(&mut old, "");
    assert_ne!(status(&old, &weather), ReferenceStatus::Current);
    // Written as version 30 only with it, and read back.
    let text = kept.to_json();
    assert!(text.contains("\"version\": 30,") && text.contains("\"stretch\""));
    assert_eq!(Line::from_json(&text).unwrap().reference, kept.reference);
    let text = old.to_json();
    assert!(text.contains("\"version\": 22,") && !text.contains("\"stretch\""));

    // Every wire as strung: the state of before stays current.
    let mut plain = old;
    plain.sections[0].calculation = Default::default();
    let now = of(&plain);
    let r = plain.reference.as_mut().unwrap();
    r.state.as_mut().unwrap().fingerprint = now;
    assert_eq!(status(&plain, &weather), ReferenceStatus::Current);
    assert_eq!(status(&plain, &warmer), ReferenceStatus::Current);

    // A route's own case, which the line does not name.
    let mut own = kept.clone();
    let mut p = own.parameters();
    p.creep_stretch.creep_case = Some("cold".into());
    own.routes[0].parameters = Some(p);
    let mut with_cold = weather.clone();
    with_cold.push(WeatherCase::still(
        "cold",
        ohl_core::units::Temperature::from_celsius(-20.0),
    ));
    own.set_weather_cases(&with_cold);
    let fresh = of(&own);
    let state = own.reference.as_mut().unwrap().state.as_mut().unwrap();
    state.fingerprint = fresh;
    assert_eq!(status(&own, &with_cold), ReferenceStatus::Current);
    with_cold.last_mut().unwrap().temperature = ohl_core::units::Temperature::from_celsius(-25.0);
    assert!(matches!(
        status(&own, &with_cold),
        ReferenceStatus::Stale(_)
    ));
}
