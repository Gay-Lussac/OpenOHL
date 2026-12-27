// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The one point that counts of the ground along many lines from one place
//! (2026-12-27: a falling tree rests on the ground seen highest from its
//! hinge, and it is asked of every wire point near it, hundreds of them in
//! nearly the same direction; the whole profile of the ground was worked
//! out for each, sorted, and all but one of its points thrown away).
//!
//! A [`Fan`] gives the largest value over the points of
//! [`Terrain::profile`] along such a line, to the last bit. It gathers the
//! triangles once per sector of directions, a triangle's side wide at its
//! end, each with what it can give at most ([`Seen::most`] of its distance
//! and its highest corner), the best first. Along a line only the triangles
//! are worked out that can give more than what is found. Where a line's cells
//! of the index hold no ground high enough ([`Grid::top`]), no triangle is
//! looked at.
//!
//! The same to the last bit: neighbouring triangles give the same crossing
//! twice, with heights apart by their rounding, and the profile keeps the
//! first of them ([`Terrain::profile`]: sorted, those within [`SAME`] left
//! out). Which one that is follows from the crossings right before it, so
//! those are worked out too. Where they do not say it, and where a triangle
//! is too narrow to be told of ([`top_of`]), the profile itself is asked.

use std::collections::HashMap;

use super::{Grid, Part, Parts, Terrain, area2, within};

/// How far a place worked out along a segment may lie outside the triangle
/// it is of, m, for coordinates below [`FAR`]: well above their rounding.
const OUTSIDE: f64 = 2.0e-8;

/// The largest coordinates of which [`OUTSIDE`] is told, m.
const FAR: f64 = 1.0e7;

/// The longest lines looked at, m (of a longer one [`MORE`] would be more
/// than [`ASIDE`] has room for).
const LONG: f64 = 500.0;

/// The narrowest triangles told of by their highest corner: longest side
/// squared over twice the area.
const NARROW: f64 = 5_000.0;

/// How far from a triangle a crossing with it may be found, m: more than
/// [`OUTSIDE`] stretched along the sharpest corner ([`NARROW`]), [`MORE`]
/// and what the directions and distances of a sector are rounded by.
const ASIDE: f64 = 1.0e-3;

/// How far before a crossing the others are looked at, as a fraction of the
/// line.
const MORE: f64 = 1.0e-7;

/// Crossings this near one another, as a fraction of the segment, are one
/// to [`Terrain::profile`].
pub(super) const SAME: f64 = 1.0e-10;

/// A height that no ground worked out on the triangle `t` comes above
/// ([`Terrain::profile`]), m: its highest corner and what [`OUTSIDE`] and
/// the rounding can add. Infinite of a triangle so narrow, or so far out,
/// that nothing is said.
pub(super) fn top_of(t: [[f64; 3]; 3]) -> f32 {
    let side = |a: [f64; 3], b: [f64; 3]| (b[0] - a[0]).hypot(b[1] - a[1]);
    let longest = side(t[0], t[1]).max(side(t[1], t[2])).max(side(t[2], t[0]));
    let twice = area2(t[0], t[1], t[2]).abs();
    let high = t[0][2].max(t[1][2]).max(t[2][2]);
    let low = t[0][2].min(t[1][2]).min(t[2][2]);
    let told = t.iter().flatten().all(|v| v.abs() <= FAR);
    if !told || twice.is_nan() || longest * longest > NARROW * twice {
        return f32::INFINITY;
    }
    let above = 8.0 * OUTSIDE * longest / twice * (high - low) + 1.0e-6;
    let top = high + above;
    let near = top as f32;
    if f64::from(near) < top {
        near.next_up()
    } else {
        near
    }
}

impl Grid {
    /// Whether [`Grid::along`] finds a triangle of these cells from `a` to
    /// `b`; `t`: where between them the segment meets it.
    fn finds(
        &self,
        (a, b): ([f64; 2], [f64; 2]),
        (i0, i1, j0, j1): (usize, usize, usize, usize),
        t: f64,
    ) -> bool {
        let holds = |(i, j): (usize, usize)| i >= i0 && i <= i1 && j >= j0 && j <= j1;
        let steps = self.steps((b[0] - a[0]).hypot(b[1] - a[1]));
        let k = ((t * steps as f64).round().max(0.0) as usize).min(steps);
        // (A place it steps on beside the crossing nearly always says yes.)
        holds(self.stepped(a, b, k, steps)) || {
            let mut met = false;
            self.cells_along(a, b, |c| met |= holds(c));
            met
        }
    }
}

/// What is looked for along a line: t runs from 0 at its beginning to 1 at
/// its end, z is the ground's height.
pub trait Seen {
    /// The value at a point of the ground.
    fn value(&self, t: f64, z: f64) -> f64;

    /// What [`Seen::value`] gives at most for t0 ≤ t ≤ t1 and heights up to
    /// `z`, its own rounding included.
    fn most(&self, t0: f64, t1: f64, z: f64) -> f64;

    /// The same of a triangle with corners at the heights `z` and at `t` or
    /// farther out (also before the line's beginning, below 0). Often much
    /// less than [`Seen::most`], which takes its highest corner to be its
    /// nearest.
    fn most_on(&self, _t: [f64; 3], _z: [f64; 3]) -> f64 {
        f64::INFINITY
    }
}

/// A triangle in a sector of directions.
#[derive(Debug, Clone, Copy)]
struct Tile {
    /// What it can give at most.
    most: f64,
    /// Where on a line it can be crossed.
    t: [f64; 2],
    corners: [[f64; 3]; 3],
    /// Its place in the order of [`Terrain::profile`]: which part of the
    /// ground, which triangle of it.
    order: (usize, u32),
}

/// The triangles of a sector, those that can give most first.
#[derive(Debug, Default)]
struct Sector {
    tiles: Vec<Tile>,
}

/// A crossing of a line with a triangle.
#[derive(Debug, Clone, Copy)]
struct Crossing {
    t: f64,
    /// The triangle: from where to where, and its place in the order.
    of: (f64, f64, (usize, u32)),
    end: bool,
}

/// The ground around a place, along lines that run from it outward
/// (module documentation). It is made anew for every place.
pub struct Fan<'a, S> {
    ground: &'a Terrain,
    seen: S,
    centre: [f64; 2],
    /// Where the lines begin, from the centre, and how long they are, m.
    begin: f64,
    length: f64,
    /// The parts of the ground within reach.
    parts: Vec<&'a Part>,
    /// How many sectors there are all round; 0: the profile is asked.
    count: usize,
    /// Those asked for; none: the profile is asked.
    sectors: HashMap<usize, Option<Sector>>,
}

impl<'a, S: Seen> Fan<'a, S> {
    /// The lines from `centre` outward, beginning `begin` m from it and
    /// `length` m long.
    pub fn new(ground: &'a Terrain, centre: [f64; 2], begin: f64, length: f64, seen: S) -> Self {
        let reach = begin + length;
        let told = centre.iter().all(|v| v.abs() <= FAR - LONG)
            && begin >= 0.0
            && length > 0.0
            && reach <= LONG;
        let mut fan = Self {
            ground,
            seen,
            centre,
            begin,
            length,
            parts: Vec::new(),
            count: 0,
            sectors: HashMap::new(),
        };
        if told {
            let [lo, hi] = [-reach, reach].map(|r| [centre[0] + r, centre[1] + r]);
            let parts = ground.parts_near(lo, hi).into_iter().map(|p| p.1);
            fan.parts = parts.filter(|p| p.grid.nx > 0).collect();
            // A triangle's side (half a cell) at the lines' end.
            let side = 0.5 * fan.cell();
            let all_round = std::f64::consts::TAU * reach / side;
            fan.count = (all_round.ceil() as usize).clamp(16, 2_048);
        }
        fan
    }

    /// The ground.
    pub fn ground(&self) -> &'a Terrain {
        self.ground
    }

    fn cell(&self) -> f64 {
        let cells = self.parts.iter().map(|p| p.grid.cell);
        cells.fold(f64::INFINITY, f64::min)
    }

    /// The largest value over the points of [`Terrain::profile`] along the
    /// line from `a` to `b`, to the last bit the one found there; None
    /// where none is above `floor`. `dir`: its direction, a unit vector;
    /// `a` and `b` lie `begin` and `begin` + `length` m from the centre.
    pub fn highest(
        &mut self,
        dir: [f64; 2],
        (a, b): ([f64; 2], [f64; 2]),
        floor: f64,
    ) -> Option<f64> {
        let best = self.by_sector(dir, (a, b), floor).unwrap_or_else(|| {
            let all = self.ground.profile(a, b);
            let points = all.iter().flatten();
            let values = points.map(|g| self.seen.value(g.t, g.point[2]));
            values.fold(floor, f64::max)
        });
        (best > floor).then_some(best)
    }

    /// [`Fan::highest`], `floor` where nothing is above it; None where the
    /// profile has to be asked.
    fn by_sector(
        &mut self,
        dir: [f64; 2],
        (o, b): ([f64; 2], [f64; 2]),
        floor: f64,
    ) -> Option<f64> {
        let d = [b[0] - o[0], b[1] - o[1]];
        if self.count == 0 || d[0].hypot(d[1]) == 0.0 {
            return None;
        }
        let turn = dir[1].atan2(dir[0]) / std::f64::consts::TAU + 0.5;
        let k = ((turn * self.count as f64) as usize).min(self.count - 1);
        if !self.sectors.contains_key(&k) {
            if self.stays_below(dir, floor) {
                return Some(floor);
            }
            let sector = self.gather(k);
            self.sectors.insert(k, sector);
        }
        let sector = self.sectors[&k].as_ref()?;
        // The crossings above the floor, until no triangle left can give
        // more than the highest of them.
        let mut above: Vec<(f64, Crossing)> = Vec::with_capacity(16);
        let mut tiles = sector.tiles.iter().peekable();
        loop {
            let mut best = above.iter().map(|c| c.0).fold(floor, f64::max);
            // (A bound that is not a number: not known, looked at.)
            while let Some(tile) = tiles.next_if(|t| t.most > best || t.most.is_nan()) {
                if beside(tile.corners, o, d) {
                    continue;
                }
                let Some((t0, t1)) = Terrain::clip(tile.corners, o, d) else {
                    continue;
                };
                for (t, end) in [(t0, false), (t1, true)] {
                    let z = Terrain::on_plane(o, d, t, tile.corners).point[2];
                    let value = self.seen.value(t, z);
                    if value > floor {
                        let of = (t0, t1, tile.order);
                        above.push((value, Crossing { t, of, end }));
                        best = best.max(value);
                    }
                }
            }
            // The highest, if the profile keeps it; else the next.
            let highest = (above.iter().enumerate()).max_by(|x, y| x.1.0.total_cmp(&y.1.0));
            let Some((n, &(value, crossing))) = highest else {
                return Some(floor);
            };
            if self.kept(sector, (o, b, d), crossing)? {
                return Some(value);
            }
            above.swap_remove(n);
        }
    }

    /// Whether the ground along `dir` gives nothing above `floor`, by the
    /// highest ground of the cells alone ([`Grid::top`]): what is asked of a
    /// wire high above the ground, and answered without a triangle. No: not
    /// known.
    fn stays_below(&self, dir: [f64; 2], floor: f64) -> bool {
        let steps = (self.length / self.cell()).ceil().max(1.0);
        let at =
            |t: f64, axis: usize| self.centre[axis] + (self.begin + t * self.length) * dir[axis];
        (0..steps as usize).all(|k| {
            let (t0, t1) = (k as f64 / steps, (k + 1) as f64 / steps);
            let mut top = f32::NEG_INFINITY;
            for part in &self.parts {
                let g = &part.grid;
                let cells = |axis: usize, n: usize| {
                    let (v, w) = (at(t0, axis), at(t1, axis));
                    g.index(v.min(w) - ASIDE, axis, n)..=g.index(v.max(w) + ASIDE, axis, n)
                };
                let columns = cells(0, g.nx);
                for j in cells(1, g.ny) {
                    for c in columns.clone().filter_map(|i| g.cell_at(i, j)) {
                        top = top.max(g.top[c]);
                    }
                }
            }
            // (Infinite: a triangle that may be crossed elsewhere too.)
            top == f32::NEG_INFINITY
                || top < f32::INFINITY && self.seen.most(t0, t1, f64::from(top)) <= floor
        })
    }

    /// Whether the profile along o + t·d keeps this crossing; None where
    /// the crossings right before it do not say so.
    fn kept(
        &self,
        sector: &Sector,
        (o, b, d): ([f64; 2], [f64; 2], [f64; 2]),
        this: Crossing,
    ) -> Option<bool> {
        let (from, to) = (this.t - MORE, this.t + MORE);
        let inside = |t: f64| t >= from && t <= to;
        let mut near: Vec<Crossing> = Vec::with_capacity(16);
        for tile in &sector.tiles {
            if tile.t[0] > to || tile.t[1] < from || beside(tile.corners, o, d) {
                continue;
            }
            let Some((t0, t1)) = Terrain::clip(tile.corners, o, d) else {
                continue;
            };
            if !inside(t0) && !inside(t1) {
                continue;
            }
            let at = if inside(t0) { t0 } else { t1 };
            if !self.found(tile, (o, b), at) {
                continue;
            }
            let of = (t0, t1, tile.order);
            for (t, end) in [(t0, false), (t1, true)] {
                if inside(t) {
                    near.push(Crossing { t, of, end });
                }
            }
        }
        // The order of the profile: the triangles by where they begin and
        // end, then their crossings by t.
        near.sort_by(|x, y| {
            let by = x.t.total_cmp(&y.t);
            let by = by.then(x.of.0.total_cmp(&y.of.0));
            let by = by.then(x.of.1.total_cmp(&y.of.1));
            by.then(x.of.2.cmp(&y.of.2)).then(x.end.cmp(&y.end))
        });
        // From the first crossing with none right before it on it is sure
        // which ones the profile keeps.
        let mut before = from;
        let mut last = None;
        for c in &near {
            let apart = c.t - before >= SAME;
            before = c.t;
            let keeps = match last {
                None => apart,
                Some(l) => {
                    let gap: f64 = c.t - l;
                    gap.abs() >= SAME
                }
            };
            if keeps {
                last = Some(c.t);
            }
            if c.of.2 == this.of.2 && c.end == this.end {
                return last.map(|_| keeps);
            }
        }
        // Not among those the profile finds.
        Some(false)
    }

    /// Whether [`Terrain::along`] finds the triangle from `a` to `b`;
    /// `t`: where it is crossed.
    fn found(&self, tile: &Tile, (a, b): ([f64; 2], [f64; 2]), t: f64) -> bool {
        let part = self.parts[tile.order.0];
        let near = match &self.ground.parts {
            Parts::One(_) => Some((a, b, [0.0, 1.0])),
            Parts::Pieces(_) => within(a, b, part.extent),
        };
        near.is_some_and(|(a, b, [from, to])| {
            let t = if to > from {
                (t - from) / (to - from)
            } else {
                0.0
            };
            let g = &part.grid;
            g.finds((a, b), g.cell_range(tile.corners), t)
        })
    }

    /// The triangles of sector `k`; none where one of the cells holds a
    /// triangle that is not told of.
    fn gather(&self, k: usize) -> Option<Sector> {
        let turn = |k: f64| (k / self.count as f64 - 0.5) * std::f64::consts::TAU;
        let unit = |v: f64| [v.cos(), v.sin()];
        let (middle, first, last) = (
            unit(turn(k as f64 + 0.5)),
            unit(turn(k as f64)),
            unit(turn(k as f64 + 1.0)),
        );
        let half = 0.5 * std::f64::consts::TAU / self.count as f64;
        let reach = self.begin + self.length;
        // Along the middle, the nearest and farthest place of the lines.
        let (near, far) = (self.begin * half.cos(), reach);
        let steps = (2.0 * (far - near) / self.cell()).ceil().max(1.0) as usize;
        let mut sector = Sector::default();
        let (mut cells, mut ids) = (Vec::new(), Vec::new());
        for (n, part) in self.parts.iter().enumerate() {
            let g = &part.grid;
            cells.clear();
            ids.clear();
            for s in 0..steps {
                let at = |s: usize| near + (far - near) * s as f64 / steps as f64;
                let (r0, r1) = (at(s), at(s + 1));
                let wide = r1 * half.tan() + ASIDE;
                let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
                for (r, w) in [(r0, wide), (r0, -wide), (r1, wide), (r1, -wide)] {
                    let p = [
                        self.centre[0] + r * middle[0] - w * middle[1],
                        self.centre[1] + r * middle[1] + w * middle[0],
                    ];
                    for i in 0..2 {
                        lo[i] = lo[i].min(p[i] - ASIDE);
                        hi[i] = hi[i].max(p[i] + ASIDE);
                    }
                }
                for j in g.index(lo[1], 1, g.ny)..=g.index(hi[1], 1, g.ny) {
                    for i in g.index(lo[0], 0, g.nx)..=g.index(hi[0], 0, g.nx) {
                        cells.extend(g.cell_at(i, j));
                    }
                }
            }
            cells.sort_unstable();
            cells.dedup();
            for &c in &cells {
                if g.top[c] == f32::INFINITY {
                    return None;
                }
                for &t in &g.items[g.start[c]..g.start[c + 1]] {
                    // Beside the sector, before or beyond its lines: never
                    // crossed (most of them).
                    let q = part
                        .corners(t)
                        .map(|p| [p[0] - self.centre[0], p[1] - self.centre[1]]);
                    let wide = far * half.tan() + ASIDE;
                    let across = q.map(|q| middle[0] * q[1] - middle[1] * q[0]);
                    if across.iter().all(|&v| v > wide) || across.iter().all(|&v| v < -wide) {
                        continue;
                    }
                    let of = |e: [f64; 2]| q.map(|q| e[0] * q[1] - e[1] * q[0]);
                    let along = q.map(|q| middle[0] * q[0] + middle[1] * q[1]);
                    let out = of(first).iter().all(|&v| v < -ASIDE)
                        || of(last).iter().all(|&v| v > ASIDE)
                        || along.iter().all(|&v| v > far + ASIDE)
                        || along.iter().all(|&v| v < near - ASIDE);
                    if !out {
                        ids.push(t);
                    }
                }
            }
            ids.sort_unstable();
            ids.dedup();
            for &t in &ids {
                let corners = part.corners(t);
                let q = corners.map(|p| [p[0] - self.centre[0], p[1] - self.centre[1]]);
                let least = q.map(|q| middle[0] * q[0] + middle[1] * q[1] - ASIDE);
                let most = q.iter().map(|q| q[0].hypot(q[1]));
                let at = |r: f64| (r - self.begin) / self.length;
                let from = at(least.iter().copied().fold(f64::INFINITY, f64::min));
                let to = at(most.fold(0.0, f64::max) + ASIDE);
                let span = [from, to].map(|t| t.clamp(0.0, 1.0));
                // (What a height can lie above the corners by rounding.)
                let top = f64::from(top_of(corners));
                let z = corners.map(|c| c[2]);
                let above = top - z.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                let most = self.seen.most(span[0], span[1], top);
                let most = most.min(self.seen.most_on(least.map(at), z.map(|z| z + above)));
                sector.tiles.push(Tile {
                    most,
                    t: span,
                    corners,
                    order: (n, t),
                });
            }
        }
        sector.tiles.sort_by(|a, b| b.most.total_cmp(&a.most));
        Some(sector)
    }
}

/// Whether a triangle lies on one side of the line o + t·d, farther from it
/// than any crossing can be found.
fn beside(corners: [[f64; 3]; 3], o: [f64; 2], d: [f64; 2]) -> bool {
    let aside = ASIDE * (d[0].abs() + d[1].abs());
    let across = corners.map(|c| d[0] * (c[1] - o[1]) - d[1] * (c[0] - o[0]));
    across.iter().all(|&v| v > aside) || across.iter().all(|&v| v < -aside)
}

#[cfg(test)]
mod tests {
    use super::super::pieces;
    use super::*;

    /// Random numbers from 0 to 1, always the same.
    fn numbers(mut seed: u64) -> impl FnMut() -> f64 {
        move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    /// An invented rough ground far from the origin: points at random and,
    /// in a part of it, on a regular grid (lines then run through corners
    /// and along edges); `wall`: with points nearly on a line, narrow
    /// triangles.
    fn rough(wall: bool, o: [f64; 2]) -> Vec<[f64; 3]> {
        let mut rnd = numbers(0x9e37_79b9_7f4a_7c15);
        let mm = |v: f64| (v * 1000.0).round() / 1000.0;
        let z = |x: f64, y: f64| 640.0 + 0.2 * x + 4.0 * (y / 9.0).sin();
        let mut pts = Vec::new();
        for _ in 0..9_000 {
            let (x, y) = (rnd() * 120.0, rnd() * 120.0);
            if x > 40.0 || y > 40.0 {
                pts.push([o[0] + mm(x), o[1] + mm(y), mm(z(x, y) + rnd() * 0.4)]);
            }
        }
        for (i, j) in (0..=40).flat_map(|i| (0..=40).map(move |j| (i, j))) {
            let (x, y) = (f64::from(i), f64::from(j));
            pts.push([o[0] + x, o[1] + y, mm(z(x, y) + rnd() * 0.4)]);
        }
        if wall {
            pts.extend((0..200).map(|k| {
                let x = 0.5 * f64::from(k);
                [o[0] + x, o[1] + 60.0 + 1e-4 * (x / 7.0).sin(), 655.0]
            }));
        }
        pts
    }

    /// The angle under which the ground is seen from a height.
    #[derive(Clone, Copy)]
    struct Angle {
        base: f64,
        begin: f64,
        length: f64,
    }

    impl Seen for Angle {
        fn value(&self, t: f64, z: f64) -> f64 {
            (z - self.base).atan2(t * self.length + self.begin)
        }

        fn most(&self, t0: f64, t1: f64, z: f64) -> f64 {
            self.value(if z > self.base { t0 } else { t1 }, z) + 1e-9
        }

        fn most_on(&self, t: [f64; 3], z: [f64; 3]) -> f64 {
            let x = t.map(|t| t * self.length + self.begin);
            if x.iter().any(|&x| x <= 0.0) || z.iter().all(|&z| z <= self.base) {
                return f64::INFINITY;
            }
            let of = |k: usize| (z[k] - self.base).atan2(x[k]);
            of(0).max(of(1)).max(of(2)) + 1e-9
        }
    }

    /// The height itself.
    struct Height;

    impl Seen for Height {
        fn value(&self, _: f64, z: f64) -> f64 {
            z
        }

        fn most(&self, _: f64, _: f64, z: f64) -> f64 {
            z
        }
    }

    /// A [`Fan`] gives what the points of the profile give, to the last bit:
    /// the highest ground and the angle under which it is seen, above every
    /// floor asked, in one mesh and in pieces, with narrow triangles in it,
    /// for lines that begin and end off the ground, run through its corners
    /// and along its edges.
    #[test]
    fn the_highest_is_the_one_of_the_profile() {
        let o = [2_600_950.0, 1_200_900.0];
        for wall in [false, true] {
            let pts = rough(wall, o);
            let one = Terrain::from_xyz(&pts, Some(15.0)).unwrap();
            let parts = pieces::of_points(&pts, 15.0).unwrap();
            assert!(parts.len() > 1);
            let parts = Terrain::of_pieces(parts).unwrap();
            for ground in [&one, &parts] {
                let mut rnd = numbers(0x2545_f491_4f6c_dd1d);
                let (mut found, mut none, mut asked) = (0, 0, 0);
                for n in 0..500 {
                    let mut c = [o[0] + rnd() * 130.0 - 5.0, o[1] + rnd() * 130.0 - 5.0];
                    let on_grid = n % 4 == 0;
                    if on_grid {
                        c = [0, 1].map(|i| o[i] + (rnd() * 40.0).round());
                    }
                    let length = 2.0 + rnd() * 40.0;
                    let begin = if n % 3 == 0 { 0.0 } else { 0.1 * length };
                    let base = 640.0 + rnd() * 25.0;
                    let angle = Angle {
                        base,
                        begin,
                        length,
                    };
                    let mut seen = Fan::new(ground, c, begin, length, angle);
                    let mut high = Fan::new(ground, c, begin, length, Height);
                    let middle = rnd() * std::f64::consts::TAU;
                    for m in 0..60 {
                        let psi = middle + 0.2 * (rnd() - 0.5);
                        let mut dir = [psi.cos(), psi.sin()];
                        if on_grid && m < 8 {
                            // Along the edges of the grid, and across it.
                            let s = 0.5f64.sqrt();
                            let along = [[1.0, 0.0], [0.0, 1.0], [s, s], [s, -s]];
                            let sign = if m < 4 { 1.0 } else { -1.0 };
                            dir = along[m % 4].map(|v| sign * v);
                        }
                        let at = |r: f64| [c[0] + r * dir[0], c[1] + r * dir[1]];
                        let a = at(begin);
                        let line = (a, [a[0] + length * dir[0], a[1] + length * dir[1]]);
                        let floor = [f64::NEG_INFINITY, rnd() * 1.5 - 0.7][m % 2];
                        let all = ground.profile(line.0, line.1);
                        let of = |s: &dyn Seen, floor: f64| {
                            let all = all.iter().flatten().map(|g| s.value(g.t, g.point[2]));
                            let best = all.fold(floor, f64::max);
                            (best > floor).then_some(best.to_bits())
                        };
                        let got = seen.highest(dir, line, floor);
                        assert_eq!(got.map(f64::to_bits), of(&angle, floor), "{line:?}");
                        found += usize::from(got.is_some());
                        none += usize::from(got.is_none());
                        let up = high.highest(dir, line, base);
                        assert_eq!(up.map(f64::to_bits), of(&Height, base), "{line:?}");
                        asked += usize::from(seen.by_sector(dir, line, floor).is_none());
                    }
                }
                assert!(found > 10_000 && none > 5_000, "{found} {none}");
                // The profile itself: at narrow triangles only (few of the
                // lines without them, at the ground's rim).
                let most = if wall { 20_000 } else { 3_000 };
                assert!(asked < most, "{asked}");
            }
        }
    }

    #[test]
    fn no_ground_and_no_length() {
        let o = [2_600_950.0, 1_200_900.0];
        let g = Terrain::from_xyz(&rough(false, o), Some(15.0)).unwrap();
        let up = |c: [f64; 2], length: f64| {
            let line = (c, [c[0] + length, c[1]]);
            Fan::new(&g, c, 0.0, length, Height).highest([1.0, 0.0], line, f64::NEG_INFINITY)
        };
        assert_eq!(up([o[0] - 900.0, o[1]], 10.0), None);
        let at = [o[0] + 50.2, o[1] + 50.3];
        assert_eq!(up(at, 0.0), g.height(at[0], at[1]));
    }
}
