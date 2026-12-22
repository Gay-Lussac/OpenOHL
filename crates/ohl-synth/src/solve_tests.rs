// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The solver on a synthetic country (O42): a case solved whole, then
//! updated after edits as OHL-Design updates it.

use super::*;
use ohl_line::incremental::SolvedLine;
use std::path::Path;
use std::time::Instant;

fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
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

/// Structure `id` of `line` moved by 1 m east.
fn moved(line: &Line, id: &str) -> Line {
    let mut out = line.clone();
    let s = out.structures.iter_mut().find(|s| s.id == id).unwrap();
    *s = s.moved_to([s.position[0] + 1.0, s.position[1], s.position[2]]);
    out
}

/// Every result of `solved` in `line`, as text (`Debug`: every number bit
/// for bit).
fn text(line: &Line, solved: &SolvedLine) -> String {
    format!(
        "{:?}\n{:?}",
        solved.results(line),
        solved.jumper_results(line)
    )
}

/// The cases solved with the solve's lookups (O42: each object looked up
/// once per solve, the route views and the jumpers' loads worked out once)
/// equal the cases solved with every lookup searched through the line as
/// before ([`ohl_line::lookups::searched`]), bit for bit (every result's
/// `Debug` text): a whole solve, then updates after two structures moved
/// and moved back, and the full solves (`solve_line`, `solve_jumpers`).
/// The jumpers' cut lengths are forgotten before each way (each cuts them
/// again).
fn solves_as_the_searches(name: &str, line: &Line, case: &ohl_weather::WeatherCase) {
    let lib = cables();
    let both = |f: &dyn Fn() -> String| {
        ohl_line::solve::forget_solves();
        let looked = f();
        ohl_line::solve::forget_solves();
        let searched = ohl_line::lookups::searched(f);
        assert!(
            looked == searched,
            "{name}, {}: the lookups solve otherwise",
            case.name
        );
    };
    let st = &line.structures;
    let ids: Vec<String> = (0..2)
        .map(|k| st[(k * 7919 + st.len() / 3) % st.len()].id.clone())
        .collect();
    both(&|| {
        let mut solved = SolvedLine::solve(line, &lib, case);
        let mut out = text(line, &solved);
        for id in &ids {
            let after = moved(line, id);
            for (from, to) in [(line, &after), (&after, line)] {
                let dirty: Vec<String> = ohl_line::diff::sections_to_solve_again(from, to)
                    .into_iter()
                    .collect();
                solved.update(to, &lib, &dirty);
                out.push_str(&text(to, &solved));
            }
        }
        out
    });
    both(&|| {
        let shapes = ohl_line::solve::solve_line(line, &lib, case);
        let ok: Vec<_> = shapes.iter().filter_map(|r| r.clone().ok()).collect();
        let jumpers = ohl_line::jumper::solve_jumpers(line, &lib, case, &ok);
        format!("{shapes:?}\n{jumpers:?}")
    });
}

/// [`solves_as_the_searches`] on the example lines (the typed one
/// resolved with its libraries), in still air and in wind.
#[test]
fn the_lookups_solve_the_examples_as_the_searches() {
    let ex = root().join("examples/synthetic-line");
    let mut lines: Vec<(String, Line)> = Vec::new();
    for name in ["synthetic-line.ohl.json", "crossing-line.ohl.json"] {
        lines.push((name.into(), Line::load(&ex.join(name)).unwrap()));
    }
    let typed = Line::load(&ex.join("synthetic-line-typed.ohl.json")).unwrap();
    let structures = ohl_structures::StructureLibrary::load_dir(&ex.join("Structures")).unwrap();
    let insulators = ohl_structures::InsulatorLibrary::load_dir(&ex.join("Insulators")).unwrap();
    lines.push((
        "typed".into(),
        typed.resolve(&structures, &insulators).unwrap(),
    ));
    for (name, line) in &lines {
        for case in [weather(0), weather(4)] {
            solves_as_the_searches(name, line, &case);
        }
    }
}

/// A synthetic country of 20 pylons: several routes, shared towers, more
/// than 64 sections (the wind sides worked out through the routes' grid).
fn small_country() -> Line {
    let c = country(&Settings {
        pylons: 20,
        ..Settings::default()
    })
    .unwrap();
    assert!(c.line.sections.len() > 64, "{:?}", c.summary);
    c.line
}

/// The route views worked out through the places of the structures and
/// spans (O42) equal those worked out before (every structure and span
/// against every alignment, `Line::alignment_views_reference`) on
/// synthetic countries — short and long sections (suspension towers on
/// the straights), routes sharing towers — also with structures moved
/// beside and off their alignments.
#[test]
fn the_route_views_of_a_country_are_those_worked_out_before() {
    for (seed, section_spans) in [(1, 2.0), (2, 6.0)] {
        let line = country(&Settings {
            pylons: 400,
            seed,
            section_spans,
            ..Settings::default()
        })
        .unwrap()
        .line;
        let mut moved = line.clone();
        let n = moved.structures.len();
        for (k, off) in [(n / 3, 3.0), (n / 2, 4.9), (n / 5, 5.2), (n / 7, 30.0)] {
            let s = &mut moved.structures[k];
            *s = s.moved_to([s.position[0] + off, s.position[1], s.position[2]]);
        }
        // The structures not giving their routes: put on the alignments
        // by their points, free points near them and the spans along the
        // straights.
        let mut found = moved.clone();
        for s in &mut found.structures {
            s.routes.clear();
        }
        for (what, l) in [("as made", &line), ("moved", &moved), ("found", &found)] {
            let views = l.alignment_views();
            assert!(views.iter().map(|v| v.structures.len()).sum::<usize>() > n / 2);
            assert!(
                views == l.alignment_views_reference(),
                "seed {seed}, {what}: the views differ"
            );
        }
    }
}

/// [`solves_as_the_searches`] on a small synthetic country in still air;
/// and a case solved section by section over the cores (a whole solve
/// through the case's update) equals the full solve.
#[test]
fn the_lookups_solve_a_country_in_still_air_as_the_searches() {
    let line = small_country();
    let case = weather(0);
    solves_as_the_searches("country", &line, &case);
    let lib = cables();
    let solved = SolvedLine::solve(&line, &lib, &case);
    let full: Vec<_> = ohl_line::solve::solve_line(&line, &lib, &case)
        .into_iter()
        .filter_map(Result::ok)
        .collect();
    assert!(full.len() > 64);
    assert!(format!("{:?}", solved.shapes(&line)) == format!("{full:?}"));
}

/// [`solves_as_the_searches`] on a small synthetic country in wind.
#[test]
fn the_lookups_solve_a_country_in_wind_as_the_searches() {
    solves_as_the_searches("country", &small_country(), &weather(4));
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// A case of the synthetic country solved whole (as OHL-Design opens a
/// project) and updated after structures moved by 1 m, each followed by
/// its undo and redo (as OHL-Design updates it after an edit; the
/// sections to solve again as the desktop finds them). Ignored by
/// default.
///
/// ```bash
/// OHL_BENCH_PYLONS=2000 cargo test --profile bench-fast -p ohl-synth solve_update_benchmark -- --ignored --nocapture
/// # OHL_BENCH_EDITS=N moves (default 10); OHL_BENCH_CASE=k the example
/// # weather case (default 0, still air)
/// ```
#[test]
#[ignore = "benchmark: run optimised with --ignored --nocapture"]
fn solve_update_benchmark() {
    let var = |k: &str, d: usize| {
        ohl_core::env::var(k)
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(d)
    };
    let pylons = var("OHL_BENCH_PYLONS", 500);
    let edits = var("OHL_BENCH_EDITS", 10);
    let case = weather(var("OHL_BENCH_CASE", 0));
    let lib = cables();
    let t = Instant::now();
    let line = country(&Settings {
        pylons,
        ..Settings::default()
    })
    .unwrap()
    .line;
    eprintln!(
        "country of {pylons} pylons: {} sections, {} jumpers, made in {:.1?}",
        line.sections.len(),
        line.jumpers.len(),
        t.elapsed()
    );
    let t = Instant::now();
    let mut solved = SolvedLine::solve(&line, &lib, &case);
    let open = t.elapsed();
    eprintln!("case \"{}\" solved whole in {open:.2?}", case.name);
    let st = &line.structures;
    let ids: Vec<String> = (0..edits)
        .map(|k| st[(k * 7919 + st.len() / 3) % st.len()].id.clone())
        .collect();
    let mut times = Vec::new();
    let mut counts = Vec::new();
    for id in &ids {
        let after = moved(&line, id);
        // The move, its undo and its redo.
        for (from, to) in [(&line, &after), (&after, &line), (&line, &after)] {
            let dirty: Vec<String> = ohl_line::diff::sections_to_solve_again(from, to)
                .into_iter()
                .collect();
            let t = Instant::now();
            let u = solved.update(to, &lib, &dirty);
            times.push(t.elapsed().as_secs_f64() * 1e3);
            counts.push((u.solved, u.jumpers));
        }
        // Back to the line as it was.
        let dirty: Vec<String> = ohl_line::diff::sections_to_solve_again(&after, &line)
            .into_iter()
            .collect();
        solved.update(&line, &lib, &dirty);
    }
    let max = times.iter().copied().fold(0.0, f64::max);
    println!(
        "| {pylons} pylons ({} sections, {} jumpers) | case {} | open {:.1} s | edit median {:.1} ms, at most {:.1} ms | {} updates; sections, jumpers solved again {:?} |",
        line.sections.len(),
        line.jumpers.len(),
        case.name,
        open.as_secs_f64(),
        median(&mut times),
        max,
        times.len(),
        &counts[..counts.len().min(6)],
    );
}

/// What a case's update works out over the whole line however few
/// sections it solves again, on the synthetic country
/// (`OHL_BENCH_PYLONS`, default 2 000): the route views, the jumpers'
/// estimated loads, the solved shapes listed. Medians of 3, ms. Ignored
/// by default.
///
/// ```bash
/// OHL_BENCH_PYLONS=12000 cargo test --profile bench-fast -p ohl-synth update_parts_benchmark -- --ignored --nocapture
/// ```
#[test]
#[ignore = "benchmark: run optimised with --ignored --nocapture"]
fn update_parts_benchmark() {
    let pylons = ohl_core::env::var("OHL_BENCH_PYLONS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2000);
    let line = country(&Settings {
        pylons,
        ..Settings::default()
    })
    .unwrap()
    .line;
    let lib = cables();
    let case = weather(0);
    let time = |f: &dyn Fn()| {
        let mut v: Vec<f64> = (0..3)
            .map(|_| {
                let t = Instant::now();
                f();
                t.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        median(&mut v)
    };
    let views = time(&|| {
        std::hint::black_box(line.alignment_views());
    });
    let loads = time(&|| {
        ohl_line::lookups::indexed(&line, Some(&lib), || {
            std::hint::black_box(ohl_line::jumper::end_loads(&line, &case, |id| lib.get(id)));
        });
    });
    println!(
        "| {pylons} pylons ({} sections, {} jumpers, {} alignments) | route views {views:.0} ms | jumpers' loads (views included) {loads:.0} ms |",
        line.sections.len(),
        line.jumpers.len(),
        line.alignments.len(),
    );
}

/// The route views kept with the wind sides (O17, C1's question 1, decided
/// 2026-12-10) on synthetic countries of 400 pylons (several routes, each
/// of several alignments, towers shared by routes, branches, long and short
/// sections): after random edits — towers moved a little, beside and
/// across onto another route's alignment and far away, given their routes
/// or taken them, added beside an alignment and deleted, sections through
/// other towers, added and deleted, alignment points moved, tied and
/// untied, an alignment put on another route — made again only where the
/// edit can reach, the views equal those made whole, bit for bit, the
/// alignments holding each structure those of the whole views, and the
/// wind sides those worked out from scratch.
#[test]
fn kept_route_views_equal_the_whole_remake_on_a_country() {
    use ohl_line::index::{Item, LineIndex, Of};
    for (seed, section_spans) in [(1u64, 2.0), (2, 6.0)] {
        let mut line = country(&Settings {
            pylons: 400,
            seed,
            section_spans,
            ..Settings::default()
        })
        .unwrap()
        .line;
        let mut sides = ohl_line::solve::Sides::of(&line);
        let mut rng = Rng(seed ^ 0x51ED_2701);
        let mut fresh = 0;
        for step in 0..150 {
            fresh += 1;
            let mut after = line.clone();
            let n = after.structures.len();
            let points = after.alignment_points.len();
            let mut changed: Vec<(Of, String)> = Vec::new();
            let near_point = |line: &ohl_line::Line, rng: &mut Rng| {
                let p = &line.alignment_points[rng.int(0, line.alignment_points.len() - 1)];
                let r = [1.0, 4.9, 5.1, 6.5][rng.int(0, 3)];
                let a = rng.range(0.0, std::f64::consts::TAU);
                [
                    p.position[0] + r * a.cos(),
                    p.position[1] + r * a.sin(),
                    p.position[2],
                ]
            };
            match rng.int(0, 11) {
                0..=3 => {
                    let k = rng.int(0, n - 1);
                    let s = &after.structures[k];
                    let at = match rng.int(0, 3) {
                        0 => [s.position[0] + 1.0, s.position[1], s.position[2]],
                        1 => near_point(&after, &mut rng),
                        2 => [
                            s.position[0] + rng.range(-8.0, 8.0),
                            s.position[1] + rng.range(-8.0, 8.0),
                            s.position[2],
                        ],
                        _ => [s.position[0] + 3000.0, s.position[1], s.position[2]],
                    };
                    changed.push((Of::Structure, s.id.clone()));
                    let s = &mut after.structures[k];
                    *s = s.moved_to(at);
                }
                4 => {
                    let k = rng.int(0, n - 1);
                    let routes: Vec<String> = after.routes.iter().map(|r| r.id.clone()).collect();
                    let s = &mut after.structures[k];
                    s.routes = if s.routes.is_empty() {
                        vec![routes[rng.int(0, routes.len() - 1)].clone()]
                    } else {
                        Vec::new()
                    };
                    changed.push((Of::Structure, s.id.clone()));
                }
                5 => {
                    let mut c = after.structures[rng.int(0, n - 1)].clone();
                    c.id = format!("QN{fresh}");
                    c = c.moved_to(near_point(&after, &mut rng));
                    c.routes.clear();
                    changed.push((Of::Structure, c.id.clone()));
                    after.structures.insert(rng.int(0, n), c);
                }
                6 => {
                    let s = after.structures.remove(rng.int(0, n - 1));
                    changed.push((Of::Structure, s.id));
                }
                7 => {
                    let k = rng.int(0, after.sections.len() - 1);
                    let w = rng.int(0, after.sections[k].points.len() - 1);
                    after.sections[k].points[w].structure =
                        after.structures[rng.int(0, n - 1)].id.clone();
                    changed.push((Of::Section, after.sections[k].id.clone()));
                }
                8 => {
                    if rng.int(0, 1) == 0 {
                        let s = after.sections.remove(rng.int(0, after.sections.len() - 1));
                        changed.push((Of::Section, s.id));
                    } else {
                        let mut s = after.sections[rng.int(0, after.sections.len() - 1)].clone();
                        s.id = format!("QS{fresh}");
                        let k = rng.int(0, s.points.len() - 1);
                        s.points[k].structure = after.structures[rng.int(0, n - 1)].id.clone();
                        changed.push((Of::Section, s.id.clone()));
                        let at = rng.int(0, after.sections.len());
                        after.sections.insert(at, s);
                    }
                }
                9 => {
                    let k = rng.int(0, points - 1);
                    let p = &mut after.alignment_points[k];
                    p.position[0] += rng.range(-8.0, 8.0);
                    p.position[1] += rng.range(-8.0, 8.0);
                    changed.push((Of::AlignmentPoint, p.id.clone()));
                }
                10 => {
                    let k = rng.int(0, points - 1);
                    let p = &mut after.alignment_points[k];
                    p.structure = match p.structure {
                        Some(_) => None,
                        None => Some(line.structures[rng.int(0, n - 1)].id.clone()),
                    };
                    changed.push((Of::AlignmentPoint, p.id.clone()));
                }
                _ => {
                    let k = rng.int(0, after.alignments.len() - 1);
                    let r = after.routes[rng.int(0, after.routes.len() - 1)].id.clone();
                    after.alignments[k].route = r;
                    changed.push((Of::Alignment, after.alignments[k].id.clone()));
                }
            }
            let at = format!("seed {seed} step {step}: {changed:?}");
            let (ib, ia) = (LineIndex::of(&line), LineIndex::of(&after));
            type Was = (Of, String, Option<(Item, usize)>);
            let was: Vec<Was> = changed
                .iter()
                .map(|(of, id)| {
                    let k = ib.position(*of, id);
                    (
                        *of,
                        id.clone(),
                        k.and_then(|k| Some((ib.get(&line, *of, id)?, k))),
                    )
                })
                .collect();
            let mut moved = std::collections::BTreeSet::new();
            for (of, id) in &changed {
                match of {
                    Of::Section => {
                        moved.insert(id.clone());
                    }
                    Of::Structure => {
                        for i in [&ib, &ia] {
                            moved.extend(i.referrers_of(Of::Structure, id, Of::Section).cloned());
                        }
                    }
                    _ => {}
                }
            }
            sides.update(
                &after,
                &ia,
                &moved,
                was.iter()
                    .map(|(of, id, x)| (*of, id.as_str(), x.as_ref().map(|(o, k)| (o, *k)))),
            );
            sides
                .check_views(&after)
                .unwrap_or_else(|e| panic!("{at}: {e}"));
            let again = ohl_line::solve::Sides::of(&after);
            assert_eq!(
                sides.debug_state(),
                again.debug_state(),
                "{at}: the sections' middles and alignments kept"
            );
            assert_eq!(sides.against(), again.against(), "{at}: sides");
            line = after;
        }
        assert!(
            **sides.views() == line.alignment_views_reference(),
            "seed {seed}: the views at the end, reference"
        );
    }
}

/// The wind sides' update after a move (O17, C1's question 1), on the
/// synthetic country (`OHL_BENCH_PYLONS`, default 12 000;
/// `OHL_BENCH_SCALE`, its extent scale, default 1): structures spread
/// over the country moved by 1 m and back, each update timed with the
/// views it made again (and the most structures one of them holds), and
/// the whole line's views made once to compare. Ignored by default.
///
/// ```bash
/// OHL_BENCH_PYLONS=50000 OHL_BENCH_SCALE=2.04 cargo test --profile bench-fast -p ohl-synth kept_views_benchmark -- --ignored --nocapture
/// ```
#[test]
#[ignore = "benchmark: run optimised with --ignored --nocapture"]
fn kept_views_benchmark() {
    use ohl_line::index::{Item, LineIndex, Of};
    let pylons = ohl_core::env::var("OHL_BENCH_PYLONS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(12_000);
    let extent_scale = ohl_core::env::var("OHL_BENCH_SCALE")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1.0);
    let mut line = country(&Settings {
        pylons,
        extent_scale,
        ..Settings::default()
    })
    .unwrap()
    .line;
    let t = Instant::now();
    let whole = line.alignment_views();
    let whole_ms = t.elapsed().as_secs_f64() * 1e3;
    let t = Instant::now();
    let mut sides = ohl_line::solve::Sides::of(&line);
    let of_ms = t.elapsed().as_secs_f64() * 1e3;
    let mut index = LineIndex::of(&line);
    let held: Vec<usize> = whole.iter().map(|v| v.structures.len()).collect();
    let mut rows: Vec<(f64, usize, usize, String)> = Vec::new();
    let n = line.structures.len();
    for k in 0..200 {
        let at = (k * 7919 + 13) % n;
        for dx in [1.0, -1.0] {
            let id = line.structures[at].id.clone();
            let was = index.get(&line, Of::Structure, &id).unwrap();
            let moved: std::collections::BTreeSet<String> = index
                .referrers_of(Of::Structure, &id, Of::Section)
                .cloned()
                .collect();
            let s = &line.structures[at];
            let p = [s.position[0] + dx, s.position[1], s.position[2]];
            let s = s.moved_to(p);
            index.replace(&mut line, Item::Structure(Box::new(s)));
            let t = Instant::now();
            sides.update(
                &line,
                &index,
                &moved,
                [(Of::Structure, id.as_str(), Some((&was, at)))],
            );
            let ms = t.elapsed().as_secs_f64() * 1e3;
            let most = sides.remade().iter().map(|&k| held[k]).max().unwrap_or(0);
            rows.push((ms, sides.remade().len(), most, id));
        }
    }
    let mut ms: Vec<f64> = rows.iter().map(|r| r.0).collect();
    ms.sort_by(f64::total_cmp);
    let q = |f: f64| ms[((ms.len() - 1) as f64 * f) as usize];
    eprintln!(
        "kept_views_benchmark: {pylons} pylons, {} alignments (most structures on one {}): whole views {whole_ms:.1} ms, Sides::of {of_ms:.1} ms; a move's update p50 {:.2} p95 {:.2} max {:.2} ms",
        whole.len(),
        held.iter().max().unwrap_or(&0),
        q(0.5),
        q(0.95),
        q(1.0)
    );
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    for r in rows.iter().take(8) {
        eprintln!(
            "  {:.2} ms: {} views made again, the most structures on one {} ({})",
            r.0, r.1, r.2, r.3
        );
    }
    sides.check_views(&line).unwrap();
}

/// O17 C3, parameters per route, on a synthetic country: one set on every
/// route solves as the line with that set, bit for bit; a set of their own
/// on every other route solves each section — each set on its part of the
/// line (C3's question 11) — as the whole line with its governing set; the
/// live solve after a move equals a fresh one. With the times
/// (`OHL_BENCH_PYLONS`, default 300; run optimised for the numbers;
/// `OHL_BENCH_ORACLE=0`: the times only, no whole solve per set to compare
/// with, for the largest countries):
///
/// ```bash
/// OHL_BENCH_PYLONS=2000 cargo test --profile bench-fast -p ohl-synth route_parameters_on_a_country -- --nocapture
/// ```
#[test]
fn route_parameters_on_a_country() {
    let pylons: usize = ohl_core::env::var("OHL_BENCH_PYLONS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(300);
    let oracle = ohl_core::env::var("OHL_BENCH_ORACLE").ok().as_deref() != Some("0");
    let line = country(&Settings {
        pylons,
        extent_scale: if pylons > 12_000 {
            (pylons as f64 / 12_000.0).sqrt()
        } else {
            1.0
        },
        ..Settings::default()
    })
    .unwrap()
    .line;
    let lib = cables();
    let case = weather(0);
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1e3;
    // Each time from scratch: the jumpers' cut lengths and the memos kept
    // between solves forgotten first (else a later step finds the cuts an
    // earlier one made).
    let cold = || {
        ohl_line::solve::forget_solves();
        Instant::now()
    };
    let t = cold();
    let one = SolvedLine::solve(&line, &lib, &case);
    let one_ms = ms(t);
    let mut p = line.parameters();
    p.defaults.insulator_stiffness *= 0.25;
    // One set on every route: the line with that set.
    let mut every = line.clone();
    for r in &mut every.routes {
        r.parameters = Some(p.clone());
    }
    let t = Instant::now();
    let sets_ms = {
        let s = every.parameter_sets();
        assert_eq!(s.sets.len(), 2);
        ms(t)
    };
    let mut all_ms = f64::NAN;
    if oracle {
        let under = SolvedLine::solve(&every.with_parameters(&p), &lib, &case);
        let t = cold();
        let all = SolvedLine::solve(&every, &lib, &case);
        all_ms = ms(t);
        assert_eq!(
            text(&every, &all),
            text(&every.with_parameters(&p), &under),
            "one set on every route"
        );
    }
    // Every other route its own set: each section as its governing set's.
    let mut half = line.clone();
    for (k, r) in half.routes.iter_mut().enumerate() {
        if k % 2 == 1 {
            r.parameters = Some(p.clone());
        }
    }
    let sets = half.parameter_sets();
    // The parts each set is solved on (question 11).
    let t = Instant::now();
    let parts = ohl_line::parameters::SetParts::new(&half, &sets);
    let sizes: Vec<usize> = (0..sets.sets.len())
        .map(|i| {
            parts
                .part(i)
                .map_or(half.sections.len(), |p| p.line.sections.len())
        })
        .collect();
    let parts_ms = ms(t);
    let t = cold();
    let mixed = SolvedLine::solve(&half, &lib, &case);
    let mixed_ms = ms(t);
    if oracle {
        let a = SolvedLine::solve(&half.with_parameters(&half.parameters()), &lib, &case);
        let b = SolvedLine::solve(&half.with_parameters(&p), &lib, &case);
        let (ra, rb, rm) = (a.results(&half), b.results(&half), mixed.results(&half));
        let (ja, jb, jm) = (
            a.jumper_results(&half),
            b.jumper_results(&half),
            mixed.jumper_results(&half),
        );
        for (k, s) in half.sections.iter().enumerate() {
            let want = if sets.governing(k) == 0 { &ra } else { &rb };
            let w = want
                .iter()
                .find(|(id, _)| *id == s.id)
                .map(|x| format!("{:?}", x.1));
            let g = rm
                .iter()
                .find(|(id, _)| *id == s.id)
                .map(|x| format!("{:?}", x.1));
            assert_eq!(g, w, "section {}", s.id);
        }
        // Each jumper as the whole line under its first end's set.
        for (j, got) in &jm {
            let wa = ja.iter().find(|x| x.0 == *j).map(|x| format!("{:?}", x.1));
            let wb = jb.iter().find(|x| x.0 == *j).map(|x| format!("{:?}", x.1));
            let g = Some(format!("{got:?}"));
            assert!(g == wa || g == wb, "jumper {j}");
        }
    }
    // A move: the live solve brought up to date equals a fresh one.
    let id = half.structures[half.structures.len() / 2].id.clone();
    let after = moved(&half, &id);
    let dirty: Vec<String> = after
        .sections
        .iter()
        .filter(|s| s.points.iter().any(|x| x.structure == id))
        .map(|s| s.id.clone())
        .collect();
    let mut live = mixed;
    let t = cold();
    live.update(&after, &lib, &dirty);
    let move_ms = ms(t);
    let mut plain = one;
    let t = cold();
    plain.update(&moved(&line, &id), &lib, &dirty);
    let plain_move_ms = ms(t);
    if oracle {
        assert_eq!(
            text(&after, &live),
            text(&after, &SolvedLine::solve(&after, &lib, &case))
        );
    }
    eprintln!(
        "route_parameters_on_a_country: {pylons} pylons, {} routes, {} sections ({} under several \
         sets): parameter sets {sets_ms:.1} ms, the parts {parts_ms:.1} ms ({sizes:?} sections); \
         whole solve one set {one_ms:.0} ms, one set on every route {all_ms:.0} ms, two sets \
         {mixed_ms:.0} ms; a move {plain_move_ms:.1} ms (one set), {move_ms:.1} ms (two sets)",
        half.routes.len(),
        half.sections.len(),
        sets.several().len()
    );
}

/// O17 C3's question 19: what finding the parameter sets and their parts
/// costs on a synthetic country of `OHL_BENCH_PYLONS` pylons (300 by
/// default), every other route its own set — each step timed, nothing
/// solved (a measure; the parts' equality is proved by the tests above
/// and below).
#[test]
fn route_parameter_parts_found_at_scale() {
    let pylons: usize = ohl_core::env::var("OHL_BENCH_PYLONS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(300);
    let rounds: usize = ohl_core::env::var("OHL_BENCH_ROUNDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    let mut half = country(&Settings {
        pylons,
        extent_scale: if pylons > 12_000 {
            (pylons as f64 / 12_000.0).sqrt()
        } else {
            1.0
        },
        ..Settings::default()
    })
    .unwrap()
    .line;
    let mut p = half.parameters();
    p.defaults.insulator_stiffness *= 0.25;
    for (k, r) in half.routes.iter_mut().enumerate() {
        if k % 2 == 1 {
            r.parameters = Some(p.clone());
        }
    }
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1e3;
    for _ in 0..rounds {
        let t = Instant::now();
        let sets = half.parameter_sets();
        let sets_ms = ms(t);
        let t = Instant::now();
        let parts = ohl_line::parameters::SetParts::new(&half, &sets);
        let new_ms = ms(t);
        let mut part_ms = Vec::new();
        let mut sizes = Vec::new();
        for i in 0..sets.sets.len() {
            let t = Instant::now();
            let part = parts.part(i);
            part_ms.push(ms(t));
            sizes.push(part.map_or(half.sections.len(), |p| p.line.sections.len()));
        }
        eprintln!(
            "route_parameter_parts_found_at_scale: {pylons} pylons, {} sections, {} alignments: \
             sets {sets_ms:.1} ms, the parts' index {new_ms:.1} ms, each part {part_ms:.1?} ms \
             ({sizes:?} sections)",
            half.sections.len(),
            half.alignments.len()
        );
        // Kept (question 19): the fingerprint, the sets and parts found
        // and kept, then taken again as kept (what an edit costs).
        let t = Instant::now();
        let key = ohl_line::parameters::Kept::key_of(&half);
        let key_ms = ms(t);
        let mut kept = ohl_line::parameters::Kept::default();
        let t = Instant::now();
        let found = kept.sets_and_parts(&half);
        let found_ms = ms(t);
        let t = Instant::now();
        let again = kept.sets_and_parts(&half);
        let again_ms = ms(t);
        assert_eq!(found.0, again.0);
        eprintln!(
            "route_parameter_parts_found_at_scale: kept: the fingerprint {key_ms:.1} ms ({key:x}), \
             found and kept {found_ms:.1} ms, taken as kept {again_ms:.1} ms"
        );
    }
}

/// O17 C3's question 11, the oracle over random assignments on a
/// synthetic country: random sets on random routes — the strings' stiffness,
/// the jumpers' own pull, a jumper with a cut length (which may be taut) —
/// each set solved on its part of the line gives every section the whole
/// line's result under its governing set, bit for bit: the one-shot solve,
/// a case of its own for some sections, a broken wire, and the live solve
/// after a structure moved.
#[test]
fn route_parameter_parts_solve_as_the_whole_line() {
    let lib = cables();
    let case = weather(0);
    // A small country of three routes or more, branching (shared towers).
    let base = (1..64u64)
        .map(|seed| {
            country(&Settings {
                pylons: 100,
                branching: 0.9,
                seed,
                ..Settings::default()
            })
            .unwrap()
            .line
        })
        .find(|l| l.routes.len() >= 3)
        .expect("a seed of three routes");
    let pool = {
        let own = base.parameters();
        let mut stiff = own.clone();
        stiff.defaults.insulator_stiffness *= 0.25;
        let mut pull = own.clone();
        pull.solver.jumper_loads = ohl_line::JumperLoads::Pull;
        let mut cold = own.clone();
        cold.defaults.insulator_stiffness *= 4.0;
        [own, stiff, pull, cold]
    };
    let mut smaller = 0;
    for seed in 1..=4u64 {
        let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut below = |n: usize| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x % n.max(1) as u64) as usize
        };
        let mut line = base.clone();
        for r in &mut line.routes {
            r.parameters = match below(3) {
                0 => None,
                _ => Some(pool[below(pool.len())].clone()),
            };
        }
        // Some seeds: a jumper with a cut length (may be taut).
        if seed % 3 == 0 && !line.jumpers.is_empty() {
            let k = below(line.jumpers.len());
            line.jumpers[k].length = Some(2.0);
        }
        let sets = line.parameter_sets();
        let parts = ohl_line::parameters::SetParts::new(&line, &sets);
        for i in 0..sets.sets.len() {
            if parts
                .part(i)
                .is_some_and(|p| p.line.sections.len() < line.sections.len())
            {
                smaller += 1;
            }
        }
        let whole: Vec<Vec<String>> = sets
            .sets
            .iter()
            .map(|(p, _)| {
                ohl_line::solve::solve_line(&line.with_parameters(p), &lib, &case)
                    .iter()
                    .map(|r| format!("{r:?}"))
                    .collect()
            })
            .collect();
        let mixed = ohl_line::solve::solve_line(&line, &lib, &case);
        for (k, r) in mixed.iter().enumerate() {
            assert_eq!(
                format!("{r:?}"),
                whole[sets.governing(k)][k],
                "seed {seed}: section {}",
                line.sections[k].id
            );
        }
        // A case of its own for one section in three (two seeds).
        if seed <= 2 {
            let mut cases = ohl_line::solve::LineCases::uniform(case.clone());
            for k in (0..line.sections.len()).step_by(3) {
                cases = cases.with_section(k, weather(1));
            }
            let budget = ohl_wirefe::default_fe_budget();
            let own = ohl_line::solve::solve_line_cases(&line, &lib, &cases, &budget);
            for (i, (p, _)) in sets.sets.iter().enumerate() {
                let want = ohl_line::solve::solve_line_cases(
                    &line.with_parameters(p),
                    &lib,
                    &cases,
                    &budget,
                );
                for k in (0..line.sections.len()).filter(|&k| sets.governing(k) == i) {
                    assert_eq!(
                        format!("{:?}", own[k]),
                        format!("{:?}", want[k]),
                        "seed {seed}: cases, section {}",
                        line.sections[k].id
                    );
                }
            }
            // A wire broken in a section of the last set's.
            let s = &line.sections[line.sections.len() / 2];
            let broken =
                ohl_line::solve::solve_line_broken(&line, &lib, &case, &s.id, 0, &budget).unwrap();
            for (i, (p, _)) in sets.sets.iter().enumerate() {
                let want = ohl_line::solve::solve_line_broken(
                    &line.with_parameters(p),
                    &lib,
                    &case,
                    &s.id,
                    0,
                    &budget,
                )
                .unwrap();
                for k in (0..line.sections.len()).filter(|&k| sets.governing(k) == i) {
                    assert_eq!(
                        format!("{:?}", broken[k]),
                        format!("{:?}", want[k]),
                        "seed {seed}: broken, section {}",
                        line.sections[k].id
                    );
                }
            }
        }
        // The live solve after a move: as a fresh one, and each section as
        // the whole line under its set.
        let mut live = SolvedLine::solve(&line, &lib, &case);
        let id = line.structures[(seed as usize * 7) % line.structures.len()]
            .id
            .clone();
        let after = moved(&line, &id);
        let dirty: Vec<String> = after
            .sections
            .iter()
            .filter(|s| s.points.iter().any(|x| x.structure == id))
            .map(|s| s.id.clone())
            .collect();
        live.update(&after, &lib, &dirty);
        assert_eq!(
            text(&after, &live),
            text(&after, &SolvedLine::solve(&after, &lib, &case)),
            "seed {seed}: live after a move"
        );
        let got = live.results(&after);
        let sets = after.parameter_sets();
        for (i, (p, _)) in sets.sets.iter().enumerate() {
            let want = SolvedLine::solve(&after.with_parameters(p), &lib, &case);
            let want = want.results(&after);
            for k in (0..after.sections.len()).filter(|&k| sets.governing(k) == i) {
                let id = after.sections[k].id.as_str();
                let g = got.iter().find(|x| x.0 == id).map(|x| format!("{:?}", x.1));
                let w = want
                    .iter()
                    .find(|x| x.0 == id)
                    .map(|x| format!("{:?}", x.1));
                assert_eq!(g, w, "seed {seed}: live, section {k}");
            }
        }
    }
    assert!(
        smaller > 0,
        "some set solved on a part smaller than the line"
    );
}

/// O17 C3's question 19: the parameter sets and their parts kept between
/// edits ([`ohl_line::parameters::Kept`]) equal those found again, after
/// random edits of a small branching country — structures moved, a
/// route's own set changed, a calculation option, a jumper's cut length, a
/// structure's routes — and the live solve brought up to date through
/// them gives every result bit for bit as the same live solve finding the
/// sets and parts again at each edit.
#[test]
fn route_parameter_sets_kept_equal_those_found_again() {
    let lib = cables();
    let case = weather(0);
    let base = (1..64u64)
        .map(|seed| {
            country(&Settings {
                pylons: 100,
                branching: 0.9,
                seed,
                ..Settings::default()
            })
            .unwrap()
            .line
        })
        .find(|l| l.routes.len() >= 3)
        .expect("a seed of three routes");
    let own = base.parameters();
    let mut stiff = own.clone();
    stiff.defaults.insulator_stiffness *= 0.25;
    let mut pull = own.clone();
    pull.solver.jumper_loads = ohl_line::JumperLoads::Pull;
    let pool = [own.clone(), stiff, pull];
    let same = |a: &(
        ohl_line::parameters::ParameterSets,
        Vec<Option<ohl_line::parameters::SetPart>>,
    ),
                b: &(
        ohl_line::parameters::ParameterSets,
        Vec<Option<ohl_line::parameters::SetPart>>,
    )| {
        a.0 == b.0
            && a.1.len() == b.1.len()
            && a.1.iter().zip(&b.1).all(|(x, y)| match (x, y) {
                (None, None) => true,
                (Some(x), Some(y)) => {
                    x.line == y.line && x.to_whole == y.to_whole && x.exact == y.exact
                }
                _ => false,
            })
    };
    let (mut kept_steps, mut found_steps) = (0, 0);
    for seed in 1..=2u64 {
        let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut below = |n: usize| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x % n.max(1) as u64) as usize
        };
        let mut line = base.clone();
        for (k, r) in line.routes.iter_mut().enumerate() {
            r.parameters = (k % 2 == 1).then(|| pool[1 + below(2)].clone());
        }
        let mut kept = ohl_line::parameters::Kept::default();
        let mut live = SolvedLine::solve(&line, &lib, &case);
        // The same live solve finding the sets and parts again at each
        // edit: the results bit for bit the same.
        let mut again = live.clone();
        for step in 0..10 {
            let mut dirty: Vec<String> = Vec::new();
            let op = below(6);
            match op {
                0 => {
                    let r = below(line.routes.len());
                    line.routes[r].parameters = match below(3) {
                        0 => None,
                        _ => Some(pool[below(pool.len())].clone()),
                    };
                }
                1 => {
                    line.solver.jumper_loads =
                        if line.solver.jumper_loads == ohl_line::JumperLoads::Pull {
                            ohl_line::JumperLoads::default()
                        } else {
                            ohl_line::JumperLoads::Pull
                        };
                }
                2 if !line.jumpers.is_empty() => {
                    let j = below(line.jumpers.len());
                    line.jumpers[j].length = match line.jumpers[j].length {
                        Some(_) => None,
                        None => Some(2.0),
                    };
                }
                3 => {
                    // A structure's routes: one of another route too.
                    let k = below(line.structures.len());
                    let r = line.routes[below(line.routes.len())].id.clone();
                    if !line.structures[k].routes.contains(&r) {
                        line.structures[k].routes.push(r);
                    }
                }
                _ => {
                    // A move: the sets and parts kept.
                    let k = below(line.structures.len());
                    let id = line.structures[k].id.clone();
                    line = moved(&line, &id);
                    dirty = line
                        .sections
                        .iter()
                        .filter(|s| s.points.iter().any(|p| p.structure == id))
                        .map(|s| s.id.clone())
                        .collect();
                }
            }
            let before = ohl_line::parameters::Kept::key_of(&line);
            let k1 = kept.sets_and_parts(&line);
            let k2 = ohl_line::parameters::Kept::default().sets_and_parts(&line);
            assert!(same(&k1, &k2), "seed {seed} step {step}: kept differ");
            assert_eq!(before, ohl_line::parameters::Kept::key_of(&line));
            if dirty.is_empty() {
                found_steps += 1;
                dirty = line.sections.iter().map(|s| s.id.clone()).collect();
            } else {
                kept_steps += 1;
            }
            live.update(&line, &lib, &dirty);
            again.forget_kept();
            again.update(&line, &lib, &dirty);
            assert_eq!(
                text(&line, &live),
                text(&line, &again),
                "seed {seed} step {step} (edit {op}): the live solve"
            );
        }
    }
    eprintln!("kept through {kept_steps} moves, found again after {found_steps} other edits");
    assert!(kept_steps >= 4 && found_steps >= 4);
}

/// The largest difference between two solves of `line`, m (clamps, spans'
/// low and middle points; jumpers' low points and sags), and how many spans' low points lie
/// higher in `a` than in `b` (less sag: the unsafe side for a clearance
/// below the wire) and lower.
fn solve_difference(line: &Line, a: &SolvedLine, b: &SolvedLine) -> (f64, f64, usize, usize) {
    let mut most: f64 = 0.0;
    let mut jumpers: f64 = 0.0;
    let (mut higher, mut lower) = (0, 0);
    let d = |p: &[f64; 3], q: &[f64; 3]| (0..3).map(|k| (p[k] - q[k]).abs()).fold(0.0, f64::max);
    for ((_, x), (_, y)) in a.results(line).iter().zip(b.results(line)) {
        let (Ok(x), Ok(y)) = (x, y) else { continue };
        for (p, q) in x.clamps.iter().zip(&y.clamps) {
            most = most.max(d(p, q));
        }
        // (Not the polylines' points: their number may differ.)
        for (s, t) in x.spans.iter().zip(&y.spans) {
            most = most.max(d(&s.low_point, &t.low_point));
            most = most.max(d(&s.mid_point, &t.mid_point));
            if s.low_point[2] > t.low_point[2] {
                higher += 1;
            } else if s.low_point[2] < t.low_point[2] {
                lower += 1;
            }
        }
    }
    for ((_, x), (_, y)) in a.jumper_results(line).iter().zip(b.jumper_results(line)) {
        let (Ok(x), Ok(y)) = (x, y) else { continue };
        jumpers = jumpers.max(d(&x.low_point, &y.low_point));
        jumpers = jumpers.max((x.sag - y.sag).abs());
    }
    (most, jumpers, higher, lower)
}

/// The first section or jumper whose result differs between `a` and `b`.
fn first_differing(line: &Line, a: &SolvedLine, b: &SolvedLine) -> Option<String> {
    for ((id, x), (_, y)) in a.results(line).iter().zip(b.results(line)) {
        if format!("{x:?}") != format!("{y:?}") {
            return Some(format!("section {id}"));
        }
    }
    for ((id, x), (_, y)) in a.jumper_results(line).iter().zip(b.jumper_results(line)) {
        if format!("{x:?}") != format!("{y:?}") {
            return Some(format!("jumper {id}"));
        }
    }
    None
}

/// O17 C3's question 21, a trace: the live solve brought up to date after
/// a route's own set, a calculation option or a jumper changed, against a
/// fresh solve of the same line (and one with every memo forgotten), on
/// the small branching country of the kept-sets test; with the jumpers'
/// pull in the sets taken and without it (`OHL_TRACE_PULL=0`).
#[test]
#[ignore = "a trace (C3's question 21): --ignored --nocapture"]
fn live_solve_after_a_parameter_change_against_a_fresh_one() {
    let with_pull = std::env::var("OHL_TRACE_PULL").map_or(true, |v| v != "0");
    // The jumper edit: its length set and taken off (default), or its sag.
    let by_sag = std::env::var("OHL_TRACE_JUMPER").is_ok_and(|v| v == "sag");
    // Without the routes' own sets (`OHL_TRACE_SETS=0`): the line's
    // insulator stiffness changed in their place.
    let sets = std::env::var("OHL_TRACE_SETS").map_or(true, |v| v != "0");
    let lib = cables();
    let case = weather(0);
    let base = (1..64u64)
        .map(|seed| {
            country(&Settings {
                pylons: 100,
                branching: 0.9,
                seed,
                ..Settings::default()
            })
            .unwrap()
            .line
        })
        .find(|l| l.routes.len() >= 3)
        .expect("a seed of three routes");
    let own = base.parameters();
    let mut stiff = own.clone();
    stiff.defaults.insulator_stiffness *= 0.25;
    let mut pull = own.clone();
    pull.solver.jumper_loads = ohl_line::JumperLoads::Pull;
    let pool = if with_pull {
        vec![own.clone(), stiff, pull]
    } else {
        vec![own.clone(), stiff.clone(), stiff]
    };
    let (mut live_s, mut fresh_s) = (0.0, 0.0);
    // Per kind of edit: steps, the live update's and the fresh solve's
    // seconds.
    let mut per_edit = [(0usize, 0.0f64, 0.0f64); 5];
    let mut worst: f64 = 0.0;
    for seed in 1..=4u64 {
        let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut below = |n: usize| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x % n.max(1) as u64) as usize
        };
        let mut line = base.clone();
        for (k, r) in line.routes.iter_mut().enumerate() {
            r.parameters = (sets && k % 2 == 1).then(|| pool[1 + below(2)].clone());
        }
        let mut live = SolvedLine::solve(&line, &lib, &case);
        for step in 0..12 {
            let mut dirty: Vec<String> = Vec::new();
            let mut edited: Option<usize> = None;
            let op = below(5);
            match op {
                0 if !sets => {
                    line.defaults.insulator_stiffness *= if below(2) == 0 { 0.5 } else { 2.0 };
                }
                0 => {
                    let r = below(line.routes.len());
                    line.routes[r].parameters = match below(3) {
                        0 => None,
                        _ => Some(pool[below(pool.len())].clone()),
                    };
                }
                1 if with_pull => {
                    line.solver.jumper_loads =
                        if line.solver.jumper_loads == ohl_line::JumperLoads::Pull {
                            ohl_line::JumperLoads::default()
                        } else {
                            ohl_line::JumperLoads::Pull
                        };
                }
                1 => {
                    line.defaults.insulator_stiffness *= if step % 2 == 0 { 0.5 } else { 2.0 };
                }
                2 if !line.jumpers.is_empty() => {
                    let j = below(line.jumpers.len());
                    edited = Some(j);
                    if by_sag {
                        line.jumpers[j].length = None;
                        line.jumpers[j].sag = Some(match line.jumpers[j].sag {
                            Some(s) if s < 1.2 => 1.5,
                            _ => 1.0,
                        });
                    } else {
                        line.jumpers[j].length = match line.jumpers[j].length {
                            Some(_) => None,
                            None => Some(2.0),
                        };
                    }
                }
                _ => {
                    let k = below(line.structures.len());
                    let id = line.structures[k].id.clone();
                    line = moved(&line, &id);
                    dirty = line
                        .sections
                        .iter()
                        .filter(|s| s.points.iter().any(|p| p.structure == id))
                        .map(|s| s.id.clone())
                        .collect();
                }
            }
            if dirty.is_empty() {
                dirty = line.sections.iter().map(|s| s.id.clone()).collect();
            }
            let t = Instant::now();
            live.update(&line, &lib, &dirty);
            let updated = t.elapsed().as_secs_f64();
            live_s += updated;
            let t = Instant::now();
            let fresh = SolvedLine::solve(&line, &lib, &case);
            let solved = t.elapsed().as_secs_f64();
            fresh_s += solved;
            per_edit[op].0 += 1;
            per_edit[op].1 += updated;
            per_edit[op].2 += solved;
            ohl_line::solve::forget_solves();
            let scratch = SolvedLine::solve(&line, &lib, &case);
            let memo_same = text(&line, &fresh) == text(&line, &scratch);
            if !memo_same {
                // Which result, and whether a jumper at the jumper edited.
                let what = first_differing(&line, &fresh, &scratch).unwrap_or_default();
                let near = edited.zip(what.strip_prefix("jumper ")).map(|(j, id)| {
                    let e = &line.jumpers[j];
                    let o = line.jumpers.iter().find(|x| x.id == id).unwrap();
                    (e.id == o.id, o.points().any(|p| e.points().any(|q| q == p)))
                });
                eprintln!(
                    "  fresh with memos differs from scratch at {what} \
                     (the jumper edited {:?}: (itself, sharing a point))",
                    near
                );
            }
            let pulls = ohl_line::solve::needs_pull(&line)
                || line.routes.iter().any(|r| {
                    r.parameters
                        .as_ref()
                        .is_some_and(|p| p.solver.jumper_loads == ohl_line::JumperLoads::Pull)
                });
            let same = text(&line, &live) == text(&line, &scratch);
            let (most, jumpers, higher, lower) = solve_difference(&line, &live, &scratch);
            let first = first_differing(&line, &live, &scratch).unwrap_or_default();
            worst = worst.max(most);
            eprintln!(
                "seed {seed} step {step:2} edit {op}: pull taken {pulls:5}, bit for bit {same:5}, \
                 live vs scratch: sections {most:.2e} m, jumpers {jumpers:.2e} m \
                 (first {first}), low points live higher {higher} lower {lower}; \
                 fresh = forgotten memos {memo_same}"
            );
        }
    }
    eprintln!(
        "pull {with_pull}: largest {worst:.2e} m; live updates {live_s:.2} s, fresh solves {fresh_s:.2} s"
    );
    for (op, (n, u, f)) in per_edit.iter().enumerate() {
        eprintln!("edit {op}: {n} steps, live updates {u:.2} s, fresh solves {f:.2} s");
    }
}

/// A small branching country (100 pylons): the `nth` seed giving three
/// routes or more (the first: the country of the traces of C3's questions
/// 19 and 21).
fn branching_country(nth: usize) -> Line {
    (1..64u64)
        .map(|seed| {
            country(&Settings {
                pylons: 100,
                branching: 0.9,
                seed,
                ..Settings::default()
            })
            .unwrap()
            .line
        })
        .filter(|l| l.routes.len() >= 3)
        .nth(nth)
        .expect("a seed of three routes")
}

/// `line` solved afresh: [`SolvedLine::solve`], with what the update did.
fn afresh(
    line: &Line,
    lib: &ohl_cables::Library,
    case: &ohl_weather::WeatherCase,
) -> (SolvedLine, ohl_line::incremental::Update) {
    let mut solved = SolvedLine::empty(case);
    let all: Vec<String> = line.sections.iter().map(|s| s.id.clone()).collect();
    let u = solved.update(line, lib, &all);
    (solved, u)
}

/// O17 C3's question 21, recommendation 1 (decision 2026-12-11; built in
/// part 2e, measured, not kept: question 23), a trace: the live solve
/// brought up to date with the sections the session solves again
/// ([`ohl_line::diff::sections_to_solve_again`], not every section as the
/// trace of part 2d took them) after a route's own set, a calculation
/// option or the line's default values changed, against a solve from
/// scratch (every memo forgotten); and a fresh solve against it. Moves at
/// structures carrying jumpers between, the jumpers' pull taken; in the
/// second round a jumper's sag changed before (what a fresh solve may
/// still differ in: a jumper's cut length kept under a key without the
/// other jumpers on its end sections, recommendation 2).
///
/// A country of its own (the second seed): written when the kept cut
/// lengths' key left the other jumpers out, so that another test's jumper
/// edits on the same country reached this one's through it — no more
/// since recommendation 2 (2026-12-11,
/// [`a_jumper_edit_leaves_no_trace_in_the_other_jumpers_cuts`]).
#[test]
#[ignore = "a trace (C3's question 21): --ignored --nocapture"]
fn live_solve_after_a_parameter_change_with_the_sessions_sections() {
    let lib = cables();
    let case = weather(0);
    let base = branching_country(1);
    let own = base.parameters();
    let mut stiff = own.clone();
    stiff.defaults.insulator_stiffness *= 0.25;
    let mut pull = own.clone();
    pull.solver.jumper_loads = ohl_line::JumperLoads::Pull;
    let pool = [own.clone(), stiff, pull];
    // The structures a jumper hangs on: the moves'.
    let mut at_jumpers: Vec<String> = base
        .jumpers
        .iter()
        .flat_map(|j| j.points().map(|p| p.structure.clone()))
        .collect();
    at_jumpers.sort();
    at_jumpers.dedup();
    let (mut steps, mut updated_same, mut fresh_same) = (0, 0, 0);
    for sag in [false, true] {
        let mut x: u64 = 0x5EED_0021;
        let mut below = |n: usize| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x % n.max(1) as u64) as usize
        };
        let mut line = base.clone();
        for (k, r) in line.routes.iter_mut().enumerate() {
            r.parameters = (k % 2 == 1).then(|| pool[1 + below(2)].clone());
        }
        line.solver.jumper_loads = ohl_line::JumperLoads::Pull;
        ohl_line::solve::forget_solves();
        let mut live = SolvedLine::solve(&line, &lib, &case);
        let mut jumper_edited = false;
        // 0 a route's set, 1 the pull, 2 a jumper's sag, 3 a move, 4 ice
        // and wind per stretched or unstretched metre, 5 the strings'
        // stiffness of the line.
        let ops: &[usize] = if sag {
            &[3, 4, 2, 3, 5, 3, 0]
        } else {
            &[3, 3, 0, 3, 3, 4, 3, 5, 1]
        };
        for (step, &op) in ops.iter().enumerate() {
            let before = line.clone();
            match op {
                0 => {
                    let r = 1 + 2 * below(line.routes.len() / 2);
                    line.routes[r].parameters = match &line.routes[r].parameters {
                        Some(p) if *p == pool[1] => Some(pool[2].clone()),
                        _ => Some(pool[1].clone()),
                    };
                }
                1 => {
                    line.solver.jumper_loads =
                        if line.solver.jumper_loads == ohl_line::JumperLoads::Pull {
                            ohl_line::JumperLoads::default()
                        } else {
                            ohl_line::JumperLoads::Pull
                        };
                }
                2 => {
                    let j = below(line.jumpers.len());
                    line.jumpers[j].length = None;
                    line.jumpers[j].sag = Some(match line.jumpers[j].sag {
                        Some(s) if s < 1.2 => 1.5,
                        _ => 1.0,
                    });
                    jumper_edited = true;
                }
                4 => {
                    line.solver.loads_per = match line.solver.loads_per {
                        ohl_line::LoadsPer::Stretched => ohl_line::LoadsPer::Unstretched,
                        _ => ohl_line::LoadsPer::Stretched,
                    };
                }
                5 => line.defaults.insulator_stiffness *= 0.5,
                _ => {
                    let id = &at_jumpers[below(at_jumpers.len())];
                    line = moved(&line, id);
                }
            }
            let dirty: Vec<String> = ohl_line::diff::sections_to_solve_again(&before, &line)
                .into_iter()
                .collect();
            live.update(&line, &lib, &dirty);
            if matches!(op, 2 | 3) {
                continue;
            }
            let (fresh, _) = afresh(&line, &lib, &case);
            ohl_line::solve::forget_solves();
            let scratch = SolvedLine::solve(&line, &lib, &case);
            let same = text(&line, &live) == text(&line, &scratch);
            let fresh_is = text(&line, &fresh) == text(&line, &scratch);
            steps += 1;
            updated_same += usize::from(same);
            fresh_same += usize::from(fresh_is);
            let (most, jumpers, _, _) = solve_difference(&line, &live, &scratch);
            eprintln!(
                "sag {sag} step {step} (edit {op}, {} sections to solve again): brought up to \
                 date bit for bit as scratch {same} (sections {most:.2e} m, jumpers \
                 {jumpers:.2e} m, first {}); afresh {fresh_is}; a jumper's sag edited before \
                 {jumper_edited}",
                dirty.len(),
                first_differing(&line, &live, &scratch).unwrap_or_default()
            );
        }
    }
    eprintln!(
        "bit for bit as scratch: brought up to date {updated_same}, afresh {fresh_same}, of \
         {steps} parameter steps"
    );
}

/// The time of the live solve after a route's own set and after a
/// calculation option changed: brought up to date, and solved afresh
/// (question 21's recommendation 1, built in part 2e and not kept:
/// question 23), on the small branching country, or on the synthetic
/// country of `OHL_BENCH_PYLONS` pylons; every other route a set of its
/// own (the strings' stiffness a quarter of the line's), the jumpers' pull
/// taken with `OHL_BENCH_PULL=1`. The route's set: the second route's
/// stiffness changed again; the option: the ice and wind per unstretched
/// metre. The sections to solve again as the session finds them; the memos
/// kept as the application keeps them (`OHL_BENCH_ROUNDS` rounds, default
/// 2: the first brought up to date first, the second afresh first, and so
/// on).
///
/// ```bash
/// OHL_BENCH_PYLONS=12000 cargo test --profile bench-fast -p ohl-synth \
///   live_solve_afresh_times -- --ignored --nocapture
/// ```
#[test]
#[ignore = "a benchmark (C3's question 21): --ignored --nocapture"]
fn live_solve_afresh_times() {
    let var = |name: &str| -> Option<usize> {
        ohl_core::env::var(name).ok().and_then(|s| s.parse().ok())
    };
    let pylons = var("OHL_BENCH_PYLONS");
    let rounds = var("OHL_BENCH_ROUNDS").unwrap_or(2);
    let pull = var("OHL_BENCH_PULL") == Some(1);
    let mut line = match pylons {
        Some(pylons) => {
            country(&Settings {
                pylons,
                extent_scale: if pylons > 12_000 {
                    (pylons as f64 / 12_000.0).sqrt()
                } else {
                    1.0
                },
                ..Settings::default()
            })
            .unwrap()
            .line
        }
        None => branching_country(0),
    };
    let lib = cables();
    let case = weather(0);
    if pull {
        line.solver.jumper_loads = ohl_line::JumperLoads::Pull;
    }
    let mut stiff = line.parameters();
    stiff.defaults.insulator_stiffness *= 0.25;
    for (k, r) in line.routes.iter_mut().enumerate() {
        if k % 2 == 1 {
            r.parameters = Some(stiff.clone());
        }
    }
    let t = Instant::now();
    let live = SolvedLine::solve(&line, &lib, &case);
    eprintln!(
        "{} sections, {} routes, the pull taken {pull}: solved in {:.2} s",
        line.sections.len(),
        line.routes.len(),
        t.elapsed().as_secs_f64()
    );
    let mut set = line.clone();
    let mut other = stiff.clone();
    other.defaults.insulator_stiffness *= 2.0;
    set.routes[1].parameters = Some(other);
    let mut option = line.clone();
    option.solver.loads_per = ohl_line::LoadsPer::Unstretched;
    for (name, after) in [("a route's set", &set), ("the option", &option)] {
        let dirty: Vec<String> = ohl_line::diff::sections_to_solve_again(&line, after)
            .into_iter()
            .collect();
        for round in 0..rounds {
            for way in [round % 2, 1 - round % 2] {
                if way == 0 {
                    let mut s = live.clone();
                    let t = Instant::now();
                    let u = s.update(after, &lib, &dirty);
                    eprintln!(
                        "{name} ({} sections to solve again), round {round}: brought up to \
                         date in {:.2} s ({} sections, {} jumpers solved)",
                        dirty.len(),
                        t.elapsed().as_secs_f64(),
                        u.solved,
                        u.jumpers
                    );
                } else {
                    let t = Instant::now();
                    let (_, u) = afresh(after, &lib, &case);
                    eprintln!(
                        "{name}, round {round}: afresh in {:.2} s ({} sections, {} jumpers \
                         solved)",
                        t.elapsed().as_secs_f64(),
                        u.solved,
                        u.jumpers
                    );
                }
            }
        }
    }
}

/// `text` (one wire entry) with its mass per length 25 % larger.
fn heavier(text: &str) -> String {
    text.lines()
        .map(
            |l| match l.trim_start().strip_prefix("mass_per_length = \"") {
                Some(rest) => {
                    let (num, unit) = rest.split_once(' ').expect("a value and a unit");
                    let v: f64 = num.parse().expect("a number");
                    format!("mass_per_length = \"{} {unit}", v * 1.25)
                }
                None => l.to_owned(),
            },
        )
        .collect::<Vec<_>>()
        .join("\n")
}

/// O17, C3's question 16: library sets per route. The wires every section
/// and jumper uses are given a heavier version in a route library set,
/// taken by random routes (with random parameter sets on some): each
/// section solves bit for bit as the whole line read alone with its
/// governing set's library — the model's library, or the release with the
/// heavier wires under their own ids (no qualified id, no route set) —
/// and one set on every route as the line read alone with it.
#[test]
fn route_library_sets_solve_as_each_route_read_alone() {
    use ohl_line::route_libraries::{RouteLibraries, RouteLibrary};
    use ohl_session::country;
    let case = weather(0);
    let base = (1..64u64)
        .map(|seed| {
            country(&Settings {
                pylons: 100,
                branching: 0.9,
                seed,
                ..Settings::default()
            })
            .unwrap()
            .line
        })
        .find(|l| l.routes.len() >= 3)
        .expect("a seed of three routes");
    let file = "acsr-examples.ohlw";
    let text = std::fs::read_to_string(root().join("libraries/cables").join(file)).unwrap();
    let used: std::collections::BTreeSet<String> = base
        .sections
        .iter()
        .map(|s| s.cable.clone())
        .chain(base.jumpers.iter().map(|j| j.cable.clone()))
        .collect();
    // The release: every wire in use heavier; as the route entries and as
    // the release's file read alone.
    let mut alone_text = text.clone();
    let mut union = cables();
    let mut qualified = std::collections::BTreeMap::new();
    for id in &used {
        let one = heavier(&country::only_entry(file, &text, id).unwrap());
        let version = country::entries(file, &one).unwrap()[0].version.clone();
        let e = country::RouteEntry {
            kind: "cables".into(),
            file: file.into(),
            entry: id.clone(),
            version,
            text: one.clone(),
            routes: Vec::new(),
        };
        let (name, renamed) = e.engine_file().unwrap();
        union.add_toml(Path::new(&name), &renamed).unwrap();
        qualified.insert(id.clone(), e.qualified());
        alone_text = country::with_entry(Some(&alone_text), &one, id).unwrap();
    }
    let mut alone = ohl_cables::Library::default();
    alone.add_toml(Path::new(file), &alone_text).unwrap();
    let plain = |l: &ohl_cables::Library| -> Vec<String> {
        ohl_line::solve::solve_line(&base, l, &case)
            .iter()
            .map(|r| format!("{r:?}"))
            .collect()
    };
    let (model, heavy) = (plain(&cables()), plain(&alone));
    assert_ne!(model, heavy, "the heavier wires change the shapes");
    let with_set = |routes: Vec<String>| -> Line {
        let mut line = base.clone();
        line.route_libraries = std::sync::Arc::new(RouteLibraries {
            sets: vec![RouteLibrary {
                routes,
                entries: [("cables".to_owned(), qualified.clone())].into(),
                words: String::new(),
            }],
            ..RouteLibraries::default()
        });
        line
    };
    // One set on every route: the line read alone with it, bit for bit.
    let every = with_set(base.routes.iter().map(|r| r.id.clone()).collect());
    let got: Vec<String> = ohl_line::solve::solve_line(&every, &union, &case)
        .iter()
        .map(|r| format!("{r:?}"))
        .collect();
    assert_eq!(got, heavy, "one set on every route");
    // No route on it: as before, bit for bit.
    let none = with_set(Vec::new());
    let got: Vec<String> = ohl_line::solve::solve_line(&none, &union, &case)
        .iter()
        .map(|r| format!("{r:?}"))
        .collect();
    assert_eq!(got, model, "a set no route takes");
    for seed in 1..=4u64 {
        let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut below = |n: usize| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x % n.max(1) as u64) as usize
        };
        let routes: Vec<String> = base
            .routes
            .iter()
            .filter(|_| below(2) == 0)
            .map(|r| r.id.clone())
            .collect();
        let line = with_set(routes.clone());
        let sets = line.parameter_sets();
        let mixed = ohl_line::solve::solve_line(&line, &union, &case);
        let mut on_set = 0;
        for (k, r) in mixed.iter().enumerate() {
            let lib = sets.sets[sets.governing(k)].0.library;
            let want = if lib == 0 { &model[k] } else { &heavy[k] };
            on_set += usize::from(lib != 0);
            assert_eq!(
                &format!("{r:?}"),
                want,
                "seed {seed}: section {} (routes {routes:?})",
                line.sections[k].id
            );
        }
        eprintln!(
            "seed {seed}: {} of {} routes on the set, {on_set} of {} sections, {} solved under both",
            routes.len(),
            line.routes.len(),
            line.sections.len(),
            sets.several().len()
        );
    }
}

/// O17, C3's question 16, measured: a whole solve of a synthetic country
/// (`OHL_BENCH_PYLONS`, 12 000 by default) with one library set (every
/// route the model's) against two (every other route on a release of
/// heavier wires), from scratch each (no memo).
#[test]
#[ignore = "benchmark: run optimised with --ignored --nocapture"]
fn bench_route_library_sets() {
    use ohl_line::route_libraries::{RouteLibraries, RouteLibrary};
    use ohl_session::country;
    let pylons: usize = std::env::var("OHL_BENCH_PYLONS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(12_000);
    let line = country(&Settings {
        pylons,
        ..Settings::default()
    })
    .unwrap()
    .line;
    let case = weather(0);
    let file = "acsr-examples.ohlw";
    let text = std::fs::read_to_string(root().join("libraries/cables").join(file)).unwrap();
    let used: std::collections::BTreeSet<String> = line
        .sections
        .iter()
        .map(|s| s.cable.clone())
        .chain(line.jumpers.iter().map(|j| j.cable.clone()))
        .collect();
    let mut union = cables();
    let mut qualified = std::collections::BTreeMap::new();
    for id in &used {
        let one = heavier(&country::only_entry(file, &text, id).unwrap());
        let e = country::RouteEntry {
            kind: "cables".into(),
            file: file.into(),
            entry: id.clone(),
            version: country::entries(file, &one).unwrap()[0].version.clone(),
            text: one,
            routes: Vec::new(),
        };
        let (name, renamed) = e.engine_file().unwrap();
        union.add_toml(Path::new(&name), &renamed).unwrap();
        qualified.insert(id.clone(), e.qualified());
    }
    let mut two = line.clone();
    two.route_libraries = std::sync::Arc::new(RouteLibraries {
        sets: vec![RouteLibrary {
            routes: line
                .routes
                .iter()
                .step_by(2)
                .map(|r| r.id.clone())
                .collect(),
            entries: [("cables".to_owned(), qualified)].into(),
            words: String::new(),
        }],
        ..RouteLibraries::default()
    });
    let sets = two.parameter_sets();
    let parts = ohl_line::parameters::SetParts::new(&two, &sets);
    let sizes: Vec<usize> = (0..sets.sets.len())
        .map(|i| {
            parts
                .part(i)
                .map_or(two.sections.len(), |p| p.line.sections.len())
        })
        .collect();
    let t = Instant::now();
    let a = ohl_line::solve::solve_line(&line, &union, &case);
    let one_s = t.elapsed().as_secs_f64();
    let t = Instant::now();
    let b = ohl_line::solve::solve_line(&two, &union, &case);
    let two_s = t.elapsed().as_secs_f64();
    let failed = |v: &[Result<ohl_line::solve::SectionShape, ohl_line::LineError>]| {
        v.iter().filter(|r| r.is_err()).count()
    };
    eprintln!(
        "{pylons} pylons, {} routes, {} sections: one library set {one_s:.1} s ({} failed), two \
         sets {two_s:.1} s ({} failed; parts {sizes:?} sections, {} under both)",
        line.routes.len(),
        line.sections.len(),
        failed(&a),
        failed(&b),
        sets.several().len()
    );
    // C3's question 24: the readers' line (each section's wire as its
    // route's set reads it) and the structure loads (one load case, its
    // weather this case), one set against two.
    let t = Instant::now();
    let read = two.reading_wires();
    let read_ms = t.elapsed().as_secs_f64() * 1000.0;
    let renamed = read
        .sections
        .iter()
        .zip(&two.sections)
        .filter(|(a, b)| a.cable != b.cable)
        .count();
    drop(read);
    let mut lc = ohl_loads::default_load_cases().cases;
    lc.truncate(1);
    lc[0].weather = case.name.clone();
    let budget = ohl_loads::default_budget();
    let loads = |l: &ohl_line::Line| -> (f64, usize) {
        let t = Instant::now();
        let r = ohl_loads::structure_loads(l, &union, std::slice::from_ref(&case), &lc, &budget);
        let n = r.map_or(0, |v| v.iter().map(|c| c.loads.len()).sum());
        (t.elapsed().as_secs_f64(), n)
    };
    let (l1, n1) = loads(&line);
    let (l2, n2) = loads(&two);
    eprintln!(
        "readers' line with two sets {read_ms:.1} ms ({renamed} sections on the heavier wires); \
         structure loads (one case): one set {l1:.1} s ({n1} loads), two sets {l2:.1} s ({n2} loads)"
    );
}

/// O17, C3's question 16, measured: a commit (a structure moved and
/// committed, the median of 20) in a project of a synthetic country
/// (`OHL_BENCH_PYLONS`, 12 000 by default) with one library set, then the
/// routes' library entries put (every other route on a release of heavier
/// wires: two sets) and the same commits again; the pins' update timed too.
#[test]
#[ignore = "benchmark: run optimised with --ignored --nocapture"]
fn bench_route_library_sets_commit() {
    use ohl_session::{Command, Session, country};
    let pylons: usize = std::env::var("OHL_BENCH_PYLONS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(12_000);
    let c = country(&Settings {
        pylons,
        ..Settings::default()
    })
    .unwrap();
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-q16-bench-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("p.ohl");
    crate::project::write_project(&c, &path, "ana").unwrap();
    let mut s = Session::open(&path).unwrap();
    let ids: Vec<String> = s.line().structures.iter().map(|x| x.id.clone()).collect();
    let mut k = 0usize;
    let mut commits = |s: &mut Session| -> f64 {
        let mut times = Vec::new();
        for _ in 0..20 {
            let id = ids[(k * 7919) % ids.len()].clone();
            let p = s.line().structure(&id).unwrap().position;
            let dx = if k.is_multiple_of(2) { 0.01 } else { -0.01 };
            k += 1;
            let t = Instant::now();
            s.apply(
                "ana",
                Command::MoveStructure {
                    id: id.clone(),
                    position: [p[0] + dx, p[1], p[2]],
                },
            )
            .unwrap();
            s.commit("ana", &format!("move {k}")).unwrap();
            times.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        times.sort_by(f64::total_cmp);
        times[times.len() / 2]
    };
    let one = commits(&mut s);
    // Every other route on heavier wires: one entry per wire in use, kept
    // once, naming those routes.
    let file = "acsr-examples.ohlw";
    let text = std::fs::read_to_string(root().join("libraries/cables").join(file)).unwrap();
    let routes: Vec<String> = s
        .line()
        .routes
        .iter()
        .step_by(2)
        .map(|r| r.id.clone())
        .collect();
    let used: std::collections::BTreeSet<String> =
        s.line().sections.iter().map(|x| x.cable.clone()).collect();
    let mut entries = Vec::new();
    for id in &used {
        let Ok(only) = country::only_entry(file, &text, id) else {
            continue;
        };
        let one = heavier(&only);
        let e = country::RouteEntry {
            kind: "cables".into(),
            file: file.into(),
            entry: id.clone(),
            version: country::entries(file, &one).unwrap()[0].version.clone(),
            text: one,
            routes: routes.clone(),
        };
        entries.push((e.id(), Some(e)));
    }
    let t = Instant::now();
    s.library_pins_update_with("ana", &[], &entries, &Default::default(), "bench")
        .unwrap();
    let pins = t.elapsed().as_secs_f64();
    let sets = s.line().route_libraries.sets.len();
    let two = commits(&mut s);
    std::fs::remove_dir_all(&dir).ok();
    eprintln!(
        "{} structures, {} routes: a commit {one:.0} ms with one library set; the routes' \
         entries put ({} entries, {sets} set(s) beyond the model's) in {pins:.2} s; a commit \
         {two:.0} ms with two sets",
        ids.len(),
        s.line().routes.len(),
        entries.len()
    );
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

/// O17's question 28 (the jumpers' rod solve, decided 2026-12-11), a
/// benchmark and the results' digests before and after: the example
/// lines solved in each of their weather cases (every result's `Debug`
/// text, digested per line), then a synthetic country of
/// `OHL_BENCH_PYLONS` pylons (2 000 by default; at the density of 12 000,
/// as the one-model measures) solved in its first weather case from
/// scratch (every memo forgotten: as when a model is opened; the jumpers
/// cut), again with the memos kept (the cuts kept), and a third time from
/// scratch; the first solve's digest. Then `OHL_BENCH_ALONE` jumpers
/// (50 by default) solved one at a time on their own, inside and outside
/// the line's lookups (`OHL_BENCH_ONLY_ALONE`: that alone). One line per
/// figure.
///
/// ```bash
/// OHL_BENCH_PYLONS=12000 cargo test --profile bench-fast -p ohl-synth \
///   opening_solve_benchmark -- --ignored --nocapture
/// ```
#[test]
#[ignore = "a benchmark (O17's question 28): --ignored --nocapture"]
fn opening_solve_benchmark() {
    let lib = cables();
    let examples = [
        (
            "examples/synthetic-line/synthetic-line.ohl.json",
            "examples/synthetic-line/weather-cases.ohlwc",
        ),
        (
            "examples/synthetic-line/synthetic-line-typed.ohl.json",
            "examples/synthetic-line/weather-cases.ohlwc",
        ),
        (
            "examples/synthetic-line/crossing-line.ohl.json",
            "examples/synthetic-line/weather-cases.ohlwc",
        ),
        (
            "examples/lightning/shielded-line.ohl.json",
            "examples/lightning/weather-cases.ohlwc",
        ),
        (
            "examples/electrical/double-circuit.ohl.json",
            "examples/synthetic-line/weather-cases.ohlwc",
        ),
    ];
    for (file, cases) in examples {
        let t = Instant::now();
        let Ok(line) = Line::load(&root().join(file)) else {
            eprintln!("example {file}: not read");
            continue;
        };
        let cases = ohl_weather::WeatherCases::load(&root().join(cases)).unwrap();
        ohl_line::solve::forget_solves();
        let mut all = String::new();
        for case in &cases.cases {
            all.push_str(&text(&line, &SolvedLine::solve(&line, &lib, case)));
        }
        eprintln!(
            "example {file}: {} cases, digest {}, {:.2} s",
            cases.cases.len(),
            digest(&all),
            t.elapsed().as_secs_f64()
        );
    }
    let pylons: usize = std::env::var("OHL_BENCH_PYLONS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2000);
    let t = Instant::now();
    let line = country(&Settings {
        pylons,
        extent_scale: (pylons as f64 / 12_000.0).sqrt(),
        ..Settings::default()
    })
    .unwrap()
    .line;
    let given_by_sag = line.jumpers.iter().filter(|j| j.sag.is_some()).count();
    eprintln!(
        "country {pylons} pylons: {} sections, {} jumpers ({given_by_sag} by their sag), made in {:.1} s",
        line.sections.len(),
        line.jumpers.len(),
        t.elapsed().as_secs_f64()
    );
    let case = weather(0);
    // (OHL_BENCH_ONLY_ALONE: the one jumper on its own alone, below.)
    let runs = if std::env::var_os("OHL_BENCH_ONLY_ALONE").is_some() {
        &[][..]
    } else {
        &["from scratch", "cuts kept", "from scratch again"][..]
    };
    for &run in runs {
        if run != "cuts kept" {
            ohl_line::solve::forget_solves();
        }
        let t = Instant::now();
        let solved = SolvedLine::solve(&line, &lib, &case);
        let secs = t.elapsed().as_secs_f64();
        eprintln!(
            "country {pylons} pylons, first case {run}: {secs:.2} s, digest {}",
            digest(&text(&line, &solved))
        );
    }
    // One jumper solved on its own outside a solve's lookups (as the loads'
    // reference solve and the posts' clamp moments call it), its cut kept:
    // the cut's key then looks through the line (the sections at its ends,
    // the jumpers reaching them); against the same inside the lookups, and
    // the sections' search alone.
    let solved = SolvedLine::solve(&line, &lib, &case);
    let shapes = solved.shapes(&line);
    let alone: usize = std::env::var("OHL_BENCH_ALONE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(50);
    let some: Vec<&ohl_line::Jumper> = line
        .jumpers
        .iter()
        .step_by(line.jumpers.len().div_ceil(alone.max(1)).max(1))
        .collect();
    let one = |j: &ohl_line::Jumper| {
        let _ = ohl_line::jumper::solve_one_jumper(&line, &lib, &case, &shapes, j);
    };
    let t = Instant::now();
    ohl_line::lookups::indexed(&line, Some(&lib), || some.iter().for_each(|j| one(j)));
    let inside = t.elapsed().as_secs_f64() / some.len() as f64;
    let t = Instant::now();
    some.iter().for_each(|j| one(j));
    let outside = t.elapsed().as_secs_f64() / some.len() as f64;
    let t = Instant::now();
    for j in &some {
        let ends: Vec<&ohl_line::SectionPoint> = j.points().collect();
        std::hint::black_box(line.sections_at_points(&ends));
    }
    let search = t.elapsed().as_secs_f64() / some.len() as f64;
    eprintln!(
        "country {pylons} pylons, one jumper on its own ({} of {}): inside the lookups {:.2} ms, outside {:.2} ms (the sections' search alone {:.2} ms); every jumper outside: {:.0} s",
        some.len(),
        line.jumpers.len(),
        inside * 1e3,
        outside * 1e3,
        search * 1e3,
        outside * line.jumpers.len() as f64
    );
}

/// O17's question 29 (decided 2026-12-11): the circuits and directions
/// found through indices are those searched for as before, on a branching
/// country of 300 pylons (as generated, and with every other circuit end
/// a chosen start).
#[test]
fn the_circuits_of_a_country_as_searched() {
    use ohl_line::electrical::{circuits, directions, searched};
    let mut line = country(&Settings {
        pylons: 300,
        branching: 0.9,
        seed: 7,
        ..Settings::default()
    })
    .unwrap()
    .line;
    for round in 0..2 {
        let found = circuits(&line);
        assert!(found.len() > 10, "{}", found.len());
        assert!(found == searched::circuits_searched(&line), "round {round}");
        assert!(
            directions(&line) == searched::directions_searched(&line),
            "round {round}"
        );
        line.circuit_starts = found
            .iter()
            .flat_map(|c| c.ends.iter().cloned())
            .step_by(2)
            .collect();
    }
}

/// C3's question 21, recommendation 2 (decided 2026-12-11): a jumper's
/// cut length is kept under a key holding the loads of the other jumpers
/// on the sections at its ends, so what was solved before never changes a
/// result. On the small branching country (every jumper given by its sag,
/// the jumpers' estimated loads): after two jumpers' sags changed, the
/// live solve brought up to date and a fresh solve (the memos of the line
/// before still kept) equal a solve from scratch (every memo forgotten),
/// bit for bit; the line before the edit solved again after it equals its
/// own solve from scratch — as two tests on one country solving each
/// other's lines in one process. Before, the other jumpers' cuts kept
/// from the line before were taken again (up to 1.8·10⁻⁵ m off).
#[test]
fn a_jumper_edit_leaves_no_trace_in_the_other_jumpers_cuts() {
    let lib = cables();
    let case = weather(0);
    let base = branching_country(0);
    let text_of = |line: &Line| text(line, &SolvedLine::solve(line, &lib, &case));
    ohl_line::solve::forget_solves();
    let base_scratch = text_of(&base);
    let mut edited = base.clone();
    // Two jumpers' sags, on different structures.
    let n = edited.jumpers.len();
    for k in [n / 3, 2 * n / 3] {
        edited.jumpers[k].sag = Some(1.0);
    }
    let edited_fresh = text_of(&edited);
    let mut live = SolvedLine::solve(&base, &lib, &case);
    let dirty: Vec<String> = ohl_line::diff::sections_to_solve_again(&base, &edited)
        .into_iter()
        .collect();
    live.update(&edited, &lib, &dirty);
    let base_again = text_of(&base);
    ohl_line::solve::forget_solves();
    let edited_scratch = text_of(&edited);
    assert!(
        edited_fresh == edited_scratch,
        "a fresh solve after the edit"
    );
    assert!(text(&edited, &live) == edited_scratch, "the live solve");
    assert!(base_again == base_scratch, "the line before, solved again");
    assert!(edited_scratch != base_scratch);
}

/// The jumpers solved one at a time as the loads' reference solve solves
/// them (`ohl-loads`' `reference.rs`: chunks of jumpers on threads, each
/// its own end's case) — with the line's lookups opened once and taken by
/// each thread (O17, item 14's question 31, decided 2026-12-11) — or as
/// before, every lookup searched through the line; each result's `Debug`
/// text in the line's order.
fn reference_jumpers(
    line: &Line,
    lib: &ohl_cables::Library,
    case: &ohl_weather::WeatherCase,
    shapes: &[ohl_line::solve::SectionShape],
    jumpers: &[ohl_line::Jumper],
    open: bool,
) -> Vec<String> {
    let run = || {
        let carried = ohl_line::lookups::carried();
        std::thread::scope(|scope| {
            let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
            let chunk = jumpers.len().div_ceil(threads.max(1)).max(1);
            let handles: Vec<_> = jumpers
                .chunks(chunk)
                .map(|js| {
                    let carried = carried.clone();
                    scope.spawn(move || {
                        ohl_line::lookups::carry(carried, || {
                            js.iter()
                                .map(|j| {
                                    format!(
                                        "{:?}",
                                        ohl_line::jumper::solve_one_jumper(
                                            line, lib, case, shapes, j
                                        )
                                    )
                                })
                                .collect::<Vec<_>>()
                        })
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|h| h.join().unwrap())
                .collect()
        })
    };
    if open {
        ohl_line::lookups::indexed(line, Some(lib), run)
    } else {
        ohl_line::lookups::searched(run)
    }
}

/// O17, item 14's question 31 (decided 2026-12-11): every jumper of a
/// generated country solved on its own with the line's lookups open — as
/// the loads' reference solve, the support clamps' loads and the posts'
/// clamp moments now solve them — is the jumper solved with every lookup
/// searched as before, bit for bit (a branching country of 100 pylons, its
/// cuts kept and forgotten).
#[test]
fn jumpers_on_their_own_inside_the_lookups_as_searched() {
    let lib = cables();
    let case = weather(1);
    let line = branching_country(1);
    let shapes = SolvedLine::solve(&line, &lib, &case).shapes(&line);
    let all = &line.jumpers;
    let open = reference_jumpers(&line, &lib, &case, &shapes, all, true);
    assert_eq!(open.len(), line.jumpers.len());
    assert!(open == reference_jumpers(&line, &lib, &case, &shapes, all, false));
    ohl_line::solve::forget_solves();
    assert!(open == reference_jumpers(&line, &lib, &case, &shapes, all, true));
}

/// O17, item 14's question 31, measured: a synthetic country of
/// `OHL_BENCH_PYLONS` pylons (2 000 by default, at the density of 12 000)
/// solved in its first weather case, then every jumper (or
/// `OHL_BENCH_JUMPERS` of them, spread over the line) solved on its own
/// as the loads' reference solve solves them, side by side on threads —
/// as before (every lookup searched through the line) and with the line's
/// lookups opened once and taken by each thread; the times, per jumper
/// and in all, and whether the results are the same bit for bit.
///
/// ```bash
/// OHL_BENCH_PYLONS=2000 cargo test --profile bench-fast -p ohl-synth \
///   reference_jumpers_benchmark -- --ignored --nocapture
/// ```
#[test]
#[ignore = "a benchmark (item 14's question 31): --ignored --nocapture"]
fn reference_jumpers_benchmark() {
    let lib = cables();
    let pylons: usize = std::env::var("OHL_BENCH_PYLONS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2000);
    let line = country(&Settings {
        pylons,
        extent_scale: (pylons as f64 / 12_000.0).sqrt(),
        ..Settings::default()
    })
    .unwrap()
    .line;
    let case = weather(0);
    let t = Instant::now();
    let shapes = SolvedLine::solve(&line, &lib, &case).shapes(&line);
    eprintln!(
        "country {pylons} pylons: {} sections, {} jumpers; first case {:.1} s",
        line.sections.len(),
        line.jumpers.len(),
        t.elapsed().as_secs_f64()
    );
    // Every jumper, or `OHL_BENCH_JUMPERS` spread over the line (searched,
    // each costs about 0.4 s at 2 000 pylons).
    let sample: usize = std::env::var("OHL_BENCH_JUMPERS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(line.jumpers.len())
        .clamp(1, line.jumpers.len().max(1));
    let jumpers: Vec<ohl_line::Jumper> = line
        .jumpers
        .iter()
        .step_by(line.jumpers.len() / sample)
        .take(sample)
        .cloned()
        .collect();
    let n = jumpers.len() as f64;
    let mut out = Vec::new();
    for (what, open) in [("as before (searched)", false), ("lookups open", true)] {
        let t = Instant::now();
        let r = reference_jumpers(&line, &lib, &case, &shapes, &jumpers, open);
        let s = t.elapsed().as_secs_f64();
        eprintln!(
            "the reference's jumpers {what}: {n} jumpers {s:.1} s in all, {:.2} ms per jumper \
             (threads side by side), digest {}",
            s / n * 1e3,
            digest(&r.concat())
        );
        out.push(r);
    }
    assert!(out[0] == out[1], "the same results");
}

/// O17, item 14's question 31, measured: the structure loads of a
/// synthetic country of `OHL_BENCH_PYLONS` pylons (2 000 by default, at
/// the density of 12 000) in one load case (its weather the first case):
/// the jumpers solved there on their own (on support clamps, at ends
/// where no section ends, on posts) with the line's lookups open since
/// 2026-12-11; the time (the median of three) and the results' digest.
///
/// ```bash
/// OHL_BENCH_PYLONS=2000 cargo test --profile bench-fast -p ohl-synth \
///   structure_loads_benchmark -- --ignored --nocapture
/// ```
#[test]
#[ignore = "a benchmark (item 14's question 31): --ignored --nocapture"]
fn structure_loads_benchmark() {
    let lib = cables();
    let pylons: usize = std::env::var("OHL_BENCH_PYLONS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2000);
    let line = country(&Settings {
        pylons,
        extent_scale: (pylons as f64 / 12_000.0).sqrt(),
        ..Settings::default()
    })
    .unwrap()
    .line;
    let case = weather(0);
    let mut lc = ohl_loads::default_load_cases().cases;
    lc.truncate(1);
    lc[0].weather = case.name.clone();
    let budget = ohl_loads::default_budget();
    let supported = line
        .jumpers
        .iter()
        .filter(|j| !j.supports().is_empty())
        .count();
    let mut times = Vec::new();
    let mut digests = Vec::new();
    for _ in 0..3 {
        let t = Instant::now();
        let r = ohl_loads::structure_loads(&line, &lib, std::slice::from_ref(&case), &lc, &budget)
            .unwrap();
        times.push(t.elapsed().as_secs_f64());
        digests.push(digest(&format!("{r:?}")));
    }
    eprintln!(
        "country {pylons} pylons: {} sections, {} jumpers ({supported} on support clamps); \
         structure loads (one case) {:.2} s (median of 3: {times:.2?}), digest {}",
        line.sections.len(),
        line.jumpers.len(),
        median(&mut times.clone()),
        digests[0]
    );
    assert!(digests.iter().all(|d| *d == digests[0]));
}

/// The synthetic example with lines of towers beside its main route, one
/// per name of `beside`: towers `<name>1` to `<name>5`, sections `<name>S1`
/// and `<name>S2`, a route and an alignment of its own, each 14 m farther
/// out; no jumpers, the branch apart.
fn lines_beside(names: &[&str]) -> Line {
    let mut line =
        Line::load(&root().join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap();
    line.sections
        .iter_mut()
        .find(|s| s.id == "S3")
        .unwrap()
        .points
        .remove(0);
    line.jumpers.clear();
    for (k, name) in names.iter().enumerate() {
        let out = 14.0 * (k + 1) as f64;
        let shift = |y: &mut serde_json::Value| *y = (y.as_f64().unwrap() - out).into();
        for t in 1..=5 {
            let mut v = serde_json::to_value(line.structure(&format!("T{t}")).unwrap()).unwrap();
            v["id"] = format!("{name}{t}").into();
            v["routes"] = serde_json::json!([name]);
            shift(&mut v["position"][1]);
            for list in ["points", "wires"] {
                for p in v[list].as_array_mut().unwrap() {
                    shift(&mut p["position"][1]);
                }
            }
            line.structures.push(serde_json::from_value(v).unwrap());
        }
        for from in ["S1", "S2"] {
            let mut s = line.sections.iter().find(|s| s.id == from).unwrap().clone();
            s.id = format!("{name}{from}");
            s.circuit_name = (*name).into();
            for p in &mut s.points {
                p.structure = format!("{name}{}", &p.structure[1..]);
            }
            line.sections.push(s);
        }
        line.routes
            .push(serde_json::from_value(serde_json::json!({"id": name, "name": name})).unwrap());
        for (e, t) in ["T1", "T5"].into_iter().enumerate() {
            let p = line.structure(t).unwrap().position;
            line.alignment_points.push(
                serde_json::from_value(serde_json::json!({
                    "id": format!("{name}-P{e}"), "position": [p[0], p[1] - out, p[2]]
                }))
                .unwrap(),
            );
        }
        line.alignments.push(
            serde_json::from_value(serde_json::json!({
                "id": name, "name": name, "route": name,
                "points": [format!("{name}-P0"), format!("{name}-P1")]
            }))
            .unwrap(),
        );
    }
    line
}

/// A jumper between towers `a` and `b` (their third, set 1).
fn between(line: &mut Line, id: &str, a: &str, b: &str) {
    line.jumpers.push(
        serde_json::from_value(serde_json::json!({
            "id": id, "cable": "acsr-drake-26-7",
            "from": {"structure": a, "set": 1}, "to": {"structure": b, "set": 1},
            "sag": 1.5, "temperature": 15.0
        }))
        .unwrap(),
    );
}

/// Route `route` given its own parameters: the strings a quarter as stiff.
fn own_set(line: &mut Line, route: &str) {
    let mut p = line.parameters();
    p.defaults.insulator_stiffness *= 0.25;
    line.routes
        .iter_mut()
        .find(|r| r.id == route)
        .unwrap()
        .parameters = Some(p);
}

/// Lines with a jumper whose load comes from a tower farther off, one
/// route with its own parameters: between two towers, hanging on another
/// jumper, tapped on a span, held by a string of a third tower.
fn lines_joined_by_jumpers() -> Vec<(&'static str, Line)> {
    let mut lines: Vec<(&str, Line)> = Vec::new();
    for (name, jumpers, own) in [
        ("from the set's route", vec![("J1", "U3", "T3")], "U"),
        ("to the set's route", vec![("J1", "T3", "U3")], "U"),
        (
            "two in a row, from",
            vec![("J1", "U3", "V3"), ("J2", "V3", "T3")],
            "U",
        ),
        (
            "two in a row, to",
            vec![("J1", "V3", "U3"), ("J2", "T3", "V3")],
            "U",
        ),
        (
            "the middle route",
            vec![("J1", "U3", "T3"), ("J2", "V3", "U3")],
            "U",
        ),
    ] {
        let mut line = lines_beside(&["U", "V"]);
        for (id, a, b) in jumpers {
            between(&mut line, id, a, b);
        }
        own_set(&mut line, own);
        lines.push((name, line));
    }
    // Tapped jumpers calculated once (the wire carries the jumper's
    // estimate): one hanging on the jumper between two towers, from a line
    // farther out; one from a clamp to a span of a line beside.
    let mut hanging = lines_beside(&["U", "V"]);
    hanging.solver.taps = ohl_line::TapLoads::Once;
    between(&mut hanging, "J1", "U3", "T3");
    hanging.jumpers[0].points.push(
        serde_json::from_value(
            serde_json::json!({"label": "P", "at": {"fraction": 0.3}, "object": {"kind": "clamp"}}),
        )
        .unwrap(),
    );
    hanging.jumpers.push(
        serde_json::from_value(serde_json::json!({
            "id": "J2", "cable": "acsr-drake-26-7",
            "from": {"structure": "V3", "set": 1},
            "to": {"tap": {"jumper": {"jumper": "J1", "point": "P"}}},
            "length": 18.9, "temperature": 15.0
        }))
        .unwrap(),
    );
    own_set(&mut hanging, "U");
    lines.push(("hanging on a jumper", hanging));
    let mut span = lines_beside(&["U", "V"]);
    span.solver.taps = ohl_line::TapLoads::Once;
    let s = span.sections.iter_mut().find(|s| s.id == "US1").unwrap();
    s.span_points.push(
        serde_json::from_value(serde_json::json!({
            "label": "M", "span": 2, "at": {"fraction": 0.05},
            "object": {"kind": "clamp"}
        }))
        .unwrap(),
    );
    span.jumpers.push(
        serde_json::from_value(serde_json::json!({
            "id": "J1", "cable": "acsr-drake-26-7",
            "from": {"structure": "T3", "set": 1},
            "to": {"tap": {"span": {"section": "US1", "point": "M"}}},
            "length": 19.5, "temperature": 15.0
        }))
        .unwrap(),
    );
    own_set(&mut span, "V");
    lines.push(("tapped on a span", span.clone()));
    own_set(&mut span, "U");
    lines.push(("tapped on a span, two sets", span));
    // Held by a string of the tower between its ends.
    let mut held = lines_beside(&["U", "V"]);
    let u3 = held.structures.iter_mut().find(|s| s.id == "U3").unwrap();
    let mut v = serde_json::to_value(&*u3).unwrap();
    let top = v["points"][2]["position"].clone();
    let label = v["points"][2]["label"].clone();
    let mut at = top.clone();
    at[2] = (top[2].as_f64().unwrap() - 3.0).into();
    v["wires"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({"label": "JW", "position": at}));
    v["strings"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "label": "SJ", "top": label, "wire": "JW",
            "length": 3.0, "weight": 300.0
        }));
    *u3 = serde_json::from_value(v).unwrap();
    between(&mut held, "J1", "V3", "T3");
    let mut j = serde_json::to_value(&held.jumpers[0]).unwrap();
    j.as_object_mut().unwrap().remove("sag");
    j["length"] = 28.6.into();
    j["supports"] = serde_json::json!([{"structure": "U3", "wire": "JW", "at": 0.5}]);
    held.jumpers[0] = serde_json::from_value(j).unwrap();
    own_set(&mut held, "V");
    lines.push(("held on the tower between", held));
    // Shorter than the towers are apart: it pulls its clamps together.
    let mut taut = lines_beside(&["U", "V"]);
    between(&mut taut, "J1", "U3", "T3");
    taut.jumpers[0].sag = None;
    taut.jumpers[0].length = Some(13.9);
    own_set(&mut taut, "U");
    lines.push(("taut between two towers", taut));
    for (name, line) in &lines {
        line.validate().unwrap_or_else(|e| panic!("{name}: {e}"));
    }
    lines
}

/// Each section as the whole line under its governing set, each jumper as
/// under its first end's: a jumper reaching beyond the part a set is
/// solved on keeps its load ([`ohl_line::part::solve_reads`]).
#[test]
fn route_parameter_parts_hold_the_jumpers_between_towers() {
    let lib = cables();
    let lines = lines_joined_by_jumpers();
    let mut wrong: Vec<String> = Vec::new();
    for (name, line) in lines {
        let sets = line.parameter_sets();
        let sizes: Vec<_> = {
            let parts = ohl_line::parameters::SetParts::new(&line, &sets);
            (0..sets.sets.len())
                .map(|i| parts.part(i).map(|p| p.line.sections.len()))
                .collect()
        };
        for k in 0..3 {
            let case = weather(k);
            let whole: Vec<SolvedLine> = sets
                .sets
                .iter()
                .map(|(p, _)| SolvedLine::solve(&line.with_parameters(p), &lib, &case))
                .collect();
            let mixed = SolvedLine::solve(&line, &lib, &case);
            let got = mixed.results(&line);
            for (n, s) in line.sections.iter().enumerate() {
                let want = whole[sets.governing(n)].results(&line);
                if format!("{:?}", got[n]) != format!("{:?}", want[n]) {
                    wrong.push(format!(
                        "{name}, {}, parts {sizes:?}: section {}\n   got  {:.400}\n   want {:.400}",
                        case.name,
                        s.id,
                        format!("{:?}", got[n]),
                        format!("{:?}", want[n])
                    ));
                }
            }
            for got in mixed.jumper_results(&line) {
                let id = &got.0;
                if !whole.iter().any(|w| {
                    w.jumper_results(&line)
                        .iter()
                        .any(|x| x.0 == *id && format!("{:?}", x.1) == format!("{:?}", got.1))
                }) {
                    wrong.push(format!(
                        "{name}, {}, parts {sizes:?}: jumper {id}",
                        case.name
                    ));
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// The same lines without parameters of a route: the sections of a route
/// picked as a working set, solved on what the working set keeps, are the
/// whole line's.
#[test]
fn a_working_set_holds_the_jumpers_between_towers() {
    use ohl_session::{Kind, Session, working_set::Pick};
    let lib = cables();
    let dir = crate::temp_dirs::removed_at_end(std::env::temp_dir().join(format!(
        "ohl-synth-working-set-jumpers-{}",
        std::process::id()
    )));
    std::fs::create_dir_all(&dir).unwrap();
    let (mut wrong, mut compared, mut smaller) = (Vec::new(), 0, 0);
    for (n, (name, mut line)) in lines_joined_by_jumpers().into_iter().enumerate() {
        for r in &mut line.routes {
            r.parameters = None;
        }
        let mut session = Session::open(&dir.join(format!("{n}.ohl"))).unwrap();
        session.import(&line, "ana").unwrap();
        let line = session.line().clone();
        let whole = SolvedLine::solve(&line, &lib, &weather(0));
        for route in ["main", "U", "V"] {
            let picks = [Pick::Route {
                route: route.into(),
            }];
            // A perimeter shorter than the jumpers between the towers (a
            // network's, 100 m or more, holds what these lines need by
            // itself: a longer jumper would reach beyond it).
            let e = session.extent_within(&picks, 1.0);
            let has = |k: Kind, id: &str| e.keep.contains(&(k, id.to_owned()));
            let mut part = line.clone();
            part.structures.retain(|x| has(Kind::Structure, &x.id));
            part.sections.retain(|x| has(Kind::Section, &x.id));
            part.jumpers.retain(|x| has(Kind::Jumper, &x.id));
            part.spacers.retain(|x| has(Kind::Spacer, &x.id));
            part.alignments.retain(|x| has(Kind::Alignment, &x.id));
            part.alignment_points
                .retain(|x| has(Kind::AlignmentPoint, &x.id));
            part.routes.retain(|x| has(Kind::Route, &x.id));
            smaller += usize::from(part.sections.len() < line.sections.len());
            let solved = SolvedLine::solve(&part, &lib, &weather(0));
            for (id, got) in solved.results(&part) {
                if !e.wanted.contains(&(Kind::Section, id.to_owned())) {
                    continue;
                }
                compared += 1;
                let want = whole.results(&line);
                let want = want.iter().find(|x| x.0 == id).unwrap();
                if format!("{got:?}") != format!("{:?}", want.1) {
                    wrong.push(format!(
                        "{name}, route {route}: section {id}\n   got  {:.900}\n   want {:.900}",
                        format!("{got:?}"),
                        format!("{:?}", want.1)
                    ));
                }
            }
        }
    }
    assert!(compared > 0 && smaller > 0, "{compared} {smaller}");
    assert!(
        wrong.is_empty(),
        "{} wrong of {compared}: {wrong:#?}",
        wrong.len()
    );
}
