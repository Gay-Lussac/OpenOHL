// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests: local winds per span (roadmap O15) in the Sections table and a
//! span's Properties. (The broken-wire cases sent to the structures of
//! Criteria › Loads for structures are gone since 2026-11-15: a
//! broken-wire case reaches a structure through its groups.)

use super::objects::{apply_table, set_cell};
use super::*;
use crate::tables::TableKind;

fn factors(h: &mut Harness<'_, App>) -> Vec<ohl_line::SpanWind> {
    h.state_mut().ready().unwrap().model.line.sections[0]
        .wind_factors
        .clone()
}

/// The Sections table's "local winds" column: spans from 1 and runs, one
/// command on Apply (one undo), solved again; text that does not read
/// blocks Apply, saying why.
#[test]
fn local_winds_are_typed_in_the_sections_table() {
    let model = synthetic_project("local-winds-table");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let s1 = harness.state_mut().ready().unwrap().model.line.sections[0]
        .id
        .clone();
    set_cell(
        &mut harness,
        TableKind::Sections,
        &s1,
        "local winds",
        "2–3: 1.2; 4: 0.7",
    );
    apply_table(&mut harness, TableKind::Sections, false).unwrap();
    let want = vec![
        ohl_line::SpanWind {
            span: 1,
            factor: 1.2,
        },
        ohl_line::SpanWind {
            span: 2,
            factor: 1.2,
        },
        ohl_line::SpanWind {
            span: 3,
            factor: 0.7,
        },
    ];
    assert_eq!(factors(&mut harness), want);
    {
        let r = harness.state_mut().ready().unwrap();
        let rows = TableKind::Sections.rows(&r.model, r.case);
        let row = rows.iter().find(|x| x.key == s1).unwrap();
        assert_eq!(
            row.cells[TableKind::Sections.column("local winds")],
            "2–3: 1.2; 4: 0.7"
        );
        // One undo takes it back, a redo brings it again.
        r.model.undo().unwrap();
        assert!(r.model.line.sections[0].wind_factors.is_empty());
        r.model.redo().unwrap();
    }
    assert_eq!(factors(&mut harness), want);
    set_cell(
        &mut harness,
        TableKind::Sections,
        &s1,
        "local winds",
        "9: 1.2",
    );
    let e = apply_table(&mut harness, TableKind::Sections, false).unwrap_err();
    assert!(
        e.contains("local winds") && e.contains("spans 1 to 4"),
        "{e}"
    );
    assert_eq!(factors(&mut harness), want);
}

/// A span's Properties: its local wind shown, and set on a run of spans
/// with Set (one command, one undo).
#[test]
fn local_winds_are_set_in_a_spans_properties() {
    let model = synthetic_project("local-winds-span");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let s1 = harness.state_mut().ready().unwrap().model.line.sections[0]
        .id
        .clone();
    harness
        .state_mut()
        .ready()
        .unwrap()
        .select(Selection::Span {
            section: s1.clone(),
            span: 1,
        });
    harness.run();
    harness.get_by_label("Local wind ×");
    // The factor and spans as typed in the row (span 2 to 3, × 1.3).
    let id = egui::Id::new(("local-wind", s1.as_str(), 1_usize, 1.0_f64.to_bits()));
    harness
        .ctx
        .data_mut(|d| d.insert_temp(id, (1.3_f64, 2_usize, 3_usize)));
    harness.run();
    harness.get_by_label("Set").click();
    harness.run();
    let got = factors(&mut harness);
    assert_eq!(
        got,
        vec![
            ohl_line::SpanWind {
                span: 1,
                factor: 1.3
            },
            ohl_line::SpanWind {
                span: 2,
                factor: 1.3
            },
        ]
    );
    harness.get_by_label("× 1.3 of the weather case's");
    harness.state_mut().ready().unwrap().model.undo().unwrap();
    assert!(factors(&mut harness).is_empty());
}

/// A local wind factor below 1 lowers the wind on its spans: every check
/// run whose results it lowers says NOT ON THE SAFE SIDE, naming the
/// spans (help review 2026-12-06, D7-3) — here the wire tension and
/// string checks run on the invented example line; with only factors of
/// 1 or more, no such line. The words: spans from 1, runs joined, what is
/// left out, why it can be unsafe, what makes it safe.
#[test]
fn a_local_wind_below_one_is_said_in_the_checks() {
    use ohl_clearance::strings::{StringKind, StringRule};
    use ohl_clearance::tension::TensionRule;
    let mut m = synthetic();
    let s1 = m.line.sections[0].id.clone();
    m.line.sections[0].wind_factors = vec![
        ohl_line::SpanWind {
            span: 1,
            factor: 0.7,
        },
        ohl_line::SpanWind {
            span: 2,
            factor: 0.7,
        },
        ohl_line::SpanWind {
            span: 3,
            factor: 1.2,
        },
    ];
    let spans = ohl_clearance::solve_notes::low_wind_spans(&m.line, 8).unwrap();
    assert_eq!(spans, format!("{s1} spans 2–3 × 0.7"));
    let notes = ohl_clearance::solve_notes::low_factors(&m.line);
    assert_eq!(notes.len(), 1);
    let n = &notes[0];
    for words in [
        "NOT ON THE SAFE SIDE",
        spans.as_str(),
        "left out",
        "Unsafe if",
        "wind study",
    ] {
        assert!(n.contains(words), "{words}: {n}");
    }
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 1200.0))
        .build_eframe(|_| App::with_model(m, None));
    h.run();
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-app-{}-low-wind", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    // Runs both checks; their notes.
    let run = |h: &mut Harness<'_, App>| -> [Vec<String>; 2] {
        {
            let r = h.state_mut().ready().unwrap();
            r.wire_tensions.show(&r.model);
            r.wire_tensions.file = Some(dir.join("t.tension-rules.ohlr"));
            r.wire_tensions.rules = vec![TensionRule {
                factor: 1.0,
                ..TensionRule::blank("rule")
            }];
            r.string_checks.show(&r.model);
            r.string_checks.file = Some(dir.join("t.string-rules.ohlr"));
            r.string_checks.rules = vec![StringRule {
                strings: StringKind::Suspension,
                max_swing_across_deg: Some(89.0),
                ..StringRule::blank("rule")
            }];
        }
        let ctx = h.ctx.clone();
        let before = {
            let r = h.state_mut().ready().unwrap();
            let g = (
                r.wire_tensions.job.generation,
                r.string_checks.job.generation,
            );
            r.wire_tensions.start(&r.model, &ctx);
            r.string_checks.start(&r.model, &ctx);
            g
        };
        let t = std::time::Instant::now();
        loop {
            h.step();
            let r = h.state_mut().ready().unwrap();
            // Each answered (a run), or refused before it ran (said in
            // its result, no run counted).
            let tensions = (r.wire_tensions.job.generation > before.0
                && !r.wire_tensions.job.running())
                || matches!(r.wire_tensions.job.result, Some(Err(_)));
            let strings = (r.string_checks.job.generation > before.1
                && !r.string_checks.job.running())
                || matches!(r.string_checks.job.result, Some(Err(_)));
            if tensions && strings {
                break;
            }
            assert!(
                t.elapsed().as_secs() < 180,
                "no answer in 180 s (tensions {tensions}, strings {strings})"
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let r = h.state_mut().ready().unwrap();
        let tensions = match &r.wire_tensions.job.result {
            Some(Ok(rep)) => rep.report.notes.clone(),
            Some(Err(e)) => panic!("tension check: {e}"),
            None => panic!("no tension report"),
        };
        let strings = match &r.string_checks.job.result {
            Some(Ok(rep)) => rep.report.notes.clone(),
            Some(Err(e)) => panic!("string check: {e}"),
            None => panic!("no string report"),
        };
        [tensions, strings]
    };
    let said = |notes: &[String], spans: Option<&str>| {
        notes.iter().any(|x| {
            x.starts_with(ohl_clearance::solve_notes::LOW_WIND_PREFIX)
                && spans.is_none_or(|s| x.contains(s))
        })
    };
    for notes in run(&mut h) {
        assert!(said(&notes, Some(&spans)), "{notes:?}");
    }
    // Every factor 1 or more: not said.
    h.state_mut().ready().unwrap().model.line.sections[0]
        .wind_factors
        .retain(|w| w.factor >= 1.0);
    for notes in run(&mut h) {
        assert!(!said(&notes, None), "{notes:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
