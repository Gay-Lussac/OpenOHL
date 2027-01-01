// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! How long each check takes on a whole country with one route worked on
//! and with every route (docs/development/performance.md, "The checks with
//! one route of a country worked on"): each run started as its window
//! starts it, on a synthetic country, every list untouched, invented
//! rules. Each check is run on the model opened anew for it, no weather
//! case solved before.
//!
//! ```bash
//! ohl synth country --lidar-density 0 --out DIR
//! OHL_BENCH_FILE=DIR/country.ohl cargo test --profile bench-fast -p ohl-app country_checks_benchmark -- --ignored --nocapture
//! # OHL_BENCH_ROUTES=all|one   the routes worked on (default one)
//! # OHL_BENCH_ROUTE=ID         the one (default: the one of middle size)
//! # OHL_BENCH_SETS=N          the routes take N parameter sets in turn, the
//! #                            strings' stiffness of each another (default 1)
//! # OHL_BENCH_BODIES=1        INVENTED bodies and volumes on the strings: the
//! #                            internal clearances of a country have none
//! # OHL_BENCH_CLOUD=NAME      the point cloud read, of several
//! # OHL_BENCH_RUNS=start      the starts alone, how long each holds the
//! #                            window: right after a change of the line, again
//! # OHL_BENCH_ONLY=TEXT        the checks whose name holds it, or run-on:
//! #                            what a run prepares at Run, ten times
//! ```

use std::time::{Duration, Instant};

use eframe::egui;

use crate::job::Job;
use crate::model::{self, Model, Sources, ViewPrefs};

/// Whether only the starts are timed.
fn starts_only() -> bool {
    ohl_core::env::var("OHL_BENCH_RUNS").is_ok_and(|v| v == "start")
}

fn held_words(held: Duration) -> String {
    format!("{:>5.0} ms", held.as_secs_f64() * 1e3)
}

/// Waits for a run: how long its start held the window up, how long it
/// took in all, and what it answered.
fn answer<T: Send + 'static>(
    started: Instant,
    held: Duration,
    job: &mut Job<T>,
    words: impl Fn(&T) -> String,
) -> String {
    if starts_only() {
        job.stop();
        return held_words(held);
    }
    while job.result.is_none() {
        job.poll();
        if started.elapsed() > Duration::from_secs(300) {
            job.stop();
            return "stopped after 5 min".into();
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let took = started.elapsed().as_secs_f64();
    let said = match &job.result {
        Some(Ok(a)) => words(a),
        Some(Err(e)) => e.lines().next().unwrap_or_default().to_owned(),
        None => String::new(),
    };
    format!(
        "{took:>8.2} s (the window held {:.0} ms): {said}",
        held.as_secs_f64() * 1e3
    )
}

/// The route with the middle number of sections.
fn middle_route(m: &Model) -> String {
    let of = m.routes_of();
    let mut n: Vec<(usize, String)> = m
        .line
        .routes
        .iter()
        .map(|r| {
            let n = of.sections.values().filter(|s| s.contains(&r.id)).count();
            (n, r.id.clone())
        })
        .collect();
    n.sort();
    n[n.len() / 2].1.clone()
}

/// An INVENTED body for every structure type of the line (the members of the
/// tutorial's pylon) and INVENTED volumes on every string: what the internal
/// clearances measure between.
fn invented_bodies(m: &mut Model) {
    let examples = crate::tests::root().join("examples");
    let pylon =
        std::fs::read_to_string(examples.join("tutorial-structures/tutorial-pylon.ohls")).unwrap();
    let insulators = examples.join("synthetic-line/Insulators");
    let insulators = ohl_structures::InsulatorLibrary::load_dir(&insulators).unwrap();
    let volumes = insulators
        .get("invented-i-volumes")
        .unwrap()
        .volumes
        .shapes
        .clone();
    let dir = std::env::temp_dir().join(format!("ohl-bench-bodies-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut types = std::collections::BTreeSet::new();
    for s in &mut m.line.structures {
        types.insert(s.structure_type.get_or_insert("bench".into()).clone());
        s.extension = None;
        s.legs.clear();
        for x in &mut s.strings {
            x.shapes.clone_from(&volumes);
        }
    }
    for (k, id) in types.iter().enumerate() {
        let text = pylon.replacen("id = \"tutorial-pylon\"", &format!("id = {id:?}"), 1);
        std::fs::write(dir.join(format!("{k}.ohls")), text).unwrap();
    }
    let made = ohl_structures::StructureLibrary::load_dir(&dir).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    m.bodies = std::sync::Arc::new(ohl_structures_fe::drawn::Bodies::load(
        &made,
        &Default::default(),
    ));
}

/// The Vegetation window with an invented 8 m in case `case`.
fn vegetation(case: usize) -> crate::vegetation::VegetationWindow {
    let mut w = crate::vegetation::VegetationWindow::default();
    w.show(0);
    w.settings.clearance = ohl_clearance::rules::Requirement::Fixed(8.0);
    w.cases = vec![case];
    w
}

#[test]
#[ignore = "benchmark: run optimised with --ignored --nocapture and OHL_BENCH_FILE"]
fn country_checks_benchmark() {
    use ohl_clearance::rules::Requirement;
    let var = |n: &str| ohl_core::env::var(n).ok();
    let Some(file) = ohl_core::env::var_os("OHL_BENCH_FILE") else {
        eprintln!("OHL_BENCH_FILE not set");
        return;
    };
    let all = var("OHL_BENCH_ROUTES").as_deref() == Some("all");
    let only = var("OHL_BENCH_ONLY").unwrap_or_default();
    let mut m = model::load(
        Sources {
            // (Of several clouds one is named: `FILE.ohl#sample-1`.)
            pointcloud: var("OHL_BENCH_CLOUD")
                .map(|name| format!("{}#{name}", file.to_string_lossy())),
            file: file.into(),
            library: Some(crate::tests::root().join("libraries/cables")),
            weather: Some(crate::tests::root().join("examples/synthetic-line/weather-cases.ohlwc")),
            point_budget: 0,
            corridor: 60.0,
            view: Some(ViewPrefs {
                work_routes: ["none of them".to_owned()].into(),
                ..ViewPrefs::default()
            }),
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap();
    m.set_check_plugins(vec![
        crate::tests::root().join("plugins/tests/check-distance"),
    ]);
    if var("OHL_BENCH_BODIES").is_some() {
        invented_bodies(&mut m);
    }
    let sets: usize = var("OHL_BENCH_SETS").map_or(1, |n| n.parse().unwrap());
    if sets > 1 {
        let own = m.line.parameters();
        for (k, r) in m.line.routes.iter_mut().enumerate() {
            let mut p = own.clone();
            p.defaults.insulator_stiffness *= 1.0 - 0.5 * (k % sets) as f64 / sets as f64;
            r.parameters = Some(p);
        }
        let several = m.line.parameter_sets().several().len();
        println!("{sets} parameter sets, {several} sections under more than one");
    }
    if !all {
        let route = var("OHL_BENCH_ROUTE").unwrap_or_else(|| middle_route(&m));
        m.set_work_routes([route].into());
    } else {
        m.set_work_routes(Default::default());
    }
    println!(
        "{} of {} sections of {} routes worked on ({}), {} cases",
        m.scope()
            .map_or(m.line.sections.len(), |s| s.sections.len()),
        m.line.sections.len(),
        m.line.routes.len(),
        m.work_routes_words()
            .unwrap_or_else(|| "every route".into()),
        m.cases.len()
    );
    let names: Vec<String> = m.cases.iter().map(|c| c.case.name.clone()).collect();
    println!("cases: {}", names.join("; "));
    let windy = m
        .cases
        .iter()
        .position(|c| c.case.wind_pressure.si() > 0.0 && !c.case.has_ice())
        .unwrap_or(0);
    let iced = m.cases.iter().position(|c| c.case.has_ice()).unwrap_or(0);
    let ctx = egui::Context::default();
    let ex = crate::tests::root().join("examples/synthetic-line");
    let case = |k: usize| vec![names[k].clone()];
    // Each check on a model with no case solved, its cases a thousandth of a
    // degree warmer than the last check's, so that none profits from
    // another's solves (they are remembered).
    let mut run = |name: &str, f: &mut dyn FnMut(&Model) -> String| {
        if !name.contains(&only) {
            return;
        }
        for c in &mut m.cases {
            let mut case = c.case.clone();
            case.temperature =
                ohl_core::units::Temperature::from_celsius(case.temperature.celsius() + 1e-3);
            *c = model::Solved::pending(case).into();
        }
        // (Nothing kept of the line, as after a change of it.)
        m.kept = std::sync::Arc::default();
        let first = f(&m);
        if starts_only() {
            std::thread::sleep(Duration::from_secs(1));
            println!("{name:<32} {first}, again {}", f(&m));
        } else {
            println!("{name:<32} {first}");
        }
    };
    // What a run of each kind prepares before it starts (on the window's
    // thread), ten times.
    if only == "run-on" {
        use crate::run_on::{Reads, RunOn};
        for reads in [Reads::Own, Reads::Structures, Reads::Within(20.0)] {
            let t = Instant::now();
            for _ in 0..10 {
                std::hint::black_box(RunOn::of(&m, &Default::default(), reads));
            }
            println!(
                "{reads:?}: {:.0} ms each",
                t.elapsed().as_secs_f64() * 100.0
            );
        }
        return;
    }
    macro_rules! timed {
        ($w:ident, $m:expr, $words:expr) => {{
            let t = Instant::now();
            $w.start($m, &ctx);
            let held = t.elapsed();
            answer(t, held, &mut $w.job, $words)
        }};
    }
    run("galloping", &mut |m| {
        let mut w = crate::galloping::GallopingWindow::default();
        w.file = Some(ex.join("galloping-example.ohlg"));
        w.case = iced;
        timed!(w, m, |r| format!("{} pairs", r.rows.len()))
    });
    run("ice shedding", &mut |m| {
        let mut rules =
            ohl_clearance::rules::RuleSet::load(&ex.join("ice-shedding-rules.ohlr")).unwrap();
        for r in &mut rules.ice_shedding_rules {
            r.cases = case(iced);
            r.bare = None;
        }
        let mut w = crate::ice_shedding::IceSheddingWindow::default();
        w.rules = rules.ice_shedding_rules;
        timed!(w, m, |r| format!("{} pairs", r.report.rows.len()))
    });
    // (Its start alone: the jumps of a route over time take minutes.)
    run("ice shedding over time, stopped", &mut |m| {
        let mut rules =
            ohl_clearance::rules::RuleSet::load(&ex.join("ice-shedding-rules.ohlr")).unwrap();
        for r in &mut rules.ice_shedding_rules {
            r.cases = case(iced);
            r.bare = None;
            r.method = ohl_clearance::ice_shedding::Method::Dynamic;
        }
        let mut w = crate::ice_shedding::IceSheddingWindow::default();
        w.rules = rules.ice_shedding_rules;
        let t = Instant::now();
        w.start(m, &ctx);
        let held = t.elapsed();
        w.job.stop();
        held_words(held)
    });
    run("wire tensions", &mut |m| {
        let mut w: crate::wire_tensions::WireTensionsWindow =
            crate::check_ui::with_rules(vec![ohl_clearance::tension::TensionRule {
                factor: 0.5,
                cases: case(windy),
                ..ohl_clearance::tension::TensionRule::blank("invented")
            }]);
        timed!(w, m, |r| format!("{} rows", r.report.rows.len()))
    });
    run("strings", &mut |m| {
        let mut w: crate::string_checks::StringChecksWindow =
            crate::check_ui::with_rules(vec![ohl_clearance::strings::StringRule {
                cases: case(windy),
                max_swing_deg: Some(50.0),
                ..ohl_clearance::strings::StringRule::blank("invented")
            }]);
        timed!(w, m, |r| format!("{} rows", r.report.rows.len()))
    });
    run("internal clearances", &mut |m| {
        let mut w: crate::internal_clearances::InternalClearancesWindow =
            crate::check_ui::with_rules(vec![ohl_clearance::internal::InternalRule {
                cases: case(windy),
                distance: Requirement::Fixed(1.0),
                ..ohl_clearance::internal::InternalRule::blank("invented")
            }]);
        timed!(w, m, |r| format!(
            "{} rows, {} structures not checked{}",
            r.report.rows.len(),
            r.report.not_checked.len(),
            match r.report.rows.is_empty() {
                true => format!(": {}", r.report.notes.join(" | ")),
                false => String::new(),
            }
        ))
    });
    // The distance between conductors by the test plugin (an invented fixed
    // distance), when it is built.
    let plugin = crate::tests::root().join("plugins/tests/check-distance");
    if plugin
        .join("target/wasm32-wasip2/release/check_distance.wasm")
        .exists()
    {
        use crate::phase_distance::{Kind, PhaseDistanceWindow};
        for (name, kind, nearby) in [
            ("conductor distances", Kind::Span, false),
            ("conductor distances, nearby", Kind::Span, true),
            ("unequal wind", Kind::UnequalWind, false),
        ] {
            run(name, &mut |m| {
                let mut w = PhaseDistanceWindow::new(kind);
                w.cases = [windy].into();
                w.settings.nearby = nearby;
                // (Loaded as the window opens.)
                w.ensure_plugin(m);
                timed!(w, m, |r| format!("{} pairs", r.pairs))
            });
        }
    }
    run("safety volumes", &mut |m| {
        let mut w = crate::safety_volume::SafetyVolumeWindow::default();
        w.cases = vec![windy];
        w.settings.distance = Requirement::Fixed(3.0);
        timed!(w, m, |r| format!("{} volumes", r.volumes.volumes.len()))
    });
    run("stringing charts", &mut |m| {
        let mut w = crate::stringing_chart::StringingChartWindow::default();
        timed!(w, m, |r| format!("{} sections", r.chart.sections.len()))
    });
    run("wire fit", &mut |m| {
        let mut w = crate::wirefit::WireFitWindow::default();
        timed!(w, m, |r| format!("{} notes", r.notes.len()))
    });
    // The vegetation, and the danger trees of its run.
    run("vegetation", &mut |m| {
        let mut w = vegetation(windy);
        timed!(w, m, |r| format!("{} points", r.points))
    });
    run("report: danger trees", &mut |m| {
        let mut v = vegetation(windy);
        let t = Instant::now();
        v.start(m, &ctx);
        while v.job.result.is_none() && t.elapsed() < Duration::from_secs(300) {
            v.job.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        let checks = crate::reports::Checks {
            vegetation: crate::reports::VegetationRun::of(&v).map(|r| (r, None)),
            ..Default::default()
        };
        let mut w = crate::reports::ReportsWindow::default();
        w.kind = crate::reports::Kind::DangerTrees;
        let t = Instant::now();
        w.start(m, &ctx, &checks);
        let held = t.elapsed();
        answer(t, held, &mut w.job, |r| r.verdict.clone())
    });
    // (To the points of the vegetation, so that no ground is read.)
    for (name, mode) in [
        ("thermal: limits", crate::thermal::ClearanceMode::Limit),
        (
            "thermal: at the current",
            crate::thermal::ClearanceMode::AtCurrent,
        ),
    ] {
        run(name, &mut |m| {
            let rules = ohl_clearance::RuleSet::parse(
                "[[rule]]\nname = \"invented\"\ntarget = \"points\"\nroles = [\"vegetation\"]\nradial = \"3 m\"\n",
            )
            .unwrap()
            .rules;
            let mut w = crate::thermal::ThermalWindow::default();
            w.mode = mode;
            w.current = Some(600.0);
            let t = Instant::now();
            w.start(m, rules, &ctx);
            let held = t.elapsed();
            if starts_only() {
                return held_words(held);
            }
            while w.running() {
                std::thread::sleep(Duration::from_millis(5));
                w.poll();
            }
            let n = match mode {
                crate::thermal::ClearanceMode::Limit => w.limits.map(|r| r.map(|l| l.len())),
                crate::thermal::ClearanceMode::AtCurrent => {
                    w.checks.map(|c| c.result.map(|r| r.len()))
                }
            };
            format!(
                "{:>8.2} s (the window held {:.0} ms): {n:?} sections",
                t.elapsed().as_secs_f64(),
                held.as_secs_f64() * 1e3
            )
        });
    }
    for (name, kind) in [
        ("report: line summary", crate::reports::Kind::Summary),
        ("report: criteria", crate::reports::Kind::Criteria),
        ("report: heights", crate::reports::Kind::Heights),
        ("report: spans", crate::reports::Kind::Spans),
        ("report: departure", crate::reports::Kind::Departure),
        ("report: alignments", crate::reports::Kind::Alignments),
        ("report: material", crate::reports::Kind::Material),
        ("report: wire data", crate::reports::Kind::WireData),
    ] {
        run(name, &mut |m| {
            let mut w = crate::reports::ReportsWindow::default();
            w.kind = kind;
            let t = Instant::now();
            w.start(m, &ctx, &Default::default());
            let held = t.elapsed();
            answer(t, held, &mut w.job, |r| r.verdict.clone())
        });
    }
}

/// A check of [`country_checks_window_benchmark`]: set up, started as Run starts
/// it, and its result once it is there: that it has one, or why not.
struct CheckRun {
    name: &'static str,
    open: fn(&mut crate::app::Ready),
    start: fn(&mut crate::app::Ready, &egui::Context),
    done: fn(&mut crate::app::Ready) -> Option<Result<(), String>>,
}

/// What [`CheckRun::done`] gives for a result `of` a window, `running` still.
fn ended<T>(of: Option<&Result<T, String>>, running: bool) -> Option<Result<(), String>> {
    of.filter(|_| !running)
        .map(|r| r.as_ref().map(|_| ()).map_err(Clone::clone))
}

/// The ground rule of the benchmark: an invented 12 m (not a
/// regulation's value).
fn bench_ground_rule() -> ohl_clearance::zone::ZoneRule {
    ohl_clearance::zone::ZoneRule {
        name: "invented 12 m".into(),
        distance: ohl_clearance::rules::Requirement::Fixed(12.0),
        ..crate::clearance_zones::first_rule()
    }
}

const CHECK_RUNS: &[CheckRun] = &[
    CheckRun {
        name: "wire tensions",
        open: |r| {
            r.wire_tensions.show(&r.model);
            r.wire_tensions.rules = vec![ohl_clearance::tension::TensionRule {
                factor: 0.2,
                ..ohl_clearance::tension::TensionRule::blank("invented 0.2")
            }];
        },
        start: |r, ctx| r.wire_tensions.start(&r.model, ctx),
        done: |r| ended(r.wire_tensions.job.result.as_ref(), false),
    },
    CheckRun {
        name: "string checks",
        open: |r| r.string_checks.show(&r.model),
        start: |r, ctx| r.string_checks.start(&r.model, ctx),
        done: |r| ended(r.string_checks.job.result.as_ref(), false),
    },
    CheckRun {
        name: "internal clearances",
        open: |r| {
            r.internal_clearances.show(&r.model);
            r.internal_clearances.rules = vec![ohl_clearance::internal::InternalRule {
                distance: ohl_clearance::rules::Requirement::Fixed(3.0),
                ..ohl_clearance::internal::InternalRule::blank("invented 3 m")
            }];
        },
        start: |r, ctx| r.internal_clearances.start(&r.model, ctx),
        done: |r| ended(r.internal_clearances.job.result.as_ref(), false),
    },
    CheckRun {
        name: "wire clearances",
        open: |r| {
            r.clearances.rules = Some(Ok(ohl_clearance::RuleSet::parse(
                "[[rule]]\nname = \"phase to phase\"\ntarget = \"same_line\"\nradial = \"3 m\"\n",
            )
            .unwrap()
            .rules));
        },
        start: |r, ctx| crate::app::start_clearance_check(ctx, r),
        done: |r| ended(r.clearances.report.as_ref(), r.clearances.running()),
    },
    CheckRun {
        name: "vertical clearances",
        open: |r| {
            r.vertical_clearances.show(&r.model);
            r.vertical_clearances.rules = bench_rules(r);
        },
        start: |r, ctx| r.vertical_clearances.start(&mut r.model, ctx),
        done: |r| {
            let (of, running) = r.vertical_clearances.result();
            ended(of, running)
        },
    },
    CheckRun {
        name: "radial clearances",
        open: |r| {
            r.radial_clearances.show(&r.model);
            r.radial_clearances.rules = bench_rules(r);
        },
        start: |r, ctx| r.radial_clearances.start(&mut r.model, ctx),
        done: |r| {
            let (of, running) = r.radial_clearances.result();
            ended(of, running)
        },
    },
    CheckRun {
        name: "danger trees",
        open: |r| r.vegetation.show(0),
        start: |r, ctx| r.vegetation.start(&r.model, ctx),
        done: |r| {
            let (of, running) = r.vegetation.result();
            ended(of, running)
        },
    },
    CheckRun {
        name: "temperature limits",
        open: |r| {
            r.thermal.show(&r.model);
            r.thermal.page = crate::thermal::Page::Clearance;
        },
        start: |r, ctx| {
            let trees = "[[rule]]\nname = \"trees\"\ntarget = \"points\"\n\
                         roles = [\"vegetation\"]\nvertical = \"9 m\"\n";
            let mut rules = ohl_clearance::RuleSet::ground(7.0).rules;
            if with_trees() {
                rules.extend(ohl_clearance::RuleSet::parse(trees).unwrap().rules);
            }
            r.thermal.start(&r.model, rules, ctx);
        },
        done: |r| ended(r.thermal.limits.as_ref(), r.thermal.running()),
    },
];

/// Whether the rules to the ground check the trees too (invented 9 m):
/// `OHL_BENCH_TREES`.
fn with_trees() -> bool {
    ohl_core::env::var_os("OHL_BENCH_TREES").is_some()
}

/// The rules of the vertical and radial clearances.
fn bench_rules(r: &crate::app::Ready) -> Vec<ohl_clearance::zone::ZoneRule> {
    let trees = ohl_clearance::zone::ZoneRule {
        name: "invented 9 m".into(),
        distance: ohl_clearance::rules::Requirement::Fixed(9.0),
        classes: r.model.scheme.codes_with_role("vegetation"),
        ground: false,
        ..crate::clearance_zones::first_rule()
    };
    let mut rules = vec![bench_ground_rule()];
    rules.extend(with_trees().then_some(trees));
    rules
}

/// The checks as the windows run them, one after another on one opening
/// of a country with one route worked on (`OHL_BENCH_ROUTE`), its LiDAR
/// and its ground (kept where `OHL_GROUND_FOLDER` names a folder), the
/// ground clearances too: for each, what its start takes on the window's
/// thread with its phases, the time until its result, the slowest frame
/// meanwhile, the ground's pieces made. `OHL_BENCH_ONLY`: the checks whose
/// name holds it, or one of several with commas between, in their order
/// here. `OHL_BENCH_TREES`: the rules to the ground check the trees too.
/// `OHL_BENCH_WEATHER`: the weather cases, of a file.
///
/// ```bash
/// OHL_BENCH_FILE=/path/to/copy.ohl OHL_BENCH_ROUTE=ID cargo test --profile bench-fast -p ohl-app country_checks_window_benchmark -- --ignored --nocapture
/// ```
#[test]
#[ignore = "benchmark: run optimised with --ignored --nocapture and OHL_BENCH_FILE"]
fn country_checks_window_benchmark() {
    let var = |n: &str| ohl_core::env::var(n).ok();
    let Some(file) = ohl_core::env::var_os("OHL_BENCH_FILE") else {
        eprintln!("OHL_BENCH_FILE not set");
        return;
    };
    if !crate::bench::gpu() {
        return;
    }
    crate::country_bench::as_the_window();
    if var(ohl_io::ground_file::VARIABLE).is_some() {
        ohl_io::ground_file::begin(None);
    }
    let only = var("OHL_BENCH_ONLY");
    println!("load {}", crate::country_bench::load());
    let t = Instant::now();
    let m = model::load(
        Sources {
            file: file.into(),
            weather: ohl_core::env::var_os("OHL_BENCH_WEATHER").map(Into::into),
            point_budget: 2_000_000,
            corridor: 60.0,
            ground_later: Some(model::SAMPLED_ABOVE),
            streamed_above: Some(model::SAMPLED_ABOVE),
            view: Some(ViewPrefs {
                work_routes: var("OHL_BENCH_ROUTE").into_iter().collect(),
                ..ViewPrefs::default()
            }),
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap();
    println!(
        "opened in {:.2} s: {} sections, {} of them worked on; memory {:.0} MB",
        t.elapsed().as_secs_f64(),
        m.line.sections.len(),
        m.worked_part()
            .map_or(m.line.sections.len(), |p| p.sections.len()),
        crate::country_bench::memory()
    );
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .with_max_steps(1)
        .wgpu()
        .build_eframe(|cc| crate::app::App::with_model(m, cc.wgpu_render_state.clone()));
    crate::country_bench::settle(&mut h, 300.0);
    // Its ground there (the ground rules wait for it).
    let waited = Instant::now();
    while h
        .state_mut()
        .ready()
        .is_some_and(|r| r.model.checks_wait().is_some())
        && waited.elapsed().as_secs() < 600
    {
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    crate::country_bench::settle(&mut h, 120.0);
    println!(
        "ready after {:.2} s; memory {:.0} MB; load {}",
        t.elapsed().as_secs_f64(),
        crate::country_bench::memory(),
        crate::country_bench::load()
    );
    // The electric field window's steel counted as its opening counts it.
    if only.as_deref() == Some("electric") {
        let r = h.state_mut().ready().unwrap();
        let before = crate::country_bench::memory();
        let t = Instant::now();
        let c = r.electric_field.steel_counts(&r.model);
        println!(
            "  the electric field window's steel counted in {:.2} s: {c:?} (structures, \
             members, pieces, left out); memory {before:.0} MB before, {:.0} MB after; load {}",
            t.elapsed().as_secs_f64(),
            crate::country_bench::memory(),
            crate::country_bench::load()
        );
        return;
    }
    crate::perf::enable(true);
    let pieces = |h: &mut egui_kittest::Harness<'_, crate::app::App>| {
        h.state_mut()
            .ready()
            .unwrap()
            .model
            .ground
            .as_ref()
            .map(|g| (g.pieces().len(), g.num_parts()))
    };
    for c in CHECK_RUNS {
        if only
            .as_ref()
            .is_some_and(|o| !o.split(',').any(|o| c.name.contains(o)))
        {
            continue;
        }
        (c.open)(h.state_mut().ready().unwrap());
        h.step();
        h.step();
        let _ = crate::perf::take();
        let ctx = h.ctx.clone();
        let at = Instant::now();
        {
            let _s = crate::perf::span("started");
            (c.start)(h.state_mut().ready().unwrap(), &ctx);
        }
        let started = at.elapsed().as_secs_f64() * 1e3;
        let before = pieces(&mut h);
        let mut phases = crate::perf::take();
        phases.sort_by_key(|p| std::cmp::Reverse(p.1));
        let mut worst = 0f64;
        let end = loop {
            let end = (c.done)(h.state_mut().ready().unwrap());
            if end.is_some() || at.elapsed().as_secs() >= 1_800 {
                break end;
            }
            let one = Instant::now();
            h.step();
            worst = worst.max(one.elapsed().as_secs_f64() * 1e3);
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        let end = match end {
            Some(Ok(())) => "result".to_owned(),
            Some(Err(e)) => format!("NO RESULT ({e})"),
            None => "NO RESULT (stopped)".to_owned(),
        };
        println!(
            "  {}: at {:.0} s started in {started:.0} ms ({}), {end} after {:.2} s, the slowest frame \
             meanwhile {worst:.0} ms; the ground's pieces {before:?} before, {:?} after; memory \
             {:.0} MB; load {}",
            c.name,
            at.duration_since(t).as_secs_f64(),
            phases
                .iter()
                .filter(|p| p.1.as_millis() >= 5)
                .take(12)
                .map(|(n, d, _)| format!("{n} {:.0}", d.as_secs_f64() * 1e3))
                .collect::<Vec<_>>()
                .join(", "),
            at.elapsed().as_secs_f64(),
            pieces(&mut h),
            crate::country_bench::memory(),
            crate::country_bench::load()
        );
    }
}
