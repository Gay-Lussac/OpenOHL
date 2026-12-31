// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A route's wires read by id beside the solve (O17, C3's question 24):
//! each reader family — the structure loads, the thermal ratings (sections
//! and circuits), the bill of materials, the wire clearances, the tables —
//! reads a section's wire as its route's library set reads it. One set on
//! every route reads as the line alone with the route's release, bit for
//! bit; a route on a heavier wire reads that wire on its own sections and
//! the model's on the others. Also question 26: a structure on routes of
//! different type versions resolved under each; question 32: a structure
//! read as its route's version of its type.

use super::*;
use ohl_line::route_libraries::{RouteLibraries, RouteLibrary};

/// The model's wire of the first section and a route's release of it:
/// the same entry 25 % heavier and 20 % thicker, read under a qualified
/// id (`ENTRY__route1`) from a file of its own put into the model's
/// library, as a route's library set is.
fn wires(m: &mut model::Model) -> (String, String) {
    wires_of_strength(m, 1.0)
}

/// [`wires`], the release of `strength` times the model's rated tensile
/// strength.
fn wires_of_strength(m: &mut model::Model, strength: f64) -> (String, String) {
    let own = m.line.sections[0].cable.clone();
    let dir = root().join("libraries/cables");
    let (file, one) = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| {
            let p = e.ok()?.path();
            let name = p.file_name()?.to_str()?.to_owned();
            let text = std::fs::read_to_string(&p).ok()?;
            let one = ohl_session::country::only_entry(&name, &text, &own).ok()?;
            Some((name, one))
        })
        .next()
        .expect("the wire's file");
    let scaled = |l: &str, key: &str, f: f64| -> Option<String> {
        let rest = l.trim_start().strip_prefix(key)?.strip_prefix(" = \"")?;
        let (num, unit) = rest.split_once(' ')?;
        let v: f64 = num.parse().ok()?;
        Some(format!("{key} = \"{} {unit}", v * f))
    };
    let heavier: String = one
        .lines()
        .map(|l| {
            scaled(l, "mass_per_length", 1.25)
                .or_else(|| scaled(l, "diameter", 1.2))
                .or_else(|| scaled(l, "rated_tensile_strength", strength))
                .unwrap_or_else(|| l.to_owned())
        })
        .collect::<Vec<_>>()
        .join("\n");
    let heavy = format!("{own}__route1");
    let text = ohl_session::country::renamed_entry(&file, &heavier, &own, &heavy).unwrap();
    m.library
        .add_toml(std::path::Path::new("route1.ohlw"), &text)
        .unwrap();
    let (a, b) = (m.library.get(&own).unwrap(), m.library.get(&heavy).unwrap());
    assert!(b.weight().si() > a.weight().si(), "the release is heavier");
    (own, heavy)
}

/// `line` with one library set holding `heavy` for `own`, taken by
/// `routes` (`None`: by every route and the sections on none).
fn with_set(
    line: &ohl_line::Line,
    own: &str,
    heavy: &str,
    routes: Option<Vec<String>>,
) -> ohl_line::Line {
    let mut l = line.clone();
    let every = routes.is_none();
    l.route_libraries = std::sync::Arc::new(RouteLibraries {
        sets: vec![RouteLibrary {
            routes: routes.unwrap_or_default(),
            entries: [(
                "cables".to_owned(),
                [(own.to_owned(), heavy.to_owned())].into(),
            )]
            .into(),
            words: String::new(),
        }],
        own: usize::from(every),
        ..RouteLibraries::default()
    });
    l
}

/// `line` read alone with the release: `own` replaced by `heavy`.
fn alone(line: &ohl_line::Line, own: &str, heavy: &str) -> ohl_line::Line {
    let mut l = line.clone();
    for s in &mut l.sections {
        if s.cable == own {
            s.cable = heavy.to_owned();
        }
    }
    for j in &mut l.jumpers {
        if j.cable == own {
            j.cable = heavy.to_owned();
        }
    }
    l
}

/// The default load cases, each on the model's weather cases in turn.
fn load_cases(weather: &[ohl_weather::WeatherCase]) -> Vec<ohl_loads::LoadCase> {
    let mut out = ohl_loads::default_load_cases().cases;
    for (k, c) in out.iter_mut().enumerate() {
        c.weather = weather[k % weather.len()].name.clone();
    }
    out
}

fn dbg<T: std::fmt::Debug>(v: &T) -> String {
    format!("{v:?}")
}

/// The checks that read the wire type beside the shapes solved, and the sag to
/// limits, as text: the tensions, the sections sagged, the galloping spans, the
/// phases' conductors, ice shedding (with how long the jumps over time take).
fn checks_by_wire(m: &model::Model, line: &ohl_line::Line) -> [(&'static str, String); 5] {
    use ohl_clearance::{galloping, ice_shedding, phase_distance, tension};
    let weather: Vec<ohl_weather::WeatherCase> = m.cases.iter().map(|c| c.case.clone()).collect();
    let weather = &weather[..];
    let library = &m.library;
    let iced = weather.iter().find(|c| c.name == "glaze ice").unwrap();
    let shapes: Vec<ohl_line::solve::SectionShape> =
        (ohl_line::solve::solve_line(line, library, iced).into_iter())
            .map(Result::unwrap)
            .collect();
    let rules = [tension::TensionRule {
        cases: vec![iced.name.clone()],
        factor: 0.4,
        ..tension::TensionRule::blank("invented")
    }];
    let (filter, budget) = (Default::default(), ohl_loads::default_budget());
    let solved = [(&iced.name[..], None, &shapes[..])];
    let tensions = tension::check(line, library, &solved, &rules, &filter);
    let sagged = tension::sag_to_limits(line, library, &rules, weather, &[], &filter, &budget);
    let jump = |method| ice_shedding::IceSheddingRule {
        cases: vec![iced.name.clone()],
        method,
        distance: ohl_clearance::rules::Requirement::Fixed(100.0),
        ..ice_shedding::IceSheddingRule::blank("invented")
    };
    let jumps = [jump(ice_shedding::Method::Simplified)];
    let over_time = [jump(ice_shedding::Method::Dynamic)];
    let solved = [(iced, None, &shapes[..])];
    let ask = |rules| ice_shedding::Ask {
        line,
        library,
        rules,
        cases: weather,
        checked: weather.len(),
        solved: &solved,
        failed: &[],
        filter: &filter,
        keep: None,
        targets: None,
    };
    let ice = ice_shedding::check_told(&ask(&jumps), &Default::default(), &budget);
    let long = ice_shedding::over_time::planned(&ask(&over_time));
    let guess = ice_shedding::over_time::expected(&ask(&over_time));
    assert!(long.is_some() && guess.is_some());
    [
        ("tensions", dbg(&tensions)),
        ("sagged", dbg(&(&sagged.sections, &sagged.notes))),
        (
            "galloping",
            dbg(&galloping::galloping_wires(line, &shapes, library)),
        ),
        (
            "phases",
            dbg(&phase_distance::conductors(line, &shapes, library)),
        ),
        ("ice shedding", dbg(&(ice, long, guess))),
    ]
}

/// The sections of `line` at 600 A. A set's place in its line's list is no
/// result (the lines compared have lists of their own): left out.
fn rated(
    line: &ohl_line::Line,
    library: &ohl_cables::Library,
    ambient: &[ohl_thermal::Ambient],
) -> Vec<ohl_thermal::sections::SectionHeat> {
    let mut heat = ohl_thermal::sections::section_temperatures(
        line,
        library,
        ohl_thermal::Method::default(),
        ambient,
        ohl_thermal::sections::Current::Given(600.0),
        None,
    );
    for way in heat.iter_mut().flat_map(|h| &mut h.wires) {
        way.set = 0;
    }
    heat
}

/// Each family's output on `line`, as text.
fn families(m: &mut model::Model, line: &ohl_line::Line) -> Vec<(&'static str, String)> {
    let weather: Vec<ohl_weather::WeatherCase> = m.cases.iter().map(|c| c.case.clone()).collect();
    let loads = ohl_loads::structure_loads(
        line,
        &m.library,
        &weather,
        &load_cases(&weather),
        &ohl_loads::default_budget(),
    );
    let ambient = [ohl_thermal::Ambient::still("still", 35.0)];
    let heat = rated(line, &m.library, &ambient);
    let currents = ohl_electrical::magnetic::thermal_currents(
        line,
        &m.library,
        ohl_thermal::Method::default(),
        &ambient[0],
        80.0,
    );
    let bom = ohl_bom::bill_of_materials(line, &m.library, &ohl_bom::cost::Hardware::default());
    let saved = std::mem::replace(&mut m.line, line.clone().into());
    let rules = ohl_clearance::RuleSet::parse(
        "[[rule]]\nname = \"between wires\"\ntarget = \"same_line\"\nradial = 400.0\n",
    )
    .unwrap()
    .rules;
    let clearances = crate::clearance::run(&crate::clearance::Input {
        solved: None,
        ..super::clearances::clearance_input(m, rules)
    })
    .map(|r| r.findings);
    m.line = saved;
    vec![
        ("structure loads", dbg(&loads)),
        ("thermal ratings of the sections", dbg(&heat)),
        ("thermal ratings of the circuits", dbg(&currents)),
        ("bill of materials", dbg(&bom.cables)),
        ("wire clearances", dbg(&clearances)),
        ("tables (wire ids)", dbg(&line.route_wires().sections)),
    ]
}

#[test]
fn one_set_on_every_route_reads_as_the_line_alone_with_its_release() {
    let mut m = synthetic();
    let (own, heavy) = wires(&mut m);
    // No set: every reader as before (the line itself, borrowed).
    assert!(matches!(
        m.line.reading_wires(),
        std::borrow::Cow::Borrowed(_)
    ));
    let line = m.line.clone();
    let base = families(&mut m, &line);
    let set = families(&mut m, &with_set(&line, &own, &heavy, None));
    let read_alone = families(&mut m, &alone(&line, &own, &heavy));
    for ((what, a), (_, b)) in set.iter().zip(&read_alone) {
        assert_eq!(
            a, b,
            "{what}: one set on every route as the line read alone with it"
        );
    }
    for ((what, a), (_, b)) in set.iter().zip(&base) {
        if *what != "wire clearances" {
            assert_ne!(a, b, "{what}: the heavier wire is read");
        }
    }
}

/// The checks that read a wire type beside the shapes solved, every route
/// pinned to a release of its own, as the line that names that version
/// (2026-12-30: with the strength, the weight and the diameter of the line's).
#[test]
fn the_checks_of_a_solved_wire_read_the_routes_version() {
    let mut m = synthetic();
    let (own, heavy) = wires(&mut m);
    let routes = m.line.routes.iter().map(|r| r.id.clone()).collect();
    let set = checks_by_wire(&m, &with_set(&m.line, &own, &heavy, Some(routes)));
    let read_alone = checks_by_wire(&m, &alone(&m.line, &own, &heavy));
    let base = checks_by_wire(&m, &m.line);
    for (((what, a), (_, b)), (_, line)) in set.iter().zip(&read_alone).zip(&base) {
        assert_eq!(a, b, "{what}");
        assert_ne!(a, line, "{what}: the heavier wire is read");
    }
}

#[test]
fn a_route_on_a_heavier_wire_reads_it_on_its_sections() {
    let mut m = synthetic();
    let (own, heavy) = wires(&mut m);
    assert!(m.line.routes.len() >= 2, "the example has two routes");
    let route = m.line.routes[1].id.clone();
    let line = with_set(&m.line, &own, &heavy, Some(vec![route.clone()]));
    let sets = line.parameter_sets();
    let on: Vec<bool> = (0..line.sections.len())
        .map(|k| sets.sets[sets.governing(k)].1.contains(&route))
        .collect();
    assert!(on.iter().any(|&x| x) && on.iter().any(|&x| !x));
    let w = line.route_wires();
    let read_alone = alone(&m.line, &own, &heavy);
    for (k, s) in m.line.sections.iter().enumerate() {
        let want = if on[k] {
            &read_alone.sections[k].cable
        } else {
            &s.cable
        };
        assert_eq!(&w.sections[k], want, "section {}", s.id);
    }
    // The thermal ratings per section: the route's on its sections, the
    // model's elsewhere.
    let ambient = [ohl_thermal::Ambient::still("still", 35.0)];
    let heat = |l: &ohl_line::Line| rated(l, &m.library, &ambient);
    let (mixed, model_only, heavy_only) = (heat(&line), heat(&m.line), heat(&read_alone));
    for k in 0..mixed.len() {
        let want = if on[k] {
            &heavy_only[k]
        } else {
            &model_only[k]
        };
        assert_eq!(dbg(&mixed[k]), dbg(want), "section {}", mixed[k].section);
    }
    // The bill of materials: the release a line of its own.
    let bom = ohl_bom::bill_of_materials(&line, &m.library, &ohl_bom::cost::Hardware::default());
    assert!(bom.cables.iter().any(|c| c.cable == heavy));
    assert!(bom.cables.iter().any(|c| c.cable == own));
    // The structure loads at a structure where only the route's sections
    // hang: those of the line read alone with the release.
    let weather: Vec<ohl_weather::WeatherCase> = m.cases.iter().map(|c| c.case.clone()).collect();
    let cases = load_cases(&weather);
    let budget = ohl_loads::default_budget();
    let loads = |l: &ohl_line::Line| {
        ohl_loads::structure_loads(l, &m.library, &weather, &cases, &budget).unwrap()
    };
    let (mixed, heavy_only, model_only) = (loads(&line), loads(&read_alone), loads(&m.line));
    let only_route: std::collections::BTreeSet<String> = line
        .structures
        .iter()
        .map(|s| s.id.clone())
        .filter(|t| {
            let at: Vec<usize> = (0..line.sections.len())
                .filter(|&k| line.sections[k].points.iter().any(|p| p.structure == *t))
                .collect();
            !at.is_empty() && at.iter().all(|&k| on[k])
        })
        .collect();
    assert!(!only_route.is_empty());
    let at = |r: &[ohl_loads::CaseLoads], t: &str| -> String {
        dbg(&r
            .iter()
            .map(|c| {
                c.loads
                    .iter()
                    .filter(|l| l.structure == t)
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>())
    };
    for t in &only_route {
        assert_eq!(at(&mixed, t), at(&heavy_only, t), "structure {t}");
        assert_ne!(at(&mixed, t), at(&model_only, t), "structure {t}");
    }
}

/// What the app works out for one section being edited — a tension or a sag
/// typed in the table, the lengths it is clipped in with — and the initial
/// tension of the Sections table take the route's own version of its wire type
/// (2026-12-30: the line's): as on the line that names that version.
#[test]
fn a_section_edited_reads_its_routes_own_wire() {
    let mut m = synthetic();
    // (One with creep data: what is worked back depends on it.)
    let mut line = m.line.clone();
    line.sections
        .iter_mut()
        .for_each(|s| s.cable = "us-acsr-drake".into());
    m.line = line;
    let (own, heavy) = wires(&mut m);
    let route = m.line.routes[1].id.clone();
    let set = with_set(&m.line, &own, &heavy, Some(vec![route]));
    let read = set.route_wires().sections;
    let k = read.iter().position(|w| *w == heavy).unwrap();
    let id = m.line.sections[k].id.clone();
    let budget = ohl_loads::default_budget();
    let alone = alone(&m.line, &own, &heavy);
    let plain = m.line.clone();
    let mut of = |line: &ohl_line::Line| {
        let mut line = line.clone();
        line.sections[k].stringing = ohl_line::Stringing::Tension {
            horizontal_tension: 22_000.0,
            temperature: 15.0,
            condition: ohl_line::StrungAt::Creep,
        };
        let cell = crate::tables::worked_back_cell(&line, &m.library, &id, &budget);
        line.sections[k].stringing = ohl_line::Stringing::tension(22_000.0, 15.0);
        m.line = line.into();
        let form = || crate::editors::SectionForm::of(&m, &id).unwrap();
        let mut clipped = form();
        clipped.clip_in(&m).unwrap();
        let mut typed = form();
        let iced = m.cases.iter().find(|c| c.case.name == "glaze ice").unwrap();
        crate::tables::reach_sag(&mut typed, &m, &iced.case, 9.0).unwrap();
        (cell, dbg(&clipped.stringing), dbg(&typed.stringing))
    };
    let (cell, clipped, typed) = of(&set);
    let expected = of(&alone);
    assert_eq!(
        (&cell, &clipped, &typed),
        (&expected.0, &expected.1, &expected.2)
    );
    let lines = of(&plain);
    assert!(cell.is_ok() && cell != lines.0, "{cell:?}");
    assert!(
        clipped != lines.1 && typed != lines.2,
        "{typed} {}",
        lines.2
    );
}

#[test]
fn a_structure_on_routes_of_two_versions_takes_each_sets_own() {
    // A structure shared by two routes naming an insulator assembly the
    // second route's set holds a version of its own of (question 26).
    let m = synthetic();
    let line = &m.line;
    let of = line.structure_routes();
    let t = line
        .structures
        .iter()
        .find(|s| of.get(&s.id).is_some_and(|r| r.len() >= 2) && !s.strings.is_empty())
        .expect("a structure on two routes");
    let routes = of[&t.id].clone();
    let mut l = line.clone();
    for s in &mut l.structures {
        if s.id == t.id {
            s.strings[0].insulator = Some("assembly".into());
        }
    }
    let mut longer = l.structure(&t.id).unwrap().clone();
    longer.strings[0].length += 0.5;
    let entries = [(
        "insulators".to_owned(),
        [("assembly".to_owned(), "assembly__v2".to_owned())].into(),
    )]
    .into();
    let unresolved = RouteLibraries {
        sets: vec![RouteLibrary {
            routes: vec![routes[1].clone()],
            entries,
            words: String::new(),
        }],
        ..RouteLibraries::default()
    };
    l.route_libraries = std::sync::Arc::new(unresolved.clone());
    let several = l.structures_of_several_versions(&of);
    assert_eq!(several.len(), 1, "{several:?}");
    // Not resolved under each: said NOT ON THE SAFE SIDE.
    let notes = l.route_library_notes();
    assert!(
        notes
            .iter()
            .any(|n| n.starts_with("NOT ON THE SAFE SIDE") && n.contains(&t.id))
    );
    // Resolved under each (as `Line::resolve_with` keeps them): each
    // set's solve takes its own version, the notes say so (no longer NOT
    // ON THE SAFE SIDE).
    let own = l.structure(&t.id).unwrap().clone();
    l.route_libraries = std::sync::Arc::new(RouteLibraries {
        resolved: [
            (0, [(t.id.clone(), own.clone())].into()),
            (1, [(t.id.clone(), longer.clone())].into()),
        ]
        .into(),
        ..unresolved
    });
    let notes = l.route_library_notes();
    assert!(
        notes
            .iter()
            .any(|n| n.starts_with("Structure ") && n.contains(&t.id))
    );
    assert!(
        !notes
            .iter()
            .any(|n| n.contains(&t.id) && n.starts_with("NOT ON THE SAFE SIDE"))
    );
    let sets = l.parameter_sets();
    for (p, _) in &sets.sets {
        let under = l.with_parameters(p);
        let want = if p.library == 1 { &longer } else { &own };
        assert_eq!(under.structure(&t.id).unwrap(), want, "set {}", p.library);
    }
    // The structure loads' envelope takes it under each set.
    let variants = ohl_loads::parameter_sets::load_variants(&l);
    assert!(
        variants
            .iter()
            .any(|(_, v, at)| at.contains(&t.id) && v.structure(&t.id).unwrap() == &longer)
    );
}

/// Question 32 (2026-12-26): what looks a structure's type up by its id reads
/// the version its route holds. T4, on a route pinned to a release of type-02
/// with one member less, is drawn as that version, T2 as the model's; the
/// release's file is not changed from the line, and what is handed the
/// model's file says so. Without such a set the line reads its own types.
#[test]
fn a_structure_is_drawn_as_its_routes_version_of_its_type() {
    const OWN: &str = "type-02__route1";
    let mut m = typed_project_with("route-type", |dir| {
        let text = std::fs::read_to_string(dir.join("type-02.ohls")).unwrap();
        let mut doc: toml_edit::DocumentMut = text.parse().unwrap();
        doc["id"] = toml_edit::value(OWN);
        let members = doc["member"].as_array_of_tables_mut().unwrap();
        members.remove(members.len() - 1);
        std::fs::write(dir.join(format!("{OWN}.ohls")), doc.to_string()).unwrap();
    });
    let drawn = |m: &model::Model, id: &str| {
        let st = m.line.structure(id).unwrap();
        crate::scene::placed_members(&m.bodies, &m.type_versions(), st).len()
    };
    let (t2, t4) = (drawn(&m, "T2"), drawn(&m, "T4"));
    assert_eq!(t2, t4);
    assert!(m.type_versions().is_empty());
    assert!(crate::structure_app::models_file_note(&m).is_none());
    let mut line = m.line.clone();
    for (id, route) in [("T2", "main"), ("T4", "branch")] {
        let s = line.structures.iter_mut().find(|s| s.id == id).unwrap();
        s.routes = vec![route.into()];
    }
    line.route_libraries = std::sync::Arc::new(RouteLibraries {
        sets: vec![RouteLibrary {
            routes: vec!["branch".into()],
            entries: [(
                "structures".to_owned(),
                [("type-02".to_owned(), OWN.to_owned())].into(),
            )]
            .into(),
            words: String::new(),
        }],
        ..RouteLibraries::default()
    });
    m.line = line;
    m.line_version += 1;
    assert_eq!((drawn(&m, "T2"), drawn(&m, "T4")), (t2, t4 - 1));
    let steel = |id: &str| {
        let of = |s: &ohl_line::Structure| s.id == id;
        crate::electric_field::steel_of_these(&m, &of).0.len()
    };
    assert_eq!(steel("T4") + 1, steel("T2"));
    let note = crate::structure_app::models_file_note(&m).unwrap();
    assert!(note.starts_with("NOT ON THE SAFE SIDE") && note.contains("T4"));
    assert!(!note.contains("T2"), "{note}");
    // The release's type is not changed from the line.
    let label = m.line.structure("T4").unwrap().points[0].label.clone();
    let how = ohl_structure_edit::links::LinkHow::Onto;
    let why = crate::link_tool::type_edit(&m, "T4", &label, "none", how, false).unwrap_err();
    assert!(
        why.contains("a release of its own of type type-02"),
        "{why}"
    );
}

/// The Wire tensions window on a line whose sections are on two routes, one
/// with a heavier wire of its own (2026-12-30; before, the first route's wire
/// alone): each row is the worst of the whole line solved under each set, bit
/// for bit, with a column that names it; with one route worked on, the same
/// rows of its sections; at calculation level 3 never below level 2.
#[test]
fn the_wire_tensions_window_keeps_the_worst_set() {
    use ohl_clearance::tension::{self, TensionRow, TensionRule};
    let mut m = synthetic();
    let (own, heavy) = wires_of_strength(&mut m, 0.75);
    let (main, branch) = (m.line.routes[0].id.clone(), m.line.routes[1].id.clone());
    // S3 alone on both.
    let at: Vec<String> = m.line.sections[2]
        .points
        .iter()
        .map(|p| p.structure.clone())
        .collect();
    let mut line = with_set(&m.line, &own, &heavy, Some(vec![branch.clone()]));
    for s in line.structures.iter_mut().filter(|s| at.contains(&s.id)) {
        s.routes = vec![main.clone(), branch.clone()];
    }
    m.line = line.into();
    let sets = m.line.parameter_sets();
    assert!(sets.own[2].len() == 2, "{:?}", sets.of_section);
    let rule = TensionRule {
        factor: 0.5,
        cases: vec!["glaze ice".into()],
        ..TensionRule::blank("invented")
    };
    let run = |m: &model::Model| {
        let mut w: crate::wire_tensions::WireTensionsWindow =
            crate::check_ui::with_rules(vec![rule.clone()]);
        w.start(m, &egui::Context::default());
        super::calculation_level::wait(&mut w.job).unwrap()
    };
    let key = |r: &TensionRow| (r.section.clone(), r.span);
    let ice = &(m.cases.iter().find(|c| c.case.name == "glaze ice").unwrap()).case;
    let under = |i: usize| -> Vec<TensionRow> {
        let line = m.line.with_parameters(&sets.sets[i].0);
        let shapes: Vec<ohl_line::solve::SectionShape> =
            (ohl_line::solve::solve_line(&line, &m.library, ice).into_iter())
                .map(Result::unwrap)
                .collect();
        let solved = [("glaze ice", None, &shapes[..])];
        let rules = std::slice::from_ref(&rule);
        tension::check(&line, &m.library, &solved, rules, &Default::default()).rows
    };
    let each = [under(0), under(1)];
    let whole = run(&m).report;
    assert!(!whole.rows.is_empty());
    let mut taken = std::collections::BTreeSet::new();
    for r in &whole.rows {
        let k = m
            .line
            .sections
            .iter()
            .position(|s| s.id == r.section)
            .unwrap();
        let of = |i: usize| each[i].iter().find(|x| key(x) == key(r)).unwrap().usage;
        let most = (sets.own[k].iter()).map(|&i| of(i)).fold(0.0, f64::max);
        assert_eq!(r.usage, most, "{r:?}");
        assert_eq!(r.under.is_some(), sets.own[k].len() > 1, "{r:?}");
        taken.extend(r.under.clone());
    }
    assert!(taken.contains(&sets.words(1)), "{taken:?}");
    let said = |notes: &[String], words: &str| notes.iter().any(|n| n.contains(words));
    assert!(!said(&whole.notes, "under the first route's only"));
    assert!(said(&whole.notes, "kept and its parameters named"));

    // The branch worked on.
    m.set_work_routes([branch].into());
    let part = run(&m).report;
    let sections: std::collections::BTreeSet<&str> =
        part.rows.iter().map(|r| r.section.as_str()).collect();
    assert!(sections.contains("S3") && !part.rows.is_empty());
    let of_whole: Vec<&TensionRow> = (whole.rows.iter())
        .filter(|r| sections.contains(r.section.as_str()))
        .collect();
    assert_eq!(dbg(&part.rows.iter().collect::<Vec<_>>()), dbg(&of_whole));
    m.set_work_routes(Default::default());

    // At calculation level 3 (the example's types have a pole among them).
    m.line.solver.structures = ohl_line::StructuresInSolve::Linear;
    let three = run(&m).report;
    assert_eq!(three.rows.len(), whole.rows.len());
    for r in &three.rows {
        let two = whole.rows.iter().find(|x| key(x) == key(r)).unwrap();
        assert!(r.usage >= two.usage * (1.0 - 1e-6), "{r:?} {two:?}");
    }
}

/// The String checks window on a line whose sections are on two routes, one
/// with a heavier wire of its own (2026-12-31; before, the first route's wire
/// alone): each limit of a string is the worst of the whole line solved under
/// each set, bit for bit, once, in a column that names the set; with one route
/// worked on, the same rows of its strings; at calculation level 3 never below
/// level 2.
#[test]
fn the_string_checks_window_keeps_the_worst_set() {
    use ohl_clearance::strings::{self, StringRow, StringRule};
    let mut m = synthetic();
    let (own, heavy) = wires(&mut m);
    let (main, branch) = (m.line.routes[0].id.clone(), m.line.routes[1].id.clone());
    // S3 alone on both.
    let at: Vec<String> = m.line.sections[2]
        .points
        .iter()
        .map(|p| p.structure.clone())
        .collect();
    let mut line = with_set(&m.line, &own, &heavy, Some(vec![branch.clone()]));
    for s in &mut line.structures {
        if at.contains(&s.id) {
            s.routes = vec![main.clone(), branch.clone()];
        }
        s.strings.iter_mut().for_each(|x| x.max_load = Some(2e5));
    }
    m.line = line.into();
    let sets = m.line.parameter_sets();
    assert!(sets.own[2].len() == 2, "{:?}", sets.of_section);
    let rule = StringRule {
        cases: vec!["glaze ice".into()],
        max_swing_deg: Some(60.0),
        ..StringRule::blank("invented")
    };
    let run = |m: &model::Model| {
        let mut w: crate::string_checks::StringChecksWindow =
            crate::check_ui::with_rules(vec![rule.clone()]);
        w.start(m, &egui::Context::default());
        super::calculation_level::wait(&mut w.job).unwrap()
    };
    let key = |r: &StringRow| (r.structure.clone(), r.string.clone(), r.measure);
    let ice = &(m.cases.iter().find(|c| c.case.name == "glaze ice").unwrap()).case;
    let under = |i: usize| -> Vec<StringRow> {
        let line = m.line.with_parameters(&sets.sets[i].0);
        let shapes: Vec<ohl_line::solve::SectionShape> =
            (ohl_line::solve::solve_line(&line, &m.library, ice).into_iter())
                .map(Result::unwrap)
                .collect();
        let solved = [("glaze ice", None, &shapes[..])];
        let rules = std::slice::from_ref(&rule);
        strings::check(&line, &solved, &[], rules, &Default::default()).rows
    };
    let each = [under(0), under(1)];
    let whole = run(&m).report;
    assert!(!whole.rows.is_empty());
    let mut taken = std::collections::BTreeSet::new();
    let mut keys = std::collections::HashSet::new();
    for r in &whole.rows {
        assert!(keys.insert(key(r)), "twice: {r:?}");
        let mut sections = m.line.sections.iter();
        let k = sections.position(|s| s.id == r.section).unwrap();
        let of = |i: usize| each[i].iter().find(|x| key(x) == key(r)).unwrap().usage;
        let most = (sets.own[k].iter()).map(|&i| of(i)).fold(0.0, f64::max);
        assert_eq!(r.usage, most, "{r:?}");
        assert_eq!(r.under.is_some(), sets.own[k].len() > 1, "{r:?}");
        taken.extend(r.under.clone());
    }
    assert!(taken.contains(&sets.words(1)), "{taken:?}");
    let said = |notes: &[String], words: &str| notes.iter().any(|n| n.contains(words));
    assert!(!said(&whole.notes, "under the first route's only"));
    assert!(said(&whole.notes, "kept and its parameters named"));

    // The branch worked on.
    m.set_work_routes([branch].into());
    let part = run(&m).report;
    let strings: std::collections::HashSet<_> = part.rows.iter().map(key).collect();
    assert!(part.rows.iter().any(|r| r.section == "S3"));
    let of_whole: Vec<&StringRow> = (whole.rows.iter())
        .filter(|r| strings.contains(&key(r)))
        .collect();
    assert_eq!(dbg(&part.rows.iter().collect::<Vec<_>>()), dbg(&of_whole));
    m.set_work_routes(Default::default());

    // At calculation level 3 (the example's types have a pole among them).
    m.line.solver.structures = ohl_line::StructuresInSolve::Linear;
    let three = run(&m).report;
    assert_eq!(three.rows.len(), whole.rows.len());
    for r in &three.rows {
        let two = whole.rows.iter().find(|x| key(x) == key(r)).unwrap();
        assert!(r.usage >= two.usage * (1.0 - 1e-6), "{r:?} {two:?}");
    }
}
