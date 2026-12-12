// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests of a section joined at structures put into its spans.

use super::*;

/// Section S1 from A over B and C to D (set 1), strung to 25 kN, with a
/// span point on its second span, local wind on the first and ice on
/// the third.
fn section() -> Section {
    serde_json::from_value(serde_json::json!({
        "id": "S1",
        "cable": "acsr",
        "phase_label": "L1",
        "points": [
            {"structure": "A", "set": 1},
            {"structure": "B", "set": 1},
            {"structure": "C", "set": 1},
            {"structure": "D", "set": 1}
        ],
        "stringing": {"kind": "tension", "horizontal_tension": 25000.0, "temperature": 15.0},
        "span_points": [
            {"label": "L1", "span": 1, "at": {"fraction": 0.5}},
            {"label": "L2", "span": 1, "at": {"fraction": 0.7}}
        ],
        "spreads": [{"from": "L1", "to": "L2", "load": 5.0}],
        "wind_factors": [{"span": 0, "factor": 1.3}],
        "ice_factors": [{"span": 2, "factor": 1.5}]
    }))
    .unwrap()
}

fn joint(span: usize, at: f64, id: &str, back: u32, ahead: u32, dead_end: bool) -> Joint {
    Joint {
        section: "S1".into(),
        span,
        at,
        structure: id.into(),
        back,
        ahead,
        dead_end,
        ends: [[0.0; 3], [1.0, 0.0, 0.0]],
    }
}

fn points(s: &Section) -> Vec<(String, u32)> {
    s.points
        .iter()
        .map(|p| (p.structure.clone(), p.set))
        .collect()
}

fn no_ids() -> String {
    panic!("no new part expected")
}

fn kept() -> Stringing {
    panic!("not clipped")
}

/// A suspension set: the structure clamped in, its ends kept, its rule
/// kept; the span points, spreads and local factors on their spans (the
/// two halves of the span split keep its wind).
#[test]
fn a_suspension_set_clamps_the_wire_in() {
    let s = section();
    let j = joint(0, 100.0, "N", 3, 3, false);
    let out = joined(&s, &[&j], &mut no_ids, &kept).unwrap();
    assert_eq!(out.len(), 1);
    let x = &out[0];
    assert_eq!(x.id, "S1");
    assert_eq!(
        points(x),
        [("A", 1), ("N", 3), ("B", 1), ("C", 1), ("D", 1)].map(|(a, b)| (a.to_owned(), b))
    );
    assert_eq!(x.stringing, s.stringing);
    assert!(
        x.span_points.iter().all(|p| p.span == 2),
        "{:?}",
        x.span_points
    );
    assert_eq!(x.spreads, s.spreads);
    assert_eq!(
        x.wind_factors,
        [
            SpanWind {
                span: 0,
                factor: 1.3
            },
            SpanWind {
                span: 1,
                factor: 1.3
            }
        ]
    );
    assert_eq!(
        x.ice_factors,
        [SpanWind {
            span: 3,
            factor: 1.5
        }]
    );
    // Two in one span: in the order along it.
    let (a, b) = (
        joint(2, 200.0, "N2", 1, 1, false),
        joint(2, 80.0, "N1", 1, 1, false),
    );
    let out = joined(&s, &[&a, &b], &mut no_ids, &kept).unwrap();
    assert_eq!(
        points(&out[0])[2..5],
        [("C", 1), ("N1", 1), ("N2", 1)].map(|(a, b)| (a.to_owned(), b))
    );
    assert_eq!(out[0].ice_factors.len(), 3);
}

/// A dead-end set: the section split in two there, the first part
/// keeping its id, the second the id given; each with the cable, rule
/// and settings; span points, spreads and factors in the part of their
/// span, renumbered. Two dead-end wire points: the part behind ends at
/// one, the part ahead starts at the other.
#[test]
fn a_dead_end_set_splits_the_section_in_two() {
    let s = section();
    let j = joint(0, 100.0, "N", 3, 3, true);
    let mut ids = vec!["S7".to_owned()].into_iter();
    let out = joined(&s, &[&j], &mut || ids.next().unwrap(), &kept).unwrap();
    assert_eq!(out.len(), 2);
    let (a, b) = (&out[0], &out[1]);
    assert_eq!((a.id.as_str(), b.id.as_str()), ("S1", "S7"));
    assert_eq!(
        points(a),
        [("A", 1), ("N", 3)].map(|(a, b)| (a.to_owned(), b))
    );
    assert_eq!(
        points(b),
        [("N", 3), ("B", 1), ("C", 1), ("D", 1)].map(|(a, b)| (a.to_owned(), b))
    );
    for x in [a, b] {
        assert_eq!(x.cable, s.cable);
        assert_eq!(x.stringing, s.stringing);
        assert_eq!(x.phase_label, s.phase_label);
    }
    assert!(a.span_points.is_empty() && a.spreads.is_empty());
    assert!(b.span_points.iter().all(|p| p.span == 1));
    assert_eq!(b.spreads, s.spreads);
    assert_eq!(a.wind_factors.len(), 1);
    assert_eq!(
        b.wind_factors,
        [SpanWind {
            span: 0,
            factor: 1.3
        }]
    );
    assert_eq!(
        b.ice_factors,
        [SpanWind {
            span: 2,
            factor: 1.5
        }]
    );
    assert!(a.ice_factors.is_empty());
    // The two sides of a tension structure.
    let j = joint(2, 100.0, "N", 21, 41, true);
    let mut ids = vec!["S8".to_owned()].into_iter();
    let out = joined(&s, &[&j], &mut || ids.next().unwrap(), &kept).unwrap();
    assert_eq!(points(&out[0]).last().unwrap(), &("N".to_owned(), 21));
    assert_eq!(points(&out[1])[0], ("N".to_owned(), 41));
    // Two dead-ends in one section: three parts.
    let (x, y) = (
        joint(0, 100.0, "N1", 3, 3, true),
        joint(2, 100.0, "N2", 3, 3, true),
    );
    let mut ids = vec!["S8".to_owned(), "S9".to_owned()].into_iter();
    let out = joined(&s, &[&x, &y], &mut || ids.next().unwrap(), &kept).unwrap();
    let ends: Vec<(String, String)> = out
        .iter()
        .map(|p| {
            (
                p.points[0].structure.clone(),
                p.points.last().unwrap().structure.clone(),
            )
        })
        .collect();
    assert_eq!(
        ends,
        [("A", "N1"), ("N1", "N2"), ("N2", "D")].map(|(a, b)| (a.to_owned(), b.to_owned()))
    );
}

/// Refused: a span holding span points split, the sagged span split. A
/// clipped section goes back to the blocks; a sag in a span outside a
/// part is taken in that part's ruling span.
#[test]
fn what_a_join_refuses_and_changes_in_the_rule() {
    let s = section();
    let j = joint(1, 100.0, "N", 1, 1, false);
    let e = joined(&s, &[&j], &mut no_ids, &kept).unwrap_err();
    assert!(e.contains("span point L1"), "{e}");
    let mut sagged = section();
    sagged.stringing = Stringing::Sag {
        sag: 8.0,
        temperature: 15.0,
        span: Some(2),
        condition: Default::default(),
    };
    let j = joint(2, 100.0, "N", 1, 1, false);
    let e = joined(&sagged, &[&j], &mut no_ids, &kept).unwrap_err();
    assert!(e.contains("sagged in span 3"), "{e}");
    // Sagged in span 3, split in the first: the part ahead keeps it.
    let j = joint(0, 100.0, "N", 1, 1, true);
    let mut ids = vec!["S2".to_owned()].into_iter();
    let out = joined(&sagged, &[&j], &mut || ids.next().unwrap(), &kept).unwrap();
    assert!(matches!(
        out[0].stringing,
        Stringing::Sag { span: None, .. }
    ));
    assert!(matches!(
        out[1].stringing,
        Stringing::Sag { span: Some(2), .. }
    ));
    // Clipped: back in the blocks at the rule given.
    let mut clipped = section();
    clipped.stringing = Stringing::UnstressedLengths {
        lengths: vec![300.0, 310.0, 320.0],
        temperature: 15.0,
        sagged: None,
    };
    let back = Stringing::Tension {
        condition: Default::default(),
        horizontal_tension: 24_000.0,
        temperature: 15.0,
    };
    let j = joint(0, 100.0, "N", 1, 1, false);
    let out = joined(&clipped, &[&j], &mut no_ids, &|| back.clone()).unwrap();
    assert_eq!(out[0].stringing, back);
}
