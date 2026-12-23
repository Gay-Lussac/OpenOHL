// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A rigid body on subgrade springs in full equilibrium: the springs of
//! Sulzberger's method (sides growing with depth, a base that cannot pull),
//! but shifting, settling and rotating as the horizontal force, the moment
//! and the vertical force ask, in both directions at once. Sulzberger's
//! rotation point at two thirds of the depth is what comes out for a moment
//! without a horizontal force and without a base.

use nalgebra::{SMatrix, SVector};

use crate::root;

/// Shift right and ahead, settlement, rotations about x and y.
type V = SVector<f64, 5>;
type K = SMatrix<f64, 5, 5>;

/// Rounds of finding which part of the base is pressed.
const ROUNDS: usize = 200;
/// The rounds ended before the answer: no finding about the ground.
pub(crate) const NOT_SETTLED: &str = "the calculation did not settle within its rounds: no answer, \
     which says nothing of whether the ground holds it";

/// A layer the sides stand in: from, to (m below the surface), and the
/// subgrade modulus, `constant + growth · z`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Side {
    /// Its top, m below the surface.
    pub from: f64,
    /// Its underside, m below the surface.
    pub to: f64,
    /// The part of its subgrade modulus that is the same at every depth,
    /// N/m³.
    pub constant: f64,
    /// Its growth with the depth below the surface, N/m⁴.
    pub growth: f64,
}

impl Side {
    /// Its subgrade modulus at the depth `z`, N/m³.
    pub fn modulus(&self, z: f64) -> f64 {
        self.constant + self.growth * z
    }
}

/// The body. x is right of the line, y ahead.
#[derive(Debug, Clone, PartialEq)]
pub struct Body {
    /// Its depth, m.
    pub depth: f64,
    /// The width its sides push with in x, and in y, m.
    pub push_width: [f64; 2],
    /// The layers down to its depth.
    pub sides: Vec<Side>,
    /// The base's outline, counter-clockwise about its centre, m; empty:
    /// the base is not counted.
    pub base: Vec<[f64; 2]>,
    /// The base's subgrade modulus, N/m³.
    pub base_modulus: f64,
}

/// What acts at the base's centre: the horizontal force, the push down (N),
/// the moments about x and y (N·m).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Load {
    /// The horizontal force, N.
    pub force: [f64; 2],
    /// The push down, N.
    pub down: f64,
    /// The moments about x and y, N·m.
    pub moment: [f64; 2],
}

/// How it stands.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    move_: V,
    depth: f64,
    /// The pressed part of the base over all of it (none: not counted).
    pub base_pressed: Option<f64>,
    /// The largest pressure under the base, Pa.
    pub base_pressure: f64,
    /// How far from the base's centre what it carries acts, right of the
    /// line and along it, m.
    pub base_off_centre: [f64; 2],
}

/// The part of a polygon where `s(p) = a + b·p` is above 0.
pub(crate) fn pressed(outline: &[[f64; 2]], a: f64, b: [f64; 2]) -> Vec<[f64; 2]> {
    let s = |p: [f64; 2]| a + b[0] * p[0] + b[1] * p[1];
    let mut out = Vec::with_capacity(outline.len() + 2);
    for (k, &p) in outline.iter().enumerate() {
        let q = outline[(k + 1) % outline.len()];
        let (sp, sq) = (s(p), s(q));
        if sp > 0.0 {
            out.push(p);
        }
        if (sp > 0.0) != (sq > 0.0) {
            let t = sp / (sp - sq);
            out.push([p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])]);
        }
    }
    out
}

/// ∫ (1, x, y)ᵀ(1, x, y) over a polygon.
pub(crate) fn moments(polygon: &[[f64; 2]]) -> [[f64; 3]; 3] {
    let mut m = [[0.0; 3]; 3];
    let n = polygon.len();
    for k in 0..n {
        let ([x0, y0], [x1, y1]) = (polygon[k], polygon[(k + 1) % n]);
        let c = x0 * y1 - x1 * y0;
        m[0][0] += c / 2.0;
        m[0][1] += c * (x0 + x1) / 6.0;
        m[0][2] += c * (y0 + y1) / 6.0;
        m[1][1] += c * (x0 * x0 + x0 * x1 + x1 * x1) / 12.0;
        m[2][2] += c * (y0 * y0 + y0 * y1 + y1 * y1) / 12.0;
        m[1][2] += c * (x0 * y1 + 2.0 * x0 * y0 + 2.0 * x1 * y1 + x1 * y0) / 24.0;
    }
    (m[1][0], m[2][0], m[2][1]) = (m[0][1], m[0][2], m[1][2]);
    m
}

impl State {
    /// The rotation (its tangent, small), both directions together.
    pub fn rotation(&self) -> f64 {
        self.move_[3].hypot(self.move_[4])
    }

    /// The shift at `z` m below the surface (above it: negative), m.
    pub fn shift(&self, z: f64) -> [f64; 2] {
        let up = self.depth - z;
        [
            self.move_[0] + self.move_[4] * up,
            self.move_[1] - self.move_[3] * up,
        ]
    }

    /// The settlement of the base's centre, m.
    pub fn settlement(&self) -> f64 {
        self.move_[2]
    }
}

impl Body {
    /// The stiffness of the sides at the base's centre.
    fn side_stiffness(&self) -> K {
        // ∫ (c + g z) (h − z)ⁿ dz, n = 0, 1, 2.
        let h = self.depth;
        let mut i = [0.0; 3];
        for s in &self.sides {
            let at = |z: f64| {
                let (z2, z3, z4) = (z * z / 2.0, z.powi(3) / 3.0, z.powi(4) / 4.0);
                let growing = [z2, h * z2 - z3, h * h * z2 - 2.0 * h * z3 + z4];
                let constant = [z, h * z - z2, h * h * z - 2.0 * h * z2 + z3];
                [0, 1, 2].map(|n| s.constant * constant[n] + s.growth * growing[n])
            };
            let (a, b) = (at(s.from), at(s.to));
            for n in 0..3 {
                i[n] += b[n] - a[n];
            }
        }
        let [bx, by] = self.push_width;
        let mut k = K::zeros();
        k[(0, 0)] = bx * i[0];
        k[(0, 4)] = bx * i[1];
        k[(4, 0)] = bx * i[1];
        k[(4, 4)] = bx * i[2];
        k[(1, 1)] = by * i[0];
        k[(1, 3)] = -by * i[1];
        k[(3, 1)] = -by * i[1];
        k[(3, 3)] = by * i[2];
        k
    }

    /// The stiffness of the part of the base pressed under `move_`, and
    /// that part.
    fn base_stiffness(&self, move_: &V) -> (K, Vec<[f64; 2]>) {
        // Settlement at (x, y): w + θ_y x − θ_x y.
        let part = pressed(&self.base, move_[2], [move_[4], -move_[3]]);
        let m = moments(&part);
        let mut k = K::zeros();
        // (1, x, y) → (w, θ_y, −θ_x).
        let to = [(2, 1.0), (4, 1.0), (3, -1.0)];
        for (a, &(i, si)) in to.iter().enumerate() {
            for (b, &(j, sj)) in to.iter().enumerate() {
                k[(i, j)] = self.base_modulus * m[a][b] * si * sj;
            }
        }
        (k, part)
    }

    /// Equilibrium under `load`. The base is left out when nothing pushes
    /// down.
    pub fn solve(&self, load: &Load) -> Result<State, String> {
        let sides = self.side_stiffness();
        let f = V::from([
            load.force[0],
            load.force[1],
            load.down,
            load.moment[0],
            load.moment[1],
        ]);
        if self.base.is_empty() || load.down <= 0.0 {
            let mut k = sides;
            k[(2, 2)] = 1.0;
            let mut g = f;
            g[2] = 0.0;
            let move_ = k.lu().solve(&g).ok_or("the sides do not hold it")?;
            return Ok(State {
                move_,
                depth: self.depth,
                base_pressed: None,
                base_pressure: 0.0,
                base_off_centre: [0.0; 2],
            });
        }
        // Newton's method: the force of the ground is K(q) q with the part
        // of the base pressed under q, and K(q) its derivative too (the
        // pressure is zero at the edge of that part). Its potential is
        // convex: a step that does not lower the unbalance is halved.
        let scale = V::from([1.0, 1.0, 1.0, 1.0 / self.depth, 1.0 / self.depth]);
        let unbalance = |q: &V| {
            let (base, _) = self.base_stiffness(q);
            f - (sides + base) * q
        };
        let size = |r: &V| r.component_mul(&scale).norm();
        // Pressed all over to begin with.
        let mut q = V::from([0.0, 0.0, 1.0, 0.0, 0.0]);
        q = (sides + self.base_stiffness(&q).0)
            .lu()
            .solve(&f)
            .ok_or("no equilibrium found")?;
        let mut r = unbalance(&q);
        for _ in 0..ROUNDS {
            if size(&r) <= 1e-10 * size(&f) {
                let (k, part) = self.base_stiffness(&q);
                let carried = k * q;
                let settle = |p: &[f64; 2]| q[2] + q[4] * p[0] - q[3] * p[1];
                return Ok(State {
                    move_: q,
                    depth: self.depth,
                    base_pressed: Some(moments(&part)[0][0] / moments(&self.base)[0][0]),
                    base_pressure: self.base_modulus * part.iter().map(settle).fold(0.0, f64::max),
                    base_off_centre: [carried[4] / carried[2], -carried[3] / carried[2]],
                });
            }
            let k = sides + self.base_stiffness(&q).0;
            // (Lifted off altogether: pushed down until it is pressed.)
            let step = k
                .lu()
                .solve(&r)
                .filter(|s| s.iter().all(|v| v.is_finite()))
                .unwrap_or_else(|| V::from([0.0, 0.0, q[2].abs().max(1e-6), 0.0, 0.0]));
            let mut share = 1.0;
            loop {
                let next = q + step * share;
                let rest = unbalance(&next);
                if size(&rest) < size(&r) || share < 1e-6 {
                    (q, r) = (next, rest);
                    break;
                }
                share /= 2.0;
            }
        }
        Err(NOT_SETTLED.into())
    }

    /// The sides' subgrade modulus at depth `z`, N/m³.
    pub fn modulus_at(&self, z: f64) -> f64 {
        self.sides
            .iter()
            .find(|s| z <= s.to)
            .or(self.sides.last())
            .map_or(0.0, |s| s.modulus(z))
    }

    /// The factor on the horizontal force and the moments (not on the push
    /// down) at which the rotation is `limit`; infinite when none is.
    pub fn factor_at(&self, load: &Load, limit: f64) -> Result<f64, String> {
        let turned = |k: f64| {
            self.solve(&Load {
                force: load.force.map(|v| v * k),
                down: load.down,
                moment: load.moment.map(|v| v * k),
            })
            .map(|s| s.rotation())
        };
        if turned(1.0)? == 0.0 {
            return Ok(f64::INFINITY);
        }
        // (A solve that fails on the way counts as beyond the limit.)
        Ok(root::rising_from_zero(|k| {
            turned(k).map_or(f64::MAX, |t| t - limit)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sulzberger::Block;

    /// 2 m along x, 1.5 m along y, 2.5 m deep; the sides 24 MN/m³ per m.
    fn body() -> Body {
        Body {
            depth: 2.5,
            push_width: [1.5, 2.0],
            sides: vec![Side {
                from: 0.0,
                to: 2.5,
                constant: 0.0,
                growth: 24e6,
            }],
            base: vec![[-1.0, -0.75], [1.0, -0.75], [1.0, 0.75], [-1.0, 0.75]],
            base_modulus: 80e6,
        }
    }

    fn near(a: f64, b: f64, rel: f64) {
        assert!((a - b).abs() <= rel * b.abs(), "{a} is not {b}");
    }

    #[test]
    fn a_moment_on_the_sides_alone_is_sulzbergers() {
        let mut b = body();
        b.base.clear();
        let load = Load {
            force: [0.0; 2],
            down: 300e3,
            moment: [0.0, 100e3],
        };
        let s = b.solve(&load).unwrap();
        let block = Block {
            along: 2.0,
            across: 1.5,
            depth: 2.5,
            side_modulus: 60e6,
            base_modulus: 0.0,
            vertical: 0.0,
        };
        near(s.rotation(), block.rotation(100e3), 1e-9);
        // It stays where it is at two thirds of the depth; its top goes the
        // way the moment pushes.
        assert!(s.shift(2.5 * 2.0 / 3.0)[0].abs() < 1e-12);
        assert!(s.shift(0.0)[0] > 0.0);
    }

    /// The forces of the ground added up strip by strip, not with the
    /// integrals of the solver.
    fn added_up(b: &Body, s: &State) -> ([f64; 2], f64, [f64; 2]) {
        let (n, h) = (4000, b.depth);
        let (mut force, mut down, mut moment) = ([0.0; 2], 0.0, [0.0; 2]);
        for k in 0..n {
            let z = (f64::from(k) + 0.5) / f64::from(n) * h;
            let u = s.shift(z);
            let c = b.modulus_at(z) * h / f64::from(n);
            let p = [c * b.push_width[0] * u[0], c * b.push_width[1] * u[1]];
            force[0] += p[0];
            force[1] += p[1];
            moment[0] -= p[1] * (h - z);
            moment[1] += p[0] * (h - z);
        }
        let m = 600;
        for i in 0..m {
            for j in 0..m {
                let x = ((f64::from(i) + 0.5) / f64::from(m) - 0.5) * 2.0;
                let y = ((f64::from(j) + 0.5) / f64::from(m) - 0.5) * 1.5;
                let settle = s.move_[2] + s.move_[4] * x - s.move_[3] * y;
                let p = b.base_modulus * settle.max(0.0) * 3.0 / f64::from(m * m);
                down += p;
                moment[0] -= p * y;
                moment[1] += p * x;
            }
        }
        (force, down, moment)
    }

    #[test]
    fn both_directions_together_are_in_equilibrium() {
        let b = body();
        let load = Load {
            force: [30e3, -20e3],
            down: 300e3,
            moment: [250e3, 400e3],
        };
        let s = b.solve(&load).unwrap();
        assert!(s.base_pressed.unwrap() < 0.95, "{:?}", s.base_pressed);
        let (force, down, moment) = added_up(&b, &s);
        near(force[0], 30e3, 1e-3);
        near(force[1], -20e3, 1e-3);
        near(down, 300e3, 1e-3);
        near(moment[0], 250e3, 1e-3);
        near(moment[1], 400e3, 1e-3);
        // What the base carries: 300 kN off its centre, within its outline.
        let [x, y] = s.base_off_centre;
        assert!(x > 0.0 && x < 1.0 && y < 0.0 && y > -0.75, "{x} {y}");
    }

    #[test]
    fn a_force_at_the_surface_on_the_sides_alone_exactly() {
        // The modulus g z over the width b: force and moment about the
        // surface give θ = 24 H / (g b h³) and u₀ = 18 H / (g b h²).
        let mut b = body();
        b.base.clear();
        let h = 12e3;
        let s = b
            .solve(&Load {
                force: [h, 0.0],
                down: 0.0,
                moment: [0.0, h * 2.5],
            })
            .unwrap();
        near(s.rotation(), 24.0 * h / (24e6 * 1.5 * 2.5f64.powi(3)), 1e-9);
        near(
            s.shift(0.0)[0],
            18.0 * h / (24e6 * 1.5 * 2.5f64.powi(2)),
            1e-9,
        );
    }

    #[test]
    fn a_constant_modulus_exactly_and_a_layer_of_it_in_equilibrium() {
        // k = c b per metre: u₀ = 4 H / (k h), θ = 6 H / (k h²).
        let mut b = body();
        b.base.clear();
        b.base_modulus = 0.0;
        (b.sides[0].constant, b.sides[0].growth) = (40e6, 0.0);
        let (h, k) = (12e3, 40e6 * 1.5);
        let push = Load {
            force: [h, 0.0],
            down: 0.0,
            moment: [0.0, h * 2.5],
        };
        let s = b.solve(&push).unwrap();
        near(s.shift(0.0)[0], 4.0 * h / (k * 2.5), 1e-9);
        near(s.rotation(), 6.0 * h / (k * 6.25), 1e-9);
        // On a layer whose modulus grows.
        b.sides[0].to = 1.0;
        b.sides.push(Side {
            from: 1.0,
            to: 2.5,
            constant: 0.0,
            growth: 24e6,
        });
        let s = b.solve(&push).unwrap();
        let (force, _, moment) = added_up(&b, &s);
        near(force[0], h, 1e-3);
        near(moment[1], h * 2.5, 1e-3);
    }

    #[test]
    fn a_base_pressed_all_over_settles_by_hand() {
        let b = body();
        let s = b
            .solve(&Load {
                down: 240e3,
                ..Load::default()
            })
            .unwrap();
        // 240 kN on 3 m² of 80 MN/m³: 1 mm, 80 kPa.
        near(s.settlement(), 1e-3, 1e-9);
        near(s.base_pressure, 80e3, 1e-9);
        assert_eq!(s.base_pressed, Some(1.0));
        assert_eq!(s.rotation(), 0.0);
    }

    #[test]
    fn the_factor_at_a_rotation_gives_it() {
        let b = body();
        let load = Load {
            force: [20e3, 0.0],
            down: 300e3,
            moment: [0.0, 200e3],
        };
        let k = b.factor_at(&load, 0.008).unwrap();
        let at = b
            .solve(&Load {
                force: [20e3 * k, 0.0],
                down: 300e3,
                moment: [0.0, 200e3 * k],
            })
            .unwrap();
        near(at.rotation(), 0.008, 1e-9);
        assert_eq!(b.factor_at(&Load::default(), 0.01).unwrap(), f64::INFINITY);
        // Uplift: the base is left out.
        let up = b
            .solve(&Load {
                down: -10e3,
                ..load
            })
            .unwrap();
        assert_eq!(up.base_pressed, None);
        assert!(up.rotation() > b.solve(&load).unwrap().rotation());
    }
}
