// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the jumpers cost a clearance run on a line whose routes carry
//! parameters of their own: an invented line of `ROUTES` routes side by side
//! (default 20; each `SPANS` spans of 300 m, 24, three phases, a tension
//! tower every four spans with a jumper per phase), its routes under 1, 5 and
//! 20 parameter sets. Ignored by default; run with
//! `cargo test --profile bench-fast -p ohl-clearance --test route_jumper_speed
//! -- --ignored --nocapture`.

use std::fmt::Write;
use std::sync::atomic::AtomicUsize;
use std::time::{Duration, Instant};

use ohl_clearance::positions::{PositionOptions, solve_positions};
use ohl_clearance::rules::{Requirement, WindSteps};
use ohl_clearance::zone::{
    Measure, Solved, Zone, ZoneRule, ZoneTargets, arc_cases, check_zones, solve_states,
    wind_states, zone_arcs,
};
use ohl_core::budget::Budget;
use ohl_core::units::{Stress, Temperature};
use ohl_line::Line;
use ohl_line::jumper::WindPath;
use ohl_loads::jumper_sets::Drawn;
use ohl_terrain::Terrain;
use ohl_weather::WeatherCase;

const SPAN: f64 = 300.0;
const PER_SECTION: usize = 4;

fn env(name: &str, or: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(or)
}

/// The invented line: its routes along x, 200 m apart, over level ground.
fn routes_side_by_side(routes: usize, spans: usize) -> Line {
    let (mut structures, mut sections, mut jumpers) = (Vec::new(), Vec::new(), Vec::new());
    for r in 0..routes {
        for i in 0..=spans {
            let (x, y0) = (i as f64 * SPAN, r as f64 * 200.0);
            let dead = i % PER_SECTION == 0 || i == spans;
            let (mut points, mut strings, mut wires) = (Vec::new(), Vec::new(), Vec::new());
            for k in 1..=3 {
                let y = y0 + 6.0 * (f64::from(k) - 2.0);
                points.push(format!(
                    r#"{{"label": "A{k}", "position": [{x}, {y}, 30.0]}}"#
                ));
                if !dead {
                    strings.push(format!(
                        r#"{{"label": "S{k}", "top": "A{k}", "wire": "W{k}", "length": 3.5, "weight": 900.0}}"#
                    ));
                    wires.push(format!(
                        r#"{{"label": "W{k}", "position": [{x}, {y}, 26.5], "set": {k}}}"#
                    ));
                    continue;
                }
                // The section ending here on set k, the one starting on 10 + k.
                for (set, dir, dx, on) in [(k, 180.0, -5.0, i > 0), (10 + k, 0.0, 5.0, i < spans)] {
                    if on {
                        strings.push(format!(
                            r#"{{"label": "S{set}", "top": "A{k}", "wire": "W{set}", "length": 5.024937810560445, "angle_deg": 84.28940686250036, "direction_deg": {dir}}}"#
                        ));
                        wires.push(format!(
                            r#"{{"label": "W{set}", "position": [{}, {y}, 29.5], "set": {set}}}"#,
                            x + dx
                        ));
                    }
                }
                if i > 0 && i < spans {
                    jumpers.push(format!(
                        r#"{{"id": "J{r}-{i}-{k}", "cable": "acsr-drake-26-7", "from": {{"structure": "T{r}-{i}", "set": {k}}}, "to": {{"structure": "T{r}-{i}", "set": {}}}, "sag": 2.5}}"#,
                        10 + k
                    ));
                }
            }
            structures.push(format!(
                r#"{{"id": "T{r}-{i}", "routes": ["R{r}"], "position": [{x}, {y0}, 0.0], "orientation_deg": -90.0, "points": [{}], "strings": [{}], "wires": [{}]}}"#,
                points.join(", "),
                strings.join(", "),
                wires.join(", ")
            ));
        }
        for start in (0..spans).step_by(PER_SECTION) {
            let end = (start + PER_SECTION).min(spans);
            for k in 1..=3 {
                let mut at = vec![format!(
                    r#"{{"structure": "T{r}-{start}", "set": {}}}"#,
                    10 + k
                )];
                at.extend(
                    (start + 1..=end)
                        .map(|i| format!(r#"{{"structure": "T{r}-{i}", "set": {k}}}"#)),
                );
                sections.push(format!(
                    r#"{{"id": "S{r}-{start}-L{k}", "cable": "acsr-drake-26-7", "circuit_name": "C{r}", "phase_label": "L{k}", "system": "ex220", "bundle": 1, "points": [{}], "stringing": {{"kind": "tension", "horizontal_tension": 25000.0, "temperature": 15.0}}}}"#,
                    at.join(", ")
                ));
            }
        }
    }
    let named: Vec<String> = (0..routes)
        .map(|r| format!(r#"{{"id": "R{r}", "name": "Invented route {r}"}}"#))
        .collect();
    let text = format!(
        r#"{{"format": "ohl-line", "version": 6, "name": "invented routes", "routes": [{}], "structures": [{}], "sections": [{}], "jumpers": [{}], "systems": [{{"id": "ex220", "name": "220 kV", "kind": "ac", "voltage_kv": 220.0, "frequency_hz": 50.0, "phases": [{{"label": "L1", "angle_deg": 0.0}}, {{"label": "L2", "angle_deg": -120.0}}, {{"label": "L3", "angle_deg": 120.0}}]}}]}}"#,
        named.join(", "),
        structures.join(",\n"),
        sections.join(",\n"),
        jumpers.join(",\n")
    );
    Line::from_json(&text).unwrap()
}

/// `line` with its routes under `sets` parameter sets in turn: the line's own,
/// and others whose jumpers are a little stiffer.
fn under_sets(line: &Line, sets: usize) -> Line {
    let mut line = line.clone();
    let own = line.parameters();
    for (r, route) in line.routes.iter_mut().enumerate() {
        let k = r % sets;
        let mut p = own.clone();
        p.defaults.jumper_stiffness_factor *= 1.0 + 0.01 * k as f64;
        route.parameters = (k > 0).then_some(p);
    }
    line
}

fn ground_rule() -> ZoneRule {
    ZoneRule {
        altitude: None,
        name: "Ground".into(),
        voltages: Vec::new(),
        cases: Vec::new(),
        distance: Requirement::Fixed(7.0),
        classes: Vec::new(),
        ground: true,
        surface: None,
        wires: ohl_clearance::Wires::Both,
        width: None,
        screen: false,
        to_ground: ohl_clearance::rules::ToGround::ByTerrain,
        calculation: None,
    }
}

fn best<T>(times: usize, mut f: impl FnMut() -> T) -> (Duration, T) {
    let mut run = || {
        let started = Instant::now();
        let out = f();
        (started.elapsed(), out)
    };
    let mut best = run();
    for _ in 1..times {
        let next = run();
        if next.0 < best.0 {
            best = next;
        }
    }
    best
}

#[test]
#[ignore]
fn speed() {
    let (routes, spans, times) = (env("ROUTES", 20), env("SPANS", 24), env("TIMES", 3));
    let library = ohl_cables::Library::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"),
    )
    .unwrap();
    let plain = routes_side_by_side(routes, spans);
    let mut ground = Vec::new();
    for x in 0..=(spans * 30) {
        for y in 0..=(routes * 10) {
            ground.push([x as f64 * 10.0, y as f64 * 20.0 - 60.0, 0.0]);
        }
    }
    let ground = Terrain::from_xyz(&ground, None).unwrap();
    let mut windy = WeatherCase::still("high wind", Temperature::from_celsius(15.0));
    windy.wind_pressure = Stress::from_si(650.0);
    let steps = WindSteps {
        stepped: true,
        step: 100.0,
        arc: true,
        ..Default::default()
    };
    let states = wind_states(std::slice::from_ref(&windy), |_| true, &steps);
    let mut text = format!(
        "{routes} routes, {} sections, {} jumpers, {} wind positions, {} threads\n",
        plain.sections.len(),
        plain.jumpers.len(),
        states.len(),
        std::thread::available_parallelism().map_or(1, usize::from)
    );
    for sets in [1, 5, 20] {
        let line = under_sets(&plain, sets);
        assert_eq!(Drawn::of(&line).lines().count(), sets.min(routes));
        let budget = Budget::new();
        let states_of = |jumpers: bool| -> Solved {
            let done = AtomicUsize::new(0);
            solve_states(&line, &library, &states, &[], jumpers, &budget, &done).unwrap()
        };
        let options = |jumpers: bool| PositionOptions {
            swing_arc: true,
            wind_steps: Some(steps),
            jumpers,
            ..Default::default()
        };
        let cases = std::slice::from_ref(&windy);
        let positions = |jumpers: bool| {
            solve_positions(&line, &library, cases, options(jumpers), &budget).unwrap()
        };
        // (The jumpers' cuts and the sections' first solves made.)
        drop(states_of(true));
        let shapes: Vec<_> = ohl_line::solve::solve_line(&line, &library, &windy)
            .into_iter()
            .collect::<Result<_, _>>()
            .unwrap();
        let (ready, drawn) = best(times, || Drawn::of(&line));
        let path = WindPath::default();
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        let (once, _) = best(times, || {
            drawn.solve(&library, &windy, &shapes, path, cores)
        });
        let (with, solved) = best(times, || states_of(true));
        let (without, _) = best(times, || states_of(false));
        let (check, _) = best(times, || {
            let (arcs, _) = zone_arcs(
                &line,
                &solved.shapes,
                &solved.jumpers,
                &arc_cases(&states),
                steps.margins(),
            );
            let targets = ZoneTargets {
                gaps: None,
                ground: Some(&ground),
                surfaces: &[],
                points: None,
                filter: &Default::default(),
                progress: None,
            };
            check_zones(
                &line,
                &Zone::new(Measure::Vertical),
                &[ground_rule()],
                &states,
                &solved.shapes,
                &solved.jumpers,
                &arcs,
                targets,
                &budget,
            )
            .unwrap()
        });
        let (with_p, _) = best(times, || positions(true));
        let (without_p, _) = best(times, || positions(false));
        let _ = writeln!(
            text,
            "{sets} sets: made ready {ready:.2?}, the jumpers of one case {once:.2?}; wind \
             positions {with:.2?}, without jumpers {without:.2?}, the ground check {check:.2?}; \
             solve_positions {with_p:.2?}, without jumpers {without_p:.2?}"
        );
    }
    eprintln!("{text}");
}
