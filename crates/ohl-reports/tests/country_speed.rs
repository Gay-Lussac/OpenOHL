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
//! half the computer's).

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
    for (sagging, wire_lengths) in [(false, false), (true, false), (false, true)] {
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
}
