// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The jumpers' cut lengths kept between solves (O17, item 14's question
//! 30, decided 2026-12-11): a limit that follows the line under an upper
//! limit that can be set, the least recently used dropped when full. In a
//! test program of its own: the memo is the process's, and its counts are
//! read here without other tests solving meanwhile.

use std::time::Instant;

use ohl_line::Line;
use ohl_line::incremental::SolvedLine;
use ohl_line::jumper::{cuts_kept, set_cuts_most};
use ohl_synth::{Settings, country};

/// This process's resident memory, bytes (`ps`; none where it cannot be
/// read).
fn resident() -> Option<f64> {
    let out = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .ok()?;
    let kb: f64 = String::from_utf8_lossy(&out.stdout).trim().parse().ok()?;
    Some(kb * 1024.0)
}

fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn cables() -> ohl_cables::Library {
    ohl_cables::Library::load(&root().join("libraries/cables")).unwrap()
}

fn weather(k: usize) -> ohl_weather::WeatherCase {
    ohl_weather::WeatherCases::load(&root().join("examples/synthetic-line/weather-cases.ohlwc"))
        .unwrap()
        .cases[k]
        .clone()
}

/// Every result of `line` solved in `case`, as text (`Debug`: every number
/// bit for bit).
fn solved(line: &Line, lib: &ohl_cables::Library, case: &ohl_weather::WeatherCase) -> String {
    let s = SolvedLine::solve(line, lib, case);
    format!("{:?}\n{:?}", s.results(line), s.jumper_results(line))
}

/// The jumpers cut by the solve (given by their sag, no length).
fn cut(line: &Line) -> usize {
    line.jumpers
        .iter()
        .filter(|j| j.length.is_none() && (j.sag.is_some() || j.tension.is_some()))
        .count()
}

/// The upper limit back to its default, also when a test fails.
struct Back;

impl Drop for Back {
    fn drop(&mut self) {
        set_cuts_most(None);
    }
}

/// Item 14's question 30: every result the same bit for bit whatever the
/// limit — tiny ones dropping the cuts all the time included —, the memo
/// never holding more than its limit; at the default a second weather
/// case cuts no jumper again, and lowering the upper limit gives the
/// memory back at once. A small branching country (100 pylons), two
/// weather cases, solved twice at each limit.
#[test]
fn the_cuts_kept_change_no_result_at_any_limit() {
    let _back = Back;
    let lib = cables();
    let line = country(&Settings {
        pylons: 100,
        branching: 0.9,
        seed: 3,
        ..Settings::default()
    })
    .unwrap()
    .line;
    assert!(cut(&line) > 20, "{} jumpers cut", cut(&line));
    let cases = [weather(0), weather(1)];
    let all = || -> Vec<String> { cases.iter().map(|c| solved(&line, &lib, c)).collect() };
    ohl_line::solve::forget_solves();
    let reference = all();
    for most in [1, 2, 7, cut(&line) / 3, cut(&line) + 1] {
        set_cuts_most(Some(most));
        for round in 0..2 {
            assert!(
                all() == reference,
                "at most {most}, round {round}: results differ"
            );
            let k = cuts_kept();
            assert!(
                k.entries <= k.limit && k.limit <= most,
                "at most {most}: {k:?}"
            );
        }
    }
    // The default: the first case cuts every jumper once, the second
    // takes every cut kept.
    set_cuts_most(None);
    ohl_line::solve::forget_solves();
    assert!(solved(&line, &lib, &cases[0]) == reference[0]);
    let first = cuts_kept();
    assert!(
        first.entries > 0 && first.entries <= first.limit,
        "{first:?}"
    );
    assert!(solved(&line, &lib, &cases[1]) == reference[1]);
    let second = cuts_kept();
    assert_eq!(
        second.misses, first.misses,
        "the second case cut again: {second:?}"
    );
    assert!(second.hits > first.hits, "{second:?}");
    // A lower upper limit drops the least recently used at once.
    set_cuts_most(Some(10));
    let k = cuts_kept();
    assert!(
        k.entries <= 10 && k.bytes < first.bytes,
        "{k:?} after {first:?}"
    );
}

/// Item 14's question 30, measured: a synthetic country of
/// `OHL_BENCH_PYLONS` pylons (12 000 by default, at the density of 12 000)
/// solved in its first weather case from scratch (every memo forgotten:
/// the jumpers cut), then in a second weather case (the cuts kept: none
/// cut again), then that second case again from scratch; the times, the
/// results' digests, the memo's counts and its memory (its table's size,
/// and the resident memory the process gives back when the memo is
/// emptied) against the bytes the keys' text would take.
///
/// ```bash
/// OHL_BENCH_PYLONS=12000 cargo test --profile bench-fast -p ohl-synth \
///   --test cuts_kept -- --ignored --nocapture
/// ```
#[test]
#[ignore = "a benchmark (item 14's question 30): --ignored --nocapture"]
fn cuts_kept_benchmark() {
    let _back = Back;
    let lib = cables();
    let pylons: usize = std::env::var("OHL_BENCH_PYLONS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(12_000);
    let line = country(&Settings {
        pylons,
        extent_scale: (pylons as f64 / 12_000.0).sqrt(),
        ..Settings::default()
    })
    .unwrap()
    .line;
    eprintln!(
        "country {pylons} pylons: {} sections, {} jumpers ({} cut)",
        line.sections.len(),
        line.jumpers.len(),
        cut(&line)
    );
    let (first, second) = (weather(0), weather(1));
    let timed = |what: &str, case: &ohl_weather::WeatherCase| {
        let t = Instant::now();
        let d = digest(&solved(&line, &lib, case));
        let k = cuts_kept();
        eprintln!(
            "{what}: {:.1} s, digest {d}; cuts kept {} (limit {}, at most {}), {} found kept, {} made, about {:.1} MB",
            t.elapsed().as_secs_f64(),
            k.entries,
            k.limit,
            k.most,
            k.hits,
            k.misses,
            k.bytes as f64 / 1e6
        );
        (d, k)
    };
    ohl_line::solve::forget_solves();
    let (_, k1) = timed("first case from scratch", &first);
    let (d2, k2) = timed("second case, the cuts kept", &second);
    // The memo's memory, measured: the resident memory the process gives
    // back when it is emptied (the upper limit set to one; a table this
    // large goes back to the system).
    let before = resident();
    set_cuts_most(Some(1));
    let after = resident();
    set_cuts_most(None);
    let freed = before.zip(after).map_or(f64::NAN, |(b, a)| b - a);
    let texts: Vec<usize> = line
        .jumpers
        .iter()
        .filter(|j| j.length.is_none() && j.sag.is_some())
        .step_by((cut(&line) / 200).max(1))
        .map(|j| ohl_line::jumper::cut_key_text_bytes(&line, &lib, j))
        .collect();
    let text = texts.iter().sum::<usize>() as f64 / texts.len().max(1) as f64;
    eprintln!(
        "the memo: {} cuts, its table about {} bytes ({:.1} per cut), {freed:.0} bytes given \
         back when emptied ({:.1} per cut; {} bytes per entry and the table's spare room); a \
         key's text {text:.0} bytes on average ({} sampled): {:.0} MB for the same cuts kept by \
         their text",
        k2.entries,
        k2.bytes,
        k2.bytes as f64 / k2.entries.max(1) as f64,
        freed / k2.entries.max(1) as f64,
        ohl_line::jumper::CUT_BYTES_PER_ENTRY,
        texts.len(),
        k2.entries as f64 * (text + 48.0) / 1e6
    );
    ohl_line::solve::forget_solves();
    let (d3, _) = timed("second case from scratch", &second);
    eprintln!(
        "cuts made again in the second case: {}",
        k2.misses - k1.misses
    );
    assert_eq!(d2, d3, "the second case with the cuts kept as from scratch");
}

/// A digest of `text` (FNV-1a, 64 bits): equal texts, equal digests.
fn digest(text: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}
