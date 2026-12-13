// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tables placed on the sheets (roadmap O26 item 2), in the application:
//! placed with the Sheet preview window's Table tool (two corners on the
//! paper, its source chosen), kept as the project's sheet annotations,
//! the sheet drawn with their rows; a report's table said out of date
//! once the line changes after it was saved.

use super::ground_windows::harness;
use super::sheet_annotations::{preview, put_shape, until};
use super::*;

use ohl_drawing::annotation::Shape;
use ohl_session::reports::{CheckReport, REPORT_FILE_FORMAT, REPORT_FILE_VERSION, ReportStatus};

/// Performs `command` as an edit of the application.
fn edit(h: &mut egui_kittest::Harness<'_, App>, what: &str, command: ohl_session::Command) {
    let r = h.state_mut().ready().unwrap();
    assert!(r.perform(crate::edit::Action::Command {
        what: what.into(),
        command,
    }));
    h.run_steps(4);
}

/// The previewed sheet's warnings.
fn warnings(h: &mut egui_kittest::Harness<'_, App>) -> Vec<String> {
    let r = h.state_mut().ready().unwrap();
    r.drawings.sheet_previewed().unwrap().unwrap().1
}

#[test]
fn tables_placed_on_the_preview_follow_the_line() {
    let mut h = harness(synthetic_project("sheet-tables"));
    // A check report saved on the line as it is.
    let report = {
        let r = h.state_mut().ready().unwrap();
        let s = r.model.session().unwrap();
        CheckReport {
            format: REPORT_FILE_FORMAT.into(),
            version: REPORT_FILE_VERSION,
            id: "pairs".into(),
            check: "phase-distance".into(),
            title: "Phase distance".into(),
            time: s.now().unwrap(),
            user: "tester".into(),
            app: "test".into(),
            plugin: None,
            status: ReportStatus::Checked,
            note: String::new(),
            state: s.check_state().unwrap(),
            summary: "1 pair".into(),
            parameters: serde_json::json!({}),
            results: serde_json::json!({"rows": [{"case": "wind",
                "structures": [["T1", "T2"], ["T1", "T2"]], "what": ["L1", "L2"],
                "distance": 2.5, "required": 2.25, "length_below": 0.0}]}),
        }
    };
    edit(&mut h, "saved check report pairs", report.put());
    preview(&mut h);
    // The Table tool: the sources offered, the first chosen.
    {
        let r = h.state_mut().ready().unwrap();
        r.drawings.annotate.tool = Some(Shape::Table);
    }
    h.run_steps(4);
    let offered: Vec<String> = h
        .state_mut()
        .ready()
        .unwrap()
        .drawings
        .annotate
        .sources
        .iter()
        .map(|s| s.0.clone())
        .collect();
    assert_eq!(offered, ["bom", "parts", "heights", "report:pairs"]);
    put_shape(&mut h, Shape::Table, &[[30.0, 20.0], [150.0, 70.0]], "bom");
    put_shape(
        &mut h,
        Shape::Table,
        &[[160.0, 20.0], [280.0, 60.0]],
        "report:pairs",
    );
    let kept = h
        .state_mut()
        .ready()
        .unwrap()
        .model
        .session()
        .unwrap()
        .sheet_annotations();
    assert_eq!(kept.len(), 2);
    assert!(kept.iter().all(|a| a.tool == "table"));
    assert_eq!(kept[1].anchors[0].place(), "paper");
    preview(&mut h);
    assert!(
        !warnings(&mut h).iter().any(|w| w.contains("out of date")),
        "{:?}",
        warnings(&mut h)
    );
    // The line changed after the report: said on the sheet.
    let p = {
        let r = h.state_mut().ready().unwrap();
        r.model.line.structure("T2").unwrap().position
    };
    edit(
        &mut h,
        "moved T2",
        ohl_session::Command::MoveStructure {
            id: "T2".into(),
            position: [p[0] + 1.0, p[1], p[2]],
        },
    );
    preview(&mut h);
    let w = warnings(&mut h);
    assert!(
        w.iter()
            .any(|w| w.contains("out of date: changed since:") && w.contains("structure")),
        "{w:?}"
    );
}

/// The set's title page, notes and appendix in the Sheet preview (part 4's
/// question 3): listed before and after the sheets in its picker, each
/// drawn when chosen as the export writes it; a sheet chosen again shows
/// the sheet.
#[test]
fn the_sets_other_pages_are_in_the_preview() {
    let mut h = harness(synthetic_project("sheet-set-pages"));
    {
        let r = h.state_mut().ready().unwrap();
        r.drawings.open();
        r.drawings.window.as_mut().unwrap().sheet.fields.pages =
            ohl_drawing::template::SetPagesChoice {
                title_page: Some(true),
                notes: "Heights above the datum named in the title block.".into(),
                appendix: vec!["heights".into()],
            };
    }
    preview(&mut h);
    let listed = |h: &mut egui_kittest::Harness<'_, App>| {
        let r = h.state_mut().ready().unwrap();
        r.drawings.sheet_previewed_pages().unwrap()
    };
    let ((front, back), shown) = listed(&mut h);
    let labels: Vec<&str> = front.iter().map(|(l, _)| l.as_str()).collect();
    assert_eq!(labels, ["0", "0.1"], "{front:?}");
    assert_eq!(front[0].1, "title page and drawing list");
    assert_eq!(
        back.first().map(|(l, _)| l.as_str()),
        Some("A1"),
        "{back:?}"
    );
    assert_eq!(shown, None);
    // The appendix's first page chosen: drawn in place of the sheet.
    let show = |h: &mut egui_kittest::Harness<'_, App>, page: Option<&str>| {
        {
            let r = h.state_mut().ready().unwrap();
            r.drawings.window.as_mut().unwrap().preview_page = page.map(String::from);
        }
        let want = page.map(String::from);
        until(h, move |r| {
            !r.drawings.sheet_drawing()
                && r.drawings
                    .sheet_previewed_pages()
                    .is_some_and(|(_, p)| p == want)
        });
    };
    show(&mut h, Some("A1"));
    let r = h.state_mut().ready().unwrap();
    assert!(
        r.drawings.sheet_place().is_none(),
        "no plan or profile on A1"
    );
    show(&mut h, Some("0"));
    // Back to the sheet: its plan and profile again.
    show(&mut h, None);
    let r = h.state_mut().ready().unwrap();
    assert!(r.drawings.sheet_place().is_some());
    // A page the set does not have (the title page switched off): the
    // sheet.
    {
        let r = h.state_mut().ready().unwrap();
        let w = r.drawings.window.as_mut().unwrap();
        w.sheet.fields.pages.title_page = Some(false);
        w.preview_page = Some("0".into());
    }
    until(&mut h, |r| {
        !r.drawings.sheet_drawing()
            && r.drawings
                .sheet_previewed_pages()
                .is_some_and(|((f, _), p)| p.is_none() && f.iter().all(|(l, _)| l != "0"))
    });
}
