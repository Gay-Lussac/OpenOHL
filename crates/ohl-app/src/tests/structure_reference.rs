// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The line's reference state of the structures in OHL-Design (plan of
//! 2026-11-15, phase 5b): solved and kept by one command, the case drawn
//! with the structures' points moved, the bodies drawn deflected and the
//! 3D view saying so; undone and redone; out of date on an edit and on a
//! drag (not used, said); the As-built wires window comparing with it by
//! default and with the structures as drawn when unticked.

use super::*;

/// Runs frames until `done` (at most 300 s).
fn until(
    harness: &mut egui_kittest::Harness<'_, App>,
    done: impl Fn(&mut crate::app::Ready) -> bool,
) {
    let started = std::time::Instant::now();
    loop {
        harness.step();
        if done(harness.state_mut().ready().unwrap()) {
            return;
        }
        assert!(started.elapsed().as_secs() < 300, "not done in 300 s");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// The lowest point of span 1 of section S1 in weather case `k`.
fn low(r: &mut crate::app::Ready, k: usize) -> [f64; 3] {
    r.model.ensure_solved(k);
    r.model.cases[k]
        .shapes
        .iter()
        .find(|s| s.section == "S1")
        .unwrap()
        .spans[0]
        .low_point
}

#[test]
fn a_reference_case_solved_drawn_undone_and_stale() {
    let model = typed_project("reference-state");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 1000.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let ctx = harness.ctx.clone();
    let (k, before) = {
        let r = harness.state_mut().ready().unwrap();
        let k = r
            .model
            .cases
            .iter()
            .position(|c| c.case.name == "high wind")
            .unwrap();
        assert!(crate::structure_reference::view_note(&r.model).is_none());
        let before = low(r, k);
        r.structure_reference.start(&r.model, &ctx, "high wind");
        (k, before)
    };
    // Solved, kept (one command), checked current, its bodies drawn.
    until(&mut harness, |r| r.model.reference_drawn.is_some());
    let r = harness.state_mut().ready().unwrap();
    let state = r.model.line.reference_in_use().cloned().expect("in use");
    assert_eq!(state.case, "high wind");
    assert!(
        r.model
            .stored_line()
            .unwrap()
            .reference
            .as_ref()
            .is_some_and(|x| x.state.is_some()),
        "kept in the project"
    );
    assert_eq!(r.model.bodies.placed_count(), 3);
    let t2 = r.model.line.structure("T2").unwrap().clone();
    let deflected = crate::scene::drawn_body(&r.model.bodies, &r.model.type_versions(), &t2)
        .unwrap()
        .made();
    let straight = r
        .model
        .bodies
        .get(
            t2.structure_type.as_deref().unwrap(),
            t2.extension.as_deref(),
        )
        .unwrap();
    assert_ne!(deflected, straight);
    let (note, warn) = crate::structure_reference::view_note(&r.model).unwrap();
    assert!(!warn);
    assert!(
        note.starts_with(
            "Structures drawn as deflected in case \"high wind\" (calculation level 3)"
        ),
        "{note}"
    );
    // The case shown with the points moved: the wires lean further.
    let after = low(r, k);
    assert!(
        (0..3).any(|c| (after[c] - before[c]).abs() > 1e-3),
        "{before:?} {after:?}"
    );
    // The As-built wires window: the reference state by default, as drawn
    // when unticked — said either way.
    let mut w = crate::wirefit::WireFitWindow::default();
    let compared = |w: &crate::wirefit::WireFitWindow| {
        crate::wirefit::Compared::of(&r.model, &w.scope, w.reference)
    };
    assert!(w.reference);
    assert!(compared(&w).line.reference_in_use().is_some());
    assert!(
        compared(&w)
            .note
            .as_deref()
            .unwrap()
            .starts_with("structures as deflected in case \"high wind\"")
    );
    w.reference = false;
    assert!(compared(&w).line.reference_in_use().is_none());
    assert!(
        compared(&w)
            .note
            .as_deref()
            .unwrap()
            .contains("As-built wires: compared with the structures as drawn"),
        "{:?}",
        compared(&w).note
    );

    // Undo: none; the structures as drawn again.
    r.perform(crate::edit::Action::Undo);
    assert!(r.model.line.reference.is_none());
    assert_eq!(low(r, k), before, "as before, bit for bit");
    until(&mut harness, |r| r.model.bodies.placed_count() == 0);
    let r = harness.state_mut().ready().unwrap();
    assert!(crate::structure_reference::view_note(&r.model).is_none());
    // Redo: in use again.
    r.perform(crate::edit::Action::Redo);
    assert!(r.model.line.reference_in_use().is_some());
    until(&mut harness, |r| r.model.bodies.placed_count() == 3);

    // A structure dragged: out of date at once, not used.
    let r = harness.state_mut().ready().unwrap();
    let t3 = r.model.line.structure("T3").unwrap().position;
    r.model.preview_move(k, "T3", [t3[0] + 1.0, t3[1], t3[2]]);
    assert!(r.model.line.reference_in_use().is_none());
    // Let go: one command, the line edited — out of date, said, not used.
    r.perform(crate::edit::Action::Command {
        what: "move".into(),
        command: ohl_session::Command::MoveStructure {
            id: "T3".into(),
            position: [t3[0] + 1.0, t3[1], t3[2]],
        },
    });
    assert!(r.model.line.reference_in_use().is_none());
    let note = r.model.line.reference_note().unwrap();
    assert!(
        note.contains("out of date (the line changed since it was solved)"),
        "{note}"
    );
    until(&mut harness, |r| r.model.bodies.placed_count() == 0);
    let r = harness.state_mut().ready().unwrap();
    let (note, warn) = crate::structure_reference::view_note(&r.model).unwrap();
    assert!(warn && note.contains("out of date"), "{note}");
}

/// Measured foot movements (decided 2026-11-16) entered in the structure
/// window: kept by its Apply (one command, line file version 23), the
/// structure moved by them alone (no reference case: automatically, said),
/// the case's wires following, its body drawn on its moved feet; undone:
/// as before, bit for bit.
#[test]
fn foot_movements_entered_drawn_and_undone() {
    let model = typed_project("foot-movements");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 1000.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let (k, before) = {
        let r = harness.state_mut().ready().unwrap();
        let k = r
            .model
            .cases
            .iter()
            .position(|c| c.case.name == "everyday")
            .unwrap();
        let before = low(r, k);
        let mut f = crate::editors::StructureForm::of(&r.model, "T2").unwrap();
        f.foot_movements.source = "survey".into();
        f.foot_movements.feet.push(ohl_line::feet::FootMovement {
            joint: "L0B".into(),
            translation: [0.0, 0.0, -0.02],
            ..Default::default()
        });
        let (what, command) = f.command(r.model.stored_line()).unwrap();
        assert!(r.perform(crate::edit::Action::Command { what, command }));
        (k, before)
    };
    until(&mut harness, |r| r.model.bodies.placed_count() == 1);
    let r = harness.state_mut().ready().unwrap();
    let stored = r.model.stored_line().unwrap();
    assert!(stored.has_foot_movements());
    assert!(stored.to_json().contains("\"version\": 23"));
    let state = r.model.line.reference_in_use().cloned().expect("in use");
    assert_eq!(state.level, ohl_loads::reference::FEET_LEVEL);
    assert!(state.points.iter().all(|p| p.structure == "T2"));
    let (note, warn) = crate::structure_reference::view_note(&r.model).unwrap();
    assert!(!warn);
    assert!(
        note.starts_with("Structures drawn on their measured foot movements alone"),
        "{note}"
    );
    let after = low(r, k);
    assert!(
        (0..3).any(|c| (after[c] - before[c]).abs() > 1e-4),
        "{before:?} {after:?}"
    );
    // The window's guidance: towers from their plans.
    assert!(crate::structure_reference::TOWERS_FROM_PLANS.contains("design plans"));
    // Undo: none; as drawn, bit for bit.
    r.perform(crate::edit::Action::Undo);
    assert!(!r.model.line.has_foot_movements());
    assert!(r.model.line.reference_in_use().is_none());
    assert_eq!(low(r, k), before, "as before, bit for bit");
    until(&mut harness, |r| r.model.bodies.placed_count() == 0);
    let r = harness.state_mut().ready().unwrap();
    assert!(crate::structure_reference::view_note(&r.model).is_none());
}

/// Solve and keep (Decision 2026-11-29: only the chosen case solved at
/// the click; every weather case solved again when it is needed): kept,
/// no wire solution is made at once — every case pending, none left to
/// a background catch-up; the case drawn is solved in the background by
/// the views; any other only when asked for, then from the new state and
/// equal, bit for bit, to the eager re-solve of before and to a fresh
/// solve. Remove and its undo the same.
#[test]
fn solve_and_keep_leaves_every_case_to_when_it_is_needed() {
    let model = typed_project("reference-lazy");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 1000.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let r = harness.state_mut().ready().unwrap();
    let n = r.model.cases.len();
    assert!(n >= 3, "{n} cases");
    let k = r
        .model
        .cases
        .iter()
        .position(|c| c.case.name == "high wind")
        .unwrap();
    // Every case solved (as after a catch-up), one shown, the catch-up on
    // as in the application.
    let shown = (k + 1) % n;
    r.model.shown_cases = vec![shown];
    r.case = shown;
    for j in 0..n {
        r.model.ensure_solved(j);
    }
    r.model.catch_up_after = Some(crate::model::SETTLE);
    let other = (0..n).find(|j| *j != shown && *j != k).unwrap();
    let before_other = r.model.cases[other].clone();
    // The reference case solved (what Solve and keep runs on its thread),
    // then kept by its command (what the window's frame does).
    let solved = ohl_loads::reference::solve_reference(
        &r.model.line,
        &r.model.library,
        &r.model.types.as_ref().unwrap().0,
        &r.model.section_library().unwrap_or_default(),
        &r.model
            .cases
            .iter()
            .map(|c| c.case.clone())
            .collect::<Vec<_>>(),
        "high wind",
        &ohl_loads::default_budget(),
        None,
        None,
    )
    .unwrap();
    let mut reference = ohl_line::reference::StructureReference::new("high wind");
    reference.state = Some(solved.state);
    let command = r
        .model
        .editing
        .as_ref()
        .unwrap()
        .session
        .reference_command(Some(reference));
    assert!(r.perform(crate::edit::Action::Command {
        what: "reference state of the structures".into(),
        command,
    }));
    assert!(r.model.line.reference_in_use().is_some());
    // Nothing solved at the click, nothing left to the catch-up.
    let ready: Vec<usize> = (0..n).filter(|j| r.model.cases[*j].ready).collect();
    assert!(ready.is_empty(), "solved at the click: {ready:?}");
    assert!(r.model.edited_at.is_none(), "a catch-up armed");
    // The views: the case shown solved in the background, the others not
    // (also once the edits would have settled).
    let started = std::time::Instant::now();
    loop {
        harness.step();
        let r = harness.state_mut().ready().unwrap();
        if r.model.cases[shown].ready
            && r.model.solving.is_empty()
            && started.elapsed() > crate::model::SETTLE
        {
            break;
        }
        assert!(started.elapsed().as_secs() < 120, "not solved in 120 s");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let r = harness.state_mut().ready().unwrap();
    let solved_now: Vec<usize> = (0..n).filter(|j| r.model.cases[*j].ready).collect();
    assert_eq!(solved_now, vec![shown], "only the case drawn");
    // Another case asked for (a check, a table): solved from the new
    // state, equal to the eager re-solve of before and to a fresh solve.
    r.model.ensure_solved(other);
    let mut eager = before_other;
    let all: Vec<String> = r.model.line.sections.iter().map(|s| s.id.clone()).collect();
    eager.update(&r.model.line, &r.model.library, &all);
    let fresh = crate::model::Solved::as_shown(
        &r.model.line,
        &r.model.library,
        r.model.cases[other].case.clone(),
    );
    let got = &r.model.cases[other];
    assert!(got.ready);
    assert_eq!(got.shapes, eager.shapes, "as the eager re-solve");
    assert_eq!(got.jumpers, eager.jumpers);
    assert_eq!(got.shapes, fresh.shapes, "as a fresh solve");
    // Undo (the state no longer in use): the same — nothing at once.
    r.perform(crate::edit::Action::Undo);
    assert!(r.model.line.reference_in_use().is_none());
    assert!((0..n).all(|j| !r.model.cases[j].ready));
    assert!(r.model.edited_at.is_none());
}

/// Times Solve and keep of a reference state on the project
/// `OHL_PROJECT` (a copy: it is changed): the reference solve, the keep
/// (the model brought up to it: which cases are solved and why), the
/// cases left, the undo. `OHL_REF_CASE`: the case (default: the first);
/// `OHL_SHOWN`: the case shown (default 0).
#[test]
#[ignore = "times Solve and keep on the project OHL_PROJECT (a copy: it is changed)"]
fn reference_keep_timing() {
    use std::time::Instant;
    let Ok(file) = ohl_core::env::var("OHL_PROJECT") else {
        return;
    };
    let t = Instant::now();
    let mut m = model::load(
        Sources {
            file: file.into(),
            point_budget: 0,
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap();
    println!(
        "loaded in {:.1?}: {} structures, {} sections, {} weather cases, level {:?}, {} sections \
         with display cases",
        t.elapsed(),
        m.line.structures.len(),
        m.line.sections.len(),
        m.cases.len(),
        ohl_loads::reference::reference_level(&m.line),
        m.display_cases().len()
    );
    let shown: usize = ohl_core::env::var("OHL_SHOWN")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    m.shown_cases = vec![shown];
    let t = Instant::now();
    m.ensure_solved(shown);
    println!("case shown ({shown}) solved whole in {:.2?}", t.elapsed());
    let case = ohl_core::env::var("OHL_REF_CASE").unwrap_or_else(|_| m.cases[0].case.name.clone());
    let (types, sections) = (
        m.types.as_ref().map(|(t, _)| t.clone()).unwrap_or_default(),
        m.section_library().unwrap_or_default(),
    );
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
        "reference solve of case {}: {:.2?} (setup {:.2?}, solve {:.2?}, bodies {:.2?}; {} \
         points, {} rigid)",
        m.cases.iter().position(|c| c.case.name == case).unwrap(),
        t.elapsed(),
        solved.setup,
        solved.solve,
        solved.drawing,
        solved.state.points.len(),
        solved.state.rigid.len()
    );
    println!("live before the keep: {:?}", m.live_cases());
    let mut reference = ohl_line::reference::StructureReference::new(&case);
    reference.state = Some(solved.state.clone());
    let command = m
        .editing
        .as_ref()
        .unwrap()
        .session
        .reference_command(Some(reference));
    let t = Instant::now();
    let said = m.apply("reference state", command).unwrap();
    println!("keep: {:.2?} — {said}", t.elapsed());
    println!("  times: {:?}", m.last_edit);
    assert!(m.line.reference_in_use().is_some(), "in use");
    // The reference check of every edit, in parts.
    let t = Instant::now();
    let sections = ohl_sections::SectionLibrary::load(&m.sections_folder()).unwrap_or_default();
    let read = t.elapsed();
    let t = Instant::now();
    let w = m
        .cases
        .iter()
        .find(|c| c.case.name == case)
        .unwrap()
        .case
        .clone();
    let _ = ohl_loads::reference::fingerprint(&m.line, &m.library, &types, &sections, &w);
    println!(
        "  reference check in parts: cross-sections read {read:.2?}, fingerprint {:.2?}",
        t.elapsed()
    );
    let pending: Vec<usize> = (0..m.cases.len()).filter(|k| !m.cases[*k].ready).collect();
    println!("  {} cases pending after the keep", pending.len());
    println!(
        "  a catch-up armed: {}; cases being solved: {}",
        m.edited_at.is_some(),
        m.solving.len()
    );
    // What a case costs when it is needed (the first few pending ones;
    // `OHL_SOLVE_ALL`: every one, what a catch-up would do).
    let few = if ohl_core::env::var("OHL_SOLVE_ALL").is_ok() {
        pending.len()
    } else {
        pending.len().min(5)
    };
    let t = Instant::now();
    for &k in &pending[..few] {
        m.ensure_solved(k);
    }
    println!(
        "  {few} pending cases solved one after another when asked for: {:.2?}",
        t.elapsed()
    );
    let t = Instant::now();
    let said = m.undo().unwrap();
    println!("undo: {:.2?} — {said}", t.elapsed());
    println!("  times: {:?}", m.last_edit);
}

/// The reference check of every edit keeps the structures' part of the
/// fingerprint with the libraries as read (decided 2026-11-29): a model
/// file is not read again by the check of the next edit while it is on
/// the disk as it was — its modified time and length — (before, every
/// check read every placed type's model file: 0.65 s on a real line of
/// 78 structures); a model changed on the disk by another program is
/// read again at the next check, and so is every model once the
/// libraries are read again; the status is then the one a check without
/// anything kept gives.
#[test]
fn the_reference_check_reads_the_models_once_per_reading_of_the_libraries() {
    let mut m = typed_project("reference-kept");
    let types = m.types.as_ref().unwrap().0.clone();
    let sections = m.section_library().unwrap_or_default();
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
    let command = m
        .editing
        .as_ref()
        .unwrap()
        .session
        .reference_command(Some(reference));
    m.apply("reference state", command).unwrap();
    let status = |line: &ohl_line::Line| line.reference.as_ref().unwrap().status.clone();
    assert_eq!(
        status(&m.line),
        ohl_line::reference::ReferenceStatus::Current
    );
    // The model of a placed type (its own file for a full design) changed
    // on the disk (not through the program: no library read again).
    let id = m
        .line
        .structures
        .iter()
        .filter_map(|s| s.structure_type.clone())
        .find(|t| {
            types
                .get(t)
                .is_some_and(|t| t.model.is_some() || t.members_designed())
        })
        .unwrap();
    let t = types.get(&id).unwrap();
    let own = types.path(&id).unwrap();
    let file = match &t.model {
        Some(f) => own.parent().unwrap().join(f),
        None => own.to_path_buf(),
    };
    // The check of an edit makes the part (the models read) and keeps it.
    let mut line = m.line.clone();
    crate::structure_reference::check(&m, &mut line);
    assert_eq!(status(&line), ohl_line::reference::ReferenceStatus::Current);
    // Not read again while the file is as it was by time and length: the
    // same length of other bytes written and the time set back (only
    // this test does that — it shows the file is not read) is not seen
    // by the check of an edit; a check without anything kept reads it.
    let before = std::fs::read(&file).unwrap();
    let time = std::fs::metadata(&file).unwrap().modified().unwrap();
    let mut other = before.clone();
    let last = other.len() - 1;
    other[last] = if other[last] == b'\n' { b' ' } else { b'\n' };
    std::fs::write(&file, &other).unwrap();
    std::fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(time)
        .unwrap();
    let folder = m.sections_folder();
    let mut fresh = m.line.clone();
    crate::structure_reference::check_with(&mut fresh, &m.library, Some(&types), &folder, &weather);
    assert!(
        matches!(status(&fresh), ohl_line::reference::ReferenceStatus::Stale(why) if why.contains("structure")),
        "{:?}",
        status(&fresh)
    );
    let mut line = m.line.clone();
    crate::structure_reference::check(&m, &mut line);
    assert_eq!(
        status(&line),
        ohl_line::reference::ReferenceStatus::Current,
        "kept, not read again"
    );
    // The model changed on the disk by another program (another length,
    // another time): the check of the next edit reads it — out of date,
    // as a check without anything kept says.
    let mut bytes = before.clone();
    bytes.extend_from_slice(b"\n# changed\n");
    std::fs::write(&file, &bytes).unwrap();
    let mut fresh = m.line.clone();
    crate::structure_reference::check_with(&mut fresh, &m.library, Some(&types), &folder, &weather);
    assert!(
        matches!(status(&fresh), ohl_line::reference::ReferenceStatus::Stale(why) if why.contains("structure")),
        "{:?}",
        status(&fresh)
    );
    let mut line = m.line.clone();
    crate::structure_reference::check(&m, &mut line);
    assert_eq!(
        status(&line),
        status(&fresh),
        "changed on the disk: read again"
    );
    // The libraries read again: read again, as a check without anything
    // kept gives it.
    m.reload_libraries().unwrap();
    let mut fresh = m.line.clone();
    let types = m.types.as_ref().unwrap().0.clone();
    crate::structure_reference::check_with(&mut fresh, &m.library, Some(&types), &folder, &weather);
    assert_eq!(status(&m.line), status(&fresh));
    let mut line = m.line.clone();
    crate::structure_reference::check(&m, &mut line);
    assert_eq!(status(&line), status(&fresh));
}

/// Each section's own case (decided 2026-11-29: "i would like to be able
/// to choose the line's own as the first choice"): first in the window's
/// list; refused while a section has no display case; solved with the
/// sections' display cases, kept, drawn, undone and redone; out of date
/// when a section's display case or a case's weather changes, current
/// again when back; the wire fit compares each span in its own section's
/// case; the project read again takes the display cases back from the
/// state, current.
#[test]
fn each_sections_own_case_solved_drawn_undone_and_stale() {
    use crate::structure_reference::{Choice, EACH_SECTION_CHOICE, choices};
    // The list: each section's own case first, then none, then the cases.
    let names = vec!["everyday".to_owned(), "high wind".to_owned()];
    let words: Vec<String> = choices(&names).into_iter().map(|(_, w)| w).collect();
    assert_eq!(
        words,
        [EACH_SECTION_CHOICE, "— none —", "everyday", "high wind"]
    );
    assert_eq!(choices(&names)[0].0, Some(Choice::EachSection));

    let model = typed_project("reference-each");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 1600.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    crate::tests::line_menu(&mut harness, "Criteria");
    harness.run();
    harness.get_by_label("Calculation options…").click();
    harness.run();
    // Chosen with no display case anywhere: each section in the line's
    // case, listed (decided 2026-12-06: the conditions of the case "Each
    // section's own case").
    harness
        .state_mut()
        .ready()
        .unwrap()
        .structure_reference
        .chosen = Some(Choice::EachSection);
    for _ in 0..8 {
        harness.run();
    }
    assert!(
        harness
            .query_all_by_label_contains(
                "3 section(s) without a display case or a display temperature drawn in the \
                 line's case"
            )
            .next()
            .is_some()
    );
    // The sections' display cases (Sections table): S1 in the high wind,
    // S2 everyday, S3 at the highest temperature.
    let ctx = harness.ctx.clone();
    let k = |r: &crate::app::Ready, name: &str| {
        r.model
            .cases
            .iter()
            .position(|c| c.case.name == name)
            .unwrap()
    };
    {
        let r = harness.state_mut().ready().unwrap();
        let (high, every, hot) = (k(r, "high wind"), k(r, "everyday"), k(r, "max temperature"));
        r.model.cases_shown = crate::model::CasesShown::PerSection;
        r.model.display_at("S1", &[high]);
        r.model.display_at("S2", &[every]);
        r.model.display_at("S3", &[hot]);
    }
    // (Steps: the status bar's spinner repaints while the case "Each
    // section's own case" is solved.)
    for _ in 0..8 {
        harness.step();
    }
    assert!(
        harness
            .query_all_by_label_contains(
                "3 of 3 sections have their own conditions (a display case or a display \
                 temperature), 3 different case(s)"
            )
            .next()
            .is_some()
    );
    {
        let r = harness.state_mut().ready().unwrap();
        r.structure_reference.start_each(&r.model, &ctx);
    }
    until(&mut harness, |r| r.model.reference_drawn.is_some());
    let r = harness.state_mut().ready().unwrap();
    let state = r.model.line.reference_in_use().cloned().expect("in use");
    assert!(state.each_section());
    assert_eq!(state.sections["S2"], "everyday");
    let stored = r.model.stored_line().unwrap().reference.clone().unwrap();
    assert!(stored.each_section && stored.state.is_some(), "kept");
    assert_eq!(r.model.bodies.placed_count(), 3);
    let (note, warn) = crate::structure_reference::view_note(&r.model).unwrap();
    assert!(!warn);
    assert!(
        note.starts_with(
            "Structures drawn as deflected in each section's own case (3 different cases) \
             (calculation level 3)"
        ),
        "{note}"
    );
    // The wire fit: each span in its own section's case.
    let w = crate::wirefit::WireFitWindow::default();
    let compared = |w: &crate::wirefit::WireFitWindow| {
        crate::wirefit::Compared::of(&r.model, &w.scope, w.reference)
    };
    let line = compared(&w).line;
    let cases = crate::wirefit::own_line_cases(&r.model, &line).expect("each its own");
    assert_eq!(cases.of(1).name, "everyday");
    assert!(
        compared(&w)
            .note
            .as_deref()
            .unwrap()
            .contains("each span compared with the model in its own section's case (3 different"),
        "{:?}",
        compared(&w).note
    );

    // Undo: none, the structures as drawn; redo: in use again.
    r.perform(crate::edit::Action::Undo);
    assert!(r.model.line.reference.is_none());
    until(&mut harness, |r| r.model.bodies.placed_count() == 0);
    let r = harness.state_mut().ready().unwrap();
    r.perform(crate::edit::Action::Redo);
    assert!(r.model.line.reference_in_use().is_some());
    until(&mut harness, |r| r.model.bodies.placed_count() == 3);

    // A section's display case changed: out of date, said with which, the
    // cases solved again when needed; back: current again.
    let r = harness.state_mut().ready().unwrap();
    let (every, glaze) = (k(r, "everyday"), k(r, "glaze ice"));
    r.model.display_at("S2", &[glaze]);
    assert!(r.model.line.reference_in_use().is_none());
    let (note, warn) = crate::structure_reference::view_note(&r.model).unwrap();
    assert!(warn);
    assert!(
        note.contains(
            "Reference of each section's own case out of date (the display case of section(s) \
             S2 now \"glaze ice\", solved in \"everyday\""
        ),
        "{note}"
    );
    r.model.display_at("S2", &[every]);
    assert!(r.model.line.reference_in_use().is_some());
    // A case's weather changed: out of date, naming it.
    let before = r.model.cases[every].case.temperature;
    r.model.cases[every].case.temperature =
        ohl_core::units::Temperature::from_celsius(before.celsius() + 2.0);
    assert!(crate::structure_reference::recheck(&mut r.model));
    let note = r.model.line.reference_note().unwrap();
    assert!(
        note.contains("the weather of case \"everyday\" changed since it was solved"),
        "{note}"
    );
    r.model.cases[every].case.temperature = before;
    assert!(crate::structure_reference::recheck(&mut r.model));
    assert!(r.model.line.reference_in_use().is_some());

    // The project read again: the display cases saved with the line, the
    // state current.
    let sources = r.model.sources.clone();
    let shown = r.model.display_cases();
    // A project of before 2026-12-06 kept them only in the state: the
    // sections' display cases taken out, the state out of date — written
    // back into the sections once when it opens (one logged command).
    for id in ["S1", "S2", "S3"] {
        r.model.set_display(id, Vec::new(), None).unwrap();
    }
    assert!(r.model.display_cases().is_empty());
    assert!(r.model.line.reference_in_use().is_none());
    drop(harness);
    let m = model::load(sources, &|_| {}).unwrap();
    assert_eq!(m.display_cases(), shown);
    assert!(
        m.log
            .iter()
            .any(|l| l.contains("display cases of 3 section(s) taken from the kept reference")),
        "{:?}",
        m.log
    );
    assert!(m.line.reference_in_use().is_some(), "current when read");
}

/// The case "Each section's own case (Sections table)" (decided
/// 2026-12-06): a display temperature typed in the Sections table is one
/// logged command, undone and redone; the per-section view draws the
/// sections with conditions of their own from one solve of the case (in
/// the background, kept while its inputs hold), the others in their
/// display case or the line's; Solve and keep then keeps that solve
/// without solving again.
#[test]
fn the_own_case_drawn_from_one_solve_and_its_table_edits_undone() {
    use crate::own_case::OWN_CASE;
    use crate::tables::TableKind;
    use crate::tests::objects::{apply_table, set_cell};
    let model = typed_project("own-case");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 1200.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    // S2's display temperature and S3's display case typed in the table.
    set_cell(
        &mut harness,
        TableKind::Sections,
        "S2",
        "display °C",
        "26.5",
    );
    set_cell(
        &mut harness,
        TableKind::Sections,
        "S3",
        "display cases",
        "max temperature",
    );
    apply_table(&mut harness, TableKind::Sections, false).unwrap();
    // A name that is no weather case: refused, nothing changed.
    set_cell(
        &mut harness,
        TableKind::Sections,
        "S1",
        "display cases",
        "no such case",
    );
    assert!(apply_table(&mut harness, TableKind::Sections, false).is_err());
    {
        let r = harness.state_mut().ready().unwrap();
        r.tables.remove(&TableKind::Sections);
        let s = |id: &str| {
            r.model
                .line
                .sections
                .iter()
                .find(|s| s.id == id)
                .unwrap()
                .clone()
        };
        assert_eq!(s("S2").display_temperature_c, Some(26.5));
        assert_eq!(s("S3").display_cases, ["max temperature"]);
        assert!(s("S1").display_cases.is_empty());
        assert!(r.model.has_own_conditions("S2") && r.model.has_own_conditions("S3"));
        assert!(!r.model.has_own_conditions("S1"));
        assert_eq!(r.model.cases_shown, crate::model::CasesShown::PerSection);
    }
    // Drawn from one solve of the case.
    until(&mut harness, |r| r.model.own.solve.is_some());
    {
        let r = harness.state_mut().ready().unwrap();
        let case = r.case;
        assert_eq!(r.model.section_cases("S2", case), [OWN_CASE]);
        assert_eq!(r.model.section_cases("S3", case), [OWN_CASE]);
        assert!(!r.model.section_cases("S1", case).contains(&OWN_CASE));
        let own = r.model.solved(OWN_CASE).unwrap();
        assert!(own.ready);
        for id in ["S1", "S2", "S3"] {
            assert!(own.shapes.iter().any(|s| s.section == id), "{id}");
        }
        let c = &r.model.own.conditions;
        assert_eq!(c.own["S2"], "still air at 26.5 °C");
        assert_eq!(c.own["S3"], "max temperature");
        assert_eq!(c.without, ["S1"]);
        assert!(r.model.own.error.is_none(), "{:?}", r.model.own.error);
        assert!(r.model.own.seconds > 0.0);
    }
    // Solve and keep: the same solve kept (no second solve), one command.
    let ctx = harness.ctx.clone();
    let fingerprint = {
        let r = harness.state_mut().ready().unwrap();
        let solved = r.model.own.solve.clone().unwrap();
        r.structure_reference.start_each(&r.model, &ctx);
        solved.state.fingerprint.clone()
    };
    until(&mut harness, |r| {
        r.model
            .line
            .reference
            .as_ref()
            .and_then(|x| x.state.as_ref())
            .is_some()
    });
    {
        let r = harness.state_mut().ready().unwrap();
        let state = r
            .model
            .line
            .reference
            .as_ref()
            .unwrap()
            .state
            .clone()
            .unwrap();
        assert!(state.each_section());
        assert!(state.fingerprint.changed(&fingerprint).is_empty());
        assert_eq!(state.sections["S2"], "still air at 26.5 °C");
    }
    // Undone: the state, then the table's one command (S2 and S3);
    // redone.
    let r = harness.state_mut().ready().unwrap();
    r.model.undo().unwrap();
    assert!(
        r.model
            .line
            .reference
            .as_ref()
            .and_then(|x| x.state.as_ref())
            .is_none()
    );
    r.model.undo().unwrap();
    let s2 = |r: &crate::app::Ready| {
        r.model
            .line
            .sections
            .iter()
            .find(|s| s.id == "S2")
            .unwrap()
            .display_temperature_c
    };
    assert_eq!(s2(r), None);
    assert!(!r.model.has_own_conditions("S3"));
    r.model.redo().unwrap();
    assert_eq!(s2(r), Some(26.5));
}

/// Each section's own case with display temperatures alone, no display
/// case (as an import writes a scanned line's; 2026-12-08: nothing was
/// drawn): chosen in View › Display weather cases, the window saying it
/// is shown after Apply; applied, solved once in the background; then
/// every section drawn from that solve — in 3D (the wires of the case
/// were left out there), in plan and profile — and the lines on the
/// ground measured from it; the window saying it is solved, current.
#[test]
fn display_temperatures_alone_drawn_in_each_sections_own_case() {
    use crate::ground_lines::{Displayed, Settings, compute_on};
    use crate::own_case::{OWN_CASE, OWN_CASE_NAME};
    use crate::scene::Layer;
    let mut model = typed_project("own-temperatures");
    for (id, t) in [("S1", 21.0), ("S2", 26.5), ("S3", 33.0)] {
        model.set_display(id, Vec::new(), Some(t)).unwrap();
    }
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 1200.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    // The wires of a section span as drawn in 3D (their centre lines).
    let drawn = |r: &crate::app::Ready, shape: &ohl_line::solve::SectionShape| {
        let prims = crate::scene::prims(&r.model, Layer::Wires, r.case);
        shape
            .spans
            .iter()
            .all(|s| prims.iter().any(|p| p.points == s.points))
    };
    harness.get_by_label("View").click();
    harness.run();
    harness
        .query_all_by_label("Display weather cases…")
        .last()
        .unwrap()
        .click();
    harness.run();
    harness.get_by_label(OWN_CASE_NAME).click();
    harness.run();
    assert!(
        harness
            .query_all_by_label_contains("not shown yet: Apply shows it")
            .next()
            .is_some()
    );
    harness.get_by_label("Apply").click();
    until(&mut harness, |r| r.model.own.solve.is_some());
    for _ in 0..3 {
        harness.step();
    }
    let r = harness.state_mut().ready().unwrap();
    assert_eq!(r.model.cases_shown, crate::model::CasesShown::PerSection);
    assert!(r.model.own.error.is_none(), "{:?}", r.model.own.error);
    let case = r.case;
    let own = r.model.solved(OWN_CASE).unwrap().clone();
    assert!(own.ready);
    assert_eq!(r.model.own.conditions.own["S2"], "still air at 26.5 °C");
    assert!(r.model.own.conditions.without.is_empty());
    for id in ["S1", "S2", "S3"] {
        assert_eq!(r.model.section_cases(id, case), [OWN_CASE], "{id}");
        let shape = own.shapes.iter().find(|s| s.section == id).expect(id);
        // In 3D.
        assert!(drawn(r, shape), "{id} drawn in 3D");
    }
    // Plan and profile: the shapes shown, each section once, from it.
    let shown = r.model.shapes_shown_ref(case);
    assert_eq!(shown.len(), 3);
    for s in shown {
        let o = own.shapes.iter().find(|o| o.section == s.section).unwrap();
        assert_eq!(s.spans[0].points, o.spans[0].points);
    }
    // The lines on the ground: every section in the case.
    let displayed = Displayed::of(&r.model, case);
    for id in ["S1", "S2", "S3"] {
        assert_eq!(displayed.sections[id], [OWN_CASE], "{id}");
    }
    let settings = Settings {
        on: true,
        ..Settings::default()
    };
    let d = compute_on(&r.model, &displayed, &[], &[], &[], &settings, None);
    assert!(
        !d.lines.is_empty() && !d.notes.iter().any(|n| n.contains("solved")),
        "{:?}",
        d.notes
    );
    // The window says it is solved.
    let status = crate::own_case::status(&r.model);
    assert!(
        status.starts_with("solved in ") && status.contains("3 different case(s) over 3 sections"),
        "{status}"
    );
}

/// Each section's own case while it is solved the first time (2026-12-09:
/// on a long line no wire was drawn for about a minute after Apply, and
/// only the closed window said it was being solved): after Apply the
/// sections stay drawn in the case shown before, the status bar and the
/// 3D view saying the case is being solved and what is drawn meanwhile;
/// once solved, every section drawn from it and the status bar saying in
/// how long and how many sections.
#[test]
fn each_sections_own_case_drawn_in_the_case_shown_until_solved() {
    use crate::own_case::{OWN_CASE, OWN_CASE_NAME};
    use crate::scene::Layer;
    let mut model = typed_project("own-stand-in");
    for (id, t) in [("S1", 21.0), ("S2", 26.5), ("S3", 33.0)] {
        model.set_display(id, Vec::new(), Some(t)).unwrap();
    }
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 1200.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    // The sections' wires as drawn in 3D (their centre lines), and in
    // plan and profile (the shapes shown), before Apply.
    let wires = |r: &crate::app::Ready| {
        let mut v: Vec<Vec<[f64; 3]>> = crate::scene::prims(&r.model, Layer::Wires, r.case)
            .into_iter()
            .map(|p| p.points)
            .collect();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v
    };
    let (before, case, name) = {
        let r = harness.state_mut().ready().unwrap();
        let case = r.case;
        assert_eq!(r.model.shapes_shown_ref(case).len(), 3);
        (wires(r), case, r.model.case_name(case))
    };
    assert!(!before.is_empty());
    harness.get_by_label("View").click();
    harness.run();
    harness
        .query_all_by_label("Display weather cases…")
        .last()
        .unwrap()
        .click();
    harness.run();
    harness.get_by_label(OWN_CASE_NAME).click();
    harness.run();
    harness.get_by_label("Apply").click();
    // The frames just after Apply: being solved (about 0.6 s on the
    // example line, many frames).
    harness.step();
    harness.step();
    {
        let r = harness.state_mut().ready().unwrap();
        assert_eq!(r.model.cases_shown, crate::model::CasesShown::PerSection);
        assert!(
            r.model.own.solving_for().is_some(),
            "being solved: {:?}",
            r.model.own
        );
        assert!(r.model.own_stand_in());
        for id in ["S1", "S2", "S3"] {
            assert_eq!(r.model.section_cases(id, case), [case], "{id}");
        }
        // Drawn as before Apply: in 3D, in plan and profile.
        assert_eq!(wires(r), before);
        assert_eq!(r.model.shapes_shown_ref(case).len(), 3);
        // The 3D view says what is drawn meanwhile.
        let note = crate::structure_reference::solving_note(&r.model).unwrap();
        assert!(
            note.contains(&format!(
                "its sections drawn in \"{name}\" until each section's own case is solved"
            )),
            "{note}"
        );
    }
    // The status bar names the solve and its running time.
    assert!(
        harness
            .query_all_by_label_contains(&format!("solving \"{OWN_CASE_NAME}\" "))
            .next()
            .is_some(),
        "the status bar names the solve"
    );
    until(&mut harness, |r| r.model.own.solve.is_some());
    for _ in 0..3 {
        harness.step();
    }
    let r = harness.state_mut().ready().unwrap();
    assert!(!r.model.own_stand_in());
    let own = r.model.solved(OWN_CASE).unwrap().clone();
    let prims = crate::scene::prims(&r.model, Layer::Wires, case);
    for id in ["S1", "S2", "S3"] {
        assert_eq!(r.model.section_cases(id, case), [OWN_CASE], "{id}");
        let shape = own.shapes.iter().find(|s| s.section == id).expect(id);
        assert!(
            shape
                .spans
                .iter()
                .all(|s| prims.iter().any(|p| p.points == s.points)),
            "{id} drawn from the own case"
        );
    }
    assert_ne!(wires(r), before, "the own case's temperatures drawn");
    assert!(crate::structure_reference::solving_note(&r.model).is_none());
    let (said, error) = r.status.clone().unwrap();
    assert!(!error);
    assert!(
        said.starts_with(&format!("solved: \"{OWN_CASE_NAME}\" in "))
            && said.ends_with(", 3 of 3 sections"),
        "{said}"
    );
    assert!(
        harness
            .query_all_by_label_contains(&format!("Solved \"{OWN_CASE_NAME}\" in "))
            .next()
            .is_some(),
        "the status bar says it is solved"
    );
}

/// Each section's own case on the project `OHL_PROJECT` (a local check
/// of a real line; none given: nothing): opened as the application opens
/// it, the per-section view applied as the window does, run frame by
/// frame until its one solve arrives — what it solved, what the plan,
/// the profile and the 3D view draw from it, what the window says.
#[test]
#[ignore = "draws each section's own case on the project OHL_PROJECT (local check)"]
fn each_sections_own_case_on_a_project() {
    use crate::own_case::OWN_CASE;
    let Ok(file) = ohl_core::env::var("OHL_PROJECT") else {
        return;
    };
    let t = std::time::Instant::now();
    let model = model::load(
        Sources {
            file: file.into(),
            point_budget: 0,
            ..Sources::default()
        },
        &|_| {},
    )
    .unwrap();
    println!(
        "loaded in {:.1?}: {} sections, {} cases, shown {:?}, mode {:?}",
        t.elapsed(),
        model.line.sections.len(),
        model.cases.len(),
        model.shown_cases,
        model.cases_shown
    );
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 1000.0))
        .build_eframe(|_| App::with_model(model, None));
    for _ in 0..3 {
        harness.step();
    }
    {
        let r = harness.state_mut().ready().unwrap();
        let case = r.case;
        let own = r
            .model
            .line
            .sections
            .iter()
            .filter(|s| r.model.has_own_conditions(&s.id))
            .count();
        println!(
            "case {case}; own conditions {own}; shapes shown {}",
            r.model.shapes_shown_ref(case).len()
        );
        // As the window's Apply; `OHL_SHOWN_CASES` = n: the first n
        // cases ticked too, solved in the background meanwhile (whether
        // anything they do stops or starts the solve again).
        r.model.cases_shown = crate::model::CasesShown::PerSection;
        let n = ohl_core::env::var("OHL_SHOWN_CASES")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(0);
        let mut shown = vec![case];
        shown.extend((0..n.min(r.model.cases.len())).filter(|k| *k != case));
        r.show_cases(shown);
    }
    let started = std::time::Instant::now();
    let mut last = 0;
    // The solve's running time as last seen: smaller again = started again.
    let (mut running, mut restarts, mut stand_in_frames, mut frames) = (0.0, 0, 0, 0);
    let mut most_solving = 0;
    loop {
        harness.step();
        let r = harness.state_mut().ready().unwrap();
        frames += 1;
        if let Some(t) = r.model.own.solving_for() {
            let t = t.as_secs_f64();
            if t + 1e-3 < running {
                restarts += 1;
            }
            running = t;
        }
        if r.model.own_stand_in() && !r.model.shapes_shown_ref(r.case).is_empty() {
            stand_in_frames += 1;
        }
        most_solving = most_solving.max(r.model.solving.len());
        let secs = started.elapsed().as_secs();
        if secs >= last + 5 {
            last = secs;
            println!(
                "{secs} s: {:?}; own shapes {}; shapes shown {}; weather cases solving {}",
                r.model.own,
                r.model.own.solved.shapes.len(),
                r.model.shapes_shown_ref(r.case).len(),
                r.model.solving.len()
            );
            println!("  status: {}", crate::own_case::status(&r.model));
            println!(
                "  status bar: {:?}; view: {:?}",
                crate::own_case::solving_said(&r.model),
                crate::structure_reference::solving_note(&r.model)
            );
        }
        if r.model.own.solve.is_some() || r.model.own.error.is_some() || secs > 900 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    for _ in 0..3 {
        harness.step();
    }
    let r = harness.state_mut().ready().unwrap();
    let case = r.case;
    let with_own = r
        .model
        .line
        .sections
        .iter()
        .filter(|s| r.model.section_cases(&s.id, case).contains(&OWN_CASE))
        .count();
    println!(
        "after {:.1?}: {:?}; sections in the own case {with_own}; shapes shown {}; unsolved {}; \
         notes {:?}",
        started.elapsed(),
        r.model.own,
        r.model.shapes_shown_ref(case).len(),
        r.model.own.solved.unsolved.len(),
        r.model.own.conditions.notes()
    );
    let prims = crate::scene::prims(&r.model, crate::scene::Layer::Wires, case);
    let in_3d = r
        .model
        .own
        .solved
        .shapes
        .iter()
        .filter(|s| {
            s.spans
                .iter()
                .all(|sp| prims.iter().any(|p| p.points == sp.points))
        })
        .count();
    println!(
        "3D: {} wire prims; own sections drawn {in_3d}; status: {}; view note: {:?}",
        prims.len(),
        crate::own_case::status(&r.model),
        crate::structure_reference::solving_note(&r.model)
    );
    println!(
        "frames {frames}; drawn in the case shown meanwhile {stand_in_frames}; started again \
         {restarts}; weather cases solving at once, most {most_solving}; status bar: {:?}",
        r.status
    );
    if let Some(s) = &r.model.own.solve {
        println!(
            "level {}; passes {}; rigid {}; bodies {}; setup {:.1?}, solve {:.1?}, jumpers {:.1?}",
            s.state.level,
            s.state.passes,
            s.state.rigid.len(),
            s.bodies.len(),
            s.setup,
            s.solve,
            s.jumpers_time
        );
        if let Some(r) = s.state.rigid.first() {
            println!("  rigid, the first: {} ({})", r.structure, r.reason);
        }
    }
}
