// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! On a large line the display solves what the views show (decided
//! 2026-12-22; [`crate::view_solves`]): the whole line's results, bit for
//! bit, whatever is solved together and whatever the calculation level;
//! kept, so that coming back solves nothing, up to a bound; never taken for
//! the whole line; drawn and said as not solved yet elsewhere; nothing from
//! afar. (The tests' lines are small: the limit from which the view decides
//! set to none.)

use super::worked_part::{answers, apart, beside, beside_only, example, forget, opened, routes};
use super::*;
use crate::model::{Model, Solved};
use crate::view_solves::{BATCHES, ViewSolves};
use crate::worked_part::{NOT_YET, Why};
use std::collections::BTreeSet;

/// `m` solved by the view from its first section on.
fn by_view(mut m: Model) -> Model {
    forget(&mut m);
    m.view = ViewSolves::above(Some(0));
    assert!(m.by_view());
    m
}

fn shows(m: &mut Model, ids: &[&str]) {
    m.view_shows(ids.iter().map(|s| (*s).to_owned()).collect());
}

/// The cases `wanted` asked for as every frame does, until nothing more is
/// solved; how many batches came.
fn settle(m: &mut Model, wanted: &[usize]) -> usize {
    let ctx = egui::Context::default();
    let t = std::time::Instant::now();
    let mut batches = 0;
    loop {
        m.want(wanted.iter().copied(), &ctx);
        if m.solving.is_empty() {
            return batches;
        }
        let (_, in_view) = m.poll_solved();
        batches += usize::from(in_view);
        assert!(t.elapsed().as_secs() < 600, "not settled in 10 min");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

/// Case `k` of `m`, solved for the views, against `whole`: every section
/// and jumper it holds the whole line's to the last digit, nothing of the
/// others in it; those held.
fn assert_exact(m: &Model, k: usize, whole: &Solved, what: &str) -> BTreeSet<String> {
    let c = &m.cases[k];
    assert!(!c.ready && !c.solved_as_shown(), "{what}: not the whole");
    let part = c
        .covers
        .as_ref()
        .unwrap_or_else(|| panic!("{what}: a part"));
    for id in part.sections.iter().chain(&part.jumpers) {
        assert_eq!(answers(c, id), answers(whole, id), "{what}: {id}");
    }
    assert!(c.shapes.iter().all(|s| part.sections.contains(&s.section)));
    assert!(c.jumpers.iter().all(|j| part.jumpers.contains(&j.jumper)));
    assert!(c.asked.is_subset(&part.sections), "{what}");
    // The jumpers at the sections the views asked for are there.
    for j in &m.line.jumpers {
        let at = [&j.from, &j.to].into_iter().filter_map(|e| e.point());
        let ends: Vec<&ohl_line::Section> = at
            .filter_map(|p| m.line.sections.iter().find(|s| s.points.contains(p)))
            .collect();
        if ends.iter().any(|s| c.asked.contains(&s.id)) {
            assert!(part.jumpers.contains(&j.id), "{what}: {}", j.id);
        }
    }
    part.sections.clone()
}

/// Whatever solves sections together — a jumper between routes, a spacer,
/// jumpers whose own pull counts, one cut short, parameters of a route —,
/// and at every calculation level: what a view shows is solved as on the
/// whole line, alone and with what was shown before; shown again, nothing
/// is solved.
#[test]
fn what_the_view_shows_is_solved_as_on_the_whole_line() {
    type Change = fn(&mut ohl_line::Line);
    let pull: Change = |l| {
        apart(l);
        l.solver.jumper_loads = ohl_line::JumperLoads::Pull;
    };
    let pull_beside: Change = |l| {
        beside_only(l);
        l.solver.jumper_loads = ohl_line::JumperLoads::Pull;
    };
    let parameters: Change = |l| {
        beside_only(l);
        let mut p = l.parameters();
        p.defaults.insulator_stiffness *= 0.25;
        l.routes.last_mut().unwrap().parameters = Some(p);
    };
    let cut: Change = |l| {
        beside_only(l);
        let j = l.jumpers.last_mut().unwrap();
        j.length = Some(13.99);
        j.sag = None;
    };
    let linear: Change = |l| {
        beside(l);
        l.solver.structures = ohl_line::StructuresInSolve::Linear;
    };
    let full: Change = |l| {
        beside(l);
        l.solver.structures = ohl_line::StructuresInSolve::Full;
    };
    let cases: [(&str, Change); 8] = [
        ("apart", apart),
        ("beside", beside),
        ("pull", pull),
        ("pull-beside", pull_beside),
        ("parameters", parameters),
        ("cut", cut),
        ("level-3", linear),
        ("level-4", full),
    ];
    for (name, change) in cases {
        let mut line = example();
        change(&mut line);
        let mut m = by_view(opened(&format!("view-{name}"), &line));
        let k = m
            .cases
            .iter()
            .position(|c| c.case.name == "high wind")
            .unwrap_or(0);
        let whole = Solved::as_shown(&m.line, &m.library, m.cases[k].case.clone());
        let ids: Vec<String> = m.line.sections.iter().map(|s| s.id.clone()).collect();
        let mut parts = 0;
        for id in &ids {
            // Alone, then the others one after the other with it.
            forget(&mut m);
            for next in std::iter::once(id).chain(ids.iter().filter(|x| *x != id)) {
                shows(&mut m, &[next]);
                settle(&mut m, &[k]);
                assert!(m.view_up(k) && m.cases[k].holds(next), "{name}: {next}");
                if m.cases[k].ready {
                    // (It closes over the whole line.)
                    for id in &ids {
                        assert_eq!(answers(&m.cases[k], id), answers(&whole, id), "{name}");
                    }
                    break;
                }
                parts += 1;
                assert_exact(&m, k, &whole, &format!("{name}: {next} after {id}"));
            }
            // Back: nothing solved.
            let serial = m.cases[k].serial;
            shows(&mut m, &[id]);
            assert_eq!(settle(&mut m, &[k]), 0, "{name}: {id} again");
            assert_eq!(m.cases[k].serial, serial);
        }
        assert!(parts > 0, "{name}");
    }
}

/// The attachments moved by the structures' reference state in use (level
/// 3): the whole line's too.
#[test]
fn the_reference_state_moves_what_the_view_shows() {
    let m = typed_project("view-reference");
    let (types, sections) = (
        m.types.as_ref().map(|(t, _)| t.clone()).unwrap_or_default(),
        m.section_library().unwrap_or_default(),
    );
    let weather: Vec<_> = m.cases.iter().map(|c| c.case.clone()).collect();
    let solved = ohl_loads::reference::solve_reference(
        &m.line,
        &m.library,
        &types,
        &sections,
        &weather,
        "high wind",
        &ohl_loads::default_budget(),
        None,
        None,
    )
    .unwrap();
    let mut reference = ohl_line::reference::StructureReference::new("high wind");
    reference.state = Some(solved.state);
    let mut stored = m.stored_line().unwrap().clone();
    apart(&mut stored);
    stored.reference = Some(reference);
    let m = typed_project_edited("view-reference-2", |_| {}, |l| *l = stored);
    let mut m = by_view(m);
    assert!(m.line.reference.is_some());
    shows(&mut m, &["S1"]);
    settle(&mut m, &[0]);
    let whole = Solved::as_shown(&m.line, &m.library, m.cases[0].case.clone());
    assert!(!assert_exact(&m, 0, &whole, "reference").is_empty());
}

/// A country of 240 pylons looked at here and there, a few sections at a
/// time and more than a batch at once: as on the whole line. With the
/// jumpers' own pull everything is solved together: the whole network, or
/// all of it but a few.
#[test]
fn a_country_is_solved_where_it_is_looked_at() {
    let country = ohl_synth::country(&ohl_synth::Settings {
        pylons: 240,
        extent_scale: 0.15,
        ..Default::default()
    })
    .unwrap();
    let mut m = by_view(opened("view-country", &country.line));
    let ids: Vec<String> = m.line.sections.iter().map(|s| s.id.clone()).collect();
    let whole = Solved::as_shown(&m.line, &m.library, m.cases[0].case.clone());
    let mut held = 0;
    for start in [0, ids.len() / 2, ids.len() / 3] {
        m.view_shows(ids.iter().skip(start).take(12).cloned().collect());
        settle(&mut m, &[0]);
        let part = assert_exact(&m, 0, &whole, "country");
        assert!(part.len() > held && part.len() < ids.len());
        held = part.len();
    }
    // More than a batch: one after the other, the nearest first.
    assert!(ids.len() > BATCHES[0], "{}", ids.len());
    forget(&mut m);
    m.view_shows(ids.clone());
    let ctx = egui::Context::default();
    m.want([0], &ctx);
    while !m.poll_solved().1 {
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let first: BTreeSet<String> = ids.iter().take(BATCHES[0]).cloned().collect();
    assert_eq!(*m.cases[0].asked, first);
    let said = m.view_words(0).unwrap();
    assert!(
        said.contains(" of ") && said.contains("the checks solve all"),
        "{said}"
    );
    assert!(settle(&mut m, &[0]) >= 1);
    for id in &ids {
        assert_eq!(answers(&m.cases[0], id), answers(&whole, id), "{id}");
    }
}

/// What is kept is bounded: beyond it the longest unseen go, what is in
/// view stays; the rest exact all along.
#[test]
fn the_sections_kept_are_bounded_and_those_in_view_stay() {
    let country = ohl_synth::country(&ohl_synth::Settings {
        pylons: 240,
        extent_scale: 0.15,
        ..Default::default()
    })
    .unwrap();
    let mut m = by_view(opened("view-kept", &country.line));
    m.view.kept = 40;
    let ids: Vec<String> = m.line.sections.iter().map(|s| s.id.clone()).collect();
    let whole = Solved::as_shown(&m.line, &m.library, m.cases[0].case.clone());
    for step in 0..12 {
        m.view_shows(ids[step * 12..][..20].to_vec());
        settle(&mut m, &[0]);
        assert_exact(&m, 0, &whole, "kept");
        assert!(m.cases[0].asked.len() <= 40, "{}", m.cases[0].asked.len());
        assert!(ids[step * 12..][..20].iter().all(|id| m.cases[0].holds(id)));
    }
    assert!(!m.cases[0].asked.contains(&ids[0]), "the first let go");
    assert!(
        m.cases[0].asked.contains(&ids[11 * 12 - 1]),
        "the last kept"
    );
    // More in view than is kept: the nearest, said.
    m.view_shows(ids[..60].to_vec());
    settle(&mut m, &[0]);
    let said = m.view_words(0).unwrap();
    assert!(
        said.contains("40 of the nearest 40 of 60 sections in view"),
        "{said}"
    );
    // The other cases, not displayed: let go beyond three times as many.
    m.shown_cases = vec![0];
    for k in 0..m.cases.len() {
        settle(&mut m, &[k]);
        m.recently_wanted.clear();
    }
    let held: usize = m.cases.iter().map(|c| c.asked.len()).sum();
    assert!(m.cases[0].answered(), "the one displayed stays");
    assert!(m.cases.iter().any(|c| !c.answered()), "{held}");
}

/// Never taken for the whole line: an export waits, a check solves its own
/// scope, a table asks for every section; asked whole it is solved whole.
#[test]
fn a_case_solved_for_the_view_is_never_the_whole_line() {
    let mut line = example();
    apart(&mut line);
    let mut m = by_view(opened("view-never", &line));
    let all: Vec<usize> = (0..m.cases.len()).collect();
    shows(&mut m, &["S1"]);
    settle(&mut m, &all);
    for c in &m.cases {
        assert!(!c.ready && !c.solved_as_shown() && !c.drawn_for(None) && c.answered());
        assert!(c.holds("S1") && !c.holds("S3"));
    }
    assert!(all.iter().all(|&k| m.drawn_up(k)), "the views are");
    // An export of every case waits for each whole.
    assert!(crate::plugins::export_note(&m).contains(&format!("{} of", m.cases.len())));
    // A run on the whole line does not take it; one on S1 alone may.
    let scope = crate::check_ui::Scope::default();
    let on = crate::run_on::RunOn::of(&m, &scope, crate::run_on::Reads::Own);
    assert!(on.solved(&m.cases[0]).is_none());
    // Why a value is missing, and that it is asked for then.
    assert_eq!(m.missing("S3", 0), Some(Why::NotYet));
    assert_eq!(m.missing("S1", 0), None);
    assert!(!m.not_worked("S3", 0));
    let why = crate::worked_part::why_no_value(&m, "S3", 0).unwrap();
    assert!(why.contains(NOT_YET), "{why}");
    settle(&mut m, &[0]);
    assert!(m.cases[0].holds("S3") && !m.cases[1].holds("S3"));
    // A table of every section: all worked on solved.
    m.ask_every();
    settle(&mut m, &[1]);
    assert!(m.cases[1].ready);
    // A check, a script: whole now, the same.
    m.ensure_solved(2);
    let whole = Solved::as_shown(&m.line, &m.library, m.cases[2].case.clone());
    assert!(m.cases[2].ready);
    for id in ["S1", "S2", "S3"] {
        assert_eq!(answers(&m.cases[2], id), answers(&whole, id));
    }
    assert!(m.missing("S3", 2).is_none());
}

/// With routes ticked the view chooses within them: a section off them is
/// "not worked on" however near, one of them not seen yet "not solved
/// yet"; each drawn so.
#[test]
fn the_view_chooses_within_the_routes_worked_on() {
    let mut line = example();
    apart(&mut line);
    let mut m = by_view(opened("view-within", &line));
    m.set_work_routes(routes(&["main"]));
    shows(&mut m, &["S1", "S3"]);
    assert_eq!(m.view.shown.sections, ["S1"]);
    settle(&mut m, &[0]);
    assert!(m.cases[0].holds("S1") && !m.cases[0].holds("S2") && !m.cases[0].holds("S3"));
    assert_eq!(m.missing("S2", 0), Some(Why::NotYet));
    assert_eq!(m.missing("S3", 0), Some(Why::NotWorkedOn));
    let drawn: Vec<(String, Why)> = m
        .not_calculated_shown(0)
        .iter()
        .map(|d| (d.section.clone(), d.why))
        .collect();
    assert_eq!(
        drawn,
        [
            ("S2".to_owned(), Why::NotYet),
            ("S3".to_owned(), Why::NotWorkedOn)
        ]
    );
    let words = |id: &str| {
        let all = m.not_calculated();
        all.get(id).unwrap().words()
    };
    assert!(words("S2").contains(NOT_YET) && words("S3").contains("not worked on"));
    let said = m.view_words(0).unwrap();
    assert_eq!(
        said,
        "Solved: 1 section in view; the checks solve all 2 of the routes worked on"
    );
    // Hidden, the other routes' go; those not solved yet stay.
    let faded = |m: &Model| {
        crate::scene::WireMaker::new(m, &m.line, &m.cases, 0, true, None)
            .items(0, true)
            .iter()
            .filter(|i| matches!(i, crate::scene::WireItem::Faded { .. }))
            .count()
    };
    let both = faded(&m);
    m.hide_other_routes = true;
    assert!(faded(&m) > 0 && faded(&m) < both);
}

/// Edits: what was solved for the views is solved again on the line as it
/// is now, an edited section with it; a drag moves its wires, given up they
/// are back.
#[test]
fn an_edit_solves_again_what_the_views_showed() {
    let m = synthetic_project_with("view-edits", |l| {
        beside(l);
        apart(l);
        l.spacers.clear();
    });
    let mut m = by_view(m);
    m.shown_cases = vec![0];
    shows(&mut m, &["S1", "U-S1"]);
    settle(&mut m, &[0, 1]);
    let exact = |m: &Model, k: usize, what: &str| {
        let whole = Solved::as_shown(&m.line, &m.library, m.cases[k].case.clone());
        assert_exact(m, k, &whole, what)
    };
    for id in ["T2", "T7", "U3", "T3"] {
        let p = m.line.structure(id).unwrap().position;
        m.apply(
            "moved",
            ohl_session::Command::MoveStructure {
                id: id.into(),
                position: [p[0] + 1.0, p[1], p[2] + 0.5],
            },
        )
        .unwrap();
        if id == "T7" {
            // (With the branch's section edited, all but one: what solves
            // them is the whole line, left to the background.)
            assert!(!m.cases[0].answered());
            settle(&mut m, &[0]);
        }
        let held = exact(&m, 0, id);
        assert!(
            held.contains("S1") && held.contains("U-S1"),
            "{id}: {held:?}"
        );
        settle(&mut m, &[0]);
        exact(&m, 0, id);
    }
    // Dragged: its wires follow at once; given up, back to the last digit.
    let before = answers(&m.cases[0], "S1");
    let p = m.line.structure("T2").unwrap().position;
    m.preview_move(0, "T2", [p[0], p[1] + 3.0, p[2]]);
    let ctx = egui::Context::default();
    m.want([0], &ctx);
    assert!(m.solving.is_empty(), "nothing in the background meanwhile");
    exact(&m, 0, "dragged");
    assert!(answers(&m.cases[0], "S1") != before);
    // (What is not solved moves with it too.)
    let drawn = m.not_calculated();
    let index = m.line_index();
    for (id, d) in drawn.iter() {
        let s = m.line.section_by_id(id).unwrap();
        let anew =
            crate::worked_part::NotCalculated::of(&m.line, &index, &m.library, s, Why::NotYet);
        assert_eq!(**d, anew, "{id}");
    }
    drop(index);
    m.cancel_preview(0, "T2");
    exact(&m, 0, "given up");
    assert_eq!(answers(&m.cases[0], "S1"), before);
    m.undo().unwrap();
    exact(&m, 0, "undone");
    // Solved whole by a check, then edited: what the views show.
    m.ensure_solved(0);
    let p = m.line.structure("T2").unwrap().position;
    m.whole_wanted.clear();
    m.apply(
        "moved",
        ohl_session::Command::MoveStructure {
            id: "T2".into(),
            position: [p[0] + 0.5, p[1], p[2]],
        },
    )
    .unwrap();
    assert!(exact(&m, 0, "whole, edited").contains("S1"));
}

/// The window: near, the sections in view are solved, said in the status
/// bar; from afar nothing is; what is selected is solved wherever it is.
/// Opened, a line of less than the limit is solved whole as before.
#[test]
fn the_window_solves_where_it_looks() {
    let model = synthetic_project_with("view-window", apart);
    assert!(
        !model.by_view() && model.cases[0].ready,
        "a small line: whole"
    );
    let mut m = by_view(model);
    m.shown_cases = vec![0];
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 1000.0))
        .build_eframe(|_| App::with_model(m, None));
    let wait = |h: &mut Harness<'static, App>, done: &dyn Fn(&crate::app::Ready) -> bool| {
        for _ in 0..600 {
            h.step();
            if done(h.state_mut().ready().unwrap()) {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        false
    };
    h.run_steps(2);
    // From afar: nothing (the profile closed: it asks for its own).
    h.state_mut().close_tab(crate::app::Tab::Profile);
    h.state_mut().close_tab(crate::app::Tab::Plan);
    if let Some(c) = h.state_mut().ready().unwrap().view3d.camera.as_mut() {
        c.distance = 60_000.0;
    }
    h.run_steps(5);
    std::thread::sleep(crate::view_solves::REST * 2);
    assert!(wait(&mut h, &|r| r.model.solving.is_empty()));
    forget(&mut h.state_mut().ready().unwrap().model);
    h.run_steps(5);
    std::thread::sleep(crate::view_solves::REST * 2);
    h.run_steps(5);
    {
        let r = h.state_mut().ready().unwrap();
        assert_eq!(r.model.view.shown.in_view, 0);
        assert!(!r.model.cases[0].answered() && r.model.solving.is_empty());
        r.select(crate::selection::Selection::Span {
            section: "S3".into(),
            span: 0,
        });
    }
    assert!(wait(&mut h, &|r| r.model.cases[0].holds("S3")), "selected");
    assert!(!h.state_mut().ready().unwrap().model.cases[0].holds("S1"));
    // Near.
    if h.state_mut().ready().unwrap().view3d.camera.is_none() {
        return; // (No graphics here.)
    }
    let r = h.state_mut().ready().unwrap();
    if let Some(c) = r.view3d.camera.as_mut() {
        c.distance = 3_000.0;
    }
    assert!(
        wait(&mut h, &|r| ["S1", "S2"]
            .iter()
            .all(|id| r.model.cases[0].holds(id))),
        "in view"
    );
    h.run_steps(3);
    assert!(
        h.query_by_label_contains("sections in view; the checks solve all 3")
            .is_some()
    );
}
