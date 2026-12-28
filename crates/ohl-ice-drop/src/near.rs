// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! How near a moving wire comes to something that stands still.
//!
//! The wire is looked at every few time steps. Between two looks each of
//! its bars moves by at most `p`, the longer way of its two ends (as
//! straight as the short time makes it); with the distances `d1` and `d2`
//! at the two looks it was therefore never nearer than `(d1 + d2 - p) / 2`,
//! and that is what is kept.
//!
//! A bar is measured only where it can be the nearest: its last distance
//! less the way it has gone since is a floor that costs next to nothing.

use crate::chain::{V3, norm, sub};

/// The distance of a straight bar, given by its two ends, from something
/// that stands still, m, with the nearest place on the bar and on it.
pub type Distance<'a> = dyn Fn(V3, V3) -> (f64, [V3; 2]) + Sync + 'a;

/// Something that stands still beside a span.
pub struct Beside<'a> {
    /// The span whose distance is asked, from 0.
    pub span: usize,
    /// Its distance from a bar.
    pub distance: &'a Distance<'a>,
}

/// The nearest a span came to something.
#[derive(Debug, Clone, PartialEq)]
pub struct Nearest {
    /// The distance, m, axis to axis: less what the wire can move between
    /// two looks.
    pub distance: f64,
    /// When, s after the drop (0: as it was).
    pub time: f64,
    /// The place on the span, and on what stands still.
    pub places: [V3; 2],
    /// The share of the span's wire where it is.
    pub at: f64,
    /// The wire of the span then.
    pub shape: Vec<V3>,
}

/// One bar as last measured.
#[derive(Clone, Copy)]
struct Bar {
    ends: [V3; 2],
    distance: f64,
    /// The distance cannot be less than this now.
    floor: f64,
}

struct Pair<'a> {
    nodes: &'a [usize],
    distance: &'a Distance<'a>,
    bars: Vec<Bar>,
    nearest: Nearest,
}

/// Watches the nodes of a chain while it moves.
pub(crate) struct Watch<'a> {
    pairs: Vec<Pair<'a>>,
    marks: &'a [f64],
    /// Where the nodes were at the last look, and when.
    before: Vec<V3>,
    then: f64,
    /// How far each has moved since.
    moved: Vec<f64>,
    /// What was nearest up to each mark passed.
    kept: Vec<Vec<Nearest>>,
}

impl<'a> Watch<'a> {
    /// `beside` what the groups of nodes `spans` move, from `start`, up to
    /// each of `marks` (s, rising).
    pub(crate) fn new(
        beside: &'a [Beside<'a>],
        spans: &'a [Vec<usize>],
        start: &[V3],
        marks: &'a [f64],
    ) -> Self {
        let pairs = beside
            .iter()
            .map(|b| {
                let nodes = &spans[b.span];
                let mut nearest = Nearest {
                    distance: f64::INFINITY,
                    time: 0.0,
                    places: [[0.0; 3]; 2],
                    at: 0.0,
                    shape: nodes.iter().map(|&n| start[n]).collect(),
                };
                let bars = nodes
                    .windows(2)
                    .enumerate()
                    .map(|(i, n)| {
                        let ends = [start[n[0]], start[n[1]]];
                        let (distance, places) = (b.distance)(ends[0], ends[1]);
                        if distance < nearest.distance {
                            nearest.distance = distance;
                            nearest.places = places;
                            nearest.at = share(i, nodes.len(), ends, places[0]);
                        }
                        Bar {
                            ends,
                            distance,
                            floor: distance,
                        }
                    })
                    .collect();
                Pair {
                    nodes,
                    distance: b.distance,
                    bars,
                    nearest,
                }
            })
            .collect();
        Self {
            pairs,
            marks,
            before: start.to_vec(),
            then: 0.0,
            moved: vec![0.0; start.len()],
            kept: Vec::with_capacity(marks.len()),
        }
    }

    /// The nodes are at `at` now, `time` s after the drop.
    pub(crate) fn look(&mut self, time: f64, at: &[V3]) {
        if self.pairs.is_empty() {
            return;
        }
        for ((moved, before), at) in self.moved.iter_mut().zip(&self.before).zip(at) {
            *moved = norm(sub(*at, *before));
        }
        for p in &mut self.pairs {
            // Nearest now (true) or at the last look: its shape is kept.
            let mut nearer = None;
            for (i, (bar, n)) in p.bars.iter_mut().zip(p.nodes.windows(2)).enumerate() {
                let way = self.moved[n[0]].max(self.moved[n[1]]);
                bar.floor -= way;
                if bar.floor - way >= p.nearest.distance {
                    continue;
                }
                let ends = [at[n[0]], at[n[1]]];
                let gone = |ends: &[V3; 2]| {
                    norm(sub(ends[0], bar.ends[0])).max(norm(sub(ends[1], bar.ends[1])))
                };
                bar.floor = bar.distance - gone(&ends);
                if bar.floor - way >= p.nearest.distance {
                    continue;
                }
                let (now, places) = (p.distance)(ends[0], ends[1]);
                *bar = Bar {
                    ends,
                    distance: now,
                    floor: now,
                };
                if now - way >= p.nearest.distance {
                    continue;
                }
                let old = [self.before[n[0]], self.before[n[1]]];
                let (was, old_places) = (p.distance)(old[0], old[1]);
                let distance = ((was + now - way) / 2.0).max(0.0);
                if distance < p.nearest.distance {
                    let (time, ends, places) = if now <= was {
                        (time, ends, places)
                    } else {
                        (self.then, old, old_places)
                    };
                    p.nearest.distance = distance;
                    p.nearest.time = time;
                    p.nearest.places = places;
                    p.nearest.at = share(i, p.nodes.len(), ends, places[0]);
                    nearer = Some(now <= was);
                }
            }
            if let Some(is_now) = nearer {
                let nodes = if is_now { at } else { &self.before };
                let shape = p.nearest.shape.iter_mut();
                for (kept, &n) in shape.zip(p.nodes) {
                    *kept = nodes[n];
                }
            }
        }
        self.before.copy_from_slice(at);
        self.then = time;
        while self.marks.get(self.kept.len()).is_some_and(|m| time >= *m) {
            self.keep();
        }
    }

    fn keep(&mut self) {
        self.kept
            .push(self.pairs.iter().map(|p| p.nearest.clone()).collect());
    }

    /// The nearest up to each mark, in the order of what stands still.
    pub(crate) fn done(mut self) -> Vec<Vec<Nearest>> {
        while self.kept.len() < self.marks.len() {
            self.keep();
        }
        self.kept
    }
}

/// The share of a span of `nodes` nodes at `place` on its bar `i`.
fn share(i: usize, nodes: usize, ends: [V3; 2], place: V3) -> f64 {
    let long = norm(sub(ends[1], ends[0]));
    let on = if long > 0.0 {
        (norm(sub(place, ends[0])) / long).min(1.0)
    } else {
        0.0
    };
    (i as f64 + on) / (nodes - 1) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The distance from a point.
    fn point(p: V3) -> impl Fn(V3, V3) -> (f64, [V3; 2]) + Sync {
        move |a, b| {
            let (d, q) = (sub(b, a), sub(p, a));
            let t = (crate::chain::dot(q, d) / crate::chain::dot(d, d)).clamp(0.0, 1.0);
            let on = [a[0] + t * d[0], a[1] + t * d[1], a[2] + t * d[2]];
            (norm(sub(p, on)), [on, p])
        }
    }

    /// A bar that jumps past a point between two looks: what is kept is
    /// never above the least distance it had, by hand (it passes at 1 m),
    /// nor below it by more than half its way; the marks keep what came
    /// before them.
    #[test]
    fn it_is_never_nearer_than_said() {
        let post = point([0.5, 1.0, 3.0]);
        let beside = [Beside {
            span: 0,
            distance: &post,
        }];
        let spans = [vec![0, 1, 2]];
        // Two bars along x, rising 1 m a look.
        let at = |z: f64| vec![[0.0, 0.0, z], [1.0, 0.0, z], [2.0, 0.0, z]];
        for offset in [0.0, 0.3, 0.5, 0.9] {
            let start = at(-offset);
            let marks = [1.0, 7.0];
            let mut w = Watch::new(&beside, &spans, &start, &marks);
            for k in 1..=7 {
                w.look(k as f64, &at(k as f64 - offset));
            }
            let kept = w.done();
            let last = &kept[1][0];
            assert!(last.distance <= 1.0 && last.distance >= 0.5, "{last:?}");
            assert!((last.time - 3.0 - offset).abs() <= 0.5 + 1e-9, "{last:?}");
            assert!((last.at - 0.25).abs() < 1e-9, "{last:?}");
            // The shape is the wire's at that moment: the place lies on it.
            assert_eq!(last.shape, at(last.time - offset), "{last:?}");
            assert_eq!(last.places[0][2], last.shape[0][2], "{last:?}");
            // Up to the first mark it was 2 m below at the least.
            assert!(kept[0][0].distance > 1.5, "{:?}", kept[0][0]);
        }
    }

    /// The floor leaves out no bar: the same as measuring every bar at
    /// every look.
    #[test]
    fn a_bar_left_out_was_never_the_nearest() {
        let wire = point([7.3, 0.4, 1.2]);
        let calls = std::sync::atomic::AtomicUsize::new(0);
        let counted = |a: V3, b: V3| {
            calls.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            wire(a, b)
        };
        let beside = [Beside {
            span: 0,
            distance: &counted,
        }];
        let spans = [(0..=20).collect::<Vec<_>>()];
        let at = |t: f64| -> Vec<V3> {
            (0..=20)
                .map(|i| {
                    let x = 0.5 * i as f64;
                    let z = (x / 10.0 * 3.1).sin() * (3.0 * t).sin() + 0.3 * (x + 9.0 * t).sin();
                    [x, 0.2 * (5.0 * t).cos(), z]
                })
                .collect()
        };
        let start = at(0.0);
        let marks = [10.0];
        let mut w = Watch::new(&beside, &spans, &start, &marks);
        let mut by_hand = f64::INFINITY;
        let mut before = start.clone();
        for k in 1..=1000 {
            let now = at(0.01 * k as f64);
            w.look(0.01 * k as f64, &now);
            for i in 0..20 {
                let way = norm(sub(now[i], before[i])).max(norm(sub(now[i + 1], before[i + 1])));
                let (a, b) = (wire(before[i], before[i + 1]).0, wire(now[i], now[i + 1]).0);
                by_hand = by_hand.min(((a + b - way) / 2.0).max(0.0));
            }
            before = now;
        }
        let kept = w.done();
        assert_eq!(kept[0][0].distance.to_bits(), by_hand.to_bits());
        let all = 2 * 20 * 1000;
        let done = calls.load(std::sync::atomic::Ordering::Relaxed);
        println!("{done} of {all}");
        assert!(done < all / 4, "{done} of {all}");
    }
}
