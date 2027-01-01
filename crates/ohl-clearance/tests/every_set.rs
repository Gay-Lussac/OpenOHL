// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A line on routes of different parameters in the checks of each wire by
//! itself (`docs/theory/route-parameters.md`): the clearance zones and the
//! positions of the danger trees and the safety volumes hold every set's wires,
//! each as the line with that set alone has it; the worst is kept and named.

use std::collections::BTreeMap;
use std::path::Path;

use ohl_clearance::Wires;
use ohl_clearance::positions::{
    PositionOptions, Positions, Shape, UnbalancedIce, add_unbalanced_ice, solve_positions,
};
use ohl_clearance::rules::{Requirement, WindSteps};
use ohl_clearance::zone::{Measure, Zone, ZoneCheckResult, ZoneRule, run_zone_check, wind_states};
use ohl_core::budget::Budget;
use ohl_core::units::{Stress, Temperature};
use ohl_line::Line;
use ohl_terrain::Terrain;
use ohl_weather::{ObliqueLaw, WeatherCase};

fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn library() -> ohl_cables::Library {
    ohl_cables::Library::load(&root().join("libraries/cables")).unwrap()
}

/// The example, every structure on both of its routes, the second with the
/// wind at an angle taken otherwise and softer strings.
fn two_sets() -> Line {
    let mut line =
        Line::load(&root().join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap();
    let both: Vec<String> = line.routes.iter().map(|r| r.id.clone()).collect();
    for s in &mut line.structures {
        s.routes = both.clone();
    }
    line.solver.wind.law = ObliqueLaw::CrossFlow;
    let mut p = line.parameters();
    p.solver.wind.law = ObliqueLaw::Projected;
    p.defaults.insulator_stiffness *= 1e-3;
    line.routes[1].parameters = Some(p);
    line
}

/// `line` with the parameters of its second route everywhere.
fn second(line: &Line) -> Line {
    line.with_parameters(line.routes[1].parameters.as_ref().unwrap())
}

/// `line` with its own parameters everywhere.
fn first(line: &Line) -> Line {
    line.with_parameters(&line.parameters())
}

fn cases() -> Vec<WeatherCase> {
    let mut wind = WeatherCase::still("oblique", Temperature::from_celsius(5.0));
    wind.wind_pressure = Stress::from_pascals(900.0);
    wind.wind_direction = Some(ohl_weather::WindDirection::Angle(45.0));
    let mut ice = WeatherCase::still("ice", Temperature::from_celsius(0.0));
    ice.ice_thickness = ohl_core::units::Length::from_si(0.02);
    ice.ice_density = Some(ohl_core::units::Density::from_si(900.0));
    vec![wind, ice]
}

/// Points on the ground under the spans and beside them.
fn points(line: &Line) -> Vec<[f64; 3]> {
    let mut out = Vec::new();
    for s in &line.structures {
        for (dx, dy) in [(40.0, 0.0), (90.0, 9.0), (150.0, -7.0)] {
            let [x, y, z] = s.position;
            out.push([x + dx, y + dy, z + 6.0]);
        }
    }
    out
}

fn zones(line: &Line, measure: Measure, wind: &WindSteps) -> ZoneCheckResult {
    zones_of(line, measure, wind, None)
}

/// Of the sections `on` alone (none: of all).
fn zones_of(
    line: &Line,
    measure: Measure,
    wind: &WindSteps,
    on: Option<&std::collections::BTreeSet<String>>,
) -> ZoneCheckResult {
    let rule = |name: &str, classes: Vec<u8>, ground: bool| ZoneRule {
        altitude: None,
        name: name.into(),
        voltages: Vec::new(),
        cases: Vec::new(),
        distance: Requirement::Fixed(60.0),
        classes,
        ground,
        surface: None,
        wires: Wires::Both,
        width: None,
        screen: false,
        to_ground: ohl_clearance::rules::ToGround::ByTerrain,
        calculation: None,
    };
    let terrain =
        Terrain::load(&root().join("examples/synthetic-line/synthetic-survey.csv")).unwrap();
    let points = points(line);
    let read = |_: &[Vec<[f64; 2]>],
                _: f64,
                classes: &[u8],
                _: &Budget,
                visit: &mut dyn FnMut(f64, f64, f64, u8)| {
        if classes.contains(&5) {
            points.iter().for_each(|p| visit(p[0], p[1], p[2], 5));
        }
        Ok(())
    };
    run_zone_check(
        line,
        &library(),
        Zone::new(measure),
        &Default::default(),
        vec![rule("ground", vec![], true), rule("trees", vec![5], false)],
        wind_states(&cases(), |_| true, wind),
        wind.arc.then_some(wind.margins()),
        Some(&read),
        Some(&terrain),
        &[],
        on,
        &Budget::new(),
        &ohl_clearance::zone_progress::ZoneProgress::new(),
        &Default::default(),
    )
    .unwrap()
}

/// Per rule and span the lowest clearance, how many points, and the parameters
/// named.
type Lowest = BTreeMap<(usize, String, usize), (f64, u64, Option<String>)>;

fn lowest(r: &ZoneCheckResult) -> Lowest {
    let mut out = BTreeMap::new();
    for f in &r.zone.findings {
        let words = f.under.as_ref().map(|u| u.words.clone());
        let old = out.insert(
            (f.rule, f.section.clone(), f.span),
            (f.distance, f.count, words),
        );
        assert!(old.is_none(), "one finding a span and rule");
    }
    out
}

/// Each span's nearest is that of the line under the one set or under the other,
/// whichever is nearer, and says which; a jumper's is never farther than either.
#[test]
fn the_zones_keep_the_worst_set() {
    let line = two_sets();
    let winds = [
        WindSteps::default(),
        WindSteps {
            arc: true,
            stepped: true,
            step: 300.0,
            ..Default::default()
        },
    ];
    for measure in [Measure::Vertical, Measure::Radial] {
        for wind in &winds {
            let of = |line: &Line| lowest(&zones(line, measure, wind));
            let all = zones(&line, measure, wind);
            let (both, a, b) = (lowest(&all), of(&first(&line)), of(&second(&line)));
            let (mut named, mut worse) = (0, 0.0f64);
            assert!(both.len() >= a.len().max(b.len()));
            for (at, (d, count, under)) in &both {
                let d_of = |x: &Lowest| x.get(at).map_or(1e9, |x| x.0);
                let (da, db) = (d_of(&a), d_of(&b));
                if at.1.starts_with("jumper:") {
                    assert!(*d <= da.min(db) + 1e-9, "{at:?}: {d} {da} {db}");
                    continue;
                }
                assert!((d - da.min(db)).abs() < 1e-9, "{at:?}: {d} {da} {db}");
                assert_eq!(under.is_some(), db < da, "{at:?}: {da} {db} {under:?}");
                // A point is counted once, whatever sets it is too near under.
                if at.0 == 1 {
                    let of =
                        |x: &BTreeMap<_, (f64, u64, Option<String>)>| x.get(at).map_or(0, |x| x.1);
                    assert!(*count >= of(&a).max(of(&b)) && *count <= points(&line).len() as u64);
                }
                if let Some(words) = under {
                    assert_eq!(words, "under route branch's parameters");
                    // (Within reach under both.)
                    worse = worse.max(if da < 1e9 { da - db } else { 0.0 });
                    named += 1;
                }
            }
            println!("{measure:?}: {named} under the second set, {worse:.3} m worse");
            assert!(named > 0 && worse > 0.05, "{worse}");
            // The worst is named where it is listed, its cross-section has its
            // wire and the others beside it.
            let f = (all.zone.findings.iter())
                .find(|f| f.under.is_some() && !f.section.starts_with("jumper:"))
                .unwrap();
            assert!(f.position(&all.states).contains("under route branch's"));
            let cut = all.cuts.iter().find(|c| &c.finding == f).unwrap();
            assert!(cut.wires.iter().any(|w| w.section == f.section));
            assert!(cut.wires.iter().any(|w| w.section != f.section), "{cut:?}");
            let said = |t: &str| all.zone.notes.iter().any(|n| n.contains(t));
            assert!(
                said("checked under every set its routes give"),
                "{:?}",
                all.zone.notes
            );
            assert!(!said("under the first route's only"));
        }
    }
}

/// One section checked alone has the findings it has among all, its set too.
#[test]
fn a_section_alone_is_checked_as_among_all() {
    let mut line = two_sets();
    // (A jumper to a section not checked is not in that check's solve.)
    line.jumpers.clear();
    let wind = WindSteps::default();
    let all = lowest(&zones(&line, Measure::Vertical, &wind));
    for s in &line.sections {
        let on = [s.id.clone()].into();
        let alone = lowest(&zones_of(&line, Measure::Vertical, &wind, Some(&on)));
        let of_all: Vec<_> = all.iter().filter(|(at, _)| at.1 == s.id).collect();
        let of_alone: Vec<_> = (alone.iter())
            .filter(|(at, _)| !at.1.starts_with("jumper:"))
            .collect();
        assert_eq!(of_alone, of_all);
    }
}

/// The positions under the two sets are those of the line under each, the ice
/// of a span alone included; so is what the checks on them find.
#[test]
fn the_positions_hold_every_sets_wires() {
    let line = two_sets();
    let steps = WindSteps {
        stepped: true,
        step: 300.0,
        ..Default::default()
    };
    let options = PositionOptions {
        swing_arc: true,
        wind_steps: Some(steps),
        jumpers: true,
        ..Default::default()
    };
    let of = |line: &Line| {
        let (library, cases, budget) = (library(), cases(), Budget::new());
        let mut p = solve_positions(line, &library, &cases, options, &budget).unwrap();
        let spans: Vec<usize> = (0..p.spans.len())
            .filter(|&k| !p.spans[k].wire.section.starts_with("jumper:"))
            .collect();
        add_unbalanced_ice(
            &mut p,
            line,
            &library,
            &cases,
            UnbalancedIce::ExtraThickness(0.01),
            &spans,
            &budget,
        )
        .unwrap();
        p
    };
    // Of the sections (`jumpers`: of the jumpers), under another set than drawn
    // or not.
    let list = |p: &Positions, jumpers: bool, under: Option<bool>| -> Vec<String> {
        let mut out: Vec<String> = (p.positions.iter())
            .filter(|x| p.spans[x.span].wire.section.starts_with("jumper:") == jumpers)
            .filter(|x| under.is_none_or(|u| x.under.is_some() == u))
            .map(|x| {
                let at = &p.spans[x.span].wire;
                // (Where along its span a wire's points are is of the span, the
                // same for every set.)
                let shape = match &x.shape {
                    Shape::Wire(w) => format!("{:?}", w.wire),
                    Shape::Arc(a) => format!("{a:?}"),
                };
                let (case, kind) = (x.case, x.kind);
                format!("{} {} {case} {kind:?} {shape}", at.section, at.span)
            })
            .collect();
        out.sort();
        out
    };
    let (both, a, b) = (of(&line), of(&first(&line)), of(&second(&line)));
    for jumpers in [false, true] {
        assert!(list(&both, jumpers, Some(false)) == list(&a, jumpers, None));
        let (more, other) = (list(&both, jumpers, Some(true)), list(&b, jumpers, None));
        assert!(!more.is_empty());
        if jumpers {
            // (And with each of the sections it joins under a set of its own.)
            assert!(other.iter().all(|x| more.contains(x)), "{}", more.len());
            assert!(more.len() > other.len());
        } else {
            for (x, y) in more.iter().zip(&other) {
                let at = (x.bytes().zip(y.bytes())).position(|(a, b)| a != b);
                let cut = |t: &str| {
                    let from = at.unwrap_or(0).saturating_sub(60);
                    format!("{} … {}", &t[..40], &t[from..(from + 120).min(t.len())])
                };
                assert!(x == y, "{}\n{}", cut(x), cut(y));
            }
            assert_eq!(more.len(), other.len());
        }
    }
    let k = (0..both.positions.len())
        .find(|&k| both.positions[k].under.is_some())
        .unwrap();
    assert!(both.describe(k).contains("under route branch's parameters"));
}

/// A section that does not solve under the other set is not checked there, said
/// with the set.
#[test]
fn what_does_not_solve_under_a_set_is_not_checked() {
    let mut line = two_sets();
    line.routes[1]
        .parameters
        .as_mut()
        .unwrap()
        .defaults
        .insulator_stiffness = f64::NAN;
    let r = zones(&line, Measure::Vertical, &WindSteps::default());
    println!("{:?}", r.failed);
    assert!(
        (r.zone.not_checked.notes().iter()).any(|t| t.contains("under route branch's")),
        "{:?}",
        r.zone.not_checked.notes()
    );
    let options = PositionOptions::default();
    let p = solve_positions(&line, &library(), &cases(), options, &Budget::new()).unwrap();
    assert!(
        (p.notes.iter())
            .any(|n| n.starts_with("NOT CHECKED") && n.contains("under route branch's")),
        "{:?}",
        p.notes
    );
}

/// The right of way: each wire's larger swing of the two sets, and whose it is.
#[test]
fn the_right_of_way_takes_every_set() {
    use ohl_clearance::blowout::{centrelines, row_check, worst_of_sets};
    let (line, library) = (two_sets(), library());
    let (centres, case) = (centrelines(&line), &cases()[0]);
    let of = |line: &Line| {
        let solved = ohl_line::solve::solve_line(line, &library, case);
        let shapes: Vec<_> = solved.into_iter().map(Result::unwrap).collect();
        let wires = ohl_clearance::wires_of(line, &shapes, &[]);
        (row_check(&wires, &centres, 8.0, 8.0), wires)
    };
    let ((a, _), (b, _), (mut both, wires)) = (of(&first(&line)), of(&second(&line)), of(&line));
    let again = ohl_clearance::parameter_sets::solves_again(&line, &|_| true, false);
    let (under, failed) = worst_of_sets(
        &again, &library, case, &centres, [8.0; 2], &wires, &mut both,
    );
    assert!(failed.is_empty(), "{failed:?}");
    let mut worse = 0.0f64;
    for (k, r) in both.iter().enumerate() {
        assert_eq!(r.right.0, a[k].right.0.max(b[k].right.0));
        assert_eq!(r.left.0, a[k].left.0.max(b[k].left.0));
        assert_eq!(r.encroachment, a[k].encroachment.max(b[k].encroachment));
        assert_eq!(under[k].is_some(), b[k].encroachment > a[k].encroachment);
        worse = worse.max(b[k].encroachment - a[k].encroachment);
    }
    println!("right of way: {worse:.3} m further out under the second set");
    assert!(worse > 0.05, "{worse}");
}

/// One set on every route: nothing is solved, added or said for it.
#[test]
fn one_set_is_as_before() {
    let mut line = two_sets();
    line.routes[1].parameters = Some(line.parameters());
    let plain = first(&line);
    let wind = WindSteps {
        arc: true,
        ..Default::default()
    };
    let of = |line: &Line| {
        let r = zones(line, Measure::Vertical, &wind);
        format!(
            "{:?}{:?}{:?}{:?}",
            r.states, r.zone.findings, r.zone.notes, r.cuts
        )
    };
    assert!(of(&line) == of(&plain));
    let of = |line: &Line| {
        let options = PositionOptions::default();
        let p = solve_positions(line, &library(), &cases(), options, &Budget::new()).unwrap();
        format!("{:?}{:?}{:?}", p.positions, p.notes, p.solves)
    };
    assert!(of(&line) == of(&plain));
}
