// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The legs of a lattice body, told from its geometry** (2026-12-21),
//! whatever made the members and whatever they are called: a leg is the line
//! that runs up from a supported joint, always by the steepest member; a
//! level is a height where every leg has a joint; a face lies between two
//! legs next to each other. For selecting a whole panel, face or arm, and
//! for fitting a copied part to a panel.

use std::collections::{BTreeMap, BTreeSet};

use ohl_structures::StructureType;

use crate::Geometry;

/// On the same line, height or plane, m.
pub const SAME: f64 = 0.02;

/// A member less steep than this (its rise over its length) is no leg.
const LEG_RISE: f64 = 0.8;

/// The body as its legs make it.
pub struct Legs<'a> {
    /// Where each joint is, m.
    pub at: BTreeMap<&'a str, [f64; 3]>,
    /// Each leg's joints, from the foot up, the legs in turn round the body.
    pub legs: Vec<Vec<[f64; 3]>>,
    /// The heights of the levels, rising.
    pub levels: Vec<f64>,
}

impl<'a> Legs<'a> {
    /// Of structure `t`, its geometry `g`.
    pub fn of(g: &'a Geometry, t: &'a StructureType) -> Self {
        let at: BTreeMap<&str, [f64; 3]> = g.joints.iter().map(|j| (j.0.as_str(), j.1)).collect();
        let mut meet: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for m in &t.members {
            if let [a, b] = &m.nodes[..] {
                meet.entry(a).or_default().push(b);
                meet.entry(b).or_default().push(a);
            }
        }
        let mut legs: Vec<Vec<[f64; 3]>> = Vec::new();
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        // The feet: the joints with a support; before any has one, the lowest.
        let held = g.joints.iter().any(|j| j.2);
        let low = g
            .joints
            .iter()
            .map(|j| j.1[2])
            .fold(f64::INFINITY, f64::min);
        let foot = |j: &(String, [f64; 3], bool)| {
            if held { j.2 } else { j.1[2] <= low + SAME }
        };
        for (id, foot, _) in g.joints.iter().filter(|j| foot(j)) {
            let (mut now, mut p) = (id.as_str(), *foot);
            let mut line = vec![p];
            seen.insert(now);
            loop {
                let up = meet
                    .get(now)
                    .into_iter()
                    .flatten()
                    .filter_map(|n| {
                        let q = *at.get(n)?;
                        let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
                        let rise = d[2] / (d[0].hypot(d[1]).hypot(d[2])).max(1e-9);
                        (rise >= LEG_RISE && !seen.contains(n)).then_some((rise, *n, q))
                    })
                    .max_by(|a, b| a.0.total_cmp(&b.0));
                let Some((_, n, q)) = up else { break };
                seen.insert(n);
                line.push(q);
                (now, p) = (n, q);
            }
            if line.len() > 1 {
                legs.push(line);
            }
        }
        // Round the body: by the angle of the foot about their middle.
        let n = legs.len().max(1) as f64;
        let mid = [0, 1].map(|k| legs.iter().map(|l| l[0][k]).sum::<f64>() / n);
        let turn = |l: &Vec<[f64; 3]>| (l[0][1] - mid[1]).atan2(l[0][0] - mid[0]);
        legs.sort_by(|a, b| turn(a).total_cmp(&turn(b)));
        let mut levels: Vec<f64> = Vec::new();
        if let Some(first) = legs.first() {
            for p in first {
                if legs
                    .iter()
                    .all(|l| l.iter().any(|q| (q[2] - p[2]).abs() <= SAME))
                {
                    levels.push(p[2]);
                }
            }
        }
        Self { at, legs, levels }
    }

    /// Where leg `k` is at height `z` (its end beyond it).
    pub fn leg_at(&self, k: usize, z: f64) -> [f64; 2] {
        let l = &self.legs[k];
        for w in l.windows(2) {
            if z <= w[1][2] {
                let s = ((z - w[0][2]) / (w[1][2] - w[0][2])).clamp(0.0, 1.0);
                return [0, 1].map(|i| w[0][i] + s * (w[1][i] - w[0][i]));
            }
        }
        let top = l[l.len() - 1];
        [top[0], top[1]]
    }

    /// The faces `p` lies in: face `k` between leg `k` and the next.
    pub fn faces(&self, p: [f64; 3]) -> BTreeSet<usize> {
        let n = self.legs.len();
        if n < 3 {
            return BTreeSet::new();
        }
        (0..n)
            .filter(|&k| {
                let (a, b) = (self.leg_at(k, p[2]), self.leg_at((k + 1) % n, p[2]));
                off_segment([p[0], p[1]], a, b) <= SAME
            })
            .collect()
    }

    /// `p` lies beyond the legs.
    pub fn outside(&self, p: [f64; 3]) -> bool {
        let n = self.legs.len();
        if n < 3 {
            return false;
        }
        let c: Vec<[f64; 2]> = (0..n).map(|k| self.leg_at(k, p[2])).collect();
        // (The legs in turn, counter-clockwise: inside is left of each side.)
        (0..n).any(|k| {
            let (a, b) = (c[k], c[(k + 1) % n]);
            let side = [b[0] - a[0], b[1] - a[1]];
            let len = side[0].hypot(side[1]);
            len > 1e-9 && {
                let s = (side[0] * (p[1] - a[1]) - side[1] * (p[0] - a[0])) / len;
                s < -SAME
            }
        }) && c.iter().any(|a| (a[0] - p[0]).hypot(a[1] - p[1]) > SAME)
    }
}

/// How far `p` is from the line between `a` and `b`, m.
fn off_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let l = d[0] * d[0] + d[1] * d[1];
    let s = if l > 1e-12 {
        (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p[0] - a[0] - s * d[0]).hypot(p[1] - a[1] - s * d[1])
}
