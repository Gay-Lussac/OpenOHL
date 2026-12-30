// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests: the magnetic and the electric field with routes worked on
//! (decided 2026-12-17). A field takes every wire of the line whatever is
//! ticked in Versions › Working on…: the same span gives the same field to
//! the last bit; a wire that has no solution is said in the result itself;
//! what is ticked on the other routes is said beside Run.

use super::worked_part::{apart, beside, forget, opened, routes};
use super::*;
use crate::electric_field::ElectricFieldWindow;
use crate::field_common::{FieldPage, Stations};
use crate::magnetic_field::MagneticFieldWindow;
use crate::model::Model;

/// What a run is asked.
#[derive(Debug, Clone, Copy)]
enum Ask {
    /// The profile of one span, at its lowest point.
    OneSpan,
    /// Every span ticked, 10 m beside.
    Ticked,
    /// A cut across the span.
    Cut,
    /// The surfaces around the span.
    Volume,
}

/// The example's main route, a route beside it (14 m off, the same towers
/// and wires) and its branch, nothing joining them: working on one, the
/// display solves that one alone.
pub(super) fn three_routes() -> ohl_line::Line {
    let mut line =
        ohl_line::Line::load(&root().join("examples/synthetic-line/synthetic-line.ohl.json"))
            .unwrap();
    beside(&mut line);
    apart(&mut line);
    line.spacers.clear();
    line
}

/// Waits for a run: its answer.
pub(super) fn wait<T: Send + 'static>(job: &mut crate::job::Job<T>) {
    let started = std::time::Instant::now();
    while job.result.is_none() {
        job.poll();
        assert!(started.elapsed().as_secs() < 300, "no field in 300 s");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// The place of main's first span in the windows' list.
fn span_of(m: &Model) -> usize {
    ohl_electrical::cross_section::line_spans(&m.line)
        .iter()
        .position(|s| s.from == "T1" && s.to == "T2")
        .unwrap()
}

/// The magnetic and the electric field of `ask`, each as a window computes
/// it with `on` worked on (none: every route): everything but the notes,
/// each number as it is (a Rust `{:?}` of an f64 gives its every bit), and
/// the notes.
fn fields(m: &mut Model, on: &[&str], ask: Ask) -> [(String, Vec<String>); 2] {
    let ctx = egui::Context::default();
    m.set_work_routes(routes(on));
    forget(m);
    m.ensure_drawn(0);
    assert_eq!(
        m.cases[0].ready,
        on.is_empty(),
        "the display solves the routes worked on only"
    );
    let circuits = ohl_electrical::magnetic::circuits(&m.line);
    let span = span_of(m);
    let one = Stations::One {
        span,
        fraction: None,
    };
    let mut w = MagneticFieldWindow::default();
    for c in &circuits {
        w.set_current(&c.label(), 600.0);
    }
    w.page = FieldPage::Profiles;
    match ask {
        Ask::OneSpan => w.stations = one.clone(),
        Ask::Ticked => w.stations = Stations::Beside { distance: 10.0 },
        Ask::Cut => w.add_cut(m, span, crate::span_pick::CutAt::Mid),
        Ask::Volume => {
            w.tick_only(m, span);
            w.set_views(None, None, Some(4.0));
        }
    }
    w.start(m, &ctx);
    wait(&mut w.job);
    let a = match w.job.result.take().unwrap() {
        Ok(a) => a,
        Err(e) => panic!("{ask:?}, {on:?}: {e}"),
    };
    let mut magnetic = a.field.clone();
    let magnetic_notes = std::mem::take(&mut magnetic.notes);
    let outputs = magnetic.profiles.len() + magnetic.cuts.len() + magnetic.volumes.len();
    assert!(outputs > 0, "{ask:?}, {on:?}: nothing computed");
    let mut w = ElectricFieldWindow::default();
    for c in &circuits {
        w.set_voltage(&c.label(), 400.0);
    }
    w.set_tiled(false);
    w.page = FieldPage::Profiles;
    match ask {
        Ask::OneSpan => w.stations = one,
        Ask::Ticked => w.stations = Stations::Beside { distance: 10.0 },
        Ask::Cut => w.add_cut(m, span, crate::span_pick::CutAt::Mid),
        Ask::Volume => {
            w.tick_only(m, span);
            w.set_views(None, Some(4.0));
        }
    }
    w.start(m, &ctx);
    wait(&mut w.job);
    let a = match w.job.result.take().unwrap() {
        Ok(a) => a,
        Err(e) => panic!("{ask:?}, {on:?}: {e}"),
    };
    let mut electric = a.field.clone();
    let electric_notes = std::mem::take(&mut electric.notes);
    let outputs = electric.profiles.len() + electric.cuts.len() + electric.volumes.len();
    assert!(outputs > 0, "{ask:?}, {on:?}: nothing computed");
    [
        (format!("{magnetic:?}"), magnetic_notes),
        (format!("{electric:?}"), electric_notes),
    ]
}

/// The same span, its own route worked on, another route only (one beside
/// it, one further on), every route: the same magnetic and electric field,
/// to the last bit — its wires and those of every route near are in it. The
/// cuts, the volumes and the ticked spans, which are run on the routes
/// worked on, the same as on every route.
#[test]
fn a_span_has_the_same_field_whatever_is_worked_on() {
    let line = three_routes();
    let mut m = opened("same-field", &line);
    let whole = fields(&mut m, &[], Ask::OneSpan);
    for on in [&["main"][..], &["twin"], &["branch"]] {
        let part = fields(&mut m, on, Ask::OneSpan);
        for (k, what) in ["magnetic", "electric"].into_iter().enumerate() {
            assert!(
                part[k].0 == whole[k].0,
                "the {what} field of one span differs with {on:?} worked on"
            );
            assert!(
                !part[k].1.iter().any(|n| crate::field_unsolved::is(n)),
                "every wire has a solution: {:?}",
                part[k].1
            );
        }
    }
    // The route beside is in it: without its wires both fields are others.
    let mut alone = line.clone();
    alone.sections.retain(|s| !s.id.starts_with("U-"));
    let alone = fields(&mut opened("one-field", &alone), &[], Ask::OneSpan);
    for k in 0..2 {
        assert!(alone[k].0 != whole[k].0);
    }
    for ask in [Ask::Cut, Ask::Volume] {
        let whole = fields(&mut m, &[], ask);
        let part = fields(&mut m, &["main"], ask);
        for (k, what) in ["magnetic", "electric"].into_iter().enumerate() {
            assert!(
                part[k].0 == whole[k].0,
                "{ask:?}: the {what} field differs with main worked on"
            );
        }
    }
    // The ticked spans: those of the routes worked on, each as on every
    // route.
    let profiles = |m: &mut Model, on: &[&str]| {
        fields(m, on, Ask::Ticked).map(|f| {
            f.0.split("Profile { ")
                .skip(1)
                .map(|p| p.split("max_").next().unwrap().to_owned())
                .collect::<Vec<_>>()
        })
    };
    let (all, part) = (profiles(&mut m, &[]), profiles(&mut m, &["main"]));
    for k in 0..2 {
        assert!(!part[k].is_empty() && part[k].len() < all[k].len());
        assert!(part[k].iter().all(|p| all[k].contains(p)));
    }
}

/// Both windows say what the solve of the wires leaves out, in a field's
/// words and once (2026-12-25): the structures rigid, with the calculation
/// level the line asks for, and the tension strings without a weight.
#[test]
fn a_field_says_what_the_solve_of_its_wires_leaves_out() {
    let mut line = three_routes();
    let string = (line.structures.iter_mut())
        .find_map(|s| s.strings.first_mut())
        .expect("a string");
    (string.insulator, string.weight, string.strain) = (None, 0.0, true);
    line.solver.structures = ohl_line::StructuresInSolve::Linear;
    let mut m = opened("field-notes", &line);
    for (what, (_, notes)) in
        ["magnetic", "electric"]
            .into_iter()
            .zip(fields(&mut m, &[], Ask::OneSpan))
    {
        for said in ["the structures rigid", "STRINGS WITHOUT A WEIGHT"] {
            let of: Vec<_> = notes.iter().filter(|n| n.contains(said)).collect();
            assert_eq!(of.len(), 1, "{what}, {said}: {notes:?}");
            assert!(of[0].contains("NOT ON THE SAFE SIDE"), "{what}: {of:?}");
            assert!(of[0].contains("can be larger than shown"), "{what}: {of:?}");
        }
        assert!(
            notes.iter().any(|n| n.contains("calculation level 3")),
            "{what}: {notes:?}"
        );
    }
}

/// A section of the route beside with a wire that is not in the library has
/// no solution: its wires are missing from both fields, whichever route is
/// worked on. The result says so first — NOT ON THE SAFE SIDE, the section,
/// its route, how far, why it can be unsafe, what makes it safe — in the
/// window, and in a saved run's summary.
#[test]
fn a_wire_without_a_solution_is_said_first() {
    let mut line = three_routes();
    line.sections
        .iter_mut()
        .find(|s| s.id == "U-S1")
        .unwrap()
        .cable = "a-wire-not-in-the-library".into();
    let mut m = opened("missing-wire", &line);
    for on in [&[][..], &["main"], &["branch"]] {
        for (what, (_, notes)) in
            ["magnetic", "electric"]
                .into_iter()
                .zip(fields(&mut m, on, Ask::OneSpan))
        {
            let n = &notes[0];
            assert!(crate::field_unsolved::is(n), "{what}, {on:?}: {notes:?}");
            for said in [
                "NOT ON THE SAFE SIDE",
                "1 section",
                "U-S1 (route twin; 14 m in plan from the places computed; no solution: ",
                "What is left out",
                "Why it can be unsafe",
                "far too low",
                "What makes it safe",
            ] {
                assert!(n.contains(said), "{said} in: {n}");
            }
            assert!(
                crate::field_unsolved::summary(&notes).contains("NOT ON THE SAFE SIDE"),
                "{notes:?}"
            );
            assert!(crate::field_unsolved::summary(&notes[1..]).is_empty());
        }
    }
    // Drawn in the window's results, before its outputs, not on hover.
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 1000.0))
        .build_eframe(|_| App::with_model(m, None));
    h.run_steps(3);
    let ctx = h.ctx.clone();
    {
        let r = h.state_mut().ready().unwrap();
        r.model.set_work_routes(routes(&["main"]));
        r.magnetic_field.show(0);
        for c in ohl_electrical::magnetic::circuits(&r.model.line) {
            r.magnetic_field.set_current(&c.label(), 600.0);
        }
        r.magnetic_field.stations = Stations::One {
            span: span_of(&r.model),
            fraction: None,
        };
        r.magnetic_field.start(&r.model, &ctx);
    }
    let started = std::time::Instant::now();
    while h
        .state_mut()
        .ready()
        .unwrap()
        .magnetic_field
        .job
        .result
        .is_none()
    {
        h.step();
        assert!(started.elapsed().as_secs() < 300, "no field in 300 s");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    h.run_steps(5);
    // Its short line in sight; the whole on a click.
    let mark = h
        .get_by_label_contains("⏵ Wires are missing from the field")
        .rect();
    note_colours::assert_red(&h, "Magnetic field");
    let outputs = h.get_by_label("Show plot").rect();
    assert!(mark.top() < outputs.top(), "{mark:?} {outputs:?}");
    note_colours::open_every_note(&mut h);
    let whole = "NOT ON THE SAFE SIDE: wires are missing from the field";
    assert!(h.query_by_label_contains(whole).is_some());
    note_colours::assert_red(&h, "Magnetic field, opened");
}

/// Beside Run stands how many sections are ticked on routes not worked on,
/// and whether they are run. An untouched scope of a check that runs what
/// is ticked has none: it covers the routes worked on; Whole line has them
/// all.
#[test]
fn ticks_on_other_routes_are_said_beside_run() {
    use crate::check_ui::{Scope, others_in, others_words, run_words};
    let line = three_routes();
    let mut m = opened("beside-run", &line);
    let ctx = egui::Context::default();
    let mut scope = Scope::default();
    assert_eq!(others_in(&m, &scope, true), 0, "every route worked on");
    assert_eq!(others_words(&m, 3, "section", true), None);
    m.set_work_routes(routes(&["twin"]));
    let on = crate::check_ui::RouteOn::of(&m).unwrap().sections.len();
    let all = m.line.sections.len();
    assert!(on >= 2 && all - on >= 2, "{on} of {all}");
    let said = |m: &Model, scope: &Scope, run| run_words(&ctx, "t", m, scope, true, run);
    let words = said(&m, &scope, true);
    assert_eq!(others_in(&m, &scope, true), 0);
    assert!(
        words.ends_with(&format!("the routes worked on, {on} of {all} sections")),
        "{words}"
    );
    scope.whole_line = true;
    let words = said(&m, &scope, true);
    assert!(
        words.ends_with(&format!(
            "{} sections ticked on routes not worked on: run too",
            all - on
        )),
        "{words}"
    );
    scope.whole_line = false;
    // A check that keeps to the routes worked on whatever is ticked.
    assert_eq!(others_in(&m, &scope, false), all - on);
    assert!(said(&m, &scope, false).ends_with("not worked on: kept, not run"));
    // Only one of the route worked on ticked: nothing more to say.
    scope.sections = Some(vec!["U-S1".into()]);
    assert_eq!(others_in(&m, &scope, true), 0);
    assert!(!said(&m, &scope, true).contains("not worked on"));
    scope.sections = Some(vec!["U-S1".into(), "S1".into()]);
    assert_eq!(others_in(&m, &scope, true), 1);
    assert!(said(&m, &scope, true).contains("1 section ticked on routes not worked on"));
}

/// The picture of a field that lacks a wire, with another route worked on:
/// a PNG in `OHL_RENDER_PNG` (made as `USER=tester`, invented lines).
#[test]
fn worked_fields_rendered_for_review() {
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
    let mut line = three_routes();
    for s in &mut line.sections {
        if s.id == "U-S1" {
            s.cable = "wire-not-in-the-library".into();
        }
    }
    let m = opened("missing-wire-shot", &line);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1300.0, 900.0))
        .with_max_steps(64)
        .wgpu()
        .build_eframe(|cc| App::with_model(m, cc.wgpu_render_state.clone()));
    h.run_steps(4);
    let ctx = h.ctx.clone();
    {
        let r = h.state_mut().ready().unwrap();
        r.model.set_work_routes(routes(&["main"]));
        r.magnetic_field.show(0);
        for c in ohl_electrical::magnetic::circuits(&r.model.line) {
            r.magnetic_field.set_current(&c.label(), 600.0);
        }
        r.magnetic_field.stations = Stations::One {
            span: span_of(&r.model),
            fraction: None,
        };
        r.magnetic_field.start(&r.model, &ctx);
    }
    for _ in 0..3000 {
        h.step();
        let r = h.state_mut().ready().unwrap();
        if r.magnetic_field.job.result.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    h.run_steps(8);
    let save = |h: &mut Harness<'_, App>, title: &str, name: &str| {
        let image = h.render().unwrap();
        let ppp = image.width() as f32 / 1300.0;
        let rect = tool_shots::window_rect(h, title).expect("the window");
        let cut = tool_shots::crop(&image, rect, ppp);
        crate::write_png(&dir.join(name), cut.width(), cut.height(), cut.as_raw()).unwrap();
    };
    save(&mut h, "Magnetic field", "field-missing-wire.png");
    // Beside Run: what is ticked on the other routes.
    {
        let r = h.state_mut().ready().unwrap();
        r.magnetic_field.open = false;
        r.wire_tensions.open = true;
    }
    h.run_steps(8);
    save(&mut h, "Wire tensions", "beside-run.png");
}
