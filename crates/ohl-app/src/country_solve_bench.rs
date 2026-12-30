// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A weather case shown with every route of a country worked on
//! (docs/development/performance.md, "A weather case solved for the
//! view"): how many sections are solved together, the time of the whole
//! line's solve and of a view's.
//!
//! ```bash
//! OHL_BENCH_FILE=/path/to/copy.ohl cargo test --profile bench-fast -p ohl-app country_solve_closures -- --ignored --nocapture
//! ```
//!
//! `country_solve_view` ticks a weather case in the window itself at several
//! distances: the time to the first shapes, to the view complete, the frames
//! meanwhile; `OHL_BENCH_WHOLE=1`: every section solved, as before
//! 2026-12-22.

use std::collections::BTreeSet;
use std::time::Instant;

use crate::model::{self, Scope, Solved, Sources, ViewPrefs};
use crate::worked_part::{Joined, WorkedPart};

/// Processor time of this process, s.
fn cpu() -> f64 {
    let out = std::process::Command::new("ps")
        .args(["-o", "cputime=", "-p", &std::process::id().to_string()])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .split(':')
        .fold(0.0, |s, x| s * 60.0 + x.parse::<f64>().unwrap_or(0.0))
}

/// Opened as the window does; `by_view`: solved for the view.
fn open(file: std::path::PathBuf, view: ViewPrefs, by_view: bool) -> model::Model {
    model::load(
        Sources {
            file,
            point_budget: 0,
            corridor: 60.0,
            view: Some(view),
            ground_later: Some(model::SAMPLED_ABOVE),
            streamed_above: Some(model::SAMPLED_ABOVE),
            first_routes: by_view,
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap()
}

/// How many sections are solved together on the network, under each
/// calculation option; the whole line solved and parts of it round the
/// middle of the network.
#[test]
#[ignore = "benchmark: run optimised with --ignored --nocapture and OHL_BENCH_FILE"]
fn country_solve_closures() {
    let Some(file) = ohl_core::env::var_os("OHL_BENCH_FILE") else {
        eprintln!("OHL_BENCH_FILE not set");
        return;
    };
    crate::country_bench::as_the_window();
    // Opened on few routes: the whole line not solved on the way.
    let m = open(
        file.into(),
        ViewPrefs {
            work_routes: vec!["none of them".into()],
            ..ViewPrefs::default()
        },
        false,
    );
    println!("load {}", crate::country_bench::load());
    let mut line: ohl_line::Line = (*m.line).clone();
    println!(
        "{} structures, {} sections, {} jumpers ({} with a cut length, {} on taps), {} spacers, \
         {} routes; {:?}",
        line.structures.len(),
        line.sections.len(),
        line.jumpers.len(),
        line.jumpers.iter().filter(|j| j.length.is_some()).count(),
        line.jumpers.iter().filter(|j| j.on_tap()).count(),
        line.spacers.len(),
        line.routes.len(),
        line.solver
    );
    let index = ohl_line::index::LineIndex::of(&line);
    let own = line.solver;
    for (what, loads, structures) in [
        ("as in the file", own.jumper_loads, own.structures),
        (
            "structures at level 3",
            own.jumper_loads,
            ohl_line::StructuresInSolve::Linear,
        ),
        (
            "structures at level 4",
            own.jumper_loads,
            ohl_line::StructuresInSolve::Full,
        ),
        (
            "the jumpers' own pull",
            ohl_line::JumperLoads::Pull,
            own.structures,
        ),
    ] {
        line.solver.jumper_loads = loads;
        line.solver.structures = structures;
        let t = Instant::now();
        let sizes = Joined::of(&line, &index).sizes();
        println!(
            "{what}: {} groups in {:.0} ms, the largest {:?}, the median section's {}; {} alone",
            sizes.len(),
            t.elapsed().as_secs_f64() * 1e3,
            &sizes[..sizes.len().min(12)],
            {
                let mut seen = 0;
                sizes
                    .iter()
                    .find(|n| {
                        seen += **n;
                        2 * seen >= line.sections.len()
                    })
                    .unwrap()
            },
            sizes.iter().filter(|n| **n == 1).count()
        );
    }
    line.solver = own;
    let joined = Joined::of(&line, &index);
    // The sections by their distance from the middle of the network.
    let n = line.structures.len() as f64;
    let mid = [0, 1].map(|k| line.structures.iter().map(|s| s.position[k]).sum::<f64>() / n);
    let near = line
        .structures
        .iter()
        .min_by(|a, b| {
            let d =
                |s: &ohl_line::Structure| (s.position[0] - mid[0]).hypot(s.position[1] - mid[1]);
            d(a).total_cmp(&d(b))
        })
        .unwrap()
        .position;
    let at: std::collections::HashMap<&str, [f64; 3]> = line
        .structures
        .iter()
        .map(|s| (s.id.as_str(), s.position))
        .collect();
    let case = m.cases[1.min(m.cases.len() - 1)].case.clone();
    for km in [1.0, 3.0, 6.0, 12.0, 25.0, 50.0] {
        let sections: BTreeSet<String> = line
            .sections
            .iter()
            .filter(|s| {
                s.points.iter().any(|p| {
                    at.get(p.structure.as_str())
                        .is_some_and(|q| (q[0] - near[0]).hypot(q[1] - near[1]) < km * 1e3)
                })
            })
            .map(|s| s.id.clone())
            .collect();
        let shown = sections.len();
        let scope = Scope {
            sections,
            ..Scope::default()
        };
        let t = Instant::now();
        let part = WorkedPart::of_joined(&line, &index, &scope.sections, &scope.jumpers, &joined)
            .map(std::sync::Arc::new);
        let made = t.elapsed();
        let Some(part) = part else {
            println!("within {km} km: {shown} sections, the whole line");
            continue;
        };
        let (t, c) = (Instant::now(), cpu());
        let s = Solved::on_part(
            &part.line,
            &m.library,
            case.clone(),
            Some(part.clone()),
            None,
        );
        println!(
            "within {km} km: {shown} sections, {} exact, {} in the part, {} jumpers: part {:.0} ms, solved in \
             {:.2} s ({:.1} s of processor time); {} shapes",
            part.sections.len(),
            part.line.sections.len(),
            part.line.jumpers.len(),
            made.as_secs_f64() * 1e3,
            t.elapsed().as_secs_f64(),
            cpu() - c,
            s.shapes.len()
        );
    }
    for k in 0..2 {
        let before = crate::country_bench::memory();
        let (t, c) = (Instant::now(), cpu());
        let s = Solved::on_part(&line, &m.library, case.clone(), None, None);
        println!(
            "the whole line, time {}: {:.2} s ({:.1} s of processor time), {} shapes, {} failed; memory \
             {before:.0} -> {:.0} MB",
            k + 1,
            t.elapsed().as_secs_f64(),
            cpu() - c,
            s.shapes.len(),
            s.failed.len(),
            crate::country_bench::memory()
        );
    }
    println!("load {}", crate::country_bench::load());
}

/// Every route worked on, in the window: a weather case ticked in Display
/// weather cases at several distances, moving on, coming back.
#[test]
#[ignore = "benchmark: run optimised with --ignored --nocapture and OHL_BENCH_FILE"]
fn country_solve_view() {
    use crate::country_bench as bench;
    let Some(file) = ohl_core::env::var_os("OHL_BENCH_FILE") else {
        eprintln!("OHL_BENCH_FILE not set");
        return;
    };
    if !crate::bench::gpu() {
        return;
    }
    bench::as_the_window();
    let whole = ohl_core::env::var_os("OHL_BENCH_WHOLE").is_some();
    println!("load {}", bench::load());
    let t = Instant::now();
    let mut m = open(
        file.into(),
        ViewPrefs {
            every_route: true,
            ..ViewPrefs::default()
        },
        !whole,
    );
    println!(
        "opened in {:.1} s, {} cases, {:.0} MB; {}",
        t.elapsed().as_secs_f64(),
        m.cases.len(),
        bench::memory(),
        if whole {
            "every section solved (as before)"
        } else {
            "solved for the view"
        }
    );
    // (A project with one case: some beside it, none solved.)
    for k in m.cases.len()..6 {
        let mut case = m.cases[0].case.clone();
        case.name = format!("beside {k}");
        case.temperature =
            ohl_core::units::Temperature::from_celsius(case.temperature.celsius() + 7.0 * k as f64);
        m.cases.push(Solved::pending(case).into());
    }
    let way = bench::way(&m);
    let state = std::cell::RefCell::new(None);
    let mut h = egui_kittest::Harness::builder()
        .with_size(eframe::egui::vec2(1500.0, 950.0))
        .with_pixels_per_point(2.0)
        .with_max_steps(10_000)
        .wgpu()
        .build_eframe(|cc| {
            state.replace(cc.wgpu_render_state.clone());
            crate::app::App::with_model(m, cc.wgpu_render_state.clone())
        });
    crate::perf::enable(true);
    let (n, s, worst) = bench::settle(&mut h, 300.0);
    println!(
        "window settled: {n} frames, {s:.1} s, the slowest {worst:.0} ms, {:.0} MB",
        bench::memory()
    );
    let n_cases = h.state_mut().ready().unwrap().model.cases.len();
    // Frames until `done`, each measured; the slowest with its parts.
    let frames = |h: &mut egui_kittest::Harness<'static, crate::app::App>,
                  what: &str,
                  k: usize,
                  moving: Option<&dyn Fn(usize) -> ohl_render::Camera>| {
        let t = Instant::now();
        let (mut first, mut all) = (None, None);
        let mut ms = Vec::new();
        let (mut worst, mut why) = (0f64, String::new());
        let mut batches = 0;
        let mut serial = h.state_mut().ready().unwrap().model.cases[k].serial;
        loop {
            if let Some(m) = moving {
                h.state_mut().ready().unwrap().view3d.camera = Some(m(ms.len()));
            }
            let _ = crate::perf::take();
            let one = Instant::now();
            h.step();
            let now = one.elapsed().as_secs_f64() * 1e3;
            if now > worst {
                worst = now;
                let mut p = crate::perf::take();
                p.sort_by_key(|p| std::cmp::Reverse(p.1));
                why = p
                    .iter()
                    .take(9)
                    .map(|(n, d, _)| format!("{n} {:.0}", d.as_secs_f64() * 1e3))
                    .collect::<Vec<_>>()
                    .join(", ");
            }
            ms.push(now);
            let r = h.state_mut().ready().unwrap();
            let c = &r.model.cases[k];
            if c.serial != serial {
                serial = c.serial;
                batches += 1;
            }
            let s = t.elapsed().as_secs_f64();
            if first.is_none() && c.answered() {
                first = Some(s);
            }
            let rested = s > 0.6;
            let done = rested
                && r.model.solving.is_empty()
                && r.view3d.pending() == 0
                && (r.model.by_view() || c.ready);
            if done && all.is_none() {
                all = Some(s);
            }
            if (all.is_some() && moving.is_none()) || (moving.is_some() && s > 8.0) || s > 300.0 {
                break;
            }
            // (As a 60 Hz screen shows them.)
            std::thread::sleep(std::time::Duration::from_secs_f64(
                (0.0166 - now * 1e-3).max(0.0),
            ));
        }
        let r = h.state_mut().ready().unwrap();
        println!(
            "{what}: first shapes {} s, all {} s; {batches} batches, {} sections held, {} in view; {} \
             frames: median {:.1} ms, worst {worst:.0} ms ({why}), over 33 ms {}; {:.0} MB\n    {}",
            first.map_or("-".into(), |s| format!("{s:.2}")),
            all.map_or("-".into(), |s| format!("{s:.2}")),
            r.model.cases[k].shapes.len(),
            r.model.view.shown.in_view,
            ms.len(),
            bench::median(ms.iter().copied()),
            ms.iter().filter(|x| **x > 33.0).count(),
            bench::memory(),
            r.model.view_words(r.case).unwrap_or_default()
        );
    };
    let half = way.len() / 2;
    let quarter = way.len() / 4;
    let mut next = 0;
    for d in [600.0, 3_000.0, 12_000.0, 400_000.0] {
        let cam = bench::camera(way[half], d);
        h.state_mut().ready().unwrap().view3d.camera = Some(cam);
        bench::settle(&mut h, 120.0);
        next = (next + 1) % n_cases;
        h.state_mut().ready().unwrap().show_cases(vec![next]);
        frames(
            &mut h,
            &format!("{:.1} km, case {next} ticked", d / 1e3),
            next,
            None,
        );
    }
    // Another place, and back.
    for (what, at) in [("another place", quarter), ("back", half)] {
        h.state_mut().ready().unwrap().view3d.camera = Some(bench::camera(way[at], 3_000.0));
        frames(&mut h, &format!("3 km, {what}"), next, None);
    }
    // Flown along the line at 3 km above, 25 m a frame.
    let fly = |k: usize| bench::camera(bench::along(&way, 25.0 * k as f64), 3_000.0);
    frames(&mut h, "flown along, 8 s", next, Some(&fly));
    let far = |k: usize| bench::camera(bench::along(&way, 250.0 * k as f64), 12_000.0);
    frames(&mut h, "flown along at 12 km, 8 s", next, Some(&far));
    frames(&mut h, "stopped there", next, None);
    println!("load {}", bench::load());
}
