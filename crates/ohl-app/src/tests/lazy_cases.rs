// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests: after an ordinary edit the work does not depend on the number
//! of weather cases (decided 2026-11-29): the cases shown are solved at
//! once, the few shown just before in the background once the edits
//! have settled, every other one when it is needed.

use super::*;

/// Runs the background catch-up as the window's frames do (the edits
/// settled) until nothing more is being solved; the cases it solved and
/// how long it took.
fn settle(m: &mut model::Model, ctx: &egui::Context) -> (Vec<usize>, std::time::Duration) {
    let before: Vec<bool> = m.cases.iter().map(|c| c.ready).collect();
    m.catch_up_after = Some(model::SETTLE);
    if let Some(at) = m.edited_at {
        m.edited_at = Some(at - model::SETTLE);
    }
    let t = std::time::Instant::now();
    loop {
        m.catch_up(ctx);
        m.poll_solving();
        if m.solving.is_empty() {
            m.catch_up(ctx);
            if m.solving.is_empty() {
                break;
            }
        }
        assert!(t.elapsed().as_secs() < 1800, "not settled in 30 min");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let solved = (0..m.cases.len())
        .filter(|&k| m.cases[k].ready && !before[k])
        .collect();
    (solved, t.elapsed())
}

/// The example (five weather cases, all solved), case 0 shown, cases 2
/// and 3 shown a while before: a structure moved re-solves case 0 at
/// once; once the edits have settled the catch-up solves 2 and 3 (the
/// few shown just before) and nothing else — 1 and 4 stay pending
/// (before 2026-11-29 every case was solved there). Each pending case
/// asked for, by a check or by the views, equals a full solve of the
/// line bit for bit; the drawings with every weather case wait for every
/// case and then draw them all.
#[test]
fn an_edit_leaves_the_cases_not_shown_to_when_they_are_needed() {
    let mut m = synthetic_project("lazy-edit");
    let ctx = egui::Context::default();
    let n = m.cases.len();
    assert_eq!(n, 5);
    assert!(m.cases.iter().all(|c| c.ready));
    m.shown_cases = vec![0];
    m.selection_case = None;
    m.display_cases.clear();
    let long_ago = std::time::Instant::now() - std::time::Duration::from_secs(60);
    m.recently_wanted = [
        (2, long_ago),
        (3, long_ago - std::time::Duration::from_secs(1)),
    ]
    .into_iter()
    .collect();
    assert_eq!(m.recent_cases(), [2, 3], "the latest first");
    let p = m.line.structure("T6").unwrap().position;
    m.apply(
        "moved T6",
        ohl_session::Command::MoveStructure {
            id: "T6".into(),
            position: [p[0] + 4.0, p[1], p[2]],
        },
    )
    .unwrap();
    let ready: Vec<usize> = (0..n).filter(|&k| m.cases[k].ready).collect();
    assert_eq!(ready, [0], "the case shown at once");
    let (solved, _) = settle(&mut m, &ctx);
    assert_eq!(
        solved,
        [2, 3],
        "the catch-up: the cases shown just before only"
    );
    assert!(m.edited_at.is_none(), "nothing left to catch up");
    assert!(!m.cases[1].ready && !m.cases[4].ready, "the others pending");
    assert_solved_fully(&m);
    // The drawings with every weather case: refused while any is pending,
    // saying so.
    let mut w = crate::drawings::DrawingsWindow {
        route: Some(0),
        out: Some(std::env::temp_dir()),
        all_cases: true,
        ..Default::default()
    };
    let e = crate::drawings::Input::new(&m, 0, &w).err().unwrap();
    assert!(e.contains("2 of 5 weather cases are being solved"), "{e}");
    // A pending case shown: solved in the background as the views ask.
    m.want([4], &ctx);
    let t = std::time::Instant::now();
    while !m.cases[4].ready {
        m.poll_solving();
        assert!(t.elapsed().as_secs() < 60, "not solved in 60 s");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    // One asked for by a check.
    m.ensure_solved(1);
    assert!(m.cases.iter().all(|c| c.ready));
    assert_solved_fully(&m);
    let input = crate::drawings::Input::new(&m, 0, &w).unwrap();
    assert_eq!(input.cases.len(), n, "every case drawn");
    w.all_cases = false;
    assert_eq!(
        crate::drawings::Input::new(&m, 0, &w).unwrap().cases.len(),
        1
    );
}

/// Times an ordinary edit and what follows it on the project
/// `OHL_PROJECT` (a copy: it is changed; else the example line with
/// structure types): the edit, the background catch-up once the edits
/// have settled (which cases, how long), and a pending case shown (solved
/// in the background as the views ask for it) and asked for by a check.
#[test]
#[ignore = "times an edit and its catch-up on the project OHL_PROJECT (a copy: it is changed)"]
fn edit_catch_up_timing() {
    use std::time::Instant;
    let t = Instant::now();
    let mut m = match ohl_core::env::var("OHL_PROJECT") {
        Ok(file) => model::load(
            Sources {
                file: file.into(),
                point_budget: 0,
                ..Sources::default()
            },
            &|_| {},
        )
        .unwrap(),
        Err(_) => typed_project("lazy-timing"),
    };
    let ctx = egui::Context::default();
    let n = m.cases.len();
    println!(
        "loaded in {:.1?}: {} structures, {} sections, {n} weather cases",
        t.elapsed(),
        m.line.structures.len(),
        m.line.sections.len(),
    );
    // One case shown; three others shown before (longer ago than the
    // edits keep up at once).
    m.shown_cases = vec![0];
    m.selection_case = None;
    m.display_cases.clear();
    for k in 0..n {
        m.cases[k] = model::Solved::pending(m.cases[k].case.clone());
    }
    let t = Instant::now();
    m.ensure_solved(0);
    println!("case shown (0) solved in {:.2?}", t.elapsed());
    let long_ago = Instant::now() - std::time::Duration::from_secs(60);
    m.recently_wanted.clear();
    for k in 1..n.min(4) {
        m.recently_wanted
            .insert(k, long_ago + std::time::Duration::from_secs(k as u64));
        m.ensure_solved(k);
    }
    // A pending case shown: solved in the background (as the views ask).
    let k = n - 1;
    let t = Instant::now();
    m.want([k], &ctx);
    while !m.cases[k].ready {
        m.poll_solving();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    println!(
        "a pending case shown ({k}): drawn after {:.2?} (solved in the background)",
        t.elapsed()
    );
    m.recently_wanted.insert(k, long_ago);
    // An ordinary edit: a structure moved 0.1 m.
    let id = m.line.structures[m.line.structures.len() / 2].id.clone();
    let p = m.line.structure(&id).unwrap().position;
    let t = Instant::now();
    let said = m
        .apply(
            "moved",
            ohl_session::Command::MoveStructure {
                id: id.clone(),
                position: [p[0] + 0.1, p[1], p[2]],
            },
        )
        .unwrap();
    println!("edit: {:.2?} — {said}", t.elapsed());
    println!("  times: {:?}", m.last_edit);
    let pending = m.cases.iter().filter(|c| !c.ready).count();
    let (solved, took) = settle(&mut m, &ctx);
    println!(
        "  {pending} cases pending after the edit; the catch-up once settled: {} cases in {:.2?} \
         ({:?}{})",
        solved.len(),
        took,
        &solved[..solved.len().min(8)],
        if solved.len() > 8 { ", …" } else { "" }
    );
    // A pending case asked for by a check (on the window's thread).
    if let Some(k) = (0..n).find(|&k| !m.cases[k].ready) {
        let t = Instant::now();
        m.ensure_solved(k);
        println!(
            "a pending case asked for by a check ({k}): {:.2?}",
            t.elapsed()
        );
    }
}

/// Times the reference check of every edit on the project `OHL_PROJECT`
/// (a copy: it is changed; else the example line with structure types):
/// a reference state solved and kept in its first case (`OHL_REF_CASE`),
/// then three structures moved one after another, each edit's reference
/// check printed, and the fingerprint's parts; with `OHL_REF_EACH=N` the
/// same for a state of each section's own case (the sections given the
/// first N cases in turn), and a display case changed.
#[test]
#[ignore = "times the reference check of every edit on the project OHL_PROJECT (a copy: it is changed)"]
fn reference_check_timing() {
    use std::time::Instant;
    let mut m = match ohl_core::env::var("OHL_PROJECT") {
        Ok(file) => model::load(
            Sources {
                file: file.into(),
                point_budget: 0,
                ..Sources::default()
            },
            &|_| {},
        )
        .unwrap(),
        Err(_) => typed_project("reference-timing"),
    };
    m.shown_cases = vec![0];
    m.ensure_solved(0);
    let case = ohl_core::env::var("OHL_REF_CASE").unwrap_or_else(|_| m.cases[0].case.name.clone());
    let types = m.types.as_ref().map(|(t, _)| t.clone()).unwrap_or_default();
    let sections = m.section_library().unwrap_or_default();
    let weather: Vec<_> = m.cases.iter().map(|c| c.case.clone()).collect();
    let t = Instant::now();
    let solved = ohl_loads::reference::solve_reference(
        &m.line,
        &m.library,
        &types,
        &sections,
        &weather,
        &case,
        &ohl_loads::default_budget(),
        None,
        None,
    )
    .unwrap();
    println!(
        "{} structures, {} weather cases; reference solve: {:.2?} (setup {:.2?}, solve {:.2?}, \
         bodies {:.2?})",
        m.line.structures.len(),
        m.cases.len(),
        t.elapsed(),
        solved.setup,
        solved.solve,
        solved.drawing
    );
    // The bodies as made from the models read again (the way of before).
    let t = Instant::now();
    let (bodies, failed) =
        ohl_loads::reference::reference_bodies(&m.line, &types, &sections, &solved.state, &weather);
    println!(
        "bodies from the models read again: {:.2?}; the same as the solve's: {}",
        t.elapsed(),
        format!("{:?}", solved.bodies) == format!("{bodies:?}") && solved.bodies_failed == failed
    );
    let mut reference = ohl_line::reference::StructureReference::new(&case);
    reference.state = Some(solved.state.clone());
    let command = m
        .editing
        .as_ref()
        .unwrap()
        .session
        .reference_command(Some(reference));
    m.apply("reference state", command).unwrap();
    println!("kept: reference check {:.2?}", m.last_edit.reference);
    let n = m.line.structures.len();
    for (i, k) in [n / 4, n / 2, 3 * n / 4].into_iter().enumerate() {
        let id = m.line.structures[k].id.clone();
        let p = m.line.structure(&id).unwrap().position;
        m.apply(
            "moved",
            ohl_session::Command::MoveStructure {
                id,
                position: [p[0] + 0.1, p[1], p[2]],
            },
        )
        .unwrap();
        println!(
            "edit {i}: reference check {:.2?} (status: {:?})",
            m.last_edit.reference,
            m.line.reference.as_ref().map(|r| &r.status)
        );
    }
    let w =
        ohl_loads::reference::as_shown(&m.cases.iter().find(|c| c.case.name == case).unwrap().case);
    let t = Instant::now();
    let _ = ohl_loads::reference::fingerprint(&m.line, &m.library, &types, &sections, &w);
    println!("the whole fingerprint: {:.2?}", t.elapsed());
    let t = Instant::now();
    let _ = ohl_line::reference::line_fingerprint(&m.line);
    println!("  its line part: {:.2?}", t.elapsed());

    // Each section's own case (decided 2026-11-29; `OHL_REF_EACH=N`: the
    // sections given N different cases in turn, the first N of the
    // project): solved, kept, the same three edits, a display case
    // changed.
    let Some(n) = ohl_core::env::var("OHL_REF_EACH")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
    else {
        return;
    };
    let n = n.clamp(1, m.cases.len());
    let ids: Vec<String> = m.line.sections.iter().map(|s| s.id.clone()).collect();
    for (i, id) in ids.iter().enumerate() {
        m.display_cases
            .insert(id.clone(), vec![i * n / ids.len().max(1)]);
    }
    let own = crate::structure_reference::own_cases(&m);
    let t = Instant::now();
    let solved = ohl_loads::reference::solve_reference_each_section(
        &m.line,
        &m.library,
        &types,
        &sections,
        &weather,
        &own,
        &ohl_loads::default_budget(),
        None,
        None,
    )
    .unwrap();
    println!(
        "each section's own case ({n} cases over {} sections): reference solve {:.2?} (setup \
         {:.2?}, solve {:.2?} in {} passes, bodies {:.2?})",
        ids.len(),
        t.elapsed(),
        solved.setup,
        solved.solve,
        solved.state.passes,
        solved.drawing
    );
    let mut reference = ohl_line::reference::StructureReference::each_section();
    reference.state = Some(solved.state.clone());
    let command = m
        .editing
        .as_ref()
        .unwrap()
        .session
        .reference_command(Some(reference));
    m.apply("reference state, each section's own case", command)
        .unwrap();
    println!(
        "kept: reference check {:.2?} (status: {:?})",
        m.last_edit.reference,
        m.line.reference.as_ref().map(|r| &r.status)
    );
    let ns = m.line.structures.len();
    for (i, k) in [ns / 4 + 1, ns / 2 + 1, 3 * ns / 4 + 1]
        .into_iter()
        .enumerate()
    {
        let k = k.min(ns - 1);
        let id = m.line.structures[k].id.clone();
        let p = m.line.structure(&id).unwrap().position;
        m.apply(
            "moved",
            ohl_session::Command::MoveStructure {
                id,
                position: [p[0] + 0.1, p[1], p[2]],
            },
        )
        .unwrap();
        println!(
            "edit {i}: reference check {:.2?} (status: {:?})",
            m.last_edit.reference,
            m.line.reference.as_ref().map(|r| &r.status)
        );
    }
    let first = ids[0].clone();
    m.display_cases.insert(first, vec![m.cases.len() - 1]);
    let t = Instant::now();
    let changed = crate::structure_reference::display_cases_changed(&mut m);
    println!(
        "a display case changed: checked in {:.2?} (in use changed: {changed})",
        t.elapsed()
    );
}
