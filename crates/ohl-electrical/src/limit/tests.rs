// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests of the comparison with a limit.

use super::*;
use crate::field_views::VerticalCut;

/// A cut of two columns, points every metre from 99.5 m up over a ground at
/// 100 m (`ground`), each value the height above it to the power 2 plus 1.
fn cut(ground: Option<f64>) -> CutValues {
    let elevations: Vec<f64> = (0..10).map(|k| 99.5 + f64::from(k)).collect();
    let value = |z: &f64| 1.0 + (z - 100.0).max(0.0).powi(2);
    CutValues {
        cut: VerticalCut {
            origin: [0.0; 2],
            right: [0.0, 1.0],
            left: 0.0,
            right_offset: 1.0,
            bottom: 99.5,
            top: 108.5,
            step: 1.0,
        },
        offsets: vec![0.0, 1.0],
        ground: vec![ground; 2],
        values: elevations.iter().flat_map(|z| [value(z), 1.0]).collect(),
        elevations,
    }
}

#[test]
fn a_cut_is_read_at_a_height_above_the_ground() {
    let c = cut(Some(100.0));
    // Between 0.5 m (1.25) and 1.5 m (3.25): more than 1 + 1² = 2.
    assert!((at_height(&c, 1.0).unwrap() - 2.25).abs() < 1e-12);
    // Under the first point above the ground: that point's.
    assert!((at_height(&c, 0.2).unwrap() - 1.25).abs() < 1e-12);
    assert_eq!(at_height(&cut(None), 1.0), None);
}

#[test]
fn a_cut_says_from_where_up_it_is_over() {
    let c = cut(Some(100.0));
    assert!((over_from(&c, 2.25).unwrap() - 1.0).abs() < 1e-12);
    // Over at the first point above the ground: from the ground.
    assert_eq!(over_from(&c, 1.0), Some(0.0));
    assert_eq!(over_from(&c, 1000.0), None);
}

/// Places with these values against a limit of 5.
fn judged(values: &[f64], volumes: usize) -> Judged {
    let mut j = begin(5.0, "kV/m", 1.0, &[], volumes);
    for (k, v) in values.iter().enumerate() {
        j.profile(k, "T1", &format!("T{}", k + 2), 10.0, *v);
    }
    j
}

#[test]
fn what_is_over_is_counted_and_exactly_at_the_limit_holds() {
    let j = judged(&[4.0, 7.363, 5.0], 0);
    assert_eq!(j.counted(), "1 of 3 places over the limit of 5 kV/m");
    let by = j.over(Kind::Profile, 1).unwrap();
    assert_eq!(by, "over the limit by 2.363 kV/m");
    assert_eq!(j.over(Kind::Profile, 2), None);
    assert_eq!(j.found().0, Found::Failing);
    let j = judged(&[4.0, 5.0], 0);
    assert_eq!(j.counted(), "All 2 places within the limit of 5 kV/m");
    assert_eq!(judged(&[f64::NAN], 0).all_over().len(), 1);
}

#[test]
fn only_what_is_not_checked_takes_the_green_away() {
    let verdict = |j: &Judged, own: &[&str]| {
        let own: Vec<String> = own.iter().map(|n| (*n).to_owned()).collect();
        let mut all = j.notes(&own);
        all.extend(own);
        j.verdict(&all).0
    };
    let holds = judged(&[4.0], 0);
    assert_eq!(verdict(&holds, &[]), Judgement::Holds);
    let missing = "NOT ON THE SAFE SIDE: wires are missing from the field: section S1";
    assert_eq!(verdict(&holds, &[missing]), Judgement::NotAllChecked);
    let failed = "NOT COMPUTED (the other outputs kept): 1 cut(s): no plane";
    assert_eq!(verdict(&holds, &[failed]), Judgement::NotAllChecked);
    assert_eq!(verdict(&judged(&[], 1), &[]), Judgement::NotAllChecked);
    assert_eq!(verdict(&judged(&[6.0], 0), &[missing]), Judgement::Over);
}

#[test]
fn the_worst_are_named_and_the_rest_counted() {
    let values: Vec<f64> = (0..13).map(|k| 6.0 + f64::from(k)).collect();
    let notes = judged(&values, 0).notes(&[]);
    assert!(notes[0].starts_with(OVER), "{}", notes[0]);
    assert!(notes[0].contains("T1–T14 at 10 m 18.000 kV/m"));
    assert!(notes[0].ends_with("and 3 more, red in the results"));
    assert_eq!(notes.len(), 2, "{notes:?}");
}
