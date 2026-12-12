// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The reports on the synthetic country (12 000 pylons by default): how
//! long they take. Ignored by default (a timing run):
//!
//! ```bash
//! cargo test --profile bench-fast -p ohl-reports --test country_speed -- --ignored --nocapture
//! ```
//!
//! `OHL_BENCH_PYLONS` (default 12 000), `OHL_BENCH_THREADS` (default:
//! half the computer's), `OHL_BENCH_PART=2` (the clearance report and the
//! wires' heights only).

use std::path::Path;
use std::time::Instant;

use ohl_reports::Run;
use ohl_reports::summary::{CaseShapes, Inputs, SummaryOptions, summary};

fn var(name: &str) -> Option<String> {
    ohl_core::env::var(name).ok()
}

#[test]
#[ignore = "timing run: --ignored --nocapture, optimised"]
fn reports_on_the_country() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let pylons: usize = var("OHL_BENCH_PYLONS").map_or(12_000, |v| v.parse().unwrap());
    let threads: usize = var("OHL_BENCH_THREADS")
        .map_or_else(ohl_construction::default_threads, |v| v.parse().unwrap());
    let t = Instant::now();
    let mut line = ohl_synth::country(&ohl_synth::Settings {
        pylons,
        ..Default::default()
    })
    .unwrap()
    .line;
    let cases =
        ohl_weather::WeatherCases::load(&root.join("examples/synthetic-line/weather-cases.ohlwc"))
            .unwrap();
    line.set_weather_cases(&cases.cases);
    let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
    let ids: Vec<String> = line.sections.iter().map(|s| s.id.clone()).collect();
    eprintln!(
        "country: {pylons} pylons, {} sections, made in {:.1?}",
        ids.len(),
        t.elapsed()
    );
    let case = &cases.cases[0];
    let t = Instant::now();
    let shapes: Vec<_> = ohl_line::solve::solve_line(&line, &library, case)
        .into_iter()
        .filter_map(Result::ok)
        .collect();
    eprintln!(
        "case {}: {} of {} sections solved in {:.1?}",
        case.name,
        shapes.len(),
        ids.len(),
        t.elapsed()
    );
    // OHL_BENCH_PART=2: part 2's reports only.
    let summaries: &[(bool, bool)] = if var("OHL_BENCH_PART").as_deref() == Some("2") {
        &[]
    } else {
        &[(false, false), (true, false), (false, true)]
    };
    for &(sagging, wire_lengths) in summaries {
        let t = Instant::now();
        let s = summary(
            &Inputs {
                line: &line,
                library: &library,
                sections: &ids,
                case: Some(CaseShapes {
                    case,
                    shapes: &shapes,
                }),
                ground: None,
            },
            SummaryOptions {
                sagging,
                wire_lengths,
            },
            &Run {
                threads,
                ..Run::default()
            },
        );
        let made = t.elapsed();
        let failed = s
            .sections
            .iter()
            .filter(|r| matches!(r.sagging, Some(Err(_))) || matches!(r.length, Some(Err(_))))
            .count();
        let t = Instant::now();
        let html = ohl_reports::summary::document(&s, "country", "2026-12-12").html();
        let page = t.elapsed();
        let t = Instant::now();
        let layers = ohl_reports::gis::summary_layers(&s);
        let zip = ohl_reports::gis::shapefiles(&layers, &line.crs).unwrap();
        eprintln!(
            "summary sagging={sagging} lengths={wire_lengths} on {threads} threads: {made:.1?} \
             ({failed} sections not made in full); {} spans; page {} MB in {page:.1?}; \
             shapefiles {} MB in {:.1?}",
            s.spans.len(),
            html.len() / 1_000_000,
            zip.len() / 1_000_000,
            t.elapsed()
        );
    }
    let t = Instant::now();
    let h = ohl_reports::heights::heights(&line, None, None, Some(50.0), "bench");
    let html = ohl_reports::heights::document(&h, "country", "2026-12-12").html();
    eprintln!(
        "heights: {} structures, {} above 50 m, with its page in {:.1?}",
        h.rows.len(),
        h.above(),
        t.elapsed()
    );
    assert!(!html.is_empty());

    // Part 2: the ground a corridor TIN: each structure's base and four
    // points 150 m off it at its height, no triangle side above 500 m (a
    // TIN over the whole country's hull would hold triangles kilometres
    // wide, which no survey has).
    let mut points: Vec<[f64; 3]> = Vec::new();
    for s in &line.structures {
        let [x, y, z] = s.position;
        points.push([x, y, z]);
        for [dx, dy] in [[150.0, 0.0], [-150.0, 0.0], [0.0, 150.0], [0.0, -150.0]] {
            points.push([x + dx, y + dy, z]);
        }
    }
    let t = Instant::now();
    let terrain = ohl_terrain::Terrain::from_xyz(&points, Some(500.0)).unwrap();
    eprintln!(
        "ground: corridor TIN of {} points in {:.1?}",
        points.len(),
        t.elapsed()
    );
    let ground = ohl_reports::Ground {
        terrain: &terrain,
        words: "bench",
    };
    // The wires' heights above the ground, in the case solved.
    let t = Instant::now();
    let mut h = ohl_reports::heights::heights(&line, None, Some(ground), Some(50.0), "bench");
    let structures = t.elapsed();
    let t = Instant::now();
    ohl_reports::heights::add_wires(&mut h, &line, &shapes, &case.name, None, ground, threads);
    let wires = t.elapsed();
    let t = Instant::now();
    let html = ohl_reports::heights::document(&h, "country", "2026-12-12").html();
    eprintln!(
        "heights with the ground: structures {structures:.1?}; wires of {} spans ({} without \
         ground, {} above 50 m) in {wires:.1?}; page {} MB in {:.1?}",
        h.wires.len(),
        h.wires_without_ground,
        h.wires_above(),
        html.len() / 1_000_000,
        t.elapsed()
    );

    // The clearance report: a vertical ground rule of 30 m (every span
    // below: the cap of cross-sections reached).
    use ohl_clearance::zone::{Measure, Zone, ZoneRule, run_zone_check, wind_states};
    let rule = ZoneRule {
        altitude: None,
        name: "ground".into(),
        voltages: Vec::new(),
        cases: Vec::new(),
        distance: ohl_clearance::rules::Requirement::Fixed(30.0),
        classes: Vec::new(),
        ground: true,
        surface: None,
        wires: ohl_clearance::Wires::Sections,
        width: None,
        screen: false,
        to_ground: ohl_clearance::rules::ToGround::ByTerrain,
        calculation: None,
    };
    let states = wind_states(
        std::slice::from_ref(case),
        |_| true,
        &ohl_clearance::rules::WindSteps::default(),
    );
    let t = Instant::now();
    let r = run_zone_check(
        &line,
        &library,
        Zone::new(Measure::Vertical),
        &Default::default(),
        vec![rule],
        states,
        None,
        None,
        Some(&terrain),
        &[],
        None,
        &ohl_core::budget::Budget::new(),
        &ohl_clearance::zone_progress::ZoneProgress::new(),
        &Default::default(),
    )
    .unwrap();
    eprintln!(
        "vertical check: {} findings, {} cross-sections kept in {:.1?} (cutting), whole check \
         {:.1?}",
        r.zone.findings.len(),
        r.cuts.len(),
        r.cutting,
        t.elapsed()
    );
    let t = Instant::now();
    let inputs = ohl_reports::clearances::Inputs {
        line: &line,
        result: &r,
        measure: Measure::Vertical,
        classes: &[],
        source: "bench",
    };
    let rows = ohl_reports::clearances::rows(&inputs);
    let html = ohl_reports::clearances::document(&inputs, "country", "2026-12-12").html();
    let page = t.elapsed();
    let t = Instant::now();
    let layers = ohl_reports::gis::clearance_layers(&rows);
    let zip = ohl_reports::gis::shapefiles(&layers, &line.crs).unwrap();
    eprintln!(
        "clearance report: {} rows, {} drawings; page {} MB in {page:.1?}; shapefiles {} MB in \
         {:.1?}",
        rows.len(),
        html.matches("<svg").count(),
        html.len() / 1_000_000,
        zip.len() / 1_000_000,
        t.elapsed()
    );
    assert_eq!(rows.len(), r.zone.findings.len());
}
