// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A ground made in pieces (built 2026-12-17): squares of [`SIDE`] m, each
//! triangulated from the points within it and a [`border`] around it, so
//! that a ground is made where it is needed, on every core, and made again
//! only where a point changed.
//!
//! The pieces together are the Delaunay triangulation of all the points,
//! triangle by triangle, not something near it:
//!
//! - **Every triangle has one piece**, the one its centre lies in. With no
//!   side above the longest allowed, its corners lie within the border, so
//!   that the piece has it.
//! - **A triangle of a piece is one of the whole** where no point at all
//!   lies within the circle through its corners. Where the circle leaves
//!   the piece's points (flat triangles at the edge of the data), the
//!   points there are asked ([`Elsewhere`]): one inside, and the triangle
//!   is none of the whole. The test is exact (Shewchuk's predicates).
//! - **Four points and more on one circle**, with none inside, can be
//!   joined in several ways, all of them Delaunay. The points themselves
//!   decide which, not the order they come in (`joined`): the way that
//!   lies highest (over four points everywhere; over five and more the
//!   greatest volume, highest on the whole). For the distance down to the
//!   ground from something above it that is the safe side; for what is
//!   measured up from the ground (a tree's height) it is not (theory:
//!   terrain, the ground in pieces).
//! - **The corners of a triangle** begin with the first by x, then y, and
//!   go round to the left; the triangles of a piece are in the order of
//!   their corners. Heights are then the same to the last bit, whichever
//!   pieces were made, and when.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use robust::{Coord, incircle, orient2d};
use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation};

use crate::{Part, Terrain, TerrainError, Vertex};

/// The side of a piece, m (2026-12-17: measured on a line of 175 million
/// points, 108 pieces; a whole number of the squares LiDAR points are
/// stored in).
pub const SIDE: f64 = 1024.0;

/// The side of the squares points are looked up by, m.
const SQUARE: f64 = 64.0;

/// Which piece: its place in steps of [`SIDE`] from the origin.
pub type Key = (i64, i64);

type P = [f64; 3];

/// The piece a place lies in.
pub fn key_of(x: f64, y: f64) -> Key {
    let k = |v: f64| (v / SIDE).floor() as i64;
    (k(x), k(y))
}

/// How far around a piece its points are taken, m: the corners of a
/// triangle lie within 0.58 of its longest side from its centre.
pub fn border(max_edge: f64) -> f64 {
    1.2 * max_edge
}

/// The box of the points a piece is made from, with its border: lowest and
/// highest corner (the upper edges out).
pub fn reach(key: Key, max_edge: f64) -> ([f64; 2], [f64; 2]) {
    let b = border(max_edge);
    (
        [key.0 as f64 * SIDE - b, key.1 as f64 * SIDE - b],
        [(key.0 + 1) as f64 * SIDE + b, (key.1 + 1) as f64 * SIDE + b],
    )
}

/// A circle through three points, m: where its middle and its radius may
/// lie with the rounding, for looking up what may be within it. What lies
/// within is then told exactly.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Circle {
    /// The middle.
    pub middle: [f64; 2],
    /// The radius, with room for the rounding.
    pub radius: f64,
}

impl Circle {
    fn of([a, b, c]: [P; 3]) -> Self {
        let (bx, by) = (b[0] - a[0], b[1] - a[1]);
        let (cx, cy) = (c[0] - a[0], c[1] - a[1]);
        let d = 2.0 * (bx * cy - by * cx);
        let (b2, c2) = (bx * bx + by * by, cx * cx + cy * cy);
        let (ux, uy) = ((cy * b2 - by * c2) / d, (bx * c2 - cx * b2) / d);
        let r = ux.hypot(uy);
        // (Differences of neighbours are exact; their products are not, and
        // it shows all the more for a flat triangle.)
        let (b1, c1) = (b2.sqrt(), c2.sqrt());
        let off = 1.0e-14 * b1 * c1 / d.abs();
        Self {
            middle: [a[0] + ux, a[1] + uy],
            radius: r * (1.0 + off + 1.0e-12) + off * (b1 + c1) + 1.0e-3,
        }
    }

    /// Whether it may reach into the box `lo`–`hi`.
    pub fn meets(&self, lo: [f64; 2], hi: [f64; 2]) -> bool {
        let d = |k: usize| {
            (lo[k] - self.middle[k])
                .max(self.middle[k] - hi[k])
                .max(0.0)
        };
        let (x, y) = (d(0), d(1));
        x * x + y * y <= self.radius * self.radius
    }

    /// Whether it lies within the box `lo`–`hi`.
    fn within(&self, lo: [f64; 2], hi: [f64; 2]) -> bool {
        (0..2)
            .all(|k| self.middle[k] - self.radius >= lo[k] && self.middle[k] + self.radius < hi[k])
    }

    fn holds(&self, p: &P) -> bool {
        let (x, y) = (p[0] - self.middle[0], p[1] - self.middle[1]);
        x * x + y * y <= self.radius * self.radius
    }
}

/// The points beyond those a piece is made from.
pub trait Elsewhere {
    /// Hands every point of the whole that may lie within `circle` to
    /// `visit` (more of them, and the piece's own, do no harm), until it
    /// gives false.
    fn near(&mut self, circle: &Circle, visit: &mut dyn FnMut(P) -> bool) -> Result<(), String>;
}

/// Squares with points in them, found by a circle without a look at each.
#[derive(Debug, Clone, Default)]
pub struct Squares {
    side: f64,
    keys: Vec<(i64, i64)>,
    nodes: Vec<Node>,
}

/// Squares lying together, and their halves.
#[derive(Debug, Clone)]
struct Node {
    /// Their extent.
    lo: [i64; 2],
    hi: [i64; 2],
    /// Their places among all.
    keys: std::ops::Range<usize>,
    halves: Option<[usize; 2]>,
}

impl Squares {
    /// The squares `keys` (in steps of `side` m from the origin).
    pub fn new(side: f64, keys: impl IntoIterator<Item = (i64, i64)>) -> Self {
        let mut out = Self {
            side,
            keys: keys.into_iter().collect(),
            nodes: Vec::new(),
        };
        out.keys.sort_unstable();
        out.keys.dedup();
        if !out.keys.is_empty() {
            out.node(0, out.keys.len());
        }
        out
    }

    fn node(&mut self, from: usize, to: usize) -> usize {
        let part = &self.keys[from..to];
        let (mut lo, mut hi) = ([i64::MAX; 2], [i64::MIN; 2]);
        for k in part.iter() {
            lo = [lo[0].min(k.0), lo[1].min(k.1)];
            hi = [hi[0].max(k.0), hi[1].max(k.1)];
        }
        let at = self.nodes.len();
        self.nodes.push(Node {
            lo,
            hi,
            keys: from..to,
            halves: None,
        });
        if to - from > 8 {
            let part = &mut self.keys[from..to];
            if hi[0] - lo[0] >= hi[1] - lo[1] {
                part.sort_unstable();
            } else {
                part.sort_unstable_by_key(|k| (k.1, k.0));
            }
            let mid = from.midpoint(to);
            let halves = [self.node(from, mid), self.node(mid, to)];
            self.nodes[at].halves = Some(halves);
        }
        at
    }

    /// Hands the squares `circle` may reach into to `visit`, until it gives
    /// false.
    pub fn within(&self, circle: &Circle, visit: &mut dyn FnMut((i64, i64)) -> bool) {
        let meets = |lo: [i64; 2], hi: [i64; 2]| {
            circle.meets(
                lo.map(|v| v as f64 * self.side),
                hi.map(|v| (v + 1) as f64 * self.side),
            )
        };
        let mut open: Vec<usize> = (!self.nodes.is_empty()).then_some(0).into_iter().collect();
        while let Some(n) = open.pop() {
            let n = &self.nodes[n];
            if !meets(n.lo, n.hi) {
                continue;
            }
            if let Some([a, b]) = n.halves {
                open.extend([b, a]);
                continue;
            }
            for k in &self.keys[n.keys.clone()] {
                if meets([k.0, k.1], [k.0, k.1]) && !visit(*k) {
                    return;
                }
            }
        }
    }
}

/// One piece of a ground.
#[derive(Debug, Clone)]
pub struct Piece {
    /// Which.
    pub key: Key,
    pub(crate) part: Part,
    /// How many of its points lie in it: the first ones. The others are
    /// corners in the pieces beside it.
    own: usize,
    /// The circles that had points asked for elsewhere: a point come or
    /// gone within one of them, and the piece is to be made again.
    far: Vec<Circle>,
    /// Counted while it is held ([`held`]).
    counted: Counted,
}

/// The pieces held by the program now, and their bytes.
static HELD: (AtomicUsize, AtomicUsize) = (AtomicUsize::new(0), AtomicUsize::new(0));

/// How many pieces of a ground the program holds now, in any ground and by
/// anything (one let go by its ground and still held by a calculation that
/// runs on it counts), and their bytes.
pub fn held() -> (usize, usize) {
    (
        HELD.0.load(Ordering::Relaxed),
        HELD.1.load(Ordering::Relaxed),
    )
}

/// The bytes of a piece, in [`HELD`] while it is there.
#[derive(Debug)]
struct Counted(usize);

impl Counted {
    fn new(bytes: usize) -> Self {
        HELD.0.fetch_add(1, Ordering::Relaxed);
        HELD.1.fetch_add(bytes, Ordering::Relaxed);
        Self(bytes)
    }
}

impl Clone for Counted {
    fn clone(&self) -> Self {
        Self::new(self.0)
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        HELD.0.fetch_sub(1, Ordering::Relaxed);
        HELD.1.fetch_sub(self.0, Ordering::Relaxed);
    }
}

impl PartialEq for Piece {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
            && self.own == other.own
            && self.part.points == other.part.points
            && self.part.triangles == other.part.triangles
    }
}

impl Piece {
    /// Of its points (the first `own` lie in it), its triangles and its
    /// circles; what they were made in beyond their own size let go.
    fn of(
        key: Key,
        mut points: Vec<P>,
        own: usize,
        mut triangles: Vec<[u32; 3]>,
        mut far: Vec<Circle>,
    ) -> Self {
        points.shrink_to_fit();
        triangles.shrink_to_fit();
        far.shrink_to_fit();
        let part = Part::new(points, triangles);
        let counted = Counted::new(part.bytes() + std::mem::size_of_val(far.as_slice()));
        Self {
            key,
            part,
            own,
            far,
            counted,
        }
    }

    /// What it takes in memory, bytes.
    pub fn bytes(&self) -> usize {
        self.counted.0
    }

    /// A piece kept, from its [`Piece::points`], [`Piece::own`],
    /// [`Piece::triangles`] and [`Piece::far`]; none where they are none of
    /// a piece.
    pub fn kept(
        key: Key,
        points: Vec<P>,
        own: usize,
        triangles: Vec<[u32; 3]>,
        far: Vec<Circle>,
    ) -> Option<Self> {
        // (A point at no height, kept before 2026-12-24: made again.)
        let good = own <= points.len()
            && points.as_flattened().iter().all(|v| v.is_finite())
            && points.iter().all(|p| crate::is_height(p[2]))
            && triangles
                .as_flattened()
                .iter()
                .all(|k| (*k as usize) < points.len());
        good.then(|| Self::of(key, points, own, triangles, far))
    }

    /// How far its triangles reach beyond it, m.
    fn beyond(&self) -> f64 {
        let (lo, hi) = self.part.extent;
        let from = [self.key.0 as f64 * SIDE, self.key.1 as f64 * SIDE];
        if lo[0] > hi[0] {
            return 0.0;
        }
        (0..2)
            .map(|k| (from[k] - lo[k]).max(hi[k] - from[k] - SIDE))
            .fold(0.0, f64::max)
    }

    /// Its points, those lying in it first.
    pub fn points(&self) -> &[P] {
        &self.part.points
    }

    /// How many of its points lie in it.
    pub fn own(&self) -> usize {
        self.own
    }

    /// Its triangles (into its points).
    pub fn triangles(&self) -> &[[u32; 3]] {
        &self.part.triangles
    }

    /// The circles that had points asked for elsewhere.
    pub fn far(&self) -> &[Circle] {
        &self.far
    }
}

pub(crate) fn by_place(a: &P, b: &P) -> std::cmp::Ordering {
    a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1]))
}

/// The points in the order of x, then y; of those at one place the highest
/// (a height before a mark for "no data", [`crate::is_height`]).
pub(crate) fn in_order(points: &mut Vec<P>) {
    let height = |p: &P| crate::is_height(p[2]);
    points.sort_by(|a, b| {
        by_place(a, b)
            .then(height(b).cmp(&height(a)))
            .then(b[2].total_cmp(&a[2]))
    });
    points.dedup_by(|a, b| a[0] == b[0] && a[1] == b[1]);
}

fn flat(p: &P) -> Coord<f64> {
    Coord { x: p[0], y: p[1] }
}

/// Twice the area of a triangle in plan, its corners going round to the
/// left.
fn area2(a: &P, b: &P, c: &P) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn short(t: [&P; 3], longest2: f64) -> bool {
    (0..3).all(|k| {
        let (a, b) = (t[k], t[(k + 1) % 3]);
        (b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) <= longest2
    })
}

/// The triangles joining points on one circle, as places in `ring`. The
/// ring begins with the first by x, then y, and goes round to the left.
/// Of all ways: one leaving out the least for a side above the longest
/// (none, where it can be), and of those the highest: the greatest
/// volume under it (over four points nowhere below the other way; over
/// five and more highest on the whole, not at every place); on a plane,
/// where none is higher, the first met.
///
/// Cost: the cube of the points on the circle, nearly always four.
pub(crate) fn joined(ring: &[P], longest2: f64) -> Vec<[usize; 3]> {
    let n = ring.len();
    let z0 = ring[0][2];
    // (What is left out, then how low.)
    let worth = |i: usize, k: usize, j: usize| {
        let (a, b, c) = (&ring[i], &ring[k], &ring[j]);
        let area = area2(a, b, c).abs();
        let left = if short([a, b, c], longest2) {
            0.0
        } else {
            area
        };
        let high = area * ((a[2] - z0) + (b[2] - z0) + (c[2] - z0));
        (left, -high)
    };
    let add = |a: (f64, f64), b: (f64, f64)| (a.0 + b.0, a.1 + b.1);
    let less = |a: (f64, f64), b: (f64, f64)| a.0 < b.0 || (a.0 == b.0 && a.1 < b.1);
    if n == 3 {
        return vec![[0, 1, 2]];
    }
    if n == 4 {
        let one = add(worth(0, 1, 2), worth(0, 2, 3));
        let two = add(worth(0, 1, 3), worth(1, 2, 3));
        return if less(two, one) {
            vec![[0, 1, 3], [1, 2, 3]]
        } else {
            vec![[0, 1, 2], [0, 2, 3]]
        };
    }
    // The best way over the points from i to j, by its third corner.
    let mut best = vec![(0.0, 0.0); n * n];
    let mut third = vec![0usize; n * n];
    for width in 2..n {
        for i in 0..n - width {
            let j = i + width;
            let mut held: Option<(f64, f64)> = None;
            for k in i + 1..j {
                let w = add(add(best[i * n + k], best[k * n + j]), worth(i, k, j));
                if held.is_none_or(|h| less(w, h)) {
                    held = Some(w);
                    third[i * n + j] = k;
                }
            }
            best[i * n + j] = held.expect("a point between");
        }
    }
    let mut out = Vec::with_capacity(n - 2);
    let mut open = vec![(0, n - 1)];
    while let Some((i, j)) = open.pop() {
        if j - i < 2 {
            continue;
        }
        let k = third[i * n + j];
        out.push([i, k, j]);
        open.extend([(i, k), (k, j)]);
    }
    out
}

/// The points of a circle in the order [`joined`] takes them.
fn ring(points: &mut Vec<P>) {
    points.sort_unstable_by(by_place);
    points.dedup_by(|a, b| a[0] == b[0] && a[1] == b[1]);
    let first = points[0];
    // (From the first one every other lies to one side, and no two in one
    // direction: exact.)
    points[1..]
        .sort_unstable_by(|a, b| 0.0f64.total_cmp(&orient2d(flat(&first), flat(a), flat(b))));
}

/// The triangles of the points in order `points`, as corners: those `takes`
/// gives true for, of all of the Delaunay triangulation. With a `reach`
/// (the box the points are all the points of), a circle leaving it has the
/// points `elsewhere` asked, and is told in `far`.
fn triangles(
    points: &[P],
    longest2: f64,
    reach: Option<([f64; 2], [f64; 2])>,
    elsewhere: &mut dyn Elsewhere,
    takes: &dyn Fn([&P; 3]) -> bool,
    far: &mut Vec<Circle>,
) -> Result<Vec<[P; 3]>, TerrainError> {
    let vertices = points
        .iter()
        .enumerate()
        .map(|(k, p)| Vertex {
            position: Point2::new(p[0], p[1]),
            // (Its place among the points, not its height.)
            z: k as f64,
        })
        .collect();
    let tin = ConstrainedDelaunayTriangulation::<Vertex>::bulk_load(vertices)
        .map_err(|e| TerrainError::Degenerate(format!("{e:?}")))?;
    let faces: Vec<[u32; 3]> = tin
        .inner_faces()
        .map(|f| f.vertices().map(|v| v.data().z as u32))
        .collect();
    // (The outer face is number 0.)
    let corner = |k: u32| &points[k as usize];
    let mut up: Vec<u32> = (0..faces.len() as u32).collect();
    let find = |up: &mut [u32], mut i: u32| {
        while up[i as usize] != i {
            up[i as usize] = up[up[i as usize] as usize];
            i = up[i as usize];
        }
        i
    };
    let mut tied = false;
    for e in tin.undirected_edges() {
        let e = e.as_directed();
        let (Some(a), Some(b)) = (e.face().as_inner(), e.rev().face().as_inner()) else {
            continue;
        };
        let (a, b) = (a.fix().index() as u32 - 1, b.fix().index() as u32 - 1);
        let t = faces[a as usize];
        let ends = e.vertices().map(|v| v.data().z as u32);
        let Some(o) = faces[b as usize].into_iter().find(|v| !ends.contains(v)) else {
            continue;
        };
        let [p, q, r] = t.map(|k| flat(corner(k)));
        if incircle(p, q, r, flat(corner(o))) == 0.0 {
            let (a, b) = (find(&mut up, a), find(&mut up, b));
            up[a as usize] = b;
            tied = true;
        }
    }
    drop(tin);
    let mut out = Vec::new();
    // One circle: its corners (three, or all those on it seen here).
    let mut circle = |seen: &mut Vec<P>| -> Result<(), TerrainError> {
        if let Some((lo, hi)) = reach {
            let c = Circle::of([seen[0], seen[1], seen[2]]);
            if !c.within(lo, hi) {
                far.push(c);
                // (Counter-clockwise, so that inside is above zero.)
                let mut t = [flat(&seen[0]), flat(&seen[1]), flat(&seen[2])];
                if orient2d(t[0], t[1], t[2]) < 0.0 {
                    t.swap(1, 2);
                }
                let mut none = true;
                let here = |p: &P| (0..2).all(|k| p[k] >= lo[k] && p[k] < hi[k]);
                elsewhere
                    .near(&c, &mut |p| {
                        if here(&p) || !c.holds(&p) {
                            return true;
                        }
                        let v = incircle(t[0], t[1], t[2], flat(&p));
                        none = v <= 0.0;
                        if v == 0.0 {
                            seen.push(p);
                        }
                        none
                    })
                    .map_err(TerrainError::Degenerate)?;
                if !none {
                    return Ok(());
                }
            }
        }
        ring(seen);
        for t in joined(seen, longest2) {
            let t = from_first(t.map(|k| seen[k]));
            let r = [&t[0], &t[1], &t[2]];
            if short(r, longest2) && takes(r) {
                out.push(t);
            }
        }
        Ok(())
    };
    let mut seen: Vec<P> = Vec::new();
    if tied {
        let mut groups: Vec<(u32, u32)> = (0..faces.len() as u32)
            .map(|i| (find(&mut up, i), i))
            .collect();
        groups.sort_unstable();
        for g in groups.chunk_by(|a, b| a.0 == b.0) {
            seen.clear();
            for (_, i) in g {
                seen.extend(faces[*i as usize].map(|k| *corner(k)));
            }
            if g.len() == 1 && !single(&seen, longest2, takes) {
                continue;
            }
            circle(&mut seen)?;
        }
    } else {
        for f in &faces {
            seen.clear();
            seen.extend(f.map(|k| *corner(k)));
            if single(&seen, longest2, takes) {
                circle(&mut seen)?;
            }
        }
    }
    Ok(out)
}

/// A triangle's corners going round to the left, the first by x, then y,
/// in front.
fn from_first(mut t: [P; 3]) -> [P; 3] {
    let first = (0..3)
        .min_by(|a, b| by_place(&t[*a], &t[*b]))
        .expect("three corners");
    t.rotate_left(first);
    t
}

/// Whether a triangle alone on its circle here is to be looked at. (With
/// further points on the circle elsewhere too: of its three corners there
/// is one triangle only.)
fn single(t: &[P], longest2: f64, takes: &dyn Fn([&P; 3]) -> bool) -> bool {
    let [a, b, c] = from_first([t[0], t[1], t[2]]);
    short([&a, &b, &c], longest2) && takes([&a, &b, &c])
}

/// The piece a triangle belongs to ([`from_first`]): its centre's.
fn piece_of([a, b, c]: [&P; 3]) -> Key {
    key_of((a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0)
}

/// Points and triangles (into them) of corners: `points` in order, and the
/// corners that are none of them after.
fn indexed(mut points: Vec<P>, corners: Vec<[P; 3]>) -> (Vec<P>, Vec<[u32; 3]>) {
    let own = points.len();
    let place = |among: &[P], p: &P| among.binary_search_by(|q| by_place(q, p)).ok();
    let mut beside: Vec<P> = corners
        .as_flattened()
        .iter()
        .filter(|p| place(&points, p).is_none())
        .copied()
        .collect();
    in_order(&mut beside);
    let mut triangles: Vec<[u32; 3]> = corners
        .iter()
        .map(|t| {
            t.map(|p| {
                place(&points, &p)
                    .or_else(|| place(&beside, &p).map(|k| own + k))
                    .expect("a corner is a point") as u32
            })
        })
        .collect();
    triangles.sort_unstable();
    points.extend(beside);
    (points, triangles)
}

/// The piece `key` of the ground of the points of which `points` are all
/// those within its [`reach`] (others do no harm; of those at one place
/// the first is kept), without sides above `max_edge` m.
///
/// Cost: about 1 s per million points. No exit clause of its own: a piece
/// holds at most some million points.
pub fn make(
    key: Key,
    mut points: Vec<P>,
    max_edge: f64,
    elsewhere: &mut dyn Elsewhere,
) -> Result<Piece, TerrainError> {
    let (lo, hi) = reach(key, max_edge);
    points.retain(|p| (0..2).all(|k| p[k] >= lo[k] && p[k] < hi[k]));
    in_order(&mut points);
    let mut far = Vec::new();
    let mut corners = if points.len() < 3 {
        Vec::new()
    } else {
        triangles(
            &points,
            max_edge * max_edge,
            Some((lo, hi)),
            elsewhere,
            &|t| piece_of(t) == key,
            &mut far,
        )?
    };
    // A point at no height is a hole ([`crate::is_height`]).
    corners.retain(|t| t.iter().all(|p| crate::is_height(p[2])));
    points.retain(|p| key_of(p[0], p[1]) == key && crate::is_height(p[2]));
    let own = points.len();
    let (points, triangles) = indexed(points, corners);
    Ok(Piece::of(key, points, own, triangles, far))
}

/// No points elsewhere.
struct Nowhere;

impl Elsewhere for Nowhere {
    fn near(&mut self, _: &Circle, _: &mut dyn FnMut(P) -> bool) -> Result<(), String> {
        Ok(())
    }
}

/// The points and triangles of all of `points` at once, in the order and
/// with the corners the pieces have them.
pub(crate) fn whole(
    mut points: Vec<P>,
    max_edge: Option<f64>,
) -> Result<(Vec<P>, Vec<[u32; 3]>), TerrainError> {
    in_order(&mut points);
    let longest2 = max_edge.map_or(f64::INFINITY, |e| e * e);
    let corners = triangles(
        &points,
        longest2,
        None,
        &mut Nowhere,
        &|_| true,
        &mut Vec::new(),
    )?;
    Ok(indexed(points, corners))
}

/// Points held in memory, by squares.
struct Held<'a> {
    points: &'a [P],
    at: &'a HashMap<(i64, i64), Vec<u32>>,
    squares: &'a Squares,
}

impl Elsewhere for Held<'_> {
    fn near(&mut self, circle: &Circle, visit: &mut dyn FnMut(P) -> bool) -> Result<(), String> {
        self.squares.within(circle, &mut |k| {
            self.at[&k].iter().all(|&i| visit(self.points[i as usize]))
        });
        Ok(())
    }
}

/// Every piece of the ground of `points`, made on every core.
pub fn of_points(points: &[P], max_edge: f64) -> Result<Vec<Arc<Piece>>, TerrainError> {
    if let Some(p) = points.iter().find(|p| !p.iter().all(|v| v.is_finite())) {
        return Err(TerrainError::Degenerate(format!(
            "point {p:?} is not finite"
        )));
    }
    let mut at: HashMap<(i64, i64), Vec<u32>> = HashMap::new();
    let mut near: HashMap<Key, Vec<u32>> = HashMap::new();
    let b = border(max_edge);
    for (i, p) in (0u32..).zip(points) {
        let square = |v: f64| (v / SQUARE).floor() as i64;
        at.entry((square(p[0]), square(p[1]))).or_default().push(i);
        let (from, to) = (key_of(p[0] - b, p[1] - b), key_of(p[0] + b, p[1] + b));
        for x in from.0..=to.0 {
            for y in from.1..=to.1 {
                near.entry((x, y)).or_default().push(i);
            }
        }
    }
    let squares = Squares::new(SQUARE, at.keys().copied());
    let mut keys: Vec<Key> = near.keys().copied().collect();
    keys.sort_unstable();
    on_every_core(&keys, |key| {
        let own = near[key].iter().map(|&i| points[i as usize]).collect();
        let mut elsewhere = Held {
            points,
            at: &at,
            squares: &squares,
        };
        make(*key, own, max_edge, &mut elsewhere).map(Arc::new)
    })
}

/// The helper shared by the crates above the ground: work over every core
/// (code review 2026-12-20, C1), [`ohl_core::parallel::on_every_core`].
pub use ohl_core::parallel::on_every_core;

/// Makes a piece when it is asked for.
pub trait Make: Send + Sync {
    /// The piece `key`, the same whenever it is made.
    fn make(&self, key: Key) -> Result<Arc<Piece>, String>;
    /// Several were made: what is to be done after that.
    fn made(&self) {}
}

/// How often a piece asked for could not be made, in this program, and why
/// the last time.
static FAILED: Mutex<(usize, String)> = Mutex::new((0, String::new()));

/// How often a piece of a ground asked for could not be made (the project
/// file gone, say), and why the last time. What was worked out meanwhile
/// took the piece for a place without ground: it is to be refused.
pub fn failures() -> (usize, String) {
    FAILED.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The pieces of a ground, those made and those to be made when asked.
pub struct Set {
    /// In order.
    keys: Vec<Key>,
    at: HashMap<Key, u32>,
    /// The number of its first triangle, and the piece.
    slots: Vec<OnceLock<(usize, Arc<Piece>)>>,
    /// Held while a piece is made, so that it is made once.
    making: Vec<Mutex<()>>,
    /// Why no more pieces may be made ([`Terrain::close`]).
    closed: OnceLock<String>,
    /// The number the next piece's triangles begin with.
    next: AtomicUsize,
    /// How far its triangles reach beyond a piece at most, m.
    beyond: f64,
    make: Option<Arc<dyn Make>>,
    /// Which ground it is: its own number, kept by a copy keeping some of
    /// its pieces ([`Terrain::same_ground`]).
    ground: u64,
}

/// The number of the next ground in pieces ([`Set::ground`]).
static GROUNDS: AtomicU64 = AtomicU64::new(1);

impl std::fmt::Debug for Set {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} pieces, {} there", self.len(), self.there().count())
    }
}

impl Set {
    fn new(mut keys: Vec<Key>, beyond: f64, make: Option<Arc<dyn Make>>) -> Self {
        keys.sort_unstable();
        keys.dedup();
        Self {
            at: (0..).zip(&keys).map(|(i, k)| (*k, i)).collect(),
            slots: keys.iter().map(|_| OnceLock::new()).collect(),
            making: keys.iter().map(|_| Mutex::new(())).collect(),
            closed: OnceLock::new(),
            keys,
            next: AtomicUsize::new(0),
            beyond,
            make,
            ground: GROUNDS.fetch_add(1, Ordering::Relaxed),
        }
    }

    fn put(&self, i: usize, piece: Arc<Piece>) -> &(usize, Arc<Piece>) {
        self.slots[i].get_or_init(|| {
            let n = piece.part.triangles.len();
            (self.next.fetch_add(n, Ordering::Relaxed), piece)
        })
    }

    pub(crate) fn len(&self) -> usize {
        self.keys.len()
    }

    /// The pieces there, in order.
    pub(crate) fn there(&self) -> impl Iterator<Item = &Arc<Piece>> {
        self.slots.iter().filter_map(|s| s.get().map(|p| &p.1))
    }

    /// Piece `i` and the number of its first triangle: made where it is
    /// not there; where it cannot be made, empty, and [`failures`] says it.
    pub(crate) fn part(&self, i: usize) -> (usize, &Part) {
        static NONE: OnceLock<Part> = OnceLock::new();
        let held = self.slots[i].get().or_else(|| {
            let e = match self.made(i)? {
                Ok(p) => return Some(p),
                Err(e) => e,
            };
            let mut f = FAILED.lock().unwrap_or_else(|e| e.into_inner());
            *f = (f.0 + 1, e);
            None
        });
        match held {
            Some((first, p)) => (*first, &p.part),
            None => (0, NONE.get_or_init(|| Part::new(Vec::new(), Vec::new()))),
        }
    }

    /// Piece `i`, made where it is not there; none where nothing makes it.
    fn made(&self, i: usize) -> Option<Result<&(usize, Arc<Piece>), String>> {
        let make = self.make.as_ref()?;
        let _one = self.making[i].lock().unwrap_or_else(|e| e.into_inner());
        if let Some(p) = self.slots[i].get() {
            return Some(Ok(p));
        }
        if let Some(why) = self.closed.get() {
            return Some(Err(why.clone()));
        }
        Some(make.make(self.keys[i]).map(|p| self.put(i, p)))
    }

    /// These pieces with only those there that `keep` says (by their
    /// place): the others to be made again when asked, by the same maker.
    fn keeping(&self, keep: &dyn Fn(Key) -> bool) -> Self {
        let mut out = Self::new(self.keys.clone(), self.beyond, self.make.clone());
        out.ground = self.ground;
        if let Some(why) = self.closed.get() {
            let _ = out.closed.set(why.clone());
        }
        for (i, s) in self.slots.iter().enumerate() {
            if let Some((_, p)) = s.get()
                && keep(self.keys[i])
            {
                out.put(i, p.clone());
            }
        }
        out
    }

    /// Makes every piece not there, on every core.
    pub(crate) fn make_all(&self) {
        if self.make.is_some() && self.slots.iter().any(|s| s.get().is_none()) {
            let _ = self.make_these(&self.keys, &|| true);
        }
    }

    fn make_these(&self, keys: &[Key], goes_on: &(dyn Fn() -> bool + Sync)) -> Result<(), String> {
        let Some(make) = &self.make else {
            return Ok(());
        };
        let missing: Vec<usize> = keys
            .iter()
            .filter_map(|k| self.at.get(k))
            .map(|i| *i as usize)
            .filter(|i| self.slots[*i].get().is_none())
            .collect();
        on_every_core(&missing, |i| {
            if !goes_on() {
                return Err(crate::progress::STOPPED.to_owned());
            }
            self.made(*i).map_or(Ok(()), |p| p.map(|_| ()))
        })?;
        if !missing.is_empty() {
            make.made();
        }
        Ok(())
    }

    /// The box in plan no triangle of any piece lies outside of.
    pub(crate) fn reaches(&self) -> Option<([f64; 2], [f64; 2])> {
        let mut keys = self.keys.iter().map(|k| [k.0, k.1]);
        let first = keys.next()?;
        let (lo, hi) = keys.fold((first, first), |(lo, hi), k| {
            (
                [0, 1].map(|i| lo[i].min(k[i])),
                [0, 1].map(|i| hi[i].max(k[i])),
            )
        });
        let b = self.beyond;
        Some((
            lo.map(|k| k as f64 * SIDE - b),
            hi.map(|k| (k + 1) as f64 * SIDE + b),
        ))
    }

    /// The pieces whose triangles may come within the box `lo`–`hi`, in
    /// order.
    pub(crate) fn near(&self, lo: [f64; 2], hi: [f64; 2]) -> Vec<usize> {
        let b = self.beyond;
        let (from, to) = (key_of(lo[0] - b, lo[1] - b), key_of(hi[0] + b, hi[1] + b));
        let steps = |a: i64, b: i64| b.saturating_sub(a).saturating_add(1) as usize;
        let mut out: Vec<usize> =
            if steps(from.0, to.0).saturating_mul(steps(from.1, to.1)) > self.len() {
                (0..self.len())
                    .filter(|&i| {
                        let k = self.keys[i];
                        (from.0..=to.0).contains(&k.0) && (from.1..=to.1).contains(&k.1)
                    })
                    .collect()
            } else {
                // (In the order of the keys: by the first, then the second.)
                (from.0..=to.0)
                    .flat_map(|x| (from.1..=to.1).map(move |y| (x, y)))
                    .filter_map(|k| self.at.get(&k).map(|i| *i as usize))
                    .collect()
            };
        out.shrink_to_fit();
        out
    }

    /// The piece with the triangle numbered `k`, and the number of its
    /// first.
    ///
    /// # Panics
    /// Where there is none.
    pub(crate) fn holding(&self, k: usize) -> (usize, &Part) {
        let holds = |s: &OnceLock<(usize, Arc<Piece>)>| {
            s.get()
                .is_some_and(|(f, p)| *f <= k && k < f + p.part.triangles.len())
        };
        // (Numbered in order where all were there at once.)
        let i = self
            .slots
            .partition_point(|s| s.get().is_none_or(|(f, _)| *f <= k))
            .saturating_sub(1);
        let s = self
            .slots
            .get(i)
            .filter(|s| holds(s))
            .or_else(|| self.slots.iter().find(|s| holds(s)))
            .and_then(OnceLock::get)
            .expect("a triangle of this ground");
        (s.0, &s.1.part)
    }
}

impl Terrain {
    /// The ground of `pieces` (those of one ground; in any order).
    pub fn of_pieces(pieces: Vec<Arc<Piece>>) -> Result<Self, TerrainError> {
        if pieces.iter().all(|p| p.part.triangles.is_empty()) {
            let n: usize = pieces.iter().map(|p| p.own).sum();
            return Err(TerrainError::Degenerate(format!(
                "{n} distinct points do not span a surface (need three not on a line)"
            )));
        }
        Ok(Self::with(pieces, None))
    }

    /// The ground of the pieces `keys` with sides up to `max_edge` m, each
    /// made by `make` when it is first asked about; `held`: those of it
    /// there already.
    pub fn asked(
        keys: Vec<Key>,
        max_edge: f64,
        make: Arc<dyn Make>,
        held: Vec<Arc<Piece>>,
    ) -> Self {
        Self::with(held, Some((keys, max_edge, make)))
    }

    fn with(mut held: Vec<Arc<Piece>>, asked: Option<(Vec<Key>, f64, Arc<dyn Make>)>) -> Self {
        held.sort_by_key(|p| p.key);
        let set = match asked {
            // (A corner lies within 0.58 of the longest side from the
            // centre, which lies in the piece.)
            Some((keys, e, make)) => Set::new(keys, 0.6 * e + crate::BESIDE, Some(make)),
            None => {
                let beyond = held.iter().map(|p| p.beyond()).fold(0.0, f64::max);
                let keys = held.iter().map(|p| p.key).collect();
                Set::new(keys, beyond + crate::BESIDE, None)
            }
        };
        for p in held {
            if let Some(i) = set.at.get(&p.key) {
                set.put(*i as usize, p);
            }
        }
        Self::of(crate::Parts::Pieces(Arc::new(set)))
    }

    /// Makes those of the pieces `keys` that are not there, on every core;
    /// `goes_on` is asked before each: stopped when it gives false.
    pub fn prepare(&self, keys: &[Key], goes_on: &(dyn Fn() -> bool + Sync)) -> Result<(), String> {
        match &self.parts {
            crate::Parts::One(_) => Ok(()),
            crate::Parts::Pieces(s) => s.make_these(keys, goes_on),
        }
    }

    /// The pieces, there or not, whose triangles may come within one of the
    /// boxes (lowest and highest corner), each once, in order (none for a
    /// surface made otherwise).
    pub fn keys_near(&self, boxes: &[([f64; 2], [f64; 2])]) -> Vec<Key> {
        let crate::Parts::Pieces(s) = &self.parts else {
            return Vec::new();
        };
        let near: std::collections::BTreeSet<usize> =
            boxes.iter().flat_map(|b| s.near(b.0, b.1)).collect();
        near.into_iter().map(|i| s.keys[i]).collect()
    }

    /// Those of the pieces `keys` that are still to be made.
    pub fn missing(&self, keys: &[Key]) -> Vec<Key> {
        let crate::Parts::Pieces(s) = &self.parts else {
            return Vec::new();
        };
        keys.iter()
            .filter(|k| {
                s.at.get(k)
                    .is_some_and(|i| s.slots[*i as usize].get().is_none())
            })
            .copied()
            .collect()
    }

    /// The points of the parts near the boxes, part by part, each once:
    /// more than lie in them.
    pub fn points_near(&self, boxes: &[([f64; 2], [f64; 2])]) -> Vec<&[[f64; 3]]> {
        match &self.parts {
            crate::Parts::One(p) => vec![&p.points],
            crate::Parts::Pieces(s) => self
                .keys_near(boxes)
                .iter()
                .filter_map(|k| {
                    let i = s.at[k] as usize;
                    s.part(i);
                    s.slots[i].get().map(|(_, p)| &p.points()[..p.own()])
                })
                .collect(),
        }
    }

    /// The points of the parts there that may lie in the box `lo`–`hi`, part
    /// by part, each once: more than lie in it. For drawing: no piece is
    /// made for it.
    pub fn points_there(&self, lo: [f64; 2], hi: [f64; 2]) -> Vec<&[[f64; 3]]> {
        match &self.parts {
            crate::Parts::One(p) => vec![&p.points],
            crate::Parts::Pieces(s) => (s.near(lo, hi).into_iter())
                .filter_map(|i| s.slots[i].get().map(|(_, p)| &p.points()[..p.own()]))
                .collect(),
        }
    }

    /// No piece is made any more, for the reason `why`: what it would be
    /// made from is no longer that of the others. A piece asked for and
    /// not there counts as failed ([`failures`]).
    pub fn close(&self, why: &str) {
        if let crate::Parts::Pieces(s) = &self.parts {
            let _ = s.closed.set(why.to_owned());
        }
    }

    /// The number of a ground in pieces: that of its copies keeping some of
    /// them ([`Terrain::keeping`]) and of no other; none for a surface made
    /// otherwise. What was worked out on one of them holds for the others
    /// ([`Terrain::same_ground`]).
    pub fn ground_number(&self) -> Option<u64> {
        match &self.parts {
            crate::Parts::One(_) => None,
            crate::Parts::Pieces(s) => Some(s.ground),
        }
    }

    /// Its pieces that are there, in the order of their places (none for a
    /// surface made otherwise).
    pub fn pieces(&self) -> Vec<Arc<Piece>> {
        match &self.parts {
            crate::Parts::One(_) => Vec::new(),
            crate::Parts::Pieces(s) => s.there().cloned().collect(),
        }
    }

    /// This ground with only those of its pieces there that `keep` says (by
    /// their place, [`key_of`]), the others let go (decided 2026-12-20: a
    /// piece some 8.6 MB): made again when asked about, by the same maker,
    /// the same to the last bit. None for a ground not made piece by piece
    /// when asked (nothing would make them again). Its triangles are
    /// numbered anew: what holds numbers of this one holds this one.
    pub fn keeping(&self, keep: &dyn Fn(Key) -> bool) -> Option<Self> {
        match &self.parts {
            crate::Parts::Pieces(s) if s.make.is_some() => {
                Some(Self::of(crate::Parts::Pieces(Arc::new(s.keeping(keep)))))
            }
            _ => None,
        }
    }

    /// Whether `other` is this ground: the same, or a copy of it keeping
    /// some of its pieces ([`Terrain::keeping`]), which answers as it does
    /// everywhere, to the last bit.
    pub fn same_ground(&self, other: &Terrain) -> bool {
        std::ptr::eq(self, other)
            || matches!(
                (&self.parts, &other.parts),
                (crate::Parts::Pieces(a), crate::Parts::Pieces(b)) if a.ground == b.ground
            )
    }

    /// Whether a piece may still have to be made.
    pub fn is_part(&self) -> bool {
        match &self.parts {
            crate::Parts::One(_) => false,
            crate::Parts::Pieces(s) => {
                s.make.is_some() && s.slots.iter().any(|p| p.get().is_none())
            }
        }
    }

    /// The height at (x, y) on the pieces there, none made for it, and
    /// whether it is certain: what [`Terrain::height`] says, to the bit.
    /// Not certain where a piece it would look at first is not made yet
    /// (then, where none of those there has ground, none).
    pub fn height_there(&self, x: f64, y: f64) -> (Option<f64>, bool) {
        let crate::Parts::Pieces(s) = &self.parts else {
            return (self.height(x, y), true);
        };
        let mut certain = true;
        for i in s.near([x, y], [x, y]) {
            match s.slots[i].get() {
                Some((_, p)) => {
                    if p.part.meets([x, y], [x, y])
                        && let Some(z) = p.part.height(x, y)
                    {
                        return (Some(z), certain);
                    }
                }
                None => certain &= s.make.is_none(),
            }
        }
        (None, certain)
    }

    /// Whether every piece with ground in the box from `lo` to `hi` (in
    /// plan) is there: nothing asked within it makes one.
    pub fn there_within(&self, lo: [f64; 2], hi: [f64; 2]) -> bool {
        match &self.parts {
            crate::Parts::One(_) => true,
            crate::Parts::Pieces(s) => {
                s.make.is_none() || s.near(lo, hi).iter().all(|&i| s.slots[i].get().is_some())
            }
        }
    }

    /// The pieces with ground in the box from `lo` to `hi` (in plan) made
    /// where they are not there.
    pub fn make_within(&self, lo: [f64; 2], hi: [f64; 2]) {
        self.parts_near(lo, hi);
    }

    /// What of the ground is there now, for drawing: it makes no piece, and
    /// where one is missing it has no ground. Never for a result.
    pub fn there(&self) -> Self {
        match &self.parts {
            crate::Parts::One(_) => self.clone(),
            crate::Parts::Pieces(s) if s.make.is_none() => self.clone(),
            crate::Parts::Pieces(_) => Self::with(self.pieces(), None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A piece counts its own bytes while anything holds it, and holds none
    /// beyond them.
    #[test]
    fn a_piece_counts_what_it_holds() {
        let mut n = noise(5);
        let points: Vec<P> = (0..20_000)
            .map(|_| [n() * 1500.0, n() * 1500.0, 400.0 + n()])
            .collect();
        let pieces = of_points(&points, 50.0).unwrap();
        for p in &pieces {
            let part = &p.part;
            assert_eq!(part.points.capacity(), part.points.len());
            assert_eq!(part.triangles.capacity(), part.triangles.len());
            let least = 24 * p.points().len() + 12 * p.triangles().len();
            assert!(p.bytes() >= least && p.bytes() < 3 * least + 100_000);
        }
        // (Other tests hold pieces too.)
        let of_these: usize = pieces.iter().map(|p| p.bytes()).sum();
        assert!(held().0 >= pieces.len() && held().1 >= of_these);
    }

    /// The points there near a box are given without a piece made for
    /// them, each once.
    #[test]
    fn points_there_make_no_piece() {
        struct None;
        impl Make for None {
            fn make(&self, _: Key) -> Result<Arc<Piece>, String> {
                panic!("a piece made")
            }
        }
        let mut n = noise(9);
        let points: Vec<P> = (0..3000)
            .map(|_| [n() * 3000.0, n() * 3000.0, 400.0 + n()])
            .collect();
        let mut pieces = of_points(&points, 200.0).unwrap();
        let keys: Vec<Key> = pieces.iter().map(|p| p.key).collect();
        let all = Terrain::of_pieces(pieces.clone()).unwrap();
        let every: usize = (all.points_there([-1e4; 2], [1e4; 2]).iter())
            .map(|p| p.len())
            .sum();
        assert_eq!(every, all.num_points());
        let gone = pieces.remove(0);
        let some = Terrain::asked(keys, 200.0, Arc::new(None), pieces);
        let there: usize = (some.points_there([-1e4; 2], [1e4; 2]).iter())
            .map(|p| p.len())
            .sum();
        assert_eq!(there, every - gone.own());
        // Of a small box only the pieces beside it.
        let few = some.points_there([2900.0; 2], [2910.0; 2]);
        assert!(!few.is_empty() && few.iter().map(|p| p.len()).sum::<usize>() < there);
    }

    /// Numbers that look random, the same every time.
    fn noise(seed: u64) -> impl FnMut() -> f64 {
        let mut s = seed;
        move || {
            s = s
                .wrapping_mul(0x5851_F42D_4C95_7F2D)
                .wrapping_add(0x1405_7B7E_F767_814F);
            ((s >> 33) as f64) / f64::from(1u32 << 31)
        }
    }

    fn shuffled(mut points: Vec<P>, seed: u64) -> Vec<P> {
        let mut n = noise(seed);
        for i in (1..points.len()).rev() {
            points.swap(i, (n() * (i + 1) as f64) as usize);
        }
        points
    }

    type Corners = Vec<[[u64; 3]; 3]>;

    /// Its triangles as corners, bit by bit.
    fn corners(points: &[P], triangles: &[[u32; 3]]) -> Corners {
        let mut out: Corners = triangles
            .iter()
            .map(|t| t.map(|k| points[k as usize].map(f64::to_bits)))
            .collect();
        out.sort_unstable();
        out
    }

    /// The ground made in pieces, checked against the one triangulated at
    /// once: the same triangles with the same corners, and the same heights
    /// to the last bit, whatever order the points came in.
    fn same_as_at_once(points: &[P], max_edge: f64) -> Terrain {
        let pieces = of_points(points, max_edge).unwrap();
        let (p, t) = whole(points.to_vec(), Some(max_edge)).unwrap();
        let ground = Terrain::of_pieces(pieces.clone()).unwrap();
        let at_once = corners(&p, &t);
        assert_eq!(corners(ground.points(), ground.triangles()), at_once);
        assert_eq!(ground.num_points(), p.len());
        assert_eq!(ground.points().len(), p.len(), "no corner twice");
        assert_eq!(
            of_points(&shuffled(points.to_vec(), 7), max_edge).unwrap(),
            pieces
        );
        // One triangle over each place: none missing, none twice.
        let area = |c: &[P; 3]| area2(&c[0], &c[1], &c[2]);
        let mut sum = 0.0;
        ground.each_triangle(|_, c| {
            assert!(area(&c) > 0.0, "round to the left");
            sum += area(&c);
        });
        let all: f64 = t.iter().map(|t| area(&t.map(|k| p[k as usize]))).sum();
        assert!((sum - all).abs() < 1e-6 * all);
        ground
    }

    /// A regular grid: four points of every cell on one circle, over the
    /// borders of the pieces too. Each cell takes its higher diagonal.
    #[test]
    fn a_regular_grid_takes_the_higher_diagonals() {
        let mut z = noise(3);
        let step = 8.0;
        let n = 150i64;
        let from = -60i64;
        let mut heights = HashMap::new();
        let mut points = Vec::new();
        for i in from..from + n {
            for j in from..from + n {
                let h = 400.0 + 3.0 * z();
                heights.insert((i, j), h);
                points.push([i as f64 * step, j as f64 * step, h]);
            }
        }
        let g = same_as_at_once(&points, 50.0);
        assert!(g.pieces().len() >= 4, "{}", g.pieces().len());
        assert_eq!(g.num_triangles() as i64, 2 * (n - 1) * (n - 1));
        for i in from..from + n - 1 {
            for j in from..from + n - 1 {
                let h = |a: i64, b: i64| heights[&(i + a, j + b)];
                let higher = (h(0, 0) + h(1, 1)).max(h(1, 0) + h(0, 1)) / 2.0;
                let at = |v: i64| (v as f64 + 0.5) * step;
                let got = g.height(at(i), at(j)).unwrap();
                assert!((got - higher).abs() < 1e-9, "{got} {higher}");
            }
        }
        // Every third piece alone: the same heights to the last bit, and no
        // ground where its pieces are missing.
        let some: Vec<_> = g.pieces().iter().step_by(3).cloned().collect();
        let part = Terrain::of_pieces(some).unwrap();
        let (mut there, mut beyond) = (0, 0);
        for i in 0..4000 {
            let (x, y) = (
                f64::from(i % 63) * 17.0 - 400.0,
                f64::from(i / 63) * 16.0 - 400.0,
            );
            match part.height(x, y) {
                Some(z) => {
                    assert_eq!(Some(z.to_bits()), g.height(x, y).map(f64::to_bits));
                    there += 1;
                }
                None => beyond += 1,
            }
        }
        assert!(there > 100 && beyond > 100, "{there} {beyond}");
    }

    /// Points along a bent line, as LiDAR is kept: flat triangles at its
    /// edges have circles reaching over other parts of it.
    #[test]
    fn a_bent_corridor_in_pieces_is_the_one_at_once() {
        let mut n = noise(11);
        let mut points = Vec::new();
        for k in 0..14_000 {
            // A line of 6 km going round in three quarters of a circle.
            let s = f64::from(k) / 14_000.0 * 4.7;
            let r = 1300.0 + 110.0 * (n() - 0.5);
            let cm = |v: f64| (v * 100.0).round() / 100.0;
            points.push([
                cm(2_600_000.0 + r * s.cos()),
                cm(1_200_000.0 + r * s.sin()),
                cm(500.0 + 20.0 * n()),
            ]);
        }
        let g = same_as_at_once(&points, 50.0);
        let far: usize = g.pieces().iter().map(|p| p.far().len()).sum();
        assert!(g.pieces().len() > 8 && far > 50, "{far}");
        // A profile over several pieces: one run, as of the surface at once.
        let (p, t) = whole(points, Some(50.0)).unwrap();
        let once = Terrain::from_mesh(p, t).unwrap();
        let (a, b) = ([2_600_800.0, 1_201_020.0], [2_601_050.0, 1_200_780.0]);
        let (one, two) = (g.profile(a, b), once.profile(a, b));
        assert_eq!(one.len(), two.len());
        for (r, s) in one.iter().flatten().zip(two.iter().flatten()) {
            assert!((r.t - s.t).abs() < 1e-9 && (r.point[2] - s.point[2]).abs() < 1e-6);
        }
        // What a circle with far points sees, however the squares are found.
        let keys: Vec<(i64, i64)> = g
            .points()
            .iter()
            .map(|p| key_of(p[0] * 16.0, p[1] * 16.0))
            .collect();
        let squares = Squares::new(64.0, keys.iter().copied());
        for c in g.pieces().iter().flat_map(|p| p.far()).step_by(5) {
            let mut found = Vec::new();
            squares.within(c, &mut |k| {
                found.push(k);
                true
            });
            found.sort_unstable();
            let mut each: Vec<(i64, i64)> = keys
                .iter()
                .copied()
                .filter(|k| {
                    c.meets(
                        [k.0 as f64 * 64.0, k.1 as f64 * 64.0],
                        [(k.0 + 1) as f64 * 64.0, (k.1 + 1) as f64 * 64.0],
                    )
                })
                .collect();
            each.sort_unstable();
            each.dedup();
            assert_eq!(found, each);
        }
    }

    /// Whole points on one circle of radius `r` in steps of `step`.
    fn on_circle(r: i64, step: f64, middle: [f64; 2], z: &mut dyn FnMut() -> f64) -> Vec<P> {
        let mut out = Vec::new();
        for x in -r..=r {
            let y = ((r * r - x * x) as f64).sqrt().round() as i64;
            if x * x + y * y == r * r {
                for y in if y == 0 { vec![0] } else { vec![-y, y] } {
                    out.push([
                        middle[0] + x as f64 * step,
                        middle[1] + y as f64 * step,
                        z(),
                    ]);
                }
            }
        }
        out
    }

    /// Many points on one circle: the surface joining them is nowhere below
    /// another one; in pieces, each with some of the circle only, it is the
    /// one at once, the sides above the longest left out and as little
    /// ground with them as can be.
    #[test]
    fn many_points_on_one_circle_are_joined_the_highest_way() {
        let mut z = noise(5);
        let mut points = on_circle(1105, 1.0 / 64.0, [300.0, 300.0], &mut z);
        assert_eq!(points.len(), 108);
        ring(&mut points);
        let best = joined(&points, f64::INFINITY);
        assert_eq!(best.len(), 106);
        let surface = |t: &[[usize; 3]]| {
            let t = t.iter().map(|t| t.map(|k| k as u32)).collect();
            Terrain::from_mesh(points.clone(), t).unwrap()
        };
        let best = surface(&best);
        let mut n = noise(9);
        for from in 0..points.len() {
            // Every fan.
            let fan: Vec<[usize; 3]> = (1..points.len() - 1)
                .map(|k| [from, (from + k) % 108, (from + k + 1) % 108])
                .collect();
            let fan = surface(&fan);
            for _ in 0..40 {
                let (x, y) = (288.0 + 24.0 * n(), 288.0 + 24.0 * n());
                if let Some(z) = best.height(x, y) {
                    assert!(z >= fan.height(x, y).unwrap() - 1e-9);
                }
            }
        }
        // 276 m round the corner of four pieces, points of it in the middle
        // of none's border; sides up to 60 m.
        let wide = on_circle(1105, 0.25, [1024.0, 1024.0], &mut z);
        let g = same_as_at_once(&wide, 60.0);
        assert!(g.num_triangles() > 0);
        // Two ways, the higher one with a side too long: the lower one, no
        // hole.
        let four = [
            [0.0, 0.0, 0.0],
            [6.0, 0.0, 9.0],
            [8.0, 4.0, 0.0],
            [0.0, 8.0, 9.0],
        ];
        let round = |p: &[P]| {
            let mut p = p.to_vec();
            ring(&mut p);
            p
        };
        let r = round(&four);
        let side = |t: Vec<[usize; 3]>| t.iter().any(|t| t.contains(&0) && t.contains(&2));
        assert!(!side(joined(&r, f64::INFINITY)), "the higher");
        assert!(side(joined(&r, 81.0)), "the one without a side of 10 m");
    }

    /// Makes the pieces of a ground held whole; which it made, and how
    /// often.
    struct Counted(HashMap<Key, Arc<Piece>>, Mutex<HashMap<Key, usize>>);

    impl Make for Counted {
        fn make(&self, key: Key) -> Result<Arc<Piece>, String> {
            *self.1.lock().unwrap().entry(key).or_default() += 1;
            self.0.get(&key).cloned().ok_or("not there".to_owned())
        }
    }

    /// A ground that makes its pieces when they are asked about answers as
    /// the whole one, whatever was asked before; it makes those near the
    /// question only, each once, and draws what is there.
    #[test]
    fn a_piece_is_made_when_it_is_asked_about() {
        let mut n = noise(21);
        let points: Vec<P> = (0..60_000)
            .map(|_| [4000.0 * n(), 3000.0 * n(), 10.0 * n()])
            .collect();
        let all = of_points(&points, 50.0).unwrap();
        let whole = Terrain::of_pieces(all.clone()).unwrap();
        let keys: Vec<Key> = all.iter().map(|p| p.key).collect();
        let by: HashMap<Key, Arc<Piece>> = all.iter().map(|p| (p.key, p.clone())).collect();
        let asked = || {
            let make = Arc::new(Counted(by.clone(), Mutex::default()));
            let g = Terrain::asked(keys.clone(), 50.0, make.clone(), Vec::new());
            (g, make)
        };
        let near = |g: &Terrain, x: f64, y: f64| {
            let mut out: Corners = Vec::new();
            g.triangles_near(x, y, 30.0, |c| out.push(c.map(|p| p.map(f64::to_bits))));
            out.sort_unstable();
            out
        };
        let places: Vec<[f64; 2]> = (0..40).map(|_| [4000.0 * n(), 3000.0 * n()]).collect();
        for backwards in [false, true] {
            let (g, make) = asked();
            assert!(g.is_part() && g.there().num_triangles() == 0);
            let mut places = places.clone();
            if backwards {
                places.reverse();
            }
            for (k, [x, y]) in places.iter().copied().enumerate() {
                let height = |g: &Terrain| g.height(x, y).map(f64::to_bits);
                assert_eq!(height(&g), height(&whole));
                assert_eq!(near(&g, x, y), near(&whole, x, y));
                if k == 0 {
                    assert!(g.pieces().len() <= 4, "{}", g.pieces().len());
                }
                let to = places[(k + 1) % places.len()];
                let (a, b) = (g.profile([x, y], to), whole.profile([x, y], to));
                assert_eq!(a, b);
            }
            assert!(make.1.lock().unwrap().values().all(|n| *n == 1));
        }
        // What is there for drawing: no piece made for it.
        let (g, make) = asked();
        let some = g.keys_near(&[([100.0, 100.0], [900.0, 900.0])]);
        assert_eq!(some, [(0, 0)]);
        assert_eq!(g.missing(&some), some);
        g.prepare(&some, &|| true).unwrap();
        assert!(g.missing(&some).is_empty());
        let drawn = g.there();
        assert!(!drawn.is_part() && drawn.height(500.0, 500.0).is_some());
        assert_eq!(drawn.height(3500.0, 2500.0), None);
        assert_eq!(make.1.lock().unwrap().len(), 1);
        // The whole, asked for: all of it, in its order.
        assert_eq!(g.num_triangles(), whole.num_triangles());
        assert_eq!(g.points(), whole.points());
        assert_eq!(g.triangles(), whole.triangles());
        let mut k = 0;
        g.each_triangle(|i, c| {
            assert_eq!(g.corners(i), c);
            k += 1;
        });
        assert_eq!(k, whole.num_triangles());
        // One that can no longer be made is said, not taken for a hole.
        let (g, _) = asked();
        let before = failures().0;
        g.close("the points changed");
        assert_eq!(g.height(500.0, 500.0), None);
        assert!(failures().0 > before);
        assert!(g.prepare(&some, &|| true).is_err());
    }

    /// Pieces let go (decided 2026-12-20): the ground keeping some answers
    /// as the whole one, to the bit, wherever asked; those kept are not
    /// made again, those let go are, once, when asked about; what is there
    /// for drawing is what was kept. A ground made otherwise keeps all.
    #[test]
    fn pieces_let_go_are_made_again_when_asked() {
        let mut n = noise(22);
        let points: Vec<P> = (0..60_000)
            .map(|_| [4000.0 * n(), 3000.0 * n(), 10.0 * n()])
            .collect();
        let all = of_points(&points, 50.0).unwrap();
        let whole = Terrain::of_pieces(all.clone()).unwrap();
        assert!(whole.keeping(&|_| true).is_none());
        let keys: Vec<Key> = all.iter().map(|p| p.key).collect();
        // (Each made anew: a copy of the piece, not the one held.)
        let by: HashMap<Key, Arc<Piece>> = all
            .iter()
            .map(|p| (p.key, Arc::new(Piece::clone(p))))
            .collect();
        struct Copied(HashMap<Key, Arc<Piece>>, Mutex<HashMap<Key, usize>>);
        impl Make for Copied {
            fn make(&self, key: Key) -> Result<Arc<Piece>, String> {
                *self.1.lock().unwrap().entry(key).or_default() += 1;
                let p = self.0.get(&key).ok_or("not there".to_owned())?;
                Ok(Arc::new(Piece::clone(p)))
            }
        }
        let make = Arc::new(Copied(by, Mutex::default()));
        let g = Terrain::asked(keys.clone(), 50.0, make.clone(), Vec::new());
        g.prepare(&keys, &|| true).unwrap();
        assert_eq!(g.pieces().len(), keys.len());
        let kept = [(0, 0), (1, 1)];
        let some = g.keeping(&|k| kept.contains(&k)).unwrap();
        assert_eq!(
            some.pieces().iter().map(|p| p.key).collect::<Vec<_>>(),
            kept
        );
        assert!(some.is_part());
        assert_eq!(some.there().num_triangles(), {
            let two: Vec<_> = all
                .iter()
                .filter(|p| kept.contains(&p.key))
                .cloned()
                .collect();
            Terrain::of_pieces(two).unwrap().num_triangles()
        });
        let near = |g: &Terrain, x: f64, y: f64| {
            let mut out: Corners = Vec::new();
            g.triangles_near(x, y, 30.0, |c| out.push(c.map(|p| p.map(f64::to_bits))));
            out.sort_unstable();
            out
        };
        for _ in 0..40 {
            let (x, y) = (4000.0 * n(), 3000.0 * n());
            let height = |g: &Terrain| g.height(x, y).map(f64::to_bits);
            assert_eq!(height(&some), height(&whole));
            assert_eq!(near(&some, x, y), near(&whole, x, y));
        }
        let counts = make.1.lock().unwrap().clone();
        for k in &keys {
            let want = if kept.contains(k) { 1 } else { 2 };
            assert!(counts.get(k).is_none_or(|c| *c <= want), "{k:?} {counts:?}");
        }
        assert!(counts.values().any(|c| *c == 2));
        // The whole asked for: the same points and triangles, in order.
        assert_eq!(some.points(), whole.points());
        assert_eq!(some.triangles(), whole.triangles());
        // The first ground is unchanged.
        assert_eq!(g.pieces().len(), keys.len());
        // The copy is the same ground (what was worked out on it stays,
        // code review 2026-12-20, M3), and its copy too; another ground
        // made by the same maker, or a ground made otherwise, is not.
        assert!(some.same_ground(&g) && g.same_ground(&some) && g.same_ground(&g));
        let again = some.keeping(&|_| false).unwrap();
        assert!(again.same_ground(&g));
        let other = Terrain::asked(keys.clone(), 50.0, make.clone(), Vec::new());
        assert!(!other.same_ground(&g) && !g.same_ground(&other));
        assert!(!whole.same_ground(&g) && !g.same_ground(&whole));
        assert!(whole.same_ground(&whole));
    }

    /// Too few points, or all on a line: no surface, said.
    #[test]
    fn no_surface_is_an_error() {
        let line: Vec<P> = (0..50).map(|k| [f64::from(k), 0.0, 0.0]).collect();
        for p in [&line[..], &line[..2], &[]] {
            assert!(Terrain::from_xyz(p, Some(50.0)).is_err());
            assert!(Terrain::from_xyz(p, None).is_err());
        }
        assert!(Terrain::from_xyz(&[[0.0, f64::NAN, 0.0]], Some(50.0)).is_err());
    }
}
