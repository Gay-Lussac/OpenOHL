// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Convex shapes in a plane, their corners counterclockwise: what of a plan
//! lies around, within and beside another.

use crate::bodies::Shape;

/// A corner.
pub type P = [f64; 2];

/// Corners a round shape is given; they lie on its edge, so that it is a
/// little too small: 0.3 % of its area.
const ROUND: usize = 48;

/// Strips the area of several shapes together is summed over.
const STRIPS: usize = 1000;

/// The corners of the smallest polygon round `p` without a dent.
pub fn hull(mut p: Vec<P>) -> Vec<P> {
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9);
    if p.len() < 3 {
        return p;
    }
    let turn = |a: P, b: P, c: P| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let half = |points: &mut dyn Iterator<Item = P>| {
        let mut out: Vec<P> = Vec::new();
        for q in points {
            while out.len() >= 2 && turn(out[out.len() - 2], out[out.len() - 1], q) <= 1e-12 {
                out.pop();
            }
            out.push(q);
        }
        out.pop();
        out
    };
    let mut out = half(&mut p.iter().copied());
    out.extend(half(&mut p.iter().rev().copied()));
    out
}

/// A circle of radius `r` round `at`, its corners on it.
pub fn circle(at: P, r: f64) -> Vec<P> {
    (0..ROUND)
        .map(|k| {
            let (sin, cos) = (std::f64::consts::TAU * k as f64 / ROUND as f64).sin_cos();
            [at[0] + r * cos, at[1] + r * sin]
        })
        .collect()
}

/// Everything within `r` of the convex shape `p`.
pub fn grown(p: &[P], r: f64) -> Vec<P> {
    hull(p.iter().flat_map(|q| circle(*q, r)).collect())
}

/// The area, m².
pub fn area(p: &[P]) -> f64 {
    edges(p)
        .map(|(a, b)| a[0] * b[1] - a[1] * b[0])
        .sum::<f64>()
        / 2.0
}

/// The length once round, m.
pub fn round(p: &[P]) -> f64 {
    edges(p)
        .map(|(a, b)| (b[0] - a[0]).hypot(b[1] - a[1]))
        .sum()
}

fn edges(p: &[P]) -> impl Iterator<Item = (P, P)> {
    (0..p.len()).map(|k| (p[k], p[(k + 1) % p.len()]))
}

/// The part of the convex shape `p` where `side` is not below 0; `side` is
/// linear.
pub fn cut(p: &[P], side: impl Fn(P) -> f64) -> Vec<P> {
    let mut out = Vec::with_capacity(p.len() + 1);
    for (a, b) in edges(p) {
        let (s, t) = (side(a), side(b));
        if s >= 0.0 {
            out.push(a);
        }
        if (s > 0.0 && t < 0.0) || (s < 0.0 && t > 0.0) {
            let k = s / (s - t);
            out.push([0, 1].map(|i| a[i] + k * (b[i] - a[i])));
        }
    }
    out
}

/// What of the convex shape `p` lies in the convex shape `within`.
pub fn common(p: &[P], within: &[P]) -> Vec<P> {
    let mut out = p.to_vec();
    for (a, b) in edges(within) {
        out = cut(&out, |q| {
            (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0])
        });
    }
    out
}

/// The area the convex shapes `all` cover together, m², what lies over each
/// other counted once.
pub fn together(all: &[Vec<P>]) -> f64 {
    // (Between two corners' heights nothing begins or ends of a sudden.)
    let mut ys: Vec<f64> = all.iter().flatten().map(|p| p[1]).collect();
    ys.sort_by(f64::total_cmp);
    let [Some(low), Some(high)] = [ys.first(), ys.last()] else {
        return 0.0;
    };
    let most = (high - low) / STRIPS as f64;
    (ys.windows(2))
        .filter(|w| w[1] > w[0])
        .flat_map(|w| {
            let n = ((w[1] - w[0]) / most).ceil().max(1.0);
            let strip = (w[1] - w[0]) / n;
            let from = w[0];
            (0..n as usize).map(move |k| (from + (k as f64 + 0.5) * strip, strip))
        })
        .map(|(y, strip)| {
            let mut spans: Vec<[f64; 2]> = all.iter().filter_map(|p| across(p, y)).collect();
            spans.sort_by(|a, b| a[0].total_cmp(&b[0]));
            let (mut sum, mut to) = (0.0, f64::NEG_INFINITY);
            for [a, b] in spans {
                sum += (b - a.max(to)).max(0.0);
                to = to.max(b);
            }
            sum * strip
        })
        .sum()
}

/// From where to where the convex shape `p` reaches at `y`.
fn across(p: &[P], y: f64) -> Option<[f64; 2]> {
    let mut out = [f64::INFINITY, f64::NEG_INFINITY];
    for (a, b) in edges(p) {
        if (a[1] - y) * (b[1] - y) <= 0.0 && a[1] != b[1] {
            let x = a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            out = [out[0].min(x), out[1].max(x)];
        }
    }
    (out[1] > out[0]).then_some(out)
}

/// The least distance from a corner of `p` to the edge of the convex shape
/// `within`, m; one outside: below 0.
pub fn to_the_edge(p: &[P], within: &[P]) -> f64 {
    let beside = |q: &P| {
        edges(within)
            .map(|(a, b)| {
                let long = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-12);
                ((b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0])) / long
            })
            .fold(f64::INFINITY, f64::min)
    };
    p.iter().map(beside).fold(f64::INFINITY, f64::min)
}

/// How far `p` lies outside the convex shape `from`, m; 0 in it.
pub fn away(p: P, from: &[P]) -> f64 {
    if to_the_edge(&[p], from) >= 0.0 {
        return 0.0;
    }
    edges(from)
        .map(|(a, b)| {
            let [ex, ey] = [b[0] - a[0], b[1] - a[1]];
            let [x, y] = [p[0] - a[0], p[1] - a[1]];
            let t = ((x * ex + y * ey) / (ex * ex + ey * ey).max(1e-24)).clamp(0.0, 1.0);
            (x - t * ex).hypot(y - t * ey)
        })
        .fold(f64::INFINITY, f64::min)
}

/// The outline of a body in plan.
pub fn outline(s: &Shape) -> Vec<P> {
    match s {
        Shape::Box { min, max } => vec![
            [min[0], min[1]],
            [max[0], min[1]],
            [max[0], max[1]],
            [min[0], max[1]],
        ],
        Shape::Round { from, diameter, .. } => circle([from[0], from[1]], diameter / 2.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f64, y: f64, half: f64) -> Vec<P> {
        vec![
            [x - half, y - half],
            [x + half, y - half],
            [x + half, y + half],
            [x - half, y + half],
        ]
    }

    #[test]
    fn a_hull_has_no_corner_inside() {
        let mut p = square(0.0, 0.0, 1.0);
        p.extend([[0.1, 0.2], [0.0, -1.0]]);
        let h = hull(p);
        assert_eq!(h, square(0.0, 0.0, 1.0));
        assert!((area(&h) - 4.0).abs() < 1e-12);
        assert!((round(&h) - 8.0).abs() < 1e-12);
    }

    /// A square of 2 with 0.5 round it: 4 + 4 · 2 · 0.5 + π/4; cut by one of
    /// 2.4: 5.76 less four corners of (0.2² less what the circle leaves).
    #[test]
    fn a_shape_grown_and_cut() {
        let g = grown(&square(0.0, 0.0, 1.0), 0.5);
        let by_hand = 8.0 + std::f64::consts::PI / 4.0;
        assert!(area(&g) <= by_hand && area(&g) > 0.997 * by_hand);
        // (The corner of the smaller one, 0.2·√2 = 0.28 out, lies within.)
        let c = common(&g, &square(0.0, 0.0, 1.2));
        assert!((area(&c) - 5.76).abs() < 1e-9, "{}", area(&c));
        assert!((to_the_edge(&square(0.3, 0.0, 0.2), &c) - 0.7).abs() < 1e-9);
    }

    /// Two squares of 2, one 1 aside and 1 up: 8 − 1.
    #[test]
    fn shapes_over_each_other_count_once() {
        let all = [square(0.0, 0.0, 1.0), square(1.0, 1.0, 1.0)];
        assert!((together(&all) - 7.0).abs() < 1e-3);
        assert!((together(&all[..1]) - 4.0).abs() < 1e-9);
        assert_eq!(together(&[]), 0.0);
    }

    #[test]
    fn a_round_plan_is_a_little_too_small() {
        let s = Shape::Round {
            from: [1.0, 2.0, 0.0],
            to: [1.0, 2.0, -1.0],
            diameter: 2.0,
        };
        let a = area(&outline(&s)) / std::f64::consts::PI;
        assert!(a < 1.0 && a > 0.997, "{a}");
    }
}
