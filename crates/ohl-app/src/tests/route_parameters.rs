// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Parameters per route (O17, the one country-wide model's C3) in the
//! check windows: one set on every route gives the line's results; a
//! section on routes of different sets is checked under each by the wire
//! clearances, and the other results say where they take its own routes' set.

use super::*;

/// The rule every pair of the example's wires comes within.
fn rules() -> Vec<ohl_clearance::Rule> {
    ohl_clearance::RuleSet::parse(
        "[[rule]]\nname = \"between wires\"\ntarget = \"same_line\"\nradial = 400.0\n",
    )
    .unwrap()
    .rules
}

fn run(m: &model::Model) -> crate::clearance::Report {
    crate::clearance::run(&crate::clearance::Input {
        solved: None,
        ..super::clearances::clearance_input(m, rules())
    })
    .unwrap()
}

/// A set differing from the line's (softer strings).
fn other(line: &ohl_line::Line) -> ohl_line::parameters::Parameters {
    let mut p = line.parameters();
    p.defaults.insulator_stiffness *= 0.25;
    p
}

#[test]
fn one_set_on_every_route_checks_as_the_line() {
    let mut m = synthetic();
    let before: Vec<String> = run(&m).findings.iter().map(|f| format!("{f:?}")).collect();
    assert!(!before.is_empty());
    let own = m.line.parameters();
    for r in &mut m.line.routes {
        r.parameters = Some(own.clone());
    }
    let after: Vec<String> = run(&m).findings.iter().map(|f| format!("{f:?}")).collect();
    assert_eq!(after, before);
    // The fields: computed once, as before (C3's question 18).
    assert!(crate::field_envelope::variants(&m.line).is_none());
}

#[test]
fn a_section_on_routes_of_two_sets_is_checked_under_each() {
    let mut m = synthetic();
    let p = other(&m.line);
    m.line.routes[1].parameters = Some(p);
    let sets = m.line.parameter_sets();
    assert_eq!(sets.sets.len(), 2);
    let several: Vec<String> = sets
        .several()
        .into_iter()
        .map(|k| m.line.sections[k].id.clone())
        .collect();
    assert!(several.contains(&"S3".to_owned()), "{several:?}");
    let report = run(&m);
    // Findings under the other set, named.
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.rule.ends_with("(under route branch's parameters)")
                || f.rule.ends_with("(under the line's parameters)")),
        "{:?}",
        report.findings.iter().map(|f| &f.rule).collect::<Vec<_>>()
    );
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains("on routes of different parameters")),
        "{:?}",
        report.notes
    );
    // The fields: computed again under the route's set (C3's question
    // 18); the same electrical settings, so no note of them.
    let v = crate::field_envelope::variants(&m.line).unwrap();
    assert_eq!(v.runs.len(), 1);
    let notes = v.notes("the magnetic field", &[]);
    assert!(notes[0].contains("route branch's parameters"), "{notes:?}");
    assert!(
        notes
            .iter()
            .all(|n| !n.contains("one set's electrical settings")),
        "{notes:?}"
    );
}

/// C3's question 18: the magnetic field's envelope — each profile the
/// larger of the field as before and under the set of its span's own
/// routes; a span of none of the other set's routes as before.
#[test]
fn the_fields_envelope_keeps_the_larger_per_span() {
    let mut m = synthetic();
    let p = other(&m.line);
    m.line.routes[1].parameters = Some(p);
    let v = crate::field_envelope::variants(&m.line).unwrap();
    let case = m.cases[0].case.clone();
    let all: std::collections::BTreeSet<String> =
        m.line.sections.iter().map(|s| s.id.clone()).collect();
    let field = |line: &ohl_line::Line| {
        let solved = crate::model::Solved::as_shown(line, &m.library, case.clone());
        let settings = ohl_electrical::magnetic::Settings {
            height: 1.0,
            width: 30.0,
            step: 5.0,
            profiles: true,
            stations: ohl_scope::fields::stations_of(line, &all),
            currents: ohl_electrical::magnetic::circuits(line)
                .into_iter()
                .map(|c| ohl_electrical::magnetic::CircuitCurrent {
                    circuit: c.system.clone(),
                    amps: 1000.0,
                    reverse: false,
                })
                .collect(),
            ..ohl_electrical::magnetic::Settings::default()
        };
        let src = ohl_electrical::Sources {
            line,
            library: &m.library,
            shapes: &solved.shapes,
            temperature: case.temperature,
            ground: None,
            jumpers: &solved.jumpers,
        };
        ohl_electrical::magnetic::run_keeping(&src, &settings, None)
            .unwrap()
            .0
    };
    let before = field(&m.line);
    let under = field(&v.runs[0].1);
    let mut env = before.clone();
    use crate::field_envelope::Enveloped;
    let taken = env.take_larger(under.clone(), &v, 0, &v.runs[0].0);
    assert_eq!(env.profiles.len(), before.profiles.len());
    let sets = m.line.parameter_sets();
    let mut on_branch = 0;
    for ((e, b), u) in env
        .profiles
        .iter()
        .zip(&before.profiles)
        .zip(&under.profiles)
    {
        assert!(e.max_ut >= b.max_ut, "{}–{}", e.from, e.to);
        // Of the branch's set: the larger of both; else as before.
        let branch = m.line.sections.iter().enumerate().any(|(k, s)| {
            sets.own[k].contains(&1)
                && s.points.windows(2).any(|w| {
                    (w[0].structure == e.from && w[1].structure == e.to)
                        || (w[0].structure == e.to && w[1].structure == e.from)
                })
        });
        if branch {
            on_branch += 1;
            assert_eq!(e.max_ut, b.max_ut.max(u.max_ut), "{}–{}", e.from, e.to);
        } else {
            assert_eq!(e.max_ut, b.max_ut, "{}–{}", e.from, e.to);
        }
    }
    assert!(on_branch > 0);
    let same = env
        .profiles
        .iter()
        .zip(&before.profiles)
        .all(|(e, b)| e.max_ut == b.max_ut);
    assert_eq!(taken.is_empty(), same);
    // Every profile larger under the set: taken (and named) on the
    // branch's spans only.
    let mut larger = before.clone();
    for p in &mut larger.profiles {
        p.max_ut += 1.0;
    }
    let mut env = before.clone();
    let taken = env.take_larger(larger, &v, 0, &v.runs[0].0);
    assert_eq!(taken.len(), on_branch, "{taken:?}");
    assert!(
        taken
            .iter()
            .all(|t| t.ends_with(&format!("({})", v.runs[0].0)))
    );
    let raised = env
        .profiles
        .iter()
        .zip(&before.profiles)
        .filter(|(e, b)| e.max_ut > b.max_ut)
        .count();
    assert_eq!(raised, on_branch);
    assert!(raised < before.profiles.len());
}

/// The structure loads' inputs of `m` (every case of its library, level 2).
fn load_inputs(m: &model::Model) -> crate::loads::Inputs {
    let library = ohl_loads::LoadCases::load(m.sources.load_cases.as_deref().unwrap()).unwrap();
    crate::loads::Inputs {
        line: ohl_line::Line::clone(&m.line),
        library: m.library.clone(),
        types: m.types.as_ref().map(|(t, _)| t.clone()).unwrap_or_default(),
        weather: m.cases.iter().map(|c| c.case.clone()).collect(),
        sections: m.section_library(),
        cases: Ok(library.cases.clone()),
        known: library.cases.iter().map(|c| c.name.clone()).collect(),
        local: false,
        level: ohl_line::solve::flexible::CalculationLevel::Rigid,
        plan: None,
    }
}

fn governing(s: &ohl_loads::capacity::StructureUsage) -> Option<f64> {
    s.governing().map(|c| c.usage)
}

/// The usage of structure `id` in `case` of `usage`.
fn usage_of(usage: &[ohl_loads::capacity::CaseUsage], case: &str, id: &str) -> Option<f64> {
    usage
        .iter()
        .find(|c| c.case == case)
        .and_then(|c| c.structures.iter().find(|x| x.structure == id))
        .and_then(governing)
}

/// C3's question 10, the envelope in the structure loads: a structure where
/// a section of two sets hangs keeps the larger usage of the line as given
/// and of the line preferring the other set, named; every other structure
/// as the line as given; one set on every route as the line with that set.
#[test]
fn the_structure_loads_keep_the_larger_usage_under_each_set() {
    let mut m = synthetic_project("loads-route-parameters");
    let stages = crate::loads::Stages::default;
    // One set on every route: as the line with that set.
    let p = other(&m.line);
    let mut every = ohl_line::Line::clone(&m.line);
    for r in &mut every.routes {
        r.parameters = Some(p.clone());
    }
    assert!(ohl_loads::parameter_sets::load_variants(&every).is_empty());
    let a = crate::loads::run(
        &crate::loads::Inputs {
            line: every.clone(),
            ..load_inputs(&m)
        },
        &stages(),
        0,
    )
    .unwrap();
    let b = crate::loads::run(
        &crate::loads::Inputs {
            line: every.with_parameters(&p),
            ..load_inputs(&m)
        },
        &stages(),
        0,
    )
    .unwrap();
    assert_eq!(format!("{:?}", a.usage), format!("{:?}", b.usage));
    // Route branch its own set, S3's structures on both routes: S3 taken
    // under each.
    m.line.routes[1].parameters = Some(p);
    let on: Vec<String> = m
        .line
        .sections
        .iter()
        .find(|s| s.id == "S3")
        .unwrap()
        .points
        .iter()
        .map(|x| x.structure.clone())
        .collect();
    let both: Vec<String> = m.line.routes.iter().map(|r| r.id.clone()).collect();
    for s in &mut m.line.structures {
        if on.contains(&s.id) {
            s.routes = both.clone();
        }
    }
    let variants = ohl_loads::parameter_sets::load_variants(&m.line);
    assert!(!variants.is_empty());
    let env = crate::loads::run(&load_inputs(&m), &stages(), 0).unwrap();
    let given = crate::loads::run_one(&load_inputs(&m), &stages(), 0).unwrap();
    let mut compared = 0;
    for (words, variant, at) in &variants {
        let under = crate::loads::run_one(
            &crate::loads::Inputs {
                line: variant.clone(),
                ..load_inputs(&m)
            },
            &stages(),
            0,
        )
        .unwrap();
        for case in &env.usage {
            for s in &case.structures {
                let mine = governing(s);
                let was = usage_of(&given.usage, &case.case, &s.structure);
                if !at.contains(&s.structure) {
                    assert_eq!(mine, was, "{}", s.structure);
                    continue;
                }
                let theirs = usage_of(&under.usage, &case.case, &s.structure);
                let most = match (was, theirs) {
                    (Some(a), Some(b)) => Some(a.max(b)),
                    (a, b) => a.or(b),
                };
                assert_eq!(mine, most, "{} in {}", s.structure, case.case);
                assert!(
                    s.notes.iter().any(|n| n.contains(words.as_str())),
                    "{:?}",
                    s.notes
                );
                compared += 1;
            }
        }
    }
    assert!(compared > 0, "some structure computed under the other set");
    let note = ohl_loads::parameter_sets::loads_note(&m.line, false).unwrap();
    assert!(
        note.contains("computed again under each other set"),
        "{note}"
    );
}

/// Each section at a tower under a set of its own (2026-12-25; before, all of
/// them under one at a time): two sections pulling T2 from either side balance
/// under one set, and not under two. The mixed one is kept, with its loads,
/// named; without the other route's set the tower is as before.
#[test]
fn the_structure_loads_take_each_section_under_its_own_set() {
    let mut m = synthetic();
    m.sources.load_cases = Some(root().join("examples/synthetic-line/load-cases.ohllc"));
    let file = root().join("crates/ohl-loads/tests/data/two-sections-two-sets.ohl.json");
    let line = ohl_line::Line::load(&file).unwrap();
    let mut oblique = m.cases[0].case.clone();
    oblique.name = "oblique".into();
    oblique.wind_pressure = ohl_core::units::Stress::from_pascals(1000.0);
    oblique.wind_direction = Some(ohl_weather::WindDirection::Angle(45.0));
    // Only what pulls along the line: nothing to compare but the loads.
    let mut case = ohl_loads::LoadCase::from_weather("oblique");
    (case.vertical, case.transverse) = (0.0, 0.0);
    let run = |line: &ohl_line::Line| {
        let inputs = crate::loads::Inputs {
            line: line.clone(),
            weather: vec![oblique.clone()],
            cases: Ok(vec![case.clone()]),
            known: vec!["oblique".into()],
            ..load_inputs(&m)
        };
        let run = crate::loads::run(&inputs, &crate::loads::Stages::default(), 0).unwrap();
        let loads = run.loads.unwrap();
        assert_eq!(loads.len(), 1);
        assert!(loads[0].parts.is_empty());
        let along = (loads[0].loads.iter())
            .find(|l| l.structure == "T2" && l.point == "W1")
            .unwrap()
            .factored[1];
        (along.abs(), loads[0].notes.join("\n"))
    };
    let (mixed, said) = run(&line);
    assert!(mixed > 2_000.0, "{mixed} N");
    assert!(
        said.contains("T2 under ") && said.contains("(S1)") && said.contains("(S2)"),
        "{said}"
    );
    let (one, said) = run(&line.with_parameters(&line.parameters()));
    assert!(one < 1.0, "{one} N");
    assert!(!said.contains("Parameters per route"), "{said}");
}

/// C3's question 14: the check windows' own settings the finest of the
/// sets of the sections checked, said; a line of one set keeps its own.
#[test]
fn the_check_windows_take_the_finest_settings_of_the_sets() {
    let mut m = synthetic();
    let (d, note) = crate::route_parameters::check_defaults(&m.line, None);
    assert_eq!(d, m.line.defaults);
    assert_eq!(note, None);
    let mut p = other(&m.line);
    p.defaults.clearance_wind_step = m.line.defaults.clearance_wind_step / 2.0;
    p.defaults.clearance_zone_width = m.line.defaults.clearance_zone_width + 1.0;
    p.defaults.clearance_zone_depth = m.line.defaults.clearance_zone_depth * 2.0;
    m.line.routes[1].parameters = Some(p.clone());
    let (d, note) = crate::route_parameters::check_defaults(&m.line, None);
    assert_eq!(d.clearance_wind_step, p.defaults.clearance_wind_step);
    assert_eq!(d.clearance_zone_width, p.defaults.clearance_zone_width);
    // The coarser depth not taken: the line's is finer.
    assert_eq!(d.clearance_zone_depth, m.line.defaults.clearance_zone_depth);
    let note = note.unwrap();
    assert!(note.contains("route branch's parameters"), "{note}");
    // Only sections under the line's set checked: the line's own.
    let sets = m.line.parameter_sets();
    let only: std::collections::BTreeSet<String> = (0..m.line.sections.len())
        .filter(|&k| sets.of_section[k] == vec![0])
        .map(|k| m.line.sections[k].id.clone())
        .collect();
    if !only.is_empty() {
        assert_eq!(
            crate::route_parameters::check_defaults(&m.line, Some(&only)).0,
            m.line.defaults
        );
    }
    // The settings on the line and every route's set alike: the sets the
    // sections take stay as they were.
    let with = crate::route_parameters::with_check_defaults(&m.line, &d);
    assert_eq!(with.parameter_sets().sets.len(), sets.sets.len());
}

/// Two wires each under its own route's set (2026-12-25; before, only said to
/// be left out): at the solved positions, on the swing arc between them, at
/// the wind steps of a span the band does not hold, and across a pair of
/// cases. The wires hang side by side on the same towers, the wind from 45°
/// swinging one more than the other by the two laws: nearer than under either
/// set for both.
#[test]
fn two_wires_are_checked_each_under_its_own_set() {
    use ohl_clearance::rules::WindSteps;
    use ohl_weather::ObliqueLaw;
    let mut m = synthetic();
    let both: Vec<String> = m.line.routes.iter().map(|r| r.id.clone()).collect();
    for s in &mut m.line.structures {
        s.routes = both.clone();
    }
    m.line.solver.wind.law = ObliqueLaw::CrossFlow;
    let mut p = m.line.parameters();
    p.solver.wind.law = ObliqueLaw::Projected;
    m.line.routes[1].parameters = Some(p);
    let mut wind =
        ohl_weather::WeatherCase::still("oblique", ohl_core::units::Temperature::from_celsius(5.0));
    let still = ohl_weather::WeatherCase {
        name: "still".into(),
        ..wind.clone()
    };
    wind.wind_pressure = ohl_core::units::Stress::from_pascals(1200.0);
    wind.wind_direction = Some(ohl_weather::WindDirection::Angle(45.0));
    let rules = ohl_clearance::RuleSet::parse(
        "[[rule]]\nname = \"wires\"\ntarget = \"same_line\"\nradial = 30.0\n\
         cases = [\"oblique\"]\n\
         [[rule]]\nname = \"pair\"\ntarget = \"same_line\"\nradial = 30.0\n\
         case_pairs = [[\"oblique\", \"still\"]]\n",
    )
    .unwrap()
    .rules;
    let run_at = |m: &model::Model, steps: &WindSteps, pascals: f64| {
        let mut cases = [wind.clone(), still.clone()];
        cases[0].wind_pressure = ohl_core::units::Stress::from_pascals(pascals);
        crate::clearance::run(&crate::clearance::Input {
            solved: None,
            states: ohl_clearance::zone::wind_states(&cases, |_| true, steps),
            arc: steps.arc.then(|| steps.margins()),
            ..super::clearances::clearance_input(m, rules.clone())
        })
        .unwrap()
    };
    let run = |m: &model::Model, steps: &WindSteps| run_at(m, steps, 1200.0);
    // The lowest of S1 against S2 by the rules named so.
    let lowest = |r: &crate::clearance::Report, rule: &str| {
        let of =
            |s: &Selection, id: &str| matches!(s, Selection::Span { section, .. } if section == id);
        (r.findings.iter())
            .filter(|f| f.rule == rule && of(&f.wire, "S1"))
            .filter(|f| f.other.as_ref().is_some_and(|o| of(o, "S2")))
            .min_by(|a, b| a.distance.total_cmp(&b.distance))
            .unwrap_or_else(|| panic!("no finding of {rule}"))
            .clone()
    };
    let own = |rule: &str| format!("{rule} (each wire under a set of its own)");
    let under = |rule: &str| format!("{rule} (under route branch's parameters)");
    let plain = run(&m, &WindSteps::default());
    for rule in ["wires", "pair"] {
        let f = lowest(&plain, &own(rule));
        assert!(
            f.case.contains("under route branch's parameters")
                && f.case.contains("under the line's parameters"),
            "{}",
            f.case
        );
        assert_eq!(plain.states[f.state].name, "oblique");
        let (a, b) = (lowest(&plain, rule), lowest(&plain, &under(rule)));
        if rule == "wires" {
            assert!(f.distance < a.distance.min(b.distance) - 0.1, "{f:?}");
        }
    }
    assert!(plain.rules.iter().any(|r| r.0 == own("wires")));
    assert!(plain.rules.iter().any(|r| r.0 == under("wires")));
    // The two that the jumper at T3 joins, S1 and S3, are said.
    assert!(
        plain
            .notes
            .iter()
            .any(|n| n.contains("Left out") && n.contains("S3")),
        "{:?}",
        plain.notes
    );
    // On the swing arc the two are nowhere farther apart than at its ends.
    let arc = WindSteps {
        arc: true,
        ..Default::default()
    };
    let swung = run(&m, &arc);
    let at_ends = lowest(&plain, &own("wires")).distance;
    assert!(lowest(&swung, &own("wires")).distance <= at_ends + 1e-6);
    // A span the band does not hold, at its steps (a low wind: few of them):
    // never above the run without them, and each finding at its position.
    let swung = run_at(&m, &arc, 60.0);
    crate::clearance::UNHELD.with(|u| *u.borrow_mut() = vec![(0, "S2".to_owned(), 1)]);
    let stepped = run_at(&m, &arc, 60.0);
    crate::clearance::UNHELD.with(|u| u.borrow_mut().clear());
    assert!(stepped.states.iter().any(|s| s.lifted_only));
    for r in [&plain, &swung, &stepped] {
        for f in r.findings.iter().filter(|f| !f.case.contains("swing")) {
            let at = r.states[f.state].describe();
            assert!(f.case.starts_with(&at), "{} at {at}", f.case);
        }
    }
    let (with, without) = (
        lowest(&stepped, &own("wires")),
        lowest(&swung, &own("wires")),
    );
    assert!(with.distance <= without.distance + 1e-6);
    // One set on both routes: nothing beside.
    m.line.routes[1].parameters = None;
    let one = run(&m, &WindSteps::default());
    assert!(one.findings.iter().all(|f| !f.rule.contains("own")));
}

/// The example's jumper by the wire clearances in still air and in a wind
/// from 45°, to the ground and to the wire under it: per rule and case the
/// lowest distance of each finding with the jumper, by the rule's whole name.
fn jumper_findings(line: &ohl_line::Line) -> Vec<(String, String, f64)> {
    let mut m = synthetic();
    m.line = line.clone().into();
    let still =
        ohl_weather::WeatherCase::still("still", ohl_core::units::Temperature::from_celsius(5.0));
    let mut wind = still.clone();
    wind.name = "oblique".into();
    wind.wind_pressure = ohl_core::units::Stress::from_pascals(900.0);
    wind.wind_direction = Some(ohl_weather::WindDirection::Angle(45.0));
    let rules = ohl_clearance::RuleSet::parse(
        "[[rule]]\nname = \"ground\"\ntarget = \"ground\"\nvertical = 100\n\
         [[rule]]\nname = \"wires\"\ntarget = \"same_line\"\nradial = 30\n\
         include_same_phase = true\n",
    )
    .unwrap()
    .rules;
    let steps = ohl_clearance::rules::WindSteps::default();
    // (A case at a time: a finding is the lowest of all its positions.)
    let runs = [still, wind].map(|case| {
        crate::clearance::run(&crate::clearance::Input {
            solved: None,
            states: ohl_clearance::zone::wind_states(&[case], |_| true, &steps),
            ..super::clearances::clearance_input(&m, rules.clone())
        })
        .unwrap()
    });
    let is = |s: &Selection| s.describe().contains("J-T3-branch");
    let mut lowest: std::collections::BTreeMap<(String, String), f64> = Default::default();
    let low = |s: &Selection| matches!(s, Selection::Span { section, .. } if section == "S4");
    for (r, f) in (runs.iter()).flat_map(|r| r.findings.iter().map(move |f| (r, f))) {
        let pair = |a: &Selection, b: &Selection| is(a) && low(b) || is(b) && low(a);
        if (f.other.as_ref()).map_or(is(&f.wire), |o| pair(&f.wire, o)) {
            let at = r.states[f.state].name.clone();
            let d = lowest.entry((f.rule.clone(), at)).or_insert(f64::INFINITY);
            *d = d.min(f.distance);
        }
    }
    lowest.into_iter().map(|((r, c), d)| (r, c, d)).collect()
}

/// The example whose jumpers leave their clamps at `angle` on route "branch",
/// that of the structures `on`, and with a wire of the branch (INVENTED) 5 m
/// under the jumper at T3.
fn leaving_at(angle: f64, on: &[&str]) -> ohl_line::Line {
    let mut line = synthetic().line.into_inner();
    for (id, at) in [("T3", [640.0, -4.0, 517.0]), ("T6", [640.0, 280.0, 523.0])] {
        let s = line.structures.iter_mut().find(|s| s.id == id).unwrap();
        s.wires.push(ohl_line::WirePoint {
            description: Default::default(),
            label: "LOW".into(),
            position: at,
            set: Some(50),
            weight: 0.0,
        });
    }
    let mut low = line.sections[2].clone();
    low.id = "S4".into();
    low.points = ["T3", "T6"]
        .map(|s| ohl_line::SectionPoint::new(s, 50))
        .to_vec();
    line.sections.push(low);
    let mut p = line.parameters();
    p.defaults.jumper_exit_angle_deg = angle;
    line.routes[1].parameters = Some(p);
    let ids: Vec<String> = line.routes.iter().map(|r| r.id.clone()).collect();
    for s in &mut line.structures {
        s.routes = match (s.id.as_str(), on.len()) {
            // Both routes meet at T3.
            ("T3", ..7) => ids.clone(),
            (id, _) => vec![ids[usize::from(on.contains(&id))].clone()],
        };
    }
    line.validate().unwrap();
    line
}

/// The wire clearances take a jumper as its route's parameters hang it
/// (2026-12-29; before, as the line's): the distances of the line with these
/// parameters on every route, to the ground and to the other wires.
#[test]
fn a_routes_jumper_is_as_near_as_its_parameters_hang_it() {
    let mut wrong = Vec::new();
    for by in [0.0, 90.0] {
        let line = leaving_at(by, &["T1", "T2", "T3", "T4", "T5", "T6", "T7"]);
        let own = line.with_parameters(line.routes[1].parameters.as_ref().unwrap());
        let found = jumper_findings(&line);
        let right = jumper_findings(&own);
        let before = jumper_findings(&line.with_parameters(&line.parameters()));
        assert!(found.len() >= 4, "{found:?}");
        assert_eq!(found.len(), right.len());
        for ((f, r), b) in found.iter().zip(&right).zip(&before) {
            println!(
                "leaving at {by}°: {} \"{}\": {:.3} m; by the route's parameters {:.3} m, by \
                 the line's {:.3} m",
                f.0, f.1, f.2, r.2, b.2
            );
            assert_eq!((&f.0, &f.1), (&r.0, &r.1));
            if (f.2 - r.2).abs() > 1e-9 {
                wrong.push(format!("{by} {f:?} not {}", r.2));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A jumper between two routes, one of parameters of its own: drawn either way
/// round, the wire clearances find the nearer of its two shapes (it joins the
/// two sections, which are then checked again under each other's set).
#[test]
fn a_jumper_between_two_routes_is_checked_both_ways_round() {
    let mut line = leaving_at(90.0, &["T6", "T7"]);
    let p = line.routes[1].parameters.clone().unwrap();
    let worst = |line: &ohl_line::Line| {
        let found = jumper_findings(line);
        [
            ("ground", "still"),
            ("ground", "oblique"),
            ("wires", "still"),
        ]
        .map(|(rule, case)| {
            (found.iter())
                .filter(|f| f.0.starts_with(rule) && f.1 == case)
                .map(|f| f.2)
                .fold(f64::INFINITY, f64::min)
        })
    };
    for turned in [false, true] {
        if turned {
            // (The wind is taken across the section at its first end.)
            let j = &mut line.jumpers[0];
            std::mem::swap(&mut j.from, &mut j.to);
        }
        let a = worst(&line.with_parameters(&p));
        let b = worst(&line.with_parameters(&line.parameters()));
        let got = worst(&line);
        println!("turned {turned}: {got:.3?} m; one route's {a:.3?} m, the other's {b:.3?} m");
        for k in 0..got.len() {
            let nearer = a[k].min(b[k]);
            assert!(
                (got[k] - nearer).abs() < 1e-6,
                "{} m, not {nearer} m",
                got[k]
            );
        }
    }
}

/// The string checks take the jumper in a post's clamp as its route's
/// parameters hang it (2026-12-29; before, as the line's); between two routes,
/// one of parameters of its own, as either does, the worse kept and said.
#[test]
fn a_posts_jumper_is_checked_as_its_parameters_hang_it() {
    use ohl_clearance::strings::StringRule;
    let post = |line: &ohl_line::Line| {
        let mut m = synthetic();
        m.line = line.clone().into();
        let ctx = egui::Context::default();
        let mut w: crate::string_checks::StringChecksWindow =
            crate::check_ui::with_rules(vec![StringRule::blank("own limits")]);
        w.start(&m, &ctx);
        let report = super::calculation_level::wait(&mut w.job).unwrap().report;
        let rows = report.rows.iter().filter(|r| r.string == "P90");
        let mut of: Vec<(String, f64)> = rows.map(|r| (r.case.clone(), r.value)).collect();
        of.sort_by(|a, b| a.0.cmp(&b.0));
        assert!(of.len() > 1, "{of:?}");
        let said = |n: &&String| n.starts_with("post insulators with a jumper on routes of");
        (
            of,
            report.notes.iter().find(said).cloned().unwrap_or_default(),
        )
    };
    let mut wrong = Vec::new();
    for all in [true, false] {
        let on: &[&str] = if all {
            &["T1", "T2", "T3", "T4", "T5", "T6", "T7"]
        } else {
            &["T6", "T7"]
        };
        let mut line = leaving_at(90.0, on);
        let t3 = line.structures.iter_mut().find(|s| s.id == "T3").unwrap();
        t3.points.push(ohl_line::StructurePoint {
            label: "PB".into(),
            position: [640.0, 0.0, 522.5],
            ..Default::default()
        });
        t3.wires.push(ohl_line::WirePoint {
            description: Default::default(),
            label: "PW".into(),
            position: [640.0, 0.0, 524.0],
            set: None,
            weight: 0.0,
        });
        t3.strings.push(ohl_line::InsulatorString {
            label: "P90".into(),
            top: "PB".into(),
            wire: "PW".into(),
            weight: 300.0,
            post: true,
            cantilever_load: Some(4000.0),
            ..Default::default()
        });
        // Through its clamp, from the branch's section to the main route's.
        let j = &mut line.jumpers[0];
        (j.sag, j.length) = (None, Some(14.0));
        j.edit_supports(|c| c.push(ohl_line::JumperClamp::new("PW", 0.5)));
        line.validate().unwrap();
        let p = line.routes[1].parameters.clone().unwrap();
        let (got, notes) = post(&line);
        let (route, _) = post(&line.with_parameters(&p));
        let (lines, _) = post(&line.with_parameters(&line.parameters()));
        assert_eq!(notes.contains("P90 on T3"), !all, "{notes}");
        for ((g, r), l) in got.iter().zip(&route).zip(&lines) {
            println!(
                "every structure on the route {all}, {}: {:.1} N; by the route's parameters \
                 {:.1} N, by the line's {:.1} N",
                g.0, g.1, r.1, l.1
            );
            let right = if all { r.1 } else { r.1.max(l.1) };
            if (g.1 - right).abs() > 1e-6 * right {
                wrong.push(format!("{all} {g:?}, not {right}"));
            }
        }
        assert!(got.iter().zip(&lines).any(|(g, l)| g.1 != l.1) || !all);
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Properties, the Jumpers table and the jumper window show the stiffness factor
/// and the angles a jumper is solved with, its route's where that has its own,
/// and whose they are (2026-12-29; before, the line's).
#[test]
fn a_jumpers_default_values_are_its_routes() {
    use crate::tables::TableKind;
    let mut m = synthetic();
    let mut line = leaving_at(80.0, &["T1", "T2", "T3", "T4", "T5", "T6", "T7"]);
    let route = line.routes[1].id.clone();
    let p = line.routes[1].parameters.as_mut().unwrap();
    p.defaults.jumper_stiffness_factor = 0.07;
    m.line = line.clone().into();
    let j = m.line.jumpers[0].clone();
    assert!(j.angle_from_deg.is_none() && j.stiffness_factor.is_none());
    let whose = format!("route {route}'s parameters");
    let of_wire = m.library.get(&j.cable).unwrap().bending_stiffness_max();
    let rows = TableKind::Jumpers.rows(&m, 0);
    let c = |name| rows[0].cells[TableKind::Jumpers.column(name)].as_str();
    assert_eq!((c("EI factor"), c("angle from °")), ("0.07", "80.0"));
    assert_eq!(c("angle to °"), "80.0");
    let ei: f64 = c("EI N·m²").parse().unwrap();
    assert!((ei - 0.07 * of_wire).abs() < 0.06, "{ei}, {of_wire}");
    let words = |m: &model::Model, j: &ohl_line::Jumper| {
        [
            crate::jumper_defaults::exit_words(m, j),
            crate::jumper_defaults::stiffness_words(m, j, &j.cable),
        ]
    };
    let [angles, stiffness] = words(&m, &j);
    assert_eq!(angles, format!("80° / 80° below the conductor ({whose})"));
    assert!(stiffness.contains(&format!("0.07, {whose}")), "{stiffness}");
    // One angle of its own; one not in the line yet, between the same ends.
    let mut own = j.clone();
    own.id = "new".into();
    (own.angle_to_deg, own.stiffness_factor) = (Some(20.0), Some(0.3));
    let [angles, stiffness] = words(&m, &own);
    let both = format!("80° ({whose}) / 20° (set on the jumper)");
    assert!(angles.starts_with(&both), "{angles}");
    assert!(stiffness.contains("0.30, set on the jumper"), "{stiffness}");
    // The windows.
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 1000.0))
        .build_eframe(|_| App::with_model(m, None));
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        r.select(Selection::Jumper(j.id.clone()));
        r.editor = crate::editors::JumperForm::of(&r.model, &j.id)
            .map(|f| crate::editors::Form::Jumper(Box::new(f)));
    }
    harness.run_steps(4);
    let shown = harness.query_all_by_label_contains(&whose).count();
    // Properties: the stiffness and the angles; the window: the factor and the
    // two angles.
    assert!(shown >= 5, "{shown}");
    // No route with parameters of its own: the line's.
    line.routes[1].parameters = None;
    let mut m = synthetic();
    m.line = line.into();
    let [angles, _] = words(&m, &j);
    let d = m.line.defaults.jumper_exit_angle_deg;
    assert_eq!(
        angles,
        format!("{d:.0}° / {d:.0}° below the conductor (the line's default)")
    );
}

/// **The default values of the rating** (emissivity, solar absorptivity) a
/// route has of its own rate its sections in the thermal window (2026-12-31;
/// before, the line's for all of them): the hotter of the two on both routes,
/// the row naming whose it is, the ampacity the less.
#[test]
fn the_thermal_window_takes_a_routes_own_default_values() {
    let mut m = synthetic();
    // (Its wire types without the emissivity and absorptivity they give.)
    let shipped = root().join("libraries/cables/acsr-examples.ohlw");
    let text = std::fs::read_to_string(&shipped).unwrap();
    let given = |l: &&str| l.starts_with("emissivity") || l.starts_with("solar_absorptivity");
    let bare: Vec<&str> = text.lines().filter(|l| !given(l)).collect();
    m.library = ohl_cables::Library::default();
    m.library.add_toml(&shipped, &bare.join("\n")).unwrap();
    let both: Vec<String> = m.line.routes.iter().map(|r| r.id.clone()).collect();
    for s in &mut m.line.structures {
        s.routes.clone_from(&both);
    }
    let own = m.line.parameters();
    let mut hot = own.clone();
    hot.defaults.thermal_emissivity = 0.3;
    let on = |m: &mut model::Model, p: [&ohl_line::parameters::Parameters; 2]| {
        for (r, p) in m.line.routes.iter_mut().zip(p) {
            r.parameters = Some(p.clone());
        }
        m.line_version += 1;
        crate::thermal::rated_for_tests(m, 900.0, 80.0)
    };
    let (a, b) = (on(&mut m, [&own, &own]), on(&mut m, [&hot, &hot]));
    let mixed = on(&mut m, [&own, &hot]);
    let words = format!("route {}'s parameters", both[1]);
    assert_eq!((a.len(), b.len()), (mixed.len(), mixed.len()));
    let mut rated = 0;
    for ((a, b), m) in a.iter().zip(&b).zip(&mixed) {
        assert_eq!((m.0, m.1), (b.0, b.1), "the hotter, the less ampacity");
        assert_eq!((&a.2, &b.2), (&None, &None), "one set, nothing named");
        if a.0.is_some() {
            rated += 1;
            assert!(b.0 > a.0 && b.1 < a.1, "{a:?} {b:?}");
            assert_eq!(m.2.as_deref(), Some(words.as_str()));
        }
    }
    assert!(rated > 0);
}

/// **The thermal window** searches and checks a section under each of its
/// routes' parameters: the lowest limit, the hottest temperature and the
/// least clearance at it are kept, the row naming whose they are.
#[test]
fn the_thermal_window_rates_a_section_under_each_set() {
    use crate::thermal::ClearanceMode;
    use ohl_thermal::limit::Limit;
    let mut m = synthetic();
    m.line.jumpers.clear();
    let both: Vec<String> = m.line.routes.iter().map(|r| r.id.clone()).collect();
    for s in &mut m.line.structures {
        s.routes.clone_from(&both);
    }
    let own = m.line.parameters();
    let mut p = own.clone();
    p.defaults.insulator_stiffness *= 1e-4;
    let run = |m: &model::Model, mode: ClearanceMode| {
        let mut w = crate::thermal::in_the_sun(600.0);
        w.mode = mode;
        let rules = ohl_clearance::RuleSet::ground(6.0).rules;
        w.start(m, rules, &egui::Context::default());
        let started = std::time::Instant::now();
        while w.running() {
            w.poll();
            assert!(started.elapsed().as_secs() < 300);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        w
    };
    let limits = |m: &model::Model| -> Vec<(f64, Option<String>)> {
        let found = run(m, ClearanceMode::Limit).limits.unwrap().unwrap();
        let of = |l: &ohl_thermal::limit::SectionLimit| {
            let at = match l.result {
                Ok(Limit::At(t)) => t,
                Ok(Limit::AboveRange) => f64::INFINITY,
                Ok(Limit::BelowRange) => f64::NEG_INFINITY,
                ref other => panic!("{other:?}"),
            };
            (at, l.under.clone())
        };
        found.iter().map(of).collect()
    };
    let checked = |m: &model::Model| -> Vec<(f64, Option<String>)> {
        let c = run(m, ClearanceMode::AtCurrent).checks.unwrap();
        let found = c.result.unwrap();
        let of = |c: &ohl_thermal::limit::SectionCheck| {
            let margin = c.result.as_ref().unwrap().as_ref().unwrap().margin();
            (margin, c.under.clone())
        };
        found.iter().map(of).collect()
    };
    let on = |m: &mut model::Model, p: [&ohl_line::parameters::Parameters; 2]| {
        for (r, p) in m.line.routes.iter_mut().zip(p) {
            r.parameters = Some(p.clone());
        }
        (limits(m), checked(m))
    };
    let (a, b) = (on(&mut m, [&own, &own]), on(&mut m, [&p, &p]));
    let both_sets = on(&mut m, [&own, &p]);
    let words = format!("route {}'s parameters", both[1]);
    let mut second = [0, 0];
    for (k, (a, b, m)) in [(a.0, b.0, both_sets.0), (a.1, b.1, both_sets.1)]
        .into_iter()
        .enumerate()
    {
        assert_eq!((a.len(), b.len()), (m.len(), m.len()));
        for ((a, b), m) in a.iter().zip(&b).zip(&m) {
            assert_eq!((&a.1, &b.1), (&None, &None), "one set, nothing named");
            assert_eq!(m.0, a.0.min(b.0));
            assert!(m.1.is_some());
            let theirs = m.1.as_deref() == Some(words.as_str());
            assert_eq!(theirs, b.0 < a.0, "{m:?}");
            second[k] += usize::from(theirs);
        }
    }
    assert!(second.iter().all(|n| *n > 0), "{second:?}");
}
