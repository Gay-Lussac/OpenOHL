// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Geometry shared by several crates.

/// The cross product `a` × `b`.
#[inline]
pub fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The point of the segment `a`–`b` nearest to `p` in the plane, and its
/// place `t` along the segment (0 at `a`, 1 at `b`). A segment of zero
/// length: `a`, `t` = 0.
pub fn closest_on_segment_2d(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> ([f64; 2], f64) {
    let d = [b[0] - a[0], b[1] - a[1]];
    let len2 = d[0] * d[0] + d[1] * d[1];
    let t = if len2 > 0.0 {
        (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    ([a[0] + t * d[0], a[1] + t * d[1]], t)
}

/// Distance from `p` to the segment `a`–`b` in the plane.
pub fn distance_to_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (q, _) = closest_on_segment_2d(p, a, b);
    (q[0] - p[0]).hypot(q[1] - p[1])
}

/// Whether plan point `p` lies inside polygon `poly` (either turning; the
/// even-odd rule). A point on the boundary is inside on the edges with
/// the lower x and lower y of a rectangle (the half-open crossing test),
/// outside on the others; no points: outside.
pub fn point_in_polygon(poly: &[[f64; 2]], p: [f64; 2]) -> bool {
    let mut odd = false;
    let mut j = poly.len().wrapping_sub(1);
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            odd = !odd;
        }
        j = i;
    }
    odd
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segment_distance() {
        let (a, b) = ([0.0, 0.0], [10.0, 0.0]);
        assert_eq!(distance_to_segment([5.0, 3.0], a, b), 3.0);
        assert_eq!(distance_to_segment([13.0, 4.0], a, b), 5.0);
        assert_eq!(distance_to_segment([-3.0, 4.0], a, b), 5.0);
        assert_eq!(distance_to_segment([3.0, 4.0], a, a), 5.0);
        assert_eq!(closest_on_segment_2d([5.0, 3.0], a, b), ([5.0, 0.0], 0.5));
        assert_eq!(closest_on_segment_2d([13.0, 4.0], a, b), ([10.0, 0.0], 1.0));
        assert_eq!(closest_on_segment_2d([3.0, 4.0], a, a), ([0.0, 0.0], 0.0));
    }

    #[test]
    fn polygon_inside_and_boundary() {
        let square = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let reversed: Vec<[f64; 2]> = square.iter().rev().copied().collect();
        for poly in [&square[..], &reversed[..]] {
            assert!(point_in_polygon(poly, [0.5, 0.5]));
            assert!(!point_in_polygon(poly, [1.5, 0.5]));
            // On the boundary: inside on the lower x and y edges, outside
            // on the upper ones (as every copy answered before).
            assert!(point_in_polygon(poly, [0.0, 0.5]));
            assert!(point_in_polygon(poly, [0.5, 0.0]));
            assert!(!point_in_polygon(poly, [1.0, 0.5]));
            assert!(!point_in_polygon(poly, [0.5, 1.0]));
        }
        // A concave L: its notch outside.
        let l = [
            [0.0, 0.0],
            [2.0, 0.0],
            [2.0, 1.0],
            [1.0, 1.0],
            [1.0, 2.0],
            [0.0, 2.0],
        ];
        assert!(point_in_polygon(&l, [0.5, 1.5]));
        assert!(!point_in_polygon(&l, [1.5, 1.5]));
        assert!(!point_in_polygon(&[], [0.0, 0.0]));
    }
}
