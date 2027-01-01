// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The CSV files the check windows write with a distance beside the one
//! required (2027-01-01): 0.4 mm short shows it, exactly at the limit the
//! row is as it always was. One table over every writer here; those of
//! `ohl-clearance` and of `ohl` have the same in their own tests.

use ohl_clearance::galloping::GallopingParams;

use crate::vegetation::{Report, Settings, SpanRow, WorstPoint};

fn vegetation(found: f64, required: f64, rectangle: bool, line: &ohl_line::Line) -> String {
    let worst = WorstPoint {
        point: [0.0; 3],
        class: 5,
        distance: Some(found),
        height: Some(12.0),
        fall_margin: None,
        margin: found - required,
        gap: rectangle.then_some([found, 1.0]),
        label: 0,
    };
    let report = Report {
        spans: vec![SpanRow {
            section: "S1".into(),
            span: 1,
            required,
            required_up: rectangle.then_some(2.0),
            encroaching: 0,
            fall_in: 0,
            nearest: None,
            nearest_gap: None,
            worst_fall: None,
            worst: vec![worst],
        }],
        grow: Default::default(),
        fall: Default::default(),
        places: Vec::new(),
        placed: true,
        labels: vec!["still".into()],
        points: 1,
        positions: 1,
        notes: Vec::new(),
        questionable: Vec::new(),
        questionable_points: 0,
        questionable_spans: Vec::new(),
        settings: Settings {
            by_rectangle: rectangle,
            ..Settings::default()
        },
        cases: Vec::new(),
        lines: None,
        wires: None,
        early: None,
        saved: None,
    };
    report.csv(line)
}

fn galloping(found: f64, required: Option<f64>, line: &ohl_line::Line, notes: &[String]) -> String {
    let example = super::root().join("examples/synthetic-line/galloping-example.ohlg");
    let pair = ohl_reports::galloping::Pair {
        method: "m".into(),
        a: ("S1".into(), 0),
        b: ("S2".into(), 0),
        distance: found,
        required,
        at: 0.5,
        axes: [[1.0, 0.4]; 2],
        rest: [[0.0; 3]; 2],
        ellipses: [ohl_clearance::galloping::Ellipse {
            centre: [0.0; 2],
            semi_major: 0.5,
            semi_minor: 0.2,
            tilt: 0.0,
        }; 2],
        radii: 0.0,
        cut: None,
    };
    let report = crate::galloping::Report {
        case: "ice".into(),
        params: GallopingParams::load(&example).unwrap(),
        rows: vec![pair],
        notes: notes.to_vec(),
        safety: Vec::new(),
        unchecked: 0,
        not_solved: 0,
        part: false,
    };
    crate::galloping::csv(&report, line)
}

fn phases(found: f64, required: f64, notes: &[String]) -> String {
    let mut row = crate::phase_distance::column_tests::row();
    (row.distance, row.required) = (found, required);
    crate::phase_distance::csv(&crate::phase_distance::Report {
        rows: vec![row],
        notes: notes.to_vec(),
        ..Default::default()
    })
}

#[test]
fn a_csv_never_writes_a_failure_as_the_limit() {
    let none = r#"{"name": "none", "structures": [], "sections": []}"#;
    let line = &ohl_line::Line::from_json(none).unwrap();
    let left_out = ["NOT CHECKED: section S9 is not solved".to_owned()];
    for (found, required, d, r, m, status) in [
        (3.9996, 4.0, "3.9996", "4.0000", "-0.0004", "fail"),
        (4.0, 4.0, "4.000", "4.000", "0.000", "pass"),
        (3.2, 4.0, "3.200", "4.000", "-0.800", "fail"),
    ] {
        // The last column: whether the row holds; no pass where the run
        // left something out.
        let part = if status == "pass" {
            "not all checked"
        } else {
            status
        };
        for (notes, want) in [(&[][..], status), (&left_out[..], part)] {
            for text in [
                galloping(found, Some(required), line, notes),
                phases(found, required, notes),
            ] {
                let mut rows = text.lines();
                assert!(rows.next().unwrap().ends_with(",status"), "{text}");
                assert!(
                    rows.next().unwrap().ends_with(&format!(",{want}")),
                    "{text}"
                );
            }
        }
        // (A rectangle's vertical cells with as many digits.)
        let up = &format!("{:.*}", d.len() - 2, 1.0);
        let asked = &format!("{:.*}", d.len() - 2, 2.0);
        for (what, text, want) in [
            (
                "galloping",
                galloping(found, Some(required), line, &[]),
                format!(",{d},{r},0.500,{status}\n"),
            ),
            (
                "phase distances",
                phases(found, required, &[]),
                format!(",380,{d},{r},{m},10.0,"),
            ),
            (
                "vegetation",
                vegetation(found, required, false, line),
                format!(",0.000,{d},12.000,,{m},{r},still\n"),
            ),
            (
                "vegetation, rectangle",
                vegetation(found, required, true, line),
                format!(",0.000,{d},12.000,,{m},{r},still,{d},{up},{asked}\n"),
            ),
        ] {
            assert!(text.contains(&want), "{what}: {want} in {text}");
        }
    }
    // Nothing required: no status.
    let text = galloping(4.0, None, line, &[]);
    assert!(text.ends_with(",4.000,,0.500,\n"), "{text}");
}
