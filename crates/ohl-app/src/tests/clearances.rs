// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests: the clearance checks and their windows, vegetation from a point
//! cloud.

use super::*;

pub(super) fn clearance_input(
    m: &model::Model,
    rules: Vec<ohl_clearance::Rule>,
) -> crate::clearance::Input {
    crate::clearance::Input {
        corridor: 60.0,
        ..crate::clearance::Input::one_case(
            m,
            &m.cases[0].case,
            m.cases[0].shapes.clone(),
            m.cases[0].jumpers.clone(),
            rules,
        )
    }
}

/// A ground rule far above the wires finds every span; one far below,
/// none.
#[test]
fn clearance_violations_of_the_shown_case() {
    let m = synthetic();
    let high = crate::clearance::run(&clearance_input(
        &m,
        ohl_clearance::RuleSet::ground(100.0).rules,
    ))
    .unwrap();
    let spans: usize = m.cases[0].shapes.iter().map(|s| s.spans.len()).sum();
    let wires: std::collections::BTreeSet<String> =
        high.findings.iter().map(|f| f.wire.describe()).collect();
    assert!(wires.len() >= spans, "{} of {spans}", wires.len());
    for f in &high.findings {
        assert!(f.distance < f.required);
        assert_eq!(f.measure, "vertical");
        // The target is the ground under the wire.
        assert!(f.target[2] < f.at[2]);
    }
    let low = crate::clearance::run(&clearance_input(
        &m,
        ohl_clearance::RuleSet::ground(0.5).rules,
    ))
    .unwrap();
    assert!(low.findings.is_empty(), "{:?}", low.findings);
    assert_eq!(low.rules.len(), 1);
    // The circuits chosen (decided 2026-10-27: as in the windows): only
    // their wires; one the line has not: refused.
    let circuit = m.line.sections[0].circuit_name.clone();
    let mut input = clearance_input(&m, ohl_clearance::RuleSet::ground(100.0).rules);
    input.check.circuits = vec![circuit.clone()];
    let one = crate::clearance::run(&input).unwrap();
    assert!(!one.findings.is_empty() && one.findings.len() <= high.findings.len());
    // The keys of the file the window does not show are taken or said.
    input.check.method = Some(ohl_line::condition::Method::Rs);
    input.check.sections = vec!["S1".into()];
    let notes = crate::clearance::run(&input).unwrap().notes.join("\n");
    assert!(notes.contains("solved by ruling span"), "{notes}");
    assert!(
        notes.contains("[check] sections (S1): not taken"),
        "{notes}"
    );
    input.check.circuits = vec!["no such circuit".into()];
    assert!(crate::clearance::run(&input).is_err());
}

/// The wire clearance report (O34 part 3) from the Clearances window's
/// last run: its findings as they are (the same wires, distances and
/// required values in the same order), a cross-section at each with both
/// wires of a pair (the wire found among the wires crossing its plane,
/// the other wire near it) and the ground.
#[test]
fn the_wire_clearance_report_takes_the_checks_last_run() {
    let m = synthetic();
    let rules = ohl_clearance::RuleSet::parse(
        "[[rule]]\nname = \"Phases\"\ntarget = \"same_line\"\nradial = 30\n",
    )
    .unwrap()
    .rules;
    let rep = crate::clearance::run(&clearance_input(&m, rules)).unwrap();
    assert!(!rep.findings.is_empty());
    for f in &rep.findings {
        let cut = f.cut.as_ref().expect("a cross-section at each");
        let crate::selection::Selection::Span { section, span } = &f.wire else {
            continue;
        };
        assert!(
            cut.wires
                .iter()
                .any(|w| (&w.section, w.span) == (section, *span)),
            "the wire found crosses its plane"
        );
        assert!(!cut.other.as_ref().unwrap().near.is_empty());
        assert!(!cut.ground.is_empty(), "the ground along the plane");
    }
    let last: Result<crate::clearance::Report, String> = Ok(rep.clone());
    let ctx = egui::Context::default();
    let mut w = crate::reports::ReportsWindow::default();
    w.kind = crate::reports::Kind::Wires;
    let checks = crate::reports::Checks {
        wires: Some((&last, None)),
        ..Default::default()
    };
    w.start(&m, &ctx, &checks);
    while w.job.running() {
        std::thread::sleep(std::time::Duration::from_millis(10));
        w.job.poll();
    }
    let made = w.job.result.as_ref().unwrap().as_ref().unwrap();
    assert_eq!(made.table.rows.len(), rep.findings.len());
    for ((cells, flag), f) in made.table.rows.iter().zip(&rep.findings) {
        assert!(flag.is_set());
        assert_eq!(cells[1], f.rule);
        assert_eq!(cells[3], f.wire.describe());
        assert_eq!(cells[10], format!("{:.2}", f.distance));
        assert_eq!(cells[11], format!("{:.2}", f.required));
    }
    let html = made.document.html();
    assert_eq!(html.matches("<svg ").count(), rep.findings.len());
}

/// A rule's own calculation (decided 2026-11-01): the same ground rule by
/// each section's own and by the ruling span, both checked — the second
/// on the wires solved by its calculation (found anew, the shown case's
/// shapes being the sections' own), its findings naming it.
#[test]
fn a_clearance_rule_takes_its_own_calculation() {
    let m = synthetic();
    let own = ohl_clearance::RuleSet::ground(100.0).rules.remove(0);
    let rs = ohl_clearance::Rule {
        name: "rs".into(),
        calculation: Some(ohl_line::condition::Calculation::INITIAL_RS),
        ..own.clone()
    };
    let r = crate::clearance::run(&clearance_input(&m, vec![own, rs])).unwrap();
    let of = |rule: &str| -> Vec<&crate::clearance::Finding> {
        r.findings.iter().filter(|f| f.rule == rule).collect()
    };
    let (a, b) = (of("ground"), of("rs"));
    assert!(
        !a.is_empty() && a.len() == b.len(),
        "{} against {}",
        a.len(),
        b.len()
    );
    assert!(
        b.iter().all(|f| f.case.ends_with(", Initial RS")),
        "{:?}",
        b[0].case
    );
    assert!(a.iter().all(|f| !f.case.contains("Initial RS")));
    let low = |v: &[&crate::clearance::Finding]| {
        v.iter().map(|f| f.distance).fold(f64::INFINITY, f64::min)
    };
    // (In the shown case the two differ by millimetres: other wires all
    // the same.)
    assert!(
        (low(&a) - low(&b)).abs() > 1e-4,
        "{} and {}",
        low(&a),
        low(&b)
    );
}

/// Two calculation groups whose rules would stand at the same place were
/// each group listed alone (each section's own: A and C, the ruling span:
/// B and D — A and B each first, C and D each second), all four finding
/// the same wires by the same measure: every rule's findings are kept
/// under it, as when it is run alone (none hidden by another rule's at
/// the same wire), its lowest in words under its own name, each finding's
/// position one of its own calculation's. Findings are kept by the
/// rule's index in the whole list, which the groups keep (traced
/// 2026-12-12).
#[test]
fn two_calculation_groups_keep_each_rules_findings() {
    let m = synthetic();
    let base = ohl_clearance::RuleSet::ground(100.0).rules.remove(0);
    let rs = Some(ohl_line::condition::Calculation::INITIAL_RS);
    let rule = |name: &str, vertical: f64, calculation| ohl_clearance::Rule {
        name: name.into(),
        vertical: Some(ohl_clearance::Requirement::Fixed(vertical)),
        calculation,
        ..base.clone()
    };
    let rules = vec![
        rule("A", 100.0, None),
        rule("B", 100.0, rs),
        rule("C", 90.0, None),
        rule("D", 90.0, rs),
    ];
    let all = crate::clearance::run(&clearance_input(&m, rules.clone())).unwrap();
    type Row = (String, String, i64, i64, String, usize);
    let rows = |r: &crate::clearance::Report, name: &str| -> Vec<Row> {
        let mut v: Vec<Row> = r
            .findings
            .iter()
            .filter(|f| f.rule == name)
            .map(|f| {
                (
                    f.wire.describe(),
                    f.measure.to_owned(),
                    (f.distance * 1e6).round() as i64,
                    (f.required * 1e6).round() as i64,
                    f.case.clone(),
                    f.positions,
                )
            })
            .collect();
        v.sort();
        v
    };
    for r in &rules {
        let alone = crate::clearance::run(&clearance_input(&m, vec![r.clone()])).unwrap();
        let (mine, own) = (rows(&all, &r.name), rows(&alone, &r.name));
        assert!(!own.is_empty(), "{}", r.name);
        assert_eq!(mine, own, "rule {}", r.name);
        let words = |rep: &crate::clearance::Report| {
            rep.rules
                .iter()
                .filter(|(n, _)| *n == r.name)
                .map(|(_, w)| w.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(words(&all), words(&alone), "rule {}", r.name);
        assert_eq!(words(&all).len(), 1, "rule {}", r.name);
    }
    for f in &all.findings {
        let state = all.states[f.state].describe();
        let of_rs = f.rule == "B" || f.rule == "D";
        assert!(f.case.starts_with(&state), "{} / {state}", f.case);
        assert_eq!(f.case.ends_with(", Initial RS"), of_rs, "{}", f.case);
    }
}

/// A finding's cross-section takes the ground of its own rule, not of the
/// first rule of its name (a Vertical clearances row writes a point rule
/// and a ground rule of one name, the ground rule alone with a surface):
/// here a ground rule without a surface finding nothing, then one of the
/// same name checking a surface 20 m below the ground — its drawings'
/// ground is that surface (until 2026-12-12 the first rule's: the model's
/// ground, 20 m above the target found).
#[test]
fn a_cross_section_takes_its_own_rules_ground() {
    let m = synthetic();
    let ground = m.ground.clone().expect("the synthetic line has a ground");
    let low: Vec<[f64; 3]> = ground
        .points()
        .iter()
        .map(|p| [p[0], p[1], p[2] - 20.0])
        .collect();
    let low = ohl_terrain::Terrain::from_xyz(&low, None).unwrap();
    let base = ohl_clearance::RuleSet::ground(0.001).rules.remove(0);
    let rules = vec![
        ohl_clearance::Rule {
            name: "R".into(),
            ..base.clone()
        },
        ohl_clearance::Rule {
            name: "R".into(),
            vertical: Some(ohl_clearance::Requirement::Fixed(100.0)),
            surface: Some("low".into()),
            ..base
        },
    ];
    let input = crate::clearance::Input {
        surfaces: crate::model::NamedSurfaces {
            held: vec![("low".into(), std::sync::Arc::new(low))],
            ..Default::default()
        },
        ..clearance_input(&m, rules)
    };
    let rep = crate::clearance::run(&input).unwrap();
    let mut drawn = 0;
    for f in &rep.findings {
        let Some(cut) = &f.cut else { continue };
        // The ground point nearest the target in plan: at its height.
        let near = cut
            .ground
            .iter()
            .flatten()
            .min_by(|a, b| {
                let d = |p: &[f64; 3]| (p[0] - f.target[0]).hypot(p[1] - f.target[1]);
                d(a).total_cmp(&d(b))
            })
            .expect("the ground along the plane");
        assert!(
            (near[2] - f.target[2]).abs() < 5.0,
            "ground drawn at {:.2}, target at {:.2}",
            near[2],
            f.target[2]
        );
        drawn += 1;
    }
    assert!(drawn > 0);
}

/// Wire clearances in every weather case of the rules (decided 2026-10-28:
/// on the ground windows' design): each case solved and checked, per rule
/// and wire pair the lowest with the position that governs and how many
/// positions are below; a case pair checked across its two cases; the
/// cases ticked out of the scope not run. Invented distances (100 m: every
/// pair below).
#[test]
fn wire_clearances_run_every_case_of_the_rules() {
    let m = synthetic();
    assert!(m.cases.len() >= 2);
    let (c0, c1) = (m.cases[0].case.name.clone(), m.cases[1].case.name.clone());
    let text = format!(
        "[[rule]]\nname = \"phases\"\ntarget = \"same_line\"\nradial = 100.0\n\
         [[rule]]\nname = \"pair\"\ntarget = \"same_line\"\nradial = 100.0\n\
         case_pairs = [[\"{c0}\", \"{c1}\"]]\n"
    );
    let rules = ohl_clearance::RuleSet::parse(&text).unwrap().rules;
    let cases: Vec<ohl_weather::WeatherCase> = m.cases.iter().map(|c| c.case.clone()).collect();
    let states = ohl_clearance::zone::wind_states(&cases, |_| true, &Default::default());
    let input = crate::clearance::Input {
        states: states.clone(),
        solved: None,
        ..clearance_input(&m, rules.clone())
    };
    let rep = crate::clearance::run(&input).unwrap();
    assert_eq!(rep.cases.len(), m.cases.len());
    assert_eq!(rep.states.len(), states.len());
    let every: Vec<&crate::clearance::Finding> =
        rep.findings.iter().filter(|f| f.rule == "phases").collect();
    assert!(!every.is_empty());
    assert!(
        every
            .iter()
            .all(|f| f.positions >= 1 && f.positions <= states.len())
    );
    assert!(every.iter().any(|f| f.positions == states.len()));
    // The position that governs: the lowest of the pair over every one.
    for f in &every {
        assert_eq!(f.case, rep.states[f.state].describe());
    }
    // The case pair: across its two cases only, said as such.
    let pair: Vec<&crate::clearance::Finding> =
        rep.findings.iter().filter(|f| f.rule == "pair").collect();
    assert!(!pair.is_empty());
    assert!(
        pair.iter()
            .all(|f| f.case.contains(" × ") && f.case.starts_with(&c0)),
        "{:?}",
        pair.iter().map(|f| &f.case).collect::<Vec<_>>()
    );
    // One case alone: its pairs are among those of every case (the
    // envelope adds, never loses one).
    let one = crate::clearance::run(&clearance_input(&m, rules.clone())).unwrap();
    let key = |f: &crate::clearance::Finding| {
        (
            f.rule.clone(),
            f.measure,
            f.wire.describe(),
            f.other.as_ref().map(|o| o.describe()),
        )
    };
    let all: std::collections::BTreeSet<_> = rep.findings.iter().map(key).collect();
    assert!(
        one.findings
            .iter()
            .filter(|f| f.rule == "phases")
            .all(|f| all.contains(&key(f)))
    );
    assert!(one.findings.iter().all(|f| f.positions == 1));
    // The scope's cases: the second one ticked out, its pair gone.
    let mut input = crate::clearance::Input {
        states: states.iter().filter(|s| s.name != c1).cloned().collect(),
        solved: None,
        ..clearance_input(&m, rules)
    };
    input.check.cases = vec![c0.clone()];
    let rep = crate::clearance::run(&input).unwrap();
    assert!(rep.cases.iter().all(|c| *c != c1));
    assert!(!rep.findings.iter().any(|f| f.rule == "pair"));
    assert!(
        rep.not_all_checked
            .iter()
            .any(|n| n.contains("\"pair\"") && n.contains("case")),
        "{:?}",
        rep.not_all_checked
    );
}

/// Wire to wire on the swing arc (decided 2026-10-28): with the arc, a
/// windy case's wires are also checked swung together from still air to
/// each full blowout — a finding there says the pressure that governs,
/// counts as one position per side, and is never above what the solved
/// positions alone give for the same pair (the swing passes through them,
/// the wires taken thicker).
#[test]
fn wire_clearances_on_the_swing_arc() {
    let m = synthetic();
    let windy: Vec<ohl_weather::WeatherCase> = m
        .cases
        .iter()
        .map(|c| c.case.clone())
        .filter(|c| c.wind_pressure.si() > 0.0)
        .take(1)
        .collect();
    assert!(!windy.is_empty(), "a windy case in the synthetic model");
    let rules = ohl_clearance::RuleSet::parse(
        "[[rule]]\nname = \"phases\"\ntarget = \"same_line\"\nradial = 8.0\n",
    )
    .unwrap()
    .rules;
    let wind = ohl_clearance::rules::WindSteps {
        arc: true,
        ..Default::default()
    };
    let states = ohl_clearance::zone::wind_states(&windy, |_| true, &wind);
    // Still air, both full blowouts and the band's levels (2026-11-16);
    // still air reached as the wind falls from each side (2026-11-17: the
    // jumpers' other shapes).
    let levels = ohl_clearance::positions::BandLevels::DEFAULT.at(windy[0].wind_pressure.si());
    assert_eq!(states.len(), 3 + 2 * levels.len() + 2);
    let run = |arc: bool| {
        crate::clearance::run(&crate::clearance::Input {
            states: states.clone(),
            solved: None,
            arc: arc.then(|| wind.margins()),
            ..clearance_input(&m, rules.clone())
        })
        .unwrap()
    };
    let (with, without) = (run(true), run(false));
    let key = |f: &crate::clearance::Finding| {
        (
            f.measure,
            f.wire.describe(),
            f.other.as_ref().map(|o| o.describe()),
        )
    };
    let swung: Vec<&crate::clearance::Finding> = with
        .findings
        .iter()
        .filter(|f| f.case.contains("swing arc"))
        .collect();
    assert!(!swung.is_empty(), "{:?}", with.notes);
    assert!(
        with.findings
            .iter()
            .all(|f| f.positions <= states.len() + 2)
    );
    for f in &without.findings {
        let g = with.findings.iter().find(|g| key(g) == key(f)).unwrap();
        assert!(
            g.distance <= f.distance + 1e-9,
            "{} {}",
            g.distance,
            f.distance
        );
        assert!(g.positions > f.positions);
    }
    for f in &swung {
        assert!(f.case.contains(" Pa from the "), "{}", f.case);
    }
}

/// A jumper's other stable shape in still air (O43, 2026-12-14) is a
/// position of its own in the Wire clearances window: checked for that
/// jumper alone ("…, the jumpers' other stable shape"), every other wire
/// there a target; nothing more without one. The example's jumpers have
/// one shape: an invented other shape, 3 m lower.
#[test]
fn wire_clearances_check_a_jumper_s_other_still_shape() {
    let m = synthetic();
    assert_eq!(m.cases[0].case.wind_pressure.si(), 0.0, "still air first");
    let rules = ohl_clearance::RuleSet::ground(100.0).rules;
    let plain = crate::clearance::run(&clearance_input(&m, rules.clone())).unwrap();
    let mut jumpers = m.cases[0].jumpers.clone();
    assert!(!jumpers.is_empty(), "jumpers in the example");
    let id = jumpers[0].jumper.clone();
    jumpers[0].other_still = Some(
        jumpers[0]
            .points
            .iter()
            .map(|p| [p[0], p[1], p[2] - 3.0])
            .collect(),
    );
    let with = crate::clearance::run(&crate::clearance::Input {
        solved: Some(vec![(m.cases[0].shapes.clone(), jumpers)]),
        ..clearance_input(&m, rules)
    })
    .unwrap();
    assert_eq!(with.states.len(), plain.states.len() + 1);
    let other = plain.states.len();
    assert!(with.states[other].other_shapes);
    let jumper = Selection::Jumper(id.clone());
    for f in with.findings.iter().filter(|f| f.state == other) {
        assert_eq!(f.wire, jumper, "{}", f.case);
        assert!(
            f.case.contains("the jumpers' other stable shape"),
            "{}",
            f.case
        );
    }
    for f in &with.findings {
        let p = plain
            .findings
            .iter()
            .find(|g| g.rule == f.rule && g.wire == f.wire && g.other == f.other)
            .unwrap();
        if f.wire == jumper {
            // 3 m lower: governs, below the other shape's by about 3 m.
            assert_eq!(f.state, other);
            assert!(
                (p.distance - f.distance - 3.0).abs() < 0.5,
                "{} {}",
                p.distance,
                f.distance
            );
            assert_eq!(f.positions, p.positions + 1);
        } else {
            assert_eq!(f.distance.to_bits(), p.distance.to_bits());
            assert_eq!((f.state, f.positions), (p.state, p.positions));
        }
    }
}

/// Two jumpers side by side that can each rest in two shapes without wind,
/// and another line's beside them (2026-12-17, all INVENTED): the Wire
/// clearances window checks every pair of their shapes — of two jumpers
/// all four, of this line and of a neighbour's —, never a jumper's two
/// shapes against each other, and gives the same as the network's check on
/// the same wires; the finding says which shape governs, and the notes
/// name the jumpers.
#[test]
fn wire_clearances_check_all_four_pairs_of_two_still_shapes() {
    let mut m = synthetic();
    {
        let line = &mut m.line;
        let j = &mut line.jumpers[0];
        (j.sag, j.length) = (None, Some(18.0));
        j.bending_stiffness = Some(900.0);
        j.angle_from_deg = Some(-80.0);
    }
    let still = m.cases[0].case.clone();
    assert_eq!(still.wind_pressure.si(), 0.0, "still air first");
    let solve = |line: &ohl_line::Line| {
        let shapes: Vec<_> = ohl_line::solve::solve_line(line, &m.library, &still)
            .into_iter()
            .map(Result::unwrap)
            .collect();
        let jumpers: Vec<_> = ohl_line::jumper::solve_jumpers(line, &m.library, &still, &shapes)
            .into_iter()
            .map(Result::unwrap)
            .collect();
        (shapes, jumpers)
    };
    let (shapes, mut jumpers) = solve(&m.line);
    let first = jumpers[0].clone();
    assert!(first.other_still_apart().expect("two shapes") > 5.0);
    let along = |p: &[[f64; 3]], dx: f64| -> Vec<[f64; 3]> {
        p.iter().map(|p| [p[0] + dx, p[1], p[2]]).collect()
    };
    // The neighbour J2: the same jumper 3 m along the line, on points of
    // its own (not a wire it hangs on).
    let mut def = m.line.jumpers[0].clone();
    def.id = "J2".into();
    for (end, set) in [(&mut def.from, 901), (&mut def.to, 902)] {
        let ohl_line::JumperEnd::Wire(p) = end else {
            panic!("a wire point")
        };
        p.set = set;
    }
    m.line.jumpers.push(def);
    jumpers.push(ohl_line::jumper::JumperShape {
        jumper: "J2".into(),
        points: along(&first.points, 3.0),
        other_still: first.other_still.as_deref().map(|p| along(p, 3.0)),
        ..first.clone()
    });
    // Another line 4 m along, its jumper of two shapes too.
    let mut beside = ohl_line::Line::clone(&m.line);
    beside.jumpers.truncate(1);
    for s in &mut beside.structures {
        s.position[0] += 4.0;
        for p in s.points.iter_mut() {
            p.position[0] += 4.0;
        }
        for p in s.wires.iter_mut() {
            p.position[0] += 4.0;
        }
    }
    let neighbours = crate::offline_neighbours::Neighbours {
        meta: ohl_session::offline::OfflineMeta {
            network: "n".into(),
            model: "A".into(),
            user: "ana".into(),
            time: String::new(),
            base: String::new(),
            export: String::new(),
            spec: Default::default(),
            routes: Vec::new(),
            reach_m: 500.0,
            area: [-1e6, -1e6, 1e6, 1e6],
            areas: Vec::new(),
            max_margin: 50.0,
            library_pins: Default::default(),
            left_out: Default::default(),
            neighbour_lines: 1,
            neighbour_sections: beside.sections.len(),
            route_revisions: Default::default(),
            perimeter_m: 0.0,
        },
        lines: vec![ohl_server::offline_checks::NeighbourWires {
            model: "B".into(),
            line: beside.clone(),
            library: std::sync::Arc::new(m.library.clone()),
            notes: Vec::new(),
            versions: None,
        }],
        record: None,
    };
    let rules = ohl_clearance::RuleSet::parse(
        "[[rule]]\nname = \"own\"\ntarget = \"same_line\"\nradial = \"30 m\"\n\
         wires = \"jumpers\"\ninclude_same_phase = true\n\n\
         [[rule]]\nname = \"others\"\ntarget = \"other_lines\"\nradial = \"30 m\"\n\
         wires = \"jumpers\"\n",
    )
    .unwrap()
    .rules;
    let run = |jumpers: Vec<ohl_line::jumper::JumperShape>| {
        crate::clearance::run(&crate::clearance::Input {
            solved: Some(vec![(shapes.clone(), jumpers)]),
            neighbours: Some(std::sync::Arc::new(Ok(neighbours.clone()))),
            ..clearance_input(&m, rules.clone())
        })
        .unwrap()
    };
    let rep = run(jumpers.clone());
    assert!(rep.not_all_checked.is_empty(), "{:?}", rep.not_all_checked);
    // Versions of its routes' own that the file does not hold: not all
    // checked.
    let mut without = neighbours.clone();
    without.lines[0].versions = Some("line B: its routes".into());
    let left_out = "NOT ALL CHECKED: line B: its routes".to_owned();
    assert_eq!(without.gaps(), std::slice::from_ref(&left_out));
    let said = crate::clearance::run(&crate::clearance::Input {
        solved: Some(vec![(shapes.clone(), jumpers.clone())]),
        neighbours: Some(std::sync::Arc::new(Ok(without))),
        ..clearance_input(&m, rules.clone())
    })
    .unwrap();
    assert_eq!(said.not_all_checked, [left_out]);
    // Neighbours of this line left out: said of rules between its own wires
    // too; those of other lines are none of theirs.
    for (other_lines, this_line) in [(2, 3), (2, 0)] {
        let mut hidden = neighbours.clone();
        hidden.meta.left_out = ohl_session::offline::LeftOut {
            other_lines,
            this_line,
        };
        let said = crate::clearance::run(&crate::clearance::Input {
            solved: Some(vec![(shapes.clone(), jumpers.clone())]),
            neighbours: Some(std::sync::Arc::new(Ok(hidden))),
            ..clearance_input(&m, rules[..1].to_vec())
        })
        .unwrap();
        let told = said.not_all_checked.concat();
        assert_eq!(told.contains("3 of this line: "), this_line > 0, "{told}");
        assert_eq!(told.is_empty(), this_line == 0, "{told}");
    }
    // What the other line's solve leaves out: said with its name (its
    // strings have no wind area).
    let named = format!(
        "line B: {}",
        ohl_clearance::solve_notes::NO_WIND_AREA_PREFIX
    );
    assert!(
        rep.notes.iter().any(|n| n.starts_with(&named)),
        "{:?}",
        rep.notes
    );
    // The network's check on the same wires.
    let read = m.line.reading_wires();
    let ids = |model: &str, w: Vec<ohl_clearance::Wire>| -> Vec<_> {
        w.into_iter()
            .map(|w| (ohl_scope::clearance::WireId::of(model, &w), w))
            .collect()
    };
    let own = ids(
        "A",
        ohl_clearance::wires_both_shapes(&read, &shapes, &jumpers),
    );
    let (bs, bj) = solve(&beside);
    let theirs = ids(
        "B",
        ohl_clearance::wires_both_shapes(&beside.reading_wires(), &bs, &bj),
    );
    let network =
        ohl_scope::clearance::run_rules(&rules, &still.name, &own, &theirs, &|_| true, 0.0)
            .unwrap();
    let pairs = |k: usize| match &network[k].outcome {
        ohl_scope::clearance::Outcome::Pairs(p) => p.clone(),
        x => panic!("{x:?}"),
    };
    let a = format!("jumper:{}", first.jumper);
    let of = |k: usize, b: &str| -> Vec<(bool, bool, f64)> {
        pairs(k)
            .iter()
            .filter_map(|(x, y, r)| {
                let d = r.radial?.distance;
                let pair = |x: &ohl_scope::clearance::WireId, y: &ohl_scope::clearance::WireId| {
                    (x.section == a && y.section == b).then_some((x.other_shape, y.other_shape, d))
                };
                pair(x, y).or_else(|| (k == 0).then(|| pair(y, x)).flatten())
            })
            .collect()
    };
    for (rule, k, other, named) in [
        ("own", 0, "jumper:J2".to_owned(), "J2".to_owned()),
        ("others", 1, a.clone(), format!("B:{}", first.jumper)),
    ] {
        let four = of(k, &other);
        assert_eq!(four.len(), 4, "{rule}: {four:?}");
        let least = four
            .iter()
            .copied()
            .min_by(|x, y| x.2.total_cmp(&y.2))
            .unwrap();
        // A mixed pair is the nearest: what was never looked at before.
        assert!(least.0 != least.1, "{rule}: {four:?}");
        let f: Vec<_> = rep
            .findings
            .iter()
            .filter(|f| f.rule == rule)
            .filter(|f| {
                let is = |s: &Selection, id: &str| *s == Selection::Jumper(id.to_owned());
                let o = f.other.as_ref().unwrap();
                (is(&f.wire, &first.jumper) && is(o, &named))
                    || (is(o, &first.jumper) && is(&f.wire, &named))
            })
            .collect();
        assert_eq!(f.len(), 1, "{rule}");
        let f = f[0];
        assert_eq!(f.distance, least.2, "{rule}: {four:?}");
        assert_eq!(f.positions, 4);
        assert!(f.other_shape[0] != f.other_shape[1]);
        assert!(rep.states[f.state].other_shapes);
        assert!(f.case.contains("the jumpers' other stable shape"));
        let words = [f.wire_words(), f.other_words().unwrap()];
        assert_eq!(
            words
                .iter()
                .filter(|w| w.ends_with(", other shape"))
                .count(),
            1,
            "{words:?}"
        );
    }
    // Never a jumper against itself.
    assert!(
        rep.findings
            .iter()
            .filter(|f| f.rule == "own")
            .all(|f| Some(&f.wire) != f.other.as_ref())
    );
    for said in [
        format!("{}, up to", first.jumper),
        format!("line B: {}", first.jumper),
    ] {
        assert!(
            rep.notes.iter().any(|n| n.contains(&said)),
            "{:?}",
            rep.notes
        );
    }
    // One shape each on this line: its own pair as the first shapes give
    // it, no position more but for the neighbour's.
    let one: Vec<_> = jumpers
        .iter()
        .map(|j| ohl_line::jumper::JumperShape {
            other_still: None,
            ..j.clone()
        })
        .collect();
    let plain = run(one);
    let f = plain.findings.iter().find(|f| f.rule == "own").unwrap();
    let both_first = of(0, "jumper:J2")
        .into_iter()
        .find(|p| !p.0 && !p.1)
        .unwrap();
    assert_eq!((f.distance, f.positions, f.state), (both_first.2, 1, 0));
}

/// The spans the swing band does not hold (O43, 2026-12-14; the wind
/// lifts them to or above their chord, or they have no band) in the Wire
/// clearances window: checked at their wind steps, every 10 Pa from each
/// side — their sections and those within the rules' reach solved there
/// (with their jumpers: the rule between the wires takes them), the
/// others targets: to the ground at the same positions and distance as a
/// run stepped by 10 Pa, between two spans never above it, never above
/// the run without the steps, every finding there one of theirs. No such span: nothing more solved. (No
/// example span is lifted: S2's second span taken as one, by the
/// check's test list of such spans.)
#[test]
fn wire_clearances_check_the_spans_the_band_does_not_hold_at_their_steps() {
    let m = synthetic();
    let windy: Vec<ohl_weather::WeatherCase> = m
        .cases
        .iter()
        .map(|c| c.case.clone())
        .filter(|c| c.name == "high wind")
        .collect();
    assert_eq!(windy.len(), 1);
    let rules = ohl_clearance::RuleSet::parse(
        "[[rule]]\nname = \"Ground\"\ntarget = \"ground\"\nvertical = 100\nwires = \"sections\"\n\n\
         [[rule]]\nname = \"Phases\"\ntarget = \"same_line\"\nradial = 30\nwires = \"both\"\n",
    )
    .unwrap()
    .rules;
    let arc = ohl_clearance::rules::WindSteps {
        arc: true,
        ..Default::default()
    };
    let run = |wind: &ohl_clearance::rules::WindSteps| {
        crate::clearance::run(&crate::clearance::Input {
            states: ohl_clearance::zone::wind_states(&windy, |_| true, wind),
            solved: None,
            arc: wind.arc.then(|| wind.margins()),
            ..clearance_input(&m, rules.clone())
        })
        .unwrap()
    };
    let plain = run(&arc);
    assert!(plain.states.iter().all(|s| !s.lifted_only));
    crate::clearance::UNHELD.with(|u| *u.borrow_mut() = vec![(0, "S2".to_owned(), 1)]);
    let with = run(&arc);
    crate::clearance::UNHELD.with(|u| u.borrow_mut().clear());
    let n = plain.states.len();
    // 10 … 590 Pa from both sides.
    assert_eq!(with.states.len(), n + 2 * 59);
    assert!(with.states[n..].iter().all(|s| s.lifted_only));
    let span = Selection::Span {
        section: "S2".into(),
        span: 1,
    };
    let steps: Vec<&crate::clearance::Finding> =
        with.findings.iter().filter(|f| f.state >= n).collect();
    assert!(!steps.is_empty());
    for f in &steps {
        assert!(f.wire == span || f.other.as_ref() == Some(&span), "{f:?}");
    }
    let stepped = run(&ohl_clearance::rules::WindSteps {
        stepped: true,
        step: 10.0,
        ..Default::default()
    });
    let find = |r: &crate::clearance::Report, f: &crate::clearance::Finding| {
        r.findings
            .iter()
            .find(|g| g.rule == f.rule && g.wire == f.wire && g.other == f.other)
            .cloned()
    };
    let mut pairs = 0;
    for f in with
        .findings
        .iter()
        .filter(|f| f.wire == span || f.other.as_ref() == Some(&span))
    {
        let p = find(&plain, f).unwrap();
        assert!(f.distance <= p.distance, "{} {}", f.distance, p.distance);
        let s = find(&stepped, f).unwrap();
        if f.rule == "Ground" {
            // The same positions (still air, the blowouts, the steps).
            assert_eq!(f.distance.to_bits(), s.distance.to_bits());
            assert_eq!(f.positions, s.positions);
            assert_eq!(f.positions, p.positions + 2 * 59);
        } else if matches!(f.other, Some(Selection::Span { .. })) {
            // Between two spans: the steps' as the stepped run's (and the
            // swing arc's, the blowouts').
            assert!(
                f.distance <= s.distance + 1e-9,
                "{} {}",
                f.distance,
                s.distance
            );
            pairs += 1;
        }
    }
    assert!(pairs > 0);
    // Every other wire's finding as without.
    for f in with
        .findings
        .iter()
        .filter(|f| f.wire != span && f.other.as_ref() != Some(&span))
    {
        let p = find(&plain, f).unwrap();
        assert_eq!(f.distance.to_bits(), p.distance.to_bits());
        assert_eq!((f.state, f.positions), (p.state, p.positions));
    }
}

/// The Clearances window finds the example rules next to the model; checks run
/// on demand (Checks › Run checks), not at start; the violations are drawn.
#[test]
fn the_checks_menu_runs_the_clearance_check() {
    let model = synthetic();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    harness.run();
    assert!(
        harness
            .state_mut()
            .ready()
            .unwrap()
            .clearances
            .report
            .is_none()
    );
    harness.get_by_label("Checks").click();
    harness.run();
    harness.get_by_label_contains("Wire clearances").hover();
    harness.run();
    // The menu's (the quick bar has one too).
    harness
        .query_all_by_label("Check wire clearances")
        .last()
        .unwrap()
        .click();
    let started = std::time::Instant::now();
    loop {
        harness.step();
        let r = harness.state_mut().ready().unwrap();
        if r.clearances.report.is_some() && !r.clearances.running() {
            break;
        }
        assert!(started.elapsed().as_secs() < 60, "no report in 60 s");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let r = harness.state_mut().ready().unwrap();
    assert!(r.clearances.files[0].ends_with("clearance-rules.ohlr"));
    let rep = r.clearances.report.clone().unwrap().unwrap();
    assert_eq!(r.view3d.marks.len(), rep.findings.len());
    // Rules for other lines and across cases are noted, not run.
    assert!(
        rep.notes.iter().any(|n| n.contains("Crossed lines")),
        "{:?}",
        rep.notes
    );
    assert_eq!(jumper_clamps(&rep.notes), 1, "{:?}", rep.notes);
    // Run, in the window's footer (it opened).
    harness.get_by_label("Run");
}

/// How many of `notes` say that the example's jumper loads its clamps by an
/// estimate, so that the wires there can hang elsewhere (2026-12-28).
fn jumper_clamps(notes: &[String]) -> usize {
    let of = |n: &&String| {
        n.starts_with("NOT ON THE SAFE SIDE for a distance to the wires and jumpers")
            && n.contains("T3 set 1 (J-T3-branch)")
    };
    notes.iter().filter(of).count()
}

#[test]
fn the_checks_menu_opens_the_galloping_window() {
    let model = synthetic();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    harness.get_by_label("Checks").click();
    harness.run();
    harness.get_by_label("Galloping ellipses…").click();
    harness.run();
    // The example parameters next to the line are chosen; the glaze ice
    // case is the one they name.
    let r = harness.state_mut().ready().unwrap();
    assert!(r.galloping.open);
    assert!(
        r.galloping
            .file
            .as_ref()
            .is_some_and(|f| f.ends_with("galloping-example.ohlg"))
    );
    r.galloping.case = r
        .model
        .cases
        .iter()
        .position(|c| c.case.name == "glaze ice")
        .unwrap();
    harness.run();
    harness.get_by_label("Run").click();
    let started = std::time::Instant::now();
    loop {
        harness.step();
        let r = harness.state_mut().ready().unwrap();
        if let (Some(rep), false) = r.galloping.report() {
            let rep = rep.as_ref().unwrap();
            // Two phases on T1–T5: four spans, two methods.
            assert_eq!(rep.rows.len(), 8);
            // The structures rigid: once, in this check's words.
            let rigid: Vec<_> = rep.notes.iter().filter(|n| n.contains("rigid")).collect();
            assert_eq!(rigid.len(), 1, "{:?}", rep.notes);
            assert!(rigid[0].contains("gallops in a larger ellipse"));
            // What it does not measure to, first (2026-12-28).
            assert_eq!(rep.notes[0], ohl_clearance::galloping::NOT_THE_STRUCTURES);
            // (Else what the solve leaves out, only.)
            assert_eq!(jumper_clamps(&rep.notes), 1, "{:?}", rep.notes);
            let of_the_solve = [
                "rigid",
                "knee point",
                "STRINGS WITHOUT A W",
                "T3 set 1 (J-T3-branch)",
            ];
            assert!(
                rep.notes[1..]
                    .iter()
                    .all(|n| of_the_solve.iter().any(|w| n.contains(w))),
                "{:?}",
                rep.notes
            );
            break;
        }
        assert!(started.elapsed().as_secs() < 60, "no report in 60 s");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    // Every pair shown (Only violations unticked); a pair's span goes to
    // the span, named from 1 (2026-10-27: "S1 span 2" is the second).
    crate::check_ui::set_only_violations(&harness.ctx, "galloping-rows", false);
    harness.run();
    harness
        .query_all_by_label("S1 span 2")
        .next()
        .unwrap()
        .click();
    harness.run();
    assert_eq!(
        harness.state_mut().ready().unwrap().selection,
        Selection::Span {
            section: "S1".into(),
            span: 1
        }
    );
}

/// Opens Checks › Ground clearances › `item`.
pub(super) fn open_clearance_window(harness: &mut Harness<'_, App>, item: &str) {
    harness.get_by_label("Checks").click();
    harness.run();
    harness.get_by_label_contains("Ground clearances").hover();
    harness.run();
    // The menu's (the Clearances window, when open, has the same buttons
    // before it).
    harness
        .query_all_by_label(item)
        .last()
        .expect("the menu item")
        .click();
    harness.run();
}

/// Checks › Radial clearances: the footer counts the run's steps, and
/// Stop frees the window at once (2026-11-04: Stop did nothing for
/// minutes), the previous results kept and said so.
#[test]
fn the_radial_clearances_window_counts_and_stops_at_once() {
    let model = synthetic();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 1600.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    open_clearance_window(&mut harness, "Radial clearances…");
    let dir = crate::tests::place("zones-stop");
    std::fs::create_dir_all(&dir).unwrap();
    {
        let r = harness.state_mut().ready().unwrap();
        let w = &mut r.radial_clearances;
        w.rules.clear();
        w.file = Some(dir.join("rules.ohlr"));
        // The run's report held until Stop: under a loaded machine's
        // test suite the run could otherwise end before Stop is clicked.
        w.hold_report = true;
        // The swing arc: its ground check takes a while.
        w.wind = ohl_clearance::WindSteps {
            stepped: false,
            arc: true,
            ..Default::default()
        };
        w.rules.push(ohl_clearance::ZoneRule {
            altitude: None,
            name: "Ground".into(),
            voltages: Vec::new(),
            cases: vec!["high wind".into()],
            distance: ohl_clearance::Requirement::Fixed(100.0),
            classes: Vec::new(),
            ground: true,
            surface: None,
            wires: ohl_clearance::Wires::Sections,
            width: None,
            screen: false,
            to_ground: ohl_clearance::rules::ToGround::ByTerrain,
            calculation: None,
        });
    }
    harness.run();
    harness.get_by_label("Run").click();
    // Counted: "step k of 4: …" (solving, the arcs, indexing, the ground).
    let started = std::time::Instant::now();
    loop {
        harness.step();
        let text = harness
            .state_mut()
            .ready()
            .unwrap()
            .radial_clearances
            .progress_text();
        if text.starts_with("step ") {
            assert!(text.contains(" of 4: "), "{text}");
            break;
        }
        assert!(
            harness
                .state_mut()
                .ready()
                .unwrap()
                .radial_clearances
                .result()
                .1,
            "the run ended before it was seen"
        );
        assert!(started.elapsed().as_secs() < 120, "no step said: {text}");
    }
    // The footer drawn while it runs.
    harness.run_steps(2);
    assert!(
        harness
            .state_mut()
            .ready()
            .unwrap()
            .radial_clearances
            .result()
            .1
    );
    // Stop clicked, and free at once. A click in the harness goes to where
    // the button stood in the frame before; while a run counts its steps
    // the footer's text changes and the button can have moved by the next
    // frame, so the click misses (seen four times under the full check's
    // load, 2026-11-08 and 2026-11-10 — with ten frames and then with 30 s
    // of frames after ONE click: the run was never stopped, not slow to
    // stop). So: click it wherever it is now, each frame, until the run is
    // free; at most 30 s. No run, no result taken from it.
    let stopped = std::time::Instant::now();
    loop {
        if let Some(stop) = harness.query_by_label("Stop") {
            stop.click();
        }
        harness.step();
        let running = harness
            .state_mut()
            .ready()
            .unwrap()
            .radial_clearances
            .result()
            .1;
        if !running || stopped.elapsed().as_secs() >= 30 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let r = harness.state_mut().ready().unwrap();
    let (report, running) = r.radial_clearances.result();
    assert!(
        report.is_none() && !running,
        "after Stop: report {}, running {running}",
        report.is_some()
    );
    // Stepped, not run to rest: the stopped thread's last repaint request
    // can come at any frame.
    harness.run_steps(4);
    let r = harness.state_mut().ready().unwrap();
    // Still free: the stopped run's report was dropped.
    assert!(matches!(r.radial_clearances.result(), (None, false)));
    assert!(
        harness
            .query_by_label_contains("stopped: the previous results are kept")
            .is_some()
    );
    std::fs::remove_dir_all(dir).ok();
}

/// Checks › Vertical clearances: the project's rule file
/// next to the model; a ground rule run with the wind stepped finds every
/// span, the violations are drawn, a span link goes to it.
#[test]
fn the_vertical_clearances_window_runs_with_the_wind_stepped() {
    let model = synthetic();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 1600.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    open_clearance_window(&mut harness, "Vertical clearances…");
    let dir = crate::tests::place("zones-v");
    std::fs::create_dir_all(&dir).unwrap();
    {
        let r = harness.state_mut().ready().unwrap();
        let w = &mut r.vertical_clearances;
        assert!(w.open && !r.radial_clearances.open);
        assert!(
            w.file
                .as_ref()
                .is_some_and(|f| f.ends_with("synthetic-line.vertical-clearances.ohlr")),
            "{:?}",
            w.file
        );
        // It starts with the ground's rule, its distance to set: not run.
        assert_eq!(w.rules, vec![crate::clearance_zones::first_rule()]);
        assert!(w.why_not_run().is_some());
        w.rules.clear();
        // Kept in a scratch folder, not next to the example.
        w.file = Some(dir.join("rules.ohlr"));
        w.wind = ohl_clearance::WindSteps {
            stepped: true,
            step: 200.0,
            sides: ohl_clearance::WindSides::Both,
            arc: false,
            ..Default::default()
        };
        w.rules.push(ohl_clearance::ZoneRule {
            altitude: None,
            name: "High ground".into(),
            voltages: vec![220.0],
            cases: vec!["high wind".into()],
            distance: ohl_clearance::Requirement::Fixed(100.0),
            classes: Vec::new(),
            ground: true,
            surface: None,
            wires: ohl_clearance::Wires::Sections,
            width: None,
            screen: false,
            to_ground: ohl_clearance::rules::ToGround::ByTerrain,
            calculation: None,
        });
    }
    harness.run();
    harness.get_by_label("Run").click();
    let started = std::time::Instant::now();
    let worst = loop {
        harness.step();
        let r = harness.state_mut().ready().unwrap();
        if let (Some(rep), false) = r.vertical_clearances.result() {
            let rep = rep.as_ref().unwrap();
            // 600 Pa in steps of 200 Pa, from both sides, and no wind;
            // still air after the wind from each side (2026-11-17: the
            // jumpers' other shapes).
            assert_eq!(rep.states.len(), 1 + 3 * 2 + 2);
            let spans: usize = r.model.cases[0].shapes.iter().map(|s| s.spans.len()).sum();
            assert_eq!(rep.zone.findings.len(), spans);
            assert!(rep.zone.findings.iter().all(|f| f.class.is_none()));
            assert_eq!(r.view3d.marks.len(), spans);
            // Drawn vertical (decided 2026-10-22): each mark from the
            // ground point straight up to the wire's height — the same x
            // and y at both ends, in the 3D view (and so the cross-section
            // panel), the plan and the profile.
            for ((top, ground), f) in r.view3d.marks.iter().zip(&rep.zone.findings) {
                assert_eq!([top[0], top[1]], [ground[0], ground[1]]);
                assert_eq!(*ground, f.target);
                assert_eq!(top[2], f.wire[2]);
                assert!(top[2] > ground[2]);
            }
            assert_eq!(r.profile.marks, r.view3d.marks);
            let plan: Vec<[f64; 3]> = r.view3d.marks.iter().map(|m| m.0).collect();
            assert_eq!(r.plan.marks, plan);
            let f = &rep.zone.findings[0];
            break Selection::Span {
                section: f.section.clone(),
                span: f.span,
            };
        }
        assert!(started.elapsed().as_secs() < 60, "no report in 60 s");
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    harness.run();
    // The worst first: its link goes to it.
    harness.get_by_label(&worst.describe()).click();
    harness.run();
    assert_eq!(harness.state_mut().ready().unwrap().selection, worst);
    std::fs::remove_dir_all(dir).ok();
}

/// The example with its terrain cut off at x = 700 m: the line goes on to
/// x = 1250 m.
pub(super) fn with_half_the_ground() -> model::Model {
    let mut m = synthetic();
    let near: Vec<[f64; 3]> = m
        .ground
        .as_ref()
        .expect("the example's survey")
        .points()
        .iter()
        .copied()
        .filter(|p| p[0] <= 700.0)
        .collect();
    m.ground = Some(std::sync::Arc::new(
        ohl_terrain::Terrain::from_xyz(&near, None).unwrap(),
    ));
    m
}

/// A terrain that ends before the line does (2026-12-24): the spans beyond
/// it are rows of the results, the verdict never says that every span is
/// clear, and a click on such a row goes to its span.
#[test]
fn the_vertical_clearances_window_lists_the_spans_without_ground() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 1600.0))
        .build_eframe(|_| App::with_model(with_half_the_ground(), None));
    harness.run();
    open_clearance_window(&mut harness, "Vertical clearances…");
    let dir = crate::tests::place("zones-half");
    std::fs::create_dir_all(&dir).unwrap();
    {
        let w = &mut harness.state_mut().ready().unwrap().vertical_clearances;
        w.file = Some(dir.join("rules.ohlr"));
        w.rules = vec![ohl_clearance::ZoneRule {
            name: "Low".into(),
            distance: ohl_clearance::Requirement::Fixed(0.5),
            ..crate::clearance_zones::first_rule()
        }];
    }
    harness.run();
    harness.get_by_label("Run").click();
    super::plugins_hosting::run_until(&mut harness, |a| {
        matches!(
            a.ready().unwrap().vertical_clearances.result(),
            (Some(_), false)
        )
    });
    harness.run();
    let missing = {
        let r = harness.state_mut().ready().unwrap();
        let (Some(Ok(rep)), _) = r.vertical_clearances.result() else {
            panic!("no result");
        };
        assert!(rep.zone.findings.is_empty(), "{:?}", rep.zone.findings);
        let rows = rep.zone.not_checked.rows();
        assert!(!rows.is_empty());
        assert!(rows.iter().all(|r| r.span.is_some_and(|s| s.at[0] > 650.0)));
        crate::check_ui::selection_of(rows[0].span.unwrap())
    };
    assert!(harness.query_by_label_contains("NOT ALL CHECKED").is_some());
    assert!(harness.query_by_label_contains("✔").is_none());
    harness.get_by_label(&missing.describe()).click();
    harness.run();
    assert_eq!(harness.state_mut().ready().unwrap().selection, missing);
}

/// Checks › Vertical clearances: a rule on LiDAR classes shows **down to
/// the ground** in three states (decided 2026-11-11) — by the terrain's
/// classes, with what that comes to now (on for the classes the terrain
/// surface is built from, off for others), always, never — with its
/// effect on hover. "Always" and "never" are written in the rule file
/// (version 2); "by the terrain's classes" writes nothing (version 1). A
/// ground-only rule has no such choice.
#[test]
fn a_vertical_rule_goes_down_to_the_ground_in_three_states() {
    use crate::check_ui::RuleRow;
    use crate::clearance_zones::{
        TO_GROUND_HELP, TO_GROUND_LABEL, TO_GROUND_OFF, TO_GROUND_ON, to_ground_auto_label,
    };
    use ohl_clearance::rules::ToGround;
    let model = synthetic();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 1600.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    open_clearance_window(&mut harness, "Vertical clearances…");
    let dir = crate::tests::place("zones-down");
    std::fs::create_dir_all(&dir).unwrap();
    {
        let r = harness.state_mut().ready().unwrap();
        // The classes the terrain surface is built from: the scheme's
        // ground role (the ASPRS ground class here), not 6.
        let terrain = crate::clearance_zones::terrain_classes(&r.model);
        assert_eq!(terrain, r.model.scheme.codes_with_role("ground"));
        assert!(!terrain.is_empty() && !terrain.contains(&6), "{terrain:?}");
        let w = &mut r.vertical_clearances;
        w.file = Some(dir.join("rules.ohlr"));
        w.rules.clear();
        w.rules.push(ohl_clearance::ZoneRule {
            name: "Open ground".into(),
            distance: ohl_clearance::Requirement::Fixed(7.0),
            ..crate::clearance_zones::first_rule()
        });
        w.rules.push(ohl_clearance::ZoneRule {
            name: "Masts".into(),
            distance: ohl_clearance::Requirement::Fixed(5.0),
            classes: vec![6],
            ground: false,
            ..crate::clearance_zones::first_rule()
        });
        w.rules.push(ohl_clearance::ZoneRule {
            name: "Ground points".into(),
            distance: ohl_clearance::Requirement::Fixed(7.0),
            classes: terrain,
            ground: false,
            ..crate::clearance_zones::first_rule()
        });
        assert!(w.rules.iter().all(|x| x.to_ground == ToGround::ByTerrain));
        assert_eq!(w.rule_set().written_version(), 1);
    }
    harness.run();
    for said in [
        "more findings, never fewer",
        "Time: unchanged",
        "the default",
        "the class scheme's ground role",
        "not on the safe side",
    ] {
        assert!(TO_GROUND_HELP.contains(said), "{said}");
    }
    // The ground's rule: no such choice.
    harness.get_by_label("Open ground").click();
    harness.run();
    assert!(harness.query_by_label(TO_GROUND_LABEL).is_none());
    // The terrain's own classes: by default on, said in the choice.
    harness.get_by_label("Ground points").click();
    harness.run();
    harness.get_by_label(TO_GROUND_LABEL);
    harness.get_by_label(&to_ground_auto_label(true));
    assert!(
        harness
            .query_by_label(&to_ground_auto_label(false))
            .is_none()
    );
    // Other classes: by default off; the three states.
    harness.get_by_label("Masts").click();
    harness.run();
    harness.get_by_label(&to_ground_auto_label(false));
    let state = |h: &mut Harness<'_, App>| {
        let w = &h.state_mut().ready().unwrap().vertical_clearances;
        (
            w.rules[1].to_ground,
            w.rules[1].summary(&[]).distance,
            w.rule_set().written_version(),
            w.rule_set().to_toml(),
        )
    };
    harness.get_by_label(TO_GROUND_ON).click_accesskit();
    harness.run();
    let (given, row, version, text) = state(&mut harness);
    assert_eq!(given, ToGround::Given(true));
    assert_eq!(row, "5 m, down to the ground");
    assert_eq!(version, 2);
    assert!(text.contains("to_ground = true\n"), "{text}");
    // Read back as the same rows.
    {
        let w = &harness.state_mut().ready().unwrap().vertical_clearances;
        let back = ohl_clearance::RuleSet::parse(&text).unwrap();
        let rows = ohl_clearance::zone::from_rule_set(
            &back,
            ohl_clearance::Measure::Vertical,
            |_| Vec::new(),
            &[],
        );
        assert_eq!(rows.rules, w.rules);
    }
    harness.get_by_label(TO_GROUND_OFF).click_accesskit();
    harness.run();
    let (given, row, version, text) = state(&mut harness);
    assert_eq!(given, ToGround::Given(false));
    assert_eq!(row, "5 m");
    assert_eq!(version, 2);
    assert!(text.contains("to_ground = false\n"), "{text}");
    // Back to the terrain's classes: nothing written, version 1.
    harness
        .get_by_label(&to_ground_auto_label(false))
        .click_accesskit();
    harness.run();
    let (given, _, version, text) = state(&mut harness);
    assert_eq!(given, ToGround::ByTerrain);
    assert_eq!(version, 1);
    assert!(!text.contains("to_ground"), "{text}");
    std::fs::remove_dir_all(dir).ok();
}

/// Checks › Vertical clearances with the swing arc: the window says how
/// many solves a windy case needs (and suggests the arc for fine steps),
/// runs the arc (three positions), names the arc and its angle in the
/// results; its groups link to the user guide.
#[test]
fn the_vertical_clearances_window_runs_the_swing_arc() {
    let model = synthetic();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 1600.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    open_clearance_window(&mut harness, "Vertical clearances…");
    let dir = crate::tests::place("zones-arc");
    std::fs::create_dir_all(&dir).unwrap();
    {
        let r = harness.state_mut().ready().unwrap();
        let w = &mut r.vertical_clearances;
        w.rules.clear();
        w.file = Some(dir.join("rules.ohlr"));
        w.wind = ohl_clearance::WindSteps {
            stepped: true,
            step: 10.0,
            sides: ohl_clearance::WindSides::Both,
            arc: false,
            ..Default::default()
        };
        w.rules.push(ohl_clearance::ZoneRule {
            altitude: None,
            name: "High ground".into(),
            voltages: Vec::new(),
            cases: vec!["high wind".into()],
            distance: ohl_clearance::Requirement::Fixed(100.0),
            classes: Vec::new(),
            ground: true,
            surface: None,
            wires: ohl_clearance::Wires::Both,
            width: None,
            screen: false,
            to_ground: ohl_clearance::rules::ToGround::ByTerrain,
            calculation: None,
        });
    }
    harness.run();
    // The wind in 3 Wind and zone (open since 2026-11-12).
    // 600 Pa in 10 Pa steps: 1 + 59 × 2 + 2 solves, the arc suggested.
    let text = harness
        .query_all_by_label_contains("121 solves for a windy case of 600 Pa")
        .count();
    assert!(text > 0);
    assert!(
        harness
            .query_all_by_label_contains("The swing arc needs 3")
            .next()
            .is_some()
    );
    // 3 Wind and zone (open), the zone's own guide link.
    for g in ["Wind and zone", "Zone: user guide ↗"] {
        harness.get_by_label(g);
    }
    {
        let w = &mut harness.state_mut().ready().unwrap().vertical_clearances;
        w.wind.stepped = false;
        w.wind.arc = true;
    }
    harness.run();
    // The band's margin beside the arc (2026-10-21), 0.15 m by default.
    harness.get_by_label("band margin");
    assert!(
        harness
            .query_all_by_label_contains("7 solves for a windy case of 600 Pa")
            .next()
            .is_some()
    );
    harness.get_by_label("Run").click();
    let started = std::time::Instant::now();
    loop {
        harness.step();
        let r = harness.state_mut().ready().unwrap();
        if let (Some(rep), false) = r.vertical_clearances.result() {
            let rep = rep.as_ref().unwrap();
            // Still air, the two blowouts and the band's levels
            // (2026-11-16, for the band only: a level every 200 Pa, 200
            // and 400 Pa a side), and still air after the wind from each
            // side (2026-11-17: the jumpers' other shapes, for the band
            // only); every span's arc.
            assert_eq!(rep.states.len(), 9);
            assert_eq!(rep.states.iter().filter(|s| s.band_only).count(), 6);
            assert!(rep.arc_spans > 0);
            assert!(rep.zone.findings.iter().any(|f| f.arc.is_some()));
            // The jumper on its band without a margin, no steps: said
            // (2026-11-12), and beside the wind.
            assert!(
                rep.zone
                    .notes
                    .iter()
                    .any(|n| n == ohl_clearance::zone::JUMPER_BAND_NOTE),
                "{:?}",
                rep.zone.notes
            );
            assert!(r.vertical_clearances.jumpers_unsafe());
            break;
        }
        // Some 40 s alone in a debug build; the whole suite shares the
        // cores (2026-10-29: over 120 s there).
        assert!(started.elapsed().as_secs() < 300, "no report in 300 s");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    harness.run();
    assert!(harness.query_all_by_label_contains("arc ").next().is_some());
    std::fs::remove_dir_all(dir).ok();
}

/// A new window's defaults (decided 2026-11-12): the swing arc and its
/// 0.15 m band margin, the wind from both sides, in the vertical window
/// and since the same day in the radial one ("the exact same treatment");
/// the zone 1 m on each side and 0.2 m deep (vertical only).
#[test]
fn a_new_window_starts_with_the_swing_arc() {
    use ohl_clearance::zone::Measure;
    for measure in [Measure::Vertical, Measure::Radial] {
        let w = crate::clearance_zones::ZoneWindow::new(measure);
        assert!(w.wind.arc && !w.wind.stepped, "{measure:?}");
        assert_eq!(w.wind.band_margin, 0.15);
        assert_eq!(w.wind.jumper_band_margin, 0.0);
        assert_eq!(w.wind.sides, ohl_clearance::WindSides::Both);
        // The first rule checks spans and jumpers: the jumpers' band
        // without a margin is said beside the wind.
        let mut w = w;
        w.rules.push(crate::clearance_zones::first_rule());
        assert!(w.jumpers_unsafe(), "{measure:?}");
        w.wind.jumper_band_margin = 0.3;
        assert!(!w.jumpers_unsafe());
    }
    let v = crate::clearance_zones::ZoneWindow::new(Measure::Vertical);
    assert_eq!((v.zone.width, v.zone.depth), (1.0, 0.2));
}

/// Checks › Radial clearances (decided 2026-11-12): the swing arc on, the
/// jumpers' band without a margin said in orange before Run, the solves
/// shown; the grey lines in the (?) of their section or field ("move the
/// grey lines into the help"), no zone to set said in one line; every
/// user guide link to the radial window's own page.
#[test]
fn the_radial_clearances_window_as_the_vertical() {
    let model = synthetic();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 1600.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    open_clearance_window(&mut harness, "Radial clearances…");
    {
        let r = harness.state_mut().ready().unwrap();
        assert!(r.radial_clearances.wind.arc);
        assert!(r.radial_clearances.jumpers_unsafe());
    }
    harness.run();
    harness.get_by_label(crate::clearance_zones::JUMPERS_UNSAFE);
    assert!(
        harness
            .query_all_by_label_contains("solves for a windy case of 600 Pa")
            .next()
            .is_some()
    );
    harness.get_by_label_contains("No zone to set");
    // Moved into the (?): no longer a line of their own.
    for moved in [
        "Band margin: every distance to the swing band",
        "Swing arc: anywhere between the blowouts",
        "Circuits: those checked.",
        "A rule: what must stay clear",
    ] {
        assert!(
            harness.query_all_by_label_contains(moved).next().is_none(),
            "{moved}"
        );
    }
    for a in [
        "clearances-what-it-checks",
        "clearances-rules-and-presets",
        "clearances-wind",
        "clearances-what-is-solved",
        "clearances-model",
        "clearances-results",
    ] {
        assert_eq!(
            crate::clearance_zones::guide(ohl_clearance::zone::Measure::Radial, a).0,
            crate::clearance_zones::RADIAL_GUIDE
        );
    }
}

/// The time left of a step: none before 2 % of it, then from its pace;
/// none once its counter is full while it still runs (2026-11-04: "0 s
/// left" was said while the radial check went on for minutes).
#[test]
fn the_clearance_windows_say_the_time_left() {
    use ohl_clearance::zone_progress::{Step, ZoneProgress};
    let p = ZoneProgress::new();
    p.plan(&[Step::Solving, Step::Indexing, Step::Points], 1);
    p.begin(Step::Solving, 10);
    p.solved.store(3, std::sync::atomic::Ordering::Relaxed);
    let s = p.snapshot().unwrap();
    assert_eq!((s.number, s.steps, s.done, s.total), (1, 3, 3, 10));
    assert!(s.left().is_some());
    p.solved.store(10, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(p.snapshot().unwrap().left(), None);
}

/// Checks › Radial clearances: a rule added is kept in the
/// project's rule file; removing it asks first.
#[test]
fn the_radial_clearances_window_keeps_its_rules() {
    let model = synthetic();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 1600.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    open_clearance_window(&mut harness, "Radial clearances…");
    let dir = crate::tests::place("zones-r");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("rules.ohlr");
    {
        let r = harness.state_mut().ready().unwrap();
        assert!(r.radial_clearances.open && !r.vertical_clearances.open);
        r.radial_clearances.file = Some(file.clone());
    }
    harness.run();
    // The ground's rule to start with (its distance to set): the only
    // rule, not removed.
    assert_eq!(
        harness.state_mut().ready().unwrap().radial_clearances.rules,
        vec![crate::clearance_zones::first_rule()]
    );
    {
        use egui_kittest::kittest::NodeT as _;
        assert!(
            harness
                .get_by_label("Remove")
                .accesskit_node()
                .is_disabled()
        );
    }
    harness.get_by_label("Add rule").click();
    harness.run();
    harness.run();
    let set = ohl_clearance::RuleSet::load(&file).unwrap();
    assert_eq!(
        set.rules.len(),
        0,
        "a rule without targets or distance is not written"
    );
    assert_eq!(
        harness
            .state_mut()
            .ready()
            .unwrap()
            .radial_clearances
            .rules
            .len(),
        2
    );
    {
        let w = &mut harness.state_mut().ready().unwrap().radial_clearances;
        w.rules.truncate(1);
        w.rules[0].distance = ohl_clearance::Requirement::Fixed(5.0);
    }
    harness.run();
    harness.get_by_label("Duplicate").click();
    harness.run();
    harness.run();
    let set = ohl_clearance::RuleSet::load(&file).unwrap();
    assert_eq!(set.rules.len(), 2);
    assert!(
        set.rules
            .iter()
            .all(|r| r.radial.is_some() && r.vertical.is_none())
    );
    harness
        .query_all_by_label("Remove")
        .next()
        .unwrap()
        .scroll_to_me();
    harness.run();
    harness.query_all_by_label("Remove").next().unwrap().click();
    harness.run();
    assert_eq!(
        harness
            .state_mut()
            .ready()
            .unwrap()
            .radial_clearances
            .rules
            .len(),
        2,
        "asks first"
    );
    // The question under the buttons.
    harness.get_by_label("Keep it").scroll_to_me();
    harness.run();
    harness.get_by_label("Keep it").click();
    harness.run();
    harness
        .query_all_by_label("Remove")
        .next()
        .unwrap()
        .scroll_to_me();
    harness.run();
    harness.query_all_by_label("Remove").next().unwrap().click();
    harness.run();
    // The question under the buttons.
    harness.get_by_label("Remove it").scroll_to_me();
    harness.run();
    harness.get_by_label("Remove it").click();
    harness.run();
    harness.run();
    assert_eq!(
        harness
            .state_mut()
            .ready()
            .unwrap()
            .radial_clearances
            .rules
            .len(),
        1
    );
    assert_eq!(ohl_clearance::RuleSet::load(&file).unwrap().rules.len(), 1);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn vegetation_and_as_built_wires_from_a_point_cloud() {
    // A scan at 35 °C: points along every span (wire class 14) and a tree
    // (class 5) 3 m below the middle of S1's first span.
    let mut model = synthetic();
    let hot = model::Solved::new(
        &model.line,
        &model.library,
        ohl_weather::WeatherCase::still("scan", ohl_core::units::Temperature::from_celsius(35.0)),
    );
    let point = |p: [f64; 3], class: u8| ohl_lidar::LidarPoint {
        x: p[0],
        y: p[1],
        z: p[2],
        class,
        intensity: 0,
        return_number: 1,
        number_of_returns: 1,
    };
    let mut points = Vec::new();
    for shape in &hot.shapes {
        for span in &shape.spans {
            for s in span.points.windows(2) {
                for k in 0..10 {
                    let t = k as f64 / 10.0;
                    let p = [0, 1, 2].map(|i| s[0][i] + (s[1][i] - s[0][i]) * t);
                    points.push(point(p, 14));
                }
            }
        }
    }
    let mid = hot.shapes[0].spans[0].mid_point;
    points.push(point([mid[0], mid[1], mid[2] - 3.0], 5));
    let dir = crate::tests::place("scan");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("scan.ohl");
    std::fs::remove_file(&file).ok();
    ohl_pointcloud::Store::open(&file)
        .unwrap()
        .import_points(
            "scan",
            "",
            None,
            64.0,
            0.001,
            points.iter().cloned(),
            &ohl_core::budget::Budget::new(),
        )
        .unwrap();
    model.cloud = Some(format!("{}#scan", file.display()));
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let r = harness.state_mut().ready().unwrap();
    r.wirefit.open = true;
    harness.run();
    harness.get_by_label("Run").click();
    harness.step();
    let r = harness.state_mut().ready().unwrap();
    r.vegetation.show(0);
    r.vegetation.settings.iso.0 = true;
    harness.step();
    harness.step();
    run_in(&harness, crate::vegetation::CHECK_TITLE).click_accesskit();
    let started = std::time::Instant::now();
    loop {
        harness.step();
        let r = harness.state_mut().ready().unwrap();
        if let ((Some(fit), false), (Some(veg), false)) =
            (r.wirefit.result(), r.vegetation.result())
        {
            let fit = fit.as_ref().unwrap();
            assert!(fit.notes.is_empty(), "{:?}", fit.notes);
            let rows = &fit.rows;
            assert_eq!(rows.len(), 10);
            for row in rows {
                let t = row.temperature.expect("estimated");
                assert!((t - 35.0).abs() < 2.0, "{t}");
            }
            let veg = veg.as_ref().unwrap();
            assert_eq!(veg.points, 1);
            let found = &veg.spans[0];
            assert_eq!((found.section.as_str(), found.span), ("S1", 0));
            assert_eq!(found.encroaching, 1);
            // Every grow-in point listed (one here).
            assert_eq!(veg.grow.len(), 1);
            // The case shown, as it is, and the default root ball.
            assert_eq!(veg.cases.len(), 1);
            assert_eq!(
                veg.settings.root_ball,
                ohl_clearance::vegetation::DEFAULT_ROOT_BALL
            );
            break;
        }
        assert!(started.elapsed().as_secs() < 120, "no answers in 120 s");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    // Drawn on its layers: the tree under the span grows in.
    harness.step();
    let r = harness.state_mut().ready().unwrap();
    assert_eq!(r.view3d.vegetation.grow.len(), 1);
    assert_eq!(r.plan.vegetation, r.view3d.vegetation);
    assert_eq!(r.profile.vegetation, r.view3d.vegetation);
    // The isoclearance lines too, and for the drawings' plan.
    assert!(!r.view3d.vegetation.lines.is_empty());
    let lines = r.drawings.settings().isoclearance.clone().unwrap();
    assert_eq!(lines.0.len(), r.view3d.vegetation.lines.len());
    std::fs::remove_dir_all(dir).ok();
}
