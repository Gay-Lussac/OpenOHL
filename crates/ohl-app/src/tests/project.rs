// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests: weather cases shown, the project's libraries, project lines,
//! jumpers added, defaults in the tables.

use super::*;

/// View › Display weather cases: two cases ticked for every section
/// (the Sections table's display cases kept, not used); the strings are
/// drawn to their clamp in each; a case with wind is drawn from both
/// sides (decided 2026-11-16: no side to choose).
#[test]
fn several_weather_cases_are_shown_for_the_whole_line() {
    let mut model = synthetic();
    // A section's own display case, set in the Sections table before.
    model.display_at("S1", &[0]);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let strings = |h: &mut Harness<'_, App>| {
        let r = h.state_mut().ready().unwrap();
        crate::scene::layer(
            &r.model,
            crate::scene::Layer::Structures,
            r.case,
            &Selection::None,
        )
        .counts()
        .0
    };
    let one = strings(&mut harness);
    // No weather button on the quick bar any more: the View menu.
    assert!(harness.query_by_label_contains("Weather: ").is_none());
    // Only in the View menu.
    for menu in ["Sections", "Criteria"] {
        crate::tests::line_menu(&mut harness, menu);
        assert!(
            harness.query_by_label("Display weather cases…").is_none(),
            "{menu}"
        );
        harness.key_press(egui::Key::Escape);
        harness.run();
    }
    harness.get_by_label("View").click();
    harness.run();
    harness
        .query_all_by_label("Display weather cases…")
        .last()
        .unwrap()
        .click();
    harness.run();
    harness.get_by_label("Display weather cases");
    // Named with its wind as shown (2026-11-15).
    harness
        .get_by_label("high wind — from the right (90°)")
        .click();
    harness.run();
    harness.get_by_label("Apply").click();
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        let wind = r
            .model
            .cases
            .iter()
            .position(|c| c.case.name == "high wind")
            .unwrap();
        assert_eq!(r.model.shown(r.case), vec![0, wind]);
        assert_eq!(r.model.section_cases("S2", 0), vec![0, wind]);
        // The Sections table is not changed, its case not used.
        assert_eq!(r.model.display_cases().get("S1"), Some(&vec![0]));
        assert_eq!(r.model.section_cases("S1", 0), vec![0, wind]);
        assert!(r.display_window.is_none());
        // Every section drawn twice: in still air, and in the high wind
        // as it is given (from the right, 90°; 2026-12-15).
        r.model.ensure_solved(wind);
        let n = r.model.line.sections.len();
        assert_eq!(r.model.shapes_shown(r.case).len(), 2 * n);
    }
    assert!(strings(&mut harness) > one, "strings in both cases");
    // The swung strings: in high wind a suspension clamp is not plumb.
    let r = harness.state_mut().ready().unwrap();
    let wind = r.model.shown(0)[1];
    let s1 = &r.model.cases[wind].shapes[0];
    let a = r
        .model
        .line
        .wire_point(&r.model.line.sections[0].points[1])
        .unwrap()
        .clone();
    let c = s1.clamps[1];
    assert!((c[0] - a.position[0]).hypot(c[1] - a.position[1]) > 0.3);
    // Each section's own case (Sections table): S1 in its own conditions
    // only (the case "Each section's own case", decided 2026-12-06), S2
    // (none) in the cases shown for the line.
    r.model.cases_shown = crate::model::CasesShown::PerSection;
    let own = crate::own_case::OWN_CASE;
    // (Until that case is first solved, S1 in the cases shown for the
    // line; 2026-12-09.)
    assert_eq!(r.model.section_cases("S1", 0), r.model.shown(0));
    r.model.own.solved.ready = true;
    assert_eq!(r.model.section_cases("S1", 0), vec![own]);
    assert_eq!(r.model.section_cases("S2", 0), vec![0, wind]);
    r.model.cases_shown = crate::model::CasesShown::AllSections;
    let strings_of = |m: &model::Model| {
        crate::scene::layer(m, crate::scene::Layer::Structures, 0, &Selection::None)
            .counts()
            .0
    };
    // The windy case drawn as it is given (2026-12-15): from the right
    // only, its strings swung one way; the left is a case of its own.
    assert!(strings_of(&r.model) > 0);
    let solved = &r.model.cases[wind];
    assert_eq!(solved.case.wind_from, ohl_weather::WindSide::Right);
    let mirror = &crate::model::Solved::new(
        &r.model.line,
        &r.model.library,
        crate::model::mirror_case(&solved.case),
    );
    assert_eq!(mirror.case.wind_from, ohl_weather::WindSide::Left);
    let side = |s: &crate::model::Solved| {
        let c = s.shapes[0].clamps[1];
        (c[0] - a.position[0], c[1] - a.position[1])
    };
    let (r1, l1) = (side(solved), side(mirror));
    assert!(
        r1.0 * l1.0 + r1.1 * l1.1 < 0.0,
        "opposite swings {r1:?} {l1:?}"
    );
    let n = r.model.line.sections.len();
    assert_eq!(r.model.shapes_shown(0).len(), 2 * n);
}

/// View › Display weather cases with the angles (decided 2026-11-15): a
/// case across the line is named from the right (90°) as it is, from the
/// left (270°) mirrored — the drawing as the old right and left; a case at
/// an angle is mirrored about the line (θ → 360° − θ), its side marking
/// it; mirrored twice, as in its file.
#[test]
fn display_names_the_wind_by_its_angle() {
    use crate::model::{shown_name, side_shown, wind_words};
    use ohl_weather::{WindDirection, WindSide};
    let across = ohl_weather::WeatherCase {
        wind_pressure: ohl_core::units::Stress::from_pascals(300.0),
        ..ohl_weather::WeatherCase::still(
            "10 °C + 300 Pa",
            ohl_core::units::Temperature::from_celsius(10.0),
        )
    };
    assert_eq!(shown_name(&across), "10 °C + 300 Pa — from the right (90°)");
    let left = side_shown(across.clone(), WindSide::Left);
    assert_eq!(left.wind_direction, None);
    assert_eq!(shown_name(&left), "10 °C + 300 Pa — from the left (270°)");
    let calm =
        ohl_weather::WeatherCase::still("calm", ohl_core::units::Temperature::from_celsius(10.0));
    assert_eq!(shown_name(&calm), "calm");
    // A name that already says its wind (an import's side copy) is not
    // said twice.
    let imported = ohl_weather::WeatherCase {
        name: "storm — from the left (270°)".into(),
        ..left.clone()
    };
    assert_eq!(shown_name(&imported), "storm — from the left (270°)");
    let ahead_right = across.with_direction(WindDirection::Angle(45.0));
    let mirrored = side_shown(ahead_right.clone(), WindSide::Left);
    assert_eq!(mirrored.wind_direction, Some(WindDirection::Angle(315.0)));
    assert_eq!(wind_words(&mirrored), "from 315°");
    assert_eq!(side_shown(mirrored, WindSide::Right), ahead_right);
    // The headless tool takes the cases as they are drawn here.
    for direction in [None, Some(0.0), Some(45.0), Some(90.0), Some(270.0)] {
        for side in [WindSide::Left, WindSide::Right] {
            let case = ohl_weather::WeatherCase {
                wind_from: side,
                wind_direction: direction.map(WindDirection::Angle),
                ..across.clone()
            };
            assert_eq!(
                ohl_structure_link::line_inputs::from_the_right(case.clone()),
                crate::model::as_shown(case)
            );
        }
    }
    // The display's wind side kept in this user's view until 2026-11-16:
    // read and ignored, not written again.
    for old in ["left", "right", "both"] {
        let text = format!("{{\"wind\": \"{old}\", \"cases_shown\": \"per_section\"}}");
        let prefs: crate::model::ViewPrefs = serde_json::from_str(&text).unwrap();
        assert_eq!(prefs.cases_shown, crate::model::CasesShown::PerSection);
        assert!(!serde_json::to_string(&prefs).unwrap().contains("\"wind\""));
    }
}

/// A wind written as two cases, from 90° and from 270° (decided 2026-11-15:
/// the duplicate merge offered to merge them — both were solved from the
/// display's side): the 270° case is solved from the left, bit for bit
/// the old left (a case without a direction from the left); its mirror
/// from the right, drawn only as a case of its own (since 2026-12-15). A
/// case without a direction: from the right as it is, its mirror from
/// the left. The clearance positions: both sides, the direction and its
/// mirror; one side, the direction alone.
#[test]
fn an_own_direction_is_never_turned_by_the_display() {
    use crate::model::{Solved, shown_name, shown_side, side_shown};
    use ohl_weather::{WindDirection, WindSide};
    let m = synthetic();
    let file = ohl_weather::WeatherCases::parse(
        "format = \"ohl-weather-cases\"\nversion = 2\n\
         [[case]]\nname = \"storm — from the left (270°)\"\ntemperature = \"15 °C\"\n\
         wind_pressure = \"600 Pa\"\nwind_direction = 270\n\
         [[case]]\nname = \"storm\"\ntemperature = \"15 °C\"\nwind_pressure = \"600 Pa\"\n",
    )
    .unwrap()
    .cases;
    let (left, plain) = (&file[0], &file[1]);
    assert_eq!(left.wind_direction, Some(WindDirection::Angle(270.0)));
    let old_left = ohl_weather::WeatherCase {
        wind_from: WindSide::Left,
        ..plain.clone()
    };
    let from_left = Solved::new(&m.line, &m.library, old_left).shapes;
    let from_right = Solved::new(&m.line, &m.library, plain.clone()).shapes;
    assert!(!from_left.is_empty() && from_left != from_right);
    let s = Solved::as_shown(&m.line, &m.library, left.clone());
    assert_eq!(s.case.wind_from, WindSide::Left);
    assert_eq!(s.case.wind_direction, left.wind_direction);
    assert_eq!(s.shapes, from_left, "the old left, bit for bit");
    assert!(s.solved_as_shown());
    assert_eq!(shown_side(&s.case), WindSide::Right, "as it is");
    assert_eq!(shown_name(&s.case), "storm — from the left (270°)");
    let mirror = &Solved::new(&m.line, &m.library, crate::model::mirror_case(&s.case));
    assert_eq!(mirror.case.wind_from, WindSide::Right);
    assert_eq!(mirror.shapes, from_right, "its mirror: the old right");
    assert_eq!(
        shown_name(&mirror.case),
        "storm — from the left (270°) — from the right (90°)"
    );
    // A case without a direction: from the right as it is (as the old
    // default), its mirror from the left.
    let p = Solved::as_shown(&m.line, &m.library, plain.clone());
    assert_eq!(p.case.wind_from, WindSide::Right);
    assert_eq!(p.shapes, from_right);
    let q = Solved::new(&m.line, &m.library, crate::model::mirror_case(&p.case));
    assert_eq!(q.shapes, from_left);
    // Mirrored and back: as in its file; the other side of the ground
    // lines its mirror.
    let mirrored = side_shown(left.clone(), WindSide::Left);
    assert_eq!(mirrored.wind_from, WindSide::Right);
    assert_eq!(shown_side(&mirrored), WindSide::Left);
    assert_eq!(&side_shown(mirrored.clone(), WindSide::Right), left);
    assert_eq!(crate::ground_lines::other_side(left), mirrored);
    assert_eq!(&crate::ground_lines::other_side(&mirrored), left);
    // The clearance positions: both sides, the direction and its mirror;
    // one side (either), the direction alone.
    let sides_of = |sides| {
        let wind = ohl_clearance::WindSteps {
            sides,
            ..Default::default()
        };
        ohl_clearance::zone::wind_states(std::slice::from_ref(left), |_| true, &wind)
            .into_iter()
            .map(|s| (s.side, s.case.wind_from))
            .collect::<Vec<_>>()
    };
    use ohl_clearance::WindSides;
    assert_eq!(
        sides_of(WindSides::Both),
        [
            (Some(WindSide::Right), WindSide::Right),
            (Some(WindSide::Left), WindSide::Left)
        ]
    );
    for one in [WindSides::Left, WindSides::Right] {
        assert_eq!(sides_of(one), [(Some(WindSide::Left), WindSide::Left)]);
    }
    // A case without a direction: the sides asked for.
    let plain_states = |sides| {
        let wind = ohl_clearance::WindSteps {
            sides,
            ..Default::default()
        };
        ohl_clearance::zone::wind_states(std::slice::from_ref(plain), |_| true, &wind)
            .into_iter()
            .map(|s| s.case.wind_from)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        plain_states(WindSides::Both),
        [WindSide::Left, WindSide::Right]
    );
    assert_eq!(plain_states(WindSides::Right), [WindSide::Right]);
}

/// Each case drawn once, as it is given (decided 2026-12-15, replacing
/// both sides of 2026-11-16): still air, across from 90° or 270°, from
/// ahead, at an angle and without a direction (from the right) — one
/// solve each, no mirror; the two directed copies of one source wind
/// shown together: each drawn once, also per section.
#[test]
fn each_case_is_drawn_once_as_given() {
    use crate::model::{CasesShown, Solved};
    use ohl_weather::WindSide;
    let mut m = synthetic();
    let file = ohl_weather::WeatherCases::parse(
        "format = \"ohl-weather-cases\"\nversion = 2\n\
         [[case]]\nname = \"calm\"\ntemperature = \"15 °C\"\n\
         [[case]]\nname = \"storm — from the right (90°)\"\ntemperature = \"15 °C\"\n\
         wind_pressure = \"600 Pa\"\nwind_direction = 90\n\
         [[case]]\nname = \"storm — from the left (270°)\"\ntemperature = \"15 °C\"\n\
         wind_pressure = \"600 Pa\"\nwind_direction = 270\n\
         [[case]]\nname = \"ahead\"\ntemperature = \"15 °C\"\nwind_pressure = \"600 Pa\"\n\
         wind_direction = 0\n\
         [[case]]\nname = \"gust\"\ntemperature = \"15 °C\"\nwind_pressure = \"600 Pa\"\n\
         wind_direction = 30\n\
         [[case]]\nname = \"storm\"\ntemperature = \"15 °C\"\nwind_pressure = \"600 Pa\"\n",
    )
    .unwrap()
    .cases;
    m.cases = file
        .into_iter()
        .map(|c| Solved::pending(c).into())
        .collect();
    let (calm, right, left, ahead, gust, plain) = (0, 1, 2, 3, 4, 5);
    let show = |m: &mut crate::model::Model, cases: Vec<usize>| {
        m.shown_cases = cases.clone();
        for k in cases {
            m.ensure_solved(k);
        }
    };
    let n = m.line.sections.len();
    for k in [calm, right, left, ahead, gust, plain] {
        show(&mut m, vec![k]);
        let name = m.cases[k].case.name.clone();
        assert_eq!(m.shapes_shown(k).len(), n, "{name}");
        let one = Solved::new(&m.line, &m.library, m.cases[k].case.clone());
        assert_eq!(m.cases[k].shapes, one.shapes, "{name}: one solve");
    }
    // Without a direction: from the right (90°), as the 90° copy.
    assert_eq!(m.cases[plain].case.wind_from, WindSide::Right);
    assert_eq!(m.cases[plain].shapes, m.cases[right].shapes);
    assert_ne!(m.cases[right].shapes, m.cases[left].shapes);
    // The two copies shown together: each once.
    show(&mut m, vec![right, left]);
    assert_eq!(m.shapes_shown(right).len(), 2 * n);
    // Each section's own cases: the 90° case without the 270° one is
    // drawn alone, once.
    let first = m.line.sections[0].id.clone();
    m.cases_shown = CasesShown::PerSection;
    // (That case solved: until then its sections are drawn in the line's
    // cases, 2026-12-09.)
    m.own.solved.ready = true;
    m.display_at(&first, &[calm, right]);
    let cases = m.section_cases(&first, calm);
    assert!(cases.contains(&right) && !cases.contains(&left));
    let copies = m
        .shapes_shown(calm)
        .iter()
        .filter(|s| s.section == first)
        .count();
    assert_eq!(
        copies, 1,
        "the 90° case once (its own conditions not solved here)"
    );
}

/// Round trip of a weather file with a wind written as two cases (90°,
/// 270°): another field of the 270° case edited in the table and 270
/// typed for a case without a direction — written back, each keeps (or
/// gets) its own direction, the model's cases solved from their own side;
/// the case left without a direction from the right, as it is drawn
/// first.
#[test]
fn the_weather_table_keeps_an_own_direction() {
    use crate::tables::TableKind;
    use ohl_weather::{WindDirection, WindSide};
    let mut model = synthetic_project("own-direction-table");
    let path = model.sources.file.parent().unwrap().join("cases.ohlwc");
    std::fs::write(
        &path,
        "format = \"ohl-weather-cases\"\nversion = 2\nname = \"t\"\n\n\
         [[case]]\nname = \"everyday\"\ntemperature = \"10 °C\"\n\n\
         [[case]]\nname = \"storm — from the right (90°)\"\ntemperature = \"15 °C\"\n\
         wind_pressure = \"600 Pa\"\nwind_direction = 90\n\n\
         [[case]]\nname = \"storm — from the left (270°)\"\ntemperature = \"15 °C\"\n\
         wind_pressure = \"600 Pa\"\nwind_direction = 270\n\n\
         [[case]]\nname = \"storm\"\ntemperature = \"15 °C\"\nwind_pressure = \"600 Pa\"\n\n\
         [[case]]\nname = \"gust\"\ntemperature = \"15 °C\"\nwind_pressure = \"300 Pa\"\n",
    )
    .unwrap();
    model.sources.weather = Some(path.clone());
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let kind = TableKind::WeatherCases;
    super::objects::set_cell(&mut harness, kind, "2", "Wire temp\n°C", "16");
    super::objects::set_cell(&mut harness, kind, "4", "Wind direction\n° from", "270");
    super::objects::apply_table(&mut harness, kind, false).unwrap();
    let written =
        ohl_weather::WeatherCases::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let by_name = |name: &str| written.cases.iter().find(|c| c.name == name).unwrap();
    let left = by_name("storm — from the left (270°)");
    assert_eq!(left.wind_direction, Some(WindDirection::Angle(270.0)));
    assert!((left.temperature.celsius() - 16.0).abs() < 1e-12);
    assert_eq!(by_name("gust").own_side(), Some(WindSide::Left));
    assert_eq!(
        by_name("storm — from the right (90°)").own_side(),
        Some(WindSide::Right)
    );
    assert_eq!(by_name("storm").wind_direction, None);
    let r = harness.state_mut().ready().unwrap();
    let side = |name: &str| {
        r.model
            .cases
            .iter()
            .find(|c| c.case.name == name)
            .unwrap()
            .case
            .wind_from
    };
    assert_eq!(side("storm — from the right (90°)"), WindSide::Right);
    assert_eq!(side("storm — from the left (270°)"), WindSide::Left);
    assert_eq!(side("gust"), WindSide::Left);
    // Without a direction: from the right as it is drawn first.
    assert_eq!(side("storm"), WindSide::Right);
}

/// Weather case files of earlier versions: the wind side is dropped.
#[test]
fn old_weather_files_lose_the_wind_side() {
    let old = "format = \"ohl-weather-cases\"\nversion = 1\n\n[[case]]\nname = \"w\"\ntemperature = \"15 °C\"\nwind_pressure = \"400 Pa\"\nwind_from = \"left\"\n";
    let new = crate::model::without_wind_side(old).unwrap();
    assert!(!new.contains("wind_from") && new.contains("wind_pressure = \"400 Pa\""));
    assert!(crate::model::without_wind_side(&new).is_none());
    ohl_weather::WeatherCases::parse(&new).unwrap();
}

/// The project keeps its libraries: opened the first time, the wire
/// library and weather case file it reads are copied into it; opened again
/// without any library given, it reads its own (and the weather case file
/// used last); a library file saved goes into it; Export writes them out.
#[test]
fn the_project_keeps_its_libraries() {
    let mut first = synthetic_project("libraries-kept");
    let file = first.sources.file.clone();
    assert!(first.library_dir.is_some());
    assert!(
        first
            .log
            .iter()
            .any(|l| l.contains("copied into the project")),
        "{:?}",
        first.log
    );
    let session = &first.editing.as_ref().unwrap().session;
    let cables = session.library_files("cables").unwrap();
    let weather = session.library_files("weather").unwrap();
    assert!(!cables.is_empty() && weather.len() == 1);
    let weather_name = weather[0].0.clone();
    // A file of the working copy changed and saved: into the project.
    let lib = first.sources.library.clone().unwrap();
    let edited = lib.join(&cables[0].0);
    let text = std::fs::read_to_string(&edited).unwrap();
    std::fs::write(&edited, format!("# edited\n{text}")).unwrap();
    assert!(first.store_libraries().unwrap() > cables.len());
    let export = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-app-export-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&export).ok();
    let n = first.export_libraries(&export).unwrap();
    assert!(n > cables.len());
    assert!(export.join("weather").join(&weather_name).is_file());
    drop(first);
    // Opened again with nothing given: its own libraries.
    let again = model::load(
        Sources {
            file,
            point_budget: 1000,
            corridor: 60.0,
            user: Some("tester".into()),
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap();
    assert!(
        again
            .log
            .iter()
            .any(|l| l.contains("cables:") && l.contains("from the project"))
    );
    let w = again.sources.weather.clone().unwrap();
    assert_eq!(w.file_name().unwrap().to_string_lossy(), weather_name);
    assert!(again.cases.len() > 1);
    let lib = again.sources.library.clone().unwrap();
    let text = std::fs::read_to_string(lib.join(&cables[0].0)).unwrap();
    assert!(text.starts_with("# edited"), "the edit was kept");
    assert_solved_fully(&again);
}

/// A project names the weather case file it used last. One lying elsewhere
/// on the computer is neither read nor copied into the project, and that is
/// said with how to have it; one beside the project is taken, and one the
/// user gives.
#[test]
fn a_weather_file_the_project_names_is_read_beside_it_only() {
    let ex = root().join("examples/synthetic-line");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-app-weather-named-{}", std::process::id())),
    );
    let (inside, elsewhere) = (dir.join("project"), dir.join("elsewhere"));
    for d in [&inside, &elsewhere] {
        std::fs::create_dir_all(d).unwrap();
    }
    let outside = elsewhere.join("private.ohlwc");
    std::fs::copy(ex.join("weather-cases.ohlwc"), &outside).unwrap();
    let line = ohl_line::Line::load(&ex.join("synthetic-line.ohl.json")).unwrap();
    // A new project file naming `named`, opened with `weather` given.
    let opened = |file: &str, named: &std::path::Path, weather: Option<std::path::PathBuf>| {
        let path = inside.join(file);
        let mut s = ohl_session::Session::open(&path).unwrap();
        s.import(&line, "tester").unwrap();
        s.set_setting(model::WEATHER_SETTING, Some(&named.to_string_lossy()))
            .unwrap();
        drop(s);
        let m = model::load(
            Sources {
                file: path,
                library: Some(root().join("libraries/cables")),
                weather,
                point_budget: 0,
                corridor: 60.0,
                user: Some("tester".into()),
                ..Sources::default()
            },
            &|_| {},
        )
        .unwrap();
        let kept = m.session().unwrap().library_files("weather").unwrap();
        (m, kept)
    };
    let (m, kept) = opened("a.ohl", &outside, None);
    assert!(kept.is_empty(), "copied into the project");
    assert_eq!((m.sources.weather.clone(), m.cases.len()), (None, 1));
    let said = m.not_read.clone().unwrap();
    for part in [
        "private.ohlwc",
        "not beside the project",
        "15 °C",
        "Browse…",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
    assert!(m.log.contains(&said));
    // Another kind of file is no weather case file, wherever it lies.
    let notes = inside.join("notes.txt");
    std::fs::write(&notes, "private").unwrap();
    let (m, kept) = opened("b.ohl", &notes, None);
    assert!(kept.is_empty() && m.not_read.is_some());
    // Beside the project: taken, and kept in it.
    let beside = inside.join("cases.ohlwc");
    std::fs::copy(&outside, &beside).unwrap();
    let (m, kept) = opened("c.ohl", &beside, None);
    assert_eq!((kept.len(), kept[0].0.as_str()), (1, "cases.ohlwc"));
    assert!(
        m.cases.len() > 1 && m.not_read.is_none(),
        "{:?}",
        m.not_read
    );
    // The project's own cases under another name: taken, and said.
    let session = &m.editing.as_ref().unwrap().session;
    session
        .set_setting(model::WEATHER_SETTING, Some(&outside.to_string_lossy()))
        .unwrap();
    let sources = Sources {
        file: m.sources.file.clone(),
        corridor: 60.0,
        user: Some("tester".into()),
        ..Sources::default()
    };
    drop(m);
    let m = model::load(sources, &|_| {}).unwrap();
    let said = m.not_read.clone().unwrap();
    assert!(said.contains("those of cases.ohlwc are taken"), "{said}");
    drop(m);
    // Given by the user: read from where it is.
    let (m, kept) = opened("d.ohl", &outside, Some(outside.clone()));
    assert_eq!(kept.len(), 1);
    assert!(m.cases.len() > 1 && m.not_read.is_none());
}

/// A sheet template used from its file (`file:` and its path, kept with
/// the drawing settings): one the project names is read beside the project
/// or where the user loaded it, no other.
#[test]
fn a_sheet_template_file_the_project_names_is_read_beside_it_only() {
    let m = synthetic_project("sheet-template-named");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-app-sheet-named-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let text = ohl_drawing::SheetTemplate::builtin().embedded();
    let outside = dir.join("a.ohlsheet");
    std::fs::write(&outside, &text).unwrap();
    let read = |p: &std::path::Path| {
        crate::sheet_ui::resolve(&m, &format!("file:{}", p.display()), &Default::default())
    };
    let e = read(&outside).err().unwrap();
    assert!(e.contains("not beside the project"), "{e}");
    let beside = m.sources.file.with_file_name("a.ohlsheet");
    std::fs::write(&beside, &text).unwrap();
    assert!(read(&beside).is_ok(), "{:?}", read(&beside).err());
    crate::named_files::give(&outside);
    assert!(read(&outside).is_ok());
}

/// Clearance rules, galloping, ambient cases, unit costs, poles and
/// structure models next to the project are copied into it when it opens
/// (poles and models from its structure folder, written next to the
/// types); then the windows read the project's copies, a file saved goes
/// into it, and each project line keeps its own.
#[test]
fn the_project_keeps_its_rules_costs_poles_and_models() {
    let ex = root().join("examples/synthetic-line");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-app-{}-more-libraries", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("Structures")).unwrap();
    let beside = [
        ("rules", "clearance-rules.ohlr"),
        ("galloping", "galloping-example.ohlg"),
        ("ambient", "thermal-ambient.ohlta"),
        ("costs", "unit-costs.ohlcost"),
    ];
    for (_, name) in beside {
        std::fs::copy(ex.join(name), dir.join(name)).unwrap();
    }
    let structures = [
        ("structures", "type-02.ohls"),
        ("femodels", "type-02-model.ohlfe"),
        ("poles", "steel-pole-30m.ohlp"),
    ];
    for (_, name) in structures {
        let to = dir.join("Structures").join(name);
        std::fs::copy(ex.join("Structures").join(name), to).unwrap();
    }
    // Loads typed for placed structure T2 in the structure application
    // (kind `loads`: only `*.loads.csv`, not another CSV there).
    let typed = "case,load,at,label,transverse,longitudinal,vertical,source,\
                 evaluated_transverse,evaluated_longitudinal,evaluated_vertical,missing,note\n\
                 wind,1,point,A1,2500,0,0,typed,,,,,\n";
    let structures_dir = dir.join("Structures");
    std::fs::write(structures_dir.join("type-02.T2.loads.csv"), typed).unwrap();
    std::fs::write(structures_dir.join("notes.csv"), "a,b\n").unwrap();
    let file = dir.join("p.ohl");
    let line = ohl_line::Line::load(&ex.join("synthetic-line.ohl.json")).unwrap();
    ohl_session::Session::open(&file)
        .unwrap()
        .import(&line, "tester")
        .unwrap();
    let open = || {
        model::load(
            Sources {
                file: file.clone(),
                library: Some(root().join("libraries/cables")),
                weather: Some(ex.join("weather-cases.ohlwc")),
                point_budget: 1000,
                corridor: 60.0,
                user: Some("tester".into()),
                ..Sources::default()
            },
            &|_| {},
        )
        .unwrap()
    };
    let m = open();
    let session = &m.editing.as_ref().unwrap().session;
    for (kind, name) in beside.iter().chain(&structures) {
        let files = session.library_files(kind).unwrap();
        assert!(files.iter().any(|(n, _)| n == name), "{kind}: {files:?}");
    }
    let work = m.library_dir.clone().unwrap();
    for (kind, name) in beside {
        assert_eq!(m.project_files(kind), [work.join(kind).join(name)]);
    }
    // Next to the structure types that name them.
    for (_, name) in structures {
        assert!(work.join("structures").join(name).is_file(), "{name}");
    }
    let loads = session.library_files("loads").unwrap();
    assert_eq!(
        loads,
        [("type-02.T2.loads.csv".to_owned(), typed.to_owned())]
    );
    assert!(work.join("structures/type-02.T2.loads.csv").is_file());
    drop(m);
    // The files next to the project gone: the project's are read.
    for (_, name) in beside {
        std::fs::remove_file(dir.join(name)).unwrap();
    }
    std::fs::remove_dir_all(dir.join("Structures")).unwrap();
    let mut m = open();
    let work = m.library_dir.clone().unwrap();
    assert_eq!(
        m.project_files("costs"),
        [work.join("costs").join("unit-costs.ohlcost")]
    );
    assert!(
        work.join("structures")
            .join("steel-pole-30m.ohlp")
            .is_file()
    );
    // T2's typed loads come back from the project; T4's, saved in the
    // structure application, go in.
    assert_eq!(
        std::fs::read_to_string(work.join("structures/type-02.T2.loads.csv")).unwrap(),
        typed
    );
    std::fs::write(work.join("structures/type-02.T4.loads.csv"), typed).unwrap();
    m.store_libraries().unwrap();
    let session = &m.editing.as_ref().unwrap().session;
    assert_eq!(session.library_files("loads").unwrap().len(), 2);
    // The load cases a design-code plugin made for T2 as well; not another
    // file of the same extension.
    let made = work.join("structures/type-02.T2.made-cases.toml");
    std::fs::write(&made, "x = 1\n").unwrap();
    std::fs::write(work.join("structures/other.toml"), "x = 1\n").unwrap();
    m.store_libraries().unwrap();
    let names = |m: &crate::model::Model| -> Vec<String> {
        let session = &m.editing.as_ref().unwrap().session;
        let files = session.library_files("loads").unwrap();
        files.into_iter().map(|f| f.0).collect()
    };
    assert_eq!(names(&m).len(), 3, "{:?}", names(&m));
    assert!(names(&m).contains(&"type-02.T2.made-cases.toml".to_owned()));
    ohl_structure_edit::working_copy::remove_file(&made).unwrap();
    m.store_libraries().unwrap();
    assert_eq!(names(&m).len(), 2);
    let r = crate::clearance::Clearances::new(&m, None);
    assert_eq!(r.files, [work.join("rules").join("clearance-rules.ohlr")]);
    assert!(matches!(r.rules, Some(Ok(_))), "the only file chosen");
    // A rule file saved in the working copy goes into the project.
    let rules = std::fs::read_to_string(&r.files[0]).unwrap();
    std::fs::write(work.join("rules").join("more.ohlr"), &rules).unwrap();
    m.store_libraries().unwrap();
    let session = &mut m.editing.as_mut().unwrap().session;
    assert_eq!(session.library_files("rules").unwrap().len(), 2);
    // Each project line keeps its own.
    session.create_line("tester", "phase 1", "main").unwrap();
    m.switch_line("phase 1").unwrap();
    let session = &mut m.editing.as_mut().unwrap().session;
    let changed = format!("# phase 1\n{rules}");
    session
        .put_library_file("tester", "rules", "more.ohlr", &changed)
        .unwrap();
    m.refresh_project_libraries().unwrap();
    let read = |m: &model::Model| {
        let w = m.library_dir.clone().unwrap();
        std::fs::read_to_string(w.join("rules").join("more.ohlr")).unwrap()
    };
    assert_eq!(read(&m), changed);
    m.switch_line("main").unwrap();
    assert_eq!(read(&m), rules, "main keeps its own");
    let session = &m.editing.as_ref().unwrap().session;
    let main = session.library_files("rules").unwrap();
    assert!(main.iter().all(|(_, t)| !t.starts_with("# phase 1")));
    std::fs::remove_dir_all(&dir).ok();
}

/// The section library (`.ohlsec`) in the `Sections/` folder next to the
/// project is copied into it when it opens; then the project's copy is
/// read (the folder gone), and a project without one has none.
#[test]
fn the_project_keeps_its_section_library() {
    let ex = root().join("examples/synthetic-line");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-app-{}-sections", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("Sections")).unwrap();
    let name = "example-sections.ohlsec";
    std::fs::copy(
        root().join("libraries/sections").join(name),
        dir.join("Sections").join(name),
    )
    .unwrap();
    let file = dir.join("p.ohl");
    let line = ohl_line::Line::load(&ex.join("synthetic-line.ohl.json")).unwrap();
    ohl_session::Session::open(&file)
        .unwrap()
        .import(&line, "tester")
        .unwrap();
    let open = || {
        model::load(
            Sources {
                file: file.clone(),
                library: Some(root().join("libraries/cables")),
                weather: Some(ex.join("weather-cases.ohlwc")),
                point_budget: 1000,
                corridor: 60.0,
                user: Some("tester".into()),
                ..Sources::default()
            },
            &|_| {},
        )
        .unwrap()
    };
    let m = open();
    let session = &m.editing.as_ref().unwrap().session;
    let files = session.library_files("sections").unwrap();
    assert!(files.iter().any(|(n, _)| n == name), "{files:?}");
    let work = m.library_dir.clone().unwrap();
    assert!(work.join("sections").join(name).is_file());
    assert!(m.section_library().unwrap().section("EA-61x7").is_some());
    drop(m);
    // The folder gone: the project's copy.
    std::fs::remove_dir_all(dir.join("Sections")).unwrap();
    let m = open();
    let lib = m.section_library().unwrap();
    assert!(lib.section("EA-61x7").is_some());
    let mut out = dir.join("export");
    m.export_libraries(&out).unwrap();
    out.push("sections");
    assert!(out.join(name).is_file(), "exported with the others");
    drop(m);
    // Another project with no section library next to it: none.
    let other = dir.join("q.ohl");
    ohl_session::Session::open(&other)
        .unwrap()
        .import(&line, "tester")
        .unwrap();
    let m = model::load(
        Sources {
            file: other,
            library: Some(root().join("libraries/cables")),
            point_budget: 1000,
            user: Some("tester".into()),
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap();
    let session = &m.editing.as_ref().unwrap().session;
    assert!(session.library_files("sections").unwrap().is_empty());
    assert!(m.section_library().unwrap().sections.is_empty());
    std::fs::remove_dir_all(&dir).ok();
}

/// The bolt libraries (`.ohlb`, 2026-11-02) in `Bolts/` beside the
/// structure types next to the project are copied into it when it opens
/// and written to `Bolts/` beside the working copies of the types (where
/// OHL-Structure and the structure checks read a structure's bolts); then
/// the project's copy is read (the folder gone), one imported there goes
/// into the project, and Export writes them beside the exported types.
#[test]
fn the_project_keeps_its_bolt_libraries() {
    let ex = root().join("examples/synthetic-line");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-app-{}-bolts", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    let bolts = dir
        .join("Structures")
        .join(ohl_structures::bolts::BOLTS_FOLDER);
    std::fs::create_dir_all(&bolts).unwrap();
    std::fs::copy(
        ex.join("Structures/type-02.ohls"),
        dir.join("Structures/type-02.ohls"),
    )
    .unwrap();
    let name = "example-bolts.ohlb";
    std::fs::copy(root().join("libraries/bolts").join(name), bolts.join(name)).unwrap();
    let file = dir.join("p.ohl");
    let line = ohl_line::Line::load(&ex.join("synthetic-line.ohl.json")).unwrap();
    ohl_session::Session::open(&file)
        .unwrap()
        .import(&line, "tester")
        .unwrap();
    let open = || {
        model::load(
            Sources {
                file: file.clone(),
                library: Some(root().join("libraries/cables")),
                weather: Some(ex.join("weather-cases.ohlwc")),
                point_budget: 1000,
                corridor: 60.0,
                user: Some("tester".into()),
                ..Sources::default()
            },
            &|_| {},
        )
        .unwrap()
    };
    let m = open();
    let session = &m.editing.as_ref().unwrap().session;
    let files = session.library_files("bolts").unwrap();
    assert!(files.iter().any(|(n, _)| n == name), "{files:?}");
    // Not taken for structure types.
    assert!(
        session
            .library_files("structures")
            .unwrap()
            .iter()
            .all(|(n, _)| n != name)
    );
    let work = m.library_dir.clone().unwrap();
    let (lib, errors) = ohl_structures::bolts::BoltLibrary::beside(&work.join("structures"));
    assert!(errors.is_empty(), "{errors:?}");
    assert!(lib.get("X17-example").is_some());
    drop(m);
    // The folder gone: the project's copy; one imported beside the
    // working types (OHL-Structure's File › Libraries) goes in.
    std::fs::remove_dir_all(&bolts).unwrap();
    let mut m = open();
    let work = m.library_dir.clone().unwrap();
    let beside = work
        .join("structures")
        .join(ohl_structures::bolts::BOLTS_FOLDER);
    assert!(beside.join(name).is_file());
    let own = "format = \"ohl-bolts\"\nversion = 1\n\n[[bolt]]\nid = \"invented-B1\"\n\
               diameter = \"16 mm\"\nshear_capacity = \"50 kN\"\n";
    std::fs::write(beside.join("own.ohlb"), own).unwrap();
    m.store_libraries().unwrap();
    let session = &m.editing.as_ref().unwrap().session;
    assert_eq!(session.library_files("bolts").unwrap().len(), 2);
    let out = dir.join("export");
    m.export_libraries(&out).unwrap();
    let exported = out
        .join("structures")
        .join(ohl_structures::bolts::BOLTS_FOLDER);
    assert!(exported.join(name).is_file() && exported.join("own.ohlb").is_file());
    drop(m);
    std::fs::remove_dir_all(&dir).ok();
}

/// Lines: new lines started from the one worked on, shown next to it (two
/// ticked in a row: the menu stays open), worked on one at a time (each
/// its own undo), brought up to date from the main line, submitted for
/// review.
#[test]
fn project_lines_are_made_shown_worked_on_and_brought_up_to_date() {
    use crate::project_lines::LinesWindow;
    let model = synthetic_project("lines");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    {
        // A twin bundle, to see it drawn in the other lines too.
        let r = harness.state_mut().ready().unwrap();
        let mut s = r.model.line.sections[0].clone();
        (s.bundle, s.bundle_spacing) = (2, Some(0.4));
        let (id, value) = (s.id.clone(), serde_json::to_value(&s).unwrap());
        r.perform(crate::edit::Action::Command {
            what: "twin bundle".into(),
            command: ohl_session::Command::Put {
                kind: ohl_session::Kind::Section,
                id,
                value,
                ord: None,
            },
        });
        assert_eq!(r.model.line.sections[0].bundle, 2, "{:?}", r.status);
    }
    // Two phases from main, in the New branch window (covering every
    // route; Versions › New branch… opens it in a project without route
    // histories, the Routes page's form otherwise).
    for phase in ["phase 1", "phase 2"] {
        harness.state_mut().ready().unwrap().lines_window = Some(LinesWindow::New {
            name: String::new(),
            from: "main".into(),
            at: None,
        });
        harness.run();
        {
            let r = harness.state_mut().ready().unwrap();
            let Some(LinesWindow::New { name, from, .. }) = &mut r.lines_window else {
                panic!("{:?}", r.lines_window);
            };
            assert_eq!(from, "main");
            *name = phase.into();
        }
        harness.run();
        harness.get_by_label("Create").click();
        harness.run();
        let r = harness.state_mut().ready().unwrap();
        assert!(r.lines_window.is_none(), "{:?}", r.status);
    }
    {
        let r = harness.state_mut().ready().unwrap();
        assert_eq!(r.model.project_line(), "main", "still on main");
        let names: Vec<String> = r
            .model
            .session()
            .unwrap()
            .lines()
            .unwrap()
            .into_iter()
            .map(|l| l.name)
            .collect();
        assert_eq!(names, ["main", "phase 1", "phase 2"]);
    }
    // Both shown too, in Versions › Working on….
    harness.state_mut().ready().unwrap().open_working_on();
    harness.run_steps(6);
    assert_eq!(harness.get_all_by_label("show too").count(), 2);
    for k in 0..2 {
        harness.get_all_by_label("show too").nth(k).unwrap().click();
        harness.run_steps(3);
    }
    harness.get_by_label("Apply").click();
    // The second line is read in the background: step until it is shown
    // (a fixed number of runs flaked under a loaded machine).
    let started = std::time::Instant::now();
    loop {
        harness.step();
        if harness.state_mut().ready().unwrap().model.other_lines.len() == 2 {
            break;
        }
        assert!(
            started.elapsed().as_secs() < 60,
            "the second line not shown in 60 s"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    {
        let r = harness.state_mut().ready().unwrap();
        assert_eq!(r.model.other_lines.len(), 2);
        assert_ne!(r.model.other_lines[0].color, r.model.other_lines[1].color);
        // Drawn exactly as the line worked on: every structure, string,
        // subconductor, yoke and jumper.
        r.model.other_lines.truncate(1);
        let count = |m: &model::Model, l: crate::scene::Layer| {
            crate::scene::layer(m, l, 0, &Selection::None).counts().0
        };
        // Just started, it differs in nothing: nothing drawn of it.
        assert_eq!(count(&r.model, crate::scene::Layer::OtherLines), 0);
        // Whole lines asked for: drawn exactly as the line worked on (every
        // structure, string, subconductor, yoke and jumper) once solved in
        // the case shown (in the background; exit clause: a minute).
        let shown = vec![0usize];
        r.model.ensure_solved(0);
        let ctx = egui::Context::default();
        let start = std::time::Instant::now();
        while !r.model.other_lines[0].cases[0].ready {
            r.model.want_others(&shown, &ctx);
            r.model.poll_others();
            assert!(start.elapsed().as_secs() < 60, "not solved in a minute");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        r.model.other_lines_whole = true;
        let working = count(&r.model, crate::scene::Layer::Structures)
            + count(&r.model, crate::scene::Layer::Wires);
        assert_eq!(count(&r.model, crate::scene::Layer::OtherLines), working);
        r.model.other_lines_whole = false;
    }
    // Work on phase 1: T7 deleted there only; undone there.
    {
        let r = harness.state_mut().ready().unwrap();
        r.switch_line("phase 1");
        for k in 0..r.model.cases.len() {
            r.model.ensure_solved(k);
        }
    }
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        assert_eq!(r.model.project_line(), "phase 1");
        assert!(r.model.other_lines.iter().all(|o| o.name != "phase 1"));
        assert_solved_fully(&r.model);
        r.perform(crate::edit::Action::Delete {
            kind: ohl_session::Kind::Structure,
            id: "T7".into(),
            confirm: true,
        });
        assert!(r.model.line.structure("T7").is_none(), "{:?}", r.status);
        let s = r.model.session().unwrap();
        assert!(s.line_named("main").unwrap().structure("T7").is_some());
    }
    press(&mut harness, egui::Key::Z, egui::Modifiers::COMMAND);
    {
        let r = harness.state_mut().ready().unwrap();
        assert!(r.model.line.structure("T7").is_some(), "undone on phase 1");
        r.perform(crate::edit::Action::Delete {
            kind: ohl_session::Kind::Structure,
            id: "T7".into(),
            confirm: true,
        });
        // Main corrected meanwhile (T2 moved).
        r.switch_line("main");
        for k in 0..r.model.cases.len() {
            r.model.ensure_solved(k);
        }
        let p = r.model.line.structure("T2").unwrap().position;
        r.perform(crate::edit::Action::Command {
            what: "T2 east".into(),
            command: ohl_session::Command::MoveStructure {
                id: "T2".into(),
                position: [p[0] + 2.0, p[1], p[2]],
            },
        });
        r.switch_line("phase 1");
        for k in 0..r.model.cases.len() {
            r.model.ensure_solved(k);
        }
        assert_eq!(r.model.line.structure("T2").unwrap().position, p, "a copy");
        r.lines_window = Some(LinesWindow::bring_in("main"));
    }
    harness.run();
    assert!(harness.query_by_label_contains("No conflict").is_some());
    harness.get_by_label("Bring in").click();
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        let t2 = r.model.line.structure("T2").unwrap().position[0];
        let main_t2 = r
            .model
            .session()
            .unwrap()
            .line_named("main")
            .unwrap()
            .structure("T2")
            .unwrap()
            .position[0];
        assert_eq!(t2, main_t2, "main's correction brought in: {:?}", r.status);
        assert!(
            r.model.line.structure("T7").is_none(),
            "the phase's own change kept"
        );
        assert_solved_fully(&r.model);
        r.lines_window = Some(LinesWindow::Review {
            note: "phase 1 ready".into(),
        });
    }
    harness.run();
    harness.get_by_label("Submit").click();
    harness.run();
    let r = harness.state_mut().ready().unwrap();
    let reviews = r.model.session().unwrap().reviews().unwrap();
    assert_eq!(reviews.len(), 1, "{:?}", r.status);
    assert_eq!(
        (reviews[0].branch.as_str(), reviews[0].target.as_str()),
        ("phase 1", "main")
    );
    // Remembered for this user: the project opens on phase 1 again.
    assert_eq!(r.model.view_prefs().line.as_deref(), Some("phase 1"));
}

/// Versions › Working on… lists every branch with its routes; a branch
/// renamed and deleted through its windows.
#[test]
fn the_project_lines_window_lists_the_lines() {
    use crate::project_lines::LinesWindow;
    let model = synthetic_project("lines-window");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        r.project_op(
            "phase",
            ohl_server::Op::CreateLine {
                name: "phase 1".into(),
                from: "main".into(),
            },
        );
    }
    harness.get_by_label("Versions").click();
    harness.run();
    harness.get_by_label("Working on…").click();
    harness.run_steps(6);
    assert!(harness.query_by_label("now · every route").is_some());
    assert!(harness.query_by_label("every route").is_some());
    assert!(harness.query_by_label("phase 1").is_some());
    // Rename phase 1, then delete it (the list stays open behind).
    harness.state_mut().ready().unwrap().lines_window = Some(LinesWindow::Rename {
        from: "phase 1".into(),
        to: "phase A".into(),
    });
    harness.run();
    harness.get_by_label("Rename").click();
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        assert!(r.lines_window.is_none() && r.working_on.is_some());
    }
    harness.state_mut().ready().unwrap().lines_window = Some(LinesWindow::Delete("phase A".into()));
    harness.run();
    harness.get_by_label("Delete").click();
    harness.run();
    let r = harness.state_mut().ready().unwrap();
    assert_eq!(
        r.model.session().unwrap().lines().unwrap().len(),
        1,
        "{:?}",
        r.status
    );
}

/// Add jumper: on a structure, the jumper missing between two section
/// ends of the same circuit and phase; between two strings right-clicked.
#[test]
fn jumpers_are_added_where_none_are() {
    use crate::tools::Tool;
    let model = synthetic_project("jumpers");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    // S2 given S1's circuit and phase: their ends at T1 are to be joined.
    {
        let r = harness.state_mut().ready().unwrap();
        let s1 = r.model.line.sections[0].clone();
        let mut s2 = r.model.stored_line().unwrap().sections[1].clone();
        s2.circuit_name = s1.circuit_name.clone();
        s2.phase_label = s1.phase_label.clone();
        assert!(r.perform(crate::edit::Action::Command {
            what: "same phase".into(),
            command: ohl_session::Command::Put {
                kind: ohl_session::Kind::Section,
                id: s2.id.clone(),
                value: serde_json::to_value(&s2).unwrap(),
                ord: None,
            },
        }));
    }
    let n = harness
        .state_mut()
        .ready()
        .unwrap()
        .model
        .line
        .jumpers
        .len();
    use_tool(
        &mut harness,
        Tool::AddJumper,
        Selection::Structure("T1".into()),
        None,
    );
    {
        let r = harness.state_mut().ready().unwrap();
        // T1 and T5: both ends of S1 and S2 — at T1 here.
        assert_eq!(r.model.line.jumpers.len(), n + 1, "{:?}", r.status);
        let j = r.model.line.jumpers.last().unwrap();
        assert_eq!(j.from.structure(), Some("T1"));
        assert_eq!(j.to.structure(), Some("T1"));
        assert!(j.sag.is_some());
        assert_solved_fully(&r.model);
    }
    // Again: none missing.
    use_tool(
        &mut harness,
        Tool::AddJumper,
        Selection::Structure("T1".into()),
        None,
    );
    assert_eq!(
        harness
            .state_mut()
            .ready()
            .unwrap()
            .model
            .line
            .jumpers
            .len(),
        n + 1
    );
    // Two strings: its window first, given by its length, the least
    // between its ends offered; added on Apply.
    use_tool(&mut harness, Tool::AddJumper, string_at("T5", 1), None);
    use_tool(&mut harness, Tool::AddJumper, string_at("T5", 11), None);
    {
        let r = harness.state_mut().ready().unwrap();
        assert_eq!(r.model.line.jumpers.len(), n + 1, "nothing added yet");
        let Some(crate::editors::Form::Jumper(f)) = &r.editor else {
            panic!("its window: {:?}", r.status)
        };
        assert!(f.new);
        let (a, b) = (
            r.model
                .line
                .wire_point(&ohl_line::SectionPoint::new("T5", 1))
                .unwrap()
                .position,
            r.model
                .line
                .wire_point(&ohl_line::SectionPoint::new("T5", 11))
                .unwrap()
                .position,
        );
        // Its two ends drawn while its window is open (yellow, a line
        // between), as String wire's points.
        assert_eq!(r.view3d.draft, vec![a, b]);
        let chord = (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
        let l = f.jumper.length.expect("given by its length");
        assert!(l >= chord && l < chord + 0.011, "{l} for {chord}");
        assert!(f.jumper.sag.is_none());
        // Its sag chosen instead: still the user's choice.
        if let Some(crate::editors::Form::Jumper(f)) = &mut r.editor {
            f.jumper.length = None;
            f.jumper.sag = Some(0.5);
        }
    }
    harness.run();
    harness.get_by_label("Apply").click();
    harness.run();
    let r = harness.state_mut().ready().unwrap();
    assert_eq!(r.model.line.jumpers.len(), n + 2, "{:?}", r.status);
    assert!(r.editor.is_none());
    assert!(r.view3d.draft.is_empty(), "set: no longer drawn");
    assert!(matches!(r.selection, Selection::Jumper(_)));
}

/// A jumper between two different circuits: told first (Continue /
/// Cancel), then both compared and the one that stays chosen; the other's
/// sections take its name, phase and system with the jumper, undone
/// together.
#[test]
fn a_jumper_joining_two_circuits_asks_which_stays() {
    use crate::tools::Tool;
    let model = synthetic_project("circuit-join");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let n = harness
        .state_mut()
        .ready()
        .unwrap()
        .model
        .line
        .jumpers
        .len();
    // S1 (L1) and S2 (L2) at T5: different phases.
    use_tool(&mut harness, Tool::AddJumper, string_at("T5", 1), None);
    use_tool(&mut harness, Tool::AddJumper, string_at("T5", 11), None);
    let apply = |harness: &mut Harness<'_, App>| {
        harness.run();
        harness.get_by_label("Apply").click();
        harness.run();
    };
    apply(&mut harness);
    {
        let r = harness.state_mut().ready().unwrap();
        let join = r.circuit_join.as_ref().expect("asked first");
        assert_eq!(join.step, crate::circuit_join::Step::Warn);
        assert_eq!(r.model.line.jumpers.len(), n, "nothing added yet");
    }
    harness.run();
    harness.get_by_label("You are trying to connect 2 different conductor paths");
    // Cancel: nothing changes.
    harness.get_by_label("Cancel").click();
    harness.run();
    assert!(harness.state_mut().ready().unwrap().circuit_join.is_none());
    use_tool(&mut harness, Tool::AddJumper, string_at("T5", 1), None);
    use_tool(&mut harness, Tool::AddJumper, string_at("T5", 11), None);
    apply(&mut harness);
    harness.get_by_label("Continue").click();
    harness.run();
    harness.get_by_label_contains("system's phases");
    // Keep the circuit at the jumper's other end (S2's phase).
    harness
        .state_mut()
        .ready()
        .unwrap()
        .circuit_join
        .as_mut()
        .unwrap()
        .keep = 1;
    harness.run();
    harness.get_by_label_contains("Join into").click();
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        assert!(r.circuit_join.is_none());
        assert_eq!(r.model.line.jumpers.len(), n + 1, "{:?}", r.status);
        let line = &r.model.line;
        assert_eq!(line.sections[0].phase_label, line.sections[1].phase_label);
        assert_eq!(line.sections[0].phase_label, "L2");
    }
    // One undo takes both back.
    press(&mut harness, egui::Key::Z, egui::Modifiers::COMMAND);
    let r = harness.state_mut().ready().unwrap();
    assert_eq!(r.model.line.jumpers.len(), n);
    assert_eq!(r.model.line.sections[0].phase_label, "L1");
}

#[test]
#[ignore = "writes images of the circuit join windows to OHL_SHOTS (a look by eye)"]
fn circuit_join_window_images() {
    use crate::tools::Tool;
    let Ok(dir) = ohl_core::env::var("OHL_SHOTS") else {
        return;
    };
    let model = synthetic_project("circuit-join-shots");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    use_tool(&mut harness, Tool::AddJumper, string_at("T5", 1), None);
    use_tool(&mut harness, Tool::AddJumper, string_at("T5", 11), None);
    let shot = |h: &mut Harness<'_, App>, name: &str| {
        h.run();
        h.render()
            .unwrap()
            .save(format!("{dir}/{name}.png"))
            .unwrap();
    };
    shot(&mut harness, "circuit-join-1");
    harness.get_by_label("Continue").click();
    shot(&mut harness, "circuit-join-2");
}

/// ⌘S writes the project file through and says so; the hotbar is at the
/// bottom of the 3D view and goes with it when another page is in front.
#[test]
fn command_s_saves_and_the_hotbar_goes_with_the_3d_view() {
    let model = synthetic_project("save");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    press(&mut harness, egui::Key::S, egui::Modifiers::COMMAND);
    {
        let r = harness.state_mut().ready().unwrap();
        let (text, error) = r.status.clone().unwrap();
        assert!(text.starts_with("saved: project file"), "{text}");
        assert!(!error);
    }
    let hotbar_shown = |h: &Harness<'_, App>| {
        h.query_all_by_label_contains("E: inventory")
            .next()
            .is_some()
    };
    harness.state_mut().show_tab(crate::app::Tab::View3d);
    harness.run();
    let view = harness.state_mut().ready().unwrap().view3d.rect.unwrap();
    let bar = harness
        .ctx
        .memory(|m| m.area_rect(egui::Id::new("hotbar")))
        .unwrap();
    assert!(view.contains_rect(bar), "{bar:?} in {view:?}");
    assert!(hotbar_shown(&harness));
    // The plan in front: no hotbar.
    harness.state_mut().show_tab(crate::app::Tab::Plan);
    harness.run();
    harness.run();
    assert!(!hotbar_shown(&harness));
}

/// Parameters › Controls › 3D, Plan, Profile: a window each; the 3D one
/// chooses the navigation scheme (no longer in the Model page or written
/// over the 3D view).
#[test]
fn parameters_show_the_controls_of_each_view() {
    let model = synthetic();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    assert!(harness.query_by_label("Controls (3D)").is_none());
    for (page, line) in [
        ("3D", "Navigation scheme"),
        ("Plan", "zoom at the pointer"),
        ("Profile", "move along the route"),
    ] {
        harness.get_by_label("Help").click();
        harness.run();
        harness.get_by_label_contains("Controls").click();
        harness.run();
        harness.get_by_label(page).click();
        harness.run();
        harness.get_by_label(&format!("Controls: {page}"));
        harness.get_by_label_contains(line);
        harness.state_mut().ready().unwrap().controls_window = None;
        harness.run();
    }
}

/// Going to an object (from the 3D view, a table, a failure) before the
/// plan was ever shown centred it without a scale: shown later, it was
/// empty (every object on one point). It fits its scale, keeping that
/// centre.
#[test]
fn the_plan_shows_the_line_after_a_go_to_before_it_was_shown() {
    let model = synthetic();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    harness.state_mut().show_tab(crate::app::Tab::View3d);
    harness.run();
    harness
        .state_mut()
        .ready()
        .unwrap()
        .go_to(Selection::Structure("T3".into()));
    harness.state_mut().show_tab(crate::app::Tab::Plan);
    harness.run();
    let r = harness.state_mut().ready().unwrap();
    assert!(r.plan.scale() > 0.0, "{}", r.plan.scale());
    // Zoomed in on the line, not out to a point.
    let rect = r.plan.drawn.unwrap();
    assert!(r.plan.scale() * 100.0 < f64::from(rect.width()));
}

/// Tables show the values used where an object leaves them to a default
/// (a jumper's bundle, EI and clamp angles; a section's system and display
/// cases), marked as defaults; Apply leaves them unset unless typed in.
#[test]
fn tables_show_defaults_and_leave_them_unset() {
    use crate::tables::TableKind;
    let model = synthetic_project("defaults");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let (key, ei) = {
        let r = harness.state_mut().ready().unwrap();
        let j = r.model.line.jumpers[0].clone();
        assert!(j.bending_stiffness.is_none() && j.angle_from_deg.is_none());
        let rows = TableKind::Jumpers.rows(&r.model, r.case);
        let row = rows.iter().find(|x| x.key == j.id).unwrap();
        let c = |name| TableKind::Jumpers.column(name);
        let cable = r.model.library.get(&j.cable).unwrap();
        let ei = ohl_line::jumper::estimated_bending_stiffness(
            cable,
            ohl_line::jumper::DEFAULT_STIFFNESS_FACTOR,
        );
        assert_eq!(row.cells[c("EI N·m²")], format!("{ei:.1}"));
        assert_eq!(row.cells[c("EI factor")], "0.20");
        assert!(row.defaulted[c("EI factor")]);
        assert_eq!(row.cells[c("angle from °")], "30.0");
        assert_eq!(row.cells[c("bundle")], "1");
        assert!(row.defaulted[c("EI N·m²")] && row.defaulted[c("angle to °")]);
        let sections = TableKind::Sections.rows(&r.model, r.case);
        let s = TableKind::Sections.column("display cases");
        assert!(!sections[0].cells[s].is_empty() && sections[0].defaulted[s]);
        (j.id, ei)
    };
    // Another value typed in: the defaults stay unset.
    set_cell(&mut harness, TableKind::Jumpers, &key, "temp °C", "20");
    apply_table(&mut harness, TableKind::Jumpers, false).unwrap();
    {
        let r = harness.state_mut().ready().unwrap();
        let j = r.model.line.jumpers.iter().find(|j| j.id == key).unwrap();
        assert_eq!(j.temperature, 20.0);
        assert!(j.bending_stiffness.is_none() && j.angle_from_deg.is_none() && j.bundle.is_none());
    }
    // A default typed over is set.
    set_cell(&mut harness, TableKind::Jumpers, &key, "angle to °", "10");
    apply_table(&mut harness, TableKind::Jumpers, false).unwrap();
    let r = harness.state_mut().ready().unwrap();
    let j = r.model.line.jumpers.iter().find(|j| j.id == key).unwrap();
    assert_eq!(j.angle_to_deg, Some(10.0));
    assert!(j.bending_stiffness.is_none() && ei > 0.0);
}

/// The project's library files of one kind are those put under that
/// kind, by name, whatever else the project keeps (2026-11-10: the kind
/// is compared before a file's text is copied): two kinds side by side,
/// the kinds the project had before unchanged.
#[test]
fn library_files_of_a_kind_are_that_kinds_by_name() {
    let mut m = synthetic_project("library-files-by-kind");
    let e = m.editing.as_mut().unwrap();
    let before: Vec<_> = crate::model::PROJECT_LIBRARIES
        .iter()
        .map(|(k, _)| e.session.library_files(k).unwrap())
        .collect();
    assert!(before.iter().any(|f| !f.is_empty()));
    let user = e.user.clone();
    for (kind, name, text) in [
        ("phase-distance", "b.values", "two"),
        ("notes", "a.values", "other"),
        ("phase-distance", "a.values", "one"),
        ("phase-distance", "b.values", "two again"),
    ] {
        e.session.put_library_file(&user, kind, name, text).unwrap();
    }
    let own = |v: &[(&str, &str)]| -> Vec<(String, String)> {
        v.iter().map(|(n, t)| ((*n).into(), (*t).into())).collect()
    };
    assert_eq!(
        e.session.library_files("phase-distance").unwrap(),
        own(&[("a.values", "one"), ("b.values", "two again")])
    );
    assert_eq!(
        e.session.library_files("notes").unwrap(),
        own(&[("a.values", "other")])
    );
    assert!(e.session.library_files("phase").unwrap().is_empty());
    let after: Vec<_> = crate::model::PROJECT_LIBRARIES
        .iter()
        .map(|(k, _)| e.session.library_files(k).unwrap())
        .collect();
    assert_eq!(after, before);
}

/// A wire type the wire library leaves out when the model loads (it does
/// not read) is said with its reason: in what was loaded, and on the
/// Model page beside the failures and warnings of the cases.
#[test]
fn a_wire_type_left_out_is_said_on_the_model_page() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-app-left-out-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(
        root().join("libraries/cables/acsr-examples.ohlw"),
        dir.join("acsr-examples.ohlw"),
    )
    .unwrap();
    std::fs::write(
        dir.join("faulty.ohlw"),
        "[[cable]]\nid = \"faulty-1\"\nname = \"Faulty\"\n",
    )
    .unwrap();
    let ex = root().join("examples/synthetic-line");
    let model = model::load(
        Sources {
            file: ex.join("synthetic-line.ohl.json"),
            library: Some(dir.clone()),
            weather: Some(ex.join("weather-cases.ohlwc")),
            point_budget: 1000,
            corridor: 60.0,
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap();
    assert!(
        model
            .log
            .iter()
            .any(|l| l.contains("wire type faulty-1 left out: does not read")
                && l.contains("the sections on it find no wire")),
        "{:?}",
        model.log
    );
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    assert!(
        h.query_by_label_contains("Wire library: 1 wire type left out")
            .is_some()
    );
    assert!(
        h.query_by_label_contains("faulty.ohlw: wire type faulty-1 left out: does not read")
            .is_some()
    );
    std::fs::remove_dir_all(&dir).ok();
}
