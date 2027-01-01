// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

use ohl_structures::SpanLimit;

use super::*;

fn limits(wind: f64, weight: f64, min_weight: Option<f64>) -> Capacity {
    Capacity {
        spans: vec![SpanLimit {
            angle: None,
            wind_span: Length::from_si(wind),
            weight_span: Length::from_si(weight),
            min_weight_span: min_weight.map(Length::from_si),
        }],
        attachments: Vec::new(),
    }
}

/// Dead-end allowable spans up to a 60° line angle.
fn dead_end_limits() -> Capacity {
    let mut c = limits(450.0, 600.0, Some(-100.0));
    let mut turned = c.spans[0].clone();
    turned.angle = Some(ohl_core::units::Angle::from_degrees(60.0));
    c.spans.push(turned);
    c
}

fn candidate(
    id: &str,
    ext: Option<&str>,
    height: f64,
    cost: f64,
    cap: Option<Capacity>,
) -> Candidate {
    Candidate {
        structure_type: id.into(),
        extension: ext.map(Into::into),
        height,
        cost,
        dead_end: id.starts_with("DE"),
        capacity: cap,
        swings: Vec::new(),
    }
}

/// Flat ground 0–`length` m at 100 m; c = H/w = 1400 m, so a 400 m span
/// sags 14.3 m and a 450 m span 18.1 m.
fn flat(length: f64, candidates: Vec<Candidate>) -> Problem {
    Problem {
        ground: vec![[0.0, 100.0], [length, 100.0]],
        required: Vec::new(),
        forbidden: Vec::new(),
        candidates,
        step: 50.0,
        max_span: 600.0,
        min_span: 0.0,
        clearance: 5.0,
        horizontal_tension: 21_000.0,
        weight: 15.0,
        design_cos: 1.0,
        wind_pressure: 0.0,
        cases: Vec::new(),
        uplift: false,
        obstacles: Default::default(),
        span_cost: 0.0,
        wire_cost_per_m: 0.0,
    }
}

fn stations(r: &Spotting) -> Vec<f64> {
    r.structures.iter().map(|s| s.station).collect()
}

/// On flat ground with the clearance allowing spans up to 400 m (on a 50 m
/// grid), the cheapest line is equal spans at that length.
#[test]
fn flat_ground_gives_equal_longest_spans() {
    let p = flat(
        2000.0,
        vec![
            candidate("DE", None, 20.0, 10.0, None),
            candidate("TAN", None, 20.0, 5.0, None),
        ],
    );
    let r = spot(&p, &default_budget()).unwrap();
    assert_eq!(
        stations(&r),
        vec![0.0, 400.0, 800.0, 1200.0, 1600.0, 2000.0]
    );
    assert_eq!(r.total, 2.0 * 10.0 + 4.0 * 5.0);
    assert!(r.spans.iter().all(|s| s.clearance >= 5.0));
    // The middle structures are tangents, the ends dead-ends.
    let types: Vec<usize> = r.structures.iter().map(|s| s.candidate).collect();
    assert_eq!(types, vec![0, 1, 1, 1, 1, 0]);
    // The result passes its own check.
    let placement: Vec<(f64, usize)> = r
        .structures
        .iter()
        .map(|s| (s.station, s.candidate))
        .collect();
    assert_eq!(p.evaluate(&placement).unwrap().total, r.total);
}

/// The report of what governed (roadmap O33 part 2): on flat ground with
/// the tangents' allowable wind span 400 m and the clearance allowing
/// 400 m spans, every inner structure uses its wind span whole (100 %,
/// governing), its weight span a little over 400 m of 500 m, and every
/// span is governed by the ground (5 m required of the clearance it
/// keeps).
#[test]
fn the_report_says_what_governed() {
    let p = flat(
        2000.0,
        vec![
            candidate("DE", None, 20.0, 10.0, Some(dead_end_limits())),
            candidate("TAN", None, 20.0, 5.0, Some(limits(400.0, 500.0, None))),
        ],
    );
    let r = spot(&p, &default_budget()).unwrap();
    assert_eq!(
        stations(&r),
        vec![0.0, 400.0, 800.0, 1200.0, 1600.0, 2000.0]
    );
    let g = governed::governed(&p, &r);
    assert_eq!(g.structures.len(), 6);
    assert_eq!(g.spans.len(), 5);
    for uses in &g.structures[1..5] {
        let most = governed::most(uses).unwrap();
        assert_eq!(most.limit, governed::Limit::WindSpan);
        assert!((most.share - 1.0).abs() < 1e-9, "{uses:?}");
        let weight = uses
            .iter()
            .find(|u| u.limit == governed::Limit::WeightSpan)
            .unwrap();
        // The wire between the low points: 2c sinh(L/2c) = 401.36 m.
        assert!(weight.value > 401.0 && weight.value < 402.0, "{weight:?}");
        assert!((weight.share - weight.value / 500.0).abs() < 1e-12);
        assert_eq!(weight.condition, Some(Condition::Design));
        // No uplift, no swing checked: not listed.
        assert!(
            uses.iter()
                .all(|u| !matches!(u.limit, governed::Limit::Uplift | governed::Limit::Swing))
        );
    }
    // The dead-ends: half a span of wind span (200 of 450 m), the weight
    // span a little over 200 m of 600 m.
    let end = governed::most(&g.structures[0]).unwrap();
    assert_eq!(
        end.limit,
        governed::Limit::WindSpan,
        "{:?}",
        g.structures[0]
    );
    assert!((end.share - 200.0 / 450.0).abs() < 1e-12);
    for (s, uses) in r.spans.iter().zip(&g.spans) {
        assert_eq!(uses.len(), 1);
        let u = &uses[0];
        assert_eq!(u.limit, governed::Limit::Ground);
        assert_eq!((u.value, u.allowed), (s.clearance, 5.0));
        assert!((u.share - 5.0 / s.clearance).abs() < 1e-12 && u.share < 1.0);
    }
    // Uplift checked: listed for the tangents (level ground: about 0 %),
    // not for the dead-ends.
    let mut up = p.clone();
    up.uplift = true;
    let r = spot(&up, &default_budget()).unwrap();
    let g = governed::governed(&up, &r);
    assert!(
        g.structures[0]
            .iter()
            .all(|u| u.limit != governed::Limit::Uplift)
    );
    let lift = g.structures[2]
        .iter()
        .find(|u| u.limit == governed::Limit::Uplift)
        .unwrap();
    assert!(lift.share < 0.01, "{lift:?}");
}

/// A 3 m hill in the middle of the first span takes 3 m of its clearance:
/// the cheapest answer is the same spans with a 6 m taller structure at
/// 400 m (the wire at the hill is then 3 m higher).
#[test]
fn a_hill_forces_a_taller_structure() {
    let mut p = flat(
        1200.0,
        vec![
            candidate("DE", None, 20.0, 10.0, None),
            candidate("TAN", None, 20.0, 5.0, None),
            candidate("TAN", Some("+6"), 26.0, 6.0, None),
        ],
    );
    let flat_answer = spot(&p, &default_budget()).unwrap();
    assert_eq!(stations(&flat_answer), vec![0.0, 400.0, 800.0, 1200.0]);
    assert_eq!(flat_answer.total, 30.0);
    p.ground = vec![
        [0.0, 100.0],
        [150.0, 100.0],
        [200.0, 103.0],
        [250.0, 100.0],
        [1200.0, 100.0],
    ];
    let r = spot(&p, &default_budget()).unwrap();
    assert_eq!(stations(&r), vec![0.0, 400.0, 800.0, 1200.0]);
    assert_eq!(r.structures[1].candidate, 2, "{:?}", r.structures);
    assert_eq!(r.total, 31.0);
    assert!(r.spans[0].clearance >= 5.0 && r.spans[0].clearance < 6.0);
    // Without the extension, an extra structure is cheaper than nothing.
    p.candidates.pop();
    let r = spot(&p, &default_budget()).unwrap();
    assert_eq!(r.structures.len(), 5);
    assert_eq!(r.total, 35.0);
}

/// Required (angle) points get a structure that may turn there; forbidden
/// zones get none.
#[test]
fn angle_points_and_forbidden_zones() {
    let mut p = flat(
        1200.0,
        vec![
            candidate("DE", None, 20.0, 10.0, None),
            candidate("TAN", None, 20.0, 5.0, None),
        ],
    );
    p.required = vec![RequiredPoint {
        station: 530.0,
        angle_deg: 20.0,
        only: Vec::new(),
        pinned: false,
    }];
    p.forbidden = vec![[750.0, 900.0]];
    let r = spot(&p, &default_budget()).unwrap();
    let at = r.structures.iter().find(|s| s.station == 530.0).unwrap();
    // The tangent may not turn: a dead-end stands there.
    assert_eq!(at.candidate, 0);
    assert_eq!(at.angle_deg, 20.0);
    assert!(
        r.structures
            .iter()
            .all(|s| !(s.station > 750.0 && s.station < 900.0))
    );
    assert!(r.spans.iter().all(|s| s.length <= 400.0 + 1e-9));
    // A tangent with allowable spans up to 25° takes it.
    p.candidates[1].capacity = Some(Capacity {
        spans: vec![
            SpanLimit {
                angle: None,
                wind_span: Length::from_si(1000.0),
                weight_span: Length::from_si(1000.0),
                min_weight_span: None,
            },
            SpanLimit {
                angle: Some(ohl_core::units::Angle::from_degrees(25.0)),
                wind_span: Length::from_si(1000.0),
                weight_span: Length::from_si(1000.0),
                min_weight_span: None,
            },
        ],
        attachments: Vec::new(),
    });
    let r = spot(&p, &default_budget()).unwrap();
    let at = r.structures.iter().find(|s| s.station == 530.0).unwrap();
    assert_eq!(at.candidate, 1);
}

/// Every placement on a small hilly profile, tried one by one: the
/// dynamic programme finds the cheapest.
#[test]
fn matches_exhaustive_search_on_hilly_ground() {
    for seed in 0..6u64 {
        // A deterministic rough profile.
        let mut x = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let mut rnd = || {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (x >> 33) as f64 / (1u64 << 31) as f64
        };
        let ground: Vec<[f64; 2]> = (0..=24)
            .map(|k| {
                [
                    k as f64 * 25.0,
                    100.0 + 12.0 * rnd() + 0.01 * k as f64 * 25.0,
                ]
            })
            .collect();
        let p = Problem {
            ground,
            required: Vec::new(),
            forbidden: Vec::new(),
            candidates: vec![
                candidate(
                    "DE",
                    None,
                    20.0,
                    10.0,
                    Some(limits(400.0, 500.0, Some(-50.0))),
                ),
                candidate(
                    "TAN",
                    None,
                    18.0,
                    4.0,
                    Some(limits(260.0, 380.0, Some(0.0))),
                ),
                candidate(
                    "TAN",
                    Some("+5"),
                    23.0,
                    5.5,
                    Some(limits(250.0, 360.0, Some(0.0))),
                ),
            ],
            step: 75.0,
            max_span: 320.0,
            min_span: 0.0,
            clearance: 6.0,
            horizontal_tension: 18_000.0,
            weight: 15.0,
            design_cos: 1.0,
            wind_pressure: 0.0,
            cases: Vec::new(),
            uplift: false,
            obstacles: Default::default(),
            span_cost: 1.0,
            wire_cost_per_m: 0.001,
        };
        // 0, 75, …, 600: seven inner stations, each empty or one of three.
        let inner: Vec<f64> = (1..8).map(|k| k as f64 * 75.0).collect();
        let mut best: Option<f64> = None;
        for code in 0..4usize.pow(7) {
            let mut placement = vec![(0.0, 0)];
            let mut c = code;
            for &s in &inner {
                if c % 4 > 0 {
                    placement.push((s, c % 4 - 1));
                }
                c /= 4;
            }
            placement.push((600.0, 0));
            if let Ok(r) = p.evaluate(&placement) {
                best = Some(best.map_or(r.total, |b: f64| b.min(r.total)));
            }
        }
        match (spot(&p, &default_budget()), best) {
            (Ok(r), Some(b)) => assert!(
                (r.total - b).abs() < 1e-9,
                "seed {seed}: {} vs {b}",
                r.total
            ),
            (Err(SpotError::Infeasible(_)), None) => {}
            (r, b) => panic!("seed {seed}: {r:?} vs {b:?}"),
        }
    }
}

/// A 5 km route at 20 m steps with four candidates, an angle point and a
/// forbidden zone.
fn long_route() -> Problem {
    let ground: Vec<[f64; 2]> = (0..=500)
        .map(|k| {
            let s = k as f64 * 10.0;
            [
                s,
                400.0 + 25.0 * (s / 700.0).sin() + 8.0 * (s / 130.0).cos(),
            ]
        })
        .collect();
    Problem {
        ground,
        required: vec![RequiredPoint {
            only: Vec::new(),
            pinned: false,
            station: 2510.0,
            angle_deg: 12.0,
        }],
        forbidden: vec![[1000.0, 1100.0]],
        candidates: vec![
            candidate("DE", None, 22.0, 60.0, Some(dead_end_limits())),
            candidate(
                "TAN",
                None,
                22.0,
                25.0,
                Some(limits(420.0, 600.0, Some(0.0))),
            ),
            candidate(
                "TAN",
                Some("+3"),
                25.0,
                27.0,
                Some(limits(420.0, 600.0, Some(0.0))),
            ),
            candidate(
                "TAN",
                Some("+6"),
                28.0,
                29.5,
                Some(limits(400.0, 580.0, Some(0.0))),
            ),
        ],
        step: 20.0,
        max_span: 450.0,
        min_span: 50.0,
        clearance: 7.0,
        horizontal_tension: 25_000.0,
        weight: 16.0,
        design_cos: 1.0,
        wind_pressure: 0.0,
        cases: Vec::new(),
        uplift: false,
        obstacles: Default::default(),
        span_cost: 3.0,
        wire_cost_per_m: 0.01,
    }
}

/// [`long_route`]: how long it takes.
#[test]
fn timing_of_a_long_route() {
    let p = long_route();
    let r = spot(&p, &default_budget()).unwrap();
    eprintln!(
        "5 km: {} stations, {} states, {} structures, {:.2?}",
        r.stations,
        r.states,
        r.structures.len(),
        r.elapsed
    );
    assert!(r.elapsed < Duration::from_secs(30));
    let placement: Vec<(f64, usize)> = r
        .structures
        .iter()
        .map(|s| (s.station, s.candidate))
        .collect();
    p.evaluate(&placement).unwrap();
    // With a case of more sag, a cold case and uplift (roadmap O33): the
    // same span checks, the weight-span parts of three conditions each.
    let mut cases = p.clone();
    cases.cases = vec![
        CheckCase {
            name: "hot".into(),
            parameter: 1400.0,
            vertical_parameter: 1400.0,
            vertical_load: 15.0,
            wind_pressure: 0.0,
        },
        CheckCase {
            name: "cold".into(),
            parameter: 2200.0,
            vertical_parameter: 2600.0,
            vertical_load: 15.0,
            wind_pressure: 500.0,
        },
    ];
    cases.uplift = true;
    let c = spot(&cases, &default_budget()).unwrap();
    eprintln!(
        "5 km with two cases and uplift: {} states, {} structures, {:.2?} ({:.2}× one condition)",
        c.states,
        c.structures.len(),
        c.elapsed,
        c.elapsed.as_secs_f64() / r.elapsed.as_secs_f64()
    );
    assert!(c.elapsed < Duration::from_secs(30));
    assert_eq!(c.clearance_condition, Condition::Case(0));
}

#[test]
fn exit_clauses_stop_it() {
    let p = flat(
        2000.0,
        vec![
            candidate("DE", None, 20.0, 10.0, None),
            candidate("TAN", None, 20.0, 5.0, None),
        ],
    );
    let r = spot(&p, &Budget::new().max_iterations(10));
    assert!(
        matches!(r, Err(SpotError::Stopped(Stop::IterationLimit { .. }))),
        "{r:?}"
    );
    let token = ohl_core::budget::CancelToken::new();
    token.cancel();
    let r = spot(&p, &Budget::new().cancel_token(token));
    assert!(matches!(r, Err(SpotError::Stopped(Stop::Cancelled { .. }))));
}

/// A step so small that the route would have more than
/// [`MAX_STATIONS`] stations is refused, with the count, before any is
/// made (code review 2026-10-26); the limit itself still runs.
#[test]
fn a_tiny_step_is_refused_with_the_station_count() {
    let mut p = flat(10_000.0, vec![candidate("DE", None, 20.0, 10.0, None)]);
    p.step = 1e-9;
    match spot(&p, &default_budget()) {
        Err(SpotError::Invalid(m)) => {
            assert!(m.contains("stations") && m.contains("larger step"), "{m}");
        }
        other => panic!("{other:?}"),
    }
    p.step = 10_000.0 / MAX_STATIONS as f64;
    assert!(p.check().is_ok());
    p.step = 10_000.0 / (MAX_STATIONS as f64 + 10.0);
    assert!(p.check().is_err());
}

#[test]
fn infeasible_and_invalid_problems_say_why() {
    let mut p = flat(1000.0, vec![candidate("DE", None, 4.0, 10.0, None)]);
    // Lower than the clearance: no span is possible.
    assert!(matches!(
        spot(&p, &default_budget()),
        Err(SpotError::Infeasible(_))
    ));
    p.candidates = vec![candidate("TAN", None, 20.0, 5.0, None)];
    assert!(matches!(
        spot(&p, &default_budget()),
        Err(SpotError::Invalid(_))
    ));
    p.candidates = vec![candidate("DE", None, 20.0, 10.0, None)];
    p.max_span = 2000.0;
    assert!(
        p.evaluate(&[(0.0, 0), (1000.0, 0)])
            .unwrap_err()
            .contains("clearance")
    );
}

/// The main route of the synthetic example spotted on its survey with its
/// structure types and example unit costs: a Y pylon (the only type that
/// turns 10°) at the angle point, dead-ends at the ends; the new line
/// resolves and solves, and its wires keep about the clearance over the
/// surface (the profile is the centreline's; the wires run 6 m aside).
#[test]
fn spots_the_synthetic_main_route() {
    use std::path::Path;
    let ex = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/synthetic-line");
    let line = ohl_line::Line::load(&ex.join("synthetic-line-typed.ohl.json")).unwrap();
    let terrain = ohl_terrain::Terrain::load(&ex.join("synthetic-survey.csv")).unwrap();
    let types = ohl_structures::StructureLibrary::load_dir(&ex.join("Structures")).unwrap();
    let insulators = ohl_structures::InsulatorLibrary::default();
    let cables = ohl_cables::Library::load(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"),
    )
    .unwrap();
    let cost = ohl_bom::CostData::load(&ex.join("unit-costs.ohlcost")).unwrap();
    let options = route::RouteOptions {
        route: "main".into(),
        cable: "acsr-drake-26-7".into(),
        horizontal_tension: 20_000.0,
        temperature: 80.0,
        weather: None,
        clearance: 7.0,
        step: 20.0,
        max_span: Some(450.0),
        min_span: 50.0,
        forbidden: Vec::new(),
        conductors: None,
        cases: Vec::new(),
        uplift: false,
        pinned: Vec::new(),
    };
    let mut rp = route::route_problem(
        &line,
        &terrain,
        &types,
        &insulators,
        &cables,
        &cost,
        &options,
    )
    .unwrap();
    assert_eq!(rp.problem.required.len(), 1);
    // Still air at 80 °C: the bare wire's weight at that temperature, as
    // before the design condition could be a weather case.
    let drake = cables.get("acsr-drake-26-7").unwrap();
    assert_eq!(
        rp.problem.weight,
        drake
            .weight_at(ohl_core::units::Temperature::from_celsius(80.0))
            .si()
    );
    assert!(rp.notes.iter().any(|n| n == route::ONE_CONDITION_NOTE));
    assert!((rp.problem.required[0].station - 640.0).abs() < 1e-6);
    // The one catenary for every span said, not on the safe side.
    assert!(
        rp.notes
            .iter()
            .any(|n| n.starts_with("NOT ON THE SAFE SIDE: one catenary of the given tension")),
        "{:?}",
        rp.notes
    );
    let r = spot(&rp.problem, &default_budget()).unwrap();
    let text = route::report(&rp, &r, &cost.currency);
    let at_angle = r
        .structures
        .iter()
        .find(|s| (s.station - 640.0).abs() < 1e-6)
        .unwrap();
    assert_eq!(
        rp.problem.candidates[at_angle.candidate].structure_type, "type-03",
        "{text}"
    );
    for end in [r.structures.first().unwrap(), r.structures.last().unwrap()] {
        assert!(rp.problem.candidates[end.candidate].dead_end, "{text}");
    }
    assert!(r.spans.iter().all(|s| s.clearance >= 7.0 - 1e-9), "{text}");

    let spotted = route::spotted_line(&line, &mut rp, &r, &types, &cables, &options).unwrap();
    assert_eq!(spotted.structures.len(), r.structures.len());
    // Strung to the design tension at the design temperature.
    assert_eq!(
        spotted.sections[0].stringing,
        ohl_line::Stringing::tension(20_000.0, 80.0)
    );
    assert!(!spotted.sections.is_empty());
    let resolved = spotted.resolve(&types, &insulators).unwrap();
    let hot =
        ohl_weather::WeatherCase::still("80 °C", ohl_core::units::Temperature::from_celsius(80.0));
    let mut lowest = f64::INFINITY;
    for shape in ohl_line::solve::solve_line(&resolved, &cables, &hot) {
        for span in shape.unwrap().spans {
            for p in span.points {
                if let Some(z) = terrain.height(p[0], p[1]) {
                    lowest = lowest.min(p[2] - z);
                }
            }
        }
    }
    assert!(lowest > 7.0 - 1.5, "{lowest}\n{text}");
}

/// The design condition as an iced weather case (decided 2026-12-06): the
/// catenary carries the wire's weight and its ice, the sections are strung
/// in still air at the case's temperature to the tension that gives the
/// design tension in the ice (said, not on the safe side), the saved line
/// solved in that case comes back to about the design tension; a design
/// temperature below 0 °C is taken, one below −50 °C refused.
#[test]
fn an_iced_design_condition_is_spotted_with_its_ice() {
    use ohl_core::units::{Density, Length, Temperature};
    use std::path::Path;
    let ex = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/synthetic-line");
    let line = ohl_line::Line::load(&ex.join("synthetic-line-typed.ohl.json")).unwrap();
    let terrain = ohl_terrain::Terrain::load(&ex.join("synthetic-survey.csv")).unwrap();
    let types = ohl_structures::StructureLibrary::load_dir(&ex.join("Structures")).unwrap();
    let insulators = ohl_structures::InsulatorLibrary::default();
    let cables = ohl_cables::Library::load(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"),
    )
    .unwrap();
    let cost = ohl_bom::CostData::load(&ex.join("unit-costs.ohlcost")).unwrap();
    let mut ice = ohl_weather::WeatherCase::still("glaze ice", Temperature::from_celsius(-5.0));
    ice.ice_thickness = Length::from_si(0.0127);
    ice.ice_density = Some(Density::from_kilograms_per_cubic_meter(913.0));
    let options = route::RouteOptions {
        route: "main".into(),
        cable: "acsr-drake-26-7".into(),
        horizontal_tension: 30_000.0,
        temperature: 80.0,
        weather: Some(ice.clone()),
        clearance: 7.0,
        step: 20.0,
        max_span: Some(450.0),
        min_span: 50.0,
        forbidden: Vec::new(),
        conductors: None,
        cases: Vec::new(),
        uplift: false,
        pinned: Vec::new(),
    };
    let problem = |o: &route::RouteOptions| {
        route::route_problem(&line, &terrain, &types, &insulators, &cables, &cost, o)
    };
    let mut rp = problem(&options).unwrap();
    let drake = cables.get("acsr-drake-26-7").unwrap();
    let bare = drake.weight_at(Temperature::from_celsius(-5.0)).si();
    let iced = ice.wire_load(drake.diameter, drake.weight_at(ice.temperature));
    assert_eq!(rp.problem.weight, iced.vertical.si());
    assert!(rp.problem.weight > 1.5 * bare, "{}", rp.problem.weight);
    assert!(
        rp.notes
            .iter()
            .any(|n| n.starts_with("design condition: weather case glaze ice")),
        "{:?}",
        rp.notes
    );
    let r = spot(&rp.problem, &default_budget()).unwrap();
    assert!(r.spans.iter().all(|s| s.clearance >= 7.0 - 1e-9));
    let spotted = route::spotted_line(&line, &mut rp, &r, &types, &cables, &options).unwrap();
    let ohl_line::Stringing::Tension {
        horizontal_tension,
        temperature,
        ..
    } = spotted.sections[0].stringing
    else {
        panic!("{:?}", spotted.sections[0].stringing)
    };
    assert_eq!(temperature, -5.0);
    assert!(
        horizontal_tension < 30_000.0 && horizontal_tension > 10_000.0,
        "{horizontal_tension}"
    );
    assert!(
        rp.notes
            .iter()
            .any(|n| n.starts_with("NOT ON THE SAFE SIDE: strung to")),
        "{:?}",
        rp.notes
    );
    // Solved as a line in the ice: about the design tension.
    let resolved = spotted.resolve(&types, &insulators).unwrap();
    for shape in ohl_line::solve::solve_line(&resolved, &cables, &ice) {
        for span in shape.unwrap().spans {
            let h = span.horizontal_tension;
            assert!((h - 30_000.0).abs() < 0.05 * 30_000.0, "{h}");
        }
    }
    // The temperatures taken: −50 to 250 °C.
    let at = |t: f64| route::RouteOptions {
        temperature: t,
        weather: None,
        ..options.clone()
    };
    assert!(problem(&at(-20.0)).is_ok());
    assert!(problem(&at(250.0)).is_ok());
    for t in [-60.0, 260.0] {
        let e = problem(&at(t)).unwrap_err();
        assert!(e.contains("give -50 to 250 °C"), "{e}");
    }
}

/// A case by its catenary parameters, the wire's vertical load 15 N/m,
/// no wind on the strings (with `vertical_parameter` above `parameter`
/// the wire is swung: `cos = parameter / vertical_parameter`).
fn case(name: &str, parameter: f64, vertical_parameter: f64) -> CheckCase {
    CheckCase {
        name: name.into(),
        parameter,
        vertical_parameter,
        vertical_load: 15.0,
        wind_pressure: 0.0,
    }
}

/// A case of horizontal tension `h` (N), vertical load `wv` and wind
/// `wh` on the wire (N/m) and wind pressure `pressure` (Pa).
fn wind_case(name: &str, h: f64, wv: f64, wh: f64, pressure: f64) -> CheckCase {
    CheckCase {
        name: name.into(),
        parameter: h / wv.hypot(wh),
        vertical_parameter: h / wv,
        vertical_load: wv,
        wind_pressure: pressure,
    }
}

/// Several conditions (decided 2026-12-06, roadmap O33): the case of the
/// smallest catenary parameter governs every span — the result is that of
/// the design condition with its parameter, and says the case; a case
/// that sags less changes nothing.
#[test]
fn the_case_of_the_largest_sag_governs_the_clearance() {
    let cands = vec![
        candidate("DE", None, 25.0, 30.0, None),
        candidate("TAN", None, 20.0, 10.0, None),
    ];
    let base = flat(2000.0, cands);
    let alone = spot(&base, &default_budget()).unwrap();
    assert_eq!(alone.clearance_condition, Condition::Design);
    assert!(!alone.uplift);
    // A case sagging less (a larger parameter): the same placement.
    let mut less = base.clone();
    less.cases = vec![case("cold", 2000.0, 2000.0)];
    let r = spot(&less, &default_budget()).unwrap();
    assert_eq!(stations(&r), stations(&alone));
    assert_eq!(r.clearance_condition, Condition::Design);
    // A case sagging more: as the design condition with its parameter.
    let mut more = base.clone();
    more.cases = vec![case("cold", 2000.0, 2000.0), case("hot", 900.0, 900.0)];
    let r = spot(&more, &default_budget()).unwrap();
    let mut as_design = base.clone();
    as_design.horizontal_tension = 900.0 * as_design.weight;
    let d = spot(&as_design, &default_budget()).unwrap();
    assert_eq!(stations(&r), stations(&d));
    assert_eq!(r.clearance_condition, Condition::Case(1));
    assert!(r.structures.len() > alone.structures.len());
    for (a, b) in r.spans.iter().zip(&d.spans) {
        assert!((a.clearance - b.clearance).abs() < 1e-9);
        assert!(a.clearance >= 5.0 - 1e-9);
    }
    // The wire's length and cost stay the design condition's.
    let placement: Vec<(f64, usize)> = r
        .structures
        .iter()
        .map(|p| (p.station, p.candidate))
        .collect();
    let design_only = base.evaluate(&placement).unwrap();
    assert_eq!(design_only.wire_cost, r.wire_cost);
    for (a, b) in r.spans.iter().zip(&design_only.spans) {
        assert_eq!(a.wire_length, b.wire_length);
    }
    // A case's parameters must be above 0.
    let mut bad = base.clone();
    bad.cases = vec![case("broken", 0.0, 1.0)];
    assert!(
        matches!(spot(&bad, &default_budget()), Err(SpotError::Invalid(m)) if m.contains("broken"))
    );
}

/// A smaller catenary parameter hangs lower everywhere between the same two
/// points, and its low point lies nearer the middle: what makes the case of
/// the smallest parameter govern the clearance and the largest the uplift.
#[test]
fn catenaries_are_ordered_by_their_parameter() {
    for (length, rise) in [(300.0, 0.0), (400.0, 60.0), (250.0, -90.0), (500.0, 150.0)] {
        let mut prev: Option<ohl_sagtension::SpanSolution> = None;
        for c in [300.0, 600.0, 1200.0, 2400.0] {
            let s = Problem::catenary(c, length, rise).unwrap();
            if let Some(p) = &prev {
                for k in 1..50 {
                    let x = Length::from_si(length * k as f64 / 50.0);
                    assert!(p.elevation(x).si() <= s.elevation(x).si() + 1e-9);
                }
                let mid = length / 2.0;
                assert!(
                    (p.low_point_x().si() - mid).abs() <= (s.low_point_x().si() - mid).abs() + 1e-9
                );
            }
            prev = Some(s);
        }
    }
}

/// Uplift (roadmap O33): a suspension structure in a hollow between two
/// hills is pulled up in a cold case (its weight span below 0); with the
/// check on it is not placed there, and the placement that has it is
/// refused by `evaluate`, saying so. Dead-ends are not checked.
#[test]
fn uplift_keeps_suspension_structures_out_of_hollows() {
    let mut p = flat(
        1200.0,
        vec![
            candidate("DE", None, 20.0, 50.0, None),
            candidate("TAN", None, 20.0, 10.0, None),
        ],
    );
    // Two hills at 300 and 900 m, a hollow at 600 m.
    p.ground = vec![
        [0.0, 100.0],
        [300.0, 160.0],
        [600.0, 80.0],
        [900.0, 160.0],
        [1200.0, 100.0],
    ];
    p.max_span = 400.0;
    p.step = 100.0;
    p.cases = vec![case("cold", 6000.0, 6000.0)];
    let placement = [(0.0, 0), (300.0, 1), (600.0, 1), (900.0, 1), (1200.0, 0)];
    let free = p.evaluate(&placement).unwrap();
    assert!(!free.uplift && free.structures[2].weight_smallest.0 < 0.0);
    p.uplift = true;
    let e = p.evaluate(&placement).unwrap_err();
    assert!(e.contains("600.0 m") && e.contains("pulled up"), "{e}");
    let r = spot(&p, &default_budget()).unwrap();
    assert!(r.uplift);
    for s in &r.structures {
        let up = s.weight_smallest.0;
        assert!(up >= -1e-9 || p.candidates[s.candidate].dead_end, "{r:?}");
    }
    // A dead-end may stand in the hollow, pulled up.
    let mut de = placement;
    de[2].1 = 0;
    let r = p.evaluate(&de).unwrap();
    assert!(r.structures[2].weight_smallest.0 < 0.0);
}

/// What a placement breaks is named with the digits that show it: a wind
/// span and a clearance less than a millimetre beyond theirs.
#[test]
fn a_limit_broken_by_little_never_reads_as_kept() {
    let of = |wind: f64, clearance: f64| {
        let mut p = flat(
            800.0,
            vec![
                candidate("DE", None, 20.0, 50.0, None),
                candidate("TAN", None, 20.0, 10.0, Some(limits(wind, 2000.0, None))),
            ],
        );
        p.clearance = clearance;
        p.evaluate(&[(0.0, 0), (400.0, 1), (800.0, 0)])
    };
    let found = of(400.0, 5.0).unwrap().spans[0].clearance;
    let e = of(399.9996, 5.0).unwrap_err();
    assert!(
        e.contains("wind span 400.0000 m over the 399.9996 m of TAN"),
        "{e}"
    );
    let e = of(400.0, found + 0.0004).unwrap_err();
    let said: Vec<f64> = (e.split("clearance ").nth(1).unwrap().split(' '))
        .filter_map(|w| w.parse().ok())
        .collect();
    assert!(said[0] < said[1], "{e}");
}

/// A suspension string of limit 45° (600 N, 0.15 m²) on a candidate.
fn swung(mut c: Candidate) -> Candidate {
    c.swings = vec![StringSwing::new(45.0, 600.0, 0.15)];
    c
}

/// The dynamic programme with a case of more sag, a cold case, a wind case
/// with the strings' swing limits and uplift against every placement, as
/// `matches_exhaustive_search_on_hilly_ground`.
#[test]
fn matches_exhaustive_search_with_cases_and_uplift() {
    for seed in 0..6u64 {
        let mut x = seed
            .wrapping_mul(2862933555777941757)
            .wrapping_add(3037000493);
        let mut rnd = || {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (x >> 33) as f64 / (1u64 << 31) as f64
        };
        let ground: Vec<[f64; 2]> = (0..=24)
            .map(|k| [k as f64 * 25.0, 100.0 + 25.0 * rnd()])
            .collect();
        let p = Problem {
            ground,
            required: Vec::new(),
            forbidden: Vec::new(),
            candidates: vec![
                candidate("DE", None, 20.0, 10.0, None),
                swung(candidate(
                    "TAN",
                    None,
                    18.0,
                    4.0,
                    Some(limits(260.0, 380.0, None)),
                )),
                swung(candidate(
                    "TAN",
                    Some("+5"),
                    23.0,
                    5.5,
                    Some(limits(250.0, 360.0, None)),
                )),
            ],
            step: 75.0,
            max_span: 320.0,
            min_span: 0.0,
            clearance: 6.0,
            horizontal_tension: 18_000.0,
            weight: 15.0,
            design_cos: 1.0,
            wind_pressure: 0.0,
            cases: vec![
                case("hot", 1000.0, 1000.0),
                case("cold", 4000.0, 4000.0),
                wind_case("wind", 15_000.0, 15.0, 9.0, 600.0),
            ],
            uplift: true,
            obstacles: Default::default(),
            span_cost: 1.0,
            wire_cost_per_m: 0.001,
        };
        let inner: Vec<f64> = (1..8).map(|k| k as f64 * 75.0).collect();
        let mut best: Option<f64> = None;
        for code in 0..4usize.pow(7) {
            let mut placement = vec![(0.0, 0)];
            let mut c = code;
            for &s in &inner {
                if c % 4 > 0 {
                    placement.push((s, c % 4 - 1));
                }
                c /= 4;
            }
            placement.push((600.0, 0));
            if let Ok(r) = p.evaluate(&placement) {
                best = Some(best.map_or(r.total, |b: f64| b.min(r.total)));
            }
        }
        match (spot(&p, &default_budget()), best) {
            (Ok(r), Some(b)) => assert!(
                (r.total - b).abs() < 1e-9,
                "seed {seed}: {} vs {b}",
                r.total
            ),
            (Err(SpotError::Infeasible(_)), None) => {}
            (r, b) => panic!("seed {seed}: {r:?} vs {b:?}"),
        }
    }
}

type Example = (
    ohl_line::Line,
    ohl_terrain::Terrain,
    ohl_structures::StructureLibrary,
    ohl_structures::InsulatorLibrary,
    ohl_cables::Library,
    ohl_bom::CostData,
);

fn synthetic_example() -> Example {
    use std::path::Path;
    let ex = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/synthetic-line");
    (
        ohl_line::Line::load(&ex.join("synthetic-line-typed.ohl.json")).unwrap(),
        ohl_terrain::Terrain::load(&ex.join("synthetic-survey.csv")).unwrap(),
        ohl_structures::StructureLibrary::load_dir(&ex.join("Structures")).unwrap(),
        ohl_structures::InsulatorLibrary::default(),
        ohl_cables::Library::load(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"),
        )
        .unwrap(),
        ohl_bom::CostData::load(&ex.join("unit-costs.ohlcost")).unwrap(),
    )
}

/// The synthetic main route with an iced, a cold and a hotter case besides
/// the design condition (still air at 80 °C), uplift checked: each case's
/// tension is the one the proposal's own spans give, the proposal keeps the
/// clearance in every condition with them (checked again here), the notes
/// say the cases and the rounds; and the saved line, solved in the ice,
/// keeps about the clearance over the surface (its wires run 6 m aside).
#[test]
fn several_weather_cases_on_the_synthetic_route() {
    use ohl_core::units::{Density, Temperature};
    let (line, terrain, types, insulators, cables, cost) = synthetic_example();
    let mut ice = ohl_weather::WeatherCase::still("glaze ice", Temperature::from_celsius(-5.0));
    ice.ice_thickness = Length::from_si(0.02);
    ice.ice_density = Some(Density::from_kilograms_per_cubic_meter(913.0));
    let cold = ohl_weather::WeatherCase::still("cold", Temperature::from_celsius(-20.0));
    let hot = ohl_weather::WeatherCase::still("hot", Temperature::from_celsius(120.0));
    let options = route::RouteOptions {
        route: "main".into(),
        cable: "acsr-drake-26-7".into(),
        horizontal_tension: 20_000.0,
        temperature: 80.0,
        weather: None,
        cases: vec![ice.clone(), cold, hot.clone()],
        uplift: true,
        clearance: 7.0,
        step: 20.0,
        max_span: Some(450.0),
        min_span: 50.0,
        forbidden: Vec::new(),
        conductors: None,
        pinned: Vec::new(),
    };
    let mut rp = route::route_problem(
        &line,
        &terrain,
        &types,
        &insulators,
        &cables,
        &cost,
        &options,
    )
    .unwrap();
    assert_eq!(
        rp.condition_names,
        ["still air at 80 °C", "glaze ice", "cold", "hot"]
    );
    let run = route::spot_route(
        &mut rp,
        &cables,
        &options,
        std::time::Duration::from_secs(300),
        None,
    )
    .unwrap();
    assert!(run.kept && run.rounds >= 1 && run.rounds <= route::MAX_ROUNDS);
    let r = &run.result;
    let text = route::report(&rp, r, &cost.currency);
    // 120 °C sags most here (20 mm of ice at -5 °C less than 80 °C), the
    // cold case lifts most.
    assert_eq!(rp.condition_name(r.clearance_condition), "hot", "{text}");
    let least = r
        .structures
        .iter()
        .filter(|p| !rp.problem.candidates[p.candidate].dead_end)
        .min_by(|a, b| a.weight_smallest.0.total_cmp(&b.weight_smallest.0))
        .unwrap();
    assert_eq!(rp.condition_name(least.weight_smallest.1), "cold", "{text}");
    assert!(text.contains("uplift checked in every condition"), "{text}");
    // The report of what governed: every limit kept with the proposal's
    // own tensions, each in its condition; the spans' ground in the hot
    // case.
    assert!(text.contains("structure governed by"), "{text}");
    let g = governed::governed(&rp.problem, r);
    for u in g.structures.iter().chain(&g.spans).flatten() {
        assert!(u.share <= 1.0 + 1e-9, "{u:?}");
    }
    for uses in &g.spans {
        let ground = &uses[0];
        assert_eq!(ground.limit, governed::Limit::Ground);
        assert_eq!(rp.condition_name(ground.condition.unwrap()), "hot");
    }
    report_rows_are_whole(&rp, r);
    let placement: Vec<(f64, usize)> = r
        .structures
        .iter()
        .map(|p| (p.station, p.candidate))
        .collect();
    // The cases are those of the proposal's own spans: checked again.
    let spotted = route::spotted_line(&line, &mut rp, r, &types, &cables, &options).unwrap();
    rp.problem.evaluate(&placement).unwrap();
    assert!(
        rp.notes
            .iter()
            .any(|n| n.contains("kept in the design condition and in glaze ice, cold, hot"))
    );
    assert!(rp.notes.iter().any(|n| n.starts_with("uplift checked")));
    // Uplift is checked in the conditions chosen only: said NOT ON THE SAFE SIDE.
    assert!(rp.notes.iter().any(|n| n == route::UPLIFT_CONDITIONS_NOTE));
    assert!(rp.notes.iter().any(|n| n.contains("spotting round(s)")));
    assert!(!rp.notes.iter().any(|n| n == route::ONE_CONDITION_NOTE));
    let resolved = spotted.resolve(&types, &insulators).unwrap();
    let mut lowest = f64::INFINITY;
    for case in [&ice, &hot] {
        for shape in ohl_line::solve::solve_line(&resolved, &cables, case) {
            for span in shape.unwrap().spans {
                for p in span.points {
                    if let Some(z) = terrain.height(p[0], p[1]) {
                        lowest = lowest.min(p[2] - z);
                    }
                }
            }
        }
    }
    assert!(lowest > 7.0 - 1.5, "{lowest}\n{text}");
    // Without the cases the same run gives one round, the old proposal.
    let one = route::RouteOptions {
        cases: Vec::new(),
        uplift: false,
        ..options.clone()
    };
    let mut rp1 =
        route::route_problem(&line, &terrain, &types, &insulators, &cables, &cost, &one).unwrap();
    assert!(rp1.problem.cases.is_empty());
    let run1 = route::spot_route(
        &mut rp1,
        &cables,
        &one,
        std::time::Duration::from_secs(300),
        None,
    )
    .unwrap();
    assert_eq!(run1.rounds, 1);
    assert_eq!(
        run1.result.structures,
        spot(&rp1.problem, &default_budget()).unwrap().structures
    );
}

/// Obstacles in plan (roadmap O33 part 2) on the synthetic main route: the
/// survey's coded road (a vehicle 4.5 m above it, class 11 with the role
/// "road") is a target of a point rule on that role, read by the rule
/// file as the clearance checks read it; the proposal keeps the rule's
/// distance above it (checked again here by sampling), the results say
/// the least margin, and a rule of no condition of the run is said NOT ON
/// THE SAFE SIDE.
#[test]
fn coded_survey_objects_are_kept_by_the_spans() {
    use std::path::Path;
    let (line, _, types, insulators, cables, cost) = synthetic_example();
    let ex = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/synthetic-line");
    let scheme = ohl_lidar::ClassScheme::load(&ex.join("survey-codes.ohlc")).unwrap();
    let text = std::fs::read_to_string(ex.join("synthetic-survey.csv")).unwrap();
    let points = ohl_terrain::read_points(&text).unwrap();
    let split = ohl_lidar::survey::split(&points, &scheme, "ground");
    let terrain = ohl_terrain::Terrain::from_points(&split.ground, None).unwrap();
    let found: Vec<([f64; 3], u8)> = split.targets.iter().map(|t| (t.xyz, t.class)).collect();
    assert!(!found.is_empty());
    let rules = ohl_clearance::RuleSet::parse(
        r#"
format = "ohl-clearance-rules"
version = 1
name = "spotting test"

[[rule]]
name = "Road"
target = "points"
roles = ["road"]
vertical = "9 m"

[[rule]]
name = "Iced vegetation"
target = "points"
roles = ["vegetation"]
radial = "4 m"
cases = ["glaze ice"]
"#,
    )
    .unwrap();
    let options = route::RouteOptions {
        route: line.alignment_views()[0].id.clone(),
        cable: line.sections[0].cable.clone(),
        horizontal_tension: 20_000.0,
        temperature: 80.0,
        weather: None,
        cases: Vec::new(),
        uplift: true,
        clearance: 7.0,
        step: 10.0,
        max_span: None,
        min_span: 0.0,
        forbidden: Vec::new(),
        conductors: None,
        pinned: Vec::new(),
    };
    let limit = Duration::from_secs(60);
    let mut rp = route::route_problem(
        &line,
        &terrain,
        &types,
        &insulators,
        &cables,
        &cost,
        &options,
    )
    .unwrap();
    let plain = route::spot_route(&mut rp.clone(), &cables, &options, limit, None)
        .unwrap()
        .result;
    let width = targets::read_width(&rp, &rules.rules, None);
    targets::add_obstacles(
        &mut rp,
        &targets::ObstacleSource {
            rules: &rules.rules,
            scheme: &scheme,
            voltage_kv: None,
            read_width: width,
        },
        |take| {
            found.iter().for_each(|(p, class)| take(*p, *class));
            Ok(Vec::new())
        },
    )
    .unwrap();
    assert_eq!(rp.problem.obstacles.rules.len(), 1, "{:?}", rp.notes);
    assert!(
        rp.notes
            .iter()
            .any(|n| n.starts_with("NOT ON THE SAFE SIDE: point rule \"Iced vegetation\"")),
        "{:?}",
        rp.notes
    );
    let o = rp.problem.obstacles.clone();
    assert!(!o.targets.is_empty() && o.targets.iter().all(|t| t.offset <= width));
    let run = route::spot_route(&mut rp, &cables, &options, limit, None).unwrap();
    let r = &run.result;
    assert!(r.obstacle_requirements.0 > 0, "{r:?}");
    let summary = route::conditions_summary(&rp, r);
    assert!(
        summary
            .iter()
            .any(|l| l.starts_with("least margin to an obstacle")),
        "{summary:?}"
    );
    // Every road target on the line keeps 9 m to the wire, sampled.
    let wire = |k: usize, s: f64| {
        let (a, b) = (&r.structures[k], &r.structures[k + 1]);
        let za = a.ground + rp.problem.candidates[a.candidate].height;
        let zb = b.ground + rp.problem.candidates[b.candidate].height;
        let sol = Problem::catenary(
            rp.problem.horizontal_tension / rp.problem.weight,
            b.station - a.station,
            zb - za,
        )
        .unwrap();
        za + sol.elevation(Length::from_si(s - a.station)).si()
    };
    let mut checked = 0;
    for t in o.targets.iter().filter(|t| t.offset <= o.half_width) {
        let k = r
            .structures
            .windows(2)
            .position(|w| w[0].station <= t.station && t.station <= w[1].station)
            .unwrap();
        assert!(wire(k, t.station) - t.z >= 9.0 - 1e-6, "{t:?}");
        checked += 1;
    }
    assert!(checked > 0);
    // The road needs more than the ground clearance: never cheaper.
    assert!(
        r.total >= plain.total - 1e-9,
        "{} vs {}",
        r.total,
        plain.total
    );
    // The report of what governed: a span governed by the road's rule,
    // in the design condition (the route's first case: uplift is
    // checked); every limit kept.
    let g = governed::governed(&rp.problem, r);
    let road = g
        .spans
        .iter()
        .filter_map(|u| governed::most(u))
        .find(|u| matches!(u.limit, governed::Limit::Obstacle(_)))
        .expect("a span governed by the road");
    assert_eq!(
        rp.condition_name(road.condition.unwrap()),
        "still air at 80 °C"
    );
    assert!(road.share <= 1.0 + 1e-9 && road.share > 0.9, "{road:?}");
    for u in g.structures.iter().chain(&g.spans).flatten() {
        assert!(u.share <= 1.0 + 1e-9, "{u:?}");
    }
    let text = route::report(&rp, r, &cost.currency);
    assert!(text.contains("rule Road "), "{text}");
    report_rows_are_whole(&rp, r);
}

/// The CSV report of `r`: every row as many fields as the header, one row
/// per structure and span, then the summary and every note.
fn report_rows_are_whole(rp: &route::RouteProblem, r: &Spotting) {
    let csv = governed::report_csv(rp, r);
    let fields = |line: &str| {
        let (mut n, mut quoted) = (1, false);
        for ch in line.chars() {
            match ch {
                '"' => quoted = !quoted,
                ',' if !quoted => n += 1,
                _ => {}
            }
        }
        n
    };
    let mut lines = csv.lines();
    let width = fields(lines.next().unwrap());
    assert_eq!(width, 34);
    let rows: Vec<&str> = lines.collect();
    let kind = |k: &str| rows.iter().filter(|l| l.starts_with(k)).count();
    assert_eq!(kind("structure,"), r.structures.len());
    assert_eq!(kind("span,"), r.spans.len());
    assert_eq!(kind("note,"), rp.notes.len());
    assert_eq!(kind("summary,"), route::conditions_summary(rp, r).len());
    for l in rows
        .iter()
        .filter(|l| l.starts_with("structure,") || l.starts_with("span,"))
    {
        assert_eq!(fields(l), width, "{l}");
    }
}

/// The types' allowable weight spans in every condition (roadmap O33 part
/// 2, question c): on a hilltop the weight span is largest in the tight
/// cold case (2 404 m here against 1 605 m in the design condition), so a
/// limit of 2 000 m kept in the design condition is broken there; the
/// proposal keeps it in both.
#[test]
fn allowable_weight_spans_are_kept_in_every_condition() {
    let mut p = flat(
        1200.0,
        vec![
            candidate("DE", None, 20.0, 50.0, None),
            candidate("TAN", None, 20.0, 10.0, Some(limits(1000.0, 2000.0, None))),
        ],
    );
    p.ground = vec![[0.0, 100.0], [600.0, 160.0], [1200.0, 100.0]];
    p.horizontal_tension = 75_000.0;
    p.step = 100.0;
    let placement = [(0.0, 0), (600.0, 1), (1200.0, 0)];
    let design = p.evaluate(&placement).unwrap();
    let w = design.structures[1].weight_span;
    assert!((w - 1604.9).abs() < 0.5, "{w}");
    p.cases = vec![case("cold", 9000.0, 9000.0)];
    let e = p.evaluate(&placement).unwrap_err();
    assert!(
        e.contains("600.0 m") && e.contains("in cold over the 2000.0 m"),
        "{e}"
    );
    let r = spot(&p, &default_budget()).unwrap();
    for s in &r.structures {
        assert!(s.weight_largest.0 <= 2000.0 + 1e-9, "{r:?}");
        assert!(s.weight_largest.0 >= s.weight_span - 1e-9);
    }
    assert_ne!(stations(&r), [0.0, 600.0, 1200.0]);
}

/// The strings' swing limits in a wind case (roadmap O33 part 2): a
/// suspension structure in a hollow carries little weight against the
/// wind on its spans and swings beyond its 45°; on flat ground it does
/// not. The proposal keeps every swing within the limit, and says the
/// largest.
#[test]
fn string_swing_limits_are_kept_in_the_wind() {
    let mut p = flat(
        1200.0,
        vec![
            candidate("DE", None, 20.0, 50.0, None),
            swung(candidate("TAN", None, 20.0, 10.0, None)),
        ],
    );
    p.ground = vec![
        [0.0, 100.0],
        [300.0, 160.0],
        [600.0, 140.0],
        [900.0, 160.0],
        [1200.0, 100.0],
    ];
    p.step = 100.0;
    p.max_span = 400.0;
    let placement = [(0.0, 0), (300.0, 1), (600.0, 1), (900.0, 1), (1200.0, 0)];
    // Still air on a straight line: no swing.
    let still = p.evaluate(&placement).unwrap();
    assert!(still.structures[2].swing.unwrap().angle_deg.abs() < 1e-9);
    p.cases = vec![wind_case("wind", 21_000.0, 15.0, 12.0, 700.0)];
    let e = p.evaluate(&placement).unwrap_err();
    assert!(
        e.contains("600.0 m") && e.contains("in wind, over its 45.0°"),
        "{e}"
    );
    let r = spot(&p, &default_budget()).unwrap();
    for s in &r.structures {
        if let Some(sw) = s.swing {
            assert!(sw.angle_deg <= 45.0 + 1e-9, "{r:?}");
            assert_eq!(sw.condition, Condition::Case(0));
        }
    }
    // On flat ground the same wind keeps every string within 45°.
    let mut level = p.clone();
    level.ground = vec![[0.0, 100.0], [1200.0, 100.0]];
    let r = level
        .evaluate(&[(0.0, 0), (300.0, 1), (600.0, 1), (900.0, 1), (1200.0, 0)])
        .unwrap();
    let sw = r.structures[2].swing.unwrap();
    // tan ψ = (12·300 + 0.5·700·0.15) / (15·g + 300), g the weight span.
    let g = r.structures[2].weight_largest.0;
    let expected = (12.0_f64 * 300.0 + 52.5)
        .atan2(15.0 * g + 300.0)
        .to_degrees();
    assert!((sw.angle_deg - expected).abs() < 1e-9, "{sw:?} {expected}");
}

/// The synthetic main route with swing limits on the suspension type's
/// strings and a wind case: the candidate takes them from its type, the
/// proposal keeps them (checked again with its own spans' tensions), the
/// results say the largest swing and the notes say the swing is checked
/// across the line only; a type's strings without a limit are said.
#[test]
fn string_swings_from_the_types_on_the_synthetic_route() {
    use ohl_core::units::{Angle, Stress, Temperature};
    let (line, terrain, types, insulators, cables, cost) = synthetic_example();
    let mut limited = ohl_structures::StructureLibrary::default();
    for t in types.iter() {
        let mut t = t.clone();
        if t.id == "type-03" {
            for st in t.strings.iter_mut().filter(|x| !x.strain) {
                st.max_swing_across = Some(Angle::from_degrees(66.0));
                st.wind_area = Some(ohl_core::units::Area::from_si(0.3));
            }
        }
        let path = types.path(&t.id).unwrap().to_path_buf();
        limited.insert(&path, t).unwrap();
    }
    let (swings, unlimited) =
        route::string_swings(limited.get("type-03").unwrap(), None, &insulators).unwrap();
    assert_eq!(unlimited, 0);
    assert_eq!(swings, vec![StringSwing::new(66.0, 900.0, 0.3)]);
    let mut wind = ohl_weather::WeatherCase::still("wind", Temperature::from_celsius(10.0));
    wind.wind_pressure = Stress::from_si(400.0);
    let options = route::RouteOptions {
        route: "main".into(),
        cable: "acsr-drake-26-7".into(),
        horizontal_tension: 20_000.0,
        temperature: 80.0,
        weather: None,
        cases: vec![wind],
        uplift: true,
        clearance: 7.0,
        step: 20.0,
        max_span: Some(450.0),
        min_span: 50.0,
        forbidden: Vec::new(),
        conductors: None,
        pinned: Vec::new(),
    };
    let mut rp = route::route_problem(
        &line,
        &terrain,
        &limited,
        &insulators,
        &cables,
        &cost,
        &options,
    )
    .unwrap();
    assert!(rp.problem.candidates.iter().any(|c| !c.swings.is_empty()));
    assert!(rp.notes.iter().any(|n| n == route::SWING_NOTE));
    assert!(rp.notes.iter().any(|n| n == route::SPANS_NOTE));
    let run = route::spot_route(
        &mut rp,
        &cables,
        &options,
        std::time::Duration::from_secs(300),
        None,
    )
    .unwrap();
    assert!(run.kept);
    let r = &run.result;
    let placement: Vec<(f64, usize)> = r
        .structures
        .iter()
        .map(|p| (p.station, p.candidate))
        .collect();
    rp.problem.evaluate(&placement).unwrap();
    for s in &r.structures {
        if let Some(sw) = s.swing {
            assert!(sw.angle_deg <= 66.0 + 1e-9);
        }
    }
    // The limit is met somewhere (the angle point at 640 m: 64.9° without
    // it), not far from the largest.
    let largest = r
        .structures
        .iter()
        .filter_map(|s| s.swing)
        .map(|s| s.angle_deg)
        .fold(0.0, f64::max);
    assert!(largest > 55.0, "{largest}");
    let text = route::report(&rp, r, &cost.currency);
    assert!(
        text.contains("string swing across the line checked"),
        "{text}"
    );
    // Without the limits the type's strings are said not checked.
    let rp0 = route::route_problem(
        &line,
        &terrain,
        &types,
        &insulators,
        &cables,
        &cost,
        &options,
    )
    .unwrap();
    assert!(
        rp0.notes
            .iter()
            .any(|n| n.starts_with("type-03: 2 suspension string(s) without a swing limit")),
        "{:?}",
        rp0.notes
    );
}

/// Structures the user pins (roadmap O33 part 2): a pinned station gets a
/// structure, of the type pinned when one is given (at an extra cost
/// against the free optimum); a placement without it, or with another
/// type there, is refused; two pins at one station are refused.
#[test]
fn pinned_structures_are_kept() {
    let mut p = flat(
        2000.0,
        vec![
            candidate("DE", None, 20.0, 10.0, None),
            candidate("TAN", None, 20.0, 4.0, None),
            candidate("TAN2", None, 21.0, 6.0, None),
        ],
    );
    let free = spot(&p, &default_budget()).unwrap();
    assert!(!stations(&free).contains(&650.0));
    p.required = vec![RequiredPoint {
        station: 650.0,
        angle_deg: 0.0,
        only: vec![2],
        pinned: true,
    }];
    let r = spot(&p, &default_budget()).unwrap();
    let at = r.structures.iter().find(|s| s.station == 650.0).unwrap();
    assert_eq!(at.candidate, 2);
    assert!(r.total >= free.total - 1e-9);
    let placement: Vec<(f64, usize)> = r
        .structures
        .iter()
        .map(|s| (s.station, s.candidate))
        .collect();
    p.evaluate(&placement).unwrap();
    let mut other = placement.clone();
    let k = other.iter().position(|x| x.0 == 650.0).unwrap();
    other[k].1 = 1;
    let e = p.evaluate(&other).unwrap_err();
    assert!(e.contains("not the type pinned there"), "{e}");
    let without: Vec<(f64, usize)> = placement.iter().copied().filter(|x| x.0 != 650.0).collect();
    assert!(p.evaluate(&without).is_err());
    p.required.push(p.required[0].clone());
    assert!(matches!(
        spot(&p, &default_budget()),
        Err(SpotError::Invalid(_))
    ));
}

/// Pins on the synthetic main route: one with a type between the
/// alignment points, one without a type at the alignment point (it keeps
/// the point's angle); a pin outside the route or of a type that is no
/// candidate is refused with its station.
#[test]
fn pins_on_the_synthetic_route() {
    let (line, terrain, types, insulators, cables, cost) = synthetic_example();
    let mut options = route::RouteOptions {
        route: "main".into(),
        cable: "acsr-drake-26-7".into(),
        horizontal_tension: 20_000.0,
        temperature: 80.0,
        weather: None,
        cases: Vec::new(),
        uplift: true,
        clearance: 7.0,
        step: 10.0,
        max_span: Some(450.0),
        min_span: 0.0,
        forbidden: Vec::new(),
        conductors: None,
        pinned: Vec::new(),
    };
    let rp = route::route_problem(
        &line,
        &terrain,
        &types,
        &insulators,
        &cables,
        &cost,
        &options,
    )
    .unwrap();
    let angle = rp.problem.required[0].clone();
    options.pinned = vec![
        route::Pin {
            station: 200.0,
            structure_type: Some("type-03".into()),
        },
        route::Pin {
            station: angle.station,
            structure_type: None,
        },
    ];
    let mut rp = route::route_problem(
        &line,
        &terrain,
        &types,
        &insulators,
        &cables,
        &cost,
        &options,
    )
    .unwrap();
    assert_eq!(rp.problem.required.len(), 2);
    assert_eq!(rp.problem.required[1].angle_deg, angle.angle_deg);
    assert!(rp.problem.required.iter().all(|r| r.pinned));
    assert!(
        rp.notes
            .iter()
            .any(|n| n.starts_with("structures pinned and kept"))
    );
    let run = route::spot_route(
        &mut rp,
        &cables,
        &options,
        std::time::Duration::from_secs(300),
        None,
    )
    .unwrap();
    let at = run
        .result
        .structures
        .iter()
        .find(|s| (s.station - 200.0).abs() < 1e-6)
        .unwrap();
    assert_eq!(
        rp.problem.candidates[at.candidate].structure_type,
        "type-03"
    );
    options.pinned[0].station = 5000.0;
    let e = route::route_problem(
        &line,
        &terrain,
        &types,
        &insulators,
        &cables,
        &cost,
        &options,
    )
    .unwrap_err();
    assert!(e.contains("inside the route only"), "{e}");
    options.pinned[0] = route::Pin {
        station: 200.0,
        structure_type: Some("no-such-type".into()),
    };
    let e = route::route_problem(
        &line,
        &terrain,
        &types,
        &insulators,
        &cables,
        &cost,
        &options,
    )
    .unwrap_err();
    assert!(
        e.contains("200.0 m: type no-such-type is no candidate"),
        "{e}"
    );
}

/// The size of a round (roadmap O33 part 2, the time before Run) is what
/// the run computes: its stations and states, the stations within reach as
/// the run filters them, the span checks counted by hand; the progress
/// ends at its total, and the sampled time of a round is above 0.
#[test]
fn the_size_is_what_the_run_computes() {
    use std::sync::atomic::Ordering::Relaxed;
    let mut cases = long_route();
    cases.cases = vec![case("hot", 1400.0, 1400.0)];
    cases.uplift = true;
    let flat_one = flat(
        2000.0,
        vec![
            candidate("DE", None, 20.0, 10.0, None),
            candidate("TAN", None, 20.0, 5.0, None),
        ],
    );
    for p in [long_route(), cases, flat_one] {
        let size = p.size().unwrap();
        let progress = Progress::default();
        let r = spot_with(&p, &default_budget(), Some(&progress)).unwrap();
        assert_eq!((size.stations, size.states), (r.stations, r.states));
        assert_eq!(progress.done.load(Relaxed), r.states);
        assert_eq!(progress.total.load(Relaxed), r.states);
        // The round is the route's to say.
        assert_eq!(progress.round.load(Relaxed), 0);
        let st = p.stations().unwrap();
        let reach = p.reach(&st);
        let mut first = 0;
        let mut span_checks = 0u64;
        for j in 0..st.len() {
            let from = first;
            if st[j].required {
                first = j;
            }
            let preds: Vec<usize> = (from..j)
                .filter(|&i| {
                    let l = st[j].s - st[i].s;
                    l <= p.max_span + 1e-9 && l >= p.min_span - 1e-9
                })
                .collect();
            assert_eq!(preds, reach[j].clone().collect::<Vec<_>>(), "station {j}");
            let behind: usize = preds.iter().map(|&i| st[i].allowed.len()).sum();
            span_checks += (st[j].allowed.len() * behind) as u64;
        }
        assert_eq!(size.span_checks, span_checks);
        let t = p
            .round_seconds(200, Duration::from_millis(200))
            .unwrap()
            .unwrap();
        assert!(t > 0.0 && t.is_finite(), "{t}");
    }
}

/// The rounds are said as they go: on the example's route with a cold
/// case, the round under way ends at the rounds taken and its states done
/// at its total, every round the size's states.
#[test]
fn the_rounds_are_said_as_they_go() {
    use std::sync::atomic::Ordering::Relaxed;
    let (line, terrain, types, insulators, cables, cost) = synthetic_example();
    let cold =
        ohl_weather::WeatherCase::still("cold", ohl_core::units::Temperature::from_celsius(-20.0));
    let options = route::RouteOptions {
        route: "main".into(),
        cable: "acsr-drake-26-7".into(),
        horizontal_tension: 20_000.0,
        temperature: 80.0,
        weather: None,
        cases: vec![cold],
        uplift: true,
        clearance: 7.0,
        step: 20.0,
        max_span: Some(450.0),
        min_span: 50.0,
        forbidden: Vec::new(),
        conductors: None,
        pinned: Vec::new(),
    };
    let mut rp = route::route_problem(
        &line,
        &terrain,
        &types,
        &insulators,
        &cables,
        &cost,
        &options,
    )
    .unwrap();
    let size = rp.problem.size().unwrap();
    let progress = Progress::default();
    let run = route::spot_route_with(
        &mut rp,
        &cables,
        &options,
        Duration::from_secs(300),
        None,
        Some(&progress),
    )
    .unwrap();
    assert!(run.rounds >= 1);
    assert_eq!(progress.round.load(Relaxed), run.rounds);
    assert_eq!(progress.total.load(Relaxed), size.states);
    assert_eq!(progress.done.load(Relaxed), size.states);
    assert_eq!(run.result.states, size.states * run.rounds as u64);
}

/// The time of a round sampled before the run against the run, on the
/// 5 km route (release build, a quiet machine; ignored: a timing).
#[test]
#[ignore]
fn the_time_before_run_against_the_run() {
    let mut cases = long_route();
    cases.cases = vec![
        case("hot", 1400.0, 1400.0),
        wind_case("cold", 25_000.0 * 1.3, 16.0, 6.0, 500.0),
    ];
    cases.uplift = true;
    let mut fine = long_route();
    fine.step = 5.0;
    for (name, p) in [
        ("5 km at 20 m, one condition", long_route()),
        ("5 km at 20 m, three conditions", cases),
        ("5 km at 5 m, one condition", fine),
    ] {
        let size = p.size().unwrap();
        let t0 = std::time::Instant::now();
        let sampled = p
            .round_seconds(1000, Duration::from_millis(30))
            .unwrap()
            .unwrap();
        let took = t0.elapsed();
        let r = spot(&p, &default_budget()).unwrap();
        eprintln!(
            "{name}: {} stations, {} states, {} span checks; sampled {:.3} s in {:.1} ms; run \
             {:.3} s ({:.2}×)",
            size.stations,
            size.states,
            size.span_checks,
            sampled,
            took.as_secs_f64() * 1e3,
            r.elapsed.as_secs_f64(),
            sampled / r.elapsed.as_secs_f64()
        );
    }
}
