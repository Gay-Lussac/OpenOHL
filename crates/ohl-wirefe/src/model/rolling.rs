// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A wire in the blocks **in balance with the strings holding its
//! sheaves** (decision 2026-12-17): the positions of the free nodes and the
//! spans' unstressed lengths together.
//!
//! [`Model::solve`] takes the spans' unstressed lengths as given. Over
//! frictionless sheaves the wire runs from span to span until its tension
//! is the same on both sides of each sheave, and where the sheaves hang
//! depends on that in turn. The unknowns are the free nodes' positions
//! \\( x \\) and the spans' unstressed lengths \\( \ell_1 \dots \ell_n \\);
//! the equations
//!
//! \\[ F_i(x, \ell) = 0 \quad \text{(the forces on each free node)}, \\]
//! \\[ T_{end,s}(x, \ell) = T_{start,s+1}(x, \ell) \quad (s = 1 \dots n-1),
//!     \qquad \textstyle\sum_s \ell_s = L_0 . \\]
//!
//! (Or, simplified, the horizontal tensions equal instead of the tensions:
//! [`Equal::Horizontal`].) A node may be held in one direction
//! ([`Rolling::held`]): the move along it stands for the balance along it.
//!
//! **Derivatives.** With \\( K_s \\) the tangent stiffness of span
//! \\( s \\), a change of its chord changes \\( F_i \\) by
//! \\( K_s\,dd \\) and \\( F_j \\) by \\( -K_s\,dd \\), as in the model's
//! stiffness \\( K \\); a change of its length, the chord kept, by
//!
//! \\[ \frac{\partial F_i}{\partial \ell_s} = \left(\frac{1}{EA} +
//!     \frac{1}{T_j}\right) K_s F_j, \qquad
//!     \frac{\partial F_j}{\partial \ell_s} = q -
//!     \frac{\partial F_i}{\partial \ell_s} \\]
//!
//! (the wire's end moves by \\( (1/EA + 1/T_j)\,d\ell \\) times its end
//! force when a piece \\( d\ell \\) is added there; \\( q \\) its load per
//! unstressed metre). The equal tensions' rows follow from
//! \\( dT = F \cdot dF / T \\). The lengths are eliminated, which leaves
//! the stiffness \\( S \\) of the nodes **with the wire free to run over the
//! sheaves**.
//!
//! **The way there.** Each step is an implicit step of the motion down the
//! forces, \\( (S + \mu I)\,dx = F \\) (pseudo-transient continuation: C. T.
//! Kelley, D. E. Keyes, "Convergence analysis of pseudo-transient
//! continuation", SIAM J. Numer. Anal. 35(2), 1998, 508–523), \\( \mu \\)
//! falling as the forces do, until it is Newton's method; \\( \mu \\) stays
//! above the least eigenvalue of \\( S \\) reversed, where that is negative.
//! So it runs down the potential energy into a **stable** balance, not to a
//! saddle or a top, which Newton's method alone takes as well.
//! The result is one only where \\( S \\)'s least eigenvalue is positive.

use super::*;

/// What a wire over its sheaves has in common in neighbouring spans
/// ([`Rolling`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Equal {
    /// The wire's tension at the sheave (frictionless sheaves).
    Tension,
    /// The spans' horizontal tension (the simplified model): the part of
    /// the tension across the span's load.
    Horizontal,
}

/// How a model's wire lies in the blocks ([`Model::solve_rolling`]). Its
/// spans are the model's cable elements, one each, in the wire's order,
/// each starting at the node the one before ends at.
#[derive(Debug, Clone, PartialEq)]
pub struct Rolling {
    /// The spans' unstressed lengths together, m (at the temperature the
    /// elements' lengths are given at).
    pub total: f64,
    /// What is equal at each sheave.
    pub equal: Equal,
    /// Free nodes held in one direction: they do not move along it and
    /// their balance along it is not asked for.
    pub held: Vec<(usize, Vector3<f64>)>,
    /// A place near each sheave and end of the wire, in order (spans + 1):
    /// where the loads of the two spans at a sheave differ (the wind across
    /// each), [`Rolled::energy`] counts the wire passing over it there. It
    /// changes nothing else.
    pub about: Vec<Vector3<f64>>,
}

/// A model's wire in the blocks in balance ([`Model::solve_rolling`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Rolled {
    /// The nodes, elements and reactions (its `residual`: the largest
    /// unbalanced force on a free node, N).
    pub solution: Solution,
    /// The spans' unstressed lengths, m.
    pub lengths: Vec<f64>,
    /// The largest difference left at a sheave between the tensions (or
    /// horizontal tensions) of its two spans, N.
    pub uneven: f64,
    /// The least stiffness of the nodes with the wire free to run, N/m (the
    /// least eigenvalue of \\( S \\)): above zero, the balance is stable.
    pub least_stiffness: f64,
    /// Its potential energy, J: the strain energy of wire and bars less the
    /// work of the loads, up to a constant of the model. Of two balances of
    /// one model the lower is the one it rests in.
    pub energy: f64,
}

/// The most steps of [`Model::solve_rolling`] (each evaluates every element
/// once and solves a dense system of 3 × free nodes, with its eigenvalues):
/// 15–30 from near the balance, up to 100 from the far side of a string.
pub const ROLLING_STEPS: u64 = 400;

/// The nodes' last move that counts as none, m.
const ROLLING_MOVE: f64 = 1e-7;

/// The linearised model about a state: the forces, the lengths eliminated.
struct Linear {
    /// Forces on the free coordinates, their held directions taken out, N.
    forces: DVector<f64>,
    /// The spans' differences at the sheaves and the length's excess.
    uneven: DVector<f64>,
    /// `C_l⁻¹ g` and `C_l⁻¹ C_x`: the lengths' change from the nodes'.
    lengths_at: DVector<f64>,
    lengths_by: DMatrix<f64>,
    /// `S`, the held directions taken out.
    stiffness: DMatrix<f64>,
    /// The right-hand side of `S dx = …`.
    rhs: DVector<f64>,
}

impl Model {
    /// The wire of this model in the blocks (`rolling`), in balance with
    /// what holds its sheaves: the free nodes' positions and the spans'
    /// unstressed lengths together (module docs), from the nodes and
    /// lengths as given. The balance found is stable; from another start it
    /// can be another one, if the model has several.
    ///
    /// Expected cost: 15–100 steps; milliseconds for a section of ten spans.
    /// Exit clauses: [`ROLLING_STEPS`], with the time limit and the cancel
    /// token of `budget`; an error then, never the state reached.
    pub fn solve_rolling(&self, rolling: &Rolling, budget: &Budget) -> Result<Rolled, FeError> {
        self.check()?;
        let chained = self.cables.windows(2).all(|c| c[0].j == c[1].i);
        if self.cables.is_empty() || !chained || rolling.about.len() != self.cables.len() + 1 {
            return Err(FeError::InvalidModel(
                "a wire in the blocks needs its spans in order, each from the node the one \
                 before ends at, and a place near each of their ends"
                    .into(),
            ));
        }
        // About a local origin, as [`Model::solve`].
        let origin = self.local_origin();
        let mut local = self.clone();
        for node in &mut local.nodes {
            node.position -= origin;
        }
        let about = rolling.about.iter().map(|p| p - origin).collect();
        let rolling = Rolling {
            about,
            ..rolling.clone()
        };
        let mut found = local.rolling_settled(&rolling, budget)?;
        for (p, node) in found.solution.positions.iter_mut().zip(&self.nodes) {
            *p = if node.fixed {
                node.position
            } else {
                *p + origin
            };
        }
        Ok(found)
    }

    /// [`Model::solve_rolling`] in the model's own coordinates: the ice and
    /// wind per stretched metre a fixed point around it, as in
    /// [`Model::solve`].
    fn rolling_settled(&self, rolling: &Rolling, budget: &Budget) -> Result<Rolled, FeError> {
        let stretched = |c: &CableElement| c.stretched_load != Vector3::zeros();
        let mut model = self.clone();
        let mut stretch = vec![1.0; self.cables.len()];
        let mut last = (f64::INFINITY, 0);
        for pass in 1..=STRETCH_PASSES {
            for ((c, given), k) in model.cables.iter_mut().zip(&self.cables).zip(&stretch) {
                c.properties.load = given.properties.load + given.stretched_load * *k;
            }
            let mut found = model.rolling_direct(rolling, budget)?;
            let (mut change, mut element) = (0.0_f64, 0);
            for (e, c) in self.cables.iter().enumerate() {
                if stretched(c) {
                    let props = CableProperties {
                        unstressed_length: found.lengths[e],
                        ..model.cables[e].properties
                    };
                    let next =
                        props.stretched_length(&found.solution.cables[e]) / props.unstressed_length;
                    let d = (next - stretch[e]).abs();
                    if d > change || d.is_nan() {
                        (change, element) = (if d.is_nan() { f64::INFINITY } else { d }, e);
                    }
                    stretch[e] = next;
                }
            }
            if change <= STRETCH_TOLERANCE {
                found.solution.stretch_passes = pass;
                return Ok(found);
            }
            last = (change, element);
            for (node, p) in model.nodes.iter_mut().zip(&found.solution.positions) {
                node.position = *p;
            }
            for (c, l) in model.cables.iter_mut().zip(&found.lengths) {
                c.properties.unstressed_length = *l;
            }
        }
        Err(FeError::StretchUnsettled {
            passes: STRETCH_PASSES,
            change: last.0,
            element: last.1,
        })
    }

    /// The spans' rows about a state (module docs): the equations
    /// linearised, the lengths eliminated; `project` takes the held
    /// directions out. None where the lengths cannot be told.
    fn rolling_linear(
        &self,
        rolling: &Rolling,
        eval: &Evaluation,
        dof: &[Option<usize>],
        project: &DMatrix<f64>,
    ) -> Option<Linear> {
        let (n, n_dof) = (self.cables.len(), project.nrows());
        let mut forces = DVector::zeros(n_dof);
        for (r, f) in dof.iter().zip(&eval.forces) {
            if let Some(r) = r {
                forces.fixed_rows_mut::<3>(*r).copy_from(f);
            }
        }
        let forces = project * forces;
        // ∂F/∂ℓ (nodes × spans); the rows of the equal tensions (and of the
        // whole length, the last) by the nodes and by the lengths.
        let mut by_length = DMatrix::<f64>::zeros(n_dof, n);
        let mut rows_x = DMatrix::<f64>::zeros(n, n_dof);
        let mut rows_l = DMatrix::<f64>::zeros(n, n);
        let mut uneven = DVector::<f64>::zeros(n);
        for (s, (c, state)) in self.cables.iter().zip(&eval.cables).enumerate() {
            let (ea, load) = (c.properties.axial_stiffness, c.properties.load);
            let back = state.stiffness * state.force_j * (1.0 / ea + 1.0 / state.tension_j);
            let ahead = load - back;
            for (node, d) in [(c.i, back), (c.j, ahead)] {
                if let Some(r) = dof[node] {
                    let mut at = by_length.fixed_view_mut::<3, 1>(r, s);
                    at += d;
                }
            }
            // The equal quantity at each end and its direction (its change
            // is that direction times the end force's change).
            let up = -load / load.norm();
            let across = |f: Vector3<f64>| f - up * f.dot(&up);
            let (value, along) = match rolling.equal {
                Equal::Tension => (
                    [state.tension_i, state.tension_j],
                    [
                        state.force_i / state.tension_i,
                        state.force_j / state.tension_j,
                    ],
                ),
                Equal::Horizontal => (
                    [state.horizontal; 2],
                    [
                        across(state.force_i) / state.horizontal,
                        across(state.force_j) / state.horizontal,
                    ],
                ),
            };
            // Row k: the end of span k less the start of span k + 1. The
            // force at the back end grows by K dd, at the end ahead by
            // −K dd, dd = dx_j − dx_i.
            let mut add = |row: usize, sign: f64, end: usize, d_length: Vector3<f64>| {
                uneven[row] += sign * value[end];
                rows_l[(row, s)] += sign * along[end].dot(&d_length);
                let way = if end == 0 { sign } else { -sign };
                let by_chord = (along[end].transpose() * state.stiffness) * way;
                for (node, w) in [(c.j, 1.0), (c.i, -1.0)] {
                    if let Some(r) = dof[node] {
                        for x in 0..3 {
                            rows_x[(row, r + x)] += by_chord[x] * w;
                        }
                    }
                }
            };
            if s > 0 {
                add(s - 1, -1.0, 0, back);
            }
            if s + 1 < n {
                add(s, 1.0, 1, ahead);
            }
            rows_l[(n - 1, s)] = 1.0;
            uneven[n - 1] += c.properties.unstressed_length;
        }
        uneven[n - 1] -= rolling.total;
        let lu = rows_l.lu();
        let (lengths_at, lengths_by) = (lu.solve(&uneven)?, lu.solve(&rows_x)?);
        let stiffness = project * (&eval.stiffness + &by_length * &lengths_by) * project;
        let rhs = project * (&forces - &by_length * &lengths_at);
        Some(Linear {
            forces,
            uneven,
            lengths_at,
            lengths_by,
            stiffness,
            rhs,
        })
    }

    /// [`Model::solve_rolling`] for the loads per unstressed metre as they
    /// are.
    fn rolling_direct(&self, rolling: &Rolling, budget: &Budget) -> Result<Rolled, FeError> {
        let n = self.cables.len();
        let mut model = self.clone();
        let mut dof = vec![None; self.nodes.len()];
        let mut n_dof = 0;
        for (d, node) in dof.iter_mut().zip(&self.nodes) {
            if !node.fixed {
                *d = Some(n_dof);
                n_dof += 3;
            }
        }
        // Takes the held directions out; `out` is what it takes.
        let mut project = DMatrix::<f64>::identity(n_dof, n_dof);
        for (node, along) in &rolling.held {
            if let Some(Some(r)) = dof.get(*node) {
                let t = along.normalize();
                project
                    .fixed_view_mut::<3, 3>(*r, *r)
                    .copy_from(&(Matrix3::identity() - t * t.transpose()));
            }
        }
        let out = DMatrix::<f64>::identity(n_dof, n_dof) - &project;
        let load_scale = self
            .cables
            .iter()
            .map(|c| c.properties.load.norm() * c.properties.unstressed_length)
            .chain(self.nodes.iter().map(|n| n.load.norm()))
            .chain(self.trusses.iter().map(|t| t.weight))
            .fold(1.0_f64, f64::max);
        let stiffest_wire = self
            .cables
            .iter()
            .map(|c| c.properties.axial_stiffness)
            .fold(0.0, f64::max);
        // As [`Model::solve_direct_to`]'s: what the elements resolve.
        let tolerance = (1e-9 * load_scale).max(1e-11 * stiffest_wire);
        // A step moves no node by more than a third of the shortest string
        // (1 m without one).
        let cap = self
            .trusses
            .iter()
            .map(|t| t.unstressed_length / 3.0)
            .fold(1.0, f64::min);
        let mut guesses = vec![None; n];
        let trace = ohl_core::env::var_os("OHL_FE_TRACE").is_some();
        let steps = budget.clone().max_iterations(ROLLING_STEPS);
        let mut run = steps.start();
        let mut mu = None;
        let mut before = f64::INFINITY;
        loop {
            let positions: Vec<Vector3<f64>> = model.nodes.iter().map(|n| n.position).collect();
            let eval = model.evaluate(&positions, &dof, n_dof, &mut guesses)?;
            let singular = FeError::Singular {
                iteration: run.iterations(),
            };
            let Some(linear) = model.rolling_linear(rolling, &eval, &dof, &project) else {
                return Err(singular);
            };
            let stiffest = (0..n_dof)
                .map(|d| eval.stiffness[(d, d)].abs())
                .fold(0.0, f64::max);
            // The held directions: stiff, so that they neither move nor
            // count as the least.
            let held = &out * stiffest;
            let symmetric = (&linear.stiffness + linear.stiffness.transpose()) * 0.5 + &held;
            let least = if n_dof == 0 {
                f64::INFINITY
            } else {
                symmetric.symmetric_eigenvalues().min()
            };
            let step = |mu: f64| {
                (&linear.stiffness + &held + &project * mu)
                    .lu()
                    .solve(&linear.rhs)
                    .filter(|x| x.iter().all(|v| v.is_finite()))
            };
            let residual = linear.forces.iter().fold(0.0_f64, |m, f| {
                if f.is_nan() {
                    f64::INFINITY
                } else {
                    m.max(f.abs())
                }
            });
            let uneven = (0..n - 1)
                .map(|k| linear.uneven[k].abs())
                .fold(0.0_f64, f64::max);
            let newton =
                step(0.0).map_or(f64::INFINITY, |x| if n_dof == 0 { 0.0 } else { x.amax() });
            if trace {
                eprintln!(
                    "rolling {:>3}: residual {residual:.3e} N, uneven {uneven:.3e} N, least \
                     stiffness {least:.3e} N/m, Newton's step {newton:.3e} m, mu {mu:.2?}",
                    run.iterations()
                );
            }
            if residual <= tolerance
                && uneven <= tolerance
                && linear.uneven[n - 1].abs() <= 1e-12 * rolling.total
                && newton <= ROLLING_MOVE
                && least > 0.0
            {
                return Ok(Rolled {
                    lengths: model
                        .cables
                        .iter()
                        .map(|c| c.properties.unstressed_length)
                        .collect(),
                    uneven,
                    least_stiffness: least,
                    energy: model.energy(&eval, &rolling.about),
                    solution: Solution {
                        positions,
                        reactions: eval
                            .forces
                            .iter()
                            .zip(&dof)
                            .map(|(f, d)| if d.is_none() { -f } else { Vector3::zeros() })
                            .collect(),
                        cables: eval.cables,
                        truss_forces: eval.truss_forces,
                        iterations: run.iterations(),
                        residual,
                        cable_loads: model.cables.iter().map(|c| c.properties.load).collect(),
                        stretch_passes: 1,
                    },
                });
            }
            let worst_node = (0..dof.len())
                .filter(|i| dof[*i].is_some())
                .max_by(|a, b| eval.forces[*a].norm().total_cmp(&eval.forces[*b].norm()))
                .unwrap_or(0);
            run.step().map_err(|stop| FeError::NotConverged {
                stop,
                residual: residual.max(uneven),
                worst_node,
            })?;
            // μ: from a ten-thousandth of the stiffest coordinate, a fifth
            // after a step that lowered the forces, double after one that
            // did not.
            let now = residual.max(uneven);
            let next = match mu {
                None => 1e-4 * stiffest,
                Some(m) if now < before => m * 0.2,
                Some(m) => m * 2.0,
            };
            mu = Some(next);
            before = now;
            let damping = if least < 0.0 {
                next.max(-1.5 * least)
            } else {
                next
            };
            let dx = step(damping).ok_or(singular)?;
            let dl = -(&linear.lengths_at + &linear.lengths_by * &dx);
            let largest = (0..n_dof / 3)
                .map(|i| dx.fixed_rows::<3>(3 * i).norm())
                .fold(0.0, f64::max);
            let factor = if largest > cap { cap / largest } else { 1.0 };
            let mut trial: Vec<Vector3<f64>> = positions
                .iter()
                .zip(&dof)
                .map(|(p, d)| match d {
                    Some(r) => p + dx.fixed_rows::<3>(*r) * factor,
                    None => *p,
                })
                .collect();
            // Swung on their strings' arcs, as in [`Model::solve_direct`].
            model.project_links(&positions, &mut trial);
            for (node, p) in model.nodes.iter_mut().zip(trial) {
                node.position = p;
            }
            for (c, d) in model.cables.iter_mut().zip(dl.iter()) {
                let l = &mut c.properties.unstressed_length;
                *l = (*l + d * factor).max(0.5 * *l);
            }
        }
    }

    /// The potential energy of a state (its cable elements under their
    /// loads per unstressed metre), J: [`Rolled::energy`].
    ///
    /// Wire: \\( \int T^2 / 2EA\,ds - \int q \cdot r\,ds \\) over its
    /// unstressed length, in closed form from the element's
    /// \\( H, V_0, V_1 \\) (its module docs); bars: their strain energy and
    /// weight; nodes: their loads.
    ///
    /// A piece of wire passing over a sheave at \\( r \\) from a span of
    /// load \\( q_s \\) to one of \\( q_{s+1} \\) does no work there: the
    /// loads' potential is continuous over the sheave, \\( -(q_s \cdot r -
    /// b_s) \\) with \\( b_{s+1} = b_s + (q_{s+1} - q_s) \cdot r_s \\), the
    /// sheave's place \\( r_s \\) taken as given in `about` (exact where the
    /// loads are the same).
    fn energy(&self, eval: &Evaluation, about: &[Vector3<f64>]) -> f64 {
        let mut energy = 0.0;
        let mut offset = 0.0;
        let mut before: Option<Vector3<f64>> = None;
        for ((c, state), place) in self.cables.iter().zip(&eval.cables).zip(about) {
            let (l, ea, q) = (
                c.properties.unstressed_length,
                c.properties.axial_stiffness,
                c.properties.load,
            );
            let w = q.norm();
            let (h, v0) = (state.horizontal, state.v0);
            let v1 = v0 + w * l;
            energy += (h * h * l + (v1.powi(3) - v0.powi(3)) / (3.0 * w)) / (2.0 * ea);
            // The wire's height against its load, from its back end:
            // z(s) = (V0 s + w s²/2)/EA + (T(s) − T(0))/w.
            let g = |v: f64| 0.5 * (v * h.hypot(v) + h * h * (v / h).asinh());
            let raised = w * (v0 * l * l / 2.0 + w * l.powi(3) / 6.0) / ea + (g(v1) - g(v0)) / w
                - state.tension_i * l;
            offset += match before {
                None => q.dot(place),
                Some(b) => (q - b).dot(place),
            };
            before = Some(q);
            energy += raised - (q.dot(&self.nodes[c.i].position) - offset) * l;
        }
        for (t, force) in self.trusses.iter().zip(&eval.truss_forces) {
            energy += force * force * t.unstressed_length / (2.0 * t.axial_stiffness);
            let (a, b) = (self.nodes[t.i].position, self.nodes[t.j].position);
            energy += t.weight * (a.z + b.z) / 2.0;
        }
        for node in self.nodes.iter().filter(|n| !n.fixed) {
            energy -= node.load.dot(&node.position);
        }
        energy
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EA: f64 = 3.4e7;
    const W: f64 = 16.3;

    /// A wire of two spans, 350 m level and 190 m rising 32 m, its middle
    /// node on a 2.5 m string of 450 N from `top`, strung tight enough to
    /// lift it.
    fn low_support(length: f64) -> (Model, Rolling) {
        let top = Vector3::new(350.0, 0.0, 2.5);
        let ends = [Vector3::zeros(), Vector3::new(540.0, 10.0, 32.0)];
        let clamp = Vector3::new(350.0, 0.0, 0.0);
        let mut model = Model {
            nodes: vec![
                Node::fixed(ends[0]),
                Node::free(clamp),
                Node::fixed(ends[1]),
                Node::fixed(top),
            ],
            ..Model::default()
        };
        let span = |i, j, l| {
            CableElement::new(
                i,
                j,
                CableProperties {
                    unstressed_length: l,
                    axial_stiffness: EA,
                    load: Vector3::new(0.0, 0.0, -W),
                },
            )
        };
        let chords = [(clamp - ends[0]).norm(), (ends[1] - clamp).norm()];
        model.cables = vec![
            span(0, 1, chords[0] * length),
            span(1, 2, chords[1] * length),
        ];
        model.trusses = vec![TrussElement {
            i: 3,
            j: 1,
            unstressed_length: 2.5,
            axial_stiffness: 5e7,
            tension_only: true,
            weight: 450.0,
        }];
        let rolling = Rolling {
            total: (chords[0] + chords[1]) * length,
            equal: Equal::Tension,
            held: Vec::new(),
            about: vec![ends[0], clamp, ends[1]],
        };
        (model, rolling)
    }

    /// The forces at the string's lower end, summed here: the two spans'
    /// end forces, half its weight and its pull along itself; with the
    /// tensions on both sides and the length.
    fn check(model: &Model, rolling: &Rolling, found: &Rolled) {
        let s = &found.solution;
        let string = s.positions[1] - s.positions[3];
        let sum = s.cables[0].force_j + s.cables[1].force_i
            - Vector3::new(0.0, 0.0, model.trusses[0].weight / 2.0)
            - string / string.norm() * s.truss_forces[0]
            + model.nodes[1].load;
        assert!(sum.norm() < 2e-3, "{sum:?}");
        assert!((s.cables[0].tension_j - s.cables[1].tension_i).abs() < 2e-3);
        assert!((found.lengths.iter().sum::<f64>() - rolling.total).abs() < 1e-9);
        assert!(found.least_stiffness > 0.0 && s.truss_forces[0] >= 0.0);
    }

    #[test]
    fn the_balance_is_the_same_from_both_sides_and_moves_steadily() {
        let mut before = f64::INFINITY;
        for length in [0.9985, 0.999, 0.9995, 1.0, 1.0005, 1.001] {
            let (mut model, rolling) = low_support(length);
            let down = model.solve_rolling(&rolling, &default_fe_budget()).unwrap();
            model.nodes[1].position.z = 5.0;
            let up = model.solve_rolling(&rolling, &default_fe_budget()).unwrap();
            check(&model, &rolling, &down);
            check(&model, &rolling, &up);
            let (a, b) = (down.solution.positions[1], up.solution.positions[1]);
            assert!((a - b).norm() < 1e-5, "{length}: {a:?} {b:?}");
            assert!((down.energy - up.energy).abs() < 1e-3);
            assert!(a.z < before, "{length}: {a:?}");
            before = a.z;
        }
    }

    /// About a balance: moving the clamp by `dx` with the wire running
    /// after it leaves the tensions equal and the length kept, and raises
    /// the energy by \\( \tfrac12 dx \cdot S\,dx \\) — the derivatives and
    /// the energy against each other.
    #[test]
    fn the_stiffness_and_the_energy_agree() {
        let (model, rolling) = low_support(0.9995);
        let found = model.solve_rolling(&rolling, &default_fe_budget()).unwrap();
        let dof = [None, Some(0), None, None];
        let at = |dx: Vector3<f64>, dl: [f64; 2]| {
            let mut m = model.clone();
            m.nodes[1].position = found.solution.positions[1] + dx;
            for (k, c) in m.cables.iter_mut().enumerate() {
                c.properties.unstressed_length = found.lengths[k] + dl[k];
            }
            let positions: Vec<_> = m.nodes.iter().map(|n| n.position).collect();
            let eval = m.evaluate(&positions, &dof, 3, &mut [None, None]).unwrap();
            let linear = m
                .rolling_linear(&rolling, &eval, &dof, &DMatrix::identity(3, 3))
                .unwrap();
            (linear, m.energy(&eval, &rolling.about))
        };
        let (here, energy) = at(Vector3::zeros(), [0.0; 2]);
        // Square to the string: along it the bar is stiff, and slack the
        // other way.
        let string = (found.solution.positions[1] - found.solution.positions[3]).normalize();
        let side = string.cross(&Vector3::y()).normalize();
        for way in [side, string.cross(&side)] {
            let dx = way * 2e-3;
            let d = DVector::from_column_slice(dx.as_slice());
            let dl = -(&here.lengths_by * &d);
            let (moved, higher) = at(dx, [dl[0], dl[1]]);
            assert!(moved.uneven.amax() < 1e-2, "{}", moved.uneven);
            let expected = 0.5 * d.dot(&(&here.stiffness * &d));
            assert!(expected > 0.0);
            let rise = higher - energy;
            assert!(
                (rise - expected).abs() < 0.05 * expected + 1e-6,
                "{rise} J, {expected} J"
            );
        }
    }

    #[test]
    fn a_node_held_in_one_direction_stays_there() {
        let (model, mut rolling) = low_support(0.9995);
        rolling.held = vec![(1, Vector3::x())];
        rolling.equal = Equal::Horizontal;
        let found = model.solve_rolling(&rolling, &default_fe_budget()).unwrap();
        let s = &found.solution;
        assert!((s.positions[1].x - 350.0).abs() < 1e-9);
        assert!((s.cables[0].horizontal - s.cables[1].horizontal).abs() < 2e-3);
        assert!(s.residual < 2e-3);
    }

    #[test]
    fn spans_out_of_order_are_refused() {
        let (mut model, rolling) = low_support(1.0);
        model.cables.swap(0, 1);
        assert!(matches!(
            model.solve_rolling(&rolling, &default_fe_budget()),
            Err(FeError::InvalidModel(_))
        ));
    }
}
