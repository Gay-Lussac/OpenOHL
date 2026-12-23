// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! How a bar ends, and how round its bends are.
//!
//! A bar is a line with right angles in it. With the radius r of its middle
//! every one of them is a quarter of a circle, and the bar is shorter by
//! 2·r − π·r/2 there. A hook is two of them, 2·r apart: half a circle.

use std::f64::consts::{FRAC_PI_2, PI};

use ohl_core::geometry::vec3::{add, dot, norm, scale, sub};

use crate::steel::Turn;

/// So many straight parts a quarter of a circle is drawn with.
const PARTS: usize = 4;

/// The rest of a bar that comes along the unit vector `way` to `at` and is
/// turned towards the unit vector `to` there, `length` from its last corner.
/// `r`: the radius of its middle; none for a bend sharp in its corner.
pub(crate) fn turned(
    at: [f64; 3],
    way: [f64; 3],
    to: [f64; 3],
    turn: Turn,
    length: f64,
    r: Option<f64>,
) -> Vec<[f64; 3]> {
    match turn {
        Turn::Bend => vec![at, add(at, scale(to, length))],
        Turn::Hook => {
            let back = add(at, scale(to, 2.0 * r.unwrap_or(0.0)));
            vec![at, back, sub(back, scale(way, length))]
        }
    }
}

/// The open `line` with right angles in it, its corners as round as `r`, and
/// its length along the circles. As it is where a straight part is too short
/// for that.
pub(crate) fn rounded(line: Vec<[f64; 3]>, r: Option<f64>) -> (Vec<[f64; 3]>, f64) {
    let long: Vec<f64> = line.windows(2).map(|w| norm(sub(w[1], w[0]))).collect();
    let sharp: f64 = long.iter().sum();
    let n = line.len();
    let bends = n.saturating_sub(2);
    let fits = |r: f64| {
        (long.iter().enumerate()).all(|(k, l)| {
            let ends = usize::from(k > 0) + usize::from(k + 2 < n);
            *l >= ends as f64 * r - 1e-9
        })
    };
    let Some(r) = r.filter(|r| *r > 0.0 && bends > 0 && fits(*r)) else {
        return (line, sharp);
    };
    let mut out = vec![line[0]];
    for w in line.windows(3) {
        let toward = |p: [f64; 3]| {
            let d = sub(p, w[1]);
            scale(d, 1.0 / norm(d))
        };
        let (u, v) = (toward(w[0]), toward(w[2]));
        let middle = add(w[1], scale(add(u, v), r));
        out.extend((0..=PARTS).map(|k| {
            let (sin, cos) = (FRAC_PI_2 * k as f64 / PARTS as f64).sin_cos();
            sub(middle, scale(add(scale(v, cos), scale(u, sin)), r))
        }));
    }
    out.push(line[n - 1]);
    // (Two that meet: half a circle.)
    out.dedup_by(|a, b| norm(sub(*a, *b)) < 1e-9);
    (out, sharp - bends as f64 * (2.0 - PI / 2.0) * r)
}

/// Of the bar along `line`: how much of it lies beyond the plane where the
/// coordinate `axis` is `v`, on the side `sign`, m: straight on to its first
/// bend, and from there to its end. None where it does not go through.
pub fn beyond(line: &[[f64; 3]], axis: usize, v: f64, sign: f64) -> Option<[f64; 2]> {
    let off = |p: &[f64; 3]| sign * (p[axis] - v);
    // From its end that lies beyond.
    let forward: Vec<[f64; 3]> = match (line.first().map(off), line.last().map(off)) {
        (Some(a), Some(b)) if a.max(b) > 0.0 => {
            if b >= a {
                line.to_vec()
            } else {
                line.iter().rev().copied().collect()
            }
        }
        _ => return None,
    };
    let k = forward
        .windows(2)
        .position(|w| off(&w[0]) <= 0.0 && off(&w[1]) > 0.0)?;
    let step = sub(forward[k + 1], forward[k]);
    let way = scale(step, 1.0 / norm(step));
    let mut out = [off(&forward[k + 1]) / (sign * way[axis]), 0.0];
    let mut straight = true;
    for w in forward[k + 1..].windows(2) {
        let d = sub(w[1], w[0]);
        let long = norm(d);
        straight &= dot(d, way) >= long * (1.0 - 1e-9);
        out[usize::from(!straight)] += long;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const X: [f64; 3] = [1.0, 0.0, 0.0];
    const Z: [f64; 3] = [0.0, 0.0, 1.0];

    fn near(a: f64, b: f64, by: f64) {
        assert!((a - b).abs() < by, "{a} is not {b}");
    }

    /// 1 m, then up 0.3 m: with 50 mm of radius 0.95 + π·0.05/2 + 0.25 m. A
    /// hook of the same radius: 0.95 + π·0.05 + 0.25 m, its end 0.1 m above
    /// the bar.
    #[test]
    fn bends_and_hooks_by_hand() {
        let bar = |turn, r| {
            let mut line = vec![[0.0; 3]];
            line.extend(turned(X, X, Z, turn, 0.3, r));
            rounded(line, r)
        };
        let (line, long) = bar(Turn::Bend, None);
        assert_eq!(line, [[0.0; 3], X, [1.0, 0.0, 0.3]]);
        near(long, 1.3, 1e-12);
        let (line, long) = bar(Turn::Bend, Some(0.05));
        near(long, 0.95 + PI * 0.025 + 0.25, 1e-12);
        assert_eq!(line.len(), 2 + PARTS + 1);
        // Every point of the bend 50 mm from its middle.
        for p in &line[1..=PARTS + 1] {
            near(norm(sub(*p, [0.95, 0.0, 0.05])), 0.05, 1e-12);
        }
        let (line, long) = bar(Turn::Hook, Some(0.05));
        near(long, 0.95 + PI * 0.05 + 0.25, 1e-12);
        let end = *line.last().unwrap();
        near(norm(sub(end, [0.7, 0.0, 0.1])), 0.0, 1e-12);
        near(line.iter().map(|p| p[0]).fold(0.0, f64::max), 1.0, 1e-12);
        // Shorter than its bend: as it was.
        let (line, long) = rounded(vec![[0.0; 3], X, [1.0, 0.0, 0.04]], Some(0.05));
        assert_eq!((line.len(), long), (3, 1.04));
    }

    #[test]
    fn what_lies_beyond_a_section() {
        let line = [[0.0; 3], X, [1.0, 0.0, 0.3]];
        let [on, bent] = beyond(&line, 0, 0.4, 1.0).unwrap();
        near(on, 0.6, 1e-12);
        near(bent, 0.3, 1e-12);
        assert_eq!(beyond(&line, 0, 0.4, -1.0), Some([0.4, 0.0]));
        assert_eq!(beyond(&line, 0, 1.5, 1.0), None);
        // The other way round it is the same bar.
        let back: Vec<_> = line.iter().rev().copied().collect();
        assert_eq!(beyond(&back, 0, 0.4, 1.0), Some([on, bent]));
        // Two straight parts in one line are one.
        let two = [[0.0; 3], [0.5, 0.0, 0.0], X];
        near(beyond(&two, 0, 0.25, 1.0).unwrap()[0], 0.75, 1e-12);
    }
}
