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
    assert_eq!(
        crate::route_parameters::several_note(&m.line, "the structure loads"),
        None
    );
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
    // The loads and fields say where they take the own routes' set only.
    let note = crate::route_parameters::several_note(&m.line, "the structure loads").unwrap();
    assert!(
        note.contains("NOT ON THE SAFE SIDE") && note.contains("S3"),
        "{note}"
    );
    assert_eq!(crate::route_parameters::electrical_note(&m.line), None);
}
