// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests: the checks with routes worked on (decided 2026-12-17: "picking a
//! line to work on limits modifications to this line but also then the
//! computations so that it stays fast overall"). An untouched scope covers
//! the routes worked on: every row of theirs is the whole line's, to the
//! last bit, the wires of other routes read as targets; the result says
//! what it covers.

use std::collections::BTreeSet;

use super::worked_fields::{three_routes, wait};
use super::worked_part::{forget, opened, routes};
use super::*;
use crate::check_ui::Scope;
use crate::model::Model;
use crate::run_on::{Reads, RunOn, covered};

/// A row of a result: the sections it is of, and all of it (a Rust `{:?}`
/// of an f64 gives its every bit).
type Row = (Vec<String>, String);

/// What a check gave.
#[derive(Debug, Clone)]
struct Gave {
    /// The check.
    check: &'static str,
    rows: Vec<Row>,
    /// The drawings beside the rows. They depend on the run: which rows
    /// are drawn, and the other wires there to show; the same run gives
    /// the same.
    drawn: Vec<String>,
    notes: Vec<String>,
}

/// The test plugin of the distances between conductors, when it is built
/// (`OHL_REQUIRE_PLUGIN_TESTS`: it has to be).
fn distance_plugin(m: &mut Model) -> bool {
    let dir = root().join("plugins/tests/check-distance");
    let built = ohl_plugins::Manifest::load(&dir).is_ok_and(|m| m.entry_path().is_file());
    assert!(
        built || ohl_core::env::var_os("OHL_REQUIRE_PLUGIN_TESTS").is_none(),
        "plugins/tests/check-distance is not built"
    );
    if built {
        m.set_check_plugins(vec![dir]);
    }
    built
}

/// Every check that needs no points, run in its window with `scope` while
/// `on` is worked on (none: every route).
fn checks(m: &mut Model, on: &[&str], scope: &Scope) -> Vec<Gave> {
    use ohl_clearance::rules::Requirement;
    let ctx = egui::Context::default();
    m.set_work_routes(routes(on));
    forget(m);
    let ex = root().join("examples/synthetic-line");
    let names: Vec<String> = m.cases.iter().map(|c| c.case.name.clone()).collect();
    let windy = m
        .cases
        .iter()
        .position(|c| c.case.wind_pressure.si() > 0.0 && !c.case.has_ice())
        .unwrap();
    let iced = m.cases.iter().position(|c| c.case.has_ice()).unwrap();
    let case = |k: usize| vec![names[k].clone()];
    let mut out = Vec::new();

    let mut w = crate::galloping::GallopingWindow::default();
    w.file = Some(ex.join("galloping-example.ohlg"));
    w.case = iced;
    w.scope = scope.clone();
    w.start(m, &ctx);
    wait(&mut w.job);
    let r = w.job.result.take().unwrap().unwrap();
    out.push(Gave {
        check: "galloping",
        drawn: r.rows.iter().map(|x| format!("{:?}", x.cut)).collect(),
        rows: r
            .rows
            .into_iter()
            .map(|mut x| {
                x.cut = None;
                (vec![x.a.0.clone(), x.b.0.clone()], format!("{x:?}"))
            })
            .collect(),
        notes: r.notes,
    });

    let mut rules =
        ohl_clearance::rules::RuleSet::load(&ex.join("ice-shedding-rules.ohlr")).unwrap();
    for r in &mut rules.ice_shedding_rules {
        r.cases = case(iced);
        r.bare = None;
    }
    let mut w = crate::ice_shedding::IceSheddingWindow::default();
    w.rules = rules.ice_shedding_rules;
    w.scope = scope.clone();
    w.start(m, &ctx);
    wait(&mut w.job);
    let r = w.job.result.take().unwrap().unwrap();
    out.push(Gave {
        check: "ice shedding",
        drawn: Vec::new(),
        rows: r
            .report
            .rows
            .iter()
            .map(|x| (vec![x.section.clone(), x.other.clone()], format!("{x:?}")))
            .chain(
                r.report
                    .jumped
                    .iter()
                    .map(|x| (vec![x.section.clone()], format!("{x:?}"))),
            )
            .collect(),
        notes: r.report.notes.clone(),
    });

    let mut w: crate::wire_tensions::WireTensionsWindow =
        crate::check_ui::with_rules(vec![ohl_clearance::tension::TensionRule {
            factor: 0.5,
            cases: case(windy),
            ..ohl_clearance::tension::TensionRule::blank("invented")
        }]);
    w.scope = scope.clone();
    w.start(m, &ctx);
    wait(&mut w.job);
    let r = w.job.result.take().unwrap().unwrap();
    out.push(Gave {
        check: "wire tensions",
        drawn: Vec::new(),
        rows: r
            .report
            .rows
            .iter()
            .map(|x| (vec![x.section.clone()], format!("{x:?}")))
            .collect(),
        notes: r.report.notes,
    });

    let mut w: crate::string_checks::StringChecksWindow =
        crate::check_ui::with_rules(vec![ohl_clearance::strings::StringRule {
            cases: case(windy),
            max_swing_deg: Some(50.0),
            ..ohl_clearance::strings::StringRule::blank("invented")
        }]);
    w.scope = scope.clone();
    w.start(m, &ctx);
    wait(&mut w.job);
    let r = w.job.result.take().unwrap().unwrap();
    out.push(Gave {
        check: "strings",
        drawn: Vec::new(),
        rows: r
            .report
            .rows
            .iter()
            .map(|x| (vec![x.section.clone()], format!("{x:?}")))
            .collect(),
        notes: r.report.notes,
    });

    let mut w: crate::internal_clearances::InternalClearancesWindow =
        crate::check_ui::with_rules(vec![ohl_clearance::internal::InternalRule {
            cases: case(windy),
            distance: Requirement::Fixed(1.0),
            ..ohl_clearance::internal::InternalRule::blank("invented")
        }]);
    w.scope = scope.clone();
    w.start(m, &ctx);
    wait(&mut w.job);
    let r = w.job.result.take().unwrap().unwrap();
    out.push(Gave {
        check: "internal clearances",
        drawn: Vec::new(),
        rows: r
            .report
            .rows
            .iter()
            .map(|x| {
                let of = match &x.part {
                    ohl_clearance::internal::Part::Conductor { section, .. } => {
                        vec![section.clone()]
                    }
                    _ => Vec::new(),
                };
                (of, format!("{x:?}"))
            })
            .collect(),
        notes: r.report.notes,
    });

    if distance_plugin(m) {
        for (check, nearby) in [
            ("conductor distances", false),
            ("conductor distances, nearby", true),
        ] {
            let mut w = crate::phase_distance::PhaseDistanceWindow::default();
            w.cases = [windy].into();
            w.scope = scope.clone();
            w.settings.nearby = nearby;
            w.start(m, &ctx);
            wait(&mut w.job);
            let r = w.job.result.take().unwrap().unwrap();
            out.push(Gave {
                check,
                drawn: Vec::new(),
                rows: r
                    .rows
                    .iter()
                    .map(|x| {
                        let of = x.span.iter().map(|s| s.0.clone()).collect();
                        (of, format!("{x:?}"))
                    })
                    .collect(),
                notes: r.notes,
            });
        }
    }

    let mut w = crate::stringing_chart::StringingChartWindow::default();
    w.scope = scope.clone();
    w.temperatures = [0.0, 40.0, 20.0];
    w.start(m, &ctx);
    wait(&mut w.job);
    let r = w.job.result.take().unwrap().unwrap();
    out.push(Gave {
        check: "stringing charts",
        drawn: Vec::new(),
        rows: (r.chart.sections.iter())
            .map(|s| (vec![s.section.clone()], format!("{s:?}")))
            .collect(),
        notes: r.covers,
    });
    out
}

/// Of `whole` (every route) and `part` (the sections `checked`): each row
/// of `part` is one of `whole`'s in its order, to the last bit, and every
/// row of `whole` of a section checked is in `part`. How many rows.
fn assert_rows_of(whole: &[Gave], part: &[Gave], checked: &BTreeSet<String>, what: &str) -> usize {
    assert_eq!(whole.len(), part.len());
    let mut compared = 0;
    for (w, p) in whole.iter().zip(part) {
        assert_eq!(w.check, p.check);
        let what = format!("{what}: {}", w.check);
        let mut k = 0;
        for (_, row) in &p.rows {
            let found = w.rows[k..].iter().position(|(_, x)| x == row);
            k += 1 + found.unwrap_or_else(|| panic!("{what}: not in the whole line's: {row}"));
        }
        let given: BTreeSet<&String> = p.rows.iter().map(|(_, r)| r).collect();
        for (of, row) in &w.rows {
            assert!(
                !of.iter().any(|s| checked.contains(s)) || given.contains(row),
                "{what}: missing: {row}"
            );
        }
        compared += p.rows.len();
        assert!(covered(&p.notes).is_some(), "{what}: {:?}", p.notes);
        assert!(covered(&w.notes).is_none(), "{what}: {:?}", w.notes);
    }
    compared
}

/// Three routes, two of them 14 m beside each other: each worked on alone
/// gives its rows of the whole line's run, to the last bit; every route
/// ticked by hand gives the run without a choice; Whole line too.
#[test]
fn a_route_gives_its_rows_of_the_whole_line() {
    let mut m = opened("checks-three", &three_routes());
    let whole = checks(&mut m, &[], &Scope::default());
    for g in &whole {
        // (The example's towers have no body to hold a clearance to.)
        assert!(
            !g.rows.is_empty() || g.check == "internal clearances",
            "{}: no row",
            g.check
        );
    }
    assert!(whole[0].drawn.iter().any(|d| d != "None"), "nothing drawn");
    let mut compared = 0;
    for route in ["main", "twin", "branch"] {
        let part = checks(&mut m, &[route], &Scope::default());
        let checked = m.scope_kept().unwrap().sections.clone();
        assert!(checked.len() < m.line.sections.len());
        compared += assert_rows_of(&whole, &part, &checked, route);
    }
    assert!(compared > 40, "{compared}");
    let everything = format!("{whole:?}");
    let all = checks(&mut m, &["main", "twin", "branch"], &Scope::default());
    assert_eq!(format!("{all:?}"), everything, "every route by hand");
    // Whole line ticked in the scope with one route worked on.
    let scope = Scope {
        whole_line: true,
        ..Scope::default()
    };
    let one = checks(&mut m, &["main"], &scope);
    assert_eq!(format!("{one:?}"), everything, "Whole line");
}

/// The safety volumes of a route worked on are those of its spans ticked on
/// the whole line, to the last bit (a circuit running on to another route
/// has its volume over the spans worked on alone, said); with Whole line
/// those of every route.
#[test]
fn the_safety_volumes_are_those_of_the_routes_spans() {
    let plain = volumes_of_the_routes("checks-volumes", &three_routes());
    // The sections of route main under the softer strings of route branch too:
    // larger volumes, on one route as on all.
    let mut line = three_routes();
    two_sets(&mut line);
    let sets = volumes_of_the_routes("checks-volumes-sets", &line);
    assert!(sets.0 != plain.0);
    assert!(
        (sets.1.iter()).any(|n| n.contains("checked under every set its routes give")),
        "{:?}",
        sets.1
    );
}

/// The towers of route main on route branch too, which has softer strings.
fn two_sets(line: &mut ohl_line::Line) {
    let mut p = line.parameters();
    p.defaults.insulator_stiffness *= 1e-4;
    let branch = line.routes.iter_mut().find(|r| r.id == "branch").unwrap();
    branch.parameters = Some(p);
    let on = line.structure_routes();
    for s in &mut line.structures {
        s.routes.clone_from(&on[&s.id]);
        if s.routes.iter().any(|r| r == "main") && !s.routes.iter().any(|r| r == "branch") {
            s.routes.push("branch".into());
        }
    }
}

/// The comparison on `line`; the volumes of every route and what they say.
fn volumes_of_the_routes(name: &str, line: &ohl_line::Line) -> (String, Vec<String>) {
    use crate::safety_volume::{SafetyVolumeWindow, Scope as By};
    let mut m = opened(name, line);
    let ctx = egui::Context::default();
    let case = m
        .cases
        .iter()
        .position(|c| c.case.wind_pressure.si() > 0.0)
        .unwrap();
    let run = |m: &mut Model, on: &[&str], spans: Option<Vec<String>>, whole_line: bool| {
        m.set_work_routes(routes(on));
        forget(m);
        let mut w = SafetyVolumeWindow::default();
        w.cases = vec![case];
        w.settings.distance = ohl_clearance::rules::Requirement::Fixed(3.0);
        // (Coarse: the volumes' surfaces are not what is tested.)
        w.settings.wind = ohl_clearance::safety_volume::WindMode::None;
        w.settings.tolerance = 0.5;
        w.whole_line = whole_line;
        if spans.is_some() {
            w.settings.scope = By::Spans;
            w.settings.spans = spans;
        }
        w.start(m, &ctx);
        wait(&mut w.job);
        let r = w.job.result.take().unwrap().unwrap();
        let sections: BTreeSet<String> = r
            .volumes
            .volumes
            .iter()
            .flat_map(|v| v.sections.iter().cloned())
            .collect();
        let said = covered(&r.volumes.notes).map(str::to_owned);
        // (Without the times taken.)
        let mut volumes = r.volumes.volumes.clone();
        for v in &mut volumes {
            v.seconds = 0.0;
            v.timings = Default::default();
        }
        (
            format!("{volumes:?}"),
            sections,
            said,
            r.volumes.notes.clone(),
        )
    };
    for route in ["main", "twin"] {
        let (worked, sections, said, _) = run(&mut m, &[route], None, false);
        let checked = m.scope_kept().unwrap().sections.clone();
        assert_eq!(sections, checked, "{route}");
        assert!(
            said.unwrap()
                .starts_with(&format!("Kept to route {route}:"))
        );
        let spans = m
            .line
            .sections
            .iter()
            .filter(|s| checked.contains(&s.id))
            .flat_map(|s| (1..s.points.len()).map(|k| format!("{}:{k}", s.id)))
            .collect();
        let (ticked, _, said, _) = run(&mut m, &[], Some(spans), false);
        assert_eq!(said, None);
        assert_eq!(worked, ticked, "{route}");
    }
    let every = run(&mut m, &[], None, false);
    assert_eq!(every.1.len(), m.line.sections.len());
    assert_eq!(run(&mut m, &["twin"], None, true), every, "Whole line");
    (every.0, every.3)
}

/// Synthetic routes sharing towers, jumpers at every strain tower: each
/// route's rows as in the whole line's run.
#[test]
fn the_routes_of_a_country_give_their_rows() {
    let country = ohl_synth::country(&ohl_synth::Settings {
        pylons: 240,
        extent_scale: 0.15,
        ..Default::default()
    })
    .unwrap();
    let mut m = opened("checks-country", &country.line);
    let whole = checks(&mut m, &[], &Scope::default());
    let ids: Vec<String> = m.line.routes.iter().map(|r| r.id.clone()).collect();
    let mut compared = 0;
    for route in ids.iter().take(3) {
        let part = checks(&mut m, &[route], &Scope::default());
        let Some(s) = m.scope_kept() else { continue };
        let checked = s.sections.clone();
        compared += assert_rows_of(&whole, &part, &checked, route);
    }
    assert!(compared > 100, "{compared}");
}

/// A distance to a route not worked on governs: the conductors of the
/// route 14 m beside are read as targets, the smallest distance of the
/// whole line's run is found with one route worked on; the reach and the
/// route read are said; without the targets it would be missing.
#[test]
fn a_parallel_route_governs_and_is_read() {
    let mut m = opened("checks-parallel", &three_routes());
    if !distance_plugin(&mut m) {
        eprintln!("skipping: plugins/tests/check-distance not built");
        return;
    }
    let whole = checks(&mut m, &[], &Scope::default());
    let part = checks(&mut m, &["twin"], &Scope::default());
    let of = |g: &[Gave]| {
        g.iter()
            .find(|g| g.check == "conductor distances, nearby")
            .unwrap()
            .clone()
    };
    let (whole, part) = (of(&whole), of(&part));
    let across = |r: &&Row| r.0[0].starts_with("U-") != r.0[1].starts_with("U-");
    let between: Vec<&Row> = whole.rows.iter().filter(across).collect();
    assert!(!between.is_empty(), "the routes are within reach");
    assert_eq!(between, part.rows.iter().filter(across).collect::<Vec<_>>());
    let said = part.notes.join("\n");
    assert!(said.contains("Read as targets"), "{said}");
    assert!(said.contains("3 sections of routes branch, main"), "{said}");
    assert!(
        said.contains("the largest distance this check looks at"),
        "{said}"
    );
}

/// What is ticked on other routes is run too, and said as what is ticked.
#[test]
fn ticks_on_other_routes_are_run() {
    let mut m = opened("checks-ticked", &three_routes());
    let whole = checks(&mut m, &[], &Scope::default());
    let scope = Scope {
        sections: Some(vec!["S1".into(), "U-S1".into()]),
        ..Scope::default()
    };
    let part = checks(&mut m, &["twin"], &scope);
    let checked: BTreeSet<String> = ["S1".to_owned(), "U-S1".to_owned()].into();
    assert_rows_of(&whole, &part, &checked, "ticked");
    let said = covered(&part[0].notes).unwrap();
    assert!(
        said.starts_with(
            "Kept to what is ticked, a part of routes main, branch, twin: 2 of 5 sections"
        ),
        "{said}"
    );
}

/// A system given on one section of a conductor path only: with the other
/// routes worked on, every section solved exactly keeps its system and
/// phase (else its wire would be read as earthed, with a smaller distance
/// required).
#[test]
fn systems_given_on_another_route_are_kept() {
    let country = ohl_synth::country(&ohl_synth::Settings {
        pylons: 240,
        extent_scale: 0.15,
        ..Default::default()
    })
    .unwrap();
    let mut line = country.line;
    for path in ohl_line::electrical::conductor_paths(&line) {
        let mut given = false;
        for id in path {
            let s = line.sections.iter_mut().find(|s| s.id == id).unwrap();
            if given {
                s.system = None;
            }
            given |= s.system.is_some();
        }
    }
    let mut m = opened("checks-systems", &line);
    let whole = m.line.section_phases().unwrap();
    assert!(whole.values().any(Option::is_some));
    let ids: Vec<String> = m.line.routes.iter().map(|r| r.id.clone()).collect();
    let mut parts = 0;
    for route in &ids {
        m.set_work_routes(routes(&[route]));
        for reads in [Reads::Own, Reads::Structures, Reads::Within(30.0)] {
            let on = RunOn::of(&m, &Scope::default(), reads);
            let own = on.line(&m.line).section_phases().unwrap();
            for s in &on.line(&m.line).sections {
                if on.exact(&s.id) {
                    assert_eq!(own[&s.id], whole[&s.id], "{route}, {reads:?}: {}", s.id);
                }
            }
            parts += usize::from(on.part().is_some());
        }
    }
    assert!(parts > 0, "no part of the line solved");
}

/// What a run covers worked out on the model's copy shared with a job
/// ([`Model::shared_copy`], the checks' Run off the window's thread) is
/// what the model gives, part and words alike, on every route
/// worked on, the part kept or not.
#[test]
fn what_a_run_covers_is_the_same_on_the_model_shared() {
    let country = ohl_synth::country(&ohl_synth::Settings {
        pylons: 240,
        extent_scale: 0.15,
        ..Default::default()
    })
    .unwrap();
    let mut m = opened("checks-shared", &country.line);
    let ids: Vec<String> = m.line.routes.iter().map(|r| r.id.clone()).collect();
    let mut parts = 0;
    for route in &ids {
        m.set_work_routes(routes(&[route]));
        for reads in [Reads::Own, Reads::Structures, Reads::Within(20.0)] {
            let copy = m.shared_copy();
            let first = RunOn::of(&copy, &Scope::default(), reads);
            let own = RunOn::of(&m, &Scope::default(), reads);
            assert_eq!(format!("{first:?}"), format!("{own:?}"), "{route}");
            assert_eq!(first.notes(), own.notes(), "{route}");
            let again = RunOn::of(&m.shared_copy(), &Scope::default(), reads);
            assert_eq!(format!("{again:?}"), format!("{own:?}"), "{route}");
            parts += usize::from(own.part().is_some());
        }
    }
    assert!(parts > 0, "no part of the line solved");
}

/// The checks that read the points — vegetation and as-built wires — and
/// the thermal rating's clearance search, each section on its own.
#[test]
fn the_checks_on_points_keep_to_the_route() {
    // The example's LiDAR tile: its wires, ground and vegetation.
    let first = crate::tests::synthetic_project("worked-checks");
    let file = first.sources.file.clone();
    drop(first);
    let tile = crate::tests::root().join("examples/synthetic-line/synthetic-lidar.las");
    let budget = ohl_core::budget::Budget::new();
    let mut points = Vec::new();
    ohl_lidar::for_each_record(&[tile], None, &budget, |p| points.push(*p)).unwrap();
    ohl_pointcloud::Store::open(&file)
        .unwrap()
        .import_points("scan", "", None, 64.0, 0.001, points, &budget)
        .unwrap();
    let mut m = crate::lidar_tests::load(&file);
    let ctx = egui::Context::default();
    let run = |m: &mut Model, on: &[&str]| -> [Vec<Row>; 3] {
        m.set_work_routes(routes(on));
        forget(m);
        let said = |notes: &[String]| assert_eq!(covered(notes).is_some(), !on.is_empty());
        let mut w = crate::vegetation::VegetationWindow::default();
        w.cases = vec![0];
        w.settings.search = 60.0;
        w.start(m, &ctx);
        wait(&mut w.job);
        let r = w.job.result.take().unwrap().unwrap();
        said(&r.notes);
        let vegetation = r
            .spans
            .iter()
            .map(|x| (vec![x.section.clone()], format!("{x:?}")))
            .collect();
        let mut w = crate::wirefit::WireFitWindow::default();
        w.start(m, &ctx);
        wait(&mut w.job);
        let fitted = w.job.result.take().unwrap().unwrap();
        said(&fitted.covers);
        let wires = fitted
            .rows
            .iter()
            .map(|x| {
                (
                    vec![x.wire.section.clone()],
                    format!("{:?} {:?} {:?}", x.wire, x.fit, x.temperature),
                )
            })
            .collect();
        let mut w = crate::thermal::ThermalWindow::default();
        w.start(m, ohl_clearance::RuleSet::ground(6.0).rules, &ctx);
        let started = std::time::Instant::now();
        while w.limits.is_none() {
            w.poll();
            assert!(started.elapsed().as_secs() < 300);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        said(&w.covers);
        let limits = w
            .limits
            .take()
            .unwrap()
            .unwrap()
            .iter()
            .map(|x| (vec![x.section.clone()], format!("{x:?}")))
            .collect();
        [vegetation, wires, limits]
    };
    // As it is, then with the sections of route main under the parameters of
    // route branch too.
    let mut before = Vec::new();
    for sets in [false, true] {
        if sets {
            two_sets(&mut m.line);
            m.line_version += 1;
        }
        let whole = run(&mut m, &[]);
        let mut compared = [0; 3];
        for route in ["main", "branch"] {
            let part = run(&mut m, &[route]);
            let checked = m.scope_kept().unwrap().sections.clone();
            for (k, (w, p)) in whole.iter().zip(&part).enumerate() {
                let of: Vec<&Row> = w.iter().filter(|r| checked.contains(&r.0[0])).collect();
                assert_eq!(of, p.iter().collect::<Vec<_>>(), "{route}, {k}");
                compared[k] += of.len();
            }
        }
        assert!(compared.iter().all(|n| *n > 0), "{compared:?}");
        let vegetation = whole[0].clone();
        assert!(vegetation != before, "the other set's wires are checked");
        before = vegetation;
    }
}

/// The reports: with a route worked on the same table as with its sections
/// ticked on the whole line, and the document says first what it covers.
#[test]
fn the_reports_keep_to_the_route_and_say_so() {
    use crate::reports::{Kind, ReportsWindow};
    let mut m = opened("checks-reports", &three_routes());
    let ctx = egui::Context::default();
    let made = |m: &mut Model, on: &[&str], scope: &Scope, kind: Kind| {
        m.set_work_routes(routes(on));
        forget(m);
        let mut w = ReportsWindow::default();
        w.kind = kind;
        w.scope = scope.clone();
        w.start(m, &ctx, &Default::default());
        wait(&mut w.job);
        w.job.result.take().unwrap().unwrap()
    };
    for kind in [Kind::Summary, Kind::Heights] {
        let part = made(&mut m, &["twin"], &Scope::default(), kind);
        let ids: Vec<String> = m.scope_kept().unwrap().sections.iter().cloned().collect();
        let scope = Scope {
            sections: Some(ids),
            ..Scope::default()
        };
        let ticked = made(&mut m, &[], &scope, kind);
        assert_eq!(part.table.rows, ticked.table.rows, "{kind:?}");
        assert_eq!(part.verdict, ticked.verdict);
        assert_eq!(part.not_safe, ticked.not_safe);
        let said = "Kept to route twin: 2 of 5 sections checked; 2 other routes not checked.";
        assert_eq!(covered(&part.notes), Some(said));
        assert_eq!(covered(&ticked.notes), None);
        let html = part.document.html();
        assert!(html.contains(said), "{kind:?}");
        assert_eq!(html.matches(said).count(), 1, "{kind:?}: said once");
        assert!(!ticked.document.html().contains("Kept to"));
    }
    // The criteria are the line's: nothing kept to.
    let c = made(&mut m, &["twin"], &Scope::default(), Kind::Criteria);
    assert_eq!(covered(&c.notes), None);
    assert!(!c.document.html().contains("Kept to"));
}

/// The pictures of a check with a route worked on — its scope untouched,
/// with Whole line, and its result: PNGs in `OHL_RENDER_PNG` (made as
/// `USER=tester`, invented lines).
#[test]
fn worked_checks_rendered_for_review() {
    let Some(dir) =
        ohl_core::env::var_os("OHL_RENDER_PNG").filter(|_| ohl_render::headless_device().is_ok())
    else {
        return;
    };
    if ohl_core::env::var_os("OHL_RENDER_ONLY")
        .is_some_and(|o| !o.to_string_lossy().split(',').any(|x| x == "worked-checks"))
    {
        return;
    }
    assert_eq!(crate::files::user(), "tester", "made with USER=tester");
    let dir = PathBuf::from(dir);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1300.0, 900.0))
        .with_max_steps(64)
        .wgpu()
        .build_eframe(|cc| {
            let mut m = opened("checks-shots", &three_routes());
            m.set_work_routes(routes(&["twin"]));
            App::with_model(m, cc.wgpu_render_state.clone())
        });
    h.run();
    {
        let r = h.state_mut().ready().unwrap();
        let w = &mut r.wire_tensions;
        w.rules = vec![ohl_clearance::tension::TensionRule {
            factor: 0.5,
            ..ohl_clearance::tension::TensionRule::blank("half the strength")
        }];
        w.open = true;
    }
    let save = |h: &mut Harness<'_, App>, name: &str| {
        h.run_steps(6);
        let image = h.render().unwrap();
        let ppp = image.width() as f32 / 1300.0;
        let rect = tool_shots::window_rect(h, "Wire tensions").expect("the window");
        let cut = tool_shots::crop(&image, rect, ppp);
        let write = |name: String, i: &image::RgbaImage| {
            crate::write_png(&dir.join(name), i.width(), i.height(), i.as_raw()).unwrap();
        };
        write(format!("{name}.png"), &cut);
        write(format!("screen-{name}.png"), &image);
    };
    save(&mut h, "check-scope");
    {
        let r = h.state_mut().ready().unwrap();
        r.wire_tensions.scope.whole_line = true;
    }
    save(&mut h, "check-scope-whole-line");
    {
        let ctx = egui::Context::default();
        let r = h.state_mut().ready().unwrap();
        r.wire_tensions.scope.whole_line = false;
        r.wire_tensions.start(&r.model, &ctx);
        wait(&mut r.wire_tensions.job);
    }
    h.run_steps(4);
    h.get_by_label("Results").click();
    save(&mut h, "check-result");
}
