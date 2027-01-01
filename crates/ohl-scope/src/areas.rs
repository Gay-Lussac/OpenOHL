// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The areas around a working set (2026-12-31): a box for what stands in
//! each square of the ground instead of one around all of it, so that routes
//! spread over a country do not take in everything between them.
//!
//! The squares are the same for whoever asks ([`SIDE`], from the origin): what
//! a check asks for around some sections lies in what was taken around them
//! and others, each grown by as much or more ([`covered`]).

use std::collections::{BTreeMap, HashMap};

use ohl_core::grid::Bounds;
use ohl_line::{Line, Section};

/// The side of a square, m: several times what a box is grown by, so that
/// the boxes of neighbouring squares share little.
pub const SIDE: f64 = 5_000.0;

/// The boxes of the things standing in each square, by their middle.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Areas {
    boxes: BTreeMap<(i64, i64), Bounds>,
}

fn square(b: &Bounds) -> (i64, i64) {
    let c = b.centre().map(|v| (v / SIDE).floor() as i64);
    (c[0], c[1])
}

fn size(b: &Bounds) -> f64 {
    (b.max[0] - b.min[0]) * (b.max[1] - b.min[1])
}

impl Areas {
    /// Takes in what `of` bounds, by where it is, with `reaching` (its wires,
    /// solved).
    pub fn take(&mut self, of: &Bounds, reaching: Option<&Bounds>) {
        let b = reaching.map_or(*of, |r| r.union(of));
        let at = self.boxes.entry(square(of)).or_insert(b);
        *at = at.union(&b);
    }

    /// Of sections and structures of `line`: each section by the bounds of
    /// its structures' positions.
    ///
    /// Expected cost: one pass over the line's structures, a look-up for each
    /// point of the sections.
    pub fn of<'a>(
        line: &Line,
        sections: impl IntoIterator<Item = &'a Section>,
        structures: impl IntoIterator<Item = &'a [f64; 3]>,
    ) -> Self {
        let mut out = Self::default();
        let placed: HashMap<&str, &[f64; 3]> = (line.structures.iter())
            .map(|s| (s.id.as_str(), &s.position))
            .collect();
        for s in sections {
            let at = (s.points.iter()).filter_map(|p| placed.get(p.structure.as_str()).copied());
            if let Some(b) = Bounds::of_points(at) {
                out.take(&b, None);
            }
        }
        for p in structures {
            if let Some(b) = Bounds::of_points([p]) {
                out.take(&b, None);
            }
        }
        out
    }

    /// The boxes, each grown by `margin` m.
    pub fn grown(&self, margin: f64) -> Vec<Bounds> {
        self.boxes.values().map(|b| b.grown(margin)).collect()
    }

    /// As [`Self::grown`], or one box around all where that is no larger
    /// than they are together.
    pub fn grown_or_one(&self, margin: f64) -> Vec<Bounds> {
        let boxes = self.grown(margin);
        match boxes.iter().copied().reduce(|a, b| a.union(&b)) {
            Some(all) if size(&all) <= boxes.iter().map(size).sum() => vec![all],
            _ => boxes,
        }
    }
}

/// Whether `b` lies in `boxes` together.
pub fn covered(b: &Bounds, boxes: &[Bounds]) -> bool {
    if boxes.iter().any(|x| x.contains(b)) {
        return true;
    }
    // What the first that takes a piece of it leaves, by those after it.
    let overlaps = |x: &Bounds| (0..2).all(|k| x.min[k].max(b.min[k]) < x.max[k].min(b.max[k]));
    let Some(k) = boxes.iter().position(overlaps) else {
        return false;
    };
    let (x, rest) = (&boxes[k], &boxes[k + 1..]);
    let (low, high) = (x.min[0].max(b.min[0]), x.max[0].min(b.max[0]));
    let left = [
        (b.min[0] < low).then(|| Bounds::new(b.min, [low, b.max[1]])),
        (high < b.max[0]).then(|| Bounds::new([high, b.min[1]], b.max)),
        (b.min[1] < x.min[1]).then(|| Bounds::new([low, b.min[1]], [high, x.min[1]])),
        (x.max[1] < b.max[1]).then(|| Bounds::new([low, x.max[1]], [high, b.max[1]])),
    ];
    left.iter().flatten().all(|p| covered(p, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(x0: f64, y0: f64, x1: f64, y1: f64) -> Bounds {
        Bounds::new([x0, y0], [x1, y1])
    }

    /// A box in several together, and one with a corner outside of them.
    #[test]
    fn a_box_in_several() {
        let of = [
            b(0.0, 0.0, 6.0, 6.0),
            b(4.0, 0.0, 10.0, 6.0),
            b(0.0, 5.0, 5.0, 9.0),
        ];
        assert!(covered(&b(1.0, 1.0, 9.0, 5.0), &of));
        assert!(covered(&b(1.0, 1.0, 4.0, 9.0), &of));
        assert!(covered(&b(0.0, 0.0, 10.0, 6.0), &of));
        assert!(!covered(&b(1.0, 1.0, 6.0, 7.0), &of));
        assert!(!covered(&b(1.0, 1.0, 11.0, 5.0), &of));
        assert!(!covered(&b(20.0, 1.0, 21.0, 5.0), &of));
        assert!(!covered(&b(0.0, 0.0, 1.0, 1.0), &[]));
    }

    /// Routes far apart: a box each; what is asked for around some of them
    /// lies in what was taken around all. Near each other: one.
    #[test]
    fn far_apart_and_near() {
        let places = [
            [100.0, 100.0],
            [900.0, 700.0],
            [80_000.0, 200.0],
            [81_000.0, 60_000.0],
        ];
        let mut all = Areas::default();
        for p in &places {
            all.take(&Bounds::new(*p, [p[0] + 300.0, p[1] + 50.0]), None);
        }
        let taken = all.grown_or_one(700.0);
        assert_eq!(taken.len(), 3);
        for p in &places {
            let mut one = Areas::default();
            one.take(&Bounds::new(*p, [p[0] + 300.0, p[1] + 50.0]), None);
            for asked in one.grown(600.0) {
                assert!(covered(&asked, &taken));
            }
        }
        let mut near = Areas::default();
        near.take(&b(4_800.0, 0.0, 4_900.0, 10.0), None);
        near.take(&b(5_100.0, 0.0, 5_200.0, 10.0), None);
        assert_eq!(near.grown(700.0).len(), 2);
        assert_eq!(near.grown_or_one(700.0).len(), 1);
    }
}
