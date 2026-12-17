// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Contour lines of a terrain surface (O37 part 2): where each level (a
//! multiple of the interval) cuts the TIN's triangles, joined into lines.
//! Exact on the surface: a triangle is a plane, so the level crosses it
//! along a straight segment between two of its edges — nothing is
//! interpolated beyond the surface itself. A drawing only, never an input
//! to a check.
//!
//! A corner exactly at a level counts as above it, so a level touching a
//! corner from above draws nothing there and one along an edge is drawn
//! once. Segments are joined where they share an edge's crossing (or a
//! corner at the level); a line round a hill closes on its first point.
//!
//! Cost: linear in the triangles times the levels crossing each, then a
//! sort of the segments. Exit clauses: [`MAX_LEVELS`] levels and
//! [`MAX_SEGMENTS`] segments.

use std::collections::HashMap;

use crate::{Terrain, TerrainError};

/// The most levels one call draws (an interval too small for the
/// surface's height range is refused).
pub const MAX_LEVELS: i64 = 20_000;

/// The most segments one call makes (about 60 bytes each).
pub const MAX_SEGMENTS: usize = 20_000_000;

/// A contour line.
#[derive(Debug, Clone, PartialEq)]
pub struct Contour {
    /// Its level, m.
    pub z: f64,
    /// An index contour (every n-th level, drawn heavier and labelled).
    pub index: bool,
    /// Its points in plan (x, y, m); a closed line ends on its first.
    pub points: Vec<[f64; 2]>,
}

impl Contour {
    /// Whether it ends where it starts.
    pub fn closed(&self) -> bool {
        self.points.len() > 2 && self.points.first() == self.points.last()
    }

    /// Its plan extent: lowest x, y, highest x, y.
    pub fn extent(&self) -> [f64; 4] {
        let mut e = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        for p in &self.points {
            e = [
                e[0].min(p[0]),
                e[1].min(p[1]),
                e[2].max(p[0]),
                e[3].max(p[1]),
            ];
        }
        e
    }
}

/// A crossing's identity: an edge (its corners, lower first) or a corner
/// lying at the level.
fn edge_key(i: u32, j: u32) -> u64 {
    let (a, b) = if i < j { (i, j) } else { (j, i) };
    (u64::from(a) << 32) | u64::from(b)
}

fn corner_key(i: u32) -> u64 {
    (1 << 63) | u64::from(i)
}

/// A level's segment: its level index, the two crossings' keys and
/// places.
type Segment = (i64, u64, u64, [f64; 2], [f64; 2]);

impl Terrain {
    /// The contour lines every `interval` m (levels at its multiples),
    /// every `index_every`-th an index contour (0: none), lowest level
    /// first. `Err`: an interval not above 0, or more than
    /// [`MAX_LEVELS`] levels or [`MAX_SEGMENTS`] segments.
    pub fn contours(&self, interval: f64, index_every: u32) -> Result<Vec<Contour>, TerrainError> {
        if !(interval.is_finite() && interval > 0.0) {
            return Err(TerrainError::Degenerate(format!(
                "contour interval {interval}: a length above 0 m"
            )));
        }
        let Some((lo, hi)) = self.bounds() else {
            return Ok(Vec::new());
        };
        let (k0, k1) = ((lo[2] / interval).ceil(), (hi[2] / interval).floor());
        if k1 - k0 + 1.0 > MAX_LEVELS as f64 {
            return Err(TerrainError::Degenerate(format!(
                "contour interval {interval} m: {:.0} levels over the surface's heights \
                 {:.1}–{:.1} m, more than {MAX_LEVELS} — choose a larger interval",
                k1 - k0 + 1.0,
                lo[2],
                hi[2]
            )));
        }
        let level = |k: i64| k as f64 * interval;
        let mut segments: Vec<Segment> = Vec::new();
        let (pts, triangles) = self.all();
        for t in triangles {
            let z = t.map(|i| pts[i as usize][2]);
            let (zlo, zhi) = (z[0].min(z[1]).min(z[2]), z[0].max(z[1]).max(z[2]));
            let (ka, kb) = (
                (zlo / interval).ceil() as i64,
                (zhi / interval).floor() as i64,
            );
            for k in ka..=kb {
                let l = level(k);
                let above = z.map(|v| v >= l);
                if above == [true; 3] {
                    continue;
                }
                let mut cut = [(0u64, [0.0f64; 2]); 2];
                let mut n = 0;
                for e in 0..3 {
                    let (a, b) = (e, (e + 1) % 3);
                    if above[a] == above[b] {
                        continue;
                    }
                    let (pa, pb) = (pts[t[a] as usize], pts[t[b] as usize]);
                    // The corner at the level (the one above, exactly at
                    // it) is the crossing itself.
                    cut[n] = if z[a] == l {
                        (corner_key(t[a]), [pa[0], pa[1]])
                    } else if z[b] == l {
                        (corner_key(t[b]), [pb[0], pb[1]])
                    } else {
                        // From the lower-numbered corner, so both
                        // triangles of the edge place it alike.
                        let (p, q, zp, zq) = if t[a] < t[b] {
                            (pa, pb, z[a], z[b])
                        } else {
                            (pb, pa, z[b], z[a])
                        };
                        let s = (l - zp) / (zq - zp);
                        (
                            edge_key(t[a], t[b]),
                            [p[0] + s * (q[0] - p[0]), p[1] + s * (q[1] - p[1])],
                        )
                    };
                    n += 1;
                }
                if n == 2 && cut[0].0 != cut[1].0 {
                    segments.push((k, cut[0].0, cut[1].0, cut[0].1, cut[1].1));
                    if segments.len() > MAX_SEGMENTS {
                        return Err(TerrainError::Degenerate(format!(
                            "contour interval {interval} m: more than {MAX_SEGMENTS} segments \
                             — choose a larger interval"
                        )));
                    }
                }
            }
        }
        segments.sort_unstable_by_key(|s| (s.0, s.1.min(s.2), s.1.max(s.2)));
        // The same segment twice (a ridge or valley lying at a level, both
        // triangles below it): drawn once.
        segments.dedup_by_key(|s| (s.0, s.1.min(s.2), s.1.max(s.2)));
        let mut out = Vec::new();
        let mut start = 0;
        while start < segments.len() {
            let k = segments[start].0;
            let end = start + segments[start..].partition_point(|s| s.0 == k);
            for points in join(&segments[start..end]) {
                out.push(Contour {
                    z: level(k),
                    index: index_every > 0 && k.rem_euclid(i64::from(index_every)) == 0,
                    points,
                });
            }
            start = end;
        }
        Ok(out)
    }
}

/// The segments of one level joined into lines where they share a
/// crossing.
fn join(segments: &[Segment]) -> Vec<Vec<[f64; 2]>> {
    let mut at: HashMap<u64, Vec<usize>> = HashMap::with_capacity(segments.len() * 2);
    for (i, s) in segments.iter().enumerate() {
        at.entry(s.1).or_default().push(i);
        at.entry(s.2).or_default().push(i);
    }
    let mut used = vec![false; segments.len()];
    let mut out = Vec::new();
    // The next unused segment at `key` and its far end.
    let next = |used: &mut [bool], key: u64| -> Option<(u64, [f64; 2])> {
        let i = *at.get(&key)?.iter().find(|&&i| !used[i])?;
        used[i] = true;
        let s = &segments[i];
        Some(if s.1 == key { (s.2, s.4) } else { (s.1, s.3) })
    };
    for i in 0..segments.len() {
        if used[i] {
            continue;
        }
        used[i] = true;
        let s = &segments[i];
        let mut ahead = vec![s.3, s.4];
        let mut key = s.2;
        while let Some((k, p)) = next(&mut used, key) {
            ahead.push(p);
            key = k;
        }
        if key != s.1 {
            let mut behind = Vec::new();
            let mut key = s.1;
            while let Some((k, p)) = next(&mut used, key) {
                behind.push(p);
                key = k;
            }
            if !behind.is_empty() {
                behind.reverse();
                behind.extend(ahead);
                ahead = behind;
            }
        }
        out.push(ahead);
    }
    out
}

#[cfg(test)]
mod tests {
    use crate::Terrain;

    /// A cone: a peak at 10 m over a square at 0 m — every level a
    /// closed line round the peak, at the right distance; an index every
    /// 5th; the base at the level is drawn once (corners above).
    #[test]
    fn a_cone_has_closed_rings() {
        let mut pts = vec![[0.0, 0.0, 10.0]];
        let n = 16;
        for k in 0..n {
            let a = std::f64::consts::TAU * f64::from(k) / f64::from(n);
            pts.push([100.0 * a.cos(), 100.0 * a.sin(), 0.0]);
        }
        let tris: Vec<[u32; 3]> = (0..n).map(|k| [0, 1 + k, 1 + (k + 1) % n]).collect();
        let t = Terrain::from_mesh(pts, tris).unwrap();
        let c = t.contours(1.0, 5).unwrap();
        // Levels 1..=10 cut it; 0 lies at the base (corners above it: no
        // triangle lies below), 10 at the peak (a single corner).
        let levels: Vec<f64> = c.iter().map(|c| c.z).collect();
        assert_eq!(levels, (1..10).map(f64::from).collect::<Vec<_>>());
        for ring in &c {
            assert!(ring.closed(), "{} closed", ring.z);
            assert_eq!(ring.points.len(), 17);
            // On the cone's faces: at radius r(z) along the corners' rays.
            let r = 100.0 * (1.0 - ring.z / 10.0);
            let p = ring.points[0];
            assert!(
                (p[0].hypot(p[1]) - r).abs() < 1e-9,
                "{} at {r}",
                p[0].hypot(p[1])
            );
            assert_eq!(ring.index, ring.z == 5.0);
        }
        assert!(t.contours(0.0, 0).is_err());
        assert!(t.contours(1e-4, 0).is_err(), "too many levels");
    }

    /// A tilted plane: one straight open line per level, across; a level
    /// through corners joins at them.
    #[test]
    fn a_plane_has_straight_open_lines() {
        let mut pts = Vec::new();
        for i in 0..5 {
            for j in 0..5 {
                pts.push([f64::from(10 * i), f64::from(10 * j), f64::from(2 * i)]);
            }
        }
        let t = Terrain::from_xyz(&pts, None).unwrap();
        let c = t.contours(2.0, 0).unwrap();
        // Levels 0..=8; 0 along the lowest edge has nothing below it.
        for line in &c {
            assert!(!line.closed());
            assert!(
                line.points
                    .iter()
                    .all(|p| (p[0] - line.z * 5.0).abs() < 1e-9)
            );
            let (a, b) = (line.points[0][1], line.points.last().unwrap()[1]);
            assert!((a - b).abs() > 39.9, "{} spans the plane: {a}..{b}", line.z);
        }
        let levels: Vec<f64> = c.iter().map(|c| c.z).collect();
        assert_eq!(levels, vec![2.0, 4.0, 6.0, 8.0]);
    }
}
