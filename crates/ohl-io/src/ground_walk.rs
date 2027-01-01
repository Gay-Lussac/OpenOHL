// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The clearances to a ground larger than memory** (2027-01-01): every
//! LiDAR ground point along a long line makes a ground of some hundred
//! million points, some 300 bytes each while it is made at once. It is made in
//! pieces of 1 km instead ([`crate::ground_pieces`]), each when the wires
//! near it are checked, and let go again:
//!
//! - the spans are taken by the piece under the middle of each, from one end
//!   of the line to the nearest next ([`order`]); every position of a span's
//!   wires is checked there and then ([`check`]), so that a piece is seldom
//!   made twice;
//! - of the pieces made as many are kept as fit in the memory given
//!   ([`Walk::at`]), the farthest let go first, never one needed now. A piece
//!   made again is the same to the last bit;
//! - a piece that cannot be made is tried once; the spans near it are said as
//!   not checked with the reason.
//!
//! The results are those of the ground made at once, in the line's order.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::Duration;

use ohl_clearance::checks::GroundMax;
use ohl_clearance::grounded::{Box2, GroundRules};
use ohl_clearance::{Rule, Wire};
use ohl_core::budget::Budget;
use ohl_terrain::Terrain;
use ohl_terrain::pieces::{self, Key};

use crate::ground_count::Counts;

/// What the pieces kept may take together, bytes, where those needed now are
/// not more: on a line of 136 km with 24 million ground points every piece,
/// each made once; on one of 224 million each made 1.03 times (2026-12-31;
/// as OHL-Design keeps them).
pub const HELD: usize = 1_500_000_000;

/// Exit clause of the pieces near some spans: seven of them, each a second
/// per million points, take less than a minute.
const MOST: Duration = Duration::from_secs(600);

/// A ground in pieces as a walk along the line has it.
pub struct Walk {
    ground: Terrain,
    counts: Counts,
    most: usize,
    /// The pieces that could not be made, and why.
    failed: BTreeMap<Key, String>,
}

impl Walk {
    /// Over `ground`, made when asked about from the points counted in
    /// `counts`; its pieces kept up to `most` bytes ([`HELD`]).
    pub fn new(ground: &Terrain, counts: Counts, most: usize) -> Self {
        Self {
            // (None of its pieces: what is made here is let go here.)
            ground: ground.keeping(&|_| false).unwrap_or_else(|| ground.clone()),
            counts,
            most,
            failed: BTreeMap::new(),
        }
    }

    /// The ground as it is now.
    pub fn ground(&self) -> &Terrain {
        &self.ground
    }

    /// Has the ground near `boxes` at hand: the pieces there made, those
    /// farthest from `here` let go before where all together would take more
    /// than is kept. Where some have to be made, those near `next`, each after
    /// the other, are made with them as long as there is room: most places
    /// need one more piece, and a piece is made on one core.
    ///
    /// Whether anything was made (or tried): what the points were counted from
    /// may have changed.
    ///
    /// Expected cost: about a second per million points made, on every core.
    /// Exit clause: 10 minutes; the pieces not made by then are said
    /// ([`Walk::why_not`]).
    pub fn at(&mut self, here: Key, boxes: &[Box2], next: &[Vec<Box2>]) -> bool {
        let mut needed: BTreeSet<Key> = self.ground.keys_near(boxes).into_iter().collect();
        let untried = |keys: &mut dyn Iterator<Item = &Key>| -> Vec<Key> {
            keys.filter(|k| !self.failed.contains_key(*k))
                .copied()
                .collect()
        };
        let mut missing = self.ground.missing(&untried(&mut needed.iter()));
        if missing.is_empty() {
            return false;
        }
        let taken = |keys: &[Key]| keys.iter().map(|k| self.counts.bytes(*k)).sum::<usize>();
        let mut all = taken(&needed.iter().copied().collect::<Vec<_>>());
        for boxes in next {
            let keys = self.ground.keys_near(boxes);
            let more = untried(&mut keys.iter().filter(|k| !needed.contains(*k)));
            all += taken(&more);
            if all > self.most {
                break;
            }
            missing.extend(self.ground.missing(&more));
            needed.extend(more);
        }
        self.let_go(here, &needed, &missing);
        let since = std::time::Instant::now();
        let goes_on = || since.elapsed() < MOST;
        if self.ground.prepare(&missing, &goes_on).is_ok() {
            return true;
        }
        // (The first that failed stopped the others: each alone.)
        for key in self.ground.missing(&missing) {
            if let Err(why) = self.ground.prepare(&[key], &goes_on) {
                let late = since.elapsed() >= MOST;
                let why = match late {
                    true => format!("not made within {} minutes", MOST.as_secs() / 60),
                    false => why,
                };
                self.failed.insert(key, why);
            }
        }
        true
    }

    /// Lets the pieces farthest from `here` go, none of `needed`, until
    /// those kept and those `missing` fit.
    fn let_go(&mut self, here: Key, needed: &BTreeSet<Key>, missing: &[Key]) {
        let there = self.ground.pieces();
        let mut all: usize = there.iter().map(|p| p.bytes()).sum::<usize>()
            + missing.iter().map(|k| self.counts.bytes(*k)).sum::<usize>();
        let mut far: Vec<(Key, usize)> = (there.iter())
            .filter(|p| !needed.contains(&p.key))
            .map(|p| (p.key, p.bytes()))
            .collect();
        drop(there);
        far.sort_by_key(|(k, _)| (std::cmp::Reverse(apart(*k, here)), *k));
        let mut gone = BTreeSet::new();
        for (key, bytes) in far {
            if all <= self.most {
                break;
            }
            all -= bytes;
            gone.insert(key);
        }
        if !gone.is_empty()
            && let Some(kept) = self.ground.keeping(&|k| !gone.contains(&k))
        {
            self.ground = kept;
        }
    }

    /// Why not all the ground near `boxes` could be made (none: it could).
    pub fn why_not(&self, boxes: &[Box2]) -> Option<&str> {
        if self.failed.is_empty() {
            return None;
        }
        let near = self.ground.keys_near(boxes);
        near.iter()
            .find_map(|k| self.failed.get(k))
            .map(String::as_str)
    }
}

/// How far two pieces lie apart, squared, in their sides.
fn apart(a: Key, b: Key) -> i64 {
    (a.0 - b.0).pow(2) + (a.1 - b.1).pow(2)
}

/// `places` in the order of a walk: from the first of them, each time to the
/// nearest not taken yet.
///
/// Expected cost: the square of their number, some hundred for a long line.
pub fn order(places: &BTreeSet<Key>) -> Vec<Key> {
    let mut left = places.clone();
    let mut out: Vec<Key> = Vec::with_capacity(left.len());
    while let Some(next) = match out.last() {
        None => left.first().copied(),
        Some(here) => left.iter().copied().min_by_key(|k| (apart(*k, *here), *k)),
    } {
        left.remove(&next);
        out.push(next);
    }
    out
}

/// Boxes in plan around `chords`, `far` m beside them.
pub fn beside(chords: &[Vec<[f64; 2]>], far: f64) -> Vec<Box2> {
    let mut out = Vec::new();
    for (a, b) in chords.iter().flat_map(|c| c.iter().zip(c.iter().skip(1))) {
        // (In parts: the box of a long span across the map holds much that is
        // far from it.)
        let n = ((b[0] - a[0]).hypot(b[1] - a[1]) / 100.0).ceil().max(1.0);
        let at = |k: f64| [0, 1].map(|i| a[i] + (b[i] - a[i]) * k / n);
        out.extend((0..n as usize).map(|k| {
            let (p, q) = (at(k as f64), at(k as f64 + 1.0));
            (
                [0, 1].map(|i| p[i].min(q[i]) - far),
                [0, 1].map(|i| p[i].max(q[i]) + far),
            )
        }));
    }
    out
}

/// The piece under the middle of a span or jumper, by its wire in plan.
pub fn middle(points: &[[f64; 3]]) -> Key {
    match (points.first(), points.last()) {
        (Some(a), Some(b)) => pieces::key_of((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0),
        _ => (0, 0),
    }
}

/// A position of the wires and its rules to the ground.
pub struct Position<'a> {
    /// The rules `found` was made of ([`GroundRules::of`]).
    pub rules: &'a [Rule],
    /// And the wires.
    pub wires: &'a [Wire],
    /// What they find.
    pub found: &'a mut GroundRules,
}

/// Checks the rules to the ground of all `positions` along `walk`. `still`
/// is asked each time pieces were made, and at the end: an error of it (the
/// points changed since they were counted) ends the check.
///
/// Expected cost: the pieces made ([`Walk::at`]), and the checks of
/// [`GroundRules::check`]. Memory: what the walk keeps, and while pieces are
/// made what [`crate::ground_pieces::MAKING`] says. Exit clause: 30 minutes
/// for the looks at each piece.
pub fn check(
    walk: &mut Walk,
    positions: &mut [Position],
    still: &dyn Fn() -> Result<(), String>,
) -> Result<(), String> {
    // A span's wires together, whichever the position.
    let mut of: HashMap<(&str, usize), Key> = HashMap::new();
    let mut groups: BTreeMap<Key, Vec<Vec<usize>>> = BTreeMap::new();
    for (n, at) in positions.iter().enumerate() {
        for w in at.found.wanted() {
            let wire = &at.wires[w];
            if wire.points.is_empty() {
                continue;
            }
            let key = *(of.entry((wire.section.as_str(), wire.span)))
                .or_insert_with(|| middle(&wire.points));
            let group = groups.entry(key).or_default();
            group.resize_with(positions.len().max(n + 1), Vec::new);
            group[n].push(w);
        }
    }
    drop(of);
    let places = order(&groups.keys().copied().collect());
    // Around each wire, by place and position; around all of a place's.
    let around: Vec<Vec<Vec<Vec<Box2>>>> = (places.iter())
        .map(|here| {
            (positions.iter().zip(&groups[here]))
                .map(|(at, which)| {
                    (which.iter())
                        .map(|&w| at.found.boxes(at.rules, &at.wires[w]))
                        .collect()
                })
                .collect()
        })
        .collect();
    let together: Vec<Vec<Box2>> = around.iter().map(|b| b.concat().concat()).collect();
    for (n, here) in places.into_iter().enumerate() {
        let (group, boxes) = (&groups[&here], &around[n]);
        if walk.at(here, &together[n], &together[n + 1..]) {
            still()?;
        }
        let budget = Budget::new().time_limit(Duration::from_secs(1800));
        // Those near a piece that could not be made against what there is:
        // none tried again for them.
        let mut whole: Vec<Vec<usize>> = Vec::with_capacity(group.len());
        let mut parted: Vec<Vec<(usize, String)>> = Vec::with_capacity(group.len());
        for (which, boxes) in group.iter().zip(boxes) {
            let (mut a, mut b) = (Vec::new(), Vec::new());
            for (&w, boxes) in which.iter().zip(boxes) {
                match walk.why_not(boxes) {
                    None => a.push(w),
                    Some(why) => b.push((w, why.to_owned())),
                }
            }
            whole.push(a);
            parted.push(b);
        }
        let ground = walk.ground();
        let top = GroundMax::new(ground);
        let before = pieces::failures().0;
        for (at, which) in positions.iter_mut().zip(&whole) {
            if !which.is_empty() {
                let (rules, wires) = (at.rules, at.wires);
                at.found
                    .check(rules, wires, which, ground, &top, None, &budget)?;
            }
        }
        let (failed, why) = pieces::failures();
        if failed > before {
            // (Farther than the boxes, if ever: which span asked is not
            // known.)
            for (at, which) in positions.iter_mut().zip(&whole) {
                at.found.not_had(which, &why);
            }
        }
        if parted.iter().all(Vec::is_empty) {
            continue;
        }
        let Some(there) = ground.keeping(&|_| true) else {
            continue;
        };
        there.close("not made before");
        let top = GroundMax::new(&there);
        for (at, which) in positions.iter_mut().zip(&parted) {
            let mut whys: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
            for (w, why) in which {
                whys.entry(why).or_default().push(*w);
            }
            let (rules, wires) = (at.rules, at.wires);
            for (why, which) in whys {
                at.found
                    .check(rules, wires, &which, &there, &top, Some(why), &budget)?;
            }
        }
    }
    still()
}

#[cfg(test)]
#[path = "ground_walk_tests.rs"]
mod tests;
