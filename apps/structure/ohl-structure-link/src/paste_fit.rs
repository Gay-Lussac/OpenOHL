// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **A copied panel stretched to the panel where it is pasted**
//! (2026-12-21). A panel is given by its eight corners: four where its legs
//! stand and four where they end. A joint of the copy keeps its share of the
//! way between the corners: across from side to side and up from bottom to
//! top (each point of a box carried by its corners, in proportion). Its four
//! corners at the bottom go onto the legs of the body at the height of the
//! joint picked, its four at the top onto the legs at their next level; where
//! the body ends there, the legs run on straight, as high as the copy is.
//!
//! The steepness of the braces changes with it, so the details of the joints
//! are looked at anew ([`crate::use_detail`]), and what the members carry is
//! known after a run only.

use ohl_structure_edit::legs::{Legs, SAME};
use ohl_structures::StructureType;

use crate::joint_kinds::Map;
use crate::paste_part::Placed;
use ohl_core::geometry::vec3::{add, scale, sub};

/// The four corners at one height, by the quadrant they lie in about their
/// middle: (−,−), (+,−), (−,+), (+,+).
type Ring = [[f64; 3]; 4];

/// Where a copied panel goes, stretched.
#[derive(Debug, Clone, PartialEq)]
pub struct Fitted {
    /// Each of its joints.
    pub at: Placed,
    /// What changes, in words ("width 1.95 m instead of 2.41 m, height 3.50 m").
    pub words: String,
    /// The height of the joint it stands on, m.
    pub z: f64,
    /// The bracing of the panel there: its members between the two levels
    /// that are no legs, no horizontals of a level and no arm's.
    pub there: Vec<String>,
    /// The generators that made some of it: their next build would put it
    /// back ([`crate::make_room`]).
    pub made_by: Vec<String>,
    /// An arm ([`crate::paste_arm`]): how far its tip is out.
    pub reaches: Option<crate::paste_arm::Reaches>,
    /// What to look at besides.
    pub notes: Vec<String>,
}

/// The four corners of `points`: the farthest in each quadrant about their
/// middle. None: fewer than four, or two the same.
fn ring(points: &[[f64; 3]]) -> Option<Ring> {
    let half = |k: usize| {
        let (lo, hi) = points
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| {
                (a.min(p[k]), b.max(p[k]))
            });
        ((lo + hi) / 2.0, (hi - lo) / 2.0)
    };
    if points.len() < 4 {
        return None;
    }
    let ((mx, hx), (my, hy)) = (half(0), half(1));
    if hx < SAME || hy < SAME {
        return None;
    }
    let corner = |sx: f64, sy: f64| {
        let far = |p: &[f64; 3]| sx * (p[0] - mx) / hx + sy * (p[1] - my) / hy;
        let c = *points.iter().max_by(|a, b| far(a).total_cmp(&far(b)))?;
        // (A corner, not the middle of a side.)
        (far(&c) > 1.5).then_some(c)
    };
    Some([
        corner(-1.0, -1.0)?,
        corner(1.0, -1.0)?,
        corner(-1.0, 1.0)?,
        corner(1.0, 1.0)?,
    ])
}

/// The eight corners of a copied part that is a panel: its joints at its
/// lowest and at its highest height. None: no four corners at one of them,
/// or something of it stands out beyond them (an arm).
fn corners(points: &[[f64; 3]]) -> Option<[Ring; 2]> {
    let lo = points.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
    let hi = points
        .iter()
        .map(|p| p[2])
        .fold(f64::NEG_INFINITY, f64::max);
    if hi - lo < 10.0 * SAME {
        return None;
    }
    let at = |z: f64| -> Vec<[f64; 3]> {
        points
            .iter()
            .copied()
            .filter(|p| (p[2] - z).abs() <= SAME)
            .collect()
    };
    let c = [ring(&at(lo))?, ring(&at(hi))?];
    let inside = points.iter().all(|p| {
        let [u, v, _] = share(&c, *p);
        (-0.02..=1.02).contains(&u) && (-0.02..=1.02).contains(&v)
    });
    inside.then_some(c)
}

/// `p` as shares of the way between the corners: left to right, front to
/// back, bottom to top.
fn share(c: &[Ring; 2], p: [f64; 3]) -> [f64; 3] {
    let w = (p[2] - c[0][0][2]) / (c[1][0][2] - c[0][0][2]);
    let q = [0, 1, 2, 3].map(|k| add(c[0][k], scale(sub(c[1][k], c[0][k]), w)));
    // The place in the four-sided figure at that height, a few steps of
    // Newton's (one is enough where opposite sides are parallel).
    let (mut u, mut v) = (0.5, 0.5);
    for _ in 0..12 {
        let at = |i: usize| {
            (1.0 - v) * ((1.0 - u) * q[0][i] + u * q[1][i])
                + v * ((1.0 - u) * q[2][i] + u * q[3][i])
                - p[i]
        };
        let du = |i: usize| (1.0 - v) * (q[1][i] - q[0][i]) + v * (q[3][i] - q[2][i]);
        let dv = |i: usize| (1.0 - u) * (q[2][i] - q[0][i]) + u * (q[3][i] - q[1][i]);
        let det = du(0) * dv(1) - dv(0) * du(1);
        if det.abs() < 1e-12 {
            break;
        }
        let (fx, fy) = (at(0), at(1));
        u -= (fx * dv(1) - fy * dv(0)) / det;
        v -= (fy * du(0) - fx * du(1)) / det;
    }
    [u, v, w]
}

/// The point at the shares `s` between the corners `c`.
fn point(c: &[Ring; 2], s: [f64; 3]) -> [f64; 3] {
    let [u, v, w] = s;
    let mut out = [0.0; 3];
    for (level, share) in c.iter().zip([1.0 - w, w]) {
        for (k, q) in level.iter().enumerate() {
            let x = if k % 2 == 1 { u } else { 1.0 - u };
            let y = if k >= 2 { v } else { 1.0 - v };
            out = add(out, scale(*q, share * x * y));
        }
    }
    out
}

/// Member `m` runs along a leg: both its ends lie in the same two faces.
fn along_a_leg(legs: &Legs<'_>, m: &ohl_structures::structures::TypeMember) -> bool {
    let of = |j: &String| legs.at.get(j.as_str()).map(|p| legs.faces(*p));
    match (of(&m.nodes[0]), of(&m.nodes[1])) {
        (Some(a), Some(b)) => a.intersection(&b).count() >= 2,
        _ => false,
    }
}

/// The copied panel `part`, turned by `map`, stretched between the legs of
/// `t` with its bottom at the height of joint `onto`. None: the copy is no
/// panel, or `t` has no four legs with a joint there.
pub fn fitted(part: &StructureType, map: &Map, t: &StructureType, onto: &str) -> Option<Fitted> {
    let turned: Vec<(String, [f64; 3])> = part
        .nodes
        .iter()
        .map(|n| (n.id.clone(), map.apply(n.point.map(|v| v.si()))))
        .collect();
    let own = corners(&turned.iter().map(|x| x.1).collect::<Vec<_>>())?;
    let g = ohl_structure_edit::geometry(t, &Default::default());
    let legs = Legs::of(&g, t);
    let z = legs.at.get(onto)?[2];
    if legs.legs.len() != 4 || !legs.levels.iter().any(|l| (l - z).abs() <= SAME) {
        return None;
    }
    let height = own[1][0][2] - own[0][0][2];
    let up = legs.levels.iter().copied().find(|l| *l > z + SAME);
    let level = |z: f64| {
        ring(&[0, 1, 2, 3].map(|k| {
            let [x, y] = legs.leg_at(k, z);
            [x, y, z]
        }))
    };
    let below = level(z)?;
    let above = match up {
        Some(z) => level(z)?,
        None => {
            // The body ends here: its legs run on.
            let on = [0, 1, 2, 3].map(|k| {
                let l = &legs.legs[k];
                let (a, b) = (l[l.len() - 2], l[l.len() - 1]);
                add(b, scale(sub(b, a), height / (b[2] - a[2])))
            });
            ring(&on)?
        }
    };
    // The bracing there: the pasted one goes in its place, or across it.
    let there: Vec<&ohl_structures::structures::TypeMember> = match up {
        Some(up) => t
            .members
            .iter()
            .filter(|m| {
                let at: Vec<[f64; 3]> = m
                    .nodes
                    .iter()
                    .filter_map(|j| legs.at.get(j.as_str()).copied())
                    .collect();
                at.len() == 2
                    && at
                        .iter()
                        .all(|p| p[2] >= z - SAME && p[2] <= up + SAME && !legs.outside(*p))
                    && at.iter().any(|p| p[2] > z + SAME)
                    && at.iter().any(|p| p[2] < up - SAME)
                    && !along_a_leg(&legs, m)
            })
            .collect(),
        None => Vec::new(),
    };
    let made_by: std::collections::BTreeSet<String> =
        there.iter().filter_map(|m| m.made_by.clone()).collect();
    let to = [below, above];
    let at = turned
        .iter()
        .map(|(id, p)| (id.clone(), point(&to, share(&own, *p))))
        .collect();
    let width = |r: &Ring| r[1][0] - r[0][0];
    let (w0, w1) = (width(&own[0]), width(&to[0]));
    let (h0, h1) = (height, to[1][0][2] - to[0][0][2]);
    let change = |name: &str, a: f64, b: f64| {
        if (a - b).abs() < 5e-3 {
            format!("{name} {a:.2} m")
        } else {
            format!("{name} {b:.2} m instead of {a:.2} m")
        }
    };
    Some(Fitted {
        at: Placed { map: *map, at },
        words: format!("{}, {}", change("width", w0, w1), change("height", h0, h1)),
        z,
        there: there.iter().map(|m| m.id.clone()).collect(),
        made_by: made_by.into_iter().collect(),
        reaches: None,
        notes: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_keeps_its_share_between_the_corners() {
        let c = |h0: f64, h1: f64, z0: f64, z1: f64| {
            [(h0, z0), (h1, z1)].map(|(h, z)| [[-h, -h, z], [h, -h, z], [-h, h, z], [h, h, z]])
        };
        let (a, b) = (c(2.0, 1.5, 0.0, 3.0), c(1.0, 0.8, 7.0, 9.0));
        for k in 0..4 {
            for l in 0..2 {
                let p = point(&b, share(&a, a[l][k]));
                assert!(ohl_core::geometry::vec3::norm(sub(p, b[l][k])) < 1e-9);
            }
        }
        // The middle of a side stays the middle of that side.
        let p = point(&b, share(&a, [0.0, -2.0, 0.0]));
        assert!(ohl_core::geometry::vec3::norm(sub(p, [0.0, -1.0, 7.0])) < 1e-9);
    }
}
