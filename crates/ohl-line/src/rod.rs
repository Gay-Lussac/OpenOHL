// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A jumper with bending stiffness: an inextensible elastic rod between two
//! fixed ends, optionally clamped in a direction at each end, optionally
//! held at points along it by rigid, tension-only strings.
//!
//! - **Discretisation**: n straight pieces of lengths ℓ₀…ℓₙ₋₁ with unit
//!   directions d₀…dₙ₋₁; node m is at \\( A + \sum_{i<m} ℓ_i d_i \\). A
//!   support clamp is one piece of its own length: rigid and straight, so
//!   the rod leaves it in the direction it enters.
//! - **Energy**: the distributed load q (weight, ice, wind; per metre) as
//!   a potential, bending \\( c_i (1 - d_i \cdot d_{i+1}) \\) at every inner
//!   node with \\( c_i = EI / \bar ℓ \\) (\\( \bar ℓ \\) the mean of the two
//!   pieces), and \\( 2 EI / ℓ (1 - d \cdot e) \\) at a clamped end (e: the
//!   direction the clamp holds; the end piece's direction is the tangent
//!   half a piece from it, as for a beam's clamped end); weights hanging at
//!   held points.
//! - **Constraints**: the far end is at B (\\( \sum ℓ_i d_i = B - A \\)); a
//!   taut string keeps its held point at the string's length from its top.
//!   A held point is on a piece, a share of its length from its start (a
//!   node: 0; a clamp's middle: ½), so the strings turn a clamp too.
//!   A held point on a fixed post ([`RodHold::pin`]) stays at the post's
//!   top: three constraints, one per coordinate, whatever the force's
//!   direction; its piece turns freely about it.
//! - **Strings** (active set): a string is left out while its held point
//!   is nearer its top than its length, and let go when its force would
//!   push; one going taut is shortened to its length in steps.
//! - **Solution**: Newton on the Lagrangian's stationarity, each direction
//!   rotated by a 2-vector in its normal plane (lengths stay exact, so
//!   there is no fake stretch of short stiff pieces), Levenberg–Marquardt
//!   damping and a backtracking line search.
//!
//! The cable's stretch is left out: a jumper's tension (tens to hundreds
//! of newtons) stretches it by ~10⁻⁶.

use nalgebra::{DMatrix, DVector, Vector3};
use ohl_core::budget::Budget;

pub(crate) mod lu;

type V = Vector3<f64>;

/// Why the fallback of [`Rod::solve`] did not find the shape.
enum Fallback {
    /// The rod is too short to reach where its strings hold it (in words).
    Short(String),
    /// It did not converge.
    Failed(String),
}

/// After a full Newton step the damping is multiplied by this: Newton's own
/// steps, converging quadratically, within two or three of them. (Before
/// 2026-12-16 by 0.1 only, while every shortened step multiplied it by 10:
/// it stayed near 0.01 and the solve crept.)
const DAMPING_AFTER_FULL: f64 = 0.01;

/// A step shortened to no less than this share leaves the damping as it is:
/// far from the solution nearly every step is (a piece turns at most 0.3 rad
/// in one), without the Hessian being at fault. A shorter one, which the
/// energy refused, multiplies it by 10.
const DAMPING_HELD: f64 = 0.25;

/// How roughly [`Rod::solve_apart`] solves before it compares, times the
/// tolerance (10⁻³ of the loads' moments: its nodes within a few
/// millimetres of where they come to rest).
const ROUGH_SHAPE: f64 = 1e6;

/// Nodes all closer than this to a known shape's, roughly solved: on its way
/// to that shape, m (two shapes of one rod lie some centimetres apart and
/// more).
const SAME_SHAPE: f64 = 0.01;

/// [`Rod::surely_stable`]'s penalty on leaving the constraints: the
/// constraints' Gram matrix scaled to this many times the Hessian's norm
/// (nought along the directions they allow, so any value keeps the check
/// sound; a larger one finds more stable shapes so, at a little more
/// rounding).
const PENALTY: f64 = 10.0;

/// How close the shapes with the strings as springs are solved, in times
/// the tolerance: they only start the rigid solve.
const SPRING_TOLERANCE: f64 = 1e4;

/// How stiffly a piece is held in its direction ([`RodHold::along`]), N·m
/// per radian: 1 kN·m turns it by a milliradian. The moment is the one that
/// holds it there, whatever this value.
const HELD: f64 = 1e6;

/// A rigid string: fixed top, length; tension only, or both ways
/// (`push`: it may take compression, e.g. a V leg designed to push).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RodString {
    pub top: V,
    pub length: f64,
    pub push: bool,
}

/// A point of the rod held by strings or by a fixed post: on piece `piece`,
/// `offset` of its length from the piece's start; `load` acts there (N: the
/// weight hanging there, the wind on its strings).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RodHold {
    pub piece: usize,
    pub offset: f64,
    pub load: V,
    pub strings: Vec<RodString>,
    /// Held fast at this point (a fixed post's top), in every direction, its
    /// piece free to turn about it; without strings then.
    pub pin: Option<V>,
    /// The direction (unit) its piece is held in ([`HELD`]); none: free to
    /// turn.
    pub along: Option<V>,
}

/// The rod to solve.
#[derive(Debug, Clone)]
pub(crate) struct Rod {
    /// First end.
    pub a: V,
    /// Second end.
    pub b: V,
    /// Pieces' (unstressed) lengths, A to B, m.
    pub pieces: Vec<f64>,
    /// Load per metre, N/m.
    pub q: V,
    /// Bending stiffness EI, N·m².
    pub ei: f64,
    /// Direction the rod leaves A in, when A is clamped.
    pub start: Option<V>,
    /// Direction the rod arrives at B in, when B is clamped.
    pub end: Option<V>,
    /// Points held by strings or by fixed posts.
    pub holds: Vec<RodHold>,
    /// The strings as springs of this stiffness, N/m, instead of rigid
    /// (0: rigid; the start [`Rod::solve`] falls back on).
    pub springs: f64,
}

/// A solved held point.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HoldShape {
    /// Where it is.
    pub point: V,
    /// Its piece's direction.
    pub direction: V,
    /// Its strings' forces, N (0: slack).
    pub forces: Vec<f64>,
    /// The force the rod and the load there put on what holds it fast
    /// ([`RodHold::pin`]), N (zero without).
    pub on_pin: V,
    /// The moment the rod puts on what holds its piece in its direction
    /// ([`RodHold::along`]), N·m (zero without): as at a clamped end
    /// ([`RodShape::end_moments`]).
    pub moment: V,
}

/// The solved rod.
#[derive(Debug, Clone)]
pub(crate) struct RodShape {
    /// Nodes, A to B.
    pub points: Vec<V>,
    /// Largest tension, N.
    pub max_tension: f64,
    /// The forces the rod exerts on its ends A and B, N (its stiffness's
    /// moments at clamped ends left out).
    pub end_forces: [V; 2],
    /// The moments the rod exerts on its clamped ends A and B, N·m (zero
    /// at a hinged end): from the clamp's term \\( 2 EI / ℓ (1 - d \cdot e)
    /// \\), \\( (2 EI / ℓ)\, e \times d \\) — the clamp turned towards
    /// the end piece.
    pub end_moments: [V; 2],
    /// The held points, as the rod's.
    pub holds: Vec<HoldShape>,
    /// Piece directions (to start the next solve from).
    pub directions: Vec<V>,
    /// The taut strings, as (hold, string), and the coordinates of the
    /// points held fast, as (hold, axis) (to start the next solve from,
    /// [`Rod::solve_from`]).
    pub active: Vec<(usize, usize)>,
    /// Its energy, J: the loads' potential (nought with every node at A) and
    /// its bending, the clamps' springs among it. Of two shapes of one rod
    /// under one load the lower one is taken ([`crate::jumper`]).
    pub energy: f64,
}

/// A post's top `beyond` metres beyond the reach of the rod's point `along`
/// metres along it, in words.
fn beyond_reach(beyond: f64, along: f64) -> String {
    format!(
        "too short to reach the post insulator it passes through: the post's top is about {:.0} \
         mm beyond the reach of its point {along:.2} m along it",
        (beyond * 1e3).max(1.0)
    )
}

fn basis(d: V) -> (V, V) {
    let helper = if d.x.abs() < 0.6 { V::x() } else { V::y() };
    let e1 = d.cross(&helper).normalize();
    (e1, d.cross(&e1))
}

/// The directions `d` turned by `step` (2 per piece, in each one's
/// [`basis`]) times `factor`.
fn rotated(d: &[V], step: &[f64], factor: f64) -> Vec<V> {
    d.iter()
        .enumerate()
        .map(|(i, &di)| {
            let (e1, e2) = basis(di);
            let v = e1 * step[2 * i] * factor + e2 * step[2 * i + 1] * factor;
            let angle = v.norm();
            if angle == 0.0 {
                di
            } else {
                (di * angle.cos() + v / angle * angle.sin()).normalize()
            }
        })
        .collect()
}

impl Rod {
    /// A rod of `n` equal pieces.
    #[cfg(test)]
    pub(crate) fn uniform(a: V, b: V, length: f64, n: usize, q: V, ei: f64) -> Rod {
        Rod {
            a,
            b,
            pieces: vec![length / n as f64; n],
            q,
            ei,
            start: None,
            end: None,
            holds: Vec::new(),
            springs: 0.0,
        }
    }

    fn n(&self) -> usize {
        self.pieces.len()
    }

    /// Total length, m.
    fn length(&self) -> f64 {
        self.pieces.iter().sum()
    }

    /// Mean piece length, m.
    fn mean_piece(&self) -> f64 {
        self.length() / self.n() as f64
    }

    /// Every string, as (hold, string) in order.
    fn strings(&self) -> Vec<(usize, usize)> {
        self.holds
            .iter()
            .enumerate()
            .flat_map(|(h, x)| (0..x.strings.len()).map(move |s| (h, s)))
            .collect()
    }

    /// What [`Rod::springs`] stands for: every string, every coordinate held
    /// fast.
    fn springy(&self) -> Vec<(usize, usize)> {
        let mut all = self.strings();
        all.extend(self.pins());
        all
    }

    fn string(&self, (h, s): (usize, usize)) -> RodString {
        self.holds[h].strings[s]
    }

    /// The coordinates of every point held fast ([`RodHold::pin`]), as
    /// (hold, axis) in order: constraints beside the taut strings, always
    /// kept (such a hold has no strings, so the two are never mixed up).
    fn pins(&self) -> Vec<(usize, usize)> {
        self.holds
            .iter()
            .enumerate()
            .filter(|(_, x)| x.pin.is_some())
            .flat_map(|(h, _)| (0..3).map(move |k| (h, k)))
            .collect()
    }

    fn is_pin(&self, c: (usize, usize)) -> bool {
        self.holds[c.0].pin.is_some()
    }

    /// How far constraint `c` is from being kept: a string's
    /// \\( |r|^2 - ℓ^2 \\) (m²); a coordinate of a point held fast (m).
    fn off(&self, c: (usize, usize), nodes: &[V], d: &[V]) -> f64 {
        match self.holds[c.0].pin {
            Some(pin) => (self.held(&self.holds[c.0], nodes, d) - pin)[c.1],
            None => {
                let l = self.string(c).length;
                self.arm(c, nodes, d).norm_squared() - l * l
            }
        }
    }

    /// Half the gradient of [`Rod::off`]: with the multiplier μ, the force
    /// on the held point is 2μ times this. A string: from its top to its
    /// point; a coordinate held fast: half its axis (μ is its force).
    fn lever(&self, c: (usize, usize), nodes: &[V], d: &[V]) -> V {
        if self.is_pin(c) {
            V::ith(c.1, 0.5)
        } else {
            self.arm(c, nodes, d)
        }
    }

    /// The length ℓ [`Rod::off`] is measured by: off / 2ℓ is metres, 2μℓ
    /// newtons (a string's length; a coordinate held fast: ½).
    fn measure(&self, c: (usize, usize)) -> f64 {
        if self.is_pin(c) {
            0.5
        } else {
            self.string(c).length
        }
    }

    /// A string as a spring ([`Rod::springs`]): the multiplier its force
    /// stands for (as a taut string's, force −2μℓ), from its stretch: for
    /// \( g = |r|^2 - ℓ^2 \) the energy \( k g^2 / 8ℓ^2 \) (\( ≈ k δ^2 / 2 \)),
    /// μ = −k g / 4ℓ²; none while a tension-only one is slack. A point held
    /// fast: −k times how far off it is, per coordinate.
    fn spring_mu(&self, c: (usize, usize), nodes: &[V], d: &[V]) -> f64 {
        if self.springs <= 0.0 {
            return 0.0;
        }
        if self.is_pin(c) {
            return -self.springs * self.off(c, nodes, d);
        }
        let s = self.string(c);
        let g = self.arm(c, nodes, d).norm_squared() - s.length * s.length;
        if s.push || g > 0.0 {
            -self.springs * g / (4.0 * s.length * s.length)
        } else {
            0.0
        }
    }

    /// Bending coefficient at the inner node after piece i: EI over the
    /// mean of the two pieces.
    fn bend(&self, i: usize) -> f64 {
        2.0 * self.ei / (self.pieces[i] + self.pieces[i + 1])
    }

    /// How far a held point moves per unit of piece i's direction.
    fn coef(&self, hold: &RodHold, i: usize) -> f64 {
        if i < hold.piece {
            self.pieces[i]
        } else if i == hold.piece {
            self.pieces[i] * hold.offset
        } else {
            0.0
        }
    }

    /// The lengths after each piece.
    fn tails(&self) -> Vec<f64> {
        let mut t = vec![0.0; self.n()];
        for i in (0..self.n().saturating_sub(1)).rev() {
            t[i] = t[i + 1] + self.pieces[i + 1];
        }
        t
    }

    fn nodes(&self, d: &[V]) -> Vec<V> {
        let mut out = Vec::with_capacity(d.len() + 1);
        let mut x = self.a;
        out.push(x);
        for (di, l) in d.iter().zip(&self.pieces) {
            x += di * *l;
            out.push(x);
        }
        out
    }

    fn held(&self, hold: &RodHold, nodes: &[V], d: &[V]) -> V {
        nodes[hold.piece] + d[hold.piece] * (self.pieces[hold.piece] * hold.offset)
    }

    /// From a string's top to its held point.
    fn arm(&self, c: (usize, usize), nodes: &[V], d: &[V]) -> V {
        self.held(&self.holds[c.0], nodes, d) - self.string(c).top
    }

    /// Potential energy of the loads plus bending energy, J.
    fn energy(&self, d: &[V]) -> f64 {
        let n = self.n();
        let nodes = self.nodes(d);
        let mut e = 0.0;
        for i in 0..n {
            e -= self.q.dot(&(nodes[i] + nodes[i + 1])) * 0.5 * self.pieces[i];
        }
        for i in 0..n.saturating_sub(1) {
            e += self.bend(i) * (1.0 - d[i].dot(&d[i + 1]));
        }
        if let Some(a) = self.start {
            e += 2.0 * self.ei / self.pieces[0] * (1.0 - d[0].dot(&a));
        }
        if let Some(b) = self.end {
            e += 2.0 * self.ei / self.pieces[n - 1] * (1.0 - d[n - 1].dot(&b));
        }
        for h in &self.holds {
            e -= h.load.dot(&self.held(h, &nodes, d));
            if let Some(a) = h.along {
                e += HELD * (1.0 - d[h.piece].dot(&a));
            }
        }
        for c in self.springy() {
            let m = self.spring_mu(c, &nodes, d);
            let l = self.measure(c);
            // k g² / 8ℓ² = 2 μ² ℓ² / k.
            if m != 0.0 {
                e += 2.0 * m * m * l * l / self.springs;
            }
        }
        e
    }

    /// Exact (L1) penalty merit: energy plus ρ times the constraints'
    /// violation (far end, taut strings).
    fn merit(&self, d: &[V], rho: f64, active: &[(usize, usize)]) -> f64 {
        let nodes = self.nodes(d);
        let mut m = self.energy(d) + rho * (nodes[self.n()] - self.b).norm();
        for &c in active {
            m += rho * self.off(c, &nodes, d).abs() / (2.0 * self.measure(c));
        }
        m
    }

    /// ∂L/∂dᵢ for multipliers λ (end) and μ (strings in `active`, in
    /// order).
    fn lagrangian_gradient(
        &self,
        d: &[V],
        lambda: V,
        mu: &[f64],
        active: &[(usize, usize)],
    ) -> Vec<V> {
        let n = self.n();
        let nodes = self.nodes(d);
        let tails = self.tails();
        let mut g: Vec<V> = (0..n)
            .map(|i| {
                let l = self.pieces[i];
                -self.q * (l * (0.5 * l + tails[i])) - lambda * l
            })
            .collect();
        for i in 0..n.saturating_sub(1) {
            let c = self.bend(i);
            g[i] -= d[i + 1] * c;
            g[i + 1] -= d[i] * c;
        }
        if let Some(e) = self.start {
            g[0] -= e * (2.0 * self.ei / self.pieces[0]);
        }
        if let Some(e) = self.end {
            g[n - 1] -= e * (2.0 * self.ei / self.pieces[n - 1]);
        }
        for h in &self.holds {
            let w = h.load;
            for (i, gi) in g.iter_mut().enumerate().take(h.piece + 1) {
                *gi -= w * self.coef(h, i);
            }
            if let Some(e) = h.along {
                g[h.piece] -= e * HELD;
            }
        }
        for (&c, m) in active.iter().zip(mu) {
            let h = &self.holds[c.0];
            let r = self.lever(c, &nodes, d);
            for (i, gi) in g.iter_mut().enumerate().take(h.piece + 1) {
                *gi -= r * (2.0 * m * self.coef(h, i));
            }
        }
        // Springs: as taut strings with the multiplier their stretch gives.
        for c in self.springy() {
            let m = self.spring_mu(c, &nodes, d);
            if m == 0.0 {
                continue;
            }
            let h = &self.holds[c.0];
            let r = self.lever(c, &nodes, d);
            for (i, gi) in g.iter_mut().enumerate().take(h.piece + 1) {
                *gi -= r * (2.0 * m * self.coef(h, i));
            }
        }
        g
    }

    /// Residual: tangential gradients (2 per piece), end gap (3), strings
    /// (1 per taut string).
    fn residual(&self, d: &[V], lambda: V, mu: &[f64], active: &[(usize, usize)]) -> DVector<f64> {
        let n = self.n();
        let g = self.lagrangian_gradient(d, lambda, mu, active);
        let mut r = DVector::zeros(2 * n + 3 + active.len());
        for i in 0..n {
            let (e1, e2) = basis(d[i]);
            r[2 * i] = e1.dot(&g[i]);
            r[2 * i + 1] = e2.dot(&g[i]);
        }
        let nodes = self.nodes(d);
        let gap = nodes[n] - self.b;
        for k in 0..3 {
            r[2 * n + k] = -gap[k];
        }
        for (k, &c) in active.iter().enumerate() {
            r[2 * n + 3 + k] = -self.off(c, &nodes, d);
        }
        r
    }

    /// The residual's Jacobian (symmetric).
    fn jacobian(&self, d: &[V], lambda: V, mu: &[f64], active: &[(usize, usize)]) -> DMatrix<f64> {
        let n = self.n();
        let g = self.lagrangian_gradient(d, lambda, mu, active);
        let size = 2 * n + 3 + active.len();
        let mut j = DMatrix::zeros(size, size);
        let bases: Vec<(V, V)> = d.iter().map(|x| basis(*x)).collect();
        let e = |i: usize, a: usize| if a == 0 { bases[i].0 } else { bases[i].1 };
        for i in 0..n {
            let l = self.pieces[i];
            // Rotating dᵢ: its second derivative is −dᵢ.
            let curvature = d[i].dot(&g[i]);
            for a in 0..2 {
                j[(2 * i + a, 2 * i + a)] -= curvature;
                // The far end: ∂(Σ ℓ d)/∂uᵢ = ℓᵢ eᵢ.
                for k in 0..3 {
                    j[(2 * i + a, 2 * n + k)] -= l * e(i, a)[k];
                    j[(2 * n + k, 2 * i + a)] -= l * e(i, a)[k];
                }
            }
            // Bending between neighbours: −c I.
            if i + 1 < n {
                let c = self.bend(i);
                for a in 0..2 {
                    for b in 0..2 {
                        let v = -c * e(i, a).dot(&e(i + 1, b));
                        j[(2 * i + a, 2 * (i + 1) + b)] += v;
                        j[(2 * (i + 1) + b, 2 * i + a)] += v;
                    }
                }
            }
        }
        let nodes = self.nodes(d);
        for (k, (&c, &m)) in active.iter().zip(mu).enumerate() {
            let h = &self.holds[c.0];
            let r = self.lever(c, &nodes, d);
            let col = 2 * n + 3 + k;
            for i in 0..=h.piece {
                let ci = self.coef(h, i);
                for a in 0..2 {
                    let v = -2.0 * ci * e(i, a).dot(&r);
                    j[(2 * i + a, col)] += v;
                    j[(col, 2 * i + a)] += v;
                    if self.is_pin(c) {
                        // (A coordinate is linear in the directions.)
                        continue;
                    }
                    // −μ |r|²: ∂²/∂dᵢ∂dₖ = 2 cᵢ cₖ I.
                    for kk in 0..=h.piece {
                        let ck = self.coef(h, kk);
                        for b in 0..2 {
                            j[(2 * i + a, 2 * kk + b)] -=
                                2.0 * m * ci * ck * e(i, a).dot(&e(kk, b));
                        }
                    }
                }
            }
        }
        // Springs: as a taut string with its multiplier, and that
        // multiplier's change with the stretch, (k/ℓ²) cᵢcₖ (r·eᵢ)(r·eₖ).
        // (A point held fast: linear, k cᵢcₖ alone, at its place too.)
        for c in self.springy() {
            let mut m = self.spring_mu(c, &nodes, d);
            if self.is_pin(c) && self.springs > 0.0 {
                m = 0.0;
            } else if m == 0.0 {
                continue;
            }
            let h = &self.holds[c.0];
            let r = self.lever(c, &nodes, d);
            let l = self.measure(c);
            for i in 0..=h.piece {
                let ci = self.coef(h, i);
                for a in 0..2 {
                    for kk in 0..=h.piece {
                        let ck = self.coef(h, kk);
                        for b in 0..2 {
                            j[(2 * i + a, 2 * kk + b)] +=
                                -2.0 * m * ci * ck * e(i, a).dot(&e(kk, b))
                                    + self.springs / (l * l)
                                        * ci
                                        * ck
                                        * e(i, a).dot(&r)
                                        * e(kk, b).dot(&r);
                        }
                    }
                }
            }
        }
        j
    }

    /// Where [`Rod::jacobian`] with the strings `active` taut can have
    /// entries other than zero: a string (taut, or as a spring) turns
    /// every piece up to the one it holds together.
    fn band(&self, active: &[(usize, usize)]) -> lu::Band {
        let springs = self.springy();
        let held = active
            .iter()
            .chain(springs.iter().filter(|_| self.springs != 0.0))
            .map(|c| 2 * (self.holds[c.0].piece + 1))
            .max();
        lu::Band {
            pieces: 2 * self.n(),
            full: held.unwrap_or(0),
        }
    }

    /// The end force λ and string multipliers μ that best balance the
    /// pieces at directions `d` (least squares on the tangential residual,
    /// which is affine in them): after a damped step, the multipliers of
    /// the Newton step can be far off and spoil the next Jacobian.
    fn multipliers(&self, d: &[V], active: &[(usize, usize)]) -> (V, Vec<f64>) {
        let n = self.n();
        let zeros = vec![0.0; active.len()];
        let base = self
            .residual(d, V::zeros(), &zeros, active)
            .rows(0, 2 * n)
            .into_owned();
        let k = 3 + active.len();
        let mut a = DMatrix::zeros(2 * n, k);
        for c in 0..k {
            let (mut l, mut m) = (V::zeros(), zeros.clone());
            if c < 3 {
                l[c] = 1.0;
            } else {
                m[c - 3] = 1.0;
            }
            let col = self.residual(d, l, &m, active).rows(0, 2 * n) - &base;
            a.set_column(c, &col);
        }
        let ata = a.transpose() * &a;
        let atb = a.transpose() * -base;
        match ata.lu().solve(&atb) {
            Some(x) if x.iter().all(|v| v.is_finite()) => (
                V::new(x[0], x[1], x[2]),
                x.iter().skip(3).copied().collect(),
            ),
            _ => (V::zeros(), zeros),
        }
    }

    /// The forces the rod exerts on A and on B: at A all its loads (its
    /// own, the held weights, the strings) and what holds B (λ); at B,
    /// λ against it.
    fn end_forces(&self, d: &[V], lambda: V, mu: &[f64], active: &[(usize, usize)]) -> [V; 2] {
        let nodes = self.nodes(d);
        let mut a = self.q * self.pieces.iter().sum::<f64>() + lambda;
        for h in &self.holds {
            a += h.load;
        }
        for (&c, m) in active.iter().zip(mu) {
            a += self.lever(c, &nodes, d) * (2.0 * m);
        }
        [a, -lambda]
    }

    /// The moments the rod exerts on its clamped ends ([`RodShape::end_moments`]).
    fn end_moments(&self, d: &[V]) -> [V; 2] {
        let n = self.n();
        let at = |e: Option<V>, piece: usize| {
            e.map_or(V::zeros(), |e| {
                e.cross(&d[piece]) * (2.0 * self.ei / self.pieces[piece])
            })
        };
        [at(self.start, 0), at(self.end, n - 1)]
    }

    /// The largest tension along the rod (at the pieces' middles).
    fn max_tension(&self, d: &[V], lambda: V, mu: &[f64], active: &[(usize, usize)]) -> f64 {
        let nodes = self.nodes(d);
        let mut max: f64 = 0.0;
        for (i, (l, tail)) in self.pieces.iter().zip(self.tails()).enumerate() {
            let l = *l;
            let mut f = self.q * (0.5 * l + tail) + lambda;
            for h in &self.holds {
                f += h.load * (self.coef(h, i) / l);
            }
            for (&c, m) in active.iter().zip(mu) {
                let h = &self.holds[c.0];
                f += self.lever(c, &nodes, d) * (2.0 * m * self.coef(h, i) / l);
            }
            max = max.max(f.norm());
        }
        max
    }

    /// Solves from the directions `start` (one per piece), in coordinates
    /// from A (in project coordinates, ~10⁶ m, rounding swamps the energy
    /// differences and the tolerances: 28 of a real line's jumpers stalled
    /// at 1–1000× the tolerance).
    ///
    /// The strings are first left out. A string whose held point then
    /// hangs farther from its top than its length goes taut: it is
    /// shortened to its length in steps, each solve starting from the last
    /// (a string pulling the rod up from far in one go did not converge in
    /// testing). A taut string that would push is let go. This repeats
    /// until no string changes.
    ///
    /// Expected cost: 5–30 Newton iterations on a dense system of 2n + 3
    /// (+ taut strings) unknowns (n ≈ 24: ~50 µs each in release), a few
    /// times over with strings. Exit clauses: the budget's iteration and
    /// time limits for each solve, string steps no smaller than 1/64 of the
    /// way, 8 rounds of strings going taut or slack; an error names the
    /// residual.
    pub(crate) fn solve(&self, start: &[V], budget: &Budget) -> Result<RodShape, String> {
        self.in_local(|local| local.solve_steps(start, budget, false))
    }

    /// [`Rod::solve`] of a rod without strings from another `start`, to see
    /// whether it leads to another shape than those `known`: none where it
    /// comes within [`SAME_SHAPE`] of one of them once it is roughly solved
    /// ([`ROUGH_SHAPE`]: there Newton's last steps only refine it), which
    /// saves those steps.
    pub(crate) fn solve_apart(
        &self,
        start: &[V],
        known: &[&RodShape],
        budget: &Budget,
    ) -> Result<Option<RodShape>, String> {
        let mut same = false;
        let shape = self.in_local(|local| {
            let rough = |down| local.newton_within(start, &[], budget, ROUGH_SHAPE, down);
            let (d, ..) = rough(false).or_else(|_| rough(true))?;
            let nodes = local.nodes(&d);
            same = known.iter().any(|k| {
                k.points.len() == nodes.len()
                    && k.points
                        .iter()
                        .zip(&nodes)
                        .all(|(p, q)| (p - self.a - q).norm() < SAME_SHAPE)
            });
            if same {
                return Err(String::new());
            }
            local.solve_steps(&d, budget, false).or_else(|_| {
                local.through_springs(&d, budget).map_err(|e| match e {
                    Fallback::Short(why) | Fallback::Failed(why) => why,
                })
            })
        });
        match shape {
            Err(_) if same => Ok(None),
            other => other.map(Some),
        }
    }

    /// The fallback where [`Rod::solve`] fails ([`Rod::through_springs`]):
    /// its error says in words when the rod is too short to reach where
    /// its strings hold it, and by about how much.
    pub(crate) fn solve_through_springs(
        &self,
        start: &[V],
        budget: &Budget,
    ) -> Result<RodShape, String> {
        self.in_local(|local| {
            local.through_springs(start, budget).map_err(|e| match e {
                Fallback::Short(why) | Fallback::Failed(why) => why,
            })
        })
    }

    /// `solve` run on the rod in coordinates from A, the shape it gives
    /// moved back.
    fn in_local(
        &self,
        solve: impl FnOnce(&Rod) -> Result<RodShape, String>,
    ) -> Result<RodShape, String> {
        let local = Rod {
            a: V::zeros(),
            b: self.b - self.a,
            holds: self
                .holds
                .iter()
                .map(|h| RodHold {
                    strings: h
                        .strings
                        .iter()
                        .map(|s| RodString {
                            top: s.top - self.a,
                            ..*s
                        })
                        .collect(),
                    pin: h.pin.map(|p| p - self.a),
                    along: h.along,
                    ..h.clone()
                })
                .collect(),
            ..self.clone()
        };
        let mut shape = solve(&local)?;
        for p in &mut shape.points {
            *p += self.a;
        }
        for h in &mut shape.holds {
            h.point += self.a;
        }
        Ok(shape)
    }

    /// The fallback of [`Rod::solve`] when pulling the strings to their
    /// lengths meets a taut stretch on the way (the rod locked on a branch
    /// where they cannot all reach: a held point pulled up beside a V that
    /// may push, swung the other way, on the first existing line): the
    /// strings as springs, from soft to stiff (stiffness 10⁻² to 10³ times
    /// the loads per metre, each solve starting from the last), let the rod
    /// find where they all hold it; then rigid from there, the strings
    /// stretched taut at once (they are within millimetres of their
    /// lengths). Failing that, stiffer still (10⁶: a millionth of a metre
    /// per the loads' newton): strings still stretched by more than a
    /// millimetre say that the rod cannot reach where they hold it — it is
    /// too short for them by about that ([`Fallback::Short`]).
    ///
    /// Expected cost: 7–8 Newton solves more (~1 ms each). Exit clauses: the
    /// budget's for each.
    fn through_springs(&self, start: &[V], budget: &Budget) -> Result<RodShape, Fallback> {
        let failed = Fallback::Failed;
        let force_scale = (self.q.norm() * self.length()
            + self.holds.iter().map(|h| h.load.norm()).sum::<f64>())
        .max(1.0);
        let springs = |d: &[V], k: f64| -> Result<Vec<V>, Fallback> {
            let soft = Rod {
                springs: k * force_scale,
                ..self.clone()
            };
            Ok(soft
                .newton_within(d, &[], budget, SPRING_TOLERANCE, true)
                .map_err(failed)?
                .0)
        };
        let mut d = self
            .newton_within(start, &[], budget, SPRING_TOLERANCE, true)
            .map_err(failed)?
            .0;
        for k in [1e-2, 1e-1, 1.0, 1e1, 1e2, 1e3] {
            d = springs(&d, k)?;
        }
        let e = match self.solve_steps(&d, budget, true) {
            Ok(shape) => return Ok(shape),
            Err(e) => e,
        };
        // With nearly rigid springs, how far each held point is from where
        // its strings would hold it (the least move putting the strings off
        // their lengths back on them, to first order): what the rod is
        // short by.
        for k in [1e4, 1e5, 1e6] {
            d = springs(&d, k)?;
        }
        let nodes = self.nodes(&d);
        let mut worst: Option<(f64, usize)> = None;
        for (h, hold) in self.holds.iter().enumerate() {
            if let Some(pin) = hold.pin {
                let short = (self.held(hold, &nodes, &d) - pin).norm();
                if worst.is_none_or(|(w, _)| short > w) {
                    worst = Some((short, h));
                }
                continue;
            }
            let mut rows = Vec::new();
            let mut gaps = Vec::new();
            for (k, s) in hold.strings.iter().enumerate() {
                let arm = self.arm((h, k), &nodes, &d);
                let gap = arm.norm() - s.length;
                if s.push || gap > 0.0 {
                    rows.push(arm.normalize());
                    gaps.push(gap);
                }
            }
            if rows.is_empty() {
                continue;
            }
            let u = DMatrix::from_fn(rows.len(), 3, |i, j| rows[i][j]);
            let Ok(pinv) = u.clone().pseudo_inverse(1e-9) else {
                continue;
            };
            let short = (pinv * DVector::from_vec(gaps)).norm();
            if worst.is_none_or(|(w, _)| short > w) {
                worst = Some((short, h));
            }
        }
        match worst {
            Some((short, h)) if short > 1e-3 => {
                let hold = &self.holds[h];
                let along = self.pieces[..hold.piece].iter().sum::<f64>()
                    + self.pieces[hold.piece] * hold.offset;
                if hold.pin.is_some() {
                    return Err(Fallback::Short(beyond_reach(short, along)));
                }
                Err(Fallback::Short(format!(
                    "too short to reach where its strings hold it: they hold the point \
                     {along:.2} m along it about {:.0} mm beyond its reach{}",
                    short * 1e3,
                    if hold.strings.iter().any(|s| s.push) {
                        " (strings that may push)"
                    } else {
                        ""
                    }
                )))
            }
            _ => Err(failed(e)),
        }
    }

    /// The strings pulled to their lengths in steps ([`Rod::solve`]), from
    /// the shape without them; `warm`: from `start` as it is (the strings
    /// beyond their lengths there taut at once; none of them: solved from
    /// there without them). Each Newton solve ends within the tolerance, or
    /// it is an error.
    fn solve_steps(&self, start: &[V], budget: &Budget, warm: bool) -> Result<RodShape, String> {
        let n = self.n();
        if start.len() != n || n < 2 {
            return Err(format!(
                "rod: {} start directions for {n} pieces",
                start.len()
            ));
        }
        let total = self.length();
        for h in &self.holds {
            // The held point is `along` from A: out of reach when a
            // string's top is farther from either end than that plus the
            // string's length.
            let along: f64 =
                self.pieces[..h.piece].iter().sum::<f64>() + self.pieces[h.piece] * h.offset;
            if let Some(pin) = h.pin {
                let beyond =
                    ((pin - self.a).norm() - along).max((pin - self.b).norm() - (total - along));
                if beyond > 0.0 {
                    return Err(beyond_reach(beyond, along));
                }
            }
            for s in &h.strings {
                if (s.top - self.a).norm() > along + s.length
                    || (s.top - self.b).norm() > total - along + s.length
                {
                    return Err(format!(
                        "the support string cannot reach the jumper's point {along:.2} m along it"
                    ));
                }
            }
        }
        let (d, lambda, mu) = if warm {
            (
                start.iter().map(|x| x.normalize()).collect(),
                V::zeros(),
                Vec::new(),
            )
        } else {
            self.newton_within(start, &[], budget, 1.0, false)?
        };
        let (d, lambda, mu, active) = self.settle(d, lambda, mu, Vec::new(), budget)?;
        // No string was beyond its length, or the rod has none: settling had
        // nothing to solve, and `start` is only roughly a shape (until
        // 2026-12-16 it was returned as it was, with no force at its second
        // end).
        let (d, lambda, mu, active) = if warm && active.is_empty() {
            let (d, lambda, mu) = self.newton_within(&d, &[], budget, 1.0, false)?;
            self.settle(d, lambda, mu, Vec::new(), budget)?
        } else {
            (d, lambda, mu, active)
        };
        // Never an unstable equilibrium (2026-11-16): Newton also stops on
        // saddles of the energy, shapes no wire keeps.
        let (d, lambda, mu, active) = self.stable(d, lambda, mu, active, budget)?;
        self.shape_of(d, lambda, &mu, active)
    }

    /// Solves from a solved shape `from` of a rod alike (the same pieces
    /// and holds; its loads or ends a little different: the next step of a
    /// wind rising, [`crate::jumper`]), its taut strings taut from the
    /// start: the equilibrium nearest it that the energy leads to, stable
    /// ([`Rod::stable`]).
    ///
    /// Expected cost: 2–6 Newton iterations (~50 µs each in release) and
    /// the stability check. Exit clauses: the budget's for each Newton
    /// solve; an error when it does not converge.
    pub(crate) fn solve_from(&self, from: &RodShape, budget: &Budget) -> Result<RodShape, String> {
        self.in_local(|local| {
            let n = local.n();
            if from.directions.len() != n || n < 2 {
                return Err(format!(
                    "rod: {} start directions for {n} pieces",
                    from.directions.len()
                ));
            }
            let all = local.strings();
            let mut active: Vec<(usize, usize)> = from
                .active
                .iter()
                .copied()
                .filter(|c| all.contains(c))
                .collect();
            // (Its points held fast: always, also from a shape given by its
            // points alone.)
            let pins = local.pins();
            if !pins.is_empty() {
                active.extend(pins);
                active.sort_unstable();
            }
            let (d, lambda, mu) =
                local.newton_by(&from.directions, &active, budget, 1.0, false, true, 0.0)?;
            let (d, lambda, mu, active) = local.settle(d, lambda, mu, active, budget)?;
            let (d, lambda, mu, active) = local.stable(d, lambda, mu, active, budget)?;
            local.shape_of(d, lambda, &mu, active)
        })
    }

    /// What a solved rod may be out of balance: the moments on its pieces,
    /// N·m, and its constraints (the gap at its far end, m; a string's
    /// length, m²).
    fn tolerances(&self) -> (f64, f64) {
        let l = self.mean_piece();
        let force_scale =
            self.q.norm() * self.length() + self.holds.iter().map(|h| h.load.norm()).sum::<f64>();
        (
            1e-9 * (force_scale * l + self.ei / l).max(1e-9),
            1e-10 * self.length(),
        )
    }

    /// The solved rod of directions `d`, multipliers `lambda` and `mu`,
    /// taut strings `active` — checked once more before it leaves the
    /// solver, whatever way it was found (2026-12-16): the moments on every
    /// piece, under the loads and with the very forces at the ends and in
    /// the strings that are returned, balance within the tolerance
    /// of the solve, and it reaches its far end and its taut strings'
    /// lengths. An error otherwise: never a shape that is not at rest. (That
    /// the end forces add up to the loads says nothing: the force at A is
    /// worked out from that sum.)
    ///
    /// Expected cost: one residual (~2 µs).
    fn shape_of(
        &self,
        d: Vec<V>,
        lambda: V,
        mu: &[f64],
        active: Vec<(usize, usize)>,
    ) -> Result<RodShape, String> {
        let (moment_tol, gap_tol) = self.tolerances();
        let off = self
            .residual(&d, lambda, mu, &active)
            .iter()
            .enumerate()
            .map(|(k, v)| {
                v.abs()
                    / if k < 2 * self.n() {
                        moment_tol
                    } else {
                        gap_tol
                    }
            })
            .fold(0.0, |worst, x| {
                if x.is_nan() {
                    f64::INFINITY
                } else {
                    x.max(worst)
                }
            });
        // (The strings' lengths of the last step are theirs but for the
        // rounding.)
        if off > 1.01 {
            return Err(format!(
                "rod: the shape found is not at rest ({off:.2e}× the tolerance)"
            ));
        }
        let nodes = self.nodes(&d);
        let holds = self
            .holds
            .iter()
            .enumerate()
            .map(|(h, x)| HoldShape {
                point: self.held(x, &nodes, &d),
                direction: d[x.piece],
                forces: (0..x.strings.len())
                    .map(|s| {
                        active.iter().position(|c| *c == (h, s)).map_or(0.0, |k| {
                            let f = -2.0 * mu[k] * x.strings[s].length;
                            if x.strings[s].push { f } else { f.max(0.0) }
                        })
                    })
                    .collect(),
                on_pin: active
                    .iter()
                    .zip(mu)
                    .filter(|(c, _)| c.0 == h && x.pin.is_some())
                    .fold(V::zeros(), |f, (c, m)| f - V::ith(c.1, *m)),
                moment: (x.along).map_or(V::zeros(), |e| e.cross(&d[x.piece]) * HELD),
            })
            .collect();
        Ok(RodShape {
            energy: self.energy(&d),
            points: nodes,
            max_tension: self.max_tension(&d, lambda, mu, &active),
            end_forces: self.end_forces(&d, lambda, mu, &active),
            end_moments: self.end_moments(&d),
            holds,
            directions: d,
            active,
        })
    }

    /// The strings settled from the solved shape `d` (`active` taut):
    /// those that would push let go (those that may push stay), those
    /// whose points hang beyond them pulled to their lengths in steps,
    /// until no string changes ([`Rod::solve_steps`]). A point held fast and
    /// not at its place yet is brought straight there in the same steps, and
    /// stays.
    #[allow(clippy::type_complexity)]
    fn settle(
        &self,
        mut d: Vec<V>,
        mut lambda: V,
        mut mu: Vec<f64>,
        mut active: Vec<(usize, usize)>,
        budget: &Budget,
    ) -> Result<(Vec<V>, V, Vec<f64>, Vec<(usize, usize)>), String> {
        let all = self.strings();
        let force_scale =
            self.q.norm() * self.length() + self.holds.iter().map(|h| h.load.norm()).sum::<f64>();
        for round in 0.. {
            let nodes = self.nodes(&d);
            // Taut strings that would push: let go (those that may push stay).
            let kept: Vec<(usize, usize)> = active
                .iter()
                .zip(&mu)
                .filter(|(c, m)| {
                    if self.is_pin(**c) {
                        return true;
                    }
                    let s = self.string(**c);
                    s.push || -2.0 * **m * s.length >= -1e-9 * force_scale
                })
                .map(|(c, _)| *c)
                .collect();
            // Slack strings their points hang beyond: taut; those that may
            // push, at their length whichever way.
            let newly: Vec<((usize, usize), f64)> = all
                .iter()
                .filter(|c| !active.contains(c))
                .map(|&c| (c, self.arm(c, &nodes, &d).norm()))
                .filter(|&(c, far)| {
                    let s = self.string(c);
                    far > s.length * (1.0 + 1e-9) || (s.push && far < s.length * (1.0 - 1e-9))
                })
                .collect();
            // Points held fast, not at their place yet: from where to where.
            let brought: Vec<(usize, V, V)> = self
                .holds
                .iter()
                .enumerate()
                .filter(|(h, _)| !active.contains(&(*h, 0)))
                .filter_map(|(h, x)| Some((h, self.held(x, &nodes, &d), x.pin?)))
                .collect();
            if kept.len() == active.len() && newly.is_empty() && brought.is_empty() {
                break;
            }
            if round == 8 {
                return Err(
                    "the support strings do not settle (taut and slack in turn 8 times)".into(),
                );
            }
            let mut next = kept;
            next.extend(newly.iter().map(|(c, _)| *c));
            next.extend(
                brought
                    .iter()
                    .flat_map(|&(h, ..)| (0..3).map(move |k| (h, k))),
            );
            next.sort_unstable();
            if newly.is_empty() && brought.is_empty() {
                let (dd, l, m) = self.newton_within(&d, &next, budget, 1.0, false)?;
                (d, lambda, mu) = (dd, l, m);
            } else {
                let (mut done, mut step) = (0.0_f64, 0.25_f64);
                let mut m = Vec::new();
                while done < 1.0 {
                    let target = (done + step).min(1.0);
                    let mut rod = self.clone();
                    for &(c, far) in &newly {
                        let s = &mut rod.holds[c.0].strings[c.1];
                        s.length = far + (s.length - far) * target;
                    }
                    for &(h, from, to) in &brought {
                        // (The last step at the post's top itself.)
                        let there = if target < 1.0 {
                            from + (to - from) * target
                        } else {
                            to
                        };
                        rod.holds[h].pin = Some(there);
                    }
                    match rod.newton_within(&d, &next, budget, 1.0, false) {
                        Ok(r) => {
                            (d, lambda, m) = r;
                            done = target;
                            step = (step * 2.0).min(0.5);
                        }
                        Err(e) => {
                            step /= 2.0;
                            if step < 1.0 / 64.0 {
                                let what = if newly.is_empty() {
                                    "post insulator"
                                } else {
                                    "support string"
                                };
                                return Err(format!("{what}: {e}"));
                            }
                        }
                    }
                }
                mu = m;
            }
            active = next;
        }
        Ok((d, lambda, mu, active))
    }

    /// How many times [`Rod::stable`] steps off an unstable equilibrium.
    const LEAVE: usize = 8;

    /// The solved shape `d`, or, when it is an unstable equilibrium (a
    /// saddle of the energy: the Hessian of the Lagrangian negative in
    /// some direction the constraints allow, [`Rod::least_curvature`]),
    /// the stable one reached from it: the shape is turned a little along
    /// that direction, each way, and solved again (the line search lowers
    /// the energy, so it moves off the saddle), the stable result of lower
    /// energy kept; again from there, at most [`Rod::LEAVE`] times. Newton
    /// converges to any equilibrium; a jumper held at points by strings
    /// can have several, and on a real line (2026-11-16) the rod solve
    /// returned saddles with tensions of 1.4–2.8 kN between two stable
    /// shapes of 0.2–0.5 kN — shapes no jumper keeps, up to 1.9 m outside
    /// its swing band.
    ///
    /// Expected cost: one symmetric eigen-decomposition of 2n × 2n (n ≤ 40
    /// pieces: ~0.1 ms) for a stable shape; a few more solves off a
    /// saddle. Exit clause: [`Rod::LEAVE`] steps; an error says it stayed
    /// unstable.
    #[allow(clippy::type_complexity)]
    fn stable(
        &self,
        mut d: Vec<V>,
        mut lambda: V,
        mut mu: Vec<f64>,
        mut active: Vec<(usize, usize)>,
        budget: &Budget,
    ) -> Result<(Vec<V>, V, Vec<f64>, Vec<(usize, usize)>), String> {
        let n = self.n();
        let stiffness_scale = (self.q.norm() * self.length() * self.mean_piece()
            + self.ei / self.mean_piece())
        .max(1e-9);
        // Stable for sure (the usual case): as the check below finds it,
        // the shape returned as it is — at a fraction of its cost.
        if self.surely_stable(&d, lambda, &mu, &active, 1e-9 * stiffness_scale) {
            return Ok((d, lambda, mu, active));
        }
        for _ in 0..Self::LEAVE {
            let (lowest, along) = self.least_curvature(&d, lambda, &mu, &active);
            if lowest >= -1e-9 * stiffness_scale {
                return Ok((d, lambda, mu, active));
            }
            // A turn of 0.1 rad at the piece turned most.
            let largest = (0..n)
                .map(|i| along[2 * i].hypot(along[2 * i + 1]))
                .fold(0.0, f64::max)
                .max(1e-12);
            let mut best: Option<(bool, f64, (Vec<V>, V, Vec<f64>, Vec<(usize, usize)>))> = None;
            for sign in [1.0, -1.0] {
                let turned = rotated(&d, &along, sign * 0.1 / largest);
                // Down the energy from there (Newton alone goes back to the
                // saddle), then Newton to the minimum.
                let Ok((down, _, _)) =
                    self.newton_by(&turned, &active, budget, 1.0, true, false, -2.0 * lowest)
                else {
                    continue;
                };
                let Ok((dd, l, m)) = self.newton_by(&down, &active, budget, 1.0, false, true, 0.0)
                else {
                    continue;
                };
                let Ok(found) = self.settle(dd, l, m, active.clone(), budget) else {
                    continue;
                };
                let (lo, _) = self.least_curvature(&found.0, found.1, &found.2, &found.3);
                let stable = lo >= -1e-9 * stiffness_scale;
                let energy = self.energy(&found.0);
                let better = match &best {
                    None => true,
                    Some((s, e, _)) => (stable && !*s) || (stable == *s && energy < *e),
                };
                if better {
                    best = Some((stable, energy, found));
                }
            }
            match best {
                Some((_, _, found)) => (d, lambda, mu, active) = found,
                None => break,
            }
        }
        let (lowest, _) = self.least_curvature(&d, lambda, &mu, &active);
        if lowest >= -1e-9 * stiffness_scale {
            Ok((d, lambda, mu, active))
        } else {
            Err(format!(
                "rod: only an unstable shape found (an equilibrium no wire keeps, after {} \
                 steps off it)",
                Self::LEAVE
            ))
        }
    }

    /// Whether the equilibrium `d` is stable for sure by
    /// [`Rod::stable`]'s measure — its least curvature
    /// ([`Rod::least_curvature`]) not below −`allowed` — found without
    /// its eigenvalues (O17's question 28, decided 2026-12-11): the
    /// Lagrangian's Hessian H over every direction, plus a penalty on
    /// leaving the constraints (ρ AᵀA, A the constraints' rows, ρ
    /// [`PENALTY`] times ‖H‖ / ‖AᵀA‖), plus half of `allowed` is positive
    /// definite (its Cholesky decomposition exists). Along the directions
    /// the constraints allow (A z = 0) the penalty is nought, so H's
    /// curvature there is above −`allowed`/2, its least too (the least
    /// curvature over a subspace is that of the reduced matrix): the check
    /// by eigenvalues finds it stable (the rounding of the two ways, of the
    /// order of n ε ‖H‖, within `allowed`'s margin of a half; the results
    /// compared before and after bit for bit). False otherwise (an unstable
    /// shape, or a stable one the penalty does not make positive, as a
    /// stiff rod pushed along its length): the check with its eigenvalues
    /// decides, as before.
    ///
    /// Expected cost: one Cholesky decomposition of 2n × 2n (~(2n)³/6
    /// operations) and AᵀA, against two symmetric eigen-decompositions of
    /// that size.
    fn surely_stable(
        &self,
        d: &[V],
        lambda: V,
        mu: &[f64],
        active: &[(usize, usize)],
        allowed: f64,
    ) -> bool {
        let n = self.n();
        let j = self.jacobian(d, lambda, mu, active);
        let h = j.view((0, 0), (2 * n, 2 * n)).into_owned();
        let mut h = (&h + h.transpose()) * 0.5;
        let a = j.view((2 * n, 0), (3 + active.len(), 2 * n)).into_owned();
        let ata = a.transpose() * &a;
        let (hn, an) = (h.norm(), ata.norm());
        if an > 0.0 {
            h += ata * (PENALTY * hn.max(allowed) / an);
        }
        for k in 0..2 * n {
            h[(k, k)] += 0.5 * allowed;
        }
        h.iter().all(|x| x.is_finite()) && h.cholesky().is_some()
    }

    /// The least curvature of the energy at the equilibrium `d` in the
    /// directions the constraints (far end, taut strings) allow — the
    /// smallest eigenvalue of the Lagrangian's Hessian on their tangent
    /// space, N·m per rad² — and that direction (2 per piece, as Newton's
    /// steps). Negative: an unstable equilibrium.
    fn least_curvature(
        &self,
        d: &[V],
        lambda: V,
        mu: &[f64],
        active: &[(usize, usize)],
    ) -> (f64, Vec<f64>) {
        let n = self.n();
        let j = self.jacobian(d, lambda, mu, active);
        let h = j.view((0, 0), (2 * n, 2 * n)).into_owned();
        let h = (&h + h.transpose()) * 0.5;
        let m = 3 + active.len();
        let a = j.view((2 * n, 0), (m, 2 * n)).into_owned();
        // The tangent space: the null space of the constraints' rows.
        let eig = (a.transpose() * &a).symmetric_eigen();
        let top = eig.eigenvalues.iter().copied().fold(0.0, f64::max);
        let free: Vec<usize> = (0..2 * n)
            .filter(|&k| eig.eigenvalues[k] <= 1e-10 * top)
            .collect();
        if free.is_empty() {
            return (f64::INFINITY, vec![0.0; 2 * n]);
        }
        let z = DMatrix::from_fn(2 * n, free.len(), |r, c| eig.eigenvectors[(r, free[c])]);
        let reduced = (z.transpose() * &h * &z).symmetric_eigen();
        let (k, lowest) = reduced
            .eigenvalues
            .iter()
            .copied()
            .enumerate()
            .min_by(|x, y| x.1.total_cmp(&y.1))
            .expect("one free direction");
        let along = &z * reduced.eigenvectors.column(k);
        (lowest, along.iter().copied().collect())
    }

    /// Newton from `start`, the strings in `active` taut, the others left
    /// out, to `within` times the tolerance; where no step
    /// improves it any more or the budget's steps run out, an error, or, as
    /// a `rough` start for another solve, taken wherever it stopped.
    /// (Before 2026-12-16 a shape within 10³ times the
    /// tolerance was taken too by the way through springs and on a rising
    /// wind's path: not one needs it any more, and a nearly floppy loop
    /// would be millimetres off.)
    fn newton_within(
        &self,
        start: &[V],
        active: &[(usize, usize)],
        budget: &Budget,
        within: f64,
        rough: bool,
    ) -> Result<(Vec<V>, V, Vec<f64>), String> {
        self.newton_by(start, active, budget, within, rough, false, 0.0)
    }

    /// [`Rod::newton_within`]; `near`: from a start near the equilibrium
    /// sought (the shape of a load a little different, [`Rod::solve_from`]):
    /// a step is taken where it lowers the residual — Newton's own measure
    /// for a root —, not the energy with its constraints' penalty, which
    /// near the constraints refuses Newton's full steps and creeps (on a
    /// real line's jumpers at 1000–1500 Pa: 150 iterations to 10³ times
    /// the tolerance). Stability is checked after ([`Rod::stable`]).
    /// `shift` (N·m per rad², 0: none) is added to the Hessian's diagonal
    /// at every step: more than its most negative curvature, every step
    /// goes down the energy — off a saddle to a minimum, not back
    /// ([`Rod::stable`]; linearly, not Newton's quadratic convergence).
    #[allow(clippy::too_many_arguments)]
    fn newton_by(
        &self,
        start: &[V],
        active: &[(usize, usize)],
        budget: &Budget,
        within: f64,
        rough: bool,
        near: bool,
        shift: f64,
    ) -> Result<(Vec<V>, V, Vec<f64>), String> {
        let n = self.n();
        let mut d: Vec<V> = start.iter().map(|x| x.normalize()).collect();
        let (moment_tol, gap_tol) = self.tolerances();
        let scaled = |r: &DVector<f64>| -> f64 {
            let mut worst: f64 = 0.0;
            for (k, v) in r.iter().enumerate() {
                let tol = if k < 2 * n { moment_tol } else { gap_tol };
                let r = v.abs() / tol;
                worst = if r.is_nan() {
                    f64::INFINITY
                } else {
                    worst.max(r)
                };
            }
            worst
        };
        // The line search lowers the energy plus ρ times the constraints'
        // violation, ρ above the constraint forces: with damping (a
        // positive definite Hessian) every step is a descent direction.
        // Near the solution, where energy differences are below rounding,
        // a step lowering the residual's squares is taken too.
        let squares = |r: &DVector<f64>| -> f64 {
            r.iter()
                .enumerate()
                .map(|(k, v)| (v / if k < 2 * n { moment_tol } else { gap_tol }).powi(2))
                .sum()
        };
        let lengths: Vec<f64> = active.iter().map(|&c| self.measure(c)).collect();
        let mut rho: f64 = 0.0;
        let band = self.band(active);
        let trace = ohl_core::env::var_os("OHL_ROD_TRACE").is_some();
        let mut run = budget.start();
        let (mut lambda, mut mu) = self.multipliers(&d, active);
        let mut r = self.residual(&d, lambda, &mu, active);
        let mut merit = scaled(&r);
        let mut damping = 1e-6;
        'newton: while merit > within || merit.is_nan() {
            if let Err(stop) = run.step() {
                if rough && merit.is_finite() {
                    break;
                }
                return Err(format!(
                    "rod did not converge: {stop}; residual {merit:.2e}× the tolerance"
                ));
            }
            let system = || {
                let mut jac = self.jacobian(&d, lambda, &mu, active);
                let diag = (0..2 * n).map(|k| jac[(k, k)].abs()).fold(0.0, f64::max);
                for k in 0..2 * n {
                    jac[(k, k)] += damping * diag.max(1e-12) + shift;
                }
                jac
            };
            // (Factored as the band it is, [`lu`]: nalgebra's decomposition
            // bit for bit, which is taken itself where a number is not
            // finite.)
            let right = -&r;
            let solved = lu::solve(system(), &right, band)
                .unwrap_or_else(|lu::NotFinite| system().lu().solve(&right));
            #[cfg(test)]
            lu::tests::check(system, &right, &solved);
            let Some(step) = solved.filter(|s| s.iter().all(|v| v.is_finite())) else {
                if rough && merit.is_finite() {
                    break;
                }
                return Err("rod: singular system".into());
            };
            // At most 0.3 rad of rotation per piece in one step.
            let largest = (0..n)
                .map(|i| step[2 * i].hypot(step[2 * i + 1]))
                .fold(0.0, f64::max);
            let mut factor = if largest > 0.3 { 0.3 / largest } else { 1.0 };
            loop {
                let trial = rotated(&d, step.as_slice(), factor);
                let tl = lambda + V::new(step[2 * n], step[2 * n + 1], step[2 * n + 2]) * factor;
                let tm: Vec<f64> = mu
                    .iter()
                    .enumerate()
                    .map(|(k, m)| m + step[2 * n + 3 + k] * factor)
                    .collect();
                let tr = self.residual(&trial, tl, &tm, active);
                let pull: f64 = tm
                    .iter()
                    .zip(&lengths)
                    .map(|(m, l)| 2.0 * m.abs() * l)
                    .sum();
                rho = rho.max(2.0 * (tl.norm() + pull) + 1.0);
                let (now, then) = (self.merit(&d, rho, active), self.merit(&trial, rho, active));
                if trace {
                    eprintln!(
                        "rod {}: merit {merit:.3e} → {:.3e}, factor {factor}, damping {damping:.1e}",
                        run.iterations(),
                        scaled(&tr)
                    );
                }
                let lower = then < now - 1e-13 * now.abs().max(1e-9);
                let level = (then - now).abs() <= 1e-13 * now.abs().max(1e-9);
                let accepted = if near {
                    squares(&tr) < squares(&r)
                } else {
                    lower || (level && squares(&tr) < squares(&r))
                };
                if accepted {
                    let tmerit = scaled(&tr);
                    damping = if factor == 1.0 {
                        (damping * DAMPING_AFTER_FULL).max(1e-12)
                    } else if factor >= DAMPING_HELD {
                        damping
                    } else {
                        damping * 10.0
                    };
                    (d, lambda, mu, r, merit) = (trial, tl, tm, tr, tmerit);
                    if factor < 1.0 {
                        // A cut step's multipliers are not Newton's.
                        (lambda, mu) = self.multipliers(&d, active);
                        r = self.residual(&d, lambda, &mu, active);
                        merit = scaled(&r);
                    }
                    break;
                }
                factor *= 0.5;
                if factor < 1e-4 {
                    // No progress along this step: more damping (a
                    // shorter, steeper step) next time.
                    damping *= 100.0;
                    if damping > 1e8 {
                        // Stalled.
                        if rough && merit.is_finite() {
                            break 'newton;
                        }
                        return Err(format!(
                            "rod: no step lowers the residual ({merit:.2e}× the tolerance)"
                        ));
                    }
                    break;
                }
            }
        }
        Ok((d, lambda, mu))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn budget() -> Budget {
        Budget::new().max_iterations(200)
    }

    /// The Newton steps' linear solve ([`lu::solve`]) on the rods' own
    /// Jacobians, along their solves: the one looking at every entry bit
    /// for bit, nalgebra's but for the sign of a zero — free, held by taut
    /// strings, by strings as springs.
    #[test]
    fn the_rods_jacobians_solve_as_in_full() {
        use lu::tests::{full, same, same_but_zeros};
        // The loop jumper (two holds of V strings, taut) from its start and
        // solved, the gate jumper.
        let start = loop_start();
        // A rod, the directions at which its Jacobian is taken, its taut strings.
        type Taken = (Rod, Vec<V>, Vec<(usize, usize)>);
        let mut rods: Vec<Taken> = Vec::new();
        for p in [0.0, 140.0, 300.0] {
            let rod = loop_jumper(p);
            let s = rod.solve(&start, &budget()).unwrap();
            rods.push((rod.clone(), start.clone(), Vec::new()));
            rods.push((rod, s.directions.clone(), s.active.clone()));
        }
        let gate = gate_jumper();
        let s = gate
            .solve_through_springs(&sagging_start(&gate), &budget())
            .unwrap();
        rods.push((gate.clone(), s.directions.clone(), s.active.clone()));
        // Their strings as springs, engaged.
        let springs = |rod: &Rod| Rod {
            springs: 800.0,
            ..rod.clone()
        };
        rods.push((springs(&gate), sagging_start(&gate), Vec::new()));
        rods.push((springs(&gate), s.directions.clone(), Vec::new()));
        rods.push((springs(&loop_jumper(140.0)), start.clone(), Vec::new()));
        for (k, (rod, d, active)) in rods.iter().enumerate() {
            let d: Vec<V> = d.iter().map(|x| x.normalize()).collect();
            let (l, m) = rod.multipliers(&d, active);
            let mut j = rod.jacobian(&d, l, &m, active);
            let diag = (0..j.nrows()).map(|i| j[(i, i)].abs()).fold(0.0, f64::max);
            for i in 0..2 * rod.n() {
                j[(i, i)] += 1e-6 * diag;
            }
            let r = rod.residual(&d, l, &m, active);
            let right = -&r;
            let ours = lu::solve(j.clone(), &right, rod.band(active)).expect("finite");
            assert!(ours.is_some(), "rod {k}");
            assert!(same(&ours, &full(&j, &right)), "rod {k}");
            assert!(
                same_but_zeros(&ours, &j.lu().solve(&right)),
                "rod {k}, nalgebra's"
            );
        }
    }

    fn string(top: V, length: f64) -> RodString {
        RodString {
            top,
            length,
            push: false,
        }
    }

    /// Without bending stiffness the rod hangs as the inextensible
    /// catenary: z = a cosh(x / a) through both ends.
    #[test]
    fn a_hinged_rod_hangs_as_a_catenary() {
        // a = 2: half span 1.5, length 2 a sinh(1.5 / a).
        let a = 2.0_f64;
        let half = 1.5;
        let length = 2.0 * a * (half / a).sinh();
        let rod = Rod::uniform(
            V::new(-half, 0.0, 0.0),
            V::new(half, 0.0, 0.0),
            length,
            60,
            V::new(0.0, 0.0, -10.0),
            0.0,
        );
        let start: Vec<V> = (0..60)
            .map(|i| V::new(1.0, 0.0, if i < 30 { -0.5 } else { 0.5 }))
            .collect();
        let s = rod.solve(&start, &budget()).unwrap();
        let low = s.points.iter().map(|p| p.z).fold(f64::INFINITY, f64::min);
        let exact = a - a * (half / a).cosh();
        assert!((low - exact).abs() < 0.01, "{low} vs {exact}");
        // Tension at the ends: w a cosh(x / a).
        let t = 10.0 * a * (half / a).cosh();
        assert!(
            (s.max_tension / t - 1.0).abs() < 0.02,
            "{} vs {t}",
            s.max_tension
        );
    }

    /// Side wind moves a jumper whose clamps point it downwards (jumper
    /// terminals angled down) less than a hinged one, and less the stiffer
    /// it is; it leaves its ends in the clamps' directions. (With clamps
    /// rising along the spans the bend at the clamps eases as the jumper
    /// swings sideways, and it swings further than a hinged one: physics,
    /// not a fault.)
    #[test]
    fn clamped_ends_hold_the_rod_against_the_wind() {
        let rod = |ei: f64, q: V| Rod {
            start: (ei > 0.0).then(|| V::new(1.0, 0.0, -0.5).normalize()),
            end: (ei > 0.0).then(|| V::new(1.0, 0.0, 0.5).normalize()),
            ..Rod::uniform(V::zeros(), V::new(4.0, 0.0, 0.0), 5.0, 30, q, ei)
        };
        let start: Vec<V> = (0..30)
            .map(|i| V::new(1.0, 0.0, if i < 15 { -0.6 } else { 0.6 }))
            .collect();
        let (still, windy) = (V::new(0.0, 0.0, -15.0), V::new(0.0, 10.0, -15.0));
        // How far the wind moves the middle of the jumper (from the still
        // shape, as the wind rises).
        let moved = |ei: f64| {
            let a = rod(ei, still).solve(&start, &budget()).unwrap();
            let b = rod(ei, windy).solve(&a.directions, &budget()).unwrap();
            (b.points[15] - a.points[15]).norm()
        };
        let (hinged, clamped, stiff) = (moved(0.0), moved(20.0), moved(200.0));
        assert!(clamped < 0.9 * hinged, "{clamped} vs {hinged}");
        assert!(stiff < 0.7 * clamped, "{stiff} vs {clamped}");
        let s = rod(20.0, windy).solve(&start, &budget()).unwrap();
        let angle = s.directions[0].angle(&V::new(1.0, 0.0, -0.5)).to_degrees();
        assert!(angle < 10.0, "{angle}");
    }

    /// The Jacobian matches finite differences of the residual: pieces of
    /// different lengths, a string at a node and a V at a clamp's middle,
    /// all taut.
    #[test]
    fn jacobian_matches_finite_differences() {
        let rod = Rod {
            a: V::new(0.0, 0.0, 0.0),
            b: V::new(3.0, 0.5, -0.2),
            pieces: vec![0.7, 0.5, 0.6, 0.1, 0.8, 0.9],
            q: V::new(0.0, 4.0, -15.0),
            ei: 30.0,
            springs: 0.0,
            start: Some(V::new(1.0, 0.1, 0.2).normalize()),
            end: Some(V::new(1.0, -0.1, -0.2).normalize()),
            holds: vec![
                RodHold {
                    piece: 2,
                    offset: 0.0,
                    load: V::new(0.0, 0.0, -20.0),
                    strings: vec![string(V::new(1.5, 0.0, 1.0), 1.5)],
                    pin: None,
                    along: None,
                },
                RodHold {
                    piece: 3,
                    offset: 0.5,
                    load: V::new(0.0, 0.0, -35.0),
                    strings: vec![
                        string(V::new(2.0, -1.0, 1.0), 1.8),
                        string(V::new(2.0, 1.0, 1.2), 1.6),
                    ],
                    pin: None,
                    along: None,
                },
            ],
        };
        let n = rod.n();
        let d: Vec<V> = (0..n)
            .map(|i| V::new(1.0, 0.1 * i as f64, -0.3 + 0.1 * i as f64).normalize())
            .collect();
        let active = rod.strings();
        let (lambda, mu) = (V::new(30.0, -5.0, 10.0), vec![7.0, -3.0, -5.0]);
        let j = rod.jacobian(&d, lambda, &mu, &active);
        let r0 = rod.residual(&d, lambda, &mu, &active);
        let h = 1e-6;
        let size = r0.len();
        assert_eq!(size, 2 * n + 3 + 3);
        for col in 0..size {
            let (mut dd, mut l, mut m) = (d.clone(), lambda, mu.clone());
            if col < 2 * n {
                let i = col / 2;
                let (e1, e2) = basis(d[i]);
                let v = if col % 2 == 0 { e1 } else { e2 } * h;
                dd[i] = (d[i] * v.norm().cos() + v.normalize() * v.norm().sin()).normalize();
            } else if col < 2 * n + 3 {
                l[col - 2 * n] += h;
            } else {
                m[col - 2 * n - 3] += h;
            }
            let r1 = rod.residual(&dd, l, &m, &active);
            for row in 0..size {
                let fd = (r1[row] - r0[row]) / h;
                // Rows of the rotations: the basis turns with dᵢ, which
                // only matters away from equilibrium (a twist term).
                let tol = 1e-3 * (1.0 + fd.abs())
                    + if row < 2 * n && col < 2 * n && row / 2 == col / 2 {
                        1e3
                    } else {
                        0.0
                    };
                assert!(
                    (j[(row, col)] - fd).abs() < tol,
                    "J[{row},{col}] = {} vs {fd}",
                    j[(row, col)]
                );
            }
        }
    }

    /// A clamp held fast at a post's top ([`RodHold::pin`]) beside one on a
    /// string: the Jacobian, with both kept and with both as springs, and the
    /// residual the energy's own gradient.
    #[test]
    fn a_point_held_fast_has_its_jacobian() {
        let rod = |springs: f64| Rod {
            a: V::zeros(),
            b: V::new(3.0, 0.5, -0.2),
            pieces: vec![0.7, 0.1, 0.6, 0.1, 0.8, 0.9],
            q: V::new(0.0, 4.0, -15.0),
            ei: 30.0,
            springs,
            start: Some(V::new(1.0, 0.1, 0.2).normalize()),
            end: None,
            holds: vec![
                RodHold {
                    piece: 1,
                    offset: 0.5,
                    load: V::new(0.0, 0.0, -20.0),
                    strings: Vec::new(),
                    pin: Some(V::new(0.8, 0.3, 0.1)),
                    along: None,
                },
                RodHold {
                    piece: 3,
                    offset: 0.5,
                    load: V::new(0.0, 0.0, -35.0),
                    strings: vec![string(V::new(1.6, 0.0, 1.0), 1.1)],
                    pin: None,
                    along: None,
                },
            ],
        };
        for springs in [0.0, 800.0] {
            let rod = rod(springs);
            let n = rod.n();
            let d: Vec<V> = (0..n)
                .map(|i| V::new(1.0, 0.1 * i as f64, -0.3 + 0.1 * i as f64).normalize())
                .collect();
            let (active, mu) = if springs == 0.0 {
                (
                    vec![(0, 0), (0, 1), (0, 2), (1, 0)],
                    vec![7.0, -3.0, 5.0, -4.0],
                )
            } else {
                (Vec::new(), Vec::new())
            };
            let lambda = V::new(30.0, -5.0, 10.0);
            let turned = |i: usize, axis: usize, h: f64| {
                let mut dd = d.clone();
                let mut step = vec![0.0; 2 * n];
                step[2 * i + axis] = h;
                dd[i] = rotated(&d, &step, 1.0)[i];
                dd
            };
            // The residual is the gradient of the energy less the
            // constraints' work, by central differences.
            let nodes_end = |d: &[V]| rod.nodes(d)[n] - rod.b;
            let lagrangian = |d: &[V]| {
                let nodes = rod.nodes(d);
                rod.energy(d)
                    - lambda.dot(&nodes_end(d))
                    - active
                        .iter()
                        .zip(&mu)
                        .map(|(&c, m)| m * rod.off(c, &nodes, d))
                        .sum::<f64>()
            };
            let r0 = rod.residual(&d, lambda, &mu, &active);
            let h = 1e-5;
            for i in 0..n {
                for axis in 0..2 {
                    let fd = (lagrangian(&turned(i, axis, h)) - lagrangian(&turned(i, axis, -h)))
                        / (2.0 * h);
                    let r = r0[2 * i + axis];
                    assert!(
                        (r - fd).abs() < 1e-5 * (1.0 + r.abs()),
                        "{springs} {i}: {r} {fd}"
                    );
                }
            }
            let j = rod.jacobian(&d, lambda, &mu, &active);
            let h = 1e-6;
            for col in 0..r0.len() {
                let (mut dd, mut l, mut m) = (d.clone(), lambda, mu.clone());
                if col < 2 * n {
                    dd = turned(col / 2, col % 2, h);
                } else if col < 2 * n + 3 {
                    l[col - 2 * n] += h;
                } else {
                    m[col - 2 * n - 3] += h;
                }
                let r1 = rod.residual(&dd, l, &m, &active);
                for row in 0..r0.len() {
                    // (A piece's own rows against its own turn: its basis
                    // turns with it, off balance; checked at rest by the
                    // solves' convergence.)
                    if row < 2 * n && col < 2 * n && row / 2 == col / 2 {
                        continue;
                    }
                    let fd = (r1[row] - r0[row]) / h;
                    assert!(
                        (j[(row, col)] - fd).abs() < 1e-3 * (1.0 + fd.abs()),
                        "{springs}: J[{row},{col}] = {} vs {fd}",
                        j[(row, col)]
                    );
                }
            }
        }
    }

    /// The strings as springs: the Jacobian of the residual with them.
    #[test]
    fn spring_jacobian_matches_finite_differences() {
        let rod = Rod {
            a: V::new(0.0, 0.0, 0.0),
            b: V::new(3.0, 0.5, -0.2),
            pieces: vec![0.7, 0.5, 0.6, 0.1, 0.8, 0.9],
            q: V::new(0.0, 4.0, -15.0),
            ei: 30.0,
            springs: 800.0,
            start: Some(V::new(1.0, 0.1, 0.2).normalize()),
            end: Some(V::new(1.0, -0.1, -0.2).normalize()),
            holds: vec![
                RodHold {
                    piece: 2,
                    offset: 0.0,
                    load: V::new(0.0, 0.0, -20.0),
                    strings: vec![string(V::new(1.5, 0.0, 1.0), 1.5)],
                    pin: None,
                    along: None,
                },
                RodHold {
                    piece: 3,
                    offset: 0.5,
                    load: V::new(0.0, 0.0, -35.0),
                    strings: vec![
                        string(V::new(2.0, -1.0, 1.0), 1.8),
                        string(V::new(2.0, 1.0, 1.2), 1.6),
                    ],
                    pin: None,
                    along: None,
                },
            ],
        };
        let n = rod.n();
        let d: Vec<V> = (0..n)
            .map(|i| V::new(1.0, 0.1 * i as f64, -0.3 + 0.1 * i as f64).normalize())
            .collect();
        // The strings as springs: no multipliers of their own; one
        // stretched, one slack, one that may push (pushed).
        let active = Vec::new();
        let (lambda, mu) = (V::new(30.0, -5.0, 10.0), Vec::new());
        let nodes = rod.nodes(&d);
        let engaged = rod
            .strings()
            .into_iter()
            .filter(|c| rod.spring_mu(*c, &nodes, &d) != 0.0)
            .count();
        assert!(engaged >= 1, "no spring engaged");
        let j = rod.jacobian(&d, lambda, &mu, &active);
        let r0 = rod.residual(&d, lambda, &mu, &active);
        let h = 1e-6;
        let size = r0.len();
        assert_eq!(size, 2 * n + 3);
        for col in 0..size {
            let (mut dd, mut l, mut m) = (d.clone(), lambda, mu.clone());
            if col < 2 * n {
                let i = col / 2;
                let (e1, e2) = basis(d[i]);
                let v = if col % 2 == 0 { e1 } else { e2 } * h;
                dd[i] = (d[i] * v.norm().cos() + v.normalize() * v.norm().sin()).normalize();
            } else if col < 2 * n + 3 {
                l[col - 2 * n] += h;
            } else {
                m[col - 2 * n - 3] += h;
            }
            let r1 = rod.residual(&dd, l, &m, &active);
            for row in 0..size {
                let fd = (r1[row] - r0[row]) / h;
                // Rows of the rotations: the basis turns with dᵢ, which
                // only matters away from equilibrium (a twist term).
                let tol = 1e-3 * (1.0 + fd.abs())
                    + if row < 2 * n && col < 2 * n && row / 2 == col / 2 {
                        1e3
                    } else {
                        0.0
                    };
                assert!(
                    (j[(row, col)] - fd).abs() < tol,
                    "J[{row},{col}] = {} vs {fd}",
                    j[(row, col)]
                );
            }
        }
    }

    /// A support string over the middle lifts it to the string's length
    /// from the top and carries part of the weight.
    #[test]
    fn a_support_string_holds_the_rod() {
        for ei in [0.0, 20.0] {
            let rod = Rod {
                start: (ei > 0.0).then(|| V::new(1.0, 0.0, -0.5).normalize()),
                end: (ei > 0.0).then(|| V::new(1.0, 0.0, 0.5).normalize()),
                holds: vec![RodHold {
                    piece: 15,
                    offset: 0.0,
                    load: V::new(0.0, 0.0, -20.0),
                    strings: vec![string(V::new(2.0, 0.0, 0.5), 1.0)],
                    pin: None,
                    along: None,
                }],
                ..Rod::uniform(
                    V::zeros(),
                    V::new(4.0, 0.0, 0.0),
                    5.0,
                    30,
                    V::new(0.0, 0.0, -15.0),
                    ei,
                )
            };
            let start: Vec<V> = (0..30)
                .map(|i| V::new(1.0, 0.0, if i < 15 { -0.6 } else { 0.6 }))
                .collect();
            let s = rod.solve(&start, &budget()).unwrap();
            let (clamp, force) = (s.holds[0].point, s.holds[0].forces[0]);
            assert!(((clamp - V::new(2.0, 0.0, 0.5)).norm() - 1.0).abs() < 1e-6);
            // About the weight of rod and string (the rod pulls down on it).
            assert!(force > 40.0 && force < 300.0, "{force}");
        }
    }

    /// A rod of 4 m between ends 3 m apart at the same height: 0.1 m
    /// pieces, the 20th (1.9–2.0 m from A) a clamp held at its middle by
    /// `strings`, 30 N hanging there.
    fn clamped_rod(ei: f64, q: V, strings: Vec<RodString>) -> (Rod, Vec<V>) {
        let rod = Rod {
            holds: vec![RodHold {
                piece: 19,
                offset: 0.5,
                load: V::new(0.0, 0.0, -30.0),
                strings,
                pin: None,
                along: None,
            }],
            ..Rod::uniform(V::zeros(), V::new(3.0, 0.0, 0.0), 3.9, 39, q, ei)
        };
        let start = (0..39)
            .map(|i| V::new(1.0, 0.0, if i < 19 { -0.6 } else { 0.6 }))
            .collect();
        (rod, start)
    }

    /// An I-string over the clamp's middle in still air: plumb, carrying
    /// the weight hanging on it (the clamp's, and the rod's less what its
    /// ends carry); the rod is straight through the clamp. Stiff (EI
    /// 50 N·m²), the plumb shape is a saddle of the energy — the rod, 0.9 m
    /// longer than its ends are apart, bent down to the clamp and back up
    /// buckles out of that plane: the string swings to the side and the rod
    /// bends less (until this change the solve stopped on the saddle, and
    /// this test asked for it).
    #[test]
    fn an_i_string_holds_a_clamp_plumb() {
        let (stiff, start) = clamped_rod(
            50.0,
            V::new(0.0, 0.0, -15.0),
            vec![string(V::new(1.5, 0.0, 1.0), 1.5)],
        );
        let (d, l, m) = stiff
            .newton_within(&start, &[], &budget(), 1.0, false)
            .unwrap();
        let (d, l, m, a) = stiff.settle(d, l, m, Vec::new(), &budget()).unwrap();
        let plumb = stiff.nodes(&d)[19];
        assert!(plumb.y.abs() < 1e-9, "{plumb:?}");
        assert!(stiff.least_curvature(&d, l, &m, &a).0 < -1.0);
        let s = stiff.solve(&start, &budget()).unwrap();
        assert!(stability(&stiff, &s) > 0.0);
        assert!(stiff.energy(&s.directions) < stiff.energy(&d) - 50.0);
        let arm = s.holds[0].point - V::new(1.5, 0.0, 1.0);
        assert!((arm.norm() - 1.5).abs() < 1e-9, "{}", arm.norm());
        assert!(arm.y.abs() > 0.5, "swung to the side: {arm:?}");
        {
            let ei = 0.0;
            let w = 15.0;
            let (rod, start) = clamped_rod(
                ei,
                V::new(0.0, 0.0, -w),
                vec![string(V::new(1.5, 0.0, 1.0), 1.5)],
            );
            let started = std::time::Instant::now();
            let s = rod.solve(&start, &budget()).unwrap();
            println!("EI {ei}: {:.1?}", started.elapsed());
            let h = &s.holds[0];
            // At the string's length below its top, plumb.
            let arm = h.point - V::new(1.5, 0.0, 1.0);
            assert!((arm.norm() - 1.5).abs() < 1e-9, "{}", arm.norm());
            assert!(arm.xy().norm() < 1e-9, "{arm:?}");
            // Straight through: the clamp's ends and middle on one line,
            // the direction in the direction out.
            let (p0, p1) = (s.points[19], s.points[20]);
            assert!(((p1 - p0).normalize() - h.direction).norm() < 1e-9);
            assert!(((p0 + p1) * 0.5 - h.point).norm() < 1e-12);
            // Symmetric: the clamp level.
            assert!(h.direction.z.abs() < 1e-6, "{:?}", h.direction);
            // The string carries the weight hanging on it: the clamp's,
            // and the rod's less what its ends carry. Hinged, the tension
            // at the end pieces' middles is along them (the largest, at
            // the ends, the highest points): each end carries its vertical
            // part and half its piece. (Stiff, the rod lifted in its middle
            // pulls its hinged ends down: the string carries more.)
            let total = w * 3.9 + 30.0;
            assert!(h.forces[0] > 30.0, "{}", h.forces[0]);
            if ei == 0.0 {
                assert!(h.forces[0] > 30.0 && h.forces[0] < total, "{}", h.forces[0]);
                let slope = (s.points[1] - s.points[0]).normalize().z.abs();
                let ends = 2.0 * (s.max_tension * slope + 0.5 * w * 0.1);
                assert!(
                    (h.forces[0] + ends - total).abs() < 1e-6 * total,
                    "string {} + ends {ends} vs {total}",
                    h.forces[0]
                );
            }
        }
    }

    /// Wind across a V-held clamp: the clamp swings with the wind, the
    /// leg on the wind side holds, the leg to leeward goes slack (it
    /// would push); in still air both hold. No string pushes.
    #[test]
    fn a_v_held_clamp_lets_a_leg_go_slack_in_the_wind() {
        let leg = 2.0_f64.sqrt();
        let legs = vec![
            string(V::new(1.5, -1.0, 1.0), leg),
            string(V::new(1.5, 1.0, 1.0), leg),
        ];
        let (still, start) = clamped_rod(50.0, V::new(0.0, 0.0, -15.0), legs.clone());
        let s = still.solve(&start, &budget()).unwrap();
        let h = &s.holds[0];
        assert!(h.forces.iter().all(|f| *f > 1.0), "{:?}", h.forces);
        assert!(
            (h.point - V::new(1.5, 0.0, 0.0)).norm() < 1e-3,
            "{:?}",
            h.point
        );
        // The wind towards +y: the clamp swings about the leg from −y; the
        // leg from +y is slack.
        let (windy, _) = clamped_rod(50.0, V::new(0.0, 25.0, -15.0), legs);
        let w = windy.solve(&s.directions, &budget()).unwrap();
        let h = &w.holds[0];
        assert!(h.forces[0] > 1.0 && h.forces[1] == 0.0, "{:?}", h.forces);
        assert!(h.point.y > 0.05, "{:?}", h.point);
        assert!(((h.point - V::new(1.5, -1.0, 1.0)).norm() - leg).abs() < 1e-9);
        assert!((h.point - V::new(1.5, 1.0, 1.0)).norm() < leg);
        // Straight through it.
        assert!(((w.points[20] - w.points[19]).normalize() - h.direction).norm() < 1e-9);
    }

    /// Two clamps of 0.08 m, each on an I-string, in a side wind, without
    /// bending stiffness: both strings taut at their lengths, swung with
    /// the wind, the rod straight through each clamp.
    #[test]
    fn two_clamps_hold_the_rod() {
        let mut pieces = vec![0.1; 9];
        pieces.push(0.08);
        pieces.extend(vec![0.1; 19]);
        pieces.push(0.08);
        pieces.extend(vec![0.1; 9]);
        let rod = Rod {
            a: V::zeros(),
            b: V::new(3.4, 0.0, 0.0),
            pieces,
            q: V::new(0.0, 3.0, -15.0),
            ei: 0.0,
            springs: 0.0,
            start: None,
            end: None,
            holds: [(9, 0.94), (29, 2.96)]
                .into_iter()
                .map(|(piece, x)| RodHold {
                    piece,
                    offset: 0.5,
                    load: V::new(0.0, 0.0, -10.0),
                    strings: vec![string(V::new(x, 0.0, 0.8), 1.0)],
                    pin: None,
                    along: None,
                })
                .collect(),
        };
        let start: Vec<V> = (0..39)
            .map(|i| V::new(1.0, 0.0, if i < 19 { -0.6 } else { 0.6 }))
            .collect();
        let started = std::time::Instant::now();
        let s = rod.solve(&start, &budget()).unwrap();
        println!("two clamps: {:.1?}", started.elapsed());
        for (h, (piece, x)) in s.holds.iter().zip([(9, 0.94), (29, 2.96)]) {
            assert!(h.forces[0] > 1.0, "{:?}", h.forces);
            assert!(((h.point - V::new(x, 0.0, 0.8)).norm() - 1.0).abs() < 1e-9);
            let through = (s.points[piece + 1] - s.points[piece]).normalize();
            assert!((through - h.direction).norm() < 1e-12);
            // The wind swings it sideways.
            assert!(h.point.y > 0.01, "{:?}", h.point);
        }
    }

    /// An invented 17.1 m jumper in the wind, held by two I strings and,
    /// near its far end, by a V that may push whose tops are one above the
    /// other (it swings like a gate about them). The jumper hangs blown
    /// away from the strings; pulled up to their lengths in steps from
    /// there, it locks where the stretch to the V is straight (the V swung
    /// the wrong way), yet a shape holding every string exists.
    fn gate_jumper() -> Rod {
        let mut pieces = vec![6.5 / 16.0; 16];
        pieces.push(0.1);
        pieces.extend(vec![3.3 / 8.0; 8]);
        pieces.push(0.1);
        pieces.extend(vec![3.4 / 8.0; 8]);
        pieces.push(0.1);
        pieces.extend(vec![3.6 / 8.0; 8]);
        let push = |top: V, length: f64| RodString {
            top,
            length,
            push: true,
        };
        Rod {
            a: V::zeros(),
            b: V::new(14.0, 6.0, -1.5),
            pieces,
            q: V::new(8.0, -20.0, -22.0),
            ei: 1000.0,
            springs: 0.0,
            start: Some(V::new(0.9, 0.3, -0.3).normalize()),
            end: Some(V::new(0.6, 0.8, 0.0).normalize()),
            holds: vec![
                RodHold {
                    piece: 16,
                    offset: 0.5,
                    load: V::new(20.0, -30.0, -130.0),
                    strings: vec![string(V::new(4.0, 3.5, 0.6), 3.3)],
                    pin: None,
                    along: None,
                },
                RodHold {
                    piece: 25,
                    offset: 0.5,
                    load: V::new(20.0, -30.0, -130.0),
                    strings: vec![string(V::new(7.0, 5.5, 0.6), 3.3)],
                    pin: None,
                    along: None,
                },
                RodHold {
                    piece: 34,
                    offset: 0.5,
                    load: V::new(0.0, 0.0, -250.0),
                    strings: vec![
                        push(V::new(9.4, 3.0, 0.6), 5.0),
                        push(V::new(9.5, 3.5, -2.1), 3.5),
                    ],
                    pin: None,
                    along: None,
                },
            ],
        }
    }

    /// A jumper's loop held at two clamps on V strings (two legs each,
    /// that may push), 13.5 m between its ends, 17.6 m long: the
    /// geometry of a real line's jumper rounded (2026-11-16), in the wind
    /// `pressure` (Pa) across it. It has two stable shapes, the loop lying
    /// to either side, at every pressure up to 300 Pa at least.
    fn loop_jumper(pressure: f64) -> Rod {
        let mut pieces = vec![0.446; 9];
        pieces.push(0.1);
        pieces.extend(vec![0.4265; 23]);
        pieces.push(0.1);
        pieces.extend(vec![0.428; 8]);
        let v_string = |upper: V, lower: V| {
            vec![
                RodString {
                    top: upper,
                    length: 4.921,
                    push: true,
                },
                RodString {
                    top: lower,
                    length: 3.6,
                    push: true,
                },
            ]
        };
        Rod {
            a: V::zeros(),
            b: V::new(10.02, 8.95, -1.03),
            pieces,
            q: V::new(-0.0246 * pressure, 0.0275 * pressure, -21.84),
            ei: 1000.0,
            springs: 0.0,
            start: Some(V::new(0.533, 0.583, -0.614).normalize()),
            end: Some(V::new(0.711, 0.534, 0.459).normalize()),
            holds: vec![
                RodHold {
                    piece: 9,
                    offset: 0.5,
                    load: V::new(0.0, 0.0, -250.0),
                    strings: v_string(V::new(3.73, 4.08, 0.25), V::new(3.59, 4.03, -3.05)),
                    pin: None,
                    along: None,
                },
                RodHold {
                    piece: 33,
                    offset: 0.5,
                    load: V::new(0.0, 0.0, -250.0),
                    strings: v_string(V::new(5.50, 5.67, 0.25), V::new(5.57, 5.80, -3.05)),
                    pin: None,
                    along: None,
                },
            ],
        }
    }

    /// The hinged catenary's start of the loop jumper (as `Stiff::solve`
    /// takes it) at 140 Pa, rounded.
    fn loop_start() -> Vec<V> {
        let v = V::new;
        vec![
            v(0.110, 0.212, -0.377),
            v(0.117, 0.217, -0.372),
            v(0.124, 0.222, -0.367),
            v(0.133, 0.227, -0.360),
            v(0.141, 0.232, -0.354),
            v(0.151, 0.238, -0.346),
            v(0.161, 0.244, -0.337),
            v(0.172, 0.250, -0.327),
            v(0.184, 0.257, -0.315),
            v(0.042, 0.058, -0.069),
            v(0.190, 0.253, -0.286),
            v(0.201, 0.258, -0.273),
            v(0.213, 0.264, -0.258),
            v(0.226, 0.270, -0.240),
            v(0.239, 0.275, -0.222),
            v(0.253, 0.280, -0.198),
            v(0.265, 0.284, -0.176),
            v(0.279, 0.287, -0.148),
            v(0.290, 0.288, -0.121),
            v(0.302, 0.288, -0.089),
            v(0.311, 0.286, -0.057),
            v(0.319, 0.282, -0.025),
            v(0.324, 0.276, 0.010),
            v(0.328, 0.270, 0.041),
            v(0.329, 0.260, 0.077),
            v(0.329, 0.250, 0.106),
            v(0.326, 0.238, 0.136),
            v(0.322, 0.227, 0.163),
            v(0.317, 0.215, 0.188),
            v(0.311, 0.202, 0.211),
            v(0.304, 0.190, 0.230),
            v(0.297, 0.178, 0.250),
            v(0.290, 0.167, 0.265),
            v(0.066, 0.037, 0.065),
            v(0.281, 0.154, 0.283),
            v(0.273, 0.143, 0.297),
            v(0.266, 0.134, 0.307),
            v(0.259, 0.124, 0.317),
            v(0.252, 0.116, 0.326),
            v(0.246, 0.108, 0.333),
            v(0.239, 0.100, 0.340),
            v(0.234, 0.094, 0.346),
        ]
    }

    /// Whether the solved `shape` of `rod` is a stable equilibrium
    /// ([`Rod::least_curvature`] ≥ 0), and that curvature.
    fn stability(rod: &Rod, shape: &RodShape) -> f64 {
        let local = Rod {
            a: V::zeros(),
            b: rod.b - rod.a,
            ..rod.clone()
        };
        let (lambda, mu) = local.multipliers(&shape.directions, &shape.active);
        local
            .least_curvature(&shape.directions, lambda, &mu, &shape.active)
            .0
    }

    /// Newton converges to any equilibrium: from the hinged catenary, the
    /// loop jumper at 140 Pa was solved (before this change) at a saddle of
    /// its energy — 2.2 kN in a jumper hanging at 0.2–0.5 kN either side,
    /// a shape no jumper keeps (on the real line it lay 1.2–1.9 m outside
    /// any swing band). Now the solve steps off it to a stable shape.
    #[test]
    fn a_saddle_of_the_energy_is_not_a_solution() {
        let start = loop_start();
        for p in [100.0, 130.0, 140.0, 150.0] {
            let rod = loop_jumper(p);
            // Newton and the strings alone: a saddle.
            let (d, l, m) = rod
                .newton_within(&start, &[], &budget(), 1.0, false)
                .unwrap();
            let (d, l, m, a) = rod.settle(d, l, m, Vec::new(), &budget()).unwrap();
            let (lowest, _) = rod.least_curvature(&d, l, &m, &a);
            assert!(lowest < -300.0, "{p}: {lowest}");
            assert!(rod.max_tension(&d, l, &m, &a) > 1400.0, "{p}");
            // The solve: stable, at the tension of the stable shapes.
            let s = rod.solve(&start, &budget()).unwrap();
            assert!(stability(&rod, &s) > 100.0, "{p}: {}", stability(&rod, &s));
            assert!(s.max_tension < 900.0, "{p}: {}", s.max_tension);
            // The far end where it is.
            assert!((s.points.last().unwrap() - rod.b).norm() < 1e-6);
        }
    }

    /// [`Rod::surely_stable`] never calls stable a shape the check by
    /// eigenvalues ([`Rod::least_curvature`]) does not: on the loop
    /// jumper's saddles and stable shapes from still air to 300 Pa and on
    /// the gate jumper (its least curvature then at least −half the
    /// allowance); the saddles are not; and most stable shapes are found
    /// so (the check by eigenvalues not needed), those held by strings too
    /// (the constraints' penalty, [`PENALTY`]).
    #[test]
    fn surely_stable_shapes_are_stable() {
        let start = loop_start();
        let (mut sure, mut shapes) = (0, 0);
        let mut check = |rod: &Rod, d: &[V], l: V, m: &[f64], a: &[(usize, usize)]| {
            let scale = (rod.q.norm() * rod.length() * rod.mean_piece()
                + rod.ei / rod.mean_piece())
            .max(1e-9);
            let allowed = 1e-9 * scale;
            let (lowest, _) = rod.least_curvature(d, l, m, a);
            let quick = rod.surely_stable(d, l, m, a, allowed);
            if quick {
                assert!(lowest >= -0.5 * allowed, "{lowest} {allowed}");
            }
            shapes += 1;
            sure += usize::from(quick);
            quick
        };
        for p in [100.0, 130.0, 140.0, 150.0] {
            let rod = loop_jumper(p);
            let (d, l, m) = rod
                .newton_within(&start, &[], &budget(), 1.0, false)
                .unwrap();
            let (d, l, m, a) = rod.settle(d, l, m, Vec::new(), &budget()).unwrap();
            assert!(!check(&rod, &d, l, &m, &a), "a saddle at {p} Pa");
        }
        for p in [0.0, 50.0, 100.0, 200.0, 300.0] {
            let rod = loop_jumper(p);
            let s = rod.solve(&start, &budget()).unwrap();
            let (l, m) = rod.multipliers(&s.directions, &s.active);
            check(&rod, &s.directions, l, &m, &s.active);
        }
        let rod = gate_jumper();
        let s = rod
            .solve_through_springs(&sagging_start(&rod), &budget())
            .unwrap();
        let (l, m) = rod.multipliers(&s.directions, &s.active);
        check(&rod, &s.directions, l, &m, &s.active);
        // A jumper as cut (no strings): hinged, clamped, stiff; still air
        // and wind. The stiff one bowed by its clamps is pushed along its
        // length (its pieces in compression): the Hessian over every
        // direction is not positive there, though the shape is stable —
        // the check by eigenvalues decides it, as before.
        for (ei, q) in [
            (0.0, V::new(0.0, 0.0, -15.0)),
            (20.0, V::new(0.0, 0.0, -15.0)),
            (200.0, V::new(0.0, 10.0, -15.0)),
        ] {
            let rod = Rod {
                start: (ei > 0.0).then(|| V::new(1.0, 0.0, -0.5).normalize()),
                end: (ei > 0.0).then(|| V::new(1.0, 0.0, 0.5).normalize()),
                ..Rod::uniform(V::zeros(), V::new(4.0, 0.0, 0.0), 5.0, 30, q, ei)
            };
            let s = rod.solve(&sagging_start(&rod), &budget()).unwrap();
            let (l, m) = rod.multipliers(&s.directions, &s.active);
            let quick = check(&rod, &s.directions, l, &m, &s.active);
            assert!(quick || ei > 100.0, "{ei} {q:?}");
            let (lowest, _) = rod.least_curvature(&s.directions, l, &m, &s.active);
            assert!(lowest > 0.0, "{ei}: stable");
        }
        // (9 of 13 on 2026-12-11: every stable shape here, none of the
        // four saddles.)
        assert!(sure >= 8, "{sure} of {shapes}");
    }

    /// The loop jumper has two stable shapes at every pressure up to
    /// 300 Pa (the loop lying to either side). As the wind rises from
    /// still air it keeps the one it hangs in ([`crate::jumper::rise`]):
    /// no jump between 10 Pa steps, every shape stable, no snap; solved
    /// from the hinged catenary at each pressure instead, the shape found
    /// changes to the other one between 60 and 200 Pa (by 1.9–3.6 m).
    #[test]
    fn the_loop_keeps_its_shape_as_the_wind_rises() {
        let start = loop_start();
        let solve = |p: f64, from: Option<&RodShape>| match from {
            Some(f) => loop_jumper(p).solve_from(f, &budget()),
            None => loop_jumper(p).solve(&start, &budget()),
        };
        let mut last: Option<RodShape> = None;
        let mut p = 0.0;
        while p <= 300.0 {
            let (s, snap) = crate::jumper::rise(p, solve).unwrap();
            assert_eq!(snap, None, "{p}");
            assert!(stability(&loop_jumper(p), &s) > 100.0, "{p}");
            if let Some(l) = &last {
                let moved = l
                    .points
                    .iter()
                    .zip(&s.points)
                    .map(|(a, b)| (a - b).norm())
                    .fold(0.0, f64::max);
                assert!(moved < 0.05, "{p}: {moved}");
            }
            last = Some(s);
            p += 10.0;
        }
        // From the hinged catenary at 200 Pa: the other shape.
        let cold = solve(200.0, None).unwrap();
        let (kept, _) = crate::jumper::rise(200.0, solve).unwrap();
        let apart = cold
            .points
            .iter()
            .zip(&kept.points)
            .map(|(a, b)| (a - b).norm())
            .fold(0.0, f64::max);
        assert!(apart > 1.5, "{apart}");
        assert!(stability(&loop_jumper(200.0), &cold) > 100.0);
    }

    /// The loop jumper has two stable shapes in still air too (2026-11-17,
    /// [`crate::jumper::WindPath::still_shapes`]): solved from its
    /// still-air shape mirrored about the vertical plane through its ends,
    /// the loop lies to the other side — more than 1.5 m from the first,
    /// stable as well; the first shape mirrored and solved again from its
    /// own mirror comes back to itself.
    #[test]
    fn the_loop_has_two_shapes_in_still_air() {
        let rod = loop_jumper(0.0);
        let first = rod.solve(&loop_start(), &budget()).unwrap();
        let mirrored = crate::jumper::mirror_about_chord(&first, rod.a, rod.b).unwrap();
        let other = rod.solve_from(&mirrored, &budget()).unwrap();
        let apart = |x: &RodShape, y: &RodShape| {
            x.points
                .iter()
                .zip(&y.points)
                .map(|(a, b)| (a - b).norm())
                .fold(0.0, f64::max)
        };
        assert!(apart(&first, &other) > 1.5, "{}", apart(&first, &other));
        assert!(stability(&rod, &first) > 100.0);
        assert!(stability(&rod, &other) > 100.0);
        let back = crate::jumper::mirror_about_chord(&other, rod.a, rod.b).unwrap();
        let again = rod.solve_from(&back, &budget()).unwrap();
        assert!(apart(&first, &again) < 1e-3, "{}", apart(&first, &again));
    }

    /// The start `Stiff::solve` takes: the rod hanging straight-ish down
    /// the chord (here: a parabola below it, sagging with the load).
    fn sagging_start(rod: &Rod) -> Vec<V> {
        let total = rod.length();
        let mut run = 0.0;
        let mut nodes = vec![rod.a];
        let sag = rod.q.normalize() * 2.5;
        for l in &rod.pieces {
            run += l;
            let t = run / total;
            nodes.push(rod.a + (rod.b - rod.a) * t + sag * (4.0 * t * (1.0 - t)));
        }
        nodes.windows(2).map(|w| w[1] - w[0]).collect()
    }

    #[test]
    fn a_rod_locked_on_its_way_to_its_strings_is_found_through_springs() {
        let rod = gate_jumper();
        let start = sagging_start(&rod);
        // The strings pulled to their lengths in steps alone: locked.
        let locked = rod.solve(&start, &budget());
        assert!(locked.is_err(), "the steps alone solve it now: {locked:?}");
        let s = rod.solve_through_springs(&start, &budget()).unwrap();
        // Every string holds: the I strings at most their lengths (taut
        // ones pull), the V's legs at theirs.
        for (h, held) in rod.holds.iter().zip(&s.holds) {
            for (string, force) in h.strings.iter().zip(&held.forces) {
                let far = (held.point - string.top).norm();
                if string.push || *force > 0.0 {
                    assert!(
                        (far - string.length).abs() < 1e-6,
                        "{far} vs {}",
                        string.length
                    );
                } else {
                    assert!(far < string.length + 1e-9, "{far} vs {}", string.length);
                }
            }
        }
        // The V swung towards the I strings, against the wind (+y): the
        // stretches between the held points not straight.
        let v = s.holds[2].point;
        assert!(v.y > 5.0, "{v:?}");
        let along = |h: usize| {
            let x = &rod.holds[h];
            rod.pieces[..x.piece].iter().sum::<f64>() + rod.pieces[x.piece] * x.offset
        };
        let chord = (s.holds[2].point - s.holds[1].point).norm();
        assert!(chord < along(2) - along(1) - 0.01, "{chord}");
        // An equilibrium: the far end balances the loads (the rod's own,
        // the held points', the strings') with what holds A.
        let mut total = rod.q * rod.length();
        for h in &rod.holds {
            total += h.load;
        }
        for (h, held) in rod.holds.iter().zip(&s.holds) {
            for (string, force) in h.strings.iter().zip(&held.forces) {
                total += (string.top - held.point).normalize() * *force;
            }
        }
        let [at_a, at_b] = s.end_forces;
        assert!(
            (at_a + at_b - total).norm() < 1e-6 * total.norm(),
            "{at_a} {at_b} {total}"
        );
    }

    /// A 5 m rod between ends 4 m apart, its middle (2.5 m along it)
    /// pinned by three 1 m struts (strings that may push) at a point 1 cm,
    /// then 10 cm, farther than 2.5 m from A: no shape holds it (each strut
    /// alone could reach). Said so in words, with by about how much and
    /// where, instead of a residual.
    #[test]
    fn a_rod_too_short_for_its_strings_says_by_how_much() {
        for cut in [0.01, 0.1] {
            let dir = V::new(1.0, 0.0, -0.2).normalize();
            let pin = dir * (2.5 + cut);
            let strut = |x: V| RodString {
                top: pin + x.normalize(),
                length: 1.0,
                push: true,
            };
            let rod = Rod {
                holds: vec![RodHold {
                    piece: 24,
                    offset: 0.5,
                    load: V::new(0.0, 0.0, -20.0),
                    strings: vec![
                        strut(V::new(0.3, 0.0, 0.95)),
                        strut(V::new(0.3, 0.8, 0.52)),
                        strut(V::new(0.3, -0.8, 0.52)),
                    ],
                    pin: None,
                    along: None,
                }],
                ..Rod::uniform(
                    V::zeros(),
                    V::new(4.0, 0.0, 0.0),
                    5.0,
                    49,
                    V::new(0.0, 3.0, -15.0),
                    20.0,
                )
            };
            let start = sagging_start(&rod);
            assert!(rod.solve(&start, &budget()).is_err());
            let e = rod.solve_through_springs(&start, &budget()).unwrap_err();
            assert!(
                e.starts_with("too short to reach where its strings hold it"),
                "{e}"
            );
            assert!(e.contains("the point 2.50 m along it about"), "{e}");
            let mm: f64 = e
                .split("about ")
                .nth(1)
                .and_then(|x| x.split(" mm").next())
                .and_then(|x| x.parse().ok())
                .unwrap_or_else(|| panic!("{e}"));
            assert!(
                mm > 0.8 * cut * 1e3 && mm < 1.2 * cut * 1e3,
                "{mm} mm for {cut} m: {e}"
            );
        }
    }

    /// A stiff loop: 4 m of wire between level clamps 2.6 m apart, both held
    /// 40° upwards.
    fn arched_loop() -> Rod {
        Rod {
            start: Some(V::new(0.766, 0.0, 0.643).normalize()),
            end: Some(V::new(0.766, 0.0, -0.643).normalize()),
            ..Rod::uniform(
                V::zeros(),
                V::new(2.6, 0.0, 0.0),
                4.0,
                34,
                V::new(0.0, 0.0, -16.0),
                550.0,
            )
        }
    }

    /// What holds a rod's piece at its first end, worked out from the shape
    /// returned alone: the moment left over about its first clamp, of the
    /// loads, the force and the moment at the far end, and the clamp's.
    fn moment_left(rod: &Rod, s: &RodShape) -> f64 {
        let mut m = s.end_moments[0] + s.end_moments[1];
        for (w, l) in s.points.windows(2).zip(&rod.pieces) {
            m += ((w[0] + w[1]) * 0.5 - rod.a).cross(&(rod.q * *l));
        }
        // (The end forces and moments are the rod's on its clamps.)
        (m - (rod.b - rod.a).cross(&s.end_forces[1])).norm()
    }

    /// A rod without strings solved by the last way, through springs it does
    /// not have, is as much at rest as by the first: until 2026-12-16 the
    /// rough start was returned, the whole weight on one clamp and no force
    /// on the other.
    #[test]
    fn a_rod_without_strings_is_solved_to_the_end_through_springs() {
        for rod in [arched_loop(), {
            let (mut held, _) = clamped_rod(50.0, V::new(0.0, 4.0, -15.0), Vec::new());
            held.start = Some(V::new(0.8, 0.0, -0.6));
            held
        }] {
            let start = sagging_start(&rod);
            let s = rod.solve_through_springs(&start, &budget()).unwrap();
            let d = rod.solve(&start, &budget()).unwrap();
            for (x, y) in s.points.iter().zip(&d.points) {
                assert!((x - y).norm() < 1e-6, "{x} {y}");
            }
            assert!((s.max_tension - d.max_tension).abs() < 1e-3);
            assert!(s.end_forces[1].norm() > 10.0, "{}", s.end_forces[1]);
            if rod.holds.is_empty() {
                let left = moment_left(&rod, &s);
                assert!(left < 1e-3, "{left} N·m left over");
            }
        }
    }

    /// Strings all slack, on the way through springs: solved to the end as
    /// well.
    #[test]
    fn a_rod_with_slack_strings_is_solved_to_the_end_through_springs() {
        let (rod, start) = clamped_rod(
            50.0,
            V::new(0.0, 0.0, -15.0),
            vec![string(V::new(1.5, 0.0, 1.0), 5.0)],
        );
        let s = rod.solve_through_springs(&start, &budget()).unwrap();
        assert!(s.active.is_empty(), "slack");
        let d = rod.solve(&start, &budget()).unwrap();
        assert!((s.max_tension - d.max_tension).abs() < 1e-3);
        assert!((s.end_forces[1] - d.end_forces[1]).norm() < 1e-3);
    }

    /// Nothing leaves the solver that is not at rest: the solved shape
    /// passes the last check; turned a little, with another force at its
    /// end, or with none, it does not.
    #[test]
    fn a_shape_not_at_rest_is_refused() {
        let rod = arched_loop();
        let s = rod.solve(&sagging_start(&rod), &budget()).unwrap();
        let force = -s.end_forces[1];
        let check = |d: &[V], f: V| rod.shape_of(d.to_vec(), f, &[], Vec::new());
        assert!(check(&s.directions, force).is_ok());
        let mut turned = s.directions.clone();
        turned[7] = (turned[7] + V::new(0.0, 1e-5, 0.0)).normalize();
        for said in [
            check(&turned, force),
            check(&s.directions, force * 1.001),
            check(&s.directions, V::zeros()),
            check(&s.directions, V::new(f64::NAN, 0.0, 0.0)),
        ] {
            let e = said.expect_err("not at rest");
            assert!(e.contains("not at rest"), "{e}");
        }
    }
}
