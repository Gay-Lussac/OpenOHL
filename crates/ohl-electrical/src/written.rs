// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! How the CSV files of the fields write a value beside its limit, and the
//! last column `status` (2027-01-01): what [`crate::limit`] compares, in the
//! words of the other checks' files ([`ohl_clearance::written`]).
//!
//! **Never a pass** where the run left something out, where no ground was
//! known (it is taken straight then, the height above it a guess), and on
//! the rows of a cut: of a cut only the values at the run's height above the
//! ground are compared, between its rows. The rows around that height that
//! are over the limit where the value there is over are `fail`, every other
//! one is `not checked`.

use std::collections::HashSet;

use ohl_clearance::written::{NOT_CHECKED, status_at_most};
use ohl_document::limit::{cells, over};

use crate::field_views::CutValues;

/// In the note of a run whose ground is not the terrain's everywhere
/// (`cross_section::Asked`).
const STRAIGHT: &str = "the ground is taken straight between the structures' feet";

/// A run's limit for its CSV.
pub(crate) struct Written {
    limit: Option<f64>,
    /// Whether the run compared everything, over a ground it knew.
    all: bool,
}

impl Written {
    /// Of a run with this limit and these notes.
    pub(crate) fn new(limit: Option<f64>, notes: &[String]) -> Self {
        let guessed = |n: &String| crate::unsolved::is(n) || n.contains(STRAIGHT);
        Self {
            limit,
            all: ohl_clearance::not_checked::left_out(notes) == 0 && !notes.iter().any(guessed),
        }
    }

    /// The value, the limit and the margin.
    pub(crate) fn cells(&self, value: f64) -> [String; 3] {
        cells(value, self.limit, [5, 4, 4])
    }

    /// The status of a place compared, `height` above the ground.
    pub(crate) fn place(&self, value: f64, height: f64) -> &'static str {
        status_at_most(value, self.limit, self.all && !height.is_nan())
    }

    /// The status of each point of a cut (its index in the values) compared
    /// at `height` above the ground.
    pub(crate) fn cut(&self, v: &CutValues, height: f64) -> impl Fn(usize) -> &'static str + use<> {
        let over = (self.limit).map(|l| over_around(v, height, l));
        move |k| match &over {
            None => "",
            Some(o) if o.contains(&k) => "fail",
            Some(_) => NOT_CHECKED,
        }
    }
}

/// The points of a cut next to `height` above the ground, under and over it,
/// that are over `limit` where the value at that height is: empty where
/// [`crate::limit::at_height`] holds or no ground is known.
fn over_around(v: &CutValues, height: f64, limit: f64) -> HashSet<usize> {
    let nc = v.offsets.len();
    let mut out = HashSet::new();
    for (k, g) in v.ground.iter().enumerate() {
        let Some(g) = g else { continue };
        let above = |r: &usize| v.elevations[*r] - g >= 0.0;
        let Some(r1) = (0..v.elevations.len())
            .filter(above)
            .find(|r| v.elevations[*r] - g >= height)
        else {
            continue;
        };
        let at = |r: usize| (v.elevations[r] - g, v.values[r * nc + k]);
        let r0 = r1.checked_sub(1).filter(above);
        let (h1, v1) = at(r1);
        let value = match r0.map(at) {
            None => v1,
            Some((h0, v0)) => v0 + (v1 - v0) * (height - h0) / (h1 - h0),
        };
        if over(value, limit) {
            out.extend(
                (r0.into_iter().chain([r1]))
                    .map(|r| r * nc + k)
                    .filter(|p| over(v.values[*p], limit)),
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field_views::VerticalCut;
    use crate::limit::at_height;

    /// Two columns with a point every metre from 99.5 m up over a ground at
    /// 100 m: 1 and the square of the height in the first, 1 in the second.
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

    /// At 1 m the cut is 2.25: the row over it (1.5 m: 3.25) fails with a
    /// limit of 2, the row under it (0.5 m: 1.25) does not, nor do the rows
    /// beside the wires, which are not compared. As the run judges it.
    #[test]
    fn a_cut_fails_only_around_the_height_compared() {
        let none: [usize; 0] = [];
        let c = cut(Some(100.0));
        for (limit, want) in [
            (2.0, &[4][..]),
            (1.2, &[2, 4]),
            (2.25, &none),
            (50.0, &none),
        ] {
            let mut found: Vec<usize> = over_around(&c, 1.0, limit).into_iter().collect();
            found.sort_unstable();
            assert_eq!(found, want, "{limit}");
            let judged = at_height(&c, 1.0).is_some_and(|v| over(v, limit));
            assert_eq!(judged, !found.is_empty(), "{limit}");
        }
        let run = Written::new(Some(2.0), &[]);
        let said = run.cut(&c, 1.0);
        assert_eq!(
            [0, 2, 4, 18].map(said),
            ["not checked", "not checked", "fail", "not checked"]
        );
        // No ground: nothing is compared; no limit: nothing is said.
        let said = run.cut(&cut(None), 1.0);
        assert!((0..20).all(|k| said(k) == "not checked"));
        let said = Written::new(None, &[]).cut(&c, 1.0);
        assert!((0..20).all(|k| said(k).is_empty()));
    }

    #[test]
    fn a_place_never_passes_with_something_left_out_or_no_ground() {
        let note = |n: &str| [n.to_owned()];
        let whole = Written::new(Some(5.0), &note("soil resistivity: 100 \u{3a9}·m"));
        assert_eq!(whole.place(5.0, 1.0), "pass");
        assert_eq!(whole.place(5.000_01, 1.0), "fail");
        assert_eq!(whole.place(4.0, f64::NAN), "not all checked");
        for left in [
            "NOT ALL CHECKED: S1 span 1 lies at or below the ground",
            "NOT CHECKED: a part",
            crate::unsolved::MARK,
        ] {
            let run = Written::new(Some(5.0), &note(left));
            assert_eq!(run.place(4.0, 1.0), "not all checked", "{left}");
            assert_eq!(run.place(6.0, 1.0), "fail", "{left}");
        }
        assert_eq!(Written::new(None, &[]).place(4.0, 1.0), "");
    }

    /// The words looked for are those of the notes: no terrain, and one with
    /// a hole.
    #[test]
    fn a_ground_taken_straight_is_known_by_its_note() {
        use crate::cross_section::Asked;
        let hole = |x: f64, _: f64| (x > 0.0).then_some(0.0);
        let some = Asked::new(Some(&hole));
        let _ = (some.height(-1.0, 0.0), some.height(1.0, 0.0));
        for note in [Asked::new(None).straight("", ""), some.note("", "")] {
            let run = Written::new(Some(5.0), &[note.unwrap()]);
            assert_eq!(run.place(4.0, 1.0), "not all checked");
        }
    }
}
