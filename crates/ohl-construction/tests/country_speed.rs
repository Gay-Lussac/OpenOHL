// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The stringing chart and a pull on the synthetic country (12 000 pylons
//! by default): how long they take. Ignored by default (a timing run):
//!
//! ```bash
//! cargo test --profile bench-fast -p ohl-construction --test country_speed -- --ignored --nocapture
//! ```
//!
//! `OHL_BENCH_PYLONS` (default 12 000), `OHL_BENCH_SECTIONS` (default:
//! every section), `OHL_BENCH_THREADS` (default: half the computer's),
//! `OHL_BENCH_STATES` (default `blocks`; comma-separated keys).

use std::path::Path;
use std::time::Instant;

use ohl_construction::chart::{ChartOptions, ChartState, Run, chart, temperatures};

fn var(name: &str) -> Option<String> {
    ohl_core::env::var(name).ok()
}

#[test]
#[ignore = "timing run: --ignored --nocapture, optimised"]
fn chart_on_the_country() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let pylons: usize = var("OHL_BENCH_PYLONS").map_or(12_000, |v| v.parse().unwrap());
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
    let all = line.sections.len();
    let spans: usize = line.sections.iter().map(|s| s.points.len() - 1).sum();
    eprintln!(
        "country: {pylons} pylons, {all} sections, {spans} spans, made in {:.1?}",
        t.elapsed()
    );
    let n: usize = var("OHL_BENCH_SECTIONS").map_or(all, |v| v.parse().unwrap());
    let threads: usize = var("OHL_BENCH_THREADS")
        .map_or_else(ohl_construction::default_threads, |v| v.parse().unwrap());
    let states: Vec<ChartState> = var("OHL_BENCH_STATES")
        .unwrap_or_else(|| "blocks".into())
        .split(',')
        .map(|k| ChartState::parse(k).unwrap())
        .collect();
    // Every k-th section, spread over the country.
    let step = (all / n.max(1)).max(1);
    let ids: Vec<String> = line
        .sections
        .iter()
        .step_by(step)
        .take(n)
        .map(|s| s.id.clone())
        .collect();
    let options = ChartOptions {
        temperatures: temperatures(-20.0, 80.0, 5.0).unwrap(),
        states: states.clone(),
        waves: [3, 5],
    };
    let t = Instant::now();
    let c = chart(
        &line,
        &library,
        &ids,
        &options,
        &Run {
            threads,
            ..Run::default()
        },
    );
    let took = t.elapsed().as_secs_f64();
    let made = c
        .sections
        .iter()
        .filter(|s| s.error.is_none() && s.states.iter().all(|p| p.values.is_ok()))
        .count();
    let rows: usize = c
        .sections
        .iter()
        .flat_map(|s| s.states.iter())
        .filter_map(|p| p.values.as_ref().ok())
        .map(|v| v.iter().map(Vec::len).sum::<usize>())
        .sum();
    eprintln!(
        "chart: {} sections × {} temperatures × {:?} on {threads} threads: {took:.1} s \
         ({:.2} ms a section-temperature-state on one thread), {made} made, {} failures, \
         {rows} rows",
        ids.len(),
        options.temperatures.len(),
        states.iter().map(|s| s.key()).collect::<Vec<_>>(),
        took * 1e3 * threads as f64 / (ids.len() * options.solves_per_section()) as f64,
        c.failures().len()
    );
    let t = Instant::now();
    let csv = ohl_construction::report::chart_csv(&c);
    let t_csv = t.elapsed();
    let t = Instant::now();
    let html = ohl_construction::report::chart_html(&c, "synthetic country", "today");
    eprintln!(
        "CSV {:.1} MB in {:.2?}, HTML {:.1} MB in {:.2?}",
        csv.len() as f64 / 1e6,
        t_csv,
        html.len() as f64 / 1e6,
        t.elapsed()
    );
    for f in c.failures().iter().take(5) {
        eprintln!("  {f}");
    }
    // The longest pull.
    let t = Instant::now();
    let longest = line
        .sections
        .iter()
        .take(200)
        .map(|s| ohl_construction::pick::pull_sections(&line, &s.id, 50).0)
        .max_by_key(Vec::len)
        .unwrap();
    let t_pick = t.elapsed();
    let t = Instant::now();
    let p = ohl_construction::pull::pull(
        &line,
        &library,
        &longest,
        &ohl_construction::pull::PullOptions {
            sag_temperature: 10.0,
            clip_temperature: 25.0,
        },
        None,
    )
    .unwrap();
    eprintln!(
        "pull: {} sections, {} structures, total {:.4} m in {:.1?} (found among 200 in {:.1?})",
        p.sections.len(),
        p.rows.len(),
        p.total,
        t.elapsed(),
        t_pick
    );
}
