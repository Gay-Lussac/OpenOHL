// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The push under which piles buckle, each in its own springs as they change
//! along it, their heads as the pad holds them. The beam on springs of
//! E. Winkler and M. Hetényi (*Beams on Elastic Foundation*, 1946) under a push
//! N, in the elements of [`crate::beam`]:
//!
//! \\( (EI\,u'')'' + N u'' + k(z)\,u = 0 \\)
//!
//! A pile stands as long as its stiffness is positive definite with the push
//! in it, which Cholesky's method shows by itself; the pad on its piles the
//! same. The push that ends it is closed in on from both sides.
//!
//! **Pad and piles.** Each pile alone, its head held sideways, buckles at some
//! push. All of them at the same share of theirs, the pad stands as long as
//! what they hold it with, across their axes and along them, is positive
//! definite. That share is looked for. With any other pushes, none larger, every
//! pile holds the pad with at least as much: it stands then too.
//!
//! **The push** is whole down to the toe, and the toe held sideways. A push that
//! falls to nothing over the bond length, the toe free, needed more in 2600
//! invented cases, but for 0.6 % at a bond length of 1 m: within [`TAKEN`].

use crate::beam::{Beam, HeadStiffness, Stretch, Yielding};
use crate::fine::Fine;
use crate::group::Group;

/// What is left of the push found: elements hold a pile more than it holds
/// itself, by less than 0.1 % as finely as they are.
const TAKEN: f64 = 0.99;
/// How near the push is closed in on.
const CLOSE: f64 = 1e-3;
/// Halvings down to a push a pile stands under; none after so many: it stands
/// under none worth the name.
const DOWN: usize = 14;

/// A pile that may buckle.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Column {
    /// Its steel in the ground beside it.
    pub beam: Beam,
    /// Its head turns freely in the pad, not only with it.
    pub turns: bool,
}

impl Column {
    fn ready(&self, fine: Fine) -> Yielding {
        Yielding::divided(&self.beam, self.beam.length(), fine).held_at_its_toe()
    }

    /// What it holds the pad with across its axis under a push; none: it
    /// buckles though the pad holds its head sideways.
    fn holds(&self, ready: &mut Yielding, push: f64) -> Option<HeadStiffness> {
        ready.pushed_down(push);
        let k = ready.answer().ok()?;
        match self.turns {
            true if k.moment_per_lean > 0.0 => Some(k.hinged()),
            true => None,
            false => Some(k),
        }
    }

    /// The push that buckles it, its head held sideways, N.
    fn alone(&self) -> f64 {
        self.alone_in(Fine::RULE, CLOSE)
    }

    /// The same as finely as `fine` says and closed in on to `close`.
    fn alone_in(&self, fine: Fine, close: f64) -> f64 {
        let of = |v: fn(&Stretch) -> [f64; 2]| {
            (self.beam.stretches.iter().flat_map(v)).fold(0.0, f64::max)
        };
        let long = self.beam.length();
        // (More than any ground and any length hold it with.)
        let most = 4.0 * (of(|s| s.bending) * of(|s| s.springs)).sqrt()
            + 50.0 * of(|s| s.bending) / (long * long);
        let mut ready = self.ready(fine);
        until(most, close, |n| self.holds(&mut ready, n).is_some())
    }
}

/// The largest number up to about `most` at which `stands` still says yes, that
/// once said no says no above; 0: at none.
fn until(most: f64, close: f64, mut stands: impl FnMut(f64) -> bool) -> f64 {
    let (mut no, mut yes) = (most, most);
    if stands(yes) {
        return yes;
    }
    for k in 0.. {
        if k == DOWN {
            return 0.0;
        }
        yes *= 0.5;
        if stands(yes) {
            break;
        }
        no = yes;
    }
    while no - yes > close * yes {
        let mid = f64::midpoint(yes, no);
        if stands(mid) { yes = mid } else { no = mid }
    }
    yes
}

/// The pushes that buckle the piles of a group, N, each pile's.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Pushes {
    /// As the pad holds their heads. 0: it does not stand on them at all.
    pub pushes: Vec<f64>,
    /// In a pad that cannot move.
    pub held: Vec<f64>,
}

impl Pushes {
    /// The pad stands on its piles.
    pub fn stand(&self) -> bool {
        self.pushes.iter().all(|p| *p > 0.0)
    }
}

/// What buckles the piles of `group`, `piles` across their axes; `above`: how
/// high over the heads the load acts that pushes them, m, and leans on as the
/// pad tips.
pub(crate) fn pushes(group: &Group, piles: &[Column], above: f64) -> Pushes {
    // (Alike piles once.)
    let first: Vec<usize> = (0..piles.len())
        .map(|k| (0..k).find(|n| piles[*n] == piles[k]).unwrap_or(k))
        .collect();
    let mut alone = vec![0.0; piles.len()];
    let mut ready: Vec<Option<Yielding>> = vec![None; piles.len()];
    for k in 0..piles.len() {
        if first[k] == k {
            alone[k] = piles[k].alone();
            ready[k] = Some(piles[k].ready(Fine::RULE));
        } else {
            alone[k] = alone[first[k]];
        }
    }
    let mut group = group.clone();
    for p in &mut group.piles {
        p.stiffness = [p.stiffness[0].min(p.stiffness[1]); 2];
    }
    let mut stands = |share: f64| {
        let mut held: Vec<Option<HeadStiffness>> = Vec::with_capacity(piles.len());
        let mut leans = 0.0;
        for (k, pile) in piles.iter().enumerate() {
            let push = share * alone[k];
            let k = match &mut ready[k] {
                Some(ready) => pile.holds(ready, push),
                None => held[first[k]],
            };
            if k.is_none() {
                return false;
            }
            held.push(k);
            leans += push * above;
        }
        for (p, k) in group.piles.iter_mut().zip(held) {
            p.across = k;
        }
        group.stands_leaning(leans)
    };
    let share = until(1.0, CLOSE, &mut stands);
    let of = |share: f64| alone.iter().map(|a| TAKEN * share * a).collect();
    Pushes {
        pushes: of(share),
        held: of(1.0),
    }
}

/// `beam` with the bending stiffness of `parts` (to so many m along it, N·m²),
/// and its springs at every place the softest within so many m up and down. The
/// ground can go on below the last of the parts, the toe.
pub(crate) fn softened(beam: &Beam, parts: &[(f64, f64)], within: f64) -> Beam {
    let reaches = beam.length();
    let long = parts.last().map_or(reaches, |p| p.0.min(reaches));
    let all = &beam.stretches;
    let of = |s: &Stretch, z: f64| {
        s.springs[0] + (z - s.from) / (s.to - s.from) * (s.springs[1] - s.springs[0])
    };
    let mut cuts: Vec<f64> = (all.iter().flat_map(|s| [s.from, s.to]))
        .flat_map(|z| [z - within, z, z + within])
        .chain(parts.iter().map(|p| p.0))
        .filter(|z| *z > 0.0 && *z < long)
        .chain([0.0, long])
        .collect();
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|b, a| *b - *a < 1e-6);
    let mut stretches: Vec<Stretch> = Vec::new();
    for w in cuts.windows(2) {
        let mid = f64::midpoint(w[0], w[1]);
        // Which stretches the window over the middle meets: the same ones all
        // the way between two cuts. What is softest there is the least of
        // straight lines, so that a line between both ends lies below it.
        let least = |z: f64| {
            (all.iter())
                .filter(|s| s.to > (mid - within).max(0.0) && s.from < (mid + within).min(reaches))
                .flat_map(|s| {
                    [z - within, z, z + within, s.from, s.to]
                        .map(|z| of(s, z.clamp(s.from, s.to)))
                        .into_iter()
                        .zip([z - within, z, z + within, s.from, s.to])
                        .filter(|(_, at)| (at - z).abs() <= within * (1.0 + 1e-9) + 1e-9)
                        .filter(|(_, at)| *at >= s.from - 1e-9 && *at <= s.to + 1e-9)
                        .map(|(v, _)| v)
                })
                .fold(f64::INFINITY, f64::min)
        };
        let bending = (parts.iter().find(|p| mid < p.0))
            .or(parts.last())
            .map_or(0.0, |p| p.1);
        let next = Stretch {
            from: w[0],
            to: w[1],
            bending: [bending; 2],
            springs: [least(w[0]), least(w[1])],
            limits: None,
        };
        match stretches.last_mut() {
            // (The same ground on: one stretch.)
            Some(s)
                if s.bending == next.bending
                    && [s.springs[0], next.springs[0], next.springs[1]]
                        .iter()
                        .all(|k| (k - s.springs[1]).abs() <= 1e-9 * s.springs[1]) =>
            {
                s.to = next.to;
            }
            _ => stretches.push(next),
        }
    }
    Beam {
        stretches,
        down: 0.0,
    }
}

#[cfg(test)]
mod tests;
