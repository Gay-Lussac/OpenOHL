// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A rectangular plate that bends and shears (Reissner–Mindlin) on a bed of
//! springs (Winkler), in rectangular elements with four nodes.
//!
//! w goes down, β are the turns of the plate's normal, γ = ∇w − β. With
//! D = E t³ / 12 (1 − ν²):
//!
//! m = D [κx + ν κy, κy + ν κx, (1 − ν)/2 κxy],   q = 5/6 G t γ
//!
//! The shear is taken at the middles of an element's sides and goes in a
//! straight line between them, so that a thin plate does not lock: the element
//! of K.-J. Bathe and E. N. Dvorkin, "A four-node plate bending element based
//! on Mindlin/Reissner plate theory and a mixed interpolation", Int. J. Numer.
//! Meth. Eng. 21 (1985), equations (3) to (7), known as MITC4, for rectangles.
//! The bed pushes c w; whether it can pull is for the caller, who gives c for
//! each element.
//!
//! A slab under all legs bends as this plate: [`crate::slab`].

/// How a side of the plate is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Nothing holds it.
    Free,
    /// The plate goes on beyond it as in a mirror.
    Mirrored,
    /// It cannot sink there, nor turn along the side.
    Rests,
    /// It cannot sink or turn there.
    Held,
}

/// A plate, its elements between the lines along each of its two sides, m.
#[derive(Debug, Clone)]
pub struct Plate {
    /// Where its elements meet, m: along the first side, along the second.
    pub lines: [Vec<f64>; 2],
    /// m.
    pub thickness: f64,
    /// Pa.
    pub elasticity: f64,
    /// Its sides' share of a stretch.
    pub poisson: f64,
}

/// A push spread evenly over a rectangle, N.
#[derive(Debug, Clone, Copy)]
pub struct Push {
    /// A corner of it, m.
    pub from: [f64; 2],
    /// The corner across from it, m.
    pub to: [f64; 2],
    /// All of it, N.
    pub force: f64,
}

/// What holds the plate and what pushes on it.
#[derive(Debug, Clone)]
pub struct On<'a> {
    /// The sides at the first and the last line, of both directions.
    pub sides: [[Side; 2]; 2],
    /// Nodes that cannot sink.
    pub posts: &'a [[usize; 2]],
    /// The bed's stiffness under each element, N/m³, the second direction
    /// first.
    pub bed: &'a [f64],
    /// What pushes on it.
    pub pushes: &'a [Push],
}

/// The plate under its loads.
#[derive(Debug, Clone)]
pub struct Bent<'a> {
    plate: &'a Plate,
    /// Per node how far it sinks, m, and its turns.
    moves: Vec<f64>,
}

const NODE: usize = 3;
/// The Gauss points of an element, over half its sides.
const AT: [f64; 2] = [-0.577_350_269_189_625_8, 0.577_350_269_189_625_8];
/// The nodes of an element, over half its sides.
const CORNERS: [[f64; 2]; 4] = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];

type Row = [f64; 4 * NODE];

/// An element's strains at a point of it, by its nodes' moves.
struct Strains {
    bends: [Row; 3],
    shears: [Row; 2],
}

/// The four nodes' shapes at `at`, and their slopes both ways.
fn shapes(at: [f64; 2], half: [f64; 2]) -> [[f64; 3]; 4] {
    CORNERS.map(|[x, y]| {
        let [a, b] = [1.0 + x * at[0], 1.0 + y * at[1]];
        [a * b / 4.0, x * b / 4.0 / half[0], y * a / 4.0 / half[1]]
    })
}

fn strains(at: [f64; 2], half: [f64; 2]) -> Strains {
    let mut out = Strains {
        bends: [[0.0; 12]; 3],
        shears: [[0.0; 12]; 2],
    };
    for (k, [_, x, y]) in shapes(at, half).into_iter().enumerate() {
        out.bends[0][NODE * k + 1] = x;
        out.bends[1][NODE * k + 2] = y;
        out.bends[2][NODE * k + 1] = y;
        out.bends[2][NODE * k + 2] = x;
    }
    // (From the middles of the two sides along each direction.)
    for way in 0..2 {
        for end in [-1.0, 1.0] {
            let share = (1.0 + end * at[1 - way]) / 2.0;
            let mut middle = [0.0; 2];
            middle[1 - way] = end;
            for (k, s) in shapes(middle, half).into_iter().enumerate() {
                out.shears[way][NODE * k] += share * s[1 + way];
                out.shears[way][NODE * k + 1 + way] -= share * s[0];
            }
        }
    }
    out
}

fn dot(a: &Row, moves: &Row) -> f64 {
    a.iter().zip(moves).map(|(a, m)| a * m).sum()
}

impl Plate {
    fn nodes(&self) -> [usize; 2] {
        [self.lines[0].len(), self.lines[1].len()]
    }

    /// Its elements each way.
    #[must_use]
    pub fn elements(&self) -> [usize; 2] {
        self.nodes().map(|n| n - 1)
    }

    /// D, N·m.
    #[must_use]
    pub fn bending(&self) -> f64 {
        self.elasticity * self.thickness.powi(3) / 12.0 / (1.0 - self.poisson.powi(2))
    }

    /// 5/6 G t, N/m.
    fn shearing(&self) -> f64 {
        5.0 / 6.0 * self.elasticity / 2.0 / (1.0 + self.poisson) * self.thickness
    }

    /// Moments, N, per unit of the bends.
    fn moments(&self, [x, y, xy]: [f64; 3]) -> [f64; 3] {
        let (d, nu) = (self.bending(), self.poisson);
        [
            d * (x + nu * y),
            d * (y + nu * x),
            d * (1.0 - nu) / 2.0 * xy,
        ]
    }

    fn node(&self, at: [usize; 2]) -> usize {
        at[0] * self.lines[1].len() + at[1]
    }

    /// Where an element's nodes are among all.
    fn corners(&self, [i, j]: [usize; 2]) -> [usize; 4] {
        [[i, j], [i + 1, j], [i + 1, j + 1], [i, j + 1]].map(|at| self.node(at))
    }

    fn half(&self, at: [usize; 2]) -> [f64; 2] {
        [0, 1].map(|k| (self.lines[k][at[k] + 1] - self.lines[k][at[k]]) / 2.0)
    }

    fn all(&self) -> impl Iterator<Item = [usize; 2]> + use<> {
        let [m, n] = self.elements();
        (0..m).flat_map(move |i| (0..n).map(move |j| [i, j]))
    }

    /// The stiffness of an element of these half sides, and of a bed of 1 N/m³
    /// under it.
    fn stiffness(&self, half: [f64; 2]) -> [[Row; 12]; 2] {
        let mut out = [[[0.0; 12]; 12]; 2];
        let area = half[0] * half[1];
        for at in AT.iter().flat_map(|x| AT.map(|y| [*x, y])) {
            let s = strains(at, half);
            let n = shapes(at, half);
            for c in 0..12 {
                let m = self.moments(s.bends.map(|b| b[c]));
                let q = s.shears.map(|v| self.shearing() * v[c]);
                for r in 0..12 {
                    let bends: f64 = (0..3).map(|k| s.bends[k][r] * m[k]).sum();
                    let shears: f64 = (0..2).map(|k| s.shears[k][r] * q[k]).sum();
                    out[0][r][c] += area * (bends + shears);
                    if r % NODE == 0 && c % NODE == 0 {
                        out[1][r][c] += area * n[r / NODE][0] * n[c / NODE][0];
                    }
                }
            }
        }
        out
    }

    /// The loads on its nodes, N.
    fn loads(&self, pushes: &[Push]) -> Vec<f64> {
        let [m, n] = self.nodes();
        let mut out = vec![0.0; NODE * m * n];
        for p in pushes {
            let sides = [0, 1].map(|k| p.to[k] - p.from[k]);
            for at in self.all() {
                let from = [0, 1].map(|k| self.lines[k][at[k]].max(p.from[k]));
                let to = [0, 1].map(|k| self.lines[k][at[k] + 1].min(p.to[k]));
                if from[0] >= to[0] || from[1] >= to[1] {
                    continue;
                }
                // (The shapes are straight along each side: their mean is that
                // in the middle.)
                let half = self.half(at);
                let mid = [0, 1].map(|k| {
                    let x = f64::midpoint(from[k], to[k]) - self.lines[k][at[k]];
                    x / half[k] - 1.0
                });
                let there = (to[0] - from[0]) * (to[1] - from[1]) / sides[0] / sides[1];
                for (node, s) in self.corners(at).into_iter().zip(shapes(mid, half)) {
                    out[NODE * node] += p.force * there * s[0];
                }
            }
        }
        out
    }

    /// The moves that are held.
    fn held(&self, on: &On) -> Vec<bool> {
        let n = self.nodes();
        let mut out = vec![false; NODE * n[0] * n[1]];
        for (way, sides) in on.sides.iter().enumerate() {
            for (side, line) in sides.iter().zip([0, n[way] - 1]) {
                for k in 0..n[1 - way] {
                    let mut at = [line; 2];
                    at[1 - way] = k;
                    let of = NODE * self.node(at);
                    let (across, along) = (of + 1 + way, of + 2 - way);
                    let these: &[usize] = match side {
                        Side::Free => &[],
                        Side::Mirrored => &[across],
                        Side::Rests => &[of, along],
                        Side::Held => &[of, across, along],
                    };
                    these.iter().for_each(|k| out[*k] = true);
                }
            }
        }
        for post in on.posts {
            out[NODE * self.node(*post)] = true;
        }
        out
    }

    /// The plate under its loads; nothing where it is not held enough.
    #[must_use]
    pub fn bent(&self, on: &On) -> Option<Bent<'_>> {
        Some(self.stiff(on)?.under(on.pushes))
    }

    /// The plate as `on` holds it, whatever pushes; nothing where that is not
    /// enough.
    #[must_use]
    pub fn stiff(&self, on: &On) -> Option<Stiff<'_>> {
        let held = self.held(on);
        // (Of each row what lies from `wide` before the diagonal up to it.)
        let wide = NODE * (self.lines[1].len() + 2);
        let mut k = vec![0.0; held.len() * wide];
        for (at, bed) in self.all().zip(on.bed) {
            let [plate, under] = self.stiffness(self.half(at));
            let of = self.corners(at);
            let place = |r: usize| NODE * of[r / NODE] + r % NODE;
            for r in 0..12 {
                for c in 0..12 {
                    let (row, col) = (place(r), place(c));
                    if col <= row && !held[row] && !held[col] {
                        k[row * wide + col + wide - 1 - row] += plate[r][c] + bed * under[r][c];
                    }
                }
            }
        }
        for (row, _) in held.iter().enumerate().filter(|h| *h.1) {
            k[row * wide + wide - 1] = 1.0;
        }
        let plate = self;
        decompose(&mut k, wide).then_some(Stiff {
            plate,
            k,
            wide,
            held,
        })
    }
}

/// A plate as it is held, ready for any loads.
#[derive(Debug, Clone)]
pub struct Stiff<'a> {
    plate: &'a Plate,
    k: Vec<f64>,
    wide: usize,
    held: Vec<bool>,
}

impl<'a> Stiff<'a> {
    /// The plate under `pushes`.
    #[must_use]
    pub fn under(&self, pushes: &[Push]) -> Bent<'a> {
        let mut moves = self.plate.loads(pushes);
        for (m, _) in moves.iter_mut().zip(&self.held).filter(|(_, h)| **h) {
            *m = 0.0;
        }
        solve(&self.k, self.wide, &mut moves);
        Bent {
            plate: self.plate,
            moves,
        }
    }
}

/// Cholesky within a band; whether there is an answer.
fn decompose(k: &mut [f64], wide: usize) -> bool {
    let n = k.len() / wide;
    for row in 0..n {
        let first = (row + 1).saturating_sub(wide);
        let own = k[row * wide + wide - 1];
        let (done, now) = k.split_at_mut(row * wide);
        for col in first..=row {
            let from = first.max((col + 1).saturating_sub(wide));
            // (Of row `r` the entries `from` up to `col`.)
            let part = |r: usize| from + wide - 1 - r..col + wide - 1 - r;
            let mine = &now[part(row)];
            let sum: f64 = if col == row {
                mine.iter().map(|v| v * v).sum()
            } else {
                let other = &done[col * wide..][part(col)];
                mine.iter().zip(other).map(|(a, b)| a * b).sum()
            };
            let at = col + wide - 1 - row;
            if col < row {
                now[at] = (now[at] - sum) / done[col * wide + wide - 1];
            } else {
                let left = now[at] - sum;
                if left.is_nan() || left <= 1e-12 * own {
                    return false;
                }
                now[at] = left.sqrt();
            }
        }
    }
    true
}

/// `x` from the right side in it, by what [`decompose`] made of `k`.
fn solve(k: &[f64], wide: usize, x: &mut [f64]) {
    let n = x.len();
    for row in 0..n {
        let first = (row + 1).saturating_sub(wide);
        let of = &k[row * wide + first + wide - 1 - row..row * wide + wide - 1];
        let sum: f64 = of.iter().zip(&x[first..row]).map(|(a, b)| a * b).sum();
        x[row] = (x[row] - sum) / k[row * wide + wide - 1];
    }
    for row in (0..n).rev() {
        let first = (row + 1).saturating_sub(wide);
        x[row] /= k[row * wide + wide - 1];
        let now = x[row];
        let of = &k[row * wide + first + wide - 1 - row..row * wide + wide - 1];
        for (x, a) in x[first..row].iter_mut().zip(of) {
            *x -= a * now;
        }
    }
}

impl Bent<'_> {
    /// How far the node there sinks, m.
    #[must_use]
    pub fn sinks(&self, node: [usize; 2]) -> f64 {
        self.moves[NODE * self.plate.node(node)]
    }

    /// The mean of how far an element's nodes sink, m.
    #[must_use]
    pub fn sinks_mean(&self, element: [usize; 2]) -> f64 {
        let nodes = self.plate.corners(element);
        nodes.iter().map(|n| self.moves[NODE * n]).sum::<f64>() / 4.0
    }

    fn of(&self, element: [usize; 2]) -> Row {
        let nodes = self.plate.corners(element);
        std::array::from_fn(|k| self.moves[NODE * nodes[k / NODE] + k % NODE])
    }

    /// The moments in the middle of an element, N (per metre of width): those
    /// that bend it along the first side, along the second, and twist it.
    #[must_use]
    pub fn moments(&self, element: [usize; 2]) -> [f64; 3] {
        let (s, moves) = (
            strains([0.0; 2], self.plate.half(element)),
            self.of(element),
        );
        self.plate.moments(s.bends.map(|b| -dot(&b, &moves)))
    }

    /// The shear in the middle of an element, N/m.
    #[must_use]
    pub fn shear(&self, element: [usize; 2]) -> [f64; 2] {
        let (s, moves) = (
            strains([0.0; 2], self.plate.half(element)),
            self.of(element),
        );
        s.shears.map(|v| self.plate.shearing() * dot(&v, &moves))
    }

    /// All that the bed pushes back, N.
    #[must_use]
    pub fn carried(&self, bed: &[f64]) -> f64 {
        (self.plate.all().zip(bed))
            .map(|(at, c)| {
                let half = self.plate.half(at);
                let nodes = self.plate.corners(at);
                let sinks: f64 = nodes.iter().map(|n| self.moves[NODE * n]).sum();
                c * half[0] * half[1] * sinks
            })
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    fn even(from: f64, to: f64, n: usize) -> Vec<f64> {
        (0..=n)
            .map(|k| from + (to - from) * k as f64 / n as f64)
            .collect()
    }

    fn near(a: f64, b: f64, by: f64) {
        assert!((a / b - 1.0).abs() < by, "{a} is not {b}");
    }

    /// A square of 1 m in n × n elements, ν = 0.3.
    fn square(n: usize, thickness: f64) -> Plate {
        Plate {
            lines: [even(0.0, 1.0, n), even(0.0, 1.0, n)],
            thickness,
            elasticity: 30e9,
            poisson: 0.3,
        }
    }

    const ALL: Push = Push {
        from: [0.0; 2],
        to: [1.0; 2],
        force: 1.0,
    };

    /// A load of 1 N on one point: over next to nothing round it.
    fn point(at: f64) -> Push {
        Push {
            from: [at - 1e-9; 2],
            to: [at + 1e-9; 2],
            force: 1.0,
        }
    }

    fn middle(p: &Plate, side: Side, push: Push) -> f64 {
        let n = p.elements()[0];
        let on = On {
            sides: [[side; 2]; 2],
            posts: &[],
            bed: &vec![0.0; n * n],
            pushes: &[push],
        };
        p.bent(&on).unwrap().sinks([n / 2; 2]) * p.bending()
    }

    /// Thin squares held or resting all round, against the values the authors of
    /// the element compare theirs with, and no stiffer the thinner they are: 1/100 and 1/1000.
    #[test]
    fn thin_squares_sink_as_published() {
        for t in [0.01, 0.001] {
            let p = square(32, t);
            near(middle(&p, Side::Held, ALL), 0.00126, 0.01);
            near(middle(&p, Side::Held, point(0.5)), 0.0056, 0.005);
            near(middle(&p, Side::Rests, ALL), 0.004_062_4, 0.001);
        }
        // Each halving takes the error to a quarter.
        let off = |n| (middle(&square(n, 0.001), Side::Rests, ALL) / 0.004_062_4 - 1.0).abs();
        assert!(off(8) > 3.5 * off(16));
    }

    /// The patch test (Bathe & Dvorkin 1985, Figure 3), in uneven rectangles,
    /// thick and thin: bent, twisted and sheared evenly, nothing pushes on a
    /// node inside and every element has the moments and the shear of all.
    #[test]
    fn a_patch_bent_twisted_and_sheared_evenly() {
        let lines = [vec![0.0, 2.0, 7.0, 10.0], vec![0.0, 4.0, 5.0, 10.0]];
        for thickness in [1.0, 0.001] {
            let p = Plate {
                lines: lines.clone(),
                thickness,
                elasticity: 2.1e6,
                poisson: 0.3,
            };
            let (d, s) = (p.bending(), p.shearing());
            // (w and the two turns at x, y; the moments; the shear.)
            type Case = (fn(f64, f64) -> [f64; 3], [f64; 3], [f64; 2]);
            let cases: [Case; 3] = [
                (|x, _| [x * x / 2.0, x, 0.0], [d, 0.3 * d, 0.0], [0.0; 2]),
                (|x, y| [x * y, y, x], [0.0, 0.0, 0.7 * d], [0.0; 2]),
                (|x, _| [x, 0.0, 0.0], [0.0; 3], [s, 0.0]),
            ];
            for (field, moments, shear) in cases {
                let [m, n] = p.nodes();
                let moves: Vec<f64> = (0..m * n)
                    .flat_map(|k| field(p.lines[0][k / n], p.lines[1][k % n]))
                    .collect();
                let mut out = vec![0.0; moves.len()];
                let mut most: f64 = 0.0;
                let b = Bent { plate: &p, moves };
                for at in p.all() {
                    let (k, of, own) = (p.stiffness(p.half(at))[0], p.corners(at), b.of(at));
                    for r in 0..12 {
                        let push = dot(&k[r], &own);
                        most = most.max(push.abs());
                        out[NODE * of[r / NODE] + r % NODE] += push;
                    }
                    let scale = d.max(1e-9 * s);
                    for (is, known) in b.moments(at).iter().zip(moments) {
                        assert!((is + known).abs() < 1e-6 * scale, "{is} {known}");
                    }
                    for (is, known) in b.shear(at).iter().zip(shear) {
                        assert!((is - known).abs() < 1e-9 * s, "{is} {known}");
                    }
                }
                // (Sheared, the turns are held at every node.)
                let turns = shear == [0.0; 2];
                for i in 1..m - 1 {
                    for j in 1..n - 1 {
                        for k in 0..if turns { NODE } else { 1 } {
                            let left = out[NODE * p.node([i, j]) + k];
                            assert!(
                                left.abs() < 1e-7 * most,
                                "{thickness} {moments:?} {i} {j} {k}: {left} of {most}"
                            );
                        }
                    }
                }
            }
        }
    }

    /// A cantilever of 3.6 m with 100 N on its end in six elements: 0.69 % too
    /// little, thick and thin (Bathe & Dvorkin 1985, Figure 6, a/b = 1).
    #[test]
    fn a_cantilever_as_in_the_paper() {
        let (long, wide) = (3.6, 0.95);
        for thickness in [0.36, 0.036] {
            let p = Plate {
                lines: [even(0.0, long, 6), even(0.0, wide, 1)],
                thickness,
                elasticity: 2.0e6,
                poisson: 0.0,
            };
            let on = On {
                sides: [[Side::Held, Side::Free], [Side::Free; 2]],
                posts: &[],
                bed: &[0.0; 6],
                pushes: &[Push {
                    from: [long - 1e-9, 0.0],
                    to: [long, wide],
                    force: 100.0,
                }],
            };
            let by_hand = 100.0 * (long.powi(3) / 3.0 / p.bending() + long / p.shearing()) / wide;
            let off = 1.0 - p.bent(&on).unwrap().sinks([6, 0]) / by_hand;
            assert!((off - 0.0069).abs() < 0.00005, "{off}");
        }
    }

    /// A quarter of a thin square in 2 × 2, 4 × 4 and 6 × 6 elements: as far
    /// off as the authors' own (Bathe & Dvorkin 1985, Figure 8, read from the
    /// drawing to 0.4 %), against the usual table's values, as rounded there. Its
    /// fourth case, resting with a load on its middle, is drawn 1.5, 1.1 and
    /// 0.6 % off; here it is 0.8, 0.5 and 0.3 %: nearer, and not explained.
    #[test]
    fn thin_squares_off_as_in_the_paper() {
        let cases = [
            (Side::Rests, ALL, 0.004_062_4, [-2.2, -0.4, 0.0]),
            (Side::Held, ALL, 0.001_26, [-3.8, -0.8, 0.0]),
            (Side::Held, point(0.5), 0.0056, [-13.5, -3.6, -1.5]),
        ];
        for (side, push, exact, paper) in cases {
            for (n, paper) in [2, 4, 6].into_iter().zip(paper) {
                let off = (middle(&square(2 * n, 0.001), side, push) / exact - 1.0) * 100.0;
                assert!((off - paper).abs() < 0.4, "{side:?} {n}: {off} {paper}");
            }
        }
    }

    /// Resting all round with a load on its middle: ever nearer to the series
    /// of the exact solution, Σ 4 / π⁴ (m² + n²)² over odd m and n.
    #[test]
    fn a_resting_square_with_a_load_on_its_middle() {
        let odd = || (1..2000).step_by(2).map(f64::from);
        let exact: f64 = odd()
            .flat_map(|m| odd().map(move |n| 4.0 / PI.powi(4) / (m * m + n * n).powi(2)))
            .sum();
        let off = |n| 1.0 - middle(&square(n, 0.001), Side::Rests, point(0.5)) / exact;
        let all = [4, 8, 16, 32].map(off);
        assert!(all[0] < 0.01 && all[3] > 0.0 && all[3] < 0.001, "{all:?}");
        assert!(all.windows(2).all(|w| w[1] < w[0]), "{all:?}");
    }

    /// Four free sides, the corners on posts, a load in the middle: without a
    /// bed and on one, against R. Li and others in Scientific Reports 5 (2015),
    /// tables 1 and 2.
    #[test]
    fn free_sides_on_springs_as_published() {
        let n = 64;
        let p = square(n, 0.001);
        let posts = [[0, 0], [0, n], [n, 0], [n, n]];
        for (bed, known) in [(0.0, 0.039_142), (100.0, 0.015_167)] {
            let on = On {
                sides: [[Side::Free; 2]; 2],
                posts: &posts,
                bed: &vec![bed * p.bending(); n * n],
                pushes: &[point(0.5)],
            };
            near(
                p.bent(&on).unwrap().sinks([n / 2; 2]) * p.bending(),
                known,
                0.001,
            );
        }
    }

    /// Lines from 0 to `to`, `first` apart where the load is, then wider.
    fn wider(first: f64, even_to: f64, to: f64) -> Vec<f64> {
        let mut out = vec![0.0];
        let mut step = first;
        while out[out.len() - 1] < to {
            let last = out[out.len() - 1];
            if last > even_to {
                step *= 1.15;
            }
            out.push(last + step);
        }
        out
    }

    /// A slab with no end near its load, a quarter of it: how far it sinks,
    /// P / 8 √(c D) (our own derivation), and the moment under the load,
    /// (1 + ν) P / 4π · (ln(1/λb) + 0.27); all of the
    /// load comes out below.
    #[test]
    fn a_very_large_slab_on_its_bed() {
        let (c, radius): (f64, f64) = (50e6, 0.3);
        // (The square as large as the circle.)
        let half = radius * PI.sqrt() / 2.0;
        let lines = wider(half / 8.0, 3.0 * half, 14.0);
        let p = Plate {
            lines: [lines.clone(), lines],
            thickness: 0.3,
            elasticity: 30e9,
            poisson: 0.2,
        };
        let [m, n] = p.elements();
        let bed = vec![c; m * n];
        let on = On {
            sides: [[Side::Mirrored, Side::Free]; 2],
            posts: &[],
            bed: &bed,
            pushes: &[Push {
                from: [0.0; 2],
                to: [half; 2],
                force: 0.25,
            }],
        };
        let b = p.bent(&on).unwrap();
        near(
            b.sinks([0, 0]),
            1.0 / (8.0 * (c * p.bending()).sqrt()),
            0.01,
        );
        let spread = (c / 4.0 / p.bending()).powf(0.25);
        let known = 1.2 / 4.0 / PI * ((1.0 / (spread * radius)).ln() + 0.27);
        let [x, y, _] = b.moments([0, 0]);
        near(x, known, 0.015);
        near(x, y, 1e-9);
        near(b.carried(&bed), 0.25, 1e-9);
    }

    /// A strip: Hetényi's long beam on its bed, P λ / 2 k and P / 4 λ.
    #[test]
    fn a_narrow_slab_is_a_beam() {
        let (c, wide, thick) = (30e6, 0.2, 0.3);
        let p = Plate {
            lines: [wider(0.02, 1.0, 12.0), even(0.0, wide, 2)],
            thickness: thick,
            elasticity: 30e9,
            poisson: 0.0,
        };
        let [m, n] = p.elements();
        let bed = vec![c; m * n];
        let on = On {
            sides: [[Side::Mirrored, Side::Free], [Side::Free; 2]],
            posts: &[],
            bed: &bed,
            pushes: &[Push {
                from: [0.0; 2],
                to: [1e-9, wide],
                force: 0.5,
            }],
        };
        let b = p.bent(&on).unwrap();
        let (k, ei) = (c * wide, p.bending() * wide);
        let l = (k / 4.0 / ei).powf(0.25);
        // (The shear lets it sink a little more.)
        let sheared = l / 2.0 / k;
        assert!(b.sinks([0, 1]) > sheared && b.sinks([0, 1]) < 1.06 * sheared);
        // (In the middle of the first element, not under the load.)
        near(
            b.moments([0, 0])[0] * wide,
            1.0 / 4.0 / l * (1.0 - 2.0 * l * 0.01),
            0.02,
        );
        near(b.shear([0, 0])[0].abs() * wide, 0.5, 0.02);
    }

    /// A slab as stiff as stone under a load beside its middle sinks and tilts
    /// as one piece; turned by 90° it gives the same.
    #[test]
    fn a_stiff_slab_sinks_as_one_piece() {
        let run = |turned: bool| {
            let mut lines = [even(0.0, 4.0, 16), even(0.0, 3.0, 12)];
            let mut push = Push {
                from: [2.4, 1.2],
                to: [2.8, 1.6],
                force: 1e6,
            };
            if turned {
                lines.reverse();
                push.from.reverse();
                push.to.reverse();
            }
            let p = Plate {
                lines,
                thickness: 0.5,
                elasticity: 30e15,
                poisson: 0.2,
            };
            let bed = vec![10e6; 16 * 12];
            let on = On {
                sides: [[Side::Free; 2]; 2],
                posts: &[],
                bed: &bed,
                pushes: &[push],
            };
            let b = p.bent(&on).unwrap();
            near(b.carried(&bed), 1e6, 1e-6);
            let at = |i: usize, j: usize| if turned { [j, i] } else { [i, j] };
            let mxy = b.moments(at(9, 5));
            (
                [at(0, 0), at(16, 0), at(16, 12)].map(|k| b.sinks(k)),
                if turned {
                    [mxy[1], mxy[0], mxy[2]]
                } else {
                    mxy
                },
            )
        };
        let (sinks, moments) = run(false);
        // P/cA (1 + 12 ex x/a² + 12 ey y/b²), the load 0.6 and −0.1 m aside.
        let by_hand = |x: f64, y: f64| {
            1e6 / 10e6 / 12.0 * (1.0 + 12.0 * 0.6 * x / 16.0 - 12.0 * 0.1 * y / 9.0)
        };
        for (is, [x, y]) in sinks.iter().zip([[-2.0, -1.5], [2.0, -1.5], [2.0, 1.5]]) {
            near(*is, by_hand(x, y), 1e-4);
        }
        let (other, turned) = run(true);
        (0..3).for_each(|k| near(sinks[k], other[k], 1e-5));
        (0..3).for_each(|k| near(moments[k], turned[k], 1e-4));
    }

    /// Nothing holds it: no answer.
    #[test]
    fn a_plate_on_nothing_falls() {
        let p = square(4, 0.1);
        let on = On {
            sides: [[Side::Free; 2]; 2],
            posts: &[],
            bed: &[0.0; 16],
            pushes: &[ALL],
        };
        assert!(p.bent(&on).is_none());
    }
}
