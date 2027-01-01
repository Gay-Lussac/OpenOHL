// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The CSV files of the commands that write a distance beside the one
//! required (2027-01-01): 0.4 mm short shows it, exactly at the limit the
//! row is as it always was. One table over every writer here; those of
//! `ohl-clearance` and of OHL-Design have the same in their own tests. And the
//! right of way, where what is larger than the edge's distance fails.

use ohl_clearance::{
    EnvelopeEntry, Hit, NotChecked, Required, Requirement, RuleSet, Wire, WireResult, ZoneFinding,
    ZoneReport, ZoneRule, zone::WindState, zone_run::ZoneCheckResult,
};
use ohl_line::Line;

/// (found, required, the two cells, the margin's).
const TABLE: [(f64, f64, &str, &str); 3] = [
    (3.9996, 4.0, "3.9996,4.0000", "-0.0004"),
    (4.0, 4.0, "4.000,4.000", "0.000"),
    (3.2, 4.0, "3.200,4.000", "-0.800"),
];

fn line() -> Line {
    Line::from_json(r#"{"name": "none", "structures": [], "sections": []}"#).unwrap()
}

fn hit(distance: f64) -> Hit {
    Hit {
        distance,
        wire: [1.0, 2.0, 3.0],
        target: [1.0, 2.0, 0.0],
        class: None,
    }
}

/// The rules' rows of `ohl line` and its envelope's.
fn clearances(found: f64, required: f64) -> [String; 2] {
    let wire = Wire {
        section: "S1".into(),
        span: 0,
        circuit: String::new(),
        phase: String::new(),
        potential: None,
        bundle: Vec::new(),
        points: Vec::new(),
        ends: Vec::new(),
        surface_radius: 0.0,
        polyline_error: 0.0,
        other_shape: false,
        under: None,
    };
    let required = Required {
        vertical: Some(required),
        ..Required::default()
    };
    let r = WireResult {
        vertical: Some(hit(found)),
        ..WireResult::with(required)
    };
    let rule = &RuleSet::ground(4.0).rules[0];
    let mut rows = String::new();
    crate::clearance_run::csv_rows(&mut rows, rule, (&wire, &line()), (None, None), &r);
    let e = EnvelopeEntry {
        a: "S1 span 1".into(),
        vertical: Some((hit(found), "ice".into())),
        required,
        ..EnvelopeEntry::default()
    };
    let mut envelope = String::new();
    let on = [",".to_owned(), ",".to_owned()];
    crate::clearance_run::envelope_rows(&mut envelope, "Ground", &e, &on);
    [rows, envelope]
}

/// A clearance window's file; `screen`: a point in the band of a screen.
fn zones(found: f64, required: f64, screen: bool) -> String {
    let finding = ZoneFinding {
        rule: 0,
        section: "S1".into(),
        span: 0,
        distance: if screen { 0.0 } else { found },
        required: if screen { 1000.0 } else { required },
        wire: [0.0, found, 9.0],
        target: [0.0; 3],
        class: None,
        count: 1,
        state: 0,
        arc: None,
        band: screen.then_some(required),
        under: None,
    };
    let short = screen || found < required;
    let still =
        ohl_weather::WeatherCase::still("10 °C", ohl_core::units::Temperature::from_celsius(10.0));
    let result = ZoneCheckResult {
        rules: vec![ZoneRule {
            name: "Ground".into(),
            voltages: Vec::new(),
            cases: Vec::new(),
            distance: Requirement::Fixed(required),
            classes: Vec::new(),
            ground: true,
            surface: None,
            wires: ohl_clearance::Wires::Sections,
            width: None,
            screen,
            to_ground: ohl_clearance::rules::ToGround::ByTerrain,
            calculation: None,
            altitude: None,
        }],
        states: vec![WindState {
            case: still,
            name: "10 °C".into(),
            pressure: 0.0,
            full: 0.0,
            side: None,
            band_only: false,
            other_shapes: false,
            lifted_only: false,
        }],
        arcs: Vec::new(),
        arc_spans: 0,
        band_margin: None,
        sections: Vec::new(),
        zone: ZoneReport {
            findings: Vec::from_iter(short.then(|| finding.clone())),
            lowest: vec![Some(finding)],
            not_checked: NotChecked::default(),
            ..ZoneReport::default()
        },
        failed: Vec::new(),
        solving: std::time::Duration::ZERO,
        checking: std::time::Duration::ZERO,
        cuts: Vec::new(),
        cutting: std::time::Duration::ZERO,
    };
    crate::zones_run::csv(&result, &ohl_lidar::ClassScheme::asprs(), &line())
}

fn galloping(found: f64, required: Option<f64>, all: bool) -> String {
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
    let mut rows = String::new();
    crate::analysis_run::galloping_row(&mut rows, "ice", &pair, &line(), all);
    rows
}

/// The right of way, 20 m to the right and 15 m to the left: 0.4 mm beyond
/// an edge shows it, exactly at it holds.
#[test]
fn the_right_of_way_never_writes_a_wire_beyond_as_inside() {
    let wire = Wire {
        section: "S1".into(),
        span: 0,
        circuit: String::new(),
        phase: String::new(),
        potential: None,
        bundle: Vec::new(),
        points: Vec::new(),
        ends: Vec::new(),
        surface_radius: 0.0,
        polyline_error: 0.0,
        other_shape: false,
        under: None,
    };
    let row = |right: f64, left: f64, all: bool| {
        let r = ohl_clearance::blowout::RowResult {
            wire: 0,
            right: (right, [1.0, 2.0, 3.0]),
            left: (left, [4.0, 5.0, 6.0]),
            encroachment: (right - 20.0).max(left - 15.0),
        };
        let mut rows = String::new();
        let of = (&wire, ["T1".to_owned(), "T2".to_owned()]);
        crate::analysis_run::row_row(&mut rows, "wind", of, &r, [20.0, 15.0], None, all);
        rows
    };
    let start = "wind,S1,0,T1,T2,";
    for (right, left, want, whole, part) in [
        (
            20.0,
            9.0,
            "20.000,9.000,0.000,1.000,2.000,3.000",
            "pass",
            "not all checked",
        ),
        (
            19.9996,
            9.0,
            "20.000,9.000,-0.000,1.000,2.000,3.000",
            "pass",
            "not all checked",
        ),
        (
            20.0004,
            9.0,
            "20.0004,9.000,0.0004,1.000,2.000,3.000",
            "fail",
            "fail",
        ),
        (
            9.0,
            15.0004,
            "9.000,15.0004,0.0004,4.000,5.000,6.000",
            "fail",
            "fail",
        ),
        (
            21.5,
            9.0,
            "21.500,9.000,1.500,1.000,2.000,3.000",
            "fail",
            "fail",
        ),
    ] {
        for (all, status) in [(true, whole), (false, part)] {
            assert_eq!(row(right, left, all), format!("{start}{want},{status}\n"));
        }
    }
}

#[test]
fn a_csv_never_writes_a_failure_as_the_limit() {
    for (found, required, cells, margin) in TABLE {
        let [rule, envelope] = clearances(found, required);
        // (Both thermal files: the limit's ends with the two cells, the
        // operating current's with the margin after them.)
        let g = ohl_thermal::limit::Governing {
            rule: "Ground".into(),
            span: 0,
            measure: "vertical",
            clearance: found,
            required,
            temperature: 80.0,
            at: [0.0; 3],
            target: [0.0; 3],
        };
        let [thermal, over] = crate::thermal_run::governing_cells(&g, ["T1", "T2"]);
        assert_eq!(thermal, format!("Ground,1,T1,T2,vertical,{cells}"));
        assert_eq!(over, margin);
        for (what, text, before, after) in [
            ("line", rule, ",", ",0,1.000,2.000,3.000,"),
            ("envelope", envelope, ",", ",0,1.000,2.000,3.000,"),
            ("zones", zones(found, required, false), ",", ",1,0.000,"),
            (
                "galloping",
                galloping(found, Some(required), true),
                ",",
                ",false,0.500,1.000,",
            ),
        ] {
            let row = format!("{before}{cells}{after}");
            assert!(text.contains(&row), "{what}: {row} in {text}");
        }
        // Galloping's last column: whether the row holds; no pass where the
        // case left something out.
        let status = match found < required {
            true => ["fail", "fail"],
            false => ["pass", "not all checked"],
        };
        for (all, status) in [true, false].into_iter().zip(status) {
            let text = galloping(found, Some(required), all);
            assert!(text.ends_with(&format!(",0.000,{status}\n")), "{text}");
        }
    }
    // Nothing required: no status.
    let text = galloping(4.0, None, true);
    assert!(
        text.contains(",4.000,,false,") && text.ends_with(",0.000,\n"),
        "{text}"
    );
    // A point just within a screen's band, and one on its edge.
    for (found, cells) in [(3.9996, "3.9996,4.0000"), (4.0, "4.000,4.000")] {
        let text = zones(found, 4.0, true);
        assert!(text.contains(&format!(",{cells},1,0.000,")), "{text}");
    }
}
