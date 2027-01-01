// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A section whose solve lost some of its wire (`ohl_loads::implausible`,
//! 2026-12-29) is not solved for the views, the tables, clipping in and the
//! string and tension checks, and each says so. The lines are the INVENTED
//! example, S1 (T1 to T5) strung slacker than its suspension clamps can share
//! out.

use super::*;
use crate::tables::TableKind;
use crate::tests::calculation_level::wait;
use ohl_line::{InTheBlocks, Stringing};

const JUMPER: &str = "J-T3-branch";

fn slack(name: &str, blocks: InTheBlocks) -> model::Model {
    synthetic_project_with(name, |line| {
        line.sections[0].stringing = Stringing::tension(2000.0, 15.0);
        line.solver.blocks = blocks;
    })
}

fn cell(model: &model::Model, col: &str) -> String {
    let rows = TableKind::Sections.rows(model, 0);
    let s1 = rows.iter().find(|r| r.key == "S1").unwrap();
    s1.cells[TableKind::Sections.column(col)].clone()
}

/// The 3D view and the profile draw it dashed red with why, with the jumper on
/// it; the Sections table has no tension and sag of it.
#[test]
fn the_views_and_the_sections_table_have_it_as_not_solved() {
    let model = slack("slack-views", InTheBlocks::Sheaves);
    for c in model.cases.iter().filter(|c| c.ready) {
        let ids: Vec<&str> = c.shapes.iter().map(|s| s.section.as_str()).collect();
        assert_eq!(ids, ["S2", "S3"], "{}", c.case.name);
        assert!(!c.jumpers.iter().any(|j| j.jumper == JUMPER));
        let failed = c.not_solved();
        let names: Vec<&str> = failed.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(names, ["S1", JUMPER]);
        assert!(failed[0].1.contains("equal H"), "{}", failed[0].1);
        assert!(failed[1].1.contains("section S1"), "{}", failed[1].1);
    }
    let drawn = model.unsolved_drawn("S1", 0).expect("dashed red");
    assert!(
        drawn.reason.contains("of wire are missing"),
        "{}",
        drawn.reason
    );
    for col in ["H kN", "max sag m"] {
        assert_eq!(cell(&model, col), "not solved", "{col}");
    }

    let model = slack("slack-views-equal-h", InTheBlocks::EqualH);
    assert!(model.cases.iter().all(|c| c.failed.is_empty()));
    let sag: f64 = cell(&model, "max sag m").parse().unwrap();
    assert!(sag > 100.0, "{sag}");
}

/// The line parameters are short of it: NOT ALL CHECKED, once, with why, in
/// red (2027-01-01: before, a plain note).
#[test]
fn the_line_parameters_are_not_all_checked_without_it() {
    use crate::tests::field_limits::painted_with;
    use egui_kittest::kittest::Queryable as _;
    for (name, blocks, left_out) in [
        ("slack-parameters", InTheBlocks::Sheaves, true),
        ("slack-parameters-equal-h", InTheBlocks::EqualH, false),
    ] {
        let model = slack(name, blocks);
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(1600.0, 1400.0))
            .build_eframe(|_| App::with_model(model, None));
        h.run();
        let ctx = h.ctx.clone();
        let r = h.state_mut().ready().unwrap();
        r.line_parameters.show(r.case);
        r.line_parameters.start(&r.model, &ctx);
        let started = std::time::Instant::now();
        loop {
            h.step();
            let job = &h.state_mut().ready().unwrap().line_parameters.job;
            if !job.running() && job.result.is_some() {
                break;
            }
            assert!(started.elapsed().as_secs() < 60, "no answer in 60 s");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        h.run_steps(8);
        let r = h.state_mut().ready().unwrap();
        let Some(Ok(a)) = &r.line_parameters.job.result else {
            panic!("no line parameters")
        };
        let notes = &a.parameters.notes;
        let said: Vec<&String> = (notes.iter())
            .filter(|n| n.contains("S1") && n.contains("not solved"))
            .collect();
        assert_eq!(said.len(), usize::from(left_out), "{notes:?}");
        if left_out {
            let first = "NOT ALL CHECKED: wires are missing from the line parameters: 1 section \
                         of the line not solved in \"";
            assert!(said[0].starts_with(first), "{said:?}");
            assert!(said[0].contains("of wire are missing"), "{said:?}");
        }
        // In sight under its heading, in red (no ground is the other red
        // note), and the line once it is open.
        let red = h.ctx.global_style().visuals.error_fg_color;
        let heading = painted_with(&h, "Not checked (1)");
        assert_eq!(!heading.is_empty(), left_out, "{heading:?}");
        if left_out {
            h.get_by_label("⏵ Not checked (1)").click();
            h.run_steps(4);
        }
        let line = painted_with(&h, "short of the sections not solved");
        assert_eq!(!line.is_empty(), left_out, "{line:?}");
        assert!(heading.iter().chain(&line).all(|(_, c)| *c == red));
    }
}

/// A jumper whose length is typed in millimetres (2026-12-31; before, it was
/// drawn hanging kilometres deep, with its values): not solved for the views,
/// in each section's own case too, and named with why, as `ohl` does.
#[test]
fn a_jumper_hanging_absurdly_deep_is_named_and_not_drawn() {
    let deep = |name: &str, length: f64| {
        synthetic_project_with(name, |line| {
            let j = &mut line.jumpers[0];
            (j.length, j.sag, j.tension) = (Some(length), None, None);
        })
    };
    let mut model = deep("jumper-millimetres", 4500.0);
    for c in model.cases.iter().filter(|c| c.ready) {
        assert!(c.jumpers.is_empty(), "{}", c.case.name);
        assert_eq!(c.shapes.len(), model.line.sections.len());
        let failed = c.not_solved();
        assert_eq!(failed.len(), 1, "{failed:?}");
        let (id, why) = &failed[0];
        assert_eq!(id, JUMPER);
        assert!(
            why.contains("no usable solution") && why.contains("its length first"),
            "{why}"
        );
    }
    let hang = |model: &model::Model| {
        let (line, library) = (&model.line, &model.library);
        let case = &model.cases[0].case;
        let shapes: Vec<_> = (ohl_line::solve::solve_line(line, library, case).into_iter())
            .map(Result::unwrap)
            .collect();
        ohl_line::jumper::solve_one_jumper(line, library, case, &shapes, &line.jumpers[0])
    };
    assert!(hang(&model).is_ok(), "solved, but no real wire");
    model.want_own(&egui::Context::default());
    for _ in 0..3000 {
        if model.poll_own() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let own = &model.own.solved;
    assert!(own.ready && own.jumpers.is_empty(), "{:?}", model.own.error);
    let said = |f: &&String| f.starts_with(JUMPER) && f.contains("no usable solution");
    assert_eq!(
        own.failed.iter().filter(said).count(),
        1,
        "{:?}",
        own.failed
    );
    // Of an ordinary length, it is drawn.
    let model = deep("jumper-metres", 4.5);
    assert!(
        model
            .cases
            .iter()
            .filter(|c| c.ready)
            .all(|c| c.jumpers.len() == 1)
    );
}

/// Edited to a slack one, it is drawn where it was; back, it is solved again.
#[test]
fn an_edit_makes_it_not_solved_and_back() {
    let mut model = synthetic_project("slack-edit");
    let was = model.shape("S1", 0).unwrap().spans[0].points.clone();
    let string = |model: &mut model::Model, pull: f64| {
        model.line.sections[0].stringing = Stringing::tension(pull, 15.0);
        let dirty = ["S1".to_owned()];
        let (line, library) = (model.line.clone(), model.library.clone());
        model.cases[0].update(&line, &library, &dirty);
    };
    string(&mut model, 2000.0);
    assert!(model.shape("S1", 0).is_none());
    let drawn = model.unsolved_drawn("S1", 0).unwrap();
    assert_eq!(drawn.spans[0], was, "{}", drawn.from);
    string(&mut model, 25_000.0);
    assert!(model.unsolved_drawn("S1", 0).is_none());
    assert_eq!(model.shape("S1", 0).unwrap().spans[0].points, was);
}

/// Clipped in, nothing would tell the missing wire any more: refused. A
/// tension typed in the table that no solution has is refused too, not set to
/// the slackest one.
#[test]
fn it_is_not_clipped_in_and_no_target_is_set_to_it() {
    let model = slack("slack-clip", InTheBlocks::Sheaves);
    let mut form = crate::editors::SectionForm::of(&model, "S1").unwrap();
    let e = form.clip_in(&model).expect_err("lost wire");
    assert!(
        e.contains("no usable solution") && e.contains("equal H"),
        "{e}"
    );
    assert!(!form.stringing.clipped());

    let typed = |name: &str, col: &str, text: &str| {
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1200.0, 900.0))
            .build_eframe(|_| App::with_model(synthetic_project(name), None));
        harness.run();
        super::objects::set_cell(&mut harness, TableKind::Sections, "S1", col, text);
        super::objects::apply_table(&mut harness, TableKind::Sections, false)
    };
    for (name, col, text) in [("slack-h", "H kN", "1"), ("slack-sag", "max sag m", "150")] {
        let e = typed(name, col, text).expect_err("no solution");
        assert!(
            e.contains(&format!("{text} is not reached: so slack")),
            "{e}"
        );
        assert!(e.contains("equal H"), "{e}");
    }
    typed("slack-enough", "max sag m", "20").unwrap();
}

/// String checks and Wire tensions: no row of it, and no green result.
#[test]
fn its_strings_and_tensions_are_not_checked() {
    let model = slack("slack-checks", InTheBlocks::Sheaves);
    let ctx = egui::Context::default();
    let mut strings: crate::string_checks::StringChecksWindow =
        crate::check_ui::with_rules(vec![ohl_clearance::strings::StringRule::blank("own")]);
    strings.start(&model, &ctx);
    let strings = wait(&mut strings.job).unwrap().report;
    let mut tensions: crate::wire_tensions::WireTensionsWindow =
        crate::check_ui::with_rules(vec![ohl_clearance::tension::TensionRule {
            factor: 1.0,
            ..ohl_clearance::tension::TensionRule::blank("invented 1.0")
        }]);
    tensions.start(&model, &ctx);
    let tensions = wait(&mut tensions.job).unwrap().report;
    assert!(!strings.rows.iter().any(|r| r.section == "S1"));
    assert!(!tensions.rows.iter().any(|r| r.section == "S1"));
    for notes in [&strings.notes, &tensions.notes] {
        let said = |n: &&String| n.contains("section S1 not solved") && n.contains("equal H");
        let said: Vec<String> = notes.iter().filter(said).cloned().collect();
        assert_eq!(said.len(), model.cases.len(), "{notes:?}");
        assert_eq!(ohl_clearance::not_checked::left_out(&said), said.len());
    }
}
