// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Triangles of a mesh that overlap in plan: two heights at one place
//! (help review 2026-12-06, question 16). A surface imported as it is
//! (LandXML, OBJ, a plugin's) may hold them — a bridge deck over the
//! ground, a mesh folded on itself, the same triangle twice; the ground
//! there would be taken from one of them. [`Terrain::overlaps`] finds
//! every pair and how far their heights lie apart within the overlap, so
//! an import can say so, and refuse the pairs whose heights differ.

use super::{Terrain, area2};

/// Overlap areas below this are taken as touching (neighbours sharing an
/// edge), m².
const TOUCHING: f64 = 1e-6;

/// Where triangles overlap.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Overlaps {
    /// Pairs of triangles whose insides overlap in plan.
    pub pairs: usize,
    /// Of those, the pairs whose heights differ by more than the
    /// tolerance somewhere in the overlap.
    pub differing: usize,
    /// The largest height difference within an overlap, m.
    pub max_dz: f64,
    /// Where it is (plan), when there is one.
    pub worst_at: Option<[f64; 2]>,
    /// The centre of the first overlaps found (up to 5), plan.
    pub at: Vec<[f64; 2]>,
}

impl Overlaps {
    /// None found.
    pub fn is_empty(&self) -> bool {
        self.pairs == 0
    }

    /// In words: "3 pairs of triangles overlap in plan (two heights at one
    /// place; heights up to 0.004 m apart), e.g. at 1000.0, 2000.0".
    pub fn words(&self) -> String {
        let at = self
            .worst_at
            .or_else(|| self.at.first().copied())
            .map_or(String::new(), |p| {
                format!(", e.g. at {:.1}, {:.1}", p[0], p[1])
            });
        format!(
            "{} pair{} of triangles overlap in plan (two heights at one place; heights up to \
             {:.3} m apart){at}",
            self.pairs,
            if self.pairs == 1 { "" } else { "s" },
            self.max_dz
        )
    }
}

/// Triangle `t` (plan) clipped by the convex triangle `by`: the polygon
/// both cover (Sutherland–Hodgman).
fn clip(t: [[f64; 2]; 3], by: [[f64; 3]; 3]) -> Vec<[f64; 2]> {
    let s = area2(by[0], by[1], by[2]).signum();
    let mut poly: Vec<[f64; 2]> = t.to_vec();
    for e in 0..3 {
        let (p, q) = (by[e], by[(e + 1) % 3]);
        let side =
            |x: [f64; 2]| s * ((q[0] - p[0]) * (x[1] - p[1]) - (q[1] - p[1]) * (x[0] - p[0]));
        let mut out = Vec::with_capacity(poly.len() + 1);
        for i in 0..poly.len() {
            let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
            let (sa, sb) = (side(a), side(b));
            if sa >= 0.0 {
                out.push(a);
            }
            if (sa >= 0.0) != (sb >= 0.0) {
                let f = sa / (sa - sb);
                out.push([a[0] + f * (b[0] - a[0]), a[1] + f * (b[1] - a[1])]);
            }
        }
        poly = out;
        if poly.len() < 3 {
            return Vec::new();
        }
    }
    poly
}

/// Area of a plan polygon, m².
fn area(poly: &[[f64; 2]]) -> f64 {
    let n = poly.len();
    (0..n)
        .map(|i| {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        .abs()
        / 2.0
}

/// Height of the plane through triangle `c` at (x, y) (inside or not).
fn plane(c: [[f64; 3]; 3], x: f64, y: f64) -> f64 {
    let d = area2(c[0], c[1], c[2]);
    let q = [x, y, 0.0];
    let (wa, wb, wc) = (
        area2(q, c[1], c[2]) / d,
        area2(c[0], q, c[2]) / d,
        area2(c[0], c[1], q) / d,
    );
    wa * c[0][2] + wb * c[1][2] + wc * c[2][2]
}

impl Terrain {
    /// Every pair of triangles overlapping in plan (insides, not only an
    /// edge or a corner), and how far apart their heights are within the
    /// overlap: the planes' difference is linear, so its largest value is
    /// at a corner of the overlap. `tolerance`, m: pairs whose heights
    /// differ by more are counted in [`Overlaps::differing`].
    ///
    /// Cost: each pair of triangles sharing a cell of the surface's plan
    /// grid tested once (a few per triangle): ~1 s per million triangles.
    pub fn overlaps(&self, tolerance: f64) -> Overlaps {
        let mut out = Overlaps::default();
        // (Overlaps are asked of a surface read from a file, one mesh.)
        let joined;
        let part = match &self.parts {
            crate::Parts::One(p) => &**p,
            crate::Parts::Pieces(_) => {
                let (points, triangles) = self.all();
                joined = crate::Part::new(points.to_vec(), triangles.to_vec());
                &joined
            }
        };
        let g = &part.grid;
        if g.nx == 0 {
            return out;
        }
        let bbox = |k: u32| {
            let c = part.corners(k);
            let lo = [
                c[0][0].min(c[1][0]).min(c[2][0]),
                c[0][1].min(c[1][1]).min(c[2][1]),
            ];
            let hi = [
                c[0][0].max(c[1][0]).max(c[2][0]),
                c[0][1].max(c[1][1]).max(c[2][1]),
            ];
            (lo, hi)
        };
        for j in 0..g.ny {
            for i in 0..g.nx {
                let items = g.cell_items(i, j);
                for (n, &a) in items.iter().enumerate() {
                    let (alo, ahi) = bbox(a);
                    for &b in &items[n + 1..] {
                        let (blo, bhi) = bbox(b);
                        if alo[0] >= bhi[0]
                            || blo[0] >= ahi[0]
                            || alo[1] >= bhi[1]
                            || blo[1] >= ahi[1]
                        {
                            continue;
                        }
                        // Each pair once: in the cell of the low corner of
                        // their boxes' common part.
                        let lo = [alo[0].max(blo[0]), alo[1].max(blo[1])];
                        if g.index(lo[0], 0, g.nx) != i || g.index(lo[1], 1, g.ny) != j {
                            continue;
                        }
                        let (ca, cb) = (part.corners(a), part.corners(b));
                        let poly = clip(ca.map(|p| [p[0], p[1]]), cb);
                        if poly.len() < 3 || area(&poly) <= TOUCHING {
                            continue;
                        }
                        let (dz, at) = poly
                            .iter()
                            .map(|p| ((plane(ca, p[0], p[1]) - plane(cb, p[0], p[1])).abs(), *p))
                            .fold((0.0f64, poly[0]), |m, v| if v.0 > m.0 { v } else { m });
                        out.pairs += 1;
                        if dz > tolerance {
                            out.differing += 1;
                        }
                        if out.worst_at.is_none() || dz > out.max_dz {
                            out.max_dz = dz;
                            out.worst_at = Some(at);
                        }
                        if out.at.len() < 5 {
                            let n = poly.len() as f64;
                            out.at.push([
                                poly.iter().map(|p| p[0]).sum::<f64>() / n,
                                poly.iter().map(|p| p[1]).sum::<f64>() / n,
                            ]);
                        }
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two triangles sharing an edge do not overlap; the same ground twice
    /// overlaps at the same heights; a deck above the ground overlaps with
    /// its height difference; a fold of a few millimetres stays under the
    /// tolerance.
    #[test]
    fn overlapping_triangles_are_found() {
        let square = |z: [f64; 4]| {
            (
                vec![
                    [0.0, 0.0, z[0]],
                    [10.0, 0.0, z[1]],
                    [10.0, 10.0, z[2]],
                    [0.0, 10.0, z[3]],
                ],
                vec![[0u32, 1, 2], [0, 2, 3]],
            )
        };
        let (p, t) = square([1.0, 2.0, 3.0, 4.0]);
        let one = Terrain::from_mesh(p, t).unwrap();
        assert!(one.overlaps(0.01).is_empty());
        // The same two triangles twice: two pairs, no height difference.
        let (p, mut t) = square([1.0, 2.0, 3.0, 4.0]);
        t.extend([[0u32, 1, 2], [0, 2, 3]]);
        let twice = Terrain::from_mesh(p, t).unwrap().overlaps(0.01);
        assert_eq!((twice.pairs, twice.differing), (2, 0), "{twice:?}");
        assert!(twice.max_dz < 1e-9);
        // A deck 6 m above half of the square, another mesh of points.
        let (mut p, t) = square([0.0; 4]);
        p.extend([[2.0, 2.0, 6.0], [8.0, 2.0, 6.0], [5.0, 8.0, 6.0]]);
        let mut t = t;
        t.push([4, 5, 6]);
        let deck = Terrain::from_mesh(p, t).unwrap().overlaps(0.01);
        assert_eq!(deck.differing, deck.pairs);
        assert!(deck.pairs >= 1);
        assert!((deck.max_dz - 6.0).abs() < 1e-9, "{deck:?}");
        let w = deck.words();
        assert!(
            w.contains("overlap in plan") && w.contains("6.000 m"),
            "{w}"
        );
        // 5 mm apart: found, under 1 cm.
        let (mut p, t) = square([0.0; 4]);
        p.extend([[2.0, 2.0, 0.005], [8.0, 2.0, 0.005], [5.0, 8.0, 0.005]]);
        let mut t = t;
        t.push([4, 5, 6]);
        let thin = Terrain::from_mesh(p, t).unwrap().overlaps(0.01);
        assert!(thin.pairs >= 1 && thin.differing == 0, "{thin:?}");
    }
}
