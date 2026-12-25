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
    let note = ohl_loads::parameter_sets::loads_note(&m.line).unwrap();
    assert!(
        note.contains("computed again under each other set"),
        "{note}"
    );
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
