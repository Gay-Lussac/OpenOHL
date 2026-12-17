// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The lists of the line's objects show those of the routes worked on
//! first (decided 2026-12-17; [`crate::object_list`]): the Go to window,
//! the span table, a check's tick menus, and their time on a line of
//! 12 000 structures.

use super::*;
use crate::object_list::{self, Choose, Division, Entry, Kind, Rows};
use crate::tick_list::{self, How};
use std::collections::BTreeSet;

fn routes(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|s| (*s).to_owned()).collect()
}

/// The synthetic line with its main route worked on (T6 and T7 are the
/// branch's, T3 is both's).
fn on_main() -> model::Model {
    let mut m = synthetic();
    m.set_work_routes(routes(&["main"]));
    m
}

/// The shared lists of a model: the routes worked on first, a shared
/// pylon with them; every route ticked is no choice, the plain list; made
/// once per version and choice.
#[test]
fn the_model_s_lists_follow_the_routes_worked_on() {
    let mut m = on_main();
    let keys = |rows: &Rows| -> Vec<String> { rows.iter().map(|r| r.key.clone()).collect() };
    let rows = m.object_rows(Kind::Structures);
    assert_eq!((rows.worked(), rows.len()), (5, 7));
    assert_eq!(keys(&rows), ["T1", "T2", "T3", "T4", "T5", "T6", "T7"]);
    assert!(
        std::sync::Arc::ptr_eq(&rows, &m.object_rows(Kind::Structures)),
        "kept"
    );
    m.set_work_routes(routes(&["branch"]));
    let rows = m.object_rows(Kind::Structures);
    assert_eq!(keys(&rows), ["T3", "T6", "T7", "T1", "T2", "T4", "T5"]);
    // (Every section of the example reaches the junction T3: on both.)
    assert!(!m.object_rows(Kind::Sections).has_others());
    assert_eq!(keys(&m.object_rows(Kind::Routes)), ["branch", "main"]);
    m.set_work_routes(routes(&["main", "branch"]));
    assert!(m.working_on().is_none(), "every one ticked: no choice");
    let rows = m.object_rows(Kind::Structures);
    assert!(!rows.has_others());
    assert_eq!(keys(&rows), ["T1", "T2", "T3", "T4", "T5", "T6", "T7"]);
}

/// Go to: the branch's pylons under *Other routes*, closed; the search
/// finds them with their route and Enter goes there; the fold is closed
/// again when the window opens the next time.
#[test]
fn go_to_shows_the_routes_worked_on_first() {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .with_max_steps(64)
        .build_eframe(|cc| App::with_model(on_main(), cc.wgpu_render_state.clone()));
    h.run();
    let key = |h: &mut Harness<'_, App>, key| {
        h.key_press(key);
        h.run();
    };
    key(&mut h, egui::Key::G);
    h.run();
    // (The window opens where the pointer is: another place each time.)
    let within = |h: &Harness<'_, App>, label: &str| {
        let rect = tool_shots::window_rect(h, "Go to structure").unwrap();
        h.query_all_by_label_contains(label)
            .any(|n| rect.contains(n.rect().center()))
    };
    assert!(within(&h, "T1"));
    assert!(within(&h, "Other routes (2)"));
    assert!(!within(&h, "T6"), "closed at first");
    h.get_by_label("Other routes (2)").click();
    h.run();
    h.get_by_label("Route branch (2)").click();
    h.run();
    assert!(within(&h, "T6"));
    // Closed and opened again: the fold is closed.
    key(&mut h, egui::Key::Escape);
    h.run();
    key(&mut h, egui::Key::G);
    h.run();
    assert!(within(&h, "Other routes (2)") && !within(&h, "T6"));
    // The search looks in both.
    h.input_mut().events.push(egui::Event::Text("t7".into()));
    h.run();
    h.run();
    assert!(within(&h, "Other routes (1 of 2 found)"));
    assert!(within(&h, "route branch"));
    key(&mut h, egui::Key::Enter);
    let r = h.state_mut().ready().unwrap();
    assert_eq!(r.selection, Selection::Structure("T7".into()));
    assert_eq!(
        r.model.working_on(),
        Some(&routes(&["main"])),
        "the routes worked on stay"
    );
}

/// Moving a pylon by the mouse changes no list: those made are kept while
/// it is dragged, and made again once it is let go.
#[test]
fn a_dragged_pylon_keeps_the_lists() {
    let mut m = on_main();
    let rows = m.object_rows(Kind::Structures);
    let on = crate::check_ui::RouteOn::of(&m).unwrap();
    let before = m.line_version;
    let mut to = m.line.structure("T2").unwrap().position;
    to[0] += 3.0;
    m.preview_move(0, "T2", to);
    assert_ne!(m.line_version, before);
    assert!(std::sync::Arc::ptr_eq(
        &rows,
        &m.object_rows(Kind::Structures)
    ));
    assert!(std::sync::Arc::ptr_eq(
        &on,
        &crate::check_ui::RouteOn::of(&m).unwrap()
    ));
}

/// The profile's list and the spotting window start on the first route
/// worked on; the profile's other routes are under *Other routes*.
#[test]
fn the_profile_and_the_spotting_start_on_a_route_worked_on() {
    let mut m = synthetic();
    m.set_work_routes(routes(&["branch"]));
    let mut spot = crate::spot::SpotWindow::default();
    spot.open(&m);
    let of = |id: &str| m.line.alignment_by_id(id).unwrap().route.clone();
    assert_eq!(of(&spot.route), "branch");
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .with_max_steps(64)
        .build_eframe(|cc| App::with_model(m, cc.wgpu_render_state.clone()));
    h.run();
    h.get_by_value("route branch").click_accesskit();
    h.run_steps(3);
    h.get_by_label("Other routes (2)").click_accesskit();
    h.run_steps(3);
    h.get_by_label("route main — Main route").click_accesskit();
    h.run_steps(3);
    h.get_by_value("route main");
}

/// The field windows' spans: those worked on by alignment, the rest under
/// *Other routes*; a tick there is kept and changes nothing of the run.
#[test]
fn the_span_table_folds_the_other_routes() {
    let m = on_main();
    let spans: crate::field_common::Spans = std::sync::Arc::new(
        ohl_electrical::cross_section::line_spans(&m.line)
            .into_iter()
            .map(|s| (s.from, s.to))
            .collect(),
    );
    let mut pick = crate::span_pick::SpanPick::default();
    let listed = pick.listed(&m, &spans);
    assert_eq!((listed.rows.worked(), listed.rows.len()), (4, spans.len()));
    let run = pick.chosen(&m, &spans).0;
    assert_eq!(run.len(), 4);
    for &k in &run {
        assert!(!["T6", "T7"].contains(&spans[k].1.as_str()));
    }
    assert_eq!(
        listed.span("T1–T2").map(|k| spans[k].1.as_str()),
        Some("T2")
    );
    let mut h = Harness::builder()
        .with_size(egui::vec2(700.0, 500.0))
        .build_ui_state(
            |ui, p: &mut crate::span_pick::SpanPick| {
                p.table(ui, "test", &m, &spans, crate::span_pick::Columns::default());
            },
            pick,
        );
    h.run();
    h.get_by_label_contains(&format!("4 of {} ticked", spans.len()));
    h.get_by_label_contains("Other routes (2, all ticked) — not run")
        .click();
    h.run();
    h.get_by_label("Route branch (2, all ticked)").click();
    h.run();
    h.get_by_label("span T6–T7");
    h.get_by_label("None").click();
    h.run();
    let p = h.state_mut();
    assert!(p.chosen(&m, &spans).0.is_empty());
    assert_eq!(p.off.len(), 4, "None is about the routes worked on");
}

/// A line of `n` structures on 154 routes, every tenth shared.
fn many(n: usize, worked: &BTreeSet<String>) -> Rows {
    let line: Vec<String> = (0..154).map(|k| format!("R{k}")).collect();
    let entries = (0..n)
        .map(|k| {
            let r = k * 154 / n;
            let mut on = vec![line[r].clone()];
            if k % 10 == 0 {
                on.push(line[(r + 1) % 154].clone());
            }
            Entry::new(format!("P{k}"), format!("P{k}  (type-02)"), Some(&on))
        })
        .collect();
    Rows::of(entries, Some(worked), &line, Division::Routes)
}

/// The longest of `times` after the first two frames (fonts, layout) and
/// their median, ms.
fn figures(times: &[f64]) -> (f64, f64) {
    let mut t: Vec<f64> = times.iter().skip(2).map(|s| s * 1e3).collect();
    t.sort_by(f64::total_cmp);
    (t[t.len() / 2], t.last().copied().unwrap_or(0.0))
}

/// The time of a frame of the two lists on a line of 12 000 (and of
/// 30 000 in ticks), still and while typing. The bound is for a test
/// build on a busy machine; the figures of a release build are in
/// docs/development/performance.md.
#[test]
fn a_line_of_12_000_is_listed_within_its_time() {
    let worked = routes(&["R3", "R40"]);
    let t = std::time::Instant::now();
    let rows = many(12_000, &worked);
    let built = t.elapsed().as_secs_f64() * 1e3;
    let jumpers = many(30_000, &worked);
    assert!(rows.worked() > 150 && rows.has_others());
    let texts = ["", "", "", "", "P", "P1", "P11", "P119", "P1199", "", "zz"];
    let mut h = Harness::builder()
        .with_size(egui::vec2(500.0, 500.0))
        .build_ui_state(
            |ui, (text, times): &mut (String, Vec<f64>)| {
                let t = std::time::Instant::now();
                let how = Choose {
                    current: Some("P6000"),
                    ..Choose::default()
                };
                object_list::choose(ui, egui::Id::new("many"), &rows, text, how, 260.0);
                times.push(t.elapsed().as_secs_f64());
            },
            (String::new(), Vec::new()),
        );
    for text in texts.iter().cycle().take(44) {
        h.state_mut().0 = (*text).to_owned();
        h.step();
    }
    let choose = figures(&h.state().1);
    let mut h = Harness::builder()
        .with_size(egui::vec2(500.0, 500.0))
        .build_ui_state(
            |ui, (chosen, times): &mut (Option<Vec<String>>, Vec<f64>)| {
                let t = std::time::Instant::now();
                tick_list::object_ticks(ui, "ticks", &jumpers, How::default(), chosen, 260.0);
                times.push(t.elapsed().as_secs_f64());
            },
            (
                Some((0..30_000).step_by(2).map(|k| format!("P{k}")).collect()),
                Vec::new(),
            ),
        );
    for _ in 0..40 {
        h.step();
    }
    let ticks = figures(&h.state().1);
    println!(
        "12 000 rows built in {built:.1} ms; a frame of the list {:.2} ms (longest, a new search \
         text, {:.2}); of 30 000 ticks, 15 000 ticked, {:.2} ms (longest {:.2})",
        choose.0, choose.1, ticks.0, ticks.1
    );
    let bound = if cfg!(debug_assertions) { 60.0 } else { 8.0 };
    assert!(choose.0 < bound && ticks.0 < bound, "{choose:?} {ticks:?}");
}

/// The lists on a whole project (`OHL_BENCH_FILE`, the synthetic country of
/// 12 000 pylons, written first when it is not there) with one route worked
/// on: making each kind's rows, the span table's, and Go to's frames, still
/// and while typing. One line per figure on stdout.
///
/// ```bash
/// OHL_BENCH_FILE=/path/to/copy/country.ohl cargo test --profile bench-fast -p ohl-app \
///   worked_lists_benchmark -- --ignored --nocapture
/// ```
#[test]
#[ignore = "a benchmark: OHL_BENCH_FILE"]
fn worked_lists_benchmark() {
    let Some(file) = ohl_core::env::var_os("OHL_BENCH_FILE") else {
        eprintln!("OHL_BENCH_FILE not set");
        return;
    };
    let file = PathBuf::from(file);
    if !file.exists() {
        let country = ohl_synth::country(&ohl_synth::Settings {
            pylons: 12_000,
            ..Default::default()
        })
        .expect("a country");
        ohl_synth::project::write_project(&country, &file, "synth").expect("written");
    }
    let mut m = model::load(
        model::Sources {
            file,
            library: Some(root().join("libraries/cables")),
            point_budget: 0,
            corridor: 60.0,
            ..Default::default()
        },
        &|_| {},
    )
    .expect("the project");
    let one = m.line.routes[m.line.routes.len() / 2].id.clone();
    m.set_work_routes(routes(&[&one]));
    println!(
        "{} structures, {} sections, {} jumpers, {} routes",
        m.line.structures.len(),
        m.line.sections.len(),
        m.line.jumpers.len(),
        m.line.routes.len()
    );
    let timed = |what: &str, f: &mut dyn FnMut()| {
        let t = std::time::Instant::now();
        f();
        println!("{what}: {:.2} ms", t.elapsed().as_secs_f64() * 1e3);
    };
    timed("routes of the line's objects", &mut || {
        m.routes_of();
    });
    timed("alignment views", &mut || {
        m.alignment_views();
    });
    for kind in [
        Kind::Structures,
        Kind::Sections,
        Kind::SectionEnds,
        Kind::Circuits,
        Kind::Routes,
        Kind::RoutesAndAlignments,
        Kind::Alignments,
    ] {
        timed(&format!("{kind:?} made"), &mut || {
            m.object_rows(kind);
        });
        timed(&format!("{kind:?} again"), &mut || {
            m.object_rows(kind);
        });
    }
    let spans: crate::field_common::Spans = std::sync::Arc::new(
        ohl_electrical::cross_section::line_spans(&m.line)
            .into_iter()
            .map(|s| (s.from, s.to))
            .collect(),
    );
    let mut pick = crate::span_pick::SpanPick::default();
    timed("span table made", &mut || {
        pick.listed(&m, &spans);
    });
    let mut h = Harness::builder()
        .with_size(egui::vec2(800.0, 600.0))
        .build_ui_state(
            |ui, (p, times): &mut (crate::span_pick::SpanPick, Vec<f64>)| {
                let t = std::time::Instant::now();
                p.table(
                    ui,
                    "bench",
                    &m,
                    &spans,
                    crate::span_pick::Columns::default(),
                );
                times.push(t.elapsed().as_secs_f64());
            },
            (pick, Vec::new()),
        );
    for _ in 0..40 {
        h.step();
    }
    let (median, longest) = figures(&h.state().1);
    println!("span table, a frame: {median:.2} ms (longest {longest:.2})");
    let mut h = Harness::builder()
        .with_size(egui::vec2(500.0, 500.0))
        .build_ui_state(
            |ui, (text, times): &mut (String, Vec<f64>)| {
                let t = std::time::Instant::now();
                let rows = m.object_rows(Kind::Structures);
                let id = egui::Id::new("goto");
                object_list::choose(ui, id, &rows, text, Choose::default(), 260.0);
                times.push(t.elapsed().as_secs_f64());
            },
            (String::new(), Vec::new()),
        );
    for k in 0..60 {
        h.state_mut().0 = if k < 20 {
            String::new()
        } else {
            format!("{k}")
        };
        h.step();
    }
    let (still, _) = figures(&h.state().1[..20]);
    let (typing, longest) = figures(&h.state().1[20..]);
    println!(
        "Go to's list, a frame: still {still:.2} ms, typing {typing:.2} (longest {longest:.2})"
    );
}

/// A line of three more routes beside the example's (invented: copies of
/// its main route 60 m apart), for the pictures.
fn several_routes() -> model::Model {
    let mut m = synthetic_project_with("worked-lists-shots", |line| {
        let names = [("north", "N"), ("south", "S"), ("valley", "V")];
        for (k, (route, letter)) in names.iter().enumerate() {
            let off = 60.0 * (k as f64 + 1.0);
            let name = |id: &str| format!("{letter}{}", &id[1..]);
            line.routes.push(ohl_line::Route::new(route, route));
            for id in ["T1", "T2", "T3", "T4", "T5"] {
                let mut v = serde_json::to_value(line.structure(id).unwrap()).unwrap();
                v["id"] = name(id).into();
                v["routes"] = serde_json::json!([route]);
                let shift = |y: &mut serde_json::Value| *y = (y.as_f64().unwrap() - off).into();
                shift(&mut v["position"][1]);
                for list in ["points", "wires"] {
                    for p in v[list].as_array_mut().into_iter().flatten() {
                        shift(&mut p["position"][1]);
                    }
                }
                line.structures.push(serde_json::from_value(v).unwrap());
            }
            for from in ["S1", "S2"] {
                let mut s = line.sections.iter().find(|s| s.id == from).unwrap().clone();
                s.id = format!("{letter}-{from}");
                s.circuit_name = format!("Circuit {route} {}", &from[1..]);
                for p in &mut s.points {
                    p.structure = name(&p.structure);
                }
                line.sections.push(s);
            }
        }
    });
    m.set_work_routes(routes(&["main", "north"]));
    m
}

/// The pictures of Go to and of a check's tick list with two of five
/// routes worked on: PNGs in `OHL_RENDER_PNG` (made as `USER=tester`).
#[test]
fn worked_lists_rendered_for_review() {
    let Some(dir) =
        ohl_core::env::var_os("OHL_RENDER_PNG").filter(|_| ohl_render::headless_device().is_ok())
    else {
        return;
    };
    if ohl_core::env::var_os("OHL_RENDER_ONLY")
        .is_some_and(|o| !o.to_string_lossy().split(',').any(|x| x == "worked-lists"))
    {
        return;
    }
    assert_eq!(crate::files::user(), "tester", "made with USER=tester");
    let dir = PathBuf::from(dir);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1300.0, 900.0))
        .with_max_steps(64)
        .wgpu()
        .build_eframe(|cc| App::with_model(several_routes(), cc.wgpu_render_state.clone()));
    h.run();
    let save = |h: &mut Harness<'_, App>, title: &str, name: &str| {
        h.run_steps(6);
        let image = h.render().unwrap();
        let ppp = image.width() as f32 / 1300.0;
        let rect = tool_shots::window_rect(h, title).expect("the window");
        let cut = tool_shots::crop(&image, rect, ppp);
        let write = |name: String, i: &image::RgbaImage| {
            crate::write_png(&dir.join(name), i.width(), i.height(), i.as_raw()).unwrap();
        };
        write(format!("{name}.png"), &cut);
        write(format!("screen-{name}.png"), &image);
    };
    h.key_press(egui::Key::G);
    h.run();
    save(&mut h, "Go to structure", "goto-closed");
    h.get_by_label("Other routes (12)").click();
    h.run();
    h.get_by_label("Route south (5)").click();
    h.run();
    // (Scrolled to it, the pointer on the list.)
    h.get_by_label("N1").hover();
    h.run();
    h.input_mut().events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -400.0),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(30);
    // (Off the window: no hover text over the list.)
    h.input_mut().events.push(egui::Event::PointerGone);
    h.run();
    save(&mut h, "Go to structure", "goto-open");
    h.input_mut().events.push(egui::Event::Text("5".into()));
    h.run();
    save(&mut h, "Go to structure", "goto-search");
    h.key_press(egui::Key::Escape);
    h.run();
    drop(h);
    // The circuits of a check, two of the other routes' ticked too.
    let model = several_routes();
    let mut h = Harness::builder()
        .with_size(egui::vec2(420.0, 420.0))
        .wgpu()
        .build_ui_state(
            |ui, chosen: &mut Option<Vec<String>>| {
                let rows = model.object_rows(Kind::Circuits);
                let how = How {
                    reach: tick_list::Reach::Worked,
                    note: crate::check_ui::NOT_RUN,
                    ..How::default()
                };
                tick_list::object_ticks(ui, "shot", &rows, how, chosen, 260.0);
            },
            Some(
                [
                    "Example 1",
                    "Circuit north 1",
                    "Circuit south 1",
                    "Circuit south 2",
                ]
                .map(String::from)
                .to_vec(),
            ),
        );
    h.run();
    let shot = |h: &mut Harness<'_, Option<Vec<String>>>, name: &str| {
        let i = h.render().unwrap();
        crate::write_png(&dir.join(name), i.width(), i.height(), i.as_raw()).unwrap();
    };
    shot(&mut h, "ticks-closed.png");
    let fold = h.get_by_label_contains("Other routes (");
    fold.click();
    h.run();
    let south = h.get_by_label_contains("Route south (");
    south.click();
    h.run();
    shot(&mut h, "ticks-open.png");
}
