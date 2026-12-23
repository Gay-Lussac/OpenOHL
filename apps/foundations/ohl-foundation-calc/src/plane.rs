// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A section of concrete and steel under a force along it and a moment, by the
//! theory of elasticity: **a section stays plane**, the concrete takes no
//! pull, stresses grow with the strains, the steel's by the ratio of the
//! moduli more than the concrete's. Also what a stiff plate on concrete with
//! anchor bolts does.
//!
//! The stress s(x, y) = a + b·x + c·y, pressed above 0, is found where the
//! resultants of the pressed concrete and the bars are the loads:
//!
//! ∫ s dA + Σ n·Aᵢ·sᵢ = N, ∫ s·x dA + Σ n·Aᵢ·sᵢ·xᵢ = N·eₓ, the same with y.
//!
//! These are the conditions for the least of a convex function (the strain
//! energy less the work of the loads), so there is one answer or none; found
//! by Newton's steps, each integral exact over the pressed part of the
//! outline.

use nalgebra::{Matrix3, Vector3};
use ohl_foundation_model::plan::{P, cut};

/// Newton's steps before it is given up.
const STEPS: usize = 100;
/// The resultants fit to this part of the loads.
const FITS: f64 = 1e-9;

/// A bar or a bolt.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bar {
    /// Where.
    pub at: P,
    /// Its area, m².
    pub area: f64,
}

/// A section.
#[derive(Debug, Clone, Copy)]
pub struct Section<'a> {
    /// The concrete's outline, convex, counterclockwise.
    pub concrete: &'a [P],
    /// The steel.
    pub bars: &'a [Bar],
    /// The steel's modulus of elasticity over the concrete's.
    pub ratio: f64,
    /// The steel takes a push too. Bolts under a plate do not: the concrete
    /// below it takes all of it.
    pub steel_pushes: bool,
}

/// What a section's stresses add up to, or are to add up to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Load {
    /// The push, N; a pull: below 0.
    pub push: f64,
    /// The push times its distance from the origin in x and y, N·m.
    pub first: [f64; 2],
}

/// The stresses.
#[derive(Debug, Clone, PartialEq)]
pub struct Stresses {
    /// The largest pressure on the concrete, at a corner of the outline, Pa.
    pub most: f64,
    /// Where it is.
    pub at: P,
    /// The smallest: 0, where a part is open.
    pub least: f64,
    /// The part of the outline that is pressed.
    pub pressed: Vec<P>,
    /// Per bar its stress, Pa, pulled above 0.
    pub steel: Vec<f64>,
    /// The pressure at (x, y) where it presses: the first, the second times x
    /// and the third times y, Pa and Pa/m.
    pub plane: [f64; 3],
}

/// The largest pressure and the largest pull, Pa, in concrete that has not
/// cracked: the whole outline `concrete` takes `load`, without any steel.
pub fn uncracked(concrete: &[P], load: Load) -> Option<[f64; 2]> {
    let f = Vector3::new(load.push, load.first[0], load.first[1]);
    let u = second(concrete).cholesky()?.solve(&f);
    let s = concrete.iter().map(|p| u[0] + u[1] * p[0] + u[2] * p[1]);
    let of = s.fold([0.0, 0.0], |[a, b]: [f64; 2], s| [a.max(s), b.max(-s)]);
    Some(of)
}

/// ∫ (1, x, y)ᵀ(1, x, y) dA over the polygon `p`.
pub(crate) fn second(p: &[P]) -> Matrix3<f64> {
    let mut m = [0.0; 6];
    for k in 0..p.len() {
        let ([x, y], [u, v]) = (p[k], p[(k + 1) % p.len()]);
        let w = x * v - u * y;
        m[0] += w / 2.0;
        m[1] += w * (x + u) / 6.0;
        m[2] += w * (y + v) / 6.0;
        m[3] += w * (x * x + x * u + u * u) / 12.0;
        m[4] += w * (x * v + 2.0 * x * y + 2.0 * u * v + u * y) / 24.0;
        m[5] += w * (y * y + y * v + v * v) / 12.0;
    }
    let [a, x, y, xx, xy, yy] = m;
    Matrix3::new(a, x, y, x, xx, xy, y, xy, yy)
}

impl Section<'_> {
    /// Whether the bar takes the stress `s` of the concrete beside it.
    fn acts(&self, s: f64) -> bool {
        self.steel_pushes || s < 0.0
    }

    /// The stiffness of what acts under the plane `u`.
    fn stiffness(&self, u: &Vector3<f64>) -> Matrix3<f64> {
        let s = |p: P| u[0] + u[1] * p[0] + u[2] * p[1];
        let mut k = second(&cut(self.concrete, s));
        for b in self.bars.iter().filter(|b| self.acts(s(b.at))) {
            let f = Vector3::new(1.0, b.at[0], b.at[1]);
            k += self.ratio * b.area * f * f.transpose();
        }
        k
    }

    /// The stresses under `load`; none: nothing here holds it.
    pub fn under(&self, load: Load) -> Option<Stresses> {
        // In parts of the section's size, so that all rows are alike.
        let size = (self.concrete.iter().chain(self.bars.iter().map(|b| &b.at)))
            .map(|p| p[0].hypot(p[1]))
            .fold(0.0, f64::max);
        let concrete: Vec<P> = (self.concrete.iter())
            .map(|p| p.map(|v| v / size))
            .collect();
        let bars: Vec<Bar> = (self.bars.iter())
            .map(|b| Bar {
                at: b.at.map(|v| v / size),
                area: b.area / size / size,
            })
            .collect();
        let of = Section {
            concrete: &concrete,
            bars: &bars,
            ..*self
        };
        let f = Vector3::new(load.push, load.first[0] / size, load.first[1] / size) / size / size;
        if f.norm() == 0.0 {
            return Some(self.stresses(&Vector3::zeros(), size));
        }
        // All of it whole at first.
        let whole = {
            let mut k = second(&concrete);
            for b in &bars {
                let g = Vector3::new(1.0, b.at[0], b.at[1]);
                k += of.ratio * b.area * g * g.transpose();
            }
            k
        };
        let mut u = whole.cholesky()?.solve(&f);
        let energy = |u: &Vector3<f64>| 0.5 * u.dot(&(of.stiffness(u) * u)) - f.dot(u);
        for _ in 0..STEPS {
            let k = of.stiffness(&u);
            let off = f - k * u;
            if off.norm() <= FITS * f.norm() {
                return Some(self.stresses(&u, size));
            }
            // (Where too little acts to hold it a little of the whole helps to
            // the next step, never into the answer.)
            let step = (k.cholesky().or_else(|| (k + whole * 1e-9).cholesky()))?.solve(&off);
            let (now, falls) = (energy(&u), off.dot(&step));
            let mut share = 1.0;
            // (Near the answer the energy falls by less than its rounding.)
            let rounding = 1e-12 * now.abs();
            while energy(&(u + share * step)) > now - 1e-4 * share * falls + rounding {
                share /= 2.0;
                if share < 1e-12 {
                    return None;
                }
            }
            u += share * step;
        }
        None
    }

    fn stresses(&self, u: &Vector3<f64>, size: f64) -> Stresses {
        let s = |p: P| u[0] + (u[1] * p[0] + u[2] * p[1]) / size;
        let all = self.concrete.iter().map(|p| (s(*p), *p));
        let (most, at) = all.fold(
            (f64::NEG_INFINITY, [0.0; 2]),
            |a, b| {
                if b.0 > a.0 { b } else { a }
            },
        );
        let least = (self.concrete.iter().map(|p| s(*p))).fold(f64::INFINITY, f64::min);
        Stresses {
            most: most.max(0.0),
            at,
            least: least.max(0.0),
            pressed: if most > 0.0 {
                cut(self.concrete, s)
            } else {
                Vec::new()
            },
            steel: (self.bars.iter())
                .map(|b| s(b.at))
                .map(|s| if self.acts(s) { -self.ratio * s } else { 0.0 })
                .collect(),
            plane: [u[0], u[1] / size, u[2] / size],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLATE: [P; 4] = [[-0.2, -0.3], [0.2, -0.3], [0.2, 0.3], [-0.2, 0.3]];

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-6 * b.abs().max(1.0), "{a} is not {b}");
    }

    /// 0.4 × 0.6 m under 240 kN: 1 MPa; 0.05 m off its middle 1 ± 6·0.05/0.6
    /// MPa; 0.2 m off, outside the kern, a triangle over 3·(0.3 − 0.2) = 0.3 m
    /// with 2·240/(0.4·0.3) kPa.
    #[test]
    fn a_plate_without_bolts() {
        let s = Section {
            concrete: &PLATE,
            bars: &[],
            ratio: 1.0,
            steel_pushes: false,
        };
        let at = |e: f64| {
            let load = Load {
                push: 240e3,
                first: [0.0, 240e3 * e],
            };
            s.under(load)
        };
        near(at(0.0).unwrap().most, 1e6);
        let a = at(0.05).unwrap();
        near(a.most, 1.5e6);
        near(a.least, 0.5e6);
        let a = at(0.2).unwrap();
        near(a.most, 4e6);
        near(ohl_foundation_model::plan::area(&a.pressed), 0.4 * 0.3);
        // Beyond its edge nothing holds it.
        assert_eq!(at(0.31), None);
    }

    /// A beam 0.4 wide with 0.55 m from its upper edge to bars of 1500 mm²,
    /// n = 10, under 100 kN·m alone: 0.4·x²/2 = 10·0.0015·(0.55 − x) gives
    /// x = 0.169 m; the arm is 0.55 − x/3, the steel's stress M/(A·arm).
    #[test]
    fn a_cracked_beam_as_by_hand() {
        let bars = [-0.1, 0.0, 0.1].map(|x| Bar {
            at: [x, -0.25],
            area: 0.0005,
        });
        let s = Section {
            concrete: &PLATE,
            bars: &bars,
            ratio: 10.0,
            steel_pushes: true,
        };
        let load = Load {
            push: 0.0,
            first: [0.0, 100e3],
        };
        let a = s.under(load).unwrap();
        let x = (-0.015 + f64::sqrt(0.015 * 0.015 + 4.0 * 0.2 * 0.015 * 0.55)) / 0.4;
        near(x, 0.169_033_9);
        let arm = 0.55 - x / 3.0;
        for t in &a.steel {
            near(*t, 100e3 / (0.0015 * arm));
        }
        near(a.most, 2.0 * 100e3 / (0.4 * x * arm));
        assert_eq!(a.least, 0.0);
    }

    /// Four bolts pulled by 80 kN 0.05 m off their middle: 20 kN each and
    /// 80·0.05/(4·0.2) more or less; the plate is off the concrete.
    #[test]
    fn bolts_alone_hold_a_pull() {
        let bars = [[-0.15, -0.2], [0.15, -0.2], [0.15, 0.2], [-0.15, 0.2]]
            .map(|at| Bar { at, area: 1e-3 });
        for ratio in [5.0, 20.0] {
            let s = Section {
                concrete: &PLATE,
                bars: &bars,
                ratio,
                steel_pushes: false,
            };
            let load = Load {
                push: -80e3,
                first: [0.0, 80e3 * 0.05],
            };
            let a = s.under(load).unwrap();
            assert!(a.pressed.is_empty() && a.most == 0.0);
            for (t, force) in a.steel.iter().zip([25e3, 25e3, 15e3, 15e3]) {
                near(t * 1e-3, force);
            }
        }
    }
}
