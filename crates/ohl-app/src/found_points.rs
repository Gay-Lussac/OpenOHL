// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The points the vegetation check found, held small** (2026-12-27: some
//! 500 bytes each before, 5.4 million of them 2.7 GB): once, for the
//! results, the work sites, the reports and the views together
//! ([`FoundPoints`], [`ohl_clearance::found`]), each read when it is
//! needed. A finding of the work sites is the numbers of its points
//! ([`Paired`]).

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use ohl_clearance::found::{FoundList, Steps};
use ohl_clearance::vegetation::Found;
use ohl_clearance::work_sites::{Finding, Findings};

/// A point found: where, and its case and position
/// ([`crate::vegetation::Report::labels`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoundPoint {
    /// The point (a danger tree: its top).
    pub point: [f64; 3],
    /// A danger tree's base: straight below its top.
    pub base: Option<[f64; 3]>,
    /// Its case and position.
    pub label: u32,
    /// The span it was found against ([`crate::vegetation::Report::places`]).
    pub place: u32,
    /// Its class.
    pub class: u8,
    /// Its margin of this kind, m (below 0; not a number: a run saved
    /// before 2026-12-25).
    pub margin: f64,
}

/// The grow-in points or the danger trees of a run, in their order.
#[derive(Clone, Default)]
pub struct FoundPoints {
    /// The labels in the places of the positions.
    list: FoundList,
}

impl FoundPoints {
    /// None yet; their coordinates are thought to lie on `steps`.
    pub fn new(steps: Steps) -> Self {
        Self {
            list: FoundList::new(steps),
        }
    }

    /// Takes a point: a danger tree where it has a base.
    pub fn push(&mut self, p: FoundPoint) {
        let falls = p.base.is_some();
        let label = (p.label != u32::MAX).then_some(p.label as usize);
        self.list.push(
            p.place,
            Found {
                point: p.point,
                class: p.class,
                grow_margin: (!falls).then_some(p.margin),
                fall_margin: falls.then_some(p.margin),
                grows: !falls,
                falls,
                position: label.filter(|_| !falls),
                fall_position: label.filter(|_| falls),
                base: p.base,
            },
        );
    }

    /// No more are put in.
    pub fn close(mut self) -> Self {
        self.list.close();
        self
    }

    /// How many.
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// None at all.
    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The `i`th.
    pub fn get(&self, i: usize) -> FoundPoint {
        let (place, f) = self.list.get(i);
        let label = if f.falls { f.fall_position } else { f.position };
        FoundPoint {
            point: f.point,
            base: f.base,
            label: label.map_or(u32::MAX, |k| k as u32),
            place,
            class: f.class,
            margin: f.fall_margin.or(f.grow_margin).unwrap_or(f64::NAN),
        }
    }

    /// Every one.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = FoundPoint> + '_ {
        (0..self.len()).map(|i| self.get(i))
    }

    /// Where the `i`th is (a danger tree: its top).
    pub fn point(&self, i: usize) -> [f64; 3] {
        self.list.point(i)
    }

    /// Where every one is.
    pub fn points(&self) -> impl ExactSizeIterator<Item = [f64; 3]> + '_ {
        (0..self.len()).map(|i| self.point(i))
    }

    /// Each danger tree's top and base.
    pub fn trees(&self) -> impl ExactSizeIterator<Item = ([f64; 3], [f64; 3])> + '_ {
        self.iter().map(|p| (p.point, p.base.unwrap_or(p.point)))
    }

    /// `f` of where each is, in their order, worked out on every core.
    pub fn each_point<U: Send>(&self, f: impl Fn([f64; 3]) -> U + Sync) -> Vec<U> {
        const PART: usize = 4096;
        let parts: Vec<Range<usize>> = (0..self.len().div_ceil(PART))
            .map(|k| k * PART..((k + 1) * PART).min(self.len()))
            .collect();
        ohl_core::parallel::each_part(&parts, |part| {
            part.clone().map(|i| f(self.point(i))).collect::<Vec<U>>()
        })
        .into_iter()
        .flatten()
        .collect()
    }

    /// Their numbers by the spans they were found against, the spans in the
    /// order they come.
    fn by_place(&self) -> Vec<(u32, Vec<Range<usize>>)> {
        let mut out: Vec<(u32, Vec<Range<usize>>)> = Vec::new();
        let mut of: HashMap<u32, usize> = HashMap::new();
        let mut run: Option<(u32, usize)> = None;
        for i in 0..=self.len() {
            let place = (i < self.len()).then(|| self.list.span(i));
            if run.map(|r| r.0) == place {
                continue;
            }
            if let Some((p, from)) = run {
                let k = *of.entry(p).or_insert_with(|| {
                    out.push((p, Vec::new()));
                    out.len() - 1
                });
                out[k].1.push(from..i);
            }
            run = place.map(|p| (p, i));
        }
        out
    }
}

impl FromIterator<FoundPoint> for FoundPoints {
    fn from_iter<I: IntoIterator<Item = FoundPoint>>(points: I) -> Self {
        let mut out = Self::default();
        points.into_iter().for_each(|p| out.push(p));
        out
    }
}

/// The same points in the same order.
impl PartialEq for FoundPoints {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len() && self.iter().eq(other.iter())
    }
}

impl std::fmt::Debug for FoundPoints {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

/// No danger tree.
const NONE: u32 = u32::MAX;

/// The findings of a run for the work sites: every grow-in point, with the
/// danger tree of the same place, class and span, then the danger trees
/// that do not grow in there. Eight bytes at most for each beside the
/// points.
#[derive(Clone)]
pub struct Paired {
    grow: Arc<FoundPoints>,
    fall: Arc<FoundPoints>,
    /// Per grow-in point the danger tree ([`NONE`]: it does not fall in).
    with: Vec<u32>,
    /// The other danger trees.
    alone: Vec<u32>,
}

impl Paired {
    /// The findings of `grow` and `fall`. Expected cost: some 0.1 µs a
    /// point.
    pub fn of(grow: Arc<FoundPoints>, fall: Arc<FoundPoints>) -> Self {
        let mut with = vec![NONE; grow.len()];
        let mut alone = Vec::new();
        let trees: HashMap<u32, Vec<Range<usize>>> = fall.by_place().into_iter().collect();
        let mut met = std::collections::HashSet::new();
        let key = |list: &FoundPoints, i: usize| {
            let f = list.list.get(i).1;
            (f.point.map(f64::to_bits), f.class)
        };
        // A span at a time: the grow-in points of a place and class not yet
        // met by a danger tree (a cloud can hold a point twice: the last
        // one first), each with the one before it.
        for (place, points) in grow.by_place() {
            met.insert(place);
            let Some(trees) = trees.get(&place) else {
                continue;
            };
            let mut open: HashMap<_, u32> = HashMap::new();
            let mut before: HashMap<u32, u32> = HashMap::new();
            for i in points.into_iter().flatten() {
                if let Some(b) = open.insert(key(&grow, i), i as u32) {
                    before.insert(i as u32, b);
                }
            }
            for i in trees.iter().cloned().flatten() {
                let k = key(&fall, i);
                match open.get(&k).copied() {
                    Some(g) => {
                        with[g as usize] = i as u32;
                        match before.get(&g) {
                            Some(b) => open.insert(k, *b),
                            None => open.remove(&k),
                        };
                    }
                    None => alone.push(i as u32),
                }
            }
        }
        for (_, trees) in trees.into_iter().filter(|(p, _)| !met.contains(p)) {
            alone.extend(trees.into_iter().flatten().map(|i| i as u32));
        }
        // In the danger trees' order.
        alone.sort_unstable();
        alone.shrink_to_fit();
        Self {
            grow,
            fall,
            with,
            alone,
        }
    }

    /// Every one, for the tests.
    #[cfg(test)]
    pub fn listed(&self) -> Vec<Finding> {
        (0..self.count()).map(|i| self.at(i)).collect()
    }
}

impl Findings for Paired {
    fn count(&self) -> usize {
        self.with.len() + self.alone.len()
    }

    fn at(&self, i: usize) -> Finding {
        let tree = |k: u32| self.fall.get(k as usize);
        let of = |p: FoundPoint, grow: Option<f64>, fall: Option<f64>| Finding {
            point: p.point,
            class: p.class,
            span: p.place,
            grow,
            fall,
        };
        match self.with.get(i) {
            Some(&k) => {
                let p = self.grow.get(i);
                of(p, Some(p.margin), (k != NONE).then(|| tree(k).margin))
            }
            None => {
                let p = tree(self.alone[i - self.with.len()]);
                of(p, None, Some(p.margin))
            }
        }
    }
}

#[cfg(test)]
#[path = "found_points_tests.rs"]
mod tests;
