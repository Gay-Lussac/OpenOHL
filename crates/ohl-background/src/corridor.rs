// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the full detail of a background is laid around: a line in plan —
//! its alignments, and where structures stand beside none of them, the
//! spans between these structures.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::height::{Segment, rect_segment, segments};

/// A structure farther than this from every alignment is not on one, m.
/// (Between a structure's own offset, some metres, and the half corridor.)
pub const BESIDE: f64 = 50.0;

/// Structures without spans follow one another up to this distance, m.
const NEXT: f64 = 2_000.0;

/// A line in plan.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Corridor {
    /// Polylines (x, y); one of a single place counts too.
    pub lines: Vec<Vec<[f64; 2]>>,
    /// Structures no alignment runs by, all in `lines` too.
    pub beside: usize,
}

impl Corridor {
    /// Of a line's (model's) `alignments`, `structures` in their order and
    /// `spans` between structures (their places; one given twice counts
    /// once).
    pub fn of(alignments: Vec<Vec<[f64; 2]>>, structures: &[[f64; 2]], spans: &[Segment]) -> Self {
        let mut lines = alignments;
        lines.retain(|l| !l.is_empty());
        let by = Pieces::new(segments(&lines), BESIDE);
        let mark = |p: [f64; 2]| p.map(f64::to_bits);
        let mut beside: HashSet<[u64; 2]> = HashSet::new();
        let mut out = Vec::new();
        for s in structures {
            if by.near((*s, *s), BESIDE).is_empty() {
                beside.insert(mark(*s));
                out.push(*s);
            }
        }
        // Their spans, also those to a structure on an alignment.
        let mut seen = HashSet::new();
        let mut hung = HashSet::new();
        for (a, b) in spans {
            let (m, n) = (mark(*a), mark(*b));
            if !beside.contains(&m) && !beside.contains(&n) {
                continue;
            }
            hung.extend([m, n]);
            if seen.insert((m.min(n), m.max(n))) {
                lines.push(vec![*a, *b]);
            }
        }
        // Those no span reaches: one after the other.
        let mut run: Vec<[f64; 2]> = Vec::new();
        for s in out.iter().filter(|s| !hung.contains(&mark(**s))) {
            if run
                .last()
                .is_some_and(|l| (l[0] - s[0]).hypot(l[1] - s[1]) > NEXT)
            {
                lines.push(std::mem::take(&mut run));
            }
            run.push(*s);
        }
        if !run.is_empty() {
            lines.push(run);
        }
        Self {
            lines,
            beside: out.len(),
        }
    }

    /// [`Corridor::of`] with the structures by name and, for each section of
    /// wire, the structures it hangs on, in order.
    pub fn along(
        alignments: Vec<Vec<[f64; 2]>>,
        structures: &[(&str, [f64; 2])],
        sections: impl IntoIterator<Item = impl IntoIterator<Item = impl AsRef<str>>>,
    ) -> Self {
        let places: HashMap<&str, [f64; 2]> = structures.iter().copied().collect();
        let mut spans = Vec::new();
        for s in sections {
            let at = s.into_iter().map(|id| places.get(id.as_ref()).copied());
            let at: Vec<_> = at.collect();
            spans.extend(at.windows(2).filter_map(|w| Some((w[0]?, w[1]?))));
        }
        let all: Vec<[f64; 2]> = structures.iter().map(|s| s.1).collect();
        Self::of(alignments, &all, &spans)
    }

    /// Another line's beside this one.
    pub fn join(&mut self, other: Self) {
        self.lines.extend(other.lines);
        self.beside += other.beside;
    }

    /// This one's words about [`Corridor::beside`]; none when there are none.
    pub fn note(&self) -> Option<String> {
        (self.beside > 0).then(|| {
            format!(
                "{} structures have no alignment within {BESIDE} m: the full detail follows their \
                 spans",
                self.beside
            )
        })
    }
}

/// The lines' pieces by place.
#[derive(Debug, Clone)]
pub struct Pieces {
    all: Vec<Segment>,
    cell: f64,
    cells: HashMap<[i64; 2], Vec<u32>>,
}

impl Pieces {
    /// Those of `lines`, to be looked for within about `reach` m.
    pub fn along(lines: &[Vec<[f64; 2]>], reach: f64) -> Self {
        Self::new(segments(lines), reach)
    }

    pub(crate) fn new(all: Vec<Segment>, reach: f64) -> Self {
        let cell = if reach.is_finite() {
            reach.max(1000.0)
        } else {
            1e9
        };
        let mut cells: HashMap<[i64; 2], Vec<u32>> = HashMap::new();
        for (i, s) in all.iter().enumerate() {
            let c = |k: usize, far: bool| {
                let (a, b) = (s.0[k], s.1[k]);
                ((if far { a.max(b) } else { a.min(b) }) / cell).floor() as i64
            };
            for x in c(0, false)..=c(0, true) {
                for y in c(1, false)..=c(1, true) {
                    cells.entry([x, y]).or_default().push(i as u32);
                }
            }
        }
        Self { all, cell, cells }
    }

    /// Whether one comes within `reach` of the rectangle `r` (lowest and
    /// highest x and y).
    pub fn reaches(&self, r: ([f64; 2], [f64; 2]), reach: f64) -> bool {
        // Wider than the cells there are: each piece looked at once.
        let across = |k: usize| (r.1[k] - r.0[k] + 2.0 * reach) / self.cell + 2.0;
        if across(0) * across(1) < self.cells.len() as f64 {
            return !self.near(r, reach).is_empty();
        }
        (self.all.iter()).any(|s| rect_segment(r.0, r.1, s.0, s.1) <= reach)
    }

    /// Those within `reach` of `r`.
    pub(crate) fn near(&self, r: ([f64; 2], [f64; 2]), reach: f64) -> Vec<Segment> {
        let c = |v: f64| (v / self.cell).floor() as i64;
        let mut hits: BTreeSet<u32> = BTreeSet::new();
        for x in c(r.0[0] - reach)..=c(r.1[0] + reach) {
            for y in c(r.0[1] - reach)..=c(r.1[1] + reach) {
                hits.extend(self.cells.get(&[x, y]).into_iter().flatten());
            }
        }
        hits.into_iter()
            .map(|i| self.all[i as usize])
            .filter(|s| rect_segment(r.0, r.1, s.0, s.1) <= reach)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_route_without_an_alignment_gets_its_corridor() {
        // One model, two routes: the first with an alignment, its
        // structures a few metres off it; the second, 3 km north, without.
        let first = vec![[0.0, 0.0], [1000.0, 0.0]];
        let towers = [[0.0, 4.0], [500.0, -3.0], [1000.0, 0.0]];
        let other = [[0.0, 3000.0], [900.0, 3000.0], [1800.0, 3100.0]];
        let all: Vec<[f64; 2]> = towers.iter().chain(&other).copied().collect();
        // Every phase gives its span; the last one ties the routes.
        let spans = [
            (towers[0], towers[1]),
            (other[0], other[1]),
            (other[1], other[0]),
            (other[1], other[2]),
            (towers[2], other[1]),
        ];
        let c = Corridor::of(vec![first.clone(), vec![]], &all, &spans);
        assert_eq!(c.beside, 3);
        let want = [
            first.clone(),
            vec![other[0], other[1]],
            vec![other[1], other[2]],
            vec![towers[2], other[1]],
        ];
        assert_eq!(c.lines, want);
        assert!(c.note().unwrap().starts_with("3 structures"));
        // The same by name; a name nobody has makes no span.
        let names = ["a", "b", "c", "d", "e", "f"];
        let named: Vec<_> = names.into_iter().zip(all.iter().copied()).collect();
        let sections = [
            vec!["a", "b"],
            vec!["d", "e", "f"],
            vec!["c", "e", "?", "f"],
        ];
        let same = Corridor::along(vec![first.clone()], &named, sections);
        assert_eq!(same, c);
        // Without spans: one after the other, a far one by itself.
        let far = [90_000.0, 0.0];
        let c = Corridor::of(vec![first.clone()], &[other[0], other[1], far], &[]);
        assert_eq!(c.lines, [first.clone(), other[..2].to_vec(), vec![far]]);
        // All on the alignment: only that, and nothing to say.
        let c = Corridor::of(vec![first.clone()], &towers, &spans[..1]);
        assert_eq!((c.lines.clone(), c.note()), (vec![first], None));
        assert_eq!(Corridor::of(vec![], &[], &[]), Corridor::default());
    }

    #[test]
    fn a_rectangle_is_reached_whatever_its_size() {
        // Forty lines a kilometre apart.
        let lines: Vec<_> = (0..40)
            .map(|k| vec![[0.0, 1000.0 * f64::from(k)]; 2])
            .collect();
        let p = Pieces::along(&lines, 500.0);
        let at = |x: f64, w: f64| p.reaches(([x, 9_990.0], [x + w, 10_010.0]), 500.0);
        assert!(at(499.0, 1.0) && !at(501.0, 1.0));
        assert!(at(499.0, 1e6) && !at(501.0, 1e6));
        assert!(!Pieces::along(&[], 500.0).reaches(([0.0; 2], [1.0; 2]), 1e300));
    }
}
